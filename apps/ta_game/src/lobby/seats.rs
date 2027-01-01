//! The lobby's people: a plate a seat, two across. A person's shows their picture, their connection
//! and whether they are ready; whoever has no picture, and every computer player, stands there as
//! their Commander in their colour. Two teams stand facing each other across a VS, a column
//! each; more stand in the order of their seats. The plates take the room the screen leaves them:
//! tall where there are few, a line of words less where there are many, and only then do they
//! scroll. Who a seat nobody holds waits for, or which computer player sits there and how it plays,
//! is all in one card opened from its name.

use egui::{Align, Color32, CornerRadius, Id, Layout, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use ta_net::{Lobby, LobbySlot, SlotKind};
use ta_ui::i18n::{n, t, td, tf, upper};
use ta_ui::widgets::{self as w, ActionButton, ListLook};
use ta_ui::{metal, motion, panel, scroll};

use super::page::{Request, View, computer_mod_tip, computer_mod_words, computer_words, map_tip, map_words, mod_computer, mod_seat, seat_bonus};
use super::{NetLobby, first_free_color, joining_team, seat_side, signal};
use crate::palette::team_color;
use crate::theme::*;

/// The least height of a plate, the gap under one, and the gap between the two columns: of seats,
/// and of two teams (the VS stands in it).
const LEAST: f32 = 48.0;
const GAP: f32 = 6.0;
const ACROSS: f32 = 8.0;
const FACING: f32 = 46.0;
/// From this height a plate has a line of its own for what is said of its player.
const TALL: f32 = 66.0;
/// The place for another seat, where it has a row to itself.
const PLACE: f32 = 34.0;
/// The most rows two teams facing each other take.
const ROWS: usize = 5;

/// How tall a plate is at most, with so many rows of them.
fn most(rows: usize) -> f32 {
    match rows {
        0 | 1 => 104.0,
        2 => 88.0,
        _ => 76.0,
    }
}

/// How the host deals the seats out to teams at a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Deal {
    EachAlone,
    TwoTeams,
    PeopleAgainstComputers,
}

impl Deal {
    const ALL: [Deal; 3] = [Deal::EachAlone, Deal::TwoTeams, Deal::PeopleAgainstComputers];

    fn words(self) -> &'static str {
        match self {
            Deal::EachAlone => n("FREE FOR ALL"),
            Deal::TwoTeams => n("TWO TEAMS"),
            Deal::PeopleAgainstComputers => n("PEOPLE VS COMPUTERS"),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Deal::EachAlone => n("Everyone on a team of their own"),
            Deal::TwoTeams => n("Seats taken in turn by Team 1 and Team 2; allies start side by side"),
            Deal::PeopleAgainstComputers => n("Every person on one team against the computer players"),
        }
    }

    /// Whether there are the players for it.
    fn fits(self, state: &Lobby, max: usize) -> bool {
        let playing = || state.slots.iter().take(max).filter(|s| s.kind.plays());
        match self {
            Deal::EachAlone => true,
            Deal::TwoTeams => playing().count() >= 2,
            Deal::PeopleAgainstComputers => playing().any(|s| s.kind.computer()) && playing().any(|s| !s.kind.computer()),
        }
    }

    /// Deals the seats out so: those who play, and then the open ones, for whoever comes to sit
    /// there.
    pub(super) fn deal(self, state: &mut Lobby, max: usize) {
        let seats = state.slots.len().min(max);
        let (playing, open): (Vec<usize>, Vec<usize>) = (0..seats).filter(|&i| state.slots[i].kind != SlotKind::Closed).partition(|&i| state.slots[i].kind.plays());
        for (k, &i) in playing.iter().enumerate() {
            state.slots[i].team = match self {
                Deal::EachAlone => k as u8,
                Deal::TwoTeams => (k % 2) as u8,
                Deal::PeopleAgainstComputers => u8::from(state.slots[i].kind.computer()),
            };
        }
        let mut dealt: Vec<usize> = playing.clone();
        for (k, &i) in open.iter().enumerate() {
            let on = |team: u8| dealt.iter().filter(|&&j| state.slots[j].team == team).count();
            state.slots[i].team = match self {
                Deal::EachAlone => (playing.len() + k) as u8,
                // (The smaller team's.)
                Deal::TwoTeams => u8::from(on(1) < on(0)),
                Deal::PeopleAgainstComputers => 0,
            };
            dealt.push(i);
        }
    }

    /// How those who play are dealt out now, where it is one of these.
    fn now(state: &Lobby, max: usize) -> Option<Deal> {
        let playing: Vec<&LobbySlot> = state.slots.iter().take(max).filter(|s| s.kind.plays()).collect();
        let teams = |computers: Option<bool>| playing.iter().filter(|s| computers.is_none_or(|c| s.kind.computer() == c)).map(|s| s.team).collect::<std::collections::BTreeSet<u8>>();
        let all = teams(None).len();
        if playing.len() >= 3 && all == 2 && teams(Some(true)).len() == 1 && teams(Some(false)).len() == 1 {
            Some(Deal::PeopleAgainstComputers)
        } else if all == 2 {
            Some(Deal::TwoTeams)
        } else if playing.len() >= 2 && all == playing.len() {
            Some(Deal::EachAlone)
        } else {
            None
        }
    }
}

/// How the players stand to each other, in a word: "2 V 2", "FREE FOR ALL"... ("TEAMS" where there
/// is no word for it).
fn standing(state: &Lobby, max: usize) -> String {
    let mut teams = std::collections::BTreeMap::<u8, usize>::new();
    state.slots.iter().take(max).filter(|s| s.kind.plays()).for_each(|s| *teams.entry(s.team).or_default() += 1);
    let sizes: Vec<usize> = teams.into_values().collect();
    match (sizes.as_slice(), Deal::now(state, max)) {
        (&[a, b], _) if a == b => tf("{n} V {n}", &[("n", &a)]),
        (_, Some(deal)) => t(deal.words()).to_string(),
        _ => t("TEAMS").to_string(),
    }
}

