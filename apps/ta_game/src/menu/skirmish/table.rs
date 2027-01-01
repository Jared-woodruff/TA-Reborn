//! The table of players: a row for each start the battlefield has, what there is to choose of each player in columns of
//! their own, every cell opening its list; the seats nobody has taken under them, each to be taken at a click; and at the
//! foot the usual match-ups, and what is still in the way of a battle.

use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{Color32, Galley, Id, Painter, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::{n, t, td, tf, upper};
use ta_ui::panel;
use ta_ui::screen::{self, WASH};
use ta_ui::sound::{self, UiSound};
use ta_ui::steel::{Lamp, Works};
use ta_ui::widgets as w;

use super::super::{Menu, Slot, SlotKind};
use super::plan::{COLUMNS, Plan};
use crate::mod_ai::Offered;
use crate::palette::team_color;
use crate::setup::{Assets, SideChoice};
use crate::theme::*;

// The columns, from the left.
const WHO: usize = 0;
const SIDE: usize = 1;
const COLOUR: usize = 2;
const TEAM: usize = 3;
const DIFFICULTY: usize = 4;
const CHARACTER: usize = 5;
const BONUS: usize = 6;
const CROSS: usize = 7;

/// What stands over each column, and what it is where the word does not say it all.
const HEADINGS: [(&str, &str); COLUMNS] = [
    (n("PLAYER"), ""), (n("SIDE"), ""), (n("COLOUR"), ""), (n("TEAM"), ""),
    (n("DIFFICULTY"), crate::setup::DIFFICULTY_HINT), (n("CHARACTER"), crate::setup::PERSONA_HINT), (n("BONUS"), crate::setup::BONUS_HINT), ("", ""),
];

/// The most a side of a match-up offered at a click (5 V 5: ten players, the most a battle has).
const MATCH_UPS: usize = 5;

/// What came of a row this frame.
enum Did {
    Nothing,
    /// Its cross was pressed: the seat goes.
    Removed,
    /// Made the player's (the player's seat before, a computer's).
    MadeYours,
    /// It takes this colour, and whoever has it the colour it had.
    Colour(u8),
}

/// A match-up at a click.
#[derive(Clone, Copy, PartialEq)]
enum Fight {
    /// So many against as many.
    Even(usize),
    /// Everyone on a team of their own.
    Alone,
    /// The player against all the others.
    Against,
}

/// The words of a row are so tall: names, and what is chosen.
struct Lettering {
    name: f32,
    value: f32,
}

impl Lettering {
    fn of(plan: &Plan) -> Lettering {
        let of = |small, large, share: f32| screen::by(plan.weight, small, large).min(plan.row * share);
        Lettering { name: of(15.0, 21.0, 0.62), value: of(13.0, 16.5, 0.52) }
    }
}

impl Menu {
    /// How many rows the table has: one for each start of the battlefield.
    pub(super) fn rows(&self, assets: &Assets) -> usize {
        self.seats_room(assets).clamp(2, 10)
    }

    /// The table. `hot`: the seat pointed at last frame, on its row or on the map, which both show; `hot_now`: now.
    pub(super) fn table(&mut self, ui: &mut Ui, assets: &Assets, plan: &Plan, sides: &[SideChoice], hot: Option<usize>, hot_now: &mut Option<usize>) {
        headings(ui, plan);
        plan.table.glass(ui);
        let (room, rows) = (self.seats_room(assets), self.rows(assets));
        let shown = self.slots.len().min(rows);
        let view = plan.table.view();
        let seen = Rect::from_x_y_ranges(view.x_range(), view.min.y..=plan.rows.max.y);
        let mut own = ui.new_child(UiBuilder::new().id(Id::new("skirmish_rows")).max_rect(seen));
        own.shrink_clip_rect(seen);
        let mut did = (0, Did::Nothing);
        for k in 0..(plan.rows.height() / plan.row - 0.01).ceil().max(0.0) as usize {
            // (The first goes up to the steel over it.)
            let line = Rect::from_x_y_ranges(view.x_range(), plan.row(k).y_range());
            let line = if k == 0 { line.with_min_y(view.min.y) } else { line };
            if k + 1 < rows {
                own.painter().hline(line.x_range(), line.max.y, Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 150, 90, 43)));
            }
            if k < shown {
                let mine = self.slots[k].kind == SlotKind::Human;
                let pointed = own.rect_contains_pointer(line);
                if pointed {
                    *hot_now = Some(k);
                }
                let light = if mine { 0.30 } else { 0.0 } + if pointed || hot == Some(k) { 0.13 } else { 0.0 };
                if light > 0.0 {
                    own.painter().rect_filled(line, 0.0, WASH.gamma_multiply(light));
                }
                match self.seat(&mut own, assets, plan, k, shown, sides) {
                    Did::Nothing => {}
                    done => did = (k, done),
                }
            } else if k < rows && self.slots.len() < room && open_seat(&mut own, plan, k, k == shown) {
                self.slots.push(super::new_seat(&self.slots));
            }
        }
        match did {
            (_, Did::Nothing) => {}
            (k, Did::Removed) => {
                self.slots.remove(k);
            }
            (k, Did::MadeYours) => {
                // (The only seat of its kind.)
                for (i, slot) in self.slots.iter_mut().enumerate() {
                    if i != k && slot.kind == SlotKind::Human {
                        slot.kind = SlotKind::AiNormal;
                    }
                }
            }
            (k, Did::Colour(to)) => {
                let had = self.slots[k].color;
                if let Some(other) = self.slots.iter_mut().take(shown).find(|s| s.color == to) {
                    other.color = had;
                }
                self.slots[k].color = to;
            }
        }
        self.strip(ui, assets, plan, room);
        // (Its columns' names stand right over it.)
        plan.table.bolted(ui, |works| {
            let (path, foot) = (plan.table.path, plan.strip.min.y);
            works.divider_across(foot, path.min.x, path.max.x);
            for x in &plan.cuts[1..COLUMNS] {
                works.divider(*x, path.min.y, foot);
            }
        });
    }

    /// Row `k` of the `shown` taken: who plays it, their side, their colour and their team; how well a computer player
    /// plays and how, and its bonus; and a cross to take it away.
    fn seat(&mut self, ui: &mut Ui, assets: &Assets, plan: &Plan, k: usize, shown: usize, sides: &[SideChoice]) -> Did {
        let mut did = Did::Nothing;
        let offered = crate::mod_ai::on_offer(assets);
        let lettering = Lettering::of(plan);
        // Who has which colour and is on which team, by their place in the table.
        let others: Vec<(u8, u8)> = self.slots.iter().take(shown).map(|s| (s.color, s.team)).collect();
        let ours = self.slots.iter().take(shown).find(|s| s.kind == SlotKind::Human).map(|s| s.team);
        let slot = &mut self.slots[k];
        let mine = slot.kind == SlotKind::Human;
        let (name, small) = named(ui, slot, ours);

        // Who plays it.
        let (rect, response) = cell(ui, plan, k, WHO, &[&name, small]);
        let (left, room) = (rect.min.x + plan.inset(), rect.width() - 2.0 * plan.inset());
        let small = (!small.is_empty()).then(|| w::galley(ui, RichText::new(small).font(value(lettering.value))));
        let aside = small.as_ref().map_or(0.0, |small| small.size().x + 0.6 * lettering.name);
        let words = w::fitted_letters(ui, |size| RichText::new(&name).font(strong(size)), lettering.name, lettering.name * 0.05, (room - aside).max(1.0), 0.72);
        let at = screen::level_with(&words, left, rect.center().y);
        if let Some(small) = small {
            let beside = screen::level_with(&small, left + words.size().x + 0.6 * lettering.name, rect.center().y);
            screen::lettered(ui, beside, small, STEEL);
        }
        screen::lettered(ui, at, words, if mine { CREAM_BRIGHT } else { CREAM });
        if let Some(to) = list(&response, 330.0, |ui| who_list(ui, slot, offered)).flatten() {
            match to {
                Who::You => {
                    slot.kind = SlotKind::Human;
                    did = Did::MadeYours;
                }
                Who::Reborn => slot.kind = SlotKind::AiNormal,
                Who::Mod(o) => {
                    slot.kind = SlotKind::ModAi;
                    slot.computer = Some(offered[o].seat());
                }
            }
        }

        // Their side: its sign, where it is one of TA's, and its name.
        slot.side = slot.side.min(sides.len().saturating_sub(1));
        if let Some(side) = sides.get(slot.side) {
            let (rect, response) = cell(ui, plan, k, SIDE, &[&side.label]);
            let (mut left, mut room) = (rect.min.x + plan.inset(), rect.width() - 2.0 * plan.inset());
            if let Some(sign) = ta_ui::faction::of_side(&side.key) {
                let tall = (plan.row * 0.6).min(24.0);
                ta_ui::faction::paint(&faded(ui, 0.85), Rect::from_center_size(pos2(left + tall / 2.0, rect.center().y), Vec2::splat(tall)), sign);
                (left, room) = (left + tall + 6.0, room - tall - 6.0);
            }
            let words = w::fitted_letters(ui, |size| RichText::new(&side.label).font(strong(size)), lettering.name * 0.92, lettering.name * 0.04, room.max(1.0), 0.7);
            screen::lettered(ui, screen::level_with(&words, left, rect.center().y), words, CREAM);
            let wide = w::combo_width(ui, sides.iter().map(|s| s.label.clone()), 150.0) + 16.0;
            let to = list(&response, wide, |ui| {
                sides.iter().enumerate().filter(|(i, side)| panel::choice(ui, &side.label, "", None, *i == slot.side).clicked()).map(|(i, _)| i).last()
            });
            slot.side = to.flatten().unwrap_or(slot.side);
        }

        // Their colour, their number on the map on it.
        let (rect, response) = cell(ui, plan, k, COLOUR, &[&(k + 1).to_string()]);
        let size = vec2((rect.width() - 2.0 * plan.inset()).clamp(20.0, 64.0), (plan.row * 0.48).clamp(13.0, 20.0));
        swatch(ui.painter(), Rect::from_center_size(rect.center(), size), team_color(slot.color), Some(k + 1));
        if let Some(to) = list(&response, 5.0 * 48.0, |ui| colour_list(ui, slot.color, &others)).flatten() {
            did = Did::Colour(to);
        }
        response.on_hover_text(t("Click to change colour"));

        // Their team.
        let (rect, response) = cell(ui, plan, k, TEAM, &[&(slot.team + 1).to_string()]);
        let words = w::galley(ui, RichText::new((slot.team + 1).to_string()).font(strong(lettering.name)));
        screen::lettered(ui, screen::level_with(&words, rect.center().x - words.size().x / 2.0, rect.center().y), words, CREAM);
        if let Some(to) = list(&response, 5.0 * 48.0, |ui| team_list(ui, slot.team, &others)).flatten() {
            slot.team = to;
        }

        if slot.kind.is_computer() {
            let own = offered.iter().find(|o| slot.played_by(o));
            if let Some((level, name)) = difficulty(slot, own) {
                let (rect, response) = cell(ui, plan, k, DIFFICULTY, &[&name]);
                let (left, room) = (rect.min.x + plan.inset(), rect.width() - 2.0 * plan.inset());
                // (Three lights before the word, one, two or all of them on, where they leave the longest of its words
                // room: before all of a column or none.)
                let lights = vec2(17.0, (plan.row * 0.42).clamp(9.0, 15.0));
                let set = |words: &str, size: f32| w::galley(ui, RichText::new(words).font(value(size)));
                let longest = levels(own).iter().map(|words| set(words, lettering.value).size().x).fold(1.0, f32::max);
                let share = (room - lights.x - 6.0) / longest;
                let beside = level.filter(|_| share >= 0.85);
                let words = match beside {
                    Some(_) => set(&name, lettering.value * share.min(1.0)),
                    None => w::fitted_galley(ui, |size| RichText::new(&name).font(value(size)), lettering.value, room, 0.75),
                };
                if let Some(level) = beside {
                    let mut works = Works::new(ui.ctx(), 1.0);
                    works.lamps(Rect::from_min_size(pos2(left, rect.center().y - lights.y / 2.0), lights), 3, level as f32, Lamp::Green);
                    ui.painter().add(works.done());
                }
                let at = screen::level_with(&words, left + if beside.is_some() { lights.x + 6.0 } else { 0.0 }, rect.center().y);
                screen::lettered(ui, at, words, ON_GLASS);
                if let Some(to) = list(&response, 320.0, |ui| difficulty_list(ui, slot, own)).flatten() {
                    to.give(slot);
                }
                response.on_hover_text(t(crate::setup::DIFFICULTY_HINT));
            }
            if let Some((name, about)) = character(slot, own) {
                let (rect, response) = cell(ui, plan, k, CHARACTER, &[&name]);
                chosen(ui, plan, rect, &name, lettering.value, ON_GLASS);
                character_list(&response, slot, own);
                response.on_hover_text(about);
            }
            let bonus = t(crate::setup::bonus_name(slot.bonus)).to_owned();
            let (rect, response) = cell(ui, plan, k, BONUS, &[&if slot.bonus.any() { bonus.clone() } else { t("No bonus").to_owned() }]);
            if slot.bonus.any() { chosen(ui, plan, rect, &bonus, lettering.value, LIVE_BRIGHT) } else { chosen(ui, plan, rect, "–", lettering.value, STEEL_DIM) };
            if let Some(to) = list(&response, 320.0, |ui| bonus_list(ui, slot.bonus)).flatten() {
                slot.bonus = to;
            }
            response.on_hover_text(t(crate::setup::BONUS_HINT));
        }
        if shown > 2 && !mine {
            let rect = plan.cell(k, CROSS, CROSS + 1);
            let response = ui.interact(rect, Id::new(("skirmish_seat", k, CROSS)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{}: {name}", t("Take this player away"))));
            let hot = screen::heat(ui, &response);
            ui.painter().add(screen::wash(rect, hot));
            w::paint_glyph(ui.painter(), w::Glyph::Close, rect.center() + vec2(1.0, 1.0), 0.9, Color32::from_black_alpha(190));
            w::paint_glyph(ui.painter(), w::Glyph::Close, rect.center(), 0.9, STEEL_DIM.lerp_to_gamma(CREAM_BRIGHT, hot));
            w::focus_ring(ui, &response, rect.shrink(4.0));
            if response.clicked() {
                sound::play(ui.ctx(), UiSound::Button);
                did = Did::Removed;
            }
            response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t("Take this player away"));
        }
        did
    }

    /// The table's foot: the match-ups at a click (one against one up to five against five, as many as the map has room
    /// for; everyone for themselves; the player against the rest), each lit while the seats are so; and at its right what
    /// is in the way of a battle, or who waits for a larger map.
    fn strip(&mut self, ui: &mut Ui, assets: &Assets, plan: &Plan, room: usize) {
        const APART: f32 = 6.0;
        const TALL: f32 = 26.0;
        let view = plan.table.view();
        let strip = Rect::from_x_y_ranges(view.min.x + plan.inset()..=view.max.x - plan.inset(), plan.strip.min.y + 2.0..=plan.strip.max.y);
        let middle = strip.center().y;
        let shown = self.slots.len().min(room.max(2));
        let waiting = self.slots.len().saturating_sub(room.max(2));
        let told = match self.hindrance(assets) {
            Some(why) => Some((t(why).to_owned(), RED)),
            None if waiting > 0 => Some((tf("{n} more set up, for a larger map", &[("n", &waiting)]), STEEL)),
            None => None,
        };
        let told = told.map(|(words, colour)| (w::fitted_galley(ui, |size| RichText::new(&words).font(body(size)), 13.5, strip.width() * 0.55, 0.8), words, colour));

        let words = |fight: Fight| match fight {
            Fight::Even(side) => tf("{n} V {n}", &[("n", &side)]),
            Fight::Alone => t("FREE FOR ALL").to_owned(),
            Fight::Against => t("YOU VS ALL").to_owned(),
        };
        let mut fights: Vec<(Fight, String, f32)> = (1..=MATCH_UPS.min(room / 2)).map(Fight::Even).chain([Fight::Alone, Fight::Against].into_iter().filter(|_| room > 2)).map(|fight| {
            let words = words(fight);
            let wide = w::galley(ui, RichText::new(&words).font(strong(12.5))).size().x + 34.0;
            (fight, words, wide)
        }).collect();
        // (Those there is no room for go, the largest first.)
        let free = strip.width() - told.as_ref().map_or(0.0, |(told, ..)| told.size().x + 20.0);
        while fights.len() > 1 && fights.iter().map(|(.., wide)| wide + APART).sum::<f32>() - APART > free {
            let largest = fights.iter().rposition(|(fight, ..)| matches!(fight, Fight::Even(side) if *side > 1)).unwrap_or(fights.len() - 1);
            fights.remove(largest);
        }
        let now = matched(&self.slots[..shown]);
        let me = self.slots[..shown].iter().any(|s| s.kind == SlotKind::Human);
        let (mut at, mut chosen) = (strip.min.x, None);
        for (fight, words, wide) in fights {
            let rect = Rect::from_min_size(pos2(at, middle - TALL / 2.0), vec2(wide, TALL));
            at += wide + APART;
            let id = Id::new(("skirmish_fight", match fight { Fight::Even(side) => side, Fight::Alone => 100, Fight::Against => 101 }));
            let hint = match fight {
                Fight::Even(side) => tf("{n} against {n}: you and your allies against the computers", &[("n", &side)]),
                Fight::Alone => t("Everyone on a team of their own").to_owned(),
                Fight::Against => t("Every computer player on one team against you").to_owned(),
            };
            let pressed = screen::placed(ui, id, rect, |ui| {
                let chip = ui.add_enabled(me || fight != Fight::Against, |ui: &mut Ui| w::chip(ui, &words, now == Some(fight)));
                chip.on_hover_text(hint).on_disabled_hover_text(t("One of the seats must be yours (You)")).clicked()
            });
            if pressed {
                chosen = Some(fight);
            }
        }
        match chosen {
            Some(Fight::Even(side)) => super::match_up(&mut self.slots, side),
            Some(Fight::Alone) => super::everyone_alone(&mut self.slots[..shown]),
            Some(Fight::Against) => super::you_against_all(&mut self.slots[..shown]),
            None => {}
        }
        if let Some(map) = assets.selectable_maps.get(self.selected_map).filter(|_| chosen.is_some()) {
            self.with_starts(assets, &map.name, room, crate::setup::bring_allies_together);
        }
        if let Some((told, words, colour)) = told {
            let at = screen::level_with(&told, strip.max.x - told.size().x, middle);
            let response = ui.interact(Rect::from_min_size(at, told.size()), Id::new("skirmish_told"), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &words));
            let cut = told.elided;
            screen::lettered(ui, at, told, colour);
            if cut {
                response.on_hover_text(words);
            }
        }
    }

    /// What is in the way of a battle as it is set up, if anything (through `t`).
    pub(super) fn hindrance(&self, assets: &Assets) -> Option<&'static str> {
        if assets.selectable_maps.is_empty() {
            return Some(n("Activate a map in the launcher before starting a new battle."));
        }
        let seats = &self.slots[..self.slots.len().min(self.seats_room(assets))];
        let teams: std::collections::BTreeSet<u8> = seats.iter().map(|s| s.team).collect();
        if seats.len() < 2 || seats.iter().filter(|s| s.kind == SlotKind::Human).count() > 1 {
            Some(n("Need at least two players and at most one human."))
        } else if teams.len() < 2 {
            Some(n("Everyone is on one team: nobody to fight."))
        } else {
            None
        }
    }
}

