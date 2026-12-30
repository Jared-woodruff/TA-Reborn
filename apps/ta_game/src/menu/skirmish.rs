//! The skirmish's page, after Total Annihilation's own battle room: the table of the players on green glass, a row for
//! each start the battlefield has ([`table`]); the battlefield under it, its starts the player's to deal, beside what
//! there is to tell of it ([`field`]); and at the right every rule on a plate of its own, in plain sight, over the ways
//! on. All of it stands on the wall, in steel conduits that join its parts and run off the window. Where each stands, in
//! every window and with any number of players, is [`plan`]'s.

use egui::{Id, Rect, RichText, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::{n, t};
use ta_ui::sound::{self, UiSound};
use ta_ui::steel::{Piece, Way, Works};
use ta_ui::widgets::{self as w, ActionButton};
use ta_ui::{hall, metal, motion, panel, screen};

use super::{Menu, MenuAction, Page, Slot, SlotKind, rules, settle_colours};
use crate::setup::{Assets, SideChoice};
use crate::theme::*;

mod field;
mod plan;
mod table;
#[cfg(test)]
mod tests;

pub(crate) use field::{free_marker, marker, spanning_tree, you_label};
pub(crate) use plan::on_the_wall;

use plan::{Plan, RULES};

/// The page to the interface, and its dialog of the rules.
const PAGE: &str = "skirmish";

impl Menu {
    pub(super) fn skirmish(&mut self, ui: &mut Ui, assets: &Assets) -> MenuAction {
        let ctx = ui.ctx().clone();
        self.selected_map = self.selected_map.min(assets.selectable_maps.len().saturating_sub(1));
        self.settle_seats(assets);
        // (A map for more players or fewer: the table grows, or shrinks, to its rows.)
        let rows = motion::glide(&ctx, Id::new("skirmish_rows"), self.rows(assets) as f32, 0.22);
        // The seat pointed at last frame, on its row or on the map: the other shows it too.
        let kept = Id::new("skirmish_hot");
        let hot = ctx.data(|d| d.get_temp::<Option<usize>>(kept)).flatten();
        let mut hot_now = None;
        let action = panel::open_page(&ctx, PAGE, plan::LEAST, |ui, room| {
            let plan = Plan::of(room, rows);
            let plan = plan.with_ways(field::ways_across(ui, &plan));
            let sides = crate::setup::side_choices(&assets.data);
            self.steelwork(ui, room, &plan, &sides);
            headings(ui, &plan);
            self.table(ui, assets, &plan, &sides, hot, &mut hot_now);
            self.battlefield(ui, assets, &plan, hot, &mut hot_now);
            self.rules_shown(ui, assets, &plan);
            self.ways_on(ui, assets, &plan)
        });
        if hot_now != hot {
            ctx.data_mut(|d| d.insert_temp(kept, hot_now));
            ctx.request_repaint();
        }
        self.map_chosen(&ctx, assets);
        if self.rules_open {
            let (_, closed) = rules::rules_dialog(&ctx, PAGE, n("HOW THIS SKIRMISH IS FOUGHT"), &mut self.rules, &self.usual, true, assets);
            self.rules_open = !closed;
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

    /// The dialog of the maps, while it is open.
    fn map_chosen(&mut self, ctx: &egui::Context, assets: &Assets) {
        use crate::map_dialog::{Asking, Outcome};
        let Some(mut choosing) = self.choosing.take() else { return };
        let asking = Asking { id: "skirmish_maps", players: self.slots.len(), lacking: &|_| Vec::new() };
        match choosing.show(ctx, assets, &mut self.map_choice, &mut self.seed, &asking) {
            Outcome::Open => self.choosing = Some(choosing),
            Outcome::Closed => {}
            Outcome::Chosen(name) => {
                if let Some(at) = assets.selectable_maps.iter().position(|m| m.name == name) {
                    self.selected_map = at;
                }
            }
        }
    }

    /// The rules, a plate each, and the mutators' under them: every one opens a list of what it can be, the mutators'
    /// their dialog.
    fn rules_shown(&mut self, ui: &mut Ui, assets: &Assets, plan: &Plan) {
        let rect = plan.rules[0];
        if rules::changed(&self.rules, &self.usual) {
            let words = w::galley(ui, RichText::new(t("DEFAULTS")).font(strong(11.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.6)));
            let link = field::text_link(ui, "DEFAULTS", rect.max.x - words.size().x - 2.0, plan.ruled).on_hover_text(t("The rules new battles begin with, and no mutators"));
            if link.clicked() {
                rules::put_back(&mut self.rules, &self.usual);
            }
        }
        for (rule, rect) in rules::Rule::ALL.into_iter().zip(plan.rules) {
            rules::rule_plate(ui, rect, rule, &mut self.rules, &self.usual);
        }
        if rules::mutators_plate(ui, plan.rules[RULES - 1], &self.rules.mutators, assets.mods.presets(&assets.vfs), true) {
            rules::turn_to(ui.ctx(), PAGE, rules::Tab::Mutators);
            self.rules_open = true;
        }
    }

    /// The ways on: back to the title, to the saved games, and START.
    fn ways_on(&mut self, ui: &mut Ui, assets: &Assets, plan: &Plan) -> MenuAction {
        let half = ((plan.ways.width() - screen::between(plan.weight)) / 2.0).floor();
        let ways = screen::joined(ui, plan.weight, plan.ways, &[half]);
        let letters = field::letters_alike(ui, ["BACK", "LOAD"], &ways);
        let way = |ui: &mut Ui, place: Rect, label: &str| screen::placed(ui, Id::new(("skirmish_way", label)), place, |ui| ui.add(ActionButton::secondary(label).size(place.width(), place.height()).letters(letters)));
        let (ctx, layer) = (ui.ctx().clone(), ui.layer_id());
        let back = way(ui, ways[0], "BACK").on_hover_text(t("Back to the main menu")).clicked();
        if back || panel::escape_goes_back(&ctx, layer) {
            sound::play(&ctx, UiSound::Back);
            self.page = Page::Title;
        }
        if way(ui, ways[1], "LOAD").on_hover_text(t("Take up a battle where you saved it")).clicked() {
            self.open_records(crate::replay::RecordKind::Save);
        }
        let hindrance = self.hindrance(assets);
        let start = screen::placed(ui, Id::new("skirmish_start_battle"), plan.start, |ui| panel::hero_button(ui, "START", plan.start.size(), hindrance.is_none()));
        ta_ui::seasonal::way_on(ui.painter(), plan.start);
        if let Some(why) = hindrance {
            start.on_hover_text(t(why));
            return MenuAction::None;
        }
        if !start.clicked() && !panel::enter_goes_ahead(&ctx, layer) {
            return MenuAction::None;
        }
        let Some(m) = assets.selectable_maps.get(self.selected_map) else { return MenuAction::None };
        self.keep_skirmish(assets, &m.name);
        let room = self.seats_room(assets);
        MenuAction::Start(self.build_setup(assets, &m.name, room))
    }

    /// The steel the page hangs in, before everything on it: the conduits out of the plates, up beside them and off the
    /// window; the one that comes out of the table, goes down past what is told of the battlefield, and into START; those
    /// between the battlefield's two screens and off to the left; the rings under the table; and the player's side,
    /// standing out of the wall.
    fn steelwork(&self, ui: &Ui, window: Rect, plan: &Plan, sides: &[SideChoice]) {
        let mine = self.slots.iter().find(|s| s.kind == SlotKind::Human).or(self.slots.first());
        if let Some(side) = mine.and_then(|s| sides.get(s.side)).and_then(|side| ta_ui::faction::of_side(&side.key)) {
            hall::sign(ui.painter(), window, &hall::Sign { rect: plan.sign, arm: side == ta_config::profiles::Allegiance::Arm, strength: 0.9, plate: None });
        }
        let by = |small, large| screen::by(plan.weight, small, large);
        let beyond = window.expand(panel::PAGE_BEYOND);
        let mut works = Works::new(ui.ctx(), plan.weight);
        works.of(beyond);
        let weight = works.weight();
        let sleeve = 8.0 * weight;

        // The plates': each out of its caption's middle, to its own way up beside them, the uppermost's the nearest;
        // straight off the window where there is no room for another.
        let edge = plan.rules[0].max.x;
        let up = |k: usize| edge + by(24.0, 40.0) + k as f32 * 13.0 * weight;
        let turns = |k: usize| up(k) + 6.0 * weight < window.max.x;
        let level = |k: usize| (plan.rules[k].min.y + plan.rules[k].height() * 0.275).round();
        for k in (0..RULES).filter(|&k| turns(k)) {
            works.conduit(pos2(up(k), beyond.min.y), pos2(up(k), level(k)));
        }
        for k in 0..RULES {
            let (y, to) = (level(k), if turns(k) { up(k) } else { beyond.max.x });
            works.conduit(pos2(edge - 4.0, y), pos2(to, y));
            works.put(Piece::SleeveH, pos2(edge + sleeve * 0.6, y));
            if turns(k) {
                works.put(Piece::BottomRight, pos2(to, y));
            }
        }

        // The table's, down to START, what is told of the battlefield joined to it on the way; and out of START's far end.
        let (out, down, into) = (plan.table.path.center().y.round(), plan.told.path.center().y.round(), plan.start.center().y.round());
        works.conduit(pos2(plan.upright, out), pos2(plan.upright, into));
        works.conduit(pos2(plan.table.path.max.x, out), pos2(plan.upright, out));
        works.put(Piece::SleeveH, pos2(plan.table.path.max.x + sleeve, out));
        works.put(Piece::TopRight, pos2(plan.upright, out));
        works.conduit(pos2(plan.told.path.max.x, down), pos2(plan.upright, down));
        for x in [plan.told.path.max.x + sleeve, plan.upright - sleeve] {
            works.put(Piece::SleeveH, pos2(x, down));
        }
        works.conduit(pos2(plan.upright, into), pos2(plan.start.min.x + 4.0, into));
        works.put(Piece::BottomLeft, pos2(plan.upright, into));
        works.put(Piece::SleeveH, pos2(plan.start.min.x - sleeve * 0.6, into));
        works.conduit(pos2(plan.start.max.x - 4.0, into), pos2(beyond.max.x, into));
        works.put(Piece::SleeveH, pos2(plan.start.max.x + sleeve * 0.6, into));

        // The battlefield's two screens, and on to the left.
        screen::link(&mut works, &[down], (plan.map.path.max.x, plan.told.path.min.x), Some((plan.map.path.min.x, beyond.min.x)));

        // The rings under the table.
        for k in 0..4 {
            works.ring(pos2(plan.table.path.min.x + (32.0 + 20.0 * k as f32) * weight, plan.table.path.max.y), Way::Down);
        }
        ui.painter().add(works.done());
    }
}

/// The page's name, in metal, and "RULES" over their plates.
fn headings(ui: &mut Ui, plan: &Plan) {
    // (As large as makes its capitals as tall as its place is; Chinese, Japanese and Korean signs are taller than capitals.)
    let (top, foot) = metal::cap_band(&w::galley(ui, RichText::new("H").font(display(40.0))));
    let size = plan.title.height() * 40.0 / (foot - top).max(1.0) * if ta_ui::i18n::tracking(1.0) == 0.0 { 0.8 } else { 1.0 };
    let words = w::fitted_letters(ui, |size| RichText::new(t("SKIRMISH SETUP")).font(display(size)), size, 0.0, plan.title.width(), 0.5);
    let at = screen::standing_on(&words, plan.title.min.x, plan.title.max.y);
    ui.interact(Rect::from_min_size(at, words.size()), Id::new("skirmish_title"), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, t("SKIRMISH SETUP")));
    metal::embossed(ui.painter(), at, words, TEXT_BRIGHT);
    let size = screen::by(plan.weight, 11.5, 15.5);
    let words = w::fitted_letters(ui, |size| RichText::new(t("RULES")).font(strong(size)), size, size * 0.13, plan.rules[0].width() * 0.6, 0.7);
    let at = screen::standing_on(&words, plan.rules[0].min.x + 2.0, plan.ruled);
    ui.interact(Rect::from_min_size(at, words.size() + vec2(1.0, 0.0)), Id::new("skirmish_rules_heading"), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, t("RULES")));
    screen::lettered(ui, at, words, CREAM);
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