/// Where the seats' plates go: a column (0 or 1) and a row each; the place for another seat; how
/// many rows of seats there are; and whether the columns are two teams facing each other.
#[derive(Clone, Debug, PartialEq)]
struct Places {
    seats: Vec<(usize, usize)>,
    more: Option<(usize, usize)>,
    rows: usize,
    facing: bool,
}

impl Places {
    /// For the seats `slots`, with a place for another (`more`).
    fn of(slots: &[LobbySlot], more: bool) -> Places {
        let teams: std::collections::BTreeSet<u8> = slots.iter().filter(|s| s.kind != SlotKind::Closed).map(|s| s.team).collect();
        let plain = slots.len().div_ceil(2);
        if let [a, b] = teams.iter().copied().collect::<Vec<u8>>()[..] {
            let mut tall = [0usize; 2];
            let seats = slots
                .iter()
                .map(|s| {
                    // (A closed seat of neither team fills the shorter column.)
                    let column = if s.team == a { 0 } else if s.team == b { 1 } else { usize::from(tall[1] < tall[0]) };
                    tall[column] += 1;
                    (column, tall[column] - 1)
                })
                .collect();
            let rows = tall[0].max(tall[1]);
            // (One against seven, in a column each, would leave most of the other empty.)
            if rows <= (plain + 1).min(ROWS) {
                let shorter = usize::from(tall[1] < tall[0]);
                return Places { seats, more: more.then_some((shorter, tall[shorter])), rows, facing: true };
            }
        }
        let cell = |k: usize| (k % 2, k / 2);
        Places { seats: (0..slots.len()).map(cell).collect(), more: more.then(|| cell(slots.len())), rows: plain, facing: false }
    }
}