/// Which match-up `seats` are, if it is one of those at a click.
fn matched(seats: &[Slot]) -> Option<Fight> {
    let mut teams: Vec<(u8, usize)> = Vec::new();
    for s in seats {
        match teams.iter_mut().find(|(team, _)| *team == s.team) {
            Some((_, count)) => *count += 1,
            None => teams.push((s.team, 1)),
        }
    }
    let ours = seats.iter().find(|s| s.kind == SlotKind::Human).map(|s| s.team);
    match teams[..] {
        [(_, a), (_, b)] if a == b => Some(Fight::Even(a)),
        [_, _] if seats.len() >= 3 && teams.iter().any(|&(team, count)| Some(team) == ours && count == 1) => Some(Fight::Against),
        _ if seats.len() >= 3 && teams.len() == seats.len() => Some(Fight::Alone),
        _ => None,
    }
}

/// The words over the table's columns, each over what stands under it.
fn headings(ui: &mut Ui, plan: &Plan) {
    let size = screen::by(plan.weight, 11.5, 15.5);
    for (column, (heading, hint)) in HEADINGS.into_iter().enumerate().filter(|(_, (heading, _))| !heading.is_empty()) {
        let rect = plan.cell(0, column, column + 1);
        let room = plan.cuts[column + 1] - plan.cuts[column] - 7.0;
        let words = w::fitted_letters(ui, |size| RichText::new(t(heading)).font(strong(size)), size, size * 0.13, room, 0.7);
        let left = if matches!(column, COLOUR | TEAM) { rect.center().x - words.size().x / 2.0 } else { rect.min.x + plan.inset() };
        let at = screen::standing_on(&words, left, plan.headings);
        let response = ui.interact(Rect::from_min_size(at, words.size()), Id::new(("skirmish_heading", column)), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, t(heading)));
        screen::lettered(ui, at, words, CREAM);
        if !hint.is_empty() {
            response.on_hover_text(t(hint));
        }
    }
}

