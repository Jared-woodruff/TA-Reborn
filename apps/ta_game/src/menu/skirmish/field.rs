//! The battlefield under the table: the map on its sand table with everyone's start on it, the player's to deal; beside
//! it, on a warm screen, what there is to tell of it; and the ways to another.
//!
//! A click on a start begins there, a drag takes one player's start onto another's (the two swap), a right-click has the
//! game deal it again; whatever teams are set, a start stays its player's ([`crate::setup::settle_starts`]). Allies'
//! starts are joined.

use egui::text::LayoutJob;
use egui::{Color32, CornerRadius, Id, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_net::Start;
use ta_ui::i18n::{n, of_map, t, td, tf, upper};
use ta_ui::screen;
use ta_ui::steel::Works;
use ta_ui::widgets::{self as w, ActionButton};

use super::super::{Menu, SlotKind};
use super::plan::Plan;
use crate::palette::team_color;
use crate::setup::{Assets, MapEntry};
use crate::theme::*;

/// A start's marker on the map: half its width, its dark edge with it.
const MARKER: f32 = 10.0;
/// What the map's starts do under the pointer.
const MAP_HINT: &str = n("Click a start to begin there. Drag one player's start onto another's to swap them. Right-click a start you chose to let the game deal it again.");

/// The ways to another map, side by side.
const WAYS: [&str; 2] = [n("CHANGE MAP"), n("ANY MAP")];

/// How wide those two are together with their words whole, both alike: in the smallest of a button's own letters at the
/// least.
pub(super) fn ways_across(ui: &Ui, plan: &Plan) -> f32 {
    let widest = WAYS.map(|words| ActionButton::secondary(words).height(plan.maps.height()).letters(LABEL_BELOW).width_in(ui)).into_iter().fold(0.0, f32::max);
    2.0 * widest.ceil() + screen::between(plan.weight)
}

/// How large the words of two buttons side by side are set, each in its place: as large as there is room for in both.
pub(super) fn letters_alike(ui: &Ui, labels: [&str; 2], places: &[Rect]) -> f32 {
    labels.into_iter().zip(places).map(|(label, at)| ActionButton::secondary(label).size(at.width(), at.height()).letters_in(ui)).fold(f32::INFINITY, f32::min)
}

impl Menu {
    /// The battlefield chosen, its name over it, with all there is to tell of it and the ways to another. `hot`: the seat
    /// pointed at last frame, on its row or on the map; `hot_now`: now.
    pub(super) fn battlefield(&mut self, ui: &mut Ui, assets: &Assets, plan: &Plan, hot: Option<usize>, hot_now: &mut Option<usize>) {
        let size = screen::by(plan.weight, 12.5, 16.5);
        let words = w::fitted_letters(ui, |size| RichText::new(t("The Battlefield")).font(strong(size)), size, size * 0.13, plan.table.path.width() * 0.4, 0.7);
        let at = screen::standing_on(&words, plan.named.x, plan.named.y);
        let after = at.x + words.size().x + screen::by(plan.weight, 14.0, 22.0);
        let named = Rect::from_min_size(at, words.size());
        screen::lettered(ui, at, words, CREAM);
        let words = named.union(self.starts_word(ui, assets, Rect::from_min_max(pos2(after, plan.named.y - 22.0), pos2(plan.table.path.max.x, plan.named.y + 5.0)), plan.named.y));

        plan.map.glass(ui);
        plan.told.glass_of(ui, INSET);
        let chosen = assets.selectable_maps.get(self.selected_map).cloned();
        if let Some(m) = &chosen {
            self.start_map(ui, assets, m, plan.map.view(), hot, hot_now);
            told(ui, m, plan);
        }
        plan.map.steel_under(ui, words, |_| {});
        plan.told.steel_under(ui, words, |_| {});

        let half = ((plan.maps.width() - screen::between(plan.weight)) / 2.0).floor();
        let ways = screen::joined(ui, plan.weight, plan.maps, &[half]);
        let more = assets.selectable_maps.len() > 1;
        let letters = letters_alike(ui, WAYS, &ways);
        let way = |ui: &mut Ui, place: Rect, label: &str, about: &str| {
            let button = ActionButton::secondary(label).size(place.width(), place.height()).letters(letters);
            screen::placed(ui, Id::new(("skirmish_way", label)), place, |ui| ui.add_enabled(more, button).on_hover_text(t(about)).clicked())
        };
        if way(ui, ways[0], WAYS[0], n("Choose another battlefield")) {
            self.choosing = Some(crate::map_dialog::Choosing::of(chosen.as_ref().map_or("", |m| &m.name)));
        }
        if way(ui, ways[1], WAYS[1], n("A map at random, with room for these players")) {
            self.any_map(assets);
        }
    }

    /// A map at random (not the one chosen) with a start for each player set up, or for two; where there is none such,
    /// any other.
    pub(super) fn any_map(&mut self, assets: &Assets) {
        let players = self.slots.iter().filter(|s| s.kind != SlotKind::Closed).count().max(2);
        let maps = &assets.selectable_maps;
        let now = maps.get(self.selected_map).map_or("", |m| m.name.as_str());
        let mut drawn = |players| crate::map_dialog::at_random(maps, &mut self.map_choice, &mut self.seed, players, now);
        if let Some(at) = drawn(players).or_else(|| drawn(0)) {
            self.selected_map = at;
        }
    }

    /// Where each seat in view starts on map `map` (by its place among the seats), everyone with
    /// a start of their own ([`crate::setup::settle_starts`]); none with random starts.
    fn starts_shown(&mut self, assets: &Assets, map: &str) -> Option<Vec<usize>> {
        if self.rules.random_starts {
            return None;
        }
        let room = self.seats_room(assets);
        self.with_starts(assets, map, room, crate::setup::settle_starts);
        Some(self.slots.iter().take(room).map(|s| s.start.map_or(usize::MAX, |start| usize::from(start.at))).collect())
    }

    /// Starts seat `seat` at `start` (and keeps it there): the player starting there, if any,
    /// takes the seat's start in its place. `starts`: where each seat starts now
    /// ([`Menu::starts_shown`]).
    pub(super) fn place(&mut self, seat: usize, start: usize, starts: &[usize]) {
        let Some(&from) = starts.get(seat) else { return };
        let chosen = |at: usize| Some(Start { at: at as u8, chosen: true });
        if let Some(other) = starts.iter().position(|&s| s == start).filter(|&other| other != seat) {
            self.slots[other].start = chosen(from);
        }
        self.slots[seat].start = chosen(start);
    }

    /// The map in `view`, a marker on each start: the player starting there, in their colour,
    /// or a free one. A click starts the player there, a drag swaps two players' starts, a
    /// right-click deals a start chosen again; allies' starts are joined.
    fn start_map(&mut self, ui: &mut Ui, assets: &Assets, m: &MapEntry, view: Rect, hot: Option<usize>, hot_now: &mut Option<usize>) {
        let ctx = ui.ctx().clone();
        let Some(placed) = crate::sand_table::bare(ui, assets, "skirmish", &m.name, view) else { return };
        // (Darker towards the steel round it, as all that lies under glass here is.)
        let mut works = Works::new(&ctx, 1.0);
        works.of(view).shade_inside(view, 12.0, 0.6);
        ui.painter().add(works.done());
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
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{}: {words}", i + 1)));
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
                    marker(&painter, p, team_color(slot.color).gamma_multiply(alpha), &(k + 1).to_string(), lit, slot.start.is_some_and(|start| start.chosen));
                }
                (None, Some(_)) => free_marker(&painter, p, lit || pointed == Some(i)),
                (_, None) => marker(&painter, p, Color32::from_gray(58), "?", false, false),
            }
        }
        if let Some(mine) = (0..at.len()).find(|&i| occupant[i].is_some() && occupant[i] == me) {
            you_label(&painter, &at, mine, MARKER, view.shrink(4.0));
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
            framed(ui, at[i], MARKER, Id::new("skirmish_start_words"), self.start_words(occupant[i], me, starts.is_some()));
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
                if slot.start.is_some_and(|start| start.chosen) {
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

    /// Beside the battlefield's name, in `room`, standing on `foot`: what is to be done about its starts. They are dealt
    /// again at a word where allies lie apart or the player chose some, and chosen at one where they are dealt at random.
    /// Where its words are.
    fn starts_word(&mut self, ui: &mut Ui, assets: &Assets, room: Rect, foot: f32) -> Rect {
        let map = assets.selectable_maps.get(self.selected_map).map_or("", |m| m.name.as_str());
        let apart = !self.rules.random_starts
            && self.with_starts(assets, map, self.seats_room(assets), |seats, available, spots| {
                crate::setup::settle_starts(seats, available, spots);
                crate::setup::allies_apart(seats, spots)
            });
        if self.rules.random_starts {
            let link = text_link(ui, CHOOSE_STARTS.0, room.min.x, foot).on_hover_text(t(CHOOSE_STARTS.1));
            if link.clicked() {
                self.rules.random_starts = false;
            }
            link.rect
        } else if let Some((words, about)) = deal_again(apart, self.slots.iter().any(|s| s.start.is_some_and(|start| start.chosen))) {
            let link = text_link(ui, words, room.min.x, foot).on_hover_text(t(about));
            if link.clicked() {
                self.slots.iter_mut().for_each(|slot| slot.start = None);
            }
            link.rect
        } else {
            // (With nobody's seat the player's, the starts are only moved about.)
            let hint = if self.slots.iter().any(|s| s.kind == SlotKind::Human) { t("Click a start to begin there") } else { t("Drag a start onto another to swap them") };
            let words = w::fitted_galley(ui, |size| RichText::new(hint).font(body(size)), 13.0, room.width(), 0.75);
            let at = screen::standing_on(&words, room.min.x, foot);
            let response = ui.interact(Rect::from_min_size(at, words.size()), Id::new("skirmish_starts"), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, hint));
            screen::lettered(ui, at, words, STEEL);
            response.on_hover_text(t(MAP_HINT)).rect
        }
    }
}