impl NetLobby {
    /// The people, from the heading down to at most `foot`: their plates, those who watch, and what
    /// there is to know of the seats.
    pub(super) fn people(&mut self, ui: &mut Ui, v: &mut View, foot: f32) {
        ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
        self.people_heading(ui, v);
        ui.add_space(4.0);
        // (What goes under the plates, measured last frame: who watches, the seats left out.)
        let ctx = ui.ctx().clone();
        let under = v.fit.part(&ctx, "under the plates", 0.0);
        self.plates(ui, v, foot - ui.cursor().top() - under);
        let top = ui.cursor().top();
        if self.state.slots.len() > v.max {
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(tf("This map has {max} start positions; extra slots stay out (their players watch).", &[("max", &v.max)])).font(body(12.5)).color(STEEL)).wrap());
        }
        if !self.state.spectators.is_empty() {
            ui.add_space(6.0);
            self.watchers(ui);
        }
        v.fit.measured(&ctx, "under the plates", under, ui.cursor().top() - top);
    }

    /// "PLAYERS · 3 OF 8", and on its line at the right: how they stand to each other (the host's to
    /// deal), and playing or watching (ours).
    fn people_heading(&mut self, ui: &mut Ui, v: &mut View) {
        let top = ui.cursor().top();
        let playing = self.state.slots.iter().take(v.max).filter(|s| s.kind.plays()).count();
        panel::section(ui, &tf("PLAYERS · {n} OF {room}", &[("n", &playing), ("room", &v.max)]));
        let row = Rect::from_min_max(pos2(ui.max_rect().left(), top - 3.0), pos2(ui.max_rect().right(), top + 21.0));
        let mut tools = ui.new_child(UiBuilder::new().id_salt("mp_people_tools").max_rect(row).layout(Layout::right_to_left(Align::Center)));
        let ui = &mut tools;
        (ui.spacing_mut().item_spacing.x, ui.spacing_mut().interact_size.y, ui.spacing_mut().button_padding.y) = (6.0, 24.0, 2.0);
        let watching = self.state.spectators.iter().any(|(p, _)| *p == self.me);
        if self.me != u8::MAX && !v.counting {
            let label = if watching { n("PLAY INSTEAD") } else { n("WATCH INSTEAD") };
            if ui.add(ActionButton::secondary(label).height(24.0)).on_hover_text(t("Spectators see the whole battle but take no part in it")).clicked() {
                v.requests.push(Request::Watch(self.me, !watching));
            }
        }
        let words = standing(&self.state, v.max);
        if v.host && !v.counting {
            let width = w::combo_width(ui, [words.as_str()], 72.0);
            egui::ComboBox::from_id_salt("mp_teams").selected_text(&words).width(width).show_list(ui, |ui| {
                for deal in Deal::ALL {
                    let now = Deal::now(&self.state, v.max) == Some(deal);
                    if ui.add_enabled(deal.fits(&self.state, v.max), egui::Button::selectable(now, t(deal.words()))).on_hover_text(t(deal.hint())).clicked() {
                        deal.deal(&mut self.state, v.max);
                        self.with_starts(crate::setup::bring_allies_together);
                        v.changed = true;
                    }
                }
            });
        } else if playing >= 2 {
            w::tag_words(ui, &words, STEEL);
        }
    }

    /// The seats' plates in `room` points of height, scrolling where even the lowest do not fit.
    fn plates(&mut self, ui: &mut Ui, v: &mut View, room: f32) {
        let more = v.host && !v.counting && self.state.slots.len() < v.max;
        let places = Places::of(&self.state.slots, more);
        let alone = places.more.is_some_and(|(_, row)| row >= places.rows);
        let foot = if alone { PLACE + GAP } else { 0.0 };
        let rows = places.rows.max(1);
        let tall = ((room - foot + GAP) / rows as f32 - GAP).clamp(LEAST, most(rows)).floor();
        let all = rows as f32 * (tall + GAP) - GAP + foot;
        if all > room + 0.5 {
            let area = egui::ScrollArea::vertical().id_salt("mp_seats").max_height(room.max(LEAST)).auto_shrink([false, true]);
            scroll::show(ui, area, scroll::Behind::Plate, |ui| self.grid(ui, v, &places, tall, all));
        } else {
            self.grid(ui, v, &places, tall, all);
        }
    }

    /// The plates at their `places`, `tall` each, `all` together: each gliding to its place when its
    /// player changes teams or another seat comes in.
    fn grid(&mut self, ui: &mut Ui, v: &mut View, places: &Places, tall: f32, all: f32) {
        let ctx = ui.ctx().clone();
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), all), Sense::hover());
        let gap = if places.facing { FACING } else { ACROSS };
        let wide = ((area.width() - gap) / 2.0).floor();
        let glide = motion::Pace::of(&ctx).glide;
        let place = |(column, row): (usize, usize)| vec2(column as f32 * (area.width() - wide), row as f32 * (tall + GAP));
        if places.facing {
            versus(ui, Rect::from_min_size(pos2(area.center().x - FACING / 2.0, area.top()), vec2(FACING, places.rows as f32 * (tall + GAP) - GAP)));
        }
        for (i, &cell) in places.seats.iter().enumerate() {
            let id = Id::new(("mp_seat_at", i));
            let to = |what: &str, value: f32| motion::glide(&ctx, id.with(what), value, glide);
            let at = place(cell);
            let rect = Rect::from_min_size(area.min + vec2(to("x", at.x), to("y", at.y)).round(), vec2(to("wide", wide), tall));
            let mut child = ui.new_child(UiBuilder::new().id_salt(("mp_seat", i)).max_rect(rect));
            self.plate(&mut child, v, i, rect);
        }
        // Another seat, where it will stand.
        if let Some(cell) = places.more {
            let height = if cell.1 >= places.rows { PLACE } else { tall };
            if place_for_more(ui, Rect::from_min_size(area.min + place(cell), vec2(wide, height))).clicked() {
                let team = joining_team(&self.state);
                let color = first_free_color(&self.state);
                self.state.slots.push(LobbySlot { kind: SlotKind::Open, side: seat_side(&self.sides, self.state.slots.len()), color, ready: false, team, start: None });
                v.changed = true;
            }
        }
    }

    /// Seat `i`'s plate in `rect`.
    fn plate(&mut self, ui: &mut Ui, v: &mut View, i: usize, rect: Rect) {
        let ctx = ui.ctx().clone();
        let id = Id::new(("mp_seat", i));
        let slot = self.state.slots[i].clone();
        let person = match &slot.kind {
            SlotKind::Human { peer, .. } => Some(*peer),
            _ => None,
        };
        let own = person == Some(self.me);
        let plays = slot.kind.plays();
        let outside = i >= v.max;
        // (The host is always ready, and so is a computer.)
        let ready = plays && !outside && person.is_none_or(|peer| peer == 0 || slot.ready);
        let pointed = ui.rect_contains_pointer(rect);
        if pointed && plays {
            v.hot_now = Some(i);
        }
        let lit = pointed || (plays && v.hot == Some(i));
        let on = motion::glide(&ctx, id.with("ready"), if ready { 1.0 } else { 0.0 }, 0.3);
        backing(ui.painter(), rect, &slot, own, lit, on);

        // Their picture, their seat's number and colour on its corner as on the map.
        let side = (rect.height() - 12.0).min(66.0).floor();
        let face = Rect::from_min_size(pos2(rect.left() + 11.0, (rect.center().y - side / 2.0).round()), Vec2::splat(side));
        self.face(ui, v, i, face);
        let colour = team_color(slot.color);
        if plays {
            // (In the corner of the picture's frame, which it is a part of.)
            crate::map_preview::start_marker(ui.painter(), face.left_bottom() + vec2(6.0, -6.0), colour, &(i + 1).to_string());
        }

        // The lines beside it: who, what is said of them (on the same line where the plate is low),
        // and what may be chosen.
        let lines = Rect::from_min_max(pos2(face.right() + 11.0, rect.top()), pos2(rect.right() - 10.0, rect.bottom()));
        let own_line = rect.height() >= TALL;
        let block = if own_line { 20.0 + 14.0 + 4.0 + 24.0 } else { 19.0 + 3.0 + 24.0 };
        let top = (rect.center().y - block / 2.0).round().max(rect.top() + 1.0);
        let line = |from: f32, tall: f32| Rect::from_x_y_ranges(lines.x_range(), (top + from)..=(top + from + tall));
        let (who, said, choices) = if own_line { (line(0.0, 20.0), Some(line(20.0, 14.0)), line(38.0, 24.0)) } else { (line(0.0, 19.0), None, line(22.0, 24.0)) };
        self.who(ui, v, i, who, said);
        if plays {
            self.choices(ui, v, i, choices);
        } else if slot.kind == SlotKind::Open && !outside && !v.counting && self.me != u8::MAX {
            // An empty seat: ours for the asking, or a computer player's at a click.
            let mut ui = row(ui, choices, false);
            let ui = &mut ui;
            if ui.add(ActionButton::secondary("SIT HERE").height(24.0)).on_hover_text(t("Take this seat")).clicked() {
                v.requests.push(Request::Sit(i));
            }
            if v.host && ui.add(ActionButton::secondary(&format!("+ {}", t("AI"))).height(24.0).min_width(48.0)).on_hover_text(t(crate::setup::REBORN_AI_HINT)).clicked() {
                v.requests.push(Request::Kind(i, SlotKind::Ai { difficulty: 1, persona: 0, bonus: Default::default() }));
            }
        }
    }

    /// The picture in seat `i`'s plate: its player's own, their Commander's in their colour, or an
    /// empty seat's outline.
    fn face(&mut self, ui: &Ui, v: &View, i: usize, face: Rect) {
        let painter = ui.painter();
        let slot = &self.state.slots[i];
        painter.rect_filled(face.expand(2.0), CornerRadius::ZERO, Color32::from_black_alpha(190));
        match &slot.kind {
            kind if kind.plays() => {
                let colour = team_color(slot.color);
                match v.faces.get(i).copied().flatten() {
                    Some(picture) => picture.paint(painter, face, Color32::WHITE),
                    None => {
                        painter.rect_filled(face, 0.0, INSET);
                        silhouette(painter, face, colour.gamma_multiply(0.7));
                    }
                }
                painter.rect_stroke(face, 0.0, Stroke::new(1.5, colour), StrokeKind::Outside);
                if kind.computer() {
                    // (A computer player stands there as its Commander: said on its picture.)
                    let words = painter.layout_no_wrap(t("AI").to_string(), strong(9.5), CREAM);
                    let plate = Rect::from_min_size(pos2(face.right() - words.size().x - 7.0, face.bottom() - words.size().y - 1.0), words.size() + vec2(7.0, 1.0));
                    painter.rect_filled(plate, CornerRadius::ZERO, Color32::from_black_alpha(205));
                    painter.galley(plate.center() - words.size() / 2.0, words, CREAM);
                }
            }
            SlotKind::Closed => {
                painter.rect_filled(face, 0.0, INSET);
                let (c, d) = (face.center(), face.width() * 0.17);
                for s in [1.0, -1.0] {
                    painter.line_segment([c - vec2(d, d * s), c + vec2(d, d * s)], Stroke::new(1.6, STEEL_DIM));
                }
            }
            _ => {
                painter.rect_filled(face, 0.0, INSET);
                silhouette(painter, face, Color32::from_white_alpha(26));
                painter.extend(Shape::dashed_line(&[face.left_top(), face.right_top(), face.right_bottom(), face.left_bottom(), face.left_top()], Stroke::new(1.0, LINE_HI), 5.0, 4.0));
            }
        }
    }

    /// Seat `i`'s first line, in `at`: who sits there (for the host, where no person does, the card
    /// to choose it from) and a person's connection; what is said of them in `said`, or at the end
    /// of the same line. What keeps the battle from starting is said before anything else.
    fn who(&mut self, ui: &mut Ui, v: &mut View, i: usize, at: Rect, said: Option<Rect>) {
        let slot = self.state.slots[i].clone();
        let outside = i >= v.max;
        let quiet = |words: String| Some((words, STEEL, None::<String>));
        let (name, sub) = match &slot.kind {
            SlotKind::Human { peer, name } => {
                let alert = self.alert(*peer, name);
                let ready = if slot.ready { Some((t("READY").to_string(), GREEN, None)) } else { Some((t("NOT READY").to_string(), WARN, None)) };
                // ("LOBBY HOST": the noun; "HOST" is the connect page's button.)
                (name.clone(), alert.map(|(words, colour, tip)| (words, colour, Some(tip))).or(if outside { quiet(t("WATCHES: NO ROOM").to_string()) } else if *peer == 0 { quiet(t("LOBBY HOST").to_string()) } else { ready }))
            }
            SlotKind::Ai { difficulty, persona, bonus } => (t(crate::setup::REBORN_AI).to_string(), quiet(computer_words(*difficulty, *persona, *bonus))),
            SlotKind::ModAi { mod_id, id, name, options, bonus } => {
                let own = v.offered.iter().find(|o| o.mod_id == *mod_id && o.player.id == *id).map(|o| &o.player);
                (td(name).to_string(), quiet(crate::mod_ai::words(&mod_computer(mod_id, id, name, options, *bonus), own)))
            }
            SlotKind::Open => (t("Open seat").to_string(), quiet(t("WAITING FOR A PLAYER").to_string())),
            SlotKind::Closed => (t("Closed").to_string(), None),
        };
        let sub = sub.filter(|(words, ..)| !words.is_empty());
        let mut line = row(ui, at, true);
        // (The host's own connection is the lobby itself: no ping.)
        if let SlotKind::Human { peer, .. } = &slot.kind
            && *peer != 0
        {
            ping(&mut line, self.pings.iter().find(|(p, _)| p == peer).map(|(_, ms)| *ms));
        }
        let own = matches!(&slot.kind, SlotKind::Human { peer, .. } if *peer == self.me);
        let colour = if own { CREAM_BRIGHT } else if slot.kind.plays() { TEXT_BRIGHT } else { STEEL };
        let tracked = |words: &str, size: f32, colour: Color32| RichText::new(words).font(strong(size)).color(colour);
        // What is said, at the end of the line where it has none of its own: the name keeps what it
        // needs, or half the line.
        let name_size = if said.is_some() { 16.0 } else { 14.5 };
        if let (Some((words, colour, tip)), None) = (&sub, said) {
            let needs = line.painter().layout_no_wrap(name.clone(), strong(name_size), TEXT).size().x + 24.0;
            let room = (line.available_width() - needs.min(line.available_width() * 0.5)).max(40.0);
            // (That an open seat waits for somebody its name says too: left out where it would be cut.)
            let cut = slot.kind == SlotKind::Open && w::fitted_galley(&line, |size| tracked(words, size, *colour), 9.5, room, 1.0).elided;
            if !cut {
                line.allocate_ui_with_layout(vec2(room, at.height()), Layout::right_to_left(Align::Center), |ui| {
                    let shown = ui.add(egui::Label::new(tracked(words, 9.5, *colour)).truncate());
                    if let Some(tip) = tip {
                        shown.on_hover_text(tip);
                    }
                });
            }
        }
        line.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let words = RichText::new(&name).font(strong(name_size)).color(colour);
            if v.host && !v.counting && !matches!(slot.kind, SlotKind::Human { .. }) {
                let button = choice_words(ui, words);
                egui::Popup::menu(&button).id(Id::new(("mp_who", i))).width(312.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.choose_player(ui, v, i));
            } else {
                ui.add(egui::Label::new(words).truncate());
            }
        });
        if let (Some((words, colour, tip)), Some(said)) = (&sub, said) {
            let mut line = row(ui, said, false);
            let shown = line.add(egui::Label::new(tracked(words, 10.0, *colour)).truncate());
            if let Some(tip) = tip {
                shown.on_hover_text(tip);
            }
        }
    }

    /// What keeps the battle from starting for the person at `peer` (`name`): the battle's map, or
    /// the mod a seated computer player comes with, that they lack or have another version of; in a
    /// word, its colour, and told in full.
    fn alert(&self, peer: u8, name: &str) -> Option<(String, Color32, String)> {
        let map = self.state.map_status_of(peer);
        let (mods, mod_name) = self.state.computer_mods_of(peer);
        map_words(map)
            .map(|(words, colour)| (t(words).to_string(), colour, map_tip(name, map)))
            .or_else(|| computer_mod_words(mods, mod_name).map(|(words, colour)| (words, colour, computer_mod_tip(name, mods, mod_name))))
    }

    /// Seat `i`'s side, colour and team, in `at`: ours to choose, and the host's for its computers
    /// (the host also sets every team, and has its say over every other person); else said.
    fn choices(&mut self, ui: &mut Ui, v: &mut View, i: usize, at: Rect) {
        let me = self.me;
        // (The colours the seats have, for a click to pass over those taken.)
        let colours: Vec<(u8, bool)> = self.state.slots.iter().map(|s| (s.color, s.kind.plays())).collect();
        let slot = &mut self.state.slots[i];
        let person = match &slot.kind {
            SlotKind::Human { peer, .. } => Some(*peer),
            _ => None,
        };
        let own = person == Some(me);
        let editable = !v.counting && (own || v.host && person.is_none());
        let label = v.sides.iter().find(|s| s.key == slot.side).map_or(slot.side.clone(), |s| s.label.clone());
        let mut ui = row(ui, at, false);
        let ui = &mut ui;
        if !editable && (!v.host || v.counting) {
            let words = tf("{side} · {level}", &[("side", &label), ("level", &tf("Team {n}", &[("n", &(slot.team + 1))]))]);
            ui.add(egui::Label::new(RichText::new(words).font(body(13.0)).color(TEXT)).truncate());
            return;
        }
        // (Its team in full where the plate is wide enough for it.)
        let named = at.width() >= 300.0;
        let team_words = |team: u8| if named { tf("Team {n}", &[("n", &(team + 1))]) } else { tf("T{n}", &[("n", &(team + 1))]) };
        let team_width = if v.host { w::combo_width(ui, (0..super::MAX_SLOTS as u8).map(team_words), 50.0) } else { 34.0 };
        let others = v.host && person.is_some() && !own;
        let rest = 30.0 + 6.0 + team_width + if others { 6.0 + MORE } else { 0.0 } + 6.0;
        if editable {
            let width = w::combo_width(ui, v.sides.iter().map(|s| s.label.clone()), 70.0).min((at.width() - rest).max(60.0));
            egui::ComboBox::from_id_salt(("mp_side", i)).selected_text(&label).width(width).truncate().show_list(ui, |ui| {
                for s in &v.sides {
                    if ui.selectable_label(slot.side == s.key, &s.label).clicked() {
                        slot.side = s.key.clone();
                        v.changed = true;
                        v.mine |= own;
                    }
                }
            });
            if swatch(ui, team_color(slot.color)).on_hover_text(t("Click to change colour")).clicked() {
                slot.color = crate::palette::next_free_colour(slot.color, |c| colours.iter().enumerate().any(|(j, &(other, plays))| j != i && plays && other == c));
                v.changed = true;
                v.mine |= own;
            }
        } else {
            let width = (at.width() - rest + 36.0).max(40.0);
            ui.allocate_ui_with_layout(vec2(width.min(118.0), at.height()), Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(&label).font(body(13.0)).color(TEXT)).truncate());
            });
        }
        let mut high = w::CONTROL_HEIGHT;
        if v.host {
            let teams = egui::ComboBox::from_id_salt(("mp_team", i)).selected_text(team_words(slot.team)).width(team_width).show_list(ui, |ui| {
                for team in 0..super::MAX_SLOTS as u8 {
                    if ui.selectable_label(slot.team == team, tf("Team {n}", &[("n", &(team + 1))])).clicked() {
                        slot.team = team;
                        v.changed = true;
                    }
                }
            });
            high = teams.response.rect.height();
        } else {
            ui.add(egui::Label::new(RichText::new(tf("Team {n}", &[("n", &(slot.team + 1))])).font(body(13.0)).color(TEXT)).truncate());
        }
        // The host's say over another person: out of the lobby, or to watch. (As high as the list beside it.)
        if let Some(peer) = person.filter(|_| others) {
            let (glass, dots) = ui.allocate_exact_size(vec2(MORE, high), Sense::click());
            let (hot, down) = (if dots.hovered() { 1.0 } else { 0.0 }, dots.is_pointer_button_down_on());
            ui.painter().add(metal::slab(ui.ctx(), glass, metal::Slab::Plain, hot, down));
            let words = ui.painter().layout_no_wrap("⋯".to_string(), strong(16.0), STEEL);
            metal::slab_text(ui.painter(), glass.center(), words, metal::Slab::Plain.text(hot), down);
            w::focus_ring(ui, &dots, glass);
            let dots = dots.on_hover_cursor(egui::CursorIcon::PointingHand);
            egui::Popup::menu(&dots).show(|ui| {
                if ui.button(t("Move to the spectators")).clicked() {
                    v.requests.push(Request::Watch(peer, true));
                    ui.close();
                }
                if ui.button(RichText::new(t("Remove from the lobby")).color(RED)).clicked() {
                    v.requests.push(Request::Remove(peer));
                    ui.close();
                }
            });
            // (Three dots say nothing to a screen reader.)
            if let SlotKind::Human { name, .. } = &slot.kind {
                dots.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name}: {}", t("MORE"))));
            }
        }
    }

    /// The card opened from the name of a seat no person holds (the host's): who may sit there, or
    /// which computer player does, and how that one plays.
    fn choose_player(&mut self, ui: &mut Ui, v: &mut View, i: usize) {
        use ta_ai::{Difficulty, Persona};
        let Some(slot) = self.state.slots.get(i) else { return };
        let kind = slot.kind.clone();
        let bonus = seat_bonus(&kind);
        ui.spacing_mut().item_spacing.y = 3.0;
        for (to, words) in [(SlotKind::Open, n("Open seat")), (SlotKind::Closed, n("Closed")), (SlotKind::Ai { difficulty: 1, persona: 0, bonus }, crate::setup::REBORN_AI)] {
            let chosen = std::mem::discriminant(&kind) == std::mem::discriminant(&to);
            let computer = matches!(to, SlotKind::Ai { .. });
            let option = ui.selectable_label(chosen, t(words));
            let option = if computer { option.on_hover_text(t(crate::setup::REBORN_AI_HINT)) } else { option };
            if option.clicked() {
                if !chosen {
                    v.requests.push(Request::Kind(i, to));
                }
                // (A computer player's is not all there is to choose.)
                if !computer {
                    ui.close();
                }
            }
        }
        for offered in v.offered {
            let chosen = matches!(&kind, SlotKind::ModAi { mod_id, id, .. } if *mod_id == offered.mod_id && *id == offered.player.id);
            if ui.selectable_label(chosen, offered.name()).on_hover_text(offered.hint()).clicked() && !chosen {
                v.requests.push(Request::Kind(i, mod_seat(offered, bonus)));
            }
        }
        if !kind.computer() {
            return;
        }
        ui.add_space(4.0);
        panel::rule(ui);
        let caption = |ui: &mut Ui, words: &str, hint: &str| {
            let caption = ui.label(w::caption(words));
            if !hint.is_empty() {
                caption.on_hover_text(hint);
            }
        };
        let mut to = kind.clone();
        match &mut to {
            SlotKind::Ai { difficulty, persona, .. } => {
                caption(ui, "DIFFICULTY", t(crate::setup::DIFFICULTY_HINT));
                let mut level = super::ai_difficulty(*difficulty);
                w::segmented_fill(ui, &mut level, &[(Difficulty::Easy, "EASY"), (Difficulty::Normal, "NORMAL"), (Difficulty::Hard, "HARD")]);
                *difficulty = super::ai_difficulty_code(level);
                ui.add_space(6.0);
                let chosen = Persona::from_code(*persona).unwrap_or_default();
                chips(ui, |ui| {
                    for p in Persona::ALL {
                        if w::chip(ui, crate::setup::persona_name(p), p == chosen).on_hover_text(t(crate::setup::persona_hint(p))).clicked() {
                            *persona = p.code();
                        }
                    }
                });
                ui.add(egui::Label::new(RichText::new(t(crate::setup::persona_hint(chosen))).font(body(12.0)).color(STEEL)).wrap());
            }
            SlotKind::ModAi { mod_id, id, options, .. } => {
                if let Some(own) = v.offered.iter().find(|o| o.mod_id == *mod_id && o.player.id == *id) {
                    *options = own.player.settle(options);
                    for option in &own.player.options {
                        let Some(at) = options.iter().position(|(o, _)| *o == option.id) else { continue };
                        caption(ui, &upper(td(&option.name)), td(&option.description));
                        chips(ui, |ui| {
                            for choice in &option.choices {
                                if w::chip(ui, td(&choice.name), choice.id == options[at].1).clicked() {
                                    options[at].1 = choice.id.clone();
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }
                }
            }
            _ => {}
        }
        ui.add_space(6.0);
        caption(ui, "BONUS", t(crate::setup::BONUS_HINT));
        if let SlotKind::Ai { bonus, .. } | SlotKind::ModAi { bonus, .. } = &mut to {
            w::segmented_fill(ui, bonus, &ta_sim::AiBonus::ALL.map(|b| (b, crate::setup::bonus_name(b)))).on_hover_text(t(crate::setup::BONUS_HINT));
        }
        ui.add_space(2.0);
        if to != kind {
            v.requests.push(Request::Kind(i, to));
        }
    }

    /// Those who watch, their names in a line (ours brighter), each without the battle's map, or
    /// without a mod a seated computer player comes with, said so after it.
    fn watchers(&self, ui: &mut Ui) {
        let mut job = egui::text::LayoutJob::default();
        job.append(t("SPECTATORS"), 0.0, egui::TextFormat::simple(strong(11.5), STEEL));
        let mut tips = Vec::new();
        for (k, (peer, name)) in self.state.spectators.iter().enumerate() {
            job.append(if k > 0 { ", " } else { "  " }, 0.0, egui::TextFormat::simple(body(13.0), TEXT));
            job.append(name, 0.0, egui::TextFormat::simple(body(13.0), if *peer == self.me { CREAM_BRIGHT } else { TEXT }));
            if let Some((words, colour, tip)) = self.alert(*peer, name) {
                job.append(&format!(" · {words}"), 0.0, egui::TextFormat::simple(strong(10.5), colour));
                tips.push(tip);
            }
        }
        let line = ui.add(egui::Label::new(job).wrap());
        if !tips.is_empty() {
            line.on_hover_text(tips.join("\n"));
        }
    }
}

/// One line of a plate at `at`: laid out from the left, or from the right.
fn row(ui: &mut Ui, at: Rect, right: bool) -> Ui {
    let layout = if right { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    let mut row = ui.new_child(UiBuilder::new().id_salt(("mp_line", at.top() as i32)).max_rect(at).layout(layout));
    let spacing = row.spacing_mut();
    (spacing.item_spacing, spacing.interact_size.y, spacing.button_padding.y) = (vec2(6.0, 4.0), at.height().min(24.0), 2.0);
    row
}

/// How wide the button is that opens the host's say over a person.
const MORE: f32 = 38.0;

/// Chips in a row that wraps.
fn chips(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        add(ui);
    });
}

/// A plate: dark glass, its player's colour at its left edge and glowing in from there, a lamp down
/// its right edge, green once they are ready (`on`, 0 to 1).
fn backing(painter: &egui::Painter, rect: Rect, slot: &LobbySlot, own: bool, lit: bool, on: f32) {
    let inside = rect.shrink(1.0);
    if !slot.kind.plays() {
        painter.rect_filled(rect, 0.0, Color32::from_black_alpha(if lit { 60 } else { 44 }));
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0, if lit { LINE_HI } else { LINE }), StrokeKind::Inside);
        return;
    }
    let colour = team_color(slot.color);
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(92));
    let glow = Rect::from_min_max(inside.min, pos2(motion::lerp(inside.left(), inside.right(), 0.62 + 0.3 * on), inside.bottom()));
    painter.add(metal::hgrad(glow, colour.gamma_multiply(0.20 + 0.18 * on), Color32::TRANSPARENT));
    // (A little light along the top, as on glass.)
    painter.add(metal::vgrad(Rect::from_min_size(inside.min, vec2(inside.width(), inside.height() * 0.45)), Color32::from_white_alpha(if lit { 20 } else { 9 }), Color32::TRANSPARENT));
    painter.rect_filled(Rect::from_min_size(inside.min, vec2(4.0, inside.height())), CornerRadius::ZERO, colour);
    let lamp = Rect::from_min_max(pos2(inside.right() - 4.0, inside.top()), inside.max);
    painter.rect_filled(lamp, CornerRadius::ZERO, Color32::from_rgb(11, 37, 9).lerp_to_gamma(GREEN, on));
    if on > 0.0 {
        painter.add(metal::hgrad(Rect::from_min_max(pos2(lamp.left() - 26.0, inside.top()), pos2(lamp.left(), inside.bottom())), Color32::TRANSPARENT, GREEN.gamma_multiply(0.16 * on)));
    }
    let edge = if own { LIVE_DIM } else if lit { LINE_HI } else { LINE };
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, edge), StrokeKind::Inside);
}