/// A seat nobody has taken, in row `k`: a click (true) seats a computer player there. The `first` of them says so.
fn open_seat(ui: &mut Ui, plan: &Plan, k: usize, first: bool) -> bool {
    let rect = plan.cell(k, WHO, COLUMNS);
    let response = ui.interact(rect, Id::new(("skirmish_open", k)), Sense::click());
    let words = t(if first { n("Open: add a computer player") } else { n("Open seat") });
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t("Open: add a computer player")));
    let hot = screen::heat(ui, &response);
    ui.painter().add(screen::wash(rect, hot));
    let words = w::fitted_galley(ui, |size| RichText::new(words).font(value(size)), Lettering::of(plan).value, plan.cell(k, WHO, SIDE).width() - 2.0 * plan.inset(), 0.75);
    screen::lettered(ui, screen::level_with(&words, rect.min.x + plan.inset(), rect.center().y), words, CREAM_DIM.lerp_to_gamma(CREAM_BRIGHT, hot));
    w::focus_ring(ui, &response, rect.shrink(4.0));
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::Button);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The cell of row `k` in `column`, lit while it is looked at or its list is open, a small arrow at its right then:
/// where it is, and its answer. `says`: what it is set to, for a screen reader.
fn cell(ui: &mut Ui, plan: &Plan, k: usize, column: usize, says: &[&str]) -> (Rect, Response) {
    let rect = plan.cell(k, column, column + 1);
    let response = ui.interact(rect, Id::new(("skirmish_seat", k, column)), Sense::click());
    response.widget_info(|| {
        let says: Vec<&str> = says.iter().copied().filter(|says| !says.is_empty()).collect();
        WidgetInfo::labeled(WidgetType::ComboBox, true, format!("{} {}: {}", t(HEADINGS[column].0), k + 1, says.join(", ")))
    });
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::Button);
    }
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let hot = if open { 1.0 } else { screen::heat(ui, &response) };
    if hot > 0.0 {
        ui.painter().add(screen::wash(rect, hot));
        let c = pos2(rect.max.x - 7.0, rect.center().y);
        ui.painter().add(Shape::convex_polygon(vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 3.0)], CREAM.gamma_multiply(hot), Stroke::NONE));
    }
    w::focus_ring(ui, &response, rect.shrink(4.0));
    (rect, response.on_hover_cursor(egui::CursorIcon::PointingHand))
}