/// The word that has the starts chosen on the map, where they are dealt at random, and what it does in full.
pub(crate) const CHOOSE_STARTS: (&str, &str) = (n("CHOOSE STARTS"), n("Starts are dealt at random as the battle begins: turn that off, and choose them on the map"));

/// The word that deals the starts again, and what it does in full: where allies lie `apart`, or some starts are `chosen`.
pub(crate) fn deal_again(apart: bool, chosen: bool) -> Option<(&'static str, &'static str)> {
    if apart {
        Some((n("ALLIES TOGETHER"), n("Deal the starts again, allies side by side")))
    } else if chosen {
        Some((n("DEAL AGAIN"), n("Let the game deal every start again")))
    } else {
        None
    }
}

/// What there is to tell of the map `m`, on its warm screen: its name; its world, its size and how many it is for; what
/// is said of it, as many lines as there is room for (the rest under the pointer); and what it is like to build on.
fn told(ui: &mut Ui, m: &MapEntry, plan: &Plan) {
    let (weight, view) = (plan.weight, plan.told.view());
    let room = view.shrink2(vec2(plan.told.inset(), screen::by(weight, 7.0, 13.0)));
    let size = screen::by(weight, 21.0, 34.0);
    let name = w::fitted_letters(ui, |size| RichText::new(m.title.to_uppercase()).font(display(size)), size, 0.0, room.width(), 0.6);
    let (top, foot) = ta_ui::metal::cap_band(&name);
    ta_ui::metal::embossed(ui.painter(), pos2(room.min.x, room.min.y - top + 2.0).round(), name, TEXT_BRIGHT);
    let mut y = room.min.y + foot - top + screen::by(weight, 8.0, 13.0);
    let line = |ui: &Ui, words: &str, y: f32, colour: Color32| {
        let words = w::fitted_galley(ui, |size| RichText::new(words).font(strong(size)), screen::by(weight, 11.5, 13.0), room.width(), 0.75);
        let tall = words.size().y;
        ui.painter().galley(pos2(room.min.x, y), words, colour);
        tall
    };
    let whole = |v: f64| format!("{v:.0}");
    let i = &m.info;
    let what = tf("{planet} · {size} · UP TO {n} PLAYERS", &[("planet", &upper(td(&m.planet))), ("size", &m.size), ("n", &m.start_positions)]);
    y += line(ui, &what, y, CREAM) + 1.0;
    // (Acid seas eat what goes in them: TA's `waterdoesdamage`.)
    let acid = (i.water_does_damage && i.water_damage > 0.0).then(|| tf("ACID SEA · {n} DAMAGE A SECOND", &[("n", &whole(i.water_damage))]));
    if let Some(acid) = &acid {
        y += line(ui, acid, y, RED) + 1.0;
    }
    y += screen::by(weight, 2.0, 5.0);

    // Its words, over its wind, its tides and its gravity: on lines of their own with their scales where there is room
    // for that, else in a sentence.
    let size = screen::by(weight, 12.5, 15.0);
    let lay = |ui: &Ui, words: &str, rows: usize| {
        let mut job = LayoutJob::simple(words.to_owned(), body(size), TEXT, room.width());
        (job.wrap.max_rows, job.wrap.overflow_character) = (rows, Some('…'));
        ui.painter().layout_job(job)
    };
    let (low, high) = (i.min_wind / 100.0, i.max_wind / 100.0);
    let climate = screen::climate((low, high), i.tidal_strength, i.gravity);
    let words = tf("Wind {wind}, tides {tides}, gravity {gravity}.", &[("wind", &climate[0].value), ("tides", &climate[1].value), ("gravity", &climate[2].value)]);
    let told = of_map(&m.description);
    let whole_text = lay(ui, &told, usize::MAX);
    let row = lay(ui, "A", 1).size().y;
    let free = room.max.y - y;
    let lines = whole_text.rows.len() as f32 * row;
    let measured = screen::FACT * climate.len() as f32;
    let (rows, scales) = if free >= measured + 10.0 + lines.min(3.0 * row) {
        (((free - measured - 10.0) / row).floor(), true)
    } else {
        ((free / row).floor() - 1.0, false)
    };
    let (mut under, mut cut) = (y, false);
    if rows >= 1.0 && !told.is_empty() {
        let shown = if lines <= rows * row + 0.5 { whole_text } else { lay(ui, &told, rows as usize) };
        cut = shown.elided;
        under += shown.size().y;
        ui.painter().galley(pos2(room.min.x, y), shown, TEXT);
    }
    let response = ui.interact(Rect::from_min_max(room.min, pos2(room.max.x, under)), Id::new("skirmish_told_map"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, [m.title.as_str(), &what, acid.as_deref().unwrap_or(""), &told, &words].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("\n")));
    if cut {
        response.on_hover_text(&told);
    }
    if scales {
        // (Their names no further from their values than the eye goes along.)
        let place = Rect::from_min_max(pos2(room.min.x, room.max.y - measured), pos2(room.max.x.min(room.min.x + 380.0), room.max.y));
        screen::placed(ui, Id::new("skirmish_climate"), place, |ui| screen::facts(ui, &climate));
    } else if room.max.y - under >= row - 1.0 {
        let words = w::fitted_galley(ui, |size| RichText::new(&words).font(body(size)), size, room.width(), 0.75);
        ui.painter().galley(pos2(room.min.x, under), words, STEEL);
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

/// The marker at `p`, half as wide as `half`, has the keys: framed, and told of (`words`) as a pointer's is.
pub(crate) fn framed(ui: &Ui, p: Pos2, half: f32, id: Id, words: String) {
    let frame = Rect::from_center_size(p, egui::Vec2::splat(2.0 * half + 9.0));
    ui.painter().rect_stroke(frame, 0.0, Stroke::new(5.0, Color32::BLACK), StrokeKind::Middle);
    ui.painter().rect_stroke(frame, 0.0, Stroke::new(2.0, LIVE_BRIGHT), StrokeKind::Middle);
    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id, frame.expand(5.5)).show(|ui| ui.label(words));
}

/// The marker nearest `p` of those at `at`, within `reach`.
pub(crate) fn nearest(at: &[Pos2], p: Pos2, reach: f32) -> Option<usize> {
    at.iter().enumerate().map(|(i, q)| (i, q.distance(p))).filter(|&(_, d)| d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// A player's start: a plate of their colour, their number on it; `lit` framed bright (pointed at,
/// or where a drag would put it), `chosen` framed in green (a start the player chose).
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

/// "YOU" by the player's own start, the marker `mine` of those at `at`, each of `radius`: under it, or where another is in
/// the way over or beside it, in sight (`within`). Drawn when they all are.
pub(crate) fn you_label(painter: &egui::Painter, at: &[Pos2], mine: usize, radius: f32, within: Rect) {
    let words = painter.layout_no_wrap(t("YOU").to_string(), strong(9.5), CREAM);
    let plate = beside_marker(at, mine, radius, words.size() + vec2(8.0, 2.0), within);
    painter.rect_filled(plate, CornerRadius::ZERO, Color32::from_black_alpha(170));
    painter.galley(plate.center() - words.size() / 2.0, words, CREAM);
}

/// Where a label of `size` stands by the marker `mine` of those at `at`, each of `radius`: under it, over it, at its right
/// or its left, the first of these that is in sight (`within`) and covers no other marker; under it where none is.
fn beside_marker(at: &[Pos2], mine: usize, radius: f32, size: egui::Vec2, within: Rect) -> Rect {
    let (across, down) = (radius + 4.0 + size.x / 2.0, radius + 3.0 + size.y / 2.0);
    let places = [vec2(0.0, down), vec2(0.0, -down), vec2(across, 0.0), vec2(-across, 0.0)].map(|by| Rect::from_center_size(at[mine] + by, size));
    let free = |place: &Rect| within.contains_rect(*place) && !at.iter().enumerate().any(|(k, p)| k != mine && Rect::from_center_size(*p, egui::Vec2::splat(2.0 * radius + 2.0)).intersects(*place));
    places.into_iter().find(free).unwrap_or(places[0])
}

/// Words that do something when clicked, from `left` on, standing on `foot`: cream capitals (translated here), underlined
/// under the pointer.
pub(crate) fn text_link(ui: &mut Ui, words: &str, left: f32, foot: f32) -> egui::Response {
    let galley = w::galley(ui, RichText::new(t(words)).font(strong(11.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.6)));
    let at = screen::standing_on(&galley, left, foot);
    let rect = Rect::from_min_size(at, galley.size());
    let response = ui.interact(rect.expand2(vec2(4.0, 3.0)), Id::new(("skirmish_link", words)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t(words)));
    let hot = screen::heat(ui, &response);
    if hot > 0.0 {
        ui.painter().hline(rect.x_range(), foot + 3.0, Stroke::new(1.0, CREAM_BRIGHT.gamma_multiply(hot)));
    }
    screen::lettered(ui, at, galley, CREAM.lerp_to_gamma(CREAM_BRIGHT, hot));
    w::focus_ring(ui, &response, rect.expand2(vec2(3.0, 1.0)));
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_own_label_covers_no_marker() {
        let (within, size) = (Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0)), vec2(30.0, 14.0));
        let mine = pos2(150.0, 100.0);
        let place = |others: &[Pos2], mine: Pos2| {
            let at: Vec<Pos2> = std::iter::once(mine).chain(others.iter().copied()).collect();
            let plate = beside_marker(&at, 0, MARKER, size, within);
            (plate, plate.center() - mine)
        };
        // Alone it stands under its marker; with another there, over it; with one there too, beside it.
        let (under, over, right) = (mine + vec2(0.0, 22.0), mine - vec2(0.0, 22.0), mine + vec2(28.0, 0.0));
        assert!(place(&[], mine).1.y > 0.0);
        assert!(place(&[under], mine).1.y < 0.0);
        assert!(place(&[under, over], mine).1.x > 0.0);
        assert!(place(&[under, over, right], mine).1.x < 0.0);
        for others in [&[][..], &[under], &[under, over], &[under, over, right]] {
            let plate = place(others, mine).0;
            assert!(within.contains_rect(plate));
            assert!(others.iter().all(|p| !Rect::from_center_size(*p, egui::Vec2::splat(2.0 * MARKER)).intersects(plate)), "{others:?}");
        }
        // By the picture's foot it goes over its marker, however free the ground under that.
        assert!(place(&[], pos2(150.0, 190.0)).1.y < 0.0);
        // With no place left it is still by its own.
        let all = [under, over, right, mine - vec2(28.0, 0.0)];
        assert!(place(&all, mine).1.y > 0.0);
    }
}