/// A head and shoulders in `face`.
fn silhouette(painter: &egui::Painter, face: Rect, colour: Color32) {
    let painter = painter.with_clip_rect(face.intersect(painter.clip_rect()));
    let (c, s) = (face.center(), face.width());
    painter.circle_filled(c - vec2(0.0, s * 0.12), s * 0.17, colour);
    painter.circle_filled(c + vec2(0.0, s * 0.46), s * 0.34, colour);
}

/// The line two teams face each other across, in `rect`, and the VS on it.
fn versus(ui: &Ui, rect: Rect) {
    let painter = ui.painter();
    let c = rect.center();
    let r = (rect.height() * 0.5).min(17.0);
    for (from, to) in [(rect.top() + 2.0, c.y - r - 3.0), (c.y + r + 3.0, rect.bottom() - 2.0)] {
        if to > from {
            painter.vline(c.x, from..=to, Stroke::new(1.0, Color32::from_black_alpha(200)));
            painter.vline(c.x + 1.0, from..=to, Stroke::new(1.0, CREAM_DIM.gamma_multiply(0.6)));
        }
    }
    painter.circle_filled(c + vec2(0.0, 1.5), r + 1.5, Color32::from_black_alpha(130));
    painter.circle(c, r, Color32::from_rgb(15, 19, 13), Stroke::new(1.6, CREAM_DIM));
    painter.circle_stroke(c, r - 2.5, Stroke::new(1.0, Color32::from_black_alpha(150)));
    let words = w::fitted_galley(ui, |size| RichText::new(t("VS")).font(display(size)), 17.0, 2.0 * r - 8.0, 0.5);
    let at = c - words.size() / 2.0;
    painter.galley_with_override_text_color(at + vec2(0.0, 1.5), words.clone(), Color32::from_black_alpha(190));
    painter.galley_with_override_text_color(at, words, CREAM_BRIGHT);
}