/// What is chosen in a cell at `rect`, at its left.
fn chosen(ui: &Ui, plan: &Plan, rect: Rect, words: &str, size: f32, colour: Color32) {
    let words: Arc<Galley> = w::fitted_galley(ui, |size| RichText::new(words).font(value(size)), size, rect.width() - 2.0 * plan.inset(), 0.75);
    screen::lettered(ui, screen::level_with(&words, rect.min.x + plan.inset(), rect.center().y), words, colour);
}

/// The list the cell `response` opens, `wide` across, while it is open.
fn list<R>(response: &Response, wide: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let shown = egui::Popup::menu(response).width(wide).show(|ui| {
        ui.set_width(wide);
        ui.spacing_mut().item_spacing.y = 2.0;
        add(ui)
    });
    shown.map(|shown| shown.inner)
}

/// Who plays a seat, as its row names them, and a word more: the player by their commander's name, a computer player by
/// its own, an ally of the player's (`ours`, their team) as that.
fn named(ui: &Ui, slot: &Slot, ours: Option<u8>) -> (String, &'static str) {
    if slot.kind == SlotKind::Human {
        return match ta_ui::profiles::current(ui.ctx()).map(|profile| profile.name).filter(|name| !name.trim().is_empty()) {
            Some(name) => (name.to_uppercase(), t("You")),
            None => (upper(t("You")), ""),
        };
    }
    (upper(&slot.label()), if ours == Some(slot.team) { t("Ally") } else { "" })
}

/// `ui`'s painter, `by` as strong.
fn faded(ui: &Ui, by: f32) -> Painter {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(by);
    painter
}

/// A player's colour on their row, a plate lit from above: `number`, their place's on the map, on it.
fn swatch(painter: &Painter, rect: Rect, colour: Color32, number: Option<usize>) {
    let rect = rect.round_to_pixels(painter.pixels_per_point());
    painter.add(ta_ui::metal::vgrad(rect, colour.lerp_to_gamma(Color32::WHITE, 0.16), colour.lerp_to_gamma(Color32::BLACK, 0.36)));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
    painter.rect_stroke(rect.expand(1.0), 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(190, 200, 160, 74)), StrokeKind::Outside);
    if let Some(number) = number {
        let words = painter.layout_no_wrap(number.to_string(), strong((rect.height() * 0.78).max(10.0)), crate::map_preview::numeral_on(colour));
        let at = screen::level_with(&words, rect.center().x - words.size().x / 2.0, rect.center().y);
        painter.galley(at, words, crate::map_preview::numeral_on(colour));
    }
}

// ---- The lists ------------------------------------------------------------------------------------------------------

/// Who may play a seat: the player, TA Reborn's own computer player, or one of those the mods bring (its place among
/// them).
#[derive(Clone, Copy)]
enum Who {
    You,
    Reborn,
    Mod(usize),
}