/// The place for another seat: its outline, and what a click does.
fn place_for_more(ui: &mut Ui, rect: Rect) -> Response {
    let response = ui.interact(rect, Id::new("mp_add_seat"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t("+ ADD SEAT")));
    w::reveal_focus(ui, &response);
    let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.12);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_white_alpha((14.0 * hot) as u8));
    let ring = rect.shrink(1.0);
    let edge = LINE_HI.lerp_to_gamma(LIVE, hot);
    painter.extend(Shape::dashed_line(&[ring.left_top(), ring.right_top(), ring.right_bottom(), ring.left_bottom(), ring.left_top()], Stroke::new(1.0, edge), 6.0, 5.0));
    let words = w::fitted_galley(ui, |size| RichText::new(t("+ ADD SEAT")).font(strong(size)), 13.0, rect.width() - 24.0, 0.7);
    painter.galley_with_override_text_color(rect.center() - words.size() / 2.0, words, STEEL.lerp_to_gamma(CREAM_BRIGHT, hot));
    w::focus_ring(ui, &response, rect.shrink(3.0));
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Words that open a choice: an arrow after them, lit under the pointer.
fn choice_words(ui: &mut Ui, words: RichText) -> Response {
    let text = egui::WidgetText::from(words).into_galley(ui, Some(egui::TextWrapMode::Truncate), (ui.available_width() - 18.0).max(24.0), egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 18.0, text.size().y.max(18.0)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, text.text()));
    w::reveal_focus(ui, &response);
    let hot = response.hovered() || egui::Popup::is_id_open(ui.ctx(), response.id);
    if hot {
        ui.painter().rect_filled(rect.expand2(vec2(4.0, 1.0)), CornerRadius::ZERO, Color32::from_white_alpha(16));
    }
    let colour = if hot { CREAM_BRIGHT } else { CREAM };
    ui.painter().galley(pos2(rect.left(), rect.center().y - text.size().y / 2.0), text, TEXT);
    let c = pos2(rect.right() - 6.0, rect.center().y + 1.0);
    ui.painter().add(Shape::convex_polygon(vec![c + vec2(-4.5, -2.5), c + vec2(4.5, -2.5), c + vec2(0.0, 3.0)], colour, Stroke::NONE));
    w::focus_ring(ui, &response, rect);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A player's colour, to change at a click.