fn who_list(ui: &mut Ui, slot: &Slot, offered: &[Offered]) -> Option<Who> {
    let mut to = None;
    let (mine, reborn) = (slot.kind == SlotKind::Human, slot.kind.difficulty().is_some());
    if panel::choice(ui, t("You"), t("You play it yourself. With every seat a computer's, you watch."), None, mine).clicked() && !mine {
        to = Some(Who::You);
    }
    // (Chosen again, it keeps its difficulty.)
    if panel::choice(ui, t(crate::setup::REBORN_AI), t(crate::setup::REBORN_AI_HINT), None, reborn).clicked() && !reborn {
        to = Some(Who::Reborn);
    }
    for (k, o) in offered.iter().enumerate() {
        let on = slot.played_by(o);
        let (name, from) = (o.name(), td(&o.mod_name));
        let tag = (name != from).then(|| upper(from));
        if panel::choice(ui, &name, td(o.player.description.trim()), tag.as_deref(), on).clicked() && !on {
            to = Some(Who::Mod(k));
        }
    }
    to
}

/// A cell of a list laid out in rows of five, `said` by a screen reader: lit while it is looked at, framed while it is the
/// one chosen (`on`).
fn tile(ui: &mut Ui, said: &str, on: bool) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(vec2(46.0, 34.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, on, said));
    let hot = screen::heat(ui, &response);
    if on || hot > 0.0 {
        ui.painter().rect_filled(rect, 0.0, WASH.gamma_multiply(if on { 0.75 } else { 0.5 * hot }));
    }
    if on {
        ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.5, LIVE), StrokeKind::Inside);
    }
    w::focus_ring(ui, &response, rect.shrink(4.0));
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::Toggle);
    }
    (rect, response.on_hover_cursor(egui::CursorIcon::PointingHand))
}

/// Ten things in two rows of five: the one pressed.
fn five_by_two(ui: &mut Ui, mut add: impl FnMut(&mut Ui, u8) -> bool) -> Option<u8> {
    let mut to = None;
    for row in 0..2u8 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for k in row * 5..(row + 1) * 5 {
                if add(ui, k) {
                    to = Some(k);
                }
            }
        });
    }
    to
}

/// The ten colours, each with the number of who has it (`others`: everyone's colour and team).
fn colour_list(ui: &mut Ui, now: u8, others: &[(u8, u8)]) -> Option<u8> {
    five_by_two(ui, |ui, colour| {
        let holder = others.iter().position(|(c, _)| *c == colour);
        let said = holder.map_or_else(|| tf("Colour {n}", &[("n", &(colour + 1))]), |k| tf("Colour {n}, player {k}'s", &[("n", &(colour + 1)), ("k", &(k + 1))]));
        let (rect, response) = tile(ui, &said, colour == now);
        swatch(ui.painter(), rect.shrink2(vec2(8.0, 8.0)), team_color(colour), holder.map(|k| k + 1));
        let response = if holder.is_some() && colour != now { response.on_hover_text(t("Theirs now: the two of you swap colours.")) } else { response };
        response.clicked() && colour != now
    })
}

/// The ten teams, each with the colours of those on it.
fn team_list(ui: &mut Ui, now: u8, others: &[(u8, u8)]) -> Option<u8> {
    five_by_two(ui, |ui, team| {
        let (rect, response) = tile(ui, &tf("Team {n}", &[("n", &(team + 1))]), team == now);
        let words = w::galley(ui, RichText::new((team + 1).to_string()).font(strong(17.0)));
        screen::lettered(ui, screen::level_with(&words, rect.center().x - words.size().x / 2.0, rect.center().y - 3.0), words, CREAM);
        let on: Vec<u8> = others.iter().filter(|(_, t)| *t == team).map(|(c, _)| *c).collect();
        let step = (30.0 / on.len().max(1) as f32).min(7.0);
        for (i, colour) in on.iter().enumerate() {
            let x = rect.center().x + (i as f32 - (on.len() as f32 - 1.0) / 2.0) * step;
            let mark = Rect::from_center_size(pos2(x, rect.max.y - 6.0), vec2((step - 1.5).max(1.5), 5.0));
            ui.painter().rect_filled(mark.expand(0.75), 0.0, Color32::from_black_alpha(200));
            ui.painter().rect_filled(mark, 0.0, team_color(*colour));
        }
        response.clicked() && team != now
    })
}

/// The option of a mod's computer player that says how well it plays, by its place among them.
fn level_option(own: &Offered) -> Option<usize> {
    own.player.options.iter().position(|o| o.id.eq_ignore_ascii_case("difficulty") || o.id.eq_ignore_ascii_case("level"))
}

/// The choice made in `slot` for the option at `at` of the computer player `own`, by its place among its choices.
fn chosen_of(slot: &Slot, own: &Offered, at: usize) -> Option<usize> {
    let option = own.player.options.get(at)?;
    let made = slot.computer.as_ref().and_then(|m| m.options.iter().find(|(o, _)| *o == option.id)).map_or(&option.default, |(_, choice)| choice);
    option.choices.iter().position(|c| c.id == *made).or_else(|| option.choices.iter().position(|c| c.id == option.default))
}

/// How well the computer player in `slot` plays: how many of three lights that is (where it is one of three), and its
/// word. None for one that has no such choice.
fn difficulty(slot: &Slot, own: Option<&Offered>) -> Option<(Option<usize>, String)> {
    if let Some(d) = slot.kind.difficulty() {
        let level = match d { ta_ai::Difficulty::Easy => 1, ta_ai::Difficulty::Normal => 2, ta_ai::Difficulty::Hard => 3 };
        return Some((Some(level), t(crate::setup::difficulty_name(d)).to_owned()));
    }
    let own = own?;
    let at = level_option(own)?;
    let (option, made) = (&own.player.options[at], chosen_of(slot, own, at)?);
    Some(((option.choices.len() == 3).then_some(made + 1), td(&option.choices[made].name).to_owned()))
}

/// Every word a difficulty may have: TA Reborn's own computer player's, or those of the mod's computer player `own`.
fn levels(own: Option<&Offered>) -> Vec<String> {
    use ta_ai::Difficulty;
    match own.and_then(|own| level_option(own).map(|at| &own.player.options[at])) {
        Some(option) => option.choices.iter().map(|choice| td(&choice.name).to_owned()).collect(),
        None => [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard].map(|d| t(crate::setup::difficulty_name(d)).to_owned()).into(),
    }
}

/// Another difficulty: TA Reborn's own computer player's, or the choice `choice` of a mod's for its option `option`.
enum Level {
    Own(ta_ai::Difficulty),
    Of { option: String, choice: String },
}

impl Level {
    fn give(self, slot: &mut Slot) {
        match self {
            Level::Own(difficulty) => slot.kind = SlotKind::computer(difficulty),
            Level::Of { option, choice } => choose(slot, &option, choice),
        }
    }
}