fn swatch(ui: &mut Ui, colour: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 22.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, true, t("Click to change colour")));
    w::reveal_focus(ui, &response);
    // (A bar of it, lit from above, in a frame of its own.)
    let edge = if response.hovered() { LIVE_BRIGHT } else { LINE_HI };
    ui.painter().rect(rect, 0.0, BG_DEEP, Stroke::new(1.0, edge), StrokeKind::Inside);
    ui.painter().add(metal::vgrad(rect.shrink(2.5), colour.lerp_to_gamma(Color32::WHITE, 0.12), colour.lerp_to_gamma(Color32::BLACK, 0.3)));
    w::focus_ring(ui, &response, rect);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A connection's bars (three, lit by how quick it is) and its milliseconds.
fn ping(ui: &mut Ui, ms: Option<u16>) {
    let words = ms.map_or_else(|| "—".to_string(), |ms| ms.to_string());
    let words = ui.painter().layout_no_wrap(words, strong(11.5), TEXT);
    let (rect, response) = ui.allocate_exact_size(vec2(20.0 + words.size().x, 18.0), Sense::hover());
    signal::bars(ui.painter(), rect, ms);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 19.0, rect.center().y - words.size().y / 2.0 + 0.5), words, if ms.is_some() { TEXT } else { STEEL_DIM });
    response.on_hover_text(match ms {
        Some(ms) => tf("{ms} ms to the host and back", &[("ms", &ms)]),
        None => t("Measuring…").to_string(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_net::MapStatus;

    fn seat(kind: SlotKind, team: u8) -> LobbySlot {
        LobbySlot { kind, side: "ARM".into(), color: team, ready: true, team, start: None }
    }
    fn person(peer: u8, team: u8) -> LobbySlot {
        seat(SlotKind::Human { peer, name: format!("P{peer}") }, team)
    }
    fn computer(team: u8) -> LobbySlot {
        seat(SlotKind::Ai { difficulty: 1, persona: 0, bonus: Default::default() }, team)
    }
    fn lobby(slots: Vec<LobbySlot>) -> Lobby {
        Lobby { slots, ..Default::default() }
    }
    fn teams(l: &Lobby) -> Vec<u8> {
        l.slots.iter().map(|s| s.team).collect()
    }

    /// Two teams stand facing each other, a column each, whatever the order of their seats; more
    /// teams, or one player against many, stand in the order of their seats; and the place for
    /// another seat is where that seat will stand.
    #[test]
    fn two_teams_stand_facing_each_other() {
        let duel = Places::of(&[person(0, 0), seat(SlotKind::Open, 1)], true);
        assert_eq!(duel, Places { seats: vec![(0, 0), (1, 0)], more: Some((0, 1)), rows: 1, facing: true });
        let pairs = Places::of(&[person(0, 0), person(1, 0), computer(1), computer(1), computer(1)], true);
        assert_eq!(pairs.seats, [(0, 0), (0, 1), (1, 0), (1, 1), (1, 2)]);
        assert_eq!((pairs.more, pairs.rows, pairs.facing), (Some((0, 2)), 3, true));
        let all = Places::of(&[person(0, 0), person(1, 1), computer(2)], true);
        assert_eq!(all, Places { seats: vec![(0, 0), (1, 0), (0, 1)], more: Some((1, 1)), rows: 2, facing: false });
        let mut horde = vec![person(0, 0)];
        horde.extend((0..7).map(|_| computer(1)));
        let horde = Places::of(&horde, false);
        assert_eq!((horde.rows, horde.facing, horde.more), (4, false, None), "one against seven stands in seat order");
        // A closed seat is on nobody's side.
        let closed = Places::of(&[person(0, 0), person(1, 1), seat(SlotKind::Closed, 5)], false);
        assert!(closed.facing);
        assert_eq!(closed.seats[2], (0, 1));
    }

    /// The three ways of dealing the teams: those who play as they always were, the open seats after
    /// them so that whoever sits down there falls into place, a closed one left alone; and how they
    /// stand is said in a word.
    #[test]
    fn the_teams_are_dealt_at_a_click() {
        let mut l = lobby(vec![person(0, 4), seat(SlotKind::Open, 9), person(1, 4), computer(4), seat(SlotKind::Closed, 7)]);
        Deal::TwoTeams.deal(&mut l, 10);
        assert_eq!(teams(&l), [0, 1, 1, 0, 7], "the two who play first, the open seat the smaller team's");
        assert_eq!(Deal::now(&l, 10), Some(Deal::TwoTeams));
        Deal::EachAlone.deal(&mut l, 10);
        assert_eq!(teams(&l), [0, 3, 1, 2, 7]);
        assert_eq!((Deal::now(&l, 10), standing(&l, 10)), (Some(Deal::EachAlone), "FREE FOR ALL".to_string()));
        Deal::PeopleAgainstComputers.deal(&mut l, 10);
        assert_eq!(teams(&l), [0, 0, 0, 1, 7]);
        assert_eq!(standing(&l, 10), "PEOPLE VS COMPUTERS");
        // The seats a map has no starts for are left as they are, and do not count.
        let mut l = lobby(vec![person(0, 0), person(1, 1), person(2, 2)]);
        Deal::TwoTeams.deal(&mut l, 2);
        assert_eq!(teams(&l), [0, 1, 2]);
        assert_eq!(standing(&l, 2), "1 V 1");
        assert!(!Deal::PeopleAgainstComputers.fits(&l, 2) && Deal::TwoTeams.fits(&l, 2));
        l.slots[2].team = 0;
        assert_eq!(standing(&l, 10), "TWO TEAMS");
        l.slots.push(person(3, 5));
        assert_eq!((Deal::now(&l, 10), standing(&l, 10)), (None, "TEAMS".to_string()));
    }

    /// What is said of a map or a mod someone lacks is said for spectators and players alike.
    #[test]
    fn a_person_without_the_map_is_told_apart() {
        assert_eq!(map_words(MapStatus::Ready), None);
        assert!(map_words(MapStatus::Missing).is_some_and(|(_, colour)| colour == RED));
    }
}