/// `choice` made for the option `option` of the mod's computer player in `slot`.
fn choose(slot: &mut Slot, option: &str, choice: String) {
    let Some(computer) = &mut slot.computer else { return };
    match computer.options.iter_mut().find(|(o, _)| o == option) {
        Some((_, made)) => *made = choice,
        None => computer.options.push((option.to_owned(), choice)),
    }
}

fn difficulty_list(ui: &mut Ui, slot: &Slot, own: Option<&Offered>) -> Option<Level> {
    use ta_ai::Difficulty;
    let mut to = None;
    if let Some(now) = slot.kind.difficulty() {
        for (difficulty, about) in [
            (Difficulty::Easy, n("Slow to build up, gentle attacks: for learning.")),
            (Difficulty::Normal, n("A fair fight.")),
            (Difficulty::Hard, n("Builds up fast, attacks in force and climbs the tech tree.")),
        ] {
            if panel::choice(ui, t(crate::setup::difficulty_name(difficulty)), t(about), None, difficulty == now).clicked() && difficulty != now {
                to = Some(Level::Own(difficulty));
            }
        }
        return to;
    }
    let own = own?;
    let at = level_option(own)?;
    let (option, now) = (&own.player.options[at], chosen_of(slot, own, at));
    for (k, choice) in option.choices.iter().enumerate() {
        if panel::choice(ui, td(&choice.name), "", None, Some(k) == now).clicked() && Some(k) != now {
            to = Some(Level::Of { option: option.id.clone(), choice: choice.id.clone() });
        }
    }
    to
}

/// How the computer player in `slot` plays, in a word or two, and what that is: TA Reborn's own by its persona; a mod's by
/// what is chosen for its options but its difficulty (the first of them, and what else is not as the mod has it).
fn character(slot: &Slot, own: Option<&Offered>) -> Option<(String, String)> {
    if slot.kind.difficulty().is_some() {
        let words = t(crate::setup::persona_name(slot.persona)).to_owned();
        return Some((words, format!("{}\n\n{}", t(crate::setup::PERSONA_HINT), t(crate::setup::persona_hint(slot.persona)))));
    }
    let own = own?;
    let level = level_option(own);
    let (mut words, mut lines) = (Vec::new(), Vec::new());
    for (at, option) in own.player.options.iter().enumerate().filter(|(at, _)| Some(*at) != level) {
        let Some(made) = chosen_of(slot, own, at).map(|k| &option.choices[k]) else { continue };
        if words.is_empty() || made.id != option.default {
            words.push(td(&made.name).to_owned());
        }
        lines.push(format!("{}: {}", td(&option.name), td(&made.name)));
    }
    (!words.is_empty()).then(|| (words.join(" · "), lines.join("\n")))
}

/// The list under a computer player's character: TA Reborn's own's personas, each with what it is; or every option of a
/// mod's but its difficulty, its choices side by side.
fn character_list(response: &Response, slot: &mut Slot, own: Option<&Offered>) {
    if slot.kind.difficulty().is_some() {
        let to = list(response, 330.0, |ui| {
            ta_ai::Persona::ALL.into_iter().filter(|p| panel::choice(ui, t(crate::setup::persona_name(*p)), t(crate::setup::persona_hint(*p)), None, *p == slot.persona).clicked()).last()
        });
        slot.persona = to.flatten().unwrap_or(slot.persona);
        return;
    }
    let Some(own) = own else { return };
    let level = level_option(own);
    egui::Popup::menu(response).layout(egui::Layout::top_down(egui::Align::Min)).width(330.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(330.0);
        for (at, option) in own.player.options.iter().enumerate().filter(|(at, _)| Some(*at) != level) {
            let now = chosen_of(slot, own, at);
            ui.add_space(2.0);
            ui.label(w::caption(&upper(td(&option.name))));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                for (k, choice) in option.choices.iter().enumerate() {
                    if w::chip(ui, td(&choice.name), Some(k) == now).clicked() {
                        choose(slot, &option.id, choice.id.clone());
                    }
                }
            });
            if !option.description.trim().is_empty() {
                ui.add(egui::Label::new(RichText::new(td(&option.description)).font(body(12.5)).color(STEEL)).wrap());
            }
            ui.add_space(6.0);
        }
    });
}

fn bonus_list(ui: &mut Ui, now: ta_sim::AiBonus) -> Option<ta_sim::AiBonus> {
    let mut to = None;
    for bonus in ta_sim::AiBonus::ALL {
        let (name, about) = if bonus.any() {
            (t(crate::setup::bonus_name(bonus)).to_owned(), tf("{amount} more metal and energy, and it builds that much faster.", &[("amount", &format!("{}%", bonus.percent()))]))
        } else {
            (t("No bonus").to_owned(), t("It has what it earns, as you do.").to_owned())
        };
        if panel::choice(ui, &name, &about, None, bonus == now).clicked() && bonus != now {
            to = Some(bonus);
        }
    }
    to
}
