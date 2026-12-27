//! The Mods page's load order: the mods that are on, a row each on a great screen, in the order the game loads
//! them, under the game itself (where two change the same file, the lower one wins). To drag into place, or move
//! with the keys or the buttons (`sliding.rs`: the row in hand follows the pointer, the others slide apart). A row
//! says which of the others share files with it, and who wins them; where there is nothing to say, it
//! says nothing. With the pointer on it, it is joined to theirs; and while one is in hand all of this is
//! as it would be, were it let go there. What is wrong with the order stands over it, with what puts it
//! right; under it, which mods the game loads elsewhere than they stand; and at its foot the mods that
//! are off, to turn on from here. Over them, the mod sets: load orders saved by name, one chosen to make
//! it the order on (the Play page has the chooser too).

use std::collections::BTreeMap;

use egui::{Align, Align2, Color32, CornerRadius, Id, Layout, PointerButton, Pos2, Rangef, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::steel::{self, Works};
use ta_ui::{metal, motion};

use super::{getmods, mod_wall, posters, sentence};
use crate::app::{Action, LauncherApp, ModsTab};
use crate::catalogue::Entry;
use crate::getmods::Stage;
use crate::library::screen::{self, Screen, wash};
use crate::mod_library::{self, Pressed, Step, Would};
use crate::modlist::{self, Blocker, Resolution};
use crate::shares::Shared;
use crate::sliding;
use crate::theme::*;
use crate::widgets::{self, Glyph, ListLook as _, Mark};

/// From one row to the next, in a window no higher than most: six of them and more.
const ROW: f32 = 52.0;
/// The game's own row, at the head of the order.
const BASE_ROW: f32 = 42.0;
/// Down the left of the rows, where those of mods that share files are joined.
const LANE: f32 = 20.0;
/// Across a row: its grip, its number, its picture ([`words_at`]: and the words).
const GRIP_AT: f32 = LANE + 10.0;
const NUMBER_AT: f32 = LANE + 26.0;
const PICTURE_AT: f32 = LANE + 60.0;
/// At its other end: how far in, its switch, and its four moves before it.
const END: f32 = 14.0;
const SWITCH: f32 = 66.0;
const MOVES: f32 = 4.0 * 26.0 + 3.0 * 4.0;
/// The mods that are off, a tile each: no narrower than this, so high, so far apart.
const TILE: Vec2 = vec2(236.0, 46.0);
const APART: f32 = 8.0;
/// The strip over them.
const OFF_HEAD: f32 = 34.0;
/// How long a mod is waited for that was turned on from its tile (it may have been asked about first).
const COMES: f64 = 1.0;
/// How long the word on who wins takes to turn over, and what is not about the mod in hand to go dim.
const TURN: f32 = 0.24;
const DIM: f32 = 0.16;
/// The line under the order.
const FOOT: f32 = 20.0;
/// How far in from its edges the list fades away (`ta_ui::scroll`).
const FADES: f32 = 24.0;
/// How far a press may be from the one before it, and still be in the same place.
const SAME_PLACE: f32 = 4.0;
/// How high a mod moved by a button or the keys goes over the others on its way (1: in hand).
pub(super) const HOP: f32 = 0.7;

/// How far one row is from the next in this window: higher where there is room, for their pictures.
fn pitch(ctx: &egui::Context) -> f32 {
    (ROW + (ctx.content_rect().height() - 720.0) * 0.045).round().clamp(ROW, 68.0)
}

/// How wide the picture is on a row so wide, and where the words start past it.
fn picture_width(row: f32) -> f32 { ((row - 480.0) * 0.55).round().clamp(84.0, 280.0) }
fn words_at(row: f32) -> f32 { PICTURE_AT + picture_width(row) + 10.0 }

/// A row of the order, as it is drawn this frame.
struct Row<'a> {
    id: &'a str,
    /// Its place in the order, of how many; and the one it has while a mod is in hand, were that
    /// one let go now.
    at: usize,
    count: usize,
    number: usize,
    rect: Rect,
    shared: Shared,
    /// How high it is lifted over the others (1: in hand).
    lift: f32,
    held: bool,
    /// The mod in hand, this one or another.
    hand: Option<&'a str>,
    /// The click this frame is another mod's.
    deaf: bool,
}

impl Row<'_> {
    /// Whether it has files in common with the mod `id`.
    fn shares_with(&self, id: &str) -> bool {
        matches!(&self.shared, Shared::Known { over, under } if over.iter().chain(under).any(|(other, _)| other == id))
    }
}

/// What was asked of a row this frame.
#[derive(Default)]
struct Asked {
    action: Option<Action>,
    step: Option<Step>,
    /// Taken in hand, so far down from its top.
    taken: Option<f32>,
    /// Let go.
    dropped: bool,
    /// What has the keys: it, or a control of its.
    focus: Option<Id>,
}

/// How a mod of the order is moved.
#[derive(Clone, Copy, PartialEq)]
enum By { Keys, Press, Drop }

/// What puts a load order right that the game cannot use.
#[derive(Default)]
struct Fixes {
    /// Mods that others need, installed and off: ENABLE.
    enable: Vec<String>,
    /// Mods on, or needed by one, that are installed nowhere: GET where the catalogue downloads
    /// them; SHOW where their card says how to get them (their website, a file you have); INSTALL
    /// FROM FILE…, for those the catalogue does not know.
    get: Vec<&'static Entry>,
    show: Vec<&'static Entry>,
    file: bool,
    /// The mods on that are found nowhere, to look for again, or all turned off.
    gone: Vec<String>,
    /// They were in the extra folder, which is away: nothing but its coming back brings them.
    away: bool,
    /// What to turn off: the mod that needs another, or a newer TA Reborn; either of two that
    /// cannot be on together.
    off: Vec<String>,
}

impl LauncherApp {
    pub(super) fn load_order_view(&mut self, ui: &mut Ui) {
        // The mod sets, once there is one. (Before that, the game's row has the button that saves one.)
        if !self.config.mods.sets.is_empty() {
            self.loadouts(ui);
            ui.add_space(space::S);
        }
        let ctx = ui.ctx().clone();
        self.order_history(ui);
        let enabled = self.config.mods.enabled.clone();
        let wide = ui.available_width() >= super::mods::SPLIT;
        // (What is wrong stands over the order, and what puts it right: under it, a list of any
        // length pushed both out of sight.)
        if let Resolution::Err(message) = &self.mods.resolution {
            let message = message.clone();
            self.order_fault(ui, &message, &enabled);
            ui.add_space(space::S);
        }
        // (With a mod in hand: as it all would be, were it let go now.)
        self.think_ahead(&enabled);
        let foot = self.order_foot(self.mod_library.order.would.as_ref().map_or(&enabled, |would| &would.on));
        let under = if foot.is_empty() { 0.0 } else { FOOT + space::S + ui.spacing().item_spacing.y };
        let pitch = pitch(&ctx);
        let weight = screen::weight(&ctx);
        let least = ROW * 1.5 + BASE_ROW + Screen::over(weight) + 2.0 * steel::half(weight);
        self.order_needs(ui, least + under);
        let height = (ui.available_height() - under).max(least);
        let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let list = screen::of(&ctx, room);
        list.glass(ui);
        let seen = list.view();

        let (pointer, clicked, wheel, dt, now) = ctx.input(|i| (i.pointer.interact_pos().filter(|_| i.pointer.any_down() || i.pointer.any_released()).or(i.pointer.latest_pos()),
            i.pointer.primary_clicked(), i.smooth_scroll_delta().y, i.stable_dt.min(0.1), i.time));
        let mut moved: Option<(String, Step, By)> = None;
        let view = &mut self.mod_library.order;
        // (After a finger's touch its swipes scroll the list, as they do any other, and a mod is
        // taken by its grip; the mouse takes a row anywhere. A touch comes with a pointer's events of
        // its own: the mouse is back once it moves without one.)
        if view.rows.hand.is_none() {
            let (touched, mouse) = ctx.input(|i| (i.events.iter().any(|event| matches!(event, egui::Event::Touch { .. })), i.events.iter().any(|event| matches!(event, egui::Event::PointerMoved(_)))));
            view.finger = touched || view.finger && !mouse;
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            view.rows.put_back();
        }
        // The keys, on a row or a control of its: Alt with Up and Down a step, with Home and End to
        // either end. (Not the next control over or under it, which is what the arrows are for
        // otherwise.)
        if let Some((widget, id)) = view.focus.clone() && ctx.memory(|memory| memory.focused()) == Some(widget) && ui.is_enabled() && !self.modal_open(&ctx) {
            let step = ctx.input_mut(|input| [(egui::Key::ArrowUp, Step::Up), (egui::Key::ArrowDown, Step::Down), (egui::Key::Home, Step::Top), (egui::Key::End, Step::Bottom)]
                .into_iter().find(|(key, _)| input.consume_key(egui::Modifiers::ALT, *key)).map(|(_, step)| step));
            if let Some(step) = step {
                ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                moved = Some((id, step, By::Keys));
            }
        }
        // A press where a mod was moved from a moment ago goes on with that mod, whichever has
        // come under the pointer since.
        let view = &mut self.mod_library.order;
        view.pressed = view.pressed.take().filter(|pressed| now < pressed.until && wheel == 0.0 && !egui::Popup::is_any_open(&ctx)
            && pointer.is_some_and(|at| at.distance(pressed.at) <= SAME_PLACE));
        let again = clicked && view.pressed.is_some();
        if again && let Some(pressed) = &view.pressed { moved = Some((pressed.id.clone(), pressed.step, By::Press)); }
        view.rows.begin(&enabled, ctx.cumulative_pass_nr(), pitch, sliding::share(&ctx));
        self.mod_library.shares.ask(&ctx, &self.mods, &enabled);

        // The place each loads at: the game's, where it is known, else the list's.
        let order = match (&self.mod_library.order.would, &self.mods.resolution) {
            (Some(would), _) => would.loads.clone(),
            (None, Resolution::Ok(order)) => order.clone(),
            (None, Resolution::Err(_)) => enabled.clone(),
        };
        let place: BTreeMap<&str, usize> = order.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
        let whole = self.mod_library.shares.whole(&self.mods, &enabled);
        let mut area = egui::ScrollArea::vertical().id_salt("mod_load_order").max_height(seen.height()).min_scrolled_height(seen.height()).auto_shrink([false, false]);
        if let Some(offset) = self.capture_scroll { area = area.vertical_scroll_offset(offset); }
        let mut asked: Vec<(usize, Asked)> = Vec::new();
        let mut actions = Vec::new();
        let mut revealed = false;
        let mut own = ui.new_child(UiBuilder::new().max_rect(Rect::from_x_y_ranges(list.path.x_range(), seen.y_range())).layout(Layout::top_down(Align::Min)));
        let mut out = ta_ui::scroll::show_list(&mut own, area, ta_ui::scroll::Behind::Sheet, steel::half(weight), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let shift = self.mod_library.order.rows.all();
            if self.base_plate(ui, shift) { actions.push(Action::SaveModSetAs(enabled.clone())); }
            // (The plates' room at once, each in it where it is drawn: on its way to its place, or in hand.)
            let (list, _) = ui.allocate_exact_size(vec2(ui.available_width(), enabled.len() as f32 * pitch), Sense::hover());
            let place_of = |at: usize| Rect::from_min_size(pos2(list.left(), list.top() + at as f32 * pitch), vec2(list.width(), pitch));
            let mut over = ui.new_child(UiBuilder::new().max_rect(list));
            // (A mod just turned on from its tile comes from there.)
            if let Some((id, top, until)) = self.mod_library.order.coming.take() {
                match enabled.iter().position(|on| *on == id) {
                    Some(at) => {
                        if !motion::reduced(&ctx) { self.mod_library.order.rows.come(&id, top - place_of(at).top(), HOP); }
                        ctx.request_repaint();
                    }
                    None if now < until => self.mod_library.order.coming = Some((id, top, until)),
                    None => {}
                }
            }
            let rows = &mut self.mod_library.order.rows;
            let slot = rows.hand.as_ref().map(|hand| hand.slot);
            if let Some(at) = pointer {
                // (Clear of where the list fades away at its edges, as far as it is long enough.)
                let view = ui.clip_rect().y_range();
                rows.hold(at.y, list.top(), view.shrink(((view.span() - pitch) * 0.25).clamp(0.0, FADES)));
            }
            // (A tick as it passes each of the others, as a slider's: not a rattle where the list
            // runs on.)
            if rows.hand.as_ref().map(|hand| hand.slot) != slot {
                // (Who wins turns over with the next frame.)
                ctx.request_repaint();
                if now - self.mod_library.order.ticked >= 0.08 {
                    self.mod_library.order.ticked = now;
                    ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Slider);
                }
            }
            let rows = &self.mod_library.order.rows;
            let hand = rows.hand.as_ref().map(|hand| hand.id.clone());
            if let Some(held) = &rows.hand {
                // (Where it would land: a slot in the list.)
                let slot = place_of(held.slot);
                ui.painter().add(metal::well(Rect::from_min_max(pos2(slot.left() + LANE, slot.top() + 2.0), slot.max - vec2(2.0, 2.0)), INSET));
            }
            let rects: Vec<Rect> = enabled.iter().enumerate().map(|(at, id)| place_of(at).translate(vec2(0.0, rows.off(id, at)))).collect();
            lane(ui, list.left(), &std::iter::once(list.top() - BASE_ROW * 0.5 + shift).chain(rects.iter().map(|rect| rect.center().y)).collect::<Vec<_>>());
            if let Some(at) = self.mod_library.order.reveal.take().and_then(|id| enabled.iter().position(|on| *on == id)) {
                ui.scroll_to_rect(place_of(at), None);
                revealed = true;
            }
            // (The mod in hand, or that the pointer or the keys are on, and those it shares files with:
            // their plates joined to its own once all are drawn.)
            let keys = self.mod_library.order.focus.as_ref().map(|(_, id)| id.clone());
            let mut told: [Option<(usize, Vec<String>, Vec<String>)>; 2] = [None, None];
            let mut last = None;
            for (at, id) in enabled.iter().enumerate() {
                let rows = &self.mod_library.order.rows;
                let lift = rows.lifted().filter(|(lifted, _)| lifted == id).map(|(_, height)| height);
                let row = Row {
                    id, at, count: enabled.len(), number: rows.number(at), rect: rects[at], shared: self.mod_library.shares.of(id, &place, whole),
                    lift: lift.unwrap_or(0.0), held: rows.holds(id), hand: hand.as_deref(), deaf: again,
                };
                let first = match &hand { Some(_) => row.held, None => ui.rect_contains_pointer(row.rect) };
                if (first || hand.is_none() && keys.as_ref() == Some(id)) && let Shared::Known { over, under } = &row.shared {
                    let ids = |shared: &[(String, usize)]| shared.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
                    told[if first { 0 } else { 1 }] = Some((at, ids(over), ids(under)));
                }
                // (The one lifted over the others goes over them.)
                if lift.is_some() { last = Some(row); } else { asked.push((at, self.load_order_row(&mut over, &row))); }
            }
            let told = told.into_iter().flatten().next();
            if let Some((at, over, under)) = &told { join_shared(ui, &rects, &enabled, *at, over, under); }
            let (tiles, across) = self.off_tiles(ui, &enabled, shift, again, &mut actions);
            if let Some(row) = last { asked.push((row.at, self.load_order_row(&mut over, &row))); }
            // (The arrows go from mod to mod, on into those off, and along a row to its buttons.)
            order_arrows(ui, enabled.iter().map(|id| Id::new(("load_order_row", id))).zip(rects).collect(), tiles, across);
        });

        list.steel(ui, |_| {});

        // What was asked of the rows.
        let mut focus = None;
        let mut dropped = false;
        for (at, row) in asked {
            let id = &enabled[at];
            if let Some(widget) = row.focus { focus = Some((widget, id.clone())); }
            if let Some(grip) = row.taken {
                self.mod_library.order.rows.take(id, at, grip);
                ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Toggle);
                ctx.request_repaint();
            }
            dropped |= row.dropped;
            // (A press gone on with is none of the row's it is on now.)
            if again { continue; }
            if let Some(step) = row.step {
                let press = clicked && pointer.is_some();
                moved = Some((id.clone(), step, if press { By::Press } else { By::Keys }));
                if let Some(at) = pointer.filter(|_| press) {
                    self.mod_library.order.pressed = Some(Pressed { id: id.clone(), step, at, until: 0.0 });
                }
            }
            actions.extend(row.action);
        }
        // (In a window too short for the page, which scrolls then too: the list into sight with the
        // mod the keys brought into sight in it.)
        if revealed || !clicked && focus.is_some() && focus != self.mod_library.order.focus { ui.scroll_to_rect(out.inner_rect, None); }
        self.mod_library.order.focus = focus;
        let count = enabled.len();
        let mut moved = moved.and_then(|(id, step, by)| enabled.iter().position(|on| *on == id).map(|from| (from, step.to(from, count), by)));
        if let Some(pressed) = self.mod_library.order.pressed.as_mut().filter(|_| matches!(moved, Some((_, _, By::Press)))) {
            // (To either end one press is all there is to do: a second is a double click, not the
            // next mod's turn.)
            pressed.until = now + if matches!(pressed.step, Step::Up | Step::Down) { 1.0 } else { 0.4 };
        }
        // (Its view, if it has more than it shows: how far down it is, and may go.)
        let most = (out.content_size.y - out.inner_rect.height()).max(0.0);
        let offset = out.state.offset.y;
        let mut next = offset;
        if dropped {
            moved = self.mod_library.order.rows.let_go().map(|(from, to)| (from, to, By::Drop));
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Toggle);
            ctx.request_repaint();
        } else if self.mod_library.order.rows.hand.is_some() && let Some(at) = pointer {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            // (The list runs on at its edges, as far as its last mod, and with the wheel: egui
            // scrolls nothing while something is dragged.)
            let by = run_on(at.y, out.inner_rect.y_range()) * dt - wheel;
            let end = (BASE_ROW + count as f32 * pitch - out.inner_rect.height()).clamp(0.0, most).max(offset);
            next = (offset + by).clamp(0.0, end);
        }
        if let Some((from, to, by)) = moved.filter(|(from, to, _)| from != to) {
            modlist::move_to(&mut self.config.mods.enabled, from, to);
            self.mods.refresh(&self.config.mods.enabled);
            let order = &mut self.mod_library.order;
            if by != By::Drop { order.rows.raise(&enabled[from], HOP); }
            match by {
                By::Keys => order.reveal = Some(enabled[from].clone()),
                // (The view goes along, for the same button to be under the pointer again.)
                By::Press => {
                    next = (offset + (to as f32 - from as f32) * pitch).clamp(0.0, most);
                    order.rows.follow(next - offset);
                }
                By::Drop => {}
            }
            ctx.request_repaint();
        }
        if next != offset {
            out.state.offset.y = next;
            out.state.store(&ctx, out.id);
            ctx.request_repaint();
        }
        if self.mod_library.order.rows.moving() { ctx.request_repaint(); }
        for action in actions { self.push(action); }
        if !foot.is_empty() {
            ui.add_space(space::S);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), FOOT), Layout::left_to_right(Align::Center), |ui| {
                widgets::status_mark(ui, Mark::Ok);
                let line = ui.add(egui::Label::new(RichText::new(foot.join("  ")).color(STEEL)).truncate());
                if foot.len() > 1 { line.on_hover_text(foot.join("\n")); }
            });
        }
        // (A row's right-click, or Shift+F10: the mod's menu, its moves among the rest.)
        self.mod_menu(ui, wide, true);
    }

    /// Ctrl+Z takes back the last change made to the order while it is on show (a mod moved, turned on or
    /// off, a set), Ctrl+Y makes it again.
    fn order_history(&mut self, ui: &Ui) {
        use egui::{Key, Modifiers};
        const KEPT: usize = 100;
        let ctx = ui.ctx();
        let pass = ctx.cumulative_pass_nr();
        let order = &mut self.mod_library.order;
        let on = self.config.mods.enabled.clone();
        let (last, seen) = std::mem::replace(&mut order.seen, (pass, on.clone()));
        if last == 0 || last + 2 < pass {
            order.undo.clear();
            order.redo.clear();
        } else if seen != on {
            order.undo.push(seen);
            order.redo.clear();
            if order.undo.len() > KEPT { order.undo.remove(0); }
        }
        if order.rows.hand.is_some() || !ui.is_enabled() || ctx.text_edit_focused() || self.modal_open(ctx) { return; }
        // (Ctrl+Shift+Z before Ctrl+Z: egui takes a key with Shift for the same key without.)
        let (again, back) = ctx.input_mut(|i| (i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y), i.consume_key(Modifiers::COMMAND, Key::Z)));
        let order = &mut self.mod_library.order;
        let (from, to) = if back { (&mut order.undo, &mut order.redo) } else if again { (&mut order.redo, &mut order.undo) } else { return };
        let Some(then) = from.pop() else { return };
        to.push(on);
        order.seen.1 = then.clone();
        self.use_mod_order(then);
        self.mods.refresh(&self.config.mods.enabled);
        ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Toggle);
        ctx.request_repaint();
    }

    /// The order as it would be, were the mod in hand let go now: worked out as it passes another, not every
    /// frame. None with nothing in hand.
    fn think_ahead(&mut self, enabled: &[String]) {
        let order = &mut self.mod_library.order;
        let Some(hand) = &order.rows.hand else { order.would = None; return };
        let mut on = enabled.to_vec();
        if let Some(from) = on.iter().position(|id| *id == hand.id) { modlist::move_to(&mut on, from, hand.slot); }
        if order.would.as_ref().is_none_or(|would| would.on != on) {
            let loads = self.mods.loads(&on);
            order.would = Some(Would { on, loads });
        }
    }

    /// SAVE AS SET…: the order on kept by a name.
    pub(super) fn save_as_set(&mut self, ui: &mut Ui, height: f32) {
        let on = !self.config.mods.enabled.is_empty();
        let save = ui.add_enabled(on, widgets::ActionButton::secondary("SAVE AS SET…").height(height));
        let save = if on { save.hover_tip(t(SAVE_TIP)) } else { save.disabled_tip(t(NONE_ON)) };
        if save.clicked() { self.push(Action::SaveModSetAs(self.config.mods.enabled.clone())); }
    }

    /// The page needs what is over here, and `more` under it: in a window with less, it scrolls as
    /// a whole (`LauncherApp::central`), a frame after this was measured.
    fn order_needs(&mut self, ui: &Ui, more: f32) {
        let least = (ui.cursor().top() - ui.max_rect().top() + more).ceil();
        if self.mod_library.order.least != least {
            self.mod_library.order.least = least;
            ui.ctx().request_repaint();
        }
    }

    /// The mod set the load order is now, by its name; none where it is not one that was saved.
    pub(crate) fn mod_set_on(&self) -> Option<String> {
        self.config.mods.set_of(&self.config.mods.enabled).map(|set| set.name.clone())
    }

    /// The mod sets to make the load order, each with its mods on hover: the one chosen.
    fn mod_sets(&self, ui: &mut Ui) -> Option<String> {
        let (sets, current) = (&self.config.mods.sets, self.mod_set_on());
        let mut chosen = None;
        let names = |ids: &[String]| super::listed(&ids.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>());
        if sets.is_empty() {
            ui.label(RichText::new(t("No sets yet: SAVE AS SET… keeps the order on.")).color(STEEL));
        }
        for set in sets {
            let mods = if set.mods.is_empty() { t("No mods").to_string() } else { names(&set.mods) };
            if ui.selectable_label(current.as_deref() == Some(set.name.as_str()), &set.name).on_hover_text(mods).clicked() && current.as_deref() != Some(set.name.as_str()) {
                chosen = Some(set.name.clone());
            }
        }
        if chosen.is_some() { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
        chosen
    }

    /// The list of them that comes down from a control of the Play page as it is pressed.
    pub(crate) fn mod_sets_menu(&mut self, control: &egui::Response) {
        let chosen = egui::Popup::menu(control).align(egui::emath::RectAlign::BOTTOM_END).show(|ui| {
            ui.set_min_width(200.0);
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| self.mod_sets(ui)).inner
        });
        if let Some(name) = chosen.and_then(|menu| menu.inner) { self.push(Action::UseModSet(name)); }
    }

    /// The mod sets' chooser after the sets' cards, which show which one is on: all of them, as wide as its place.
    pub(crate) fn mod_set_chooser(&mut self, ui: &mut Ui) {
        let job = RichText::new(tf("ALL SETS · {n}", &[("n", &self.config.mods.sets.len())])).font(strong(12.0)).color(TEXT);
        let shown = self.mod_set_on().unwrap_or_else(|| t("Unsaved order").to_string());
        let menu = egui::ComboBox::from_id_salt("mod_set_chooser").width(ui.available_width()).wrap_mode(egui::TextWrapMode::Truncate)
            .selected_text(job)
            .show_list(ui, |ui| self.mod_sets(ui));
        menu.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, format!("{} {shown}", t("MOD SET"))));
        menu.response.hover_tip(t("Load orders you saved by name: choose one to make it the order on"));
        if let Some(name) = menu.inner.flatten() { self.push(Action::UseModSet(name)); }
    }

    /// The load order made the set `name`'s ([`Self::turn_to_set`]); said, with UNDO.
    pub(crate) fn use_mod_set(&mut self, name: &str) {
        let before = self.config.mods.enabled.clone();
        let Some((text, colour)) = self.turn_to_set(name) else { return };
        if before == self.config.mods.enabled { self.notify(text, colour); }
        else { self.notify_with(text, colour, n("UNDO"), Action::UseModOrder(before)); }
    }

    /// The load order made the set `name`'s: the mods on that are not in it off (their places
    /// kept), its own on in its order, but for those installed nowhere now and those of it that
    /// need them, however indirectly (on, they would stop the game). What to say of it; nothing where it
    /// is on already, all of it.
    pub(crate) fn turn_to_set(&mut self, name: &str) -> Option<(String, Color32)> {
        let set = self.config.mods.set(name).cloned()?;
        let (mut mods, gone): (Vec<String>, Vec<String>) = set.mods.iter().cloned().partition(|id| self.mods.get(id).is_some());
        // (An add-on of the set whose base mod is gone, left on, stopped the game: it goes too.)
        let mut needing: Vec<String> = Vec::new();
        for id in &gone {
            for on in self.mods.dependents_on(id, &mods) {
                if !needing.contains(&on) { needing.push(on); }
            }
        }
        mods.retain(|id| !needing.contains(id));
        if self.config.mods.enabled == mods && gone.is_empty() { return None; }
        let off: Vec<String> = self.config.mods.enabled.iter().filter(|id| !mods.contains(id)).cloned().collect();
        modlist::turn_off(&mut self.config.mods.enabled, &off, &mut self.config.mods.places);
        self.config.mods.enabled = mods;
        self.mods.refresh(&self.config.mods.enabled);
        Some(if gone.is_empty() {
            (tf("The mod set {name} is on: its mods, in its order.", &[("name", &set.name)]), GREEN)
        } else {
            let names: Vec<String> = gone.iter().map(|id| self.mod_name(id)).collect();
            let needs: Vec<String> = needing.iter().map(|id| self.mod_name(id)).collect();
            let words: [(&str, &dyn std::fmt::Display); 3] = [("name", &set.name), ("mods", &super::listed(&names)), ("needing", &super::listed(&needs))];
            // (Where the extra folder is away, so are they: installed all the same.)
            let text = match (gone.iter().any(|id| self.mods.may_be_away(id)), needing.is_empty()) {
                (true, true) => tf("The mod set {name} is on. Out of reach with your extra folder: {mods}.", &words),
                (true, false) => tf("The mod set {name} is on. Out of reach with your extra folder: {mods}. Off because of that: {needing}.", &words),
                (false, true) => tf("The mod set {name} is on, but for what is no longer installed: {mods}.", &words),
                (false, false) => tf("The mod set {name} is on, but for what is no longer installed, {mods}, and what needs it: {needing}.", &words),
            };
            (text, WARN)
        })
    }

    /// SAVE AS SET…'s dialog: a name for the order it saves (the set's own where the order is one,
    /// to keep it up to date), the sets saved (each to forget, and to put back where it was), SAVE
    /// (REPLACE where a set has the name typed) and CANCEL. Enter saves; Escape closes it.
    pub(crate) fn mod_set_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.mod_set_dialog.clone() else { return };
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 520.0);
        let height = (ctx.content_rect().height() - 24.0).max(1.0);
        let title = t("SAVE AS SET").to_string();
        let names = |ids: &[String]| super::listed(&ids.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>());
        let order = names(&dialog.mods);
        let sets = self.config.mods.sets.clone();
        let (mut save, mut cancel, mut turned) = (false, false, None);
        let response = ta_ui::panel::modal(ctx, "launcher_mod_set", ta_ui::panel::Panel::new(&title).exit(ta_ui::panel::Exit::Close).width(width).max_height(height), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(tf("A mod set keeps a load order by a name: {mods}.", &[("mods", &order)])).color(TEXT)).wrap());
            ui.label(widgets::caption("NAME"));
            let field = widgets::field(ui, egui::TextEdit::singleline(&mut dialog.name).char_limit(ta_config::MOD_SET_NAME).desired_width(ui.available_width().min(360.0)).hint_text(t("Escalation nights, Naval battles…")));
            if std::mem::take(&mut dialog.focus) { field.request_focus(); }
            let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let named = !dialog.name.trim().is_empty();
            let replaces = sets.iter().any(|set| set.name.trim().to_lowercase() == dialog.name.trim().to_lowercase());
            if !dialog.sets.is_empty() {
                ui.add_space(space::XS);
                ui.label(widgets::caption("YOUR SETS"));
                // (One forgotten keeps its row while this is open: its button puts it back, and no
                // other set's comes under the pointer.)
                for set in &dialog.sets {
                    let gone = dialog.forgotten.contains(&set.name);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mods = if set.mods.is_empty() { t("No mods").to_string() } else { names(&set.mods) };
                        let button = if gone { widgets::icon_button(ui, Glyph::Undo, true).hover_tip(t("Put it back")) }
                            else { widgets::icon_button(ui, Glyph::Trash, true).hover_tip(tf("Forget the set {name} (its mods stay as they are)", &[("name", &set.name)])) };
                        if button.clicked() { turned = Some(set.name.clone()); }
                        let name = RichText::new(&set.name).font(strong(13.5));
                        ui.add(egui::Label::new(if gone { name.strikethrough().color(STEEL_DIM) } else { name.color(TEXT_BRIGHT) }).truncate()).on_hover_text(&mods);
                        ui.add(egui::Label::new(if gone { RichText::new(t("Forgotten")).color(STEEL_DIM) } else { RichText::new(mods.clone()).color(STEEL) }).truncate());
                    });
                }
            }
            ui.add_space(space::XS);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let label = if replaces { ta_ui::i18n::n("REPLACE") } else { ta_ui::i18n::n("SAVE") };
                let button = ui.add_enabled(named, widgets::ActionButton::primary(label));
                let button = if named { button.hover_tip(if replaces { t("Save this order in place of the set of this name") } else { t("Save this order as a new set") }) } else { button.disabled_tip(t("Give the set a name first.")) };
                save = button.clicked() || entered && named;
                cancel = ui.add(widgets::ActionButton::secondary("CANCEL")).clicked();
            });
        });
        if let Some(name) = turned {
            if let Some(at) = dialog.forgotten.iter().position(|gone| *gone == name) {
                dialog.forgotten.remove(at);
                // (All of those left, each where it was: put back one by one they came out in the
                // order they were put back in.)
                self.config.mods.sets = dialog.sets.iter().filter(|set| !dialog.forgotten.contains(&set.name)).cloned().collect();
            } else {
                self.config.mods.remove_set(&name);
                dialog.forgotten.push(name);
            }
        }
        if !save && !cancel && !response.exit {
            self.mod_set_dialog = Some(dialog);
            return;
        }
        self.mod_set_dialog = None;
        if save {
            let name = dialog.name.trim().to_string();
            // (Saved by the name of one forgotten here: that one is not gone, it is this.)
            dialog.forgotten.retain(|gone| gone.trim().to_lowercase() != name.to_lowercase());
            if self.config.mods.save_set(&name, &dialog.mods) {
                self.notify(tf("The mod set {name} is saved: choose it on the load order, or on the Play page, to come back to it.", &[("name", &name)]), GREEN);
            }
        }
        // (Said once the dialog is out of the way, for its UNDO to be there to press.)
        let gone = dialog.gone();
        let said = match gone.as_slice() {
            [] => return,
            [(_, set)] => tf("The mod set {name} is forgotten: its mods stay as they are.", &[("name", &set.name)]),
            many => tf("The mod sets {names} are forgotten: their mods stay as they are.", &[("names", &super::listed(&many.iter().map(|(_, set)| set.name.clone()).collect::<Vec<_>>()))]),
        };
        self.notify_with(said, WARN, n("UNDO"), Action::RestoreModSets(gone));
    }

    /// One mod of the order: its number, its picture, its name and what matters about it, the
    /// others it shares files with, its switch; and its moves, while the pointer or the keys are on it.
    fn load_order_row(&self, ui: &mut Ui, row: &Row<'_>) -> Asked {
        let mut asked = Asked::default();
        let ctx = ui.ctx().clone();
        let (id, rect) = (row.id, row.rect);
        let view = &self.mod_library.order;
        let response = ui.interact(rect, Id::new(("load_order_row", id)), if view.finger { Sense::click() } else { Sense::click_and_drag() });
        let entry = self.mods.get(id);
        let name = self.mod_name(id);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, self.row_said(row, &name)));
        // (Clicked, it has the keys: Alt with the arrows moves it.)
        if response.clicked() && !row.deaf { response.request_focus(); }
        widgets::reveal_focus(ui, &response);
        if response.has_focus() { asked.focus = Some(response.id); }
        if let Some((at, keys)) = crate::library::menu::asked(ui, &response) {
            crate::library::menu::open(ui.ctx(), super::mods::mod_menu_id(), id, at, keys.then_some(response.id));
        }
        // Taken in hand: by the mouse anywhere, by a finger at its grip.
        let grip = Rect::from_min_max(rect.min, pos2(rect.left() + PICTURE_AT, rect.bottom()));
        let hold = ui.interact(grip, Id::new(("load_order_grip", id)), if view.finger { Sense::DRAG } else { Sense::hover() });
        let drag = if view.finger { &hold } else { &response };
        if drag.drag_started_by(PointerButton::Primary) && let Some(from) = ui.input(|i| i.pointer.press_origin()) {
            asked.taken = Some(from.y - rect.top());
        }
        asked.dropped = row.held && drag.drag_stopped();
        let in_keys = view.focus.as_ref().is_some_and(|(_, of)| of == id);
        let near = ui.clip_rect().expand2(vec2(0.0, rect.height() * 1.5)).intersects(rect);
        if !near && !in_keys { return asked; }
        // (With a mod in hand, those it shares nothing with step back; and it alone answers.)
        let about = row.hand.is_none_or(|held| row.held || row.shares_with(held));
        let looked_at = row.held || row.hand.is_none() && (ui.rect_contains_pointer(rect) || in_keys);
        let lit = motion::glide(&ctx, response.id.with("lit"), if looked_at { 1.0 } else { 0.0 }, DIM);
        let words_at = words_at(rect.width());
        if ui.is_rect_visible(rect) {
            plate(ui, rect, lit, row.lift);
            let painter = ui.painter();
            for bar in 0..3 {
                let at = Rect::from_min_size(pos2(rect.left() + GRIP_AT - 2.0, (rect.center().y - 6.0 + bar as f32 * 5.0).round()), vec2(9.0, 2.0));
                painter.rect_filled(at.translate(vec2(1.0, 1.0)), CornerRadius::ZERO, Color32::from_black_alpha(190));
                painter.rect_filled(at, CornerRadius::ZERO, STEEL_DIM.lerp_to_gamma(TEXT, lit));
            }
            let number = widgets::galley(ui, RichText::new(format!("{:02}", row.number + 1)).font(display(21.0)));
            let at = pos2(rect.left() + NUMBER_AT, rect.center().y - number.size().y * 0.5);
            painter.galley_with_override_text_color(at + vec2(1.0, 1.5), number.clone(), Color32::from_black_alpha(190));
            painter.galley_with_override_text_color(at, number, if row.held { CREAM_BRIGHT } else { CREAM_DIM.lerp_to_gamma(CREAM, lit) });
            self.order_picture(ui, row, &response, lit);
            if row.lift > 0.0 {
                let mut works = Works::new(&ctx, 0.62);
                works.of(whole(rect)).tint(Color32::WHITE.gamma_multiply(row.lift.min(1.0))).slim(whole(rect));
                painter.add(works.done());
            }
            widgets::focus_ring(ui, &response, Rect::from_min_max(pos2(rect.left() + LANE, rect.top()), rect.max).shrink(3.0));
            if row.hand.is_none() && response.hovered() && !view.finger {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
                hold.hover_tip(t("Drag it to its place, or use Alt with the arrow keys"));
            }
        }
        // (A button with the keys that has nothing more to do gives them to its row.)
        let mut keys = |control: &Response, enabled: bool| if control.has_focus() {
            asked.focus = Some(if enabled { control.id } else { response.request_focus(); response.id });
        };
        // Its words, as far as its switch: its moves come up over the end of them. (A finger has the moves
        // in sight, and the words before them.)
        let end = rect.right() - END - SWITCH - END;
        let words = Rect::from_min_max(pos2(rect.left() + words_at, rect.top()), pos2((end - if view.finger { MOVES + END } else { 0.0 }).max(rect.left() + words_at + 60.0), rect.bottom()));
        if ui.is_rect_visible(words) {
            // (Its tags are its first line's: the check's leads to its report.)
            let mut tags = Vec::new();
            if entry.is_none() { tags.push((t("NOT FOUND").to_string(), RED, None)); }
            else if let Some((label, colour)) = self.check_tells(id) { tags.push((t(label).to_string(), colour, Some(label))); }
            // (Hidden from the library, it loads all the same: said here, where it does.)
            if self.config.mods.is_hidden(id) { tags.push((super::mods::hidden_label(), CREAM, None)); }
            if let Some(report) = self.order_words(ui, row, &name, words, tags) {
                keys(&report, true);
                if report.clicked() { asked.action = Some(Action::ShowModReport(id.to_string())); }
            }
            if lit > 0.0 && row.hand.is_none() && !view.finger {
                glass_over(ui, Rect::from_min_max(pos2(end - MOVES - 6.0, rect.top() + 1.0), pos2(end + 4.0, rect.bottom() - 1.0)), 40.0, glass(row.lift), lit);
            }
        }
        // The controls at the right. (Their ids are the mod's: the keys on one go with the mod, and not to
        // the next that comes to its place.)
        let controls = Rect::from_min_max(pos2(rect.left() + words_at, rect.top()), pos2(rect.right() - END, rect.bottom()));
        let mut right = ui.new_child(UiBuilder::new().id(Id::new(("load_order_controls", id))).max_rect(controls).layout(Layout::right_to_left(Align::Center)));
        {
            let ui = &mut right;
            ui.spacing_mut().item_spacing.x = 4.0;
            if entry.is_some() {
                let mut on = true;
                let switch = widgets::toggle_named(ui, &mut on, &name).hover_tip(t("Turn the mod on or off for the next game"));
                keys(&switch, true);
                if switch.changed() { asked.action = Some(Action::DisableMod(id.to_string())); }
            } else {
                let away = widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Remove from the load order"));
                keys(&away, true);
                if away.clicked() { asked.action = Some(Action::DisableMod(id.to_string())); }
                ui.add_space(22.0);
            }
            ui.add_space(8.0);
            // (Its moves come up as the pointer or the keys come to it: there all along for them to find. A
            // finger has them in sight.)
            ui.set_opacity(if row.hand.is_some() { 0.0 } else if view.finger { 1.0 } else { lit });
            for (glyph, step, tip) in [(Glyph::Bottom, Step::Bottom, n("Move to the bottom")), (Glyph::Down, Step::Down, n("Load later")), (Glyph::Up, Step::Up, n("Load earlier")), (Glyph::Top, Step::Top, n("Move to the top"))] {
                let enabled = step.to(row.at, row.count) != row.at;
                let button = widgets::icon_button(ui, glyph, enabled).hover_tip(t(tip));
                keys(&button, enabled);
                if button.clicked() { asked.step = Some(step); }
            }
        }
        // (Over all of it.)
        let veil = motion::glide(&ctx, response.id.with("veil"), if about { 0.0 } else { 1.0 }, DIM);
        if veil > 0.0 && ui.is_rect_visible(rect) {
            ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left() + LANE, rect.top()), rect.max), CornerRadius::ZERO, PANEL.gamma_multiply(0.62 * veil));
        }
        asked
    }

    /// A row's words for a screen reader: its place, the mod, and who wins the files it shares.
    fn row_said(&self, row: &Row<'_>, name: &str) -> String {
        let mut said = tf("{n}. {name}", &[("n", &(row.at + 1)), ("name", &name)]);
        if let Shared::Known { over, under } = &row.shared {
            for (others, words) in [(over, WINS), (under, YIELDS)] {
                if others.is_empty() { continue; }
                said.push_str(". ");
                said.push_str(&tf(words, &[("name", &super::listed(&others.iter().map(|(id, _)| self.mod_name(id)).collect::<Vec<_>>()))]));
            }
        }
        said
    }

    /// What the check of the mod `id` found, where the order has to say it: errors, and that it could not be
    /// checked. (Its warnings are for its report: most mods have some.)
    fn check_tells(&self, id: &str) -> Option<(&'static str, Color32)> {
        use crate::validation::ValidationStatus;
        let status = self.mod_validation.status(id);
        matches!(status, ValidationStatus::Failed(_) | ValidationStatus::Ready(ta_data::validation::Status::Errors)).then(|| super::mod_report::validation_badge(&status))
    }

    /// A mod's picture along its row, the glass going on past it where the words begin.
    fn order_picture(&self, ui: &Ui, row: &Row<'_>, response: &Response, lit: f32) {
        let rect = row.rect;
        // (Clear of the line under each row, whatever the pixels.)
        let ppp = ui.pixels_per_point();
        let on_pixel = |y: f32| (y * ppp).round() / ppp;
        let frame = Rect::from_min_max(pos2(rect.left() + PICTURE_AT, on_pixel(rect.top())), pos2(rect.left() + PICTURE_AT + picture_width(rect.width()), on_pixel(rect.bottom() - 1.0)));
        let on = lit > 0.0 && response.hovered() && row.hand.is_none();
        let room = frame.shrink2(vec2(4.0, 3.0));
        if let Some(item) = mod_library::Item::of(&self.mods, row.id) {
            let lean = if motion::reduced(ui.ctx()) { Vec2::ZERO } else { posters::leaning(ui, response, frame, on) };
            self.mod_picture(ui, frame, &item, &mod_wall::Seen { room, large: false, on, near: lit, lean, turn: row.at, lit: None, unmarked: false });
            self.mod_coming(ui, frame, rect.bottom(), row.id, None);
        } else {
            // (Nobody is there: its bay empty, the lamps low, and red.)
            let lights = super::bay::Lights { lamps: motion::lerp(0.20, 0.34, lit), floods: 0.0 };
            self.hangar.paint(ui.painter(), frame, room, &super::bay::Bay { face: None, hue: [1.0, 0.24, 0.16], lights, lean: Vec2::ZERO, near: 0.0 });
        }
        // (Behind the glass: in the shade at its sides.)
        let painter = ui.painter();
        painter.add(metal::hgrad(Rect::from_min_max(frame.min, pos2(frame.left() + 8.0, frame.bottom())), Color32::from_black_alpha(150), Color32::TRANSPARENT));
        painter.add(metal::hgrad(Rect::from_min_max(pos2(frame.right() - 12.0, frame.top()), frame.max), Color32::TRANSPARENT, Color32::from_black_alpha(170)));
    }

    /// A row's words: the mod's name, its version, what there is to say of it (`tags`: the words, their
    /// colour, and the check's own label where it leads to the report); at their end, where there is room,
    /// what it brings; under them the mods it shares files with, where there are any. Returns the check's tag.
    fn order_words(&self, ui: &mut Ui, row: &Row<'_>, name: &str, words: Rect, tags: Vec<(String, Color32, Option<&'static str>)>) -> Option<Response> {
        let ctx = ui.ctx().clone();
        let key = Id::new(("load_order_words", row.id));
        // (Its second line comes in as what it says is known, the first making room.)
        let second = matches!(&row.shared, Shared::Known { over, under } if !over.is_empty() || !under.is_empty()) || row.held;
        let second = motion::glide(&ctx, key, if second { 1.0 } else { 0.0 }, DIM);
        let tag = |(words, colour, _): &(String, Color32, Option<&'static str>)| widgets::galley(ui, RichText::new(words).font(strong(10.0)).color(*colour));
        let marks: Vec<_> = tags.iter().map(|one| (tag(one), one.1, one.2)).collect();
        let taken: f32 = marks.iter().map(|(words, ..)| words.size().x + 12.0 + 8.0).sum();
        let beside = self.beside_name(row.id).map(|words| line(ui, &words, body(12.0), STEEL_DIM, 170.0)).filter(|beside| words.width() - taken - beside.size().x > 120.0);
        let room = words.width() - taken - beside.as_ref().map_or(0.0, |beside| beside.size().x + 8.0);
        let title = line(ui, name, strong(15.5), TEXT_BRIGHT, room);
        let top = words.center().y - (title.size().y + second * (CHIP + 3.0)) * 0.5;
        let painter = ui.painter();
        let shadow = Color32::from_black_alpha(170);
        painter.galley_with_override_text_color(pos2(words.left() + 1.0, top + 1.0), title.clone(), shadow);
        painter.galley(pos2(words.left(), top), title.clone(), TEXT_BRIGHT);
        let holds = self.mod_holds(row.id);
        if !holds.is_empty() && !self.mod_library.order.finger {
            let holds = line(ui, &holds.join(" · "), body(12.0), STEEL_DIM, 220.0);
            if room - title.size().x > holds.size().x + 48.0 {
                painter.galley(pos2(words.right() - 6.0 - holds.size().x, words.center().y - holds.size().y * 0.5), holds, STEEL_DIM);
            }
        }
        let mut x = words.left() + title.size().x + 8.0;
        if let Some(beside) = beside {
            // (On the name's own line of writing.)
            let at = pos2(x, top + title.rows.first().map_or(0.0, |row| row.max_y()) - beside.rows.first().map_or(0.0, |row| row.max_y()) - 1.0);
            x += beside.size().x + 8.0;
            painter.galley(at, beside, STEEL_DIM);
        }
        let mut report = None;
        for (words, colour, check) in marks {
            let rect = Rect::from_min_size(pos2(x, top + (title.size().y - 17.0) * 0.5), vec2(words.size().x + 12.0, 17.0));
            painter.rect(rect, CornerRadius::ZERO, Color32::from_black_alpha(110), Stroke::new(1.0, colour.gamma_multiply(0.5)), StrokeKind::Inside);
            painter.galley(rect.center() - words.size() * 0.5, words.clone(), colour);
            x += rect.width() + 8.0;
            if let Some(label) = check {
                let tag = ui.interact(rect, Id::new(("mod_order_report", row.id)), Sense::click());
                tag.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t(label)));
                widgets::focus_ring(ui, &tag, rect.expand(1.0));
                report = Some(tag.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Open the mod's report (MOD INFO)")));
            } else if self.mods.get(row.id).is_some() {
                ui.interact(rect, Id::new(("load_order_hidden", row.id)), Sense::hover()).hover_tip(t("Hidden from the library: it still loads, in this order."));
            }
        }
        if second > 0.0 { self.shared_chips(ui, row, pos2(words.left(), top + title.size().y + 3.0), words.width(), second); }
        report
    }

    /// Beside a mod's name in the order: its version; and that it is a computer player, where it is
    /// nothing else (it changes nothing another mod does).
    fn beside_name(&self, id: &str) -> Option<String> {
        let entry = self.mods.get(id)?;
        let mut parts = Vec::new();
        if entry.computer_players_only {
            parts.push(ta_ui::i18n::upper(t(mod_library::computer_players_word(entry.info.manifest.computer_players.len()))));
        }
        parts.extend(super::mods::version_told(&entry.info.manifest).map(str::to_string));
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// The mods a mod shares files with, as chips from `at` across `width`, those with the most of them
    /// first: green, an arrow up, where its files win over that one's; amber, an arrow down, where that
    /// one's win over its own; how many. They turn over where they are as that changes. The mod in hand says
    /// it in words, and so it does where there is nothing to win or lose.
    fn shared_chips(&self, ui: &Ui, row: &Row<'_>, at: Pos2, width: f32, shown: f32) {
        let ctx = ui.ctx();
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(shown);
        // (Cut short with "…" where it does not fit, as every other line of the row is.)
        let say = |words: &str| {
            let words = line(ui, words, body(12.0), STEEL, width);
            painter.galley(pos2(at.x, at.y + (CHIP - words.size().y) * 0.5), words, STEEL);
        };
        let Shared::Known { over, under } = &row.shared else {
            if row.held && matches!(row.shared, Shared::Working) { say(t("Working it out…")); }
            return;
        };
        let mut all: Vec<(bool, &String, usize)> = over.iter().map(|(other, n)| (true, other, *n)).chain(under.iter().map(|(other, n)| (false, other, *n))).collect();
        if all.is_empty() {
            if row.held { say(t("It shares no files with the others: its place makes no difference.")); }
            return;
        }
        all.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(b.1)));
        let tell = |up: bool, other: &str, n: usize| if up {
            tf("Files of {source} it replaces: {n}", &[("n", &n), ("source", &self.mod_name(other))])
        } else {
            tf("Its files {source} replaces (loaded later): {n}", &[("n", &n), ("source", &self.mod_name(other))])
        };
        let mut x = at.x;
        for (k, &(up, other, n)) in all.iter().enumerate() {
            let turned = motion::glide(ctx, turn_id(row.id, other), if up { 0.0 } else { 1.0 }, TURN);
            let colour = who_wins(turned);
            let name = self.mod_name(other);
            let words = if row.held { tf(if turned < 0.5 { WINS } else { YIELDS }, &[("name", &name)]) } else { name };
            let words = line(ui, &words, body(11.5), TEXT, if row.held { 230.0 } else { 150.0 });
            let count = widgets::galley(ui, RichText::new(n.to_string()).font(strong(11.0)).color(colour));
            let wide = 21.0 + words.size().x + 6.0 + count.size().x + 8.0;
            // (What does not fit: how many more, the rest under the pointer.)
            let left = all.len() - k;
            if x + wide > at.x + width - if left > 1 { 34.0 } else { 0.0 } {
                let more = all[k..].iter().map(|&(up, other, n)| tell(up, other, n)).collect::<Vec<_>>().join("\n");
                let rect = Rect::from_min_size(pos2(x, at.y), vec2(30.0, CHIP));
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(90));
                painter.text(rect.center(), Align2::CENTER_CENTER, format!("+{left}"), strong(11.0), STEEL);
                if row.hand.is_none() { ui.interact(rect, Id::new(("load_order_more", row.id)), Sense::hover()).hover_tip(more); }
                break;
            }
            // (With a mod in hand, what it has no part in steps back.)
            let about = row.hand.is_none_or(|held| row.held || held == other);
            let mut painter = painter.clone();
            painter.multiply_opacity(motion::glide(ctx, turn_id(row.id, other).with("about"), if about { 1.0 } else { 0.35 }, DIM));
            let rect = Rect::from_min_size(pos2(x, at.y), vec2(wide, CHIP));
            // (Lit up as it turns.)
            let flare = (4.0 * turned * (1.0 - turned)).clamp(0.0, 1.0);
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(130));
            painter.rect(rect, CornerRadius::ZERO, colour.gamma_multiply(0.07 + 0.25 * flare), Stroke::new(1.0, colour.gamma_multiply(0.45 + 0.55 * flare)), StrokeKind::Inside);
            let turn = egui::emath::Rot2::from_angle(turned * std::f32::consts::PI);
            let arrow = [vec2(0.0, -4.0), vec2(4.0, 3.0), vec2(-4.0, 3.0)].map(|corner| pos2(rect.left() + 12.0, rect.center().y) + turn * corner);
            painter.add(egui::Shape::convex_polygon(arrow.to_vec(), colour, Stroke::NONE));
            painter.galley(pos2(rect.left() + 21.0, rect.center().y - words.size().y * 0.5), words, TEXT);
            painter.galley(pos2(rect.right() - 8.0 - count.size().x, rect.center().y - count.size().y * 0.5), count, colour);
            // (In hand, it says it itself: nothing comes up over the others then.)
            if row.hand.is_none() { ui.interact(rect, Id::new(("load_order_shared", row.id, other.as_str())), Sense::hover()).hover_tip(tell(up, other, n)); }
            x += wide + 6.0;
        }
    }

    /// The game itself, at the head of the order: what the others lie on, and how the order works
    /// (or that nothing lies on it). `shift` under its place, the list's view having gone
    /// along with a mod. Until a mod set is saved it has the button that saves one: whether that was pressed.
    fn base_plate(&self, ui: &mut Ui, shift: f32) -> bool {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BASE_ROW), Sense::hover());
        let rect = rect.translate(vec2(0.0, shift));
        if !ui.is_rect_visible(rect) { return false; }
        let whole = rect;
        ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(90));
        ui.painter().add(metal::seam(rect.x_range(), rect.bottom() - 1.0));
        let mut end = whole.right() - END;
        let mut save = false;
        let mods = &self.config.mods;
        let works = if mods.enabled.is_empty() { t("No mods are on: the game plays as it came.") } else { t(LOWER_WINS) };
        if mods.sets.is_empty() && !mods.enabled.is_empty() {
            let spot = Rect::from_min_max(pos2(whole.left() + 200.0, whole.top()), pos2(end, whole.bottom()));
            let mut right = ui.new_child(UiBuilder::new().id(Id::new("load_order_save")).max_rect(spot).layout(Layout::right_to_left(Align::Center)));
            let button = right.add(widgets::ActionButton::secondary("SAVE AS SET…").height(26.0)).hover_tip(t(SAVE_TIP));
            save = button.clicked();
            end = button.rect.left() - 14.0;
        }
        let words = Rect::from_min_max(pos2(rect.left() + GRIP_AT - 2.0, whole.top()), pos2(end, whole.bottom()));
        let mut job = egui::text::LayoutJob::default();
        job.append(t("Base game"), 0.0, egui::TextFormat::simple(strong(14.0), CREAM));
        job.append(works, 12.0, egui::TextFormat::simple(body(12.0), STEEL));
        job.wrap = egui::text::TextWrapping { max_width: words.width().max(1.0), max_rows: 2, ..Default::default() };
        let words_laid = ui.painter().layout_job(job);
        let said = ui.interact(words, Id::new("load_order_base"), Sense::hover());
        said.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}. {works}", t("Base game"))));
        ui.painter().galley(pos2(words.left(), words.center().y - words_laid.size().y * 0.5), words_laid, TEXT);
        said.hover_tip(t("Total Annihilation and TA Reborn's own files, loaded first: every mod goes over them."));
        save
    }

    /// The mods installed but off, under the order, by name (those hidden from the library left out, as
    /// there): a heading, then a tile each to turn it on from here, as many beside each other as there is
    /// room for, all `shift` under their places (the list's view having gone along with a mod). Where none
    /// is, a place for one: the way to the library. `deaf`: the click this frame is another mod's. Each tile
    /// and where it is, and how many are beside each other.
    fn off_tiles(&mut self, ui: &mut Ui, enabled: &[String], shift: f32, deaf: bool, actions: &mut Vec<Action>) -> (Vec<(Id, Rect)>, usize) {
        // (By name already: as the mods folders were looked through.)
        let off: Vec<&modlist::ModEntry> = self.mods.mods.iter()
            .filter(|entry| !enabled.iter().any(|on| on == entry.id()) && !self.config.mods.is_hidden(entry.id()))
            .collect();
        if off.is_empty() {
            ui.add_space(space::M);
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), TILE.y), Sense::hover());
            let rect = Rect::from_min_size(row.min + vec2(LANE, shift), vec2(TILE.x.min(row.width() - LANE), TILE.y));
            let library = super::loadouts::empty_place(ui, rect, Id::new("load_order_library"), t("TO THE LIBRARY"), true);
            if library.clicked() && !deaf { self.mods_tab = ModsTab::Library; }
            return (vec![(library.id, rect)], 1);
        }
        // (A strip of its own under the order, as a library's sections have.)
        ui.add_space(if enabled.is_empty() { 0.0 } else { space::S });
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), OFF_HEAD), Sense::hover());
        let head = head.translate(vec2(0.0, shift));
        if ui.is_rect_visible(head) {
            let title = widgets::galley(ui, RichText::new(tf("OFF · {n}", &[("n", &off.len())])).font(strong(14.0)));
            let left = head.left() + GRIP_AT - 2.0;
            let under = line(ui, t("Installed, not loaded: turn one on to add it to the order."), body(12.5), STEEL, head.right() - END - left - title.size().x - 14.0);
            let painter = ui.painter();
            painter.rect_filled(head, CornerRadius::ZERO, Color32::from_black_alpha(90));
            for y in [head.top(), head.bottom() - 1.0] { painter.add(metal::seam(head.x_range(), y)); }
            let after = left + title.size().x + 14.0;
            screen::lettered(ui, screen::level_with(&title, left, head.center().y), title, CREAM);
            painter.galley(screen::level_with(&under, after, head.center().y), under, STEEL);
        }
        ui.add_space(APART);
        let width = ui.available_width() - LANE - END;
        let across = (((width + APART) / (TILE.x + APART)).floor() as usize).max(1);
        let tile = vec2(((width - (across - 1) as f32 * APART) / across as f32).floor(), TILE.y);
        let down = off.len().div_ceil(across);
        let (list, _) = ui.allocate_exact_size(vec2(ui.available_width(), down as f32 * (tile.y + APART)), Sense::hover());
        let mut over = ui.new_child(UiBuilder::new().max_rect(list));
        let mut turned = None;
        let tiles = off.into_iter().enumerate().map(|(at, entry)| {
            let (row, column) = (at / across, at % across);
            let rect = Rect::from_min_size(pos2(list.left() + LANE + column as f32 * (tile.x + APART), list.top() + row as f32 * (tile.y + APART) + shift), tile);
            if self.off_tile(&mut over, rect, entry) && !deaf { turned = Some((entry.id().to_string(), rect.top())); }
            (Id::new(("load_order_off", entry.id())), rect)
        }).collect();
        if let Some((id, top)) = turned {
            // (It goes up into the order from here.)
            self.mod_library.order.coming = Some((id.clone(), top, ui.input(|i| i.time) + COMES));
            actions.push(Action::EnableMod(id));
        }
        (tiles, across)
    }

    /// A mod installed but off, under the order: its picture in the dark, its name and what it is. A click
    /// turns it on (back where it was in the order, else at its end); its menu on a right-click. Whether it
    /// is to be turned on.
    fn off_tile(&self, ui: &mut Ui, rect: Rect, entry: &modlist::ModEntry) -> bool {
        let id = entry.id();
        let name = crate::supcom::mod_name(&entry.info.manifest);
        let why = self.switch_blocked(id);
        let may = why.is_none();
        let tile = ui.interact(rect, Id::new(("load_order_off", id)), Sense::click());
        tile.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, may, tf("TURN ON {name}", &[("name", &name)])));
        widgets::reveal_focus(ui, &tile);
        if let Some((at, keys)) = crate::library::menu::asked(ui, &tile) {
            crate::library::menu::open(ui.ctx(), super::mods::mod_menu_id(), id, at, keys.then_some(tile.id));
        }
        let clicked = tile.clicked() && may;
        if clicked { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
        let mut tip = why;
        if ui.is_rect_visible(rect) {
            let lit = motion::glide(ui.ctx(), tile.id.with("lit"), if may && (tile.hovered() || tile.has_focus()) { 1.0 } else { 0.0 }, DIM);
            let picture = Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2((rect.width() * 0.31).min(120.0), rect.height() - 2.0));
            let words = Rect::from_min_max(pos2(picture.right() + 10.0, rect.top()), pos2(rect.right() - 30.0, rect.bottom()));
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(80));
            painter.add(wash(rect, lit));
            if let Some(item) = mod_library::Item::of(&self.mods, id) {
                let room = picture.shrink(3.0);
                self.mod_picture(ui, picture, &item, &mod_wall::Seen { room, large: false, on: false, near: lit, lean: Vec2::ZERO, turn: 0, lit: None, unmarked: false });
            }
            painter.add(metal::hgrad(picture.with_min_x(picture.right() - 12.0), Color32::TRANSPARENT, Color32::from_black_alpha(170)));
            painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, LINE.lerp_to_gamma(STEEL, 0.6 * lit)), StrokeKind::Inside);
            widgets::focus_ring(ui, &tile, rect.shrink(2.0));
            // (What a click does: into the order. One that cannot come on says why under the pointer.)
            let cross = pos2(rect.right() - 17.0, rect.center().y);
            if may {
                let ink = Stroke::new(2.2, STEEL_DIM.lerp_to_gamma(LIVE_BRIGHT, lit));
                for along in [vec2(5.5, 0.0), vec2(0.0, 5.5)] { painter.line_segment([cross - along, cross + along], ink); }
            } else {
                painter.text(cross, Align2::CENTER_CENTER, "!", strong(15.0), WARN);
            }
            let title = widgets::fitted_galley(ui, |size| RichText::new(name).font(strong(size)).color(STEEL.lerp_to_gamma(TEXT_BRIGHT, lit)), 13.5, words.width(), 0.86);
            if title.elided { tip.get_or_insert_with(|| name.to_string()); }
            let under = self.off_detail(entry).map(|words_under| line(ui, &words_under, body(11.5), STEEL_DIM, words.width()));
            let top = words.center().y - (title.size().y + under.as_ref().map_or(0.0, |under| under.size().y)) * 0.5;
            let below = top + title.size().y;
            painter.galley(pos2(words.left(), top), title, STEEL);
            if let Some(under) = under { painter.galley(pos2(words.left(), below), under, STEEL_DIM); }
        }
        let tile = if may { tile.on_hover_cursor(egui::CursorIcon::PointingHand) } else { tile };
        if let Some(tip) = tip { tile.hover_tip(tip); }
        clicked
    }

    /// What a mod that is off is, under its name: what it brings, as far as that is counted, or who made it;
    /// else what kind of mod it is, where it is more than a mod.
    fn off_detail(&self, entry: &modlist::ModEntry) -> Option<String> {
        let manifest = &entry.info.manifest;
        let holds = self.mod_holds(entry.id());
        if entry.computer_players_only { return Some(t(mod_library::computer_players_word(manifest.computer_players.len())).to_string()); }
        if !holds.is_empty() { return Some(holds.join(" · ")); }
        if !manifest.authors.is_empty() { return Some(tf("by {team}", &[("team", &super::listed(&manifest.authors))])); }
        mod_library::Item::of(&self.mods, entry.id()).map(|item| item.kind(&self.mods)).filter(|kind| *kind != mod_library::Kind::Mod).map(|kind| t(kind.label()).to_string())
    }

    /// What is told under an order the game can use: which of the mods it loads elsewhere than they stand,
    /// and why. Nothing where it loads them as they stand.
    fn order_foot(&self, enabled: &[String]) -> Vec<String> {
        if !matches!(self.mods.resolution, Resolution::Ok(_)) { return Vec::new(); }
        // (What a mod needs, or asks to come after, loads before it wherever it stands: every
        // difference between the two orders is one of these.)
        let mut elsewhere = Vec::new();
        for (at, id) in enabled.iter().enumerate() {
            let Some(manifest) = self.mods.get(id).map(|entry| &entry.info.manifest) else { continue };
            for other in enabled[at + 1..].iter().filter(|other| manifest.depends.contains(other) || manifest.load_after.contains(other)) {
                elsewhere.push(tf("{name} loads before {other}, as {other} asks.", &[("name", &self.mod_name(other)), ("other", &self.mod_name(id))]));
            }
        }
        elsewhere
    }

    /// What puts right an order the game cannot use.
    fn order_fixes(&self, enabled: &[String]) -> Fixes {
        let mut fixes = Fixes::default();
        for id in enabled {
            for dependency in self.mods.disabled_dependencies(id, enabled) {
                if !fixes.enable.contains(&dependency) { fixes.enable.push(dependency); }
            }
        }
        match &self.mods.blocker {
            Some(Blocker::Gone(gone)) => {
                fixes.away = gone.iter().any(|id| self.mods.may_be_away(id));
                fixes.gone = gone.clone();
            }
            Some(Blocker::Dependency { module, .. } | Blocker::Newer { module }) => fixes.off = vec![module.clone()],
            Some(Blocker::Conflict { module, other }) => fixes.off = vec![module.clone(), other.clone()],
            Some(Blocker::Other) | None => {}
        }
        let needed = enabled.iter().filter_map(|id| self.mods.get(id)).flat_map(|entry| &entry.info.manifest.depends).filter(|id| self.mods.get(id).is_none());
        for id in fixes.gone.iter().chain(needed).filter(|id| !self.mods.may_be_away(id)) {
            match crate::catalogue::get(id) {
                Some(entry) if entry.file.is_some_and(|file| file.can_download()) => {
                    if !fixes.get.iter().any(|known| known.id == entry.id) { fixes.get.push(entry); }
                }
                Some(entry) => if !fixes.show.iter().any(|known| known.id == entry.id) { fixes.show.push(entry); },
                None => fixes.file = true,
            }
        }
        fixes
    }

    /// Whether the fault over the order has a row for the mod `id`: what becomes of its download is
    /// told there.
    pub(crate) fn order_tells_of(&self, id: &str) -> bool {
        matches!(self.mods.resolution, Resolution::Err(_)) && self.order_fixes(&self.config.mods.enabled).get.iter().any(|entry| entry.id == id)
    }

    /// What is wrong with the order, over it, and what puts it right, on a plate with its lamps red.
    fn order_fault(&mut self, ui: &mut Ui, message: &str, enabled: &[String]) {
        widgets::card_accent(ui, Some(RED), |ui| {
            ui.scope(|ui| {
                // (Clear of its lamps.)
                ui.set_max_width((ui.available_width() - 34.0).max(80.0));
                marked_lines(ui, Mark::Error, None, RichText::new(sentence(message)).color(RED));
            });
            self.order_put_right(ui, enabled);
        });
    }

    /// What puts the order right: the mods it asks for, to turn on, to get or to look for.
    fn order_put_right(&mut self, ui: &mut Ui, enabled: &[String]) {
        let fixes = self.order_fixes(enabled);
        let upper = |name: &str| ta_ui::i18n::upper(name);
        // (A download asked for from here: how far it is, or why it failed, where it was asked for.)
        for entry in &fixes.get {
            let Some(stage) = self.installer.stages.get(entry.id).filter(|stage| stage.active() || matches!(stage, Stage::Failed(_))).cloned() else { continue };
            ui.push_id(("order_install", entry.id), |ui| if let Stage::Failed(why) = &stage {
                ui.horizontal_top(|ui| {
                    if widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Dismiss")).clicked() { self.push(Action::DismissInstall(entry.id.into())); }
                    ui.add(egui::Label::new(RichText::new(tf("Could not install {name}: {error}", &[("name", &entry.name), ("error", why)])).color(RED)).wrap());
                });
            } else {
                ui.horizontal_top(|ui| {
                    let name = line(ui, entry.name, strong(14.0), TEXT_BRIGHT, (ui.available_width() - 330.0).max(80.0));
                    getmods::level_with_rail(ui, name.size().y, |ui| ui.add(egui::Label::new(name).selectable(false)));
                    let (share, words) = getmods::stage_progress(&stage, self.installer.own(entry.id));
                    let (_, cancel) = getmods::progress_with_cross(ui, Some(280.0), share, &words);
                    if cancel.hover_tip(t("Cancel")).clicked() { self.push(Action::CancelInstall(entry.id.into())); }
                });
            });
        }
        ui.add_space(space::XS);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            // (Nothing but the folder's coming back brings them: that first.)
            let look = |ui: &mut Ui, main: bool| ui.add(button(n("LOOK AGAIN"), main)).hover_tip(t("Look for new or changed mods")).clicked();
            if fixes.away && look(ui, true) { self.push(Action::LookForMods); }
            for dependency in &fixes.enable {
                if ui.add(button(&tf("TURN ON {name}", &[("name", &upper(&self.mod_name(dependency)))]), true)).clicked() { self.push(Action::EnableMod(dependency.clone())); }
            }
            for entry in &fixes.get {
                if self.installer.stages.get(entry.id).is_some_and(Stage::active) { continue; }
                let wait = self.downloads_wait();
                let get = ui.add_enabled(wait.is_none(), button(&tf("GET {name}", &[("name", &upper(entry.name))]), true));
                let get = match wait { Some(why) => get.disabled_tip(why), None => get.hover_tip(t("Download and install it, then turn it on")) };
                if get.clicked() { self.push(Action::GetMod(entry.id)); }
            }
            // (ModDB did not answer: asked again from here, as in the library.)
            if !fixes.get.is_empty() && !self.offline && self.media.reachable == Some(false) {
                let probing = self.media.probing();
                let retry = ui.add_enabled(!probing, button(n("TRY AGAIN"), false));
                let retry = if probing { retry.disabled_tip(t("Asking ModDB…")) } else { retry.hover_tip(t("Ask ModDB again")) };
                if retry.clicked() { self.push(Action::RetryModDb); }
            }
            for entry in &fixes.show {
                if ui.add(button(&tf("SHOW {name}", &[("name", &upper(entry.name))]), true)).hover_tip(t("Its card in the library says how to get it: its website, or a file you have")).clicked() {
                    self.push(Action::ShowMod(entry.id.to_string()));
                }
            }
            if fixes.file && ui.add(button(n("INSTALL FROM FILE…"), false)).hover_tip(t("Install a mod you have downloaded (or drop it on this window)")).clicked() {
                self.push(Action::BrowsePackage);
            }
            if !fixes.away && !fixes.gone.is_empty() && look(ui, false) { self.push(Action::LookForMods); }
            if let [gone] = fixes.gone.as_slice() {
                if ui.add(button(&tf("TURN OFF {name}", &[("name", &upper(&self.mod_name(gone)))]), false)).clicked() { self.push(Action::TurnOffGone(fixes.gone.clone())); }
            } else if !fixes.gone.is_empty() && ui.add(button(n("TURN THEM OFF"), false)).hover_tip(t("The other mods go on loading in their order. Those turned off keep their places for when they are back.")).clicked() {
                self.push(Action::TurnOffGone(fixes.gone.clone()));
            }
            for id in fixes.off.iter().filter(|id| enabled.contains(id)) {
                if ui.add(button(&tf("TURN OFF {name}", &[("name", &upper(&self.mod_name(id)))]), false)).clicked() { self.push(Action::DisableMod(id.clone())); }
            }
        });
    }
}

/// A button of what puts the order right: `main`, what most would press.
fn button(label: &str, main: bool) -> widgets::ActionButton<'_> {
    if main { widgets::ActionButton::primary(label).height(28.0) } else { widgets::ActionButton::secondary(label).height(28.0) }
}

/// `text` on one line at most `width` wide, cut short with "…" where it is longer.
fn line(ui: &Ui, text: &str, font: egui::FontId, colour: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(RichText::new(text).font(font).color(colour)).into_galley(ui, Some(egui::TextWrapMode::Truncate), width.max(1.0), egui::TextStyle::Body)
}

/// How fast a list runs on (points a second, down) with a row held at the height `y` over its `view`:
/// not at all but near its edges, the faster the further out.
fn run_on(y: f32, view: Rangef) -> f32 {
    const NEAR: f32 = 44.0;
    let out = (y - (view.max - NEAR)).max(0.0) - (view.min + NEAR - y).max(0.0);
    (out / NEAR).clamp(-3.0, 3.0) * 320.0
}

/// The glass under a row, `lift`ed over the others (1: in hand).
fn glass(lift: f32) -> Color32 { PANEL.lerp_to_gamma(PANEL_HI, lift.min(1.0)) }

/// All of the row at `rect` that is lifted with it: right of the lane.
fn whole(rect: Rect) -> Rect { Rect::from_min_max(pos2(rect.left() + LANE, rect.top()), pos2(rect.right() - 4.0, rect.bottom())) }

/// What a row of the order lies on: the screen's own glass, green on it as far as it is `lit`, a hairline under it.
/// Lifted, it is glass of its own over them all, its shadow on theirs.
fn plate(ui: &Ui, rect: Rect, lit: f32, lift: f32) {
    let painter = ui.painter();
    if lift > 0.0 {
        let whole = whole(rect);
        let shadow = egui::Shadow { offset: [0, (10.0 * lift) as i8], blur: (26.0 * lift) as u8, spread: (2.0 * lift) as u8, color: Color32::from_black_alpha((190.0 * lift) as u8) };
        painter.add(shadow.as_shape(whole, CornerRadius::ZERO));
        painter.rect_filled(whole, CornerRadius::ZERO, glass(lift));
        painter.add(wash(whole, lit.max(lift)));
        return;
    }
    painter.add(wash(Rect::from_min_max(pos2(rect.left() + LANE, rect.top()), rect.max), lit));
    painter.add(metal::seam(Rangef::new(rect.left() + LANE, rect.right()), rect.bottom() - 1.0));
}

/// `glass` again over `rect`, as far as `shown`, coming up over `melts` before it: under what comes up over the words.
fn glass_over(ui: &Ui, rect: Rect, melts: f32, glass: Color32, shown: f32) {
    let glass = glass.gamma_multiply(shown);
    let before = Rect::from_min_max(pos2(rect.left() - melts, rect.top()), rect.left_bottom());
    ui.painter().add(metal::hgrad(before, glass.gamma_multiply(0.0), glass));
    ui.painter().add(metal::hgrad(rect, glass, glass));
}

/// A chip's height, on a row's second line.
const CHIP: f32 = 18.0;

/// What the mod in hand says of those it shares files with; and how the order works, on the game's row.
const WINS: &str = n("wins over {name}");
const YIELDS: &str = n("gives way to {name}");
const LOWER_WINS: &str = n("Loaded first. Where two mods change the same file, the lower one wins.");
pub(super) const SAVE_TIP: &str = n("Keep this load order by a name, to come back to it in one go");
pub(super) const NONE_ON: &str = n("Turn mods on first: a set is the order of the mods that are on.");

/// How far the word on who wins between a mod and another it shares files with has turned over: 0 the mod,
/// 1 the other; and its colour.
fn turn_id(id: &str, other: &str) -> Id { Id::new(("load_order_turn", id, other)) }
fn who_wins(turned: f32) -> Color32 { GREEN.lerp_to_gamma(WARN, turned) }

/// The groove down the left of the rows, from the game's to the last, a tap from it to each (`taps`: how
/// far down): what joins those that share files lights up in it. None where nothing lies on the game's.
fn lane(ui: &Ui, left: f32, taps: &[f32]) {
    if taps.len() < 2 { return; }
    let x = left + LANE * 0.5 - 1.0;
    let painter = ui.painter();
    for y in taps { painter.hline(Rangef::new(x, left + LANE), *y, Stroke::new(3.0, Color32::from_black_alpha(120))); }
    let down = taps.iter().fold(Rangef::NOTHING, |down, y| Rangef::new(down.min.min(*y), down.max.max(*y)));
    painter.vline(x, down.expand(1.5), Stroke::new(5.0, Color32::from_black_alpha(130)));
    painter.vline(x + 3.0, down, Stroke::new(1.0, Color32::from_white_alpha(16)));
}

/// The rows of the mods the one at `index` shares files with, joined to it down the lane at their left:
/// green to those whose files it replaces (`over`), amber to those replacing its own (`under`), turning
/// over as its chips do; a light of that colour on them.
fn join_shared(ui: &Ui, rows: &[Rect], order: &[String], index: usize, over: &[String], under: &[String]) {
    let (Some(&from), Some(id)) = (rows.get(index), order.get(index)) else { return };
    let painter = ui.painter();
    let x = from.left() + LANE * 0.5 - 1.0;
    let mut joined: Vec<(Rect, Color32)> = [(over, 0.0), (under, 1.0)].into_iter().flat_map(|(others, turned)| others.iter().map(move |other| (other, turned)))
        .filter_map(|(other, turned)| Some((*order.iter().position(|id| id == other).and_then(|at| rows.get(at))?, who_wins(motion::glide(ui.ctx(), turn_id(id, other), turned, TURN))))).collect();
    if joined.is_empty() { return; }
    // (The farthest first: each line lies over the ones that go on past it.)
    let far = |rect: &Rect| (rect.center().y - from.center().y).abs();
    joined.sort_by(|a, b| far(&b.0).total_cmp(&far(&a.0)));
    let ends = joined.iter().fold(Rangef::point(from.center().y), |ends, (rect, _)| Rangef::new(ends.min.min(rect.center().y), ends.max.max(rect.center().y)));
    painter.vline(x, ends, Stroke::new(5.0, Color32::from_black_alpha(190)));
    for (to, colour) in &joined {
        let plate = Rect::from_min_max(pos2(to.left() + LANE, to.top() + 1.0), to.max);
        painter.add(metal::hgrad(plate.with_max_x(plate.left() + 70.0), colour.gamma_multiply(0.20), colour.gamma_multiply(0.0)));
        painter.rect_filled(plate.with_max_x(plate.left() + 3.0), CornerRadius::ZERO, *colour);
        painter.vline(x, Rangef::new(from.center().y.min(to.center().y), from.center().y.max(to.center().y)), Stroke::new(2.0, colour.gamma_multiply(0.9)));
    }
    for (at, colour) in joined.iter().map(|(rect, colour)| (rect.center().y, *colour)).chain(std::iter::once((from.center().y, LIVE_BRIGHT))) {
        painter.hline(Rangef::new(x, from.left() + LANE), at, Stroke::new(2.0, colour.gamma_multiply(0.9)));
        painter.rect_filled(Rect::from_center_size(pos2(x, at), Vec2::splat(8.0)), CornerRadius::ZERO, Color32::from_black_alpha(210));
        painter.rect_filled(Rect::from_center_size(pos2(x, at), Vec2::splat(5.0)), CornerRadius::ZERO, colour);
    }
}

/// The arrow keys in the order: from mod to mod down its `plates`, along one to its buttons, and on into the
/// `tiles` of those off, so many `across`.
fn order_arrows(ui: &Ui, plates: Vec<(Id, Rect)>, tiles: Vec<(Id, Rect)>, across: usize) {
    let (on, off) = (plates.len(), tiles.len());
    let drawn: Vec<crate::library::Drawn> = plates.into_iter().chain(tiles).enumerate().map(|(at, (id, rect))| (at, id, rect)).collect();
    let rows = || (0..on).map(|at| (at, 1)).chain((0..off).step_by(across).map(|at| (on + at, across.min(off - at)))).collect();
    if let Some(at) = crate::library::arrows(ui, &drawn, rows) { ui.scroll_to_rect(drawn[at].2, None); }
}

/// A mark, a caption after it (if any: marked with `n`, translated here) and words wrapped
/// beside them: the words' second line under their first, not under the mark; the mark and the
/// caption level with the first line.
pub(super) fn marked_lines(ui: &mut Ui, mark: Mark, caption: Option<&str>, words: RichText) {
    ui.horizontal_top(|ui| {
        let line = ui.text_style_height(&egui::TextStyle::Body).max(18.0);
        ui.allocate_ui_with_layout(vec2(0.0, line), Layout::left_to_right(Align::Center), |ui| {
            widgets::status_mark(ui, mark);
            if let Some(caption) = caption { ui.label(widgets::caption(caption)); }
        });
        ui.add(egui::Label::new(words).wrap());
    });
}

#[cfg(test)]
pub(super) mod tests {
    use egui::{Event, Key, Modifiers};

    use super::*;
    use crate::pages::mods::tests::{at, click, ids, key, launcher, settle, texts, whole_frame};

    /// The load order on show, `mods` installed and on, everything lying where it belongs.
    fn order_of(name: &str, mods: &[&str]) -> (egui::Context, LauncherApp, std::path::PathBuf) {
        let all: Vec<(&str, &str, &[&str])> = mods.iter().map(|id| (*id, "", &[][..])).collect();
        let (ctx, mut app, dir) = launcher(name, &all);
        app.config.mods.enabled = ids(mods);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        rest(&ctx, &mut app);
        (ctx, app, dir)
    }

    /// Two seconds without a hand on it: everything lies where it belongs again.
    fn rest(ctx: &egui::Context, app: &mut LauncherApp) {
        for _ in 0..120 { whole_frame(ctx, app, Vec::new()); }
    }

    fn row(ctx: &egui::Context, id: &str) -> Rect {
        ctx.read_response(Id::new(("load_order_row", id))).expect("its row").rect
    }

    /// Where a row's ▼ is (its switch right of it, and the button to the bottom), and its words.
    fn down(row: Rect) -> Pos2 { pos2(row.right() - 135.0, row.center().y) }
    fn words(row: Rect) -> Pos2 { pos2(row.left() + words_at(row.width()) + 20.0, row.center().y) }

    fn press(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    /// The mouse takes hold of what is at `from`, and goes to `to` in a few frames.
    fn drag(ctx: &egui::Context, app: &mut LauncherApp, from: Pos2, to: Pos2) {
        whole_frame(ctx, app, vec![Event::PointerMoved(from), press(from, true)]);
        for step in 1..=5 { whole_frame(ctx, app, vec![Event::PointerMoved(from + (to - from) * (step as f32 / 5.0))]); }
        whole_frame(ctx, app, Vec::new());
    }

    /// The last notice's UNDO pressed, once its turn to show has come and it has slid in.
    pub(in crate::pages) fn undo(ctx: &egui::Context, app: &mut LauncherApp) {
        let shows = |app: &mut LauncherApp| at(&whole_frame(ctx, app, Vec::new()).0, "UNDO");
        assert!((0..1200).any(|_| shows(app).is_some()), "no notice with UNDO: {:?}", app.last_notice_words());
        for _ in 0..40 { shows(app); }
        let button = shows(app).expect("still there");
        for events in click(button) { whole_frame(ctx, app, events); }
    }

    /// ▼ pressed again where it was pressed goes on with the same mod, whichever mod's has come
    /// under the pointer (it took the next one down, and both were where they had been); a while
    /// later, or elsewhere, it is the button it shows. The list goes along with a mod in it.
    #[test]
    fn a_button_pressed_again_goes_on_with_its_mod() {
        let (ctx, mut app, dir) = order_of("press_again", &["a", "b", "c", "d", "e"]);
        let spot = down(row(&ctx, "a"));
        for _ in 0..2 { for events in click(spot) { whole_frame(&ctx, &mut app, events); } }
        assert_eq!(app.config.mods.enabled, ["b", "c", "a", "d", "e"]);
        rest(&ctx, &mut app);
        for events in click(spot) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["c", "b", "a", "d", "e"], "a while later: the mod there now");
        for events in click(down(row(&ctx, "d"))) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["c", "b", "a", "e", "d"], "elsewhere: the mod there");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);

        // A list longer than the page: its view goes with the mod, the button under the pointer.
        let many: Vec<String> = (0..30).map(|at| format!("m{at:02}")).collect();
        let (ctx, mut app, dir) = order_of("press_along", &many.iter().map(String::as_str).collect::<Vec<_>>());
        let spot = down(row(&ctx, "m03"));
        for _ in 0..3 { for events in click(spot) { whole_frame(&ctx, &mut app, events); } }
        assert_eq!(app.config.mods.enabled.iter().position(|id| id == "m03"), Some(6));
        rest(&ctx, &mut app);
        assert!((down(row(&ctx, "m03")).y - spot.y).abs() < 0.5, "still under the pointer: {:?} for {spot:?}", down(row(&ctx, "m03")));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod clicked has the keys: Alt with the arrows takes it a place (they were the next
    /// control's until the row was found with Tab), with End to the bottom; and Enter pressed again
    /// on a button of its goes on with it.
    #[test]
    fn a_mod_clicked_has_the_keys() {
        let (ctx, mut app, dir) = order_of("click_keys", &["a", "b", "c", "d", "e"]);
        let name = words(row(&ctx, "b"));
        for events in click(name) { whole_frame(&ctx, &mut app, events); }
        let (_, focus) = whole_frame(&ctx, &mut app, vec![key(Key::ArrowDown, Modifiers::ALT)]);
        assert_eq!(app.config.mods.enabled, ["a", "c", "b", "d", "e"]);
        assert!(focus.is_some_and(|name| name.contains("b mod")), "the keys go with it");
        whole_frame(&ctx, &mut app, vec![key(Key::End, Modifiers::ALT)]);
        assert_eq!(app.config.mods.enabled, ["a", "c", "d", "e", "b"]);
        whole_frame(&ctx, &mut app, vec![key(Key::Home, Modifiers::ALT)]);
        assert_eq!(app.config.mods.enabled, ["b", "a", "c", "d", "e"]);
        rest(&ctx, &mut app);
        // (Its switch, the button to the bottom, ▼.)
        for _ in 0..3 { whole_frame(&ctx, &mut app, vec![key(Key::Tab, Modifiers::NONE)]); }
        for _ in 0..2 { whole_frame(&ctx, &mut app, vec![key(Key::Enter, Modifiers::NONE)]); whole_frame(&ctx, &mut app, Vec::new()); }
        assert_eq!(app.config.mods.enabled, ["a", "c", "b", "d", "e"], "the same mod twice");
        // (On its button as on its row.)
        whole_frame(&ctx, &mut app, vec![key(Key::ArrowDown, Modifiers::ALT)]);
        assert_eq!(app.config.mods.enabled, ["a", "c", "d", "b", "e"]);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod dragged lands where it is let go, the others having made room; also where the pointer
    /// goes as it lets go, as a finger does (nothing moved). Escape puts it back, and so does its
    /// going back over its own place.
    #[test]
    fn a_mod_dragged_lands_where_it_is_let_go() {
        for finger in [false, true] {
            let (ctx, mut app, dir) = order_of(if finger { "drag_gone" } else { "drag" }, &["a", "b", "c", "d", "e"]);
            let (from, to) = (row(&ctx, "a").left_center() + vec2(100.0, 5.0), row(&ctx, "c").left_center() + vec2(100.0, 8.0));
            drag(&ctx, &mut app, from, to);
            assert!(app.mod_library.order.rows.holds("a"));
            assert_eq!(app.config.mods.enabled, ["a", "b", "c", "d", "e"], "nothing moves until it is let go");
            let mut events = vec![press(to, false)];
            if finger { events.push(Event::PointerGone); }
            whole_frame(&ctx, &mut app, events);
            assert_eq!(app.config.mods.enabled, ["b", "c", "a", "d", "e"]);
            assert!(app.mod_library.order.rows.hand.is_none());
            // Escape while it is held.
            rest(&ctx, &mut app);
            let from = row(&ctx, "e").left_center() + vec2(100.0, 0.0);
            drag(&ctx, &mut app, from, row(&ctx, "b").left_center() + vec2(100.0, 0.0));
            whole_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
            assert!(app.mod_library.order.rows.hand.is_none(), "put back");
            whole_frame(&ctx, &mut app, vec![press(from, false)]);
            rest(&ctx, &mut app);
            assert_eq!(app.config.mods.enabled, ["b", "c", "a", "d", "e"]);
            assert!(row(&ctx, "e").top() > row(&ctx, "d").top(), "in its place again");
            drop(app);
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Held at the list's foot, a mod is carried past what was in sight when it was taken: the list
    /// runs on under it, no further than its last mod, and back up at its head.
    #[test]
    fn the_list_runs_on_at_its_edges() {
        let many: Vec<String> = (0..30).map(|at| format!("m{at:02}")).chain(std::iter::once("spare".into())).collect();
        let (ctx, mut app, dir) = order_of("run_on", &many.iter().map(String::as_str).collect::<Vec<_>>());
        // (One off, in the tray under the order: the mod held is not carried in among those.)
        app.config.mods.enabled.pop();
        app.mods.refresh(&app.config.mods.enabled);
        rest(&ctx, &mut app);
        let first = row(&ctx, "m01");
        let from = first.left_center() + vec2(100.0, 0.0);
        drag(&ctx, &mut app, from, pos2(from.x, 890.0));
        for _ in 0..400 { whole_frame(&ctx, &mut app, Vec::new()); }
        assert_eq!(app.mod_library.order.rows.hand.as_ref().map(|hand| hand.slot), Some(29), "past the others");
        let tray = ctx.read_response(Id::new(("load_order_off", "spare"))).map(|response| response.rect.top());
        assert!(tray.is_none_or(|top| top > row(&ctx, "m29").bottom()), "the order's last mod is the last it goes by");
        // (Over the game's plate, at the list's head.)
        let head = first.top() - first.height() - BASE_ROW;
        whole_frame(&ctx, &mut app, vec![Event::PointerMoved(pos2(from.x, head))]);
        for _ in 0..400 { whole_frame(&ctx, &mut app, Vec::new()); }
        assert_eq!(app.mod_library.order.rows.hand.as_ref().map(|hand| hand.slot), Some(0), "and all the way back");
        whole_frame(&ctx, &mut app, vec![press(pos2(from.x, head), false)]);
        assert_eq!(app.config.mods.enabled[..3], ["m01", "m00", "m02"]);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A finger's swipe over the rows scrolls the list, as any other: a mod is taken by its grip.
    #[test]
    fn a_finger_takes_a_mod_by_its_grip() {
        let (ctx, mut app, dir) = order_of("finger", &["a", "b", "c", "d", "e"]);
        let touch = |phase, pos| Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos, force: None };
        for (across, taken) in [(words(row(&ctx, "b")).x - row(&ctx, "b").left(), false), (20.0, true)] {
            // (A tap first: what a touch is, is known from the one before.)
            let from = row(&ctx, "b").left_center() + vec2(across, 0.0);
            whole_frame(&ctx, &mut app, vec![touch(egui::TouchPhase::Start, from), Event::PointerMoved(from), press(from, true)]);
            whole_frame(&ctx, &mut app, vec![touch(egui::TouchPhase::End, from), press(from, false), Event::PointerGone]);
            whole_frame(&ctx, &mut app, vec![touch(egui::TouchPhase::Start, from), Event::PointerMoved(from), press(from, true)]);
            for step in 1..=5 {
                let to = from + vec2(0.0, step as f32 * 15.0);
                whole_frame(&ctx, &mut app, vec![touch(egui::TouchPhase::Move, to), Event::PointerMoved(to)]);
            }
            assert_eq!(app.mod_library.order.rows.holds("b"), taken, "{across} across");
            let to = from + vec2(0.0, 75.0);
            whole_frame(&ctx, &mut app, vec![touch(egui::TouchPhase::End, to), press(to, false), Event::PointerGone]);
            rest(&ctx, &mut app);
        }
        assert_eq!(app.config.mods.enabled, ["a", "c", "b", "d", "e"]);
        // (The mouse takes it anywhere again.)
        let from = words(row(&ctx, "e"));
        whole_frame(&ctx, &mut app, vec![Event::PointerMoved(from)]);
        drag(&ctx, &mut app, from, words(row(&ctx, "a")));
        assert!(app.mod_library.order.rows.holds("e"));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Where a mod is moved, who wins the files it shares is known at once: nothing is read again,
    /// and no row says it is being worked out.
    #[test]
    fn a_move_reads_nothing_again() {
        let (ctx, mut app, dir) = order_of("reads_once", &["a", "b", "c"]);
        for id in ["a", "b"] {
            std::fs::create_dir_all(dir.join("mods").join(id).join("units")).unwrap();
            std::fs::write(dir.join("mods").join(id).join("units/tank.fbi"), id).unwrap();
        }
        app.refresh_mods();
        for _ in 0..500 {
            if at(&settle(&ctx, &mut app), "Working it out…").is_none() && app.mod_library.shares.idle() { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let known = |app: &LauncherApp| {
            let on = &app.config.mods.enabled;
            let place: BTreeMap<&str, usize> = on.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
            app.mod_library.shares.of("a", &place, app.mod_library.shares.whole(&app.mods, on))
        };
        assert_eq!(known(&app), Shared::Known { over: Vec::new(), under: vec![("b".into(), 1)] });
        let (read, look) = (app.mod_library.shares.read, app.mods.look);
        let name = words(row(&ctx, "a"));
        for events in click(name) { whole_frame(&ctx, &mut app, events); }
        let (shown, _) = whole_frame(&ctx, &mut app, vec![key(Key::End, Modifiers::ALT)]);
        assert_eq!(app.config.mods.enabled, ["b", "c", "a"]);
        assert_eq!(known(&app), Shared::Known { over: vec![("b".into(), 1)], under: Vec::new() }, "the other way round");
        assert!(at(&shown, "Working it out…").is_none());
        // (Another test's launcher setting the language, which is the whole program's, has the mods
        // looked through again, and then they are read.)
        assert!(app.mod_library.shares.read == read || app.mods.look != look);
        // (The window left and come back to, the mods are looked through again: what is known of
        // them stands meanwhile.)
        app.discover_mods();
        assert!(at(&settle(&ctx, &mut app), "Working it out…").is_none());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What is wrong with the order, and what puts it right, stand over the list: in sight with
    /// however many mods, in the smallest window too, where the list has room for a mod at least.
    #[test]
    fn a_fault_stands_over_a_long_order_in_a_small_window() {
        use eframe::App as _;
        let many: Vec<String> = (0..30).map(|at| format!("m{at:02}")).collect();
        let (ctx, mut app, dir) = order_of("fault_over", &many.iter().map(String::as_str).collect::<Vec<_>>());
        app.config.mods.enabled.push("ghost-mod".into());
        app.mods.refresh(&app.config.mods.enabled);
        let mut frame = eframe::Frame::_new_kittest();
        let mut shown = Vec::new();
        for _ in 0..4 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(940.0, 600.0))), ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| {
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
            });
            output.textures_delta.clear();
            shown = texts(&output);
        }
        let turn_off = shown.iter().find(|(text, _)| text == "TURN OFF GHOST-MOD").expect("what puts it right").1;
        assert!(turn_off.max.y < 600.0, "in sight: {turn_off:?}");
        assert!(row(&ctx, "m00").min.y > turn_off.max.y, "over the list");
        assert!(app.mod_library.order.least > turn_off.max.y - 100.0 + ROW, "the page makes room for a mod under it: {}", app.mod_library.order.least);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The mods on that are found nowhere are one fault, all of them named: TURN THEM OFF leaves the
    /// others in their order, the game starting with them, and UNDO is the order exactly as it was.
    #[test]
    fn mods_gone_are_turned_off_in_one_go_and_back() {
        let (ctx, mut app, dir) = order_of("gone", &["a", "b", "c"]);
        let before = ids(&["ghost-one", "a", "b", "ghost-two", "c"]);
        app.config.mods.enabled = before.clone();
        app.mods.refresh(&app.config.mods.enabled);
        let shown = settle(&ctx, &mut app);
        assert!(at(&shown, "2 mods that are on are not there: ghost-one and ghost-two").is_some(), "{shown:?}");
        assert!(at(&shown, "LOOK AGAIN").is_some() && at(&shown, "INSTALL FROM FILE…").is_some(), "{shown:?}");
        for events in click(at(&shown, "TURN THEM OFF").expect("its button")) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["a", "b", "c"]);
        assert!(matches!(app.mods.resolution, Resolution::Ok(_)));
        undo(&ctx, &mut app);
        assert_eq!(app.config.mods.enabled, before);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Under an order the game can use, a line says which of the mods it loads elsewhere than they stand
    /// (one another asks to come after), and nothing where it loads them so.
    #[test]
    fn a_mod_loaded_elsewhere_than_it_stands_is_told_under_the_order() {
        let (ctx, mut app, dir) = launcher("order_foot", &[("a", "load_after = [\"c\"]\n", &[]), ("b", "", &[]), ("c", "", &[])]);
        app.config.mods.enabled = ids(&["b", "c", "a"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        settle(&ctx, &mut app);
        assert!(app.order_foot(&app.config.mods.enabled).is_empty(), "as they stand");
        app.config.mods.enabled = ids(&["a", "b", "c"]);
        app.mods.refresh(&app.config.mods.enabled);
        assert_eq!(app.order_foot(&app.config.mods.enabled), ["c mod loads before a mod, as a mod asks."]);
        assert!(at(&settle(&ctx, &mut app), "c mod loads before a mod, as a mod asks.").is_some());
        assert!(matches!(&app.mods.resolution, Resolution::Ok(order) if order.iter().position(|id| id == "c") < order.iter().position(|id| id == "a")), "as the game does");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod set forgotten in SAVE AS SET… keeps its row, to put it back; the dialog closed, a
    /// notice's UNDO brings those forgotten back, each where it was.
    #[test]
    fn a_mod_set_forgotten_can_be_put_back() {
        let (ctx, mut app, dir) = order_of("forget_sets", &["a", "b"]);
        for name in ["First", "Second", "Third"] { app.config.mods.save_set(name, &ids(&["a"])); }
        let before = app.config.mods.sets.clone();
        let names = |app: &LauncherApp| app.config.mods.sets.iter().map(|set| set.name.clone()).collect::<Vec<_>>();
        app.apply(Action::SaveModSetAs(ids(&["a", "b"])), &eframe::Frame::_new_kittest());
        let turn = |app: &mut LauncherApp, name: &str| {
            let shown = settle(&ctx, app);
            let row = shown.iter().rfind(|(text, _)| text == name).expect("its row").1;
            for events in click(pos2(row.left() - 21.0, row.center().y)) { whole_frame(&ctx, app, events); }
        };
        turn(&mut app, "Second");
        assert_eq!(names(&app), ["First", "Third"]);
        assert!(at(&settle(&ctx, &mut app), "Forgotten").is_some(), "its row stays");
        turn(&mut app, "Second");
        assert_eq!(app.config.mods.sets, before, "put back where it was");
        turn(&mut app, "First");
        turn(&mut app, "Third");
        assert_eq!(names(&app), ["Second"]);
        whole_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(app.mod_set_dialog.is_none());
        assert_eq!(app.last_notice_words(), Some(("The mod sets First and Third are forgotten: their mods stay as they are.".into(), Some("UNDO"))));
        undo(&ctx, &mut app);
        assert_eq!(app.config.mods.sets, before);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What is written on a mod's plate.
    fn plate_says(ctx: &egui::Context, app: &mut LauncherApp, id: &str) -> Vec<String> {
        let (shown, _) = whole_frame(ctx, app, Vec::new());
        let plate = row(ctx, id);
        shown.into_iter().filter(|(_, rect)| plate.contains(rect.center())).map(|(text, _)| text).collect()
    }

    /// With a mod in hand, who would win the files it shares is told as it would be, were it let go there
    /// (nothing has moved yet), by the order the game would load them in: one that asks to come after
    /// another wins over it wherever it is held. Put back, it is as it was.
    #[test]
    fn who_would_win_is_told_while_a_mod_is_in_hand() {
        for (asks, held, over) in [("", "a", true), ("load_after = [\"b\"]\n", "a", true), ("load_after = [\"a\"]\n", "b", true)] {
            let (first, second) = if held == "a" { ("a", "b") } else { ("b", "a") };
            let extra = |id: &str| if id == held { asks } else { "" };
            let (ctx, mut app, dir) = launcher("in_hand", &[("a", extra("a"), &[]), ("b", extra("b"), &[]), ("c", "", &[])]);
            for id in ["a", "b"] {
                std::fs::create_dir_all(dir.join("mods").join(id).join("units")).unwrap();
                std::fs::write(dir.join("mods").join(id).join("units").join("tank.fbi"), id).unwrap();
            }
            app.refresh_mods();
            app.config.mods.enabled = ids(&[first, second, "c"]);
            app.mods.refresh(&app.config.mods.enabled);
            app.mods_tab = ModsTab::LoadOrder;
            for _ in 0..500 {
                settle(&ctx, &mut app);
                if app.mod_library.shares.idle() { break; }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            rest(&ctx, &mut app);
            let other = format!("{second} mod");
            let said = plate_says(&ctx, &mut app, held);
            assert!(said.contains(&other) && !said.iter().any(|text| text.contains("wins over") || text.contains("gives way")), "its chip: {said:?}");
            // (In hand where it was: first of the two, unless it asks to come after the other.)
            let from = words(row(&ctx, held));
            drag(&ctx, &mut app, from, from + vec2(0.0, 9.0));
            for _ in 0..30 { whole_frame(&ctx, &mut app, Vec::new()); }
            let word = if asks.is_empty() { "gives way to" } else { "wins over" };
            assert!(plate_says(&ctx, &mut app, held).contains(&format!("{word} {other}")), "{:?}", plate_says(&ctx, &mut app, held));
            // (Past the other.)
            let to = from + vec2(0.0, pitch(&ctx) + 6.0);
            whole_frame(&ctx, &mut app, vec![Event::PointerMoved(to)]);
            for _ in 0..30 { whole_frame(&ctx, &mut app, Vec::new()); }
            assert_eq!(app.config.mods.enabled, [first, second, "c"], "nothing has moved yet");
            assert_eq!(app.mod_library.order.would.as_ref().map(|would| would.loads.clone()), Some(ids(&[second, first, "c"])));
            assert_eq!(plate_says(&ctx, &mut app, held).contains(&format!("wins over {other}")), over, "{:?}", plate_says(&ctx, &mut app, held));
            whole_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
            whole_frame(&ctx, &mut app, vec![press(to, false)]);
            rest(&ctx, &mut app);
            assert!(app.mod_library.order.would.is_none());
            let said = plate_says(&ctx, &mut app, held);
            assert!(said.contains(&other) && !said.iter().any(|text| text.contains("wins over")), "as it was: {said:?}");
            drop(app);
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// A click anywhere on the tile of a mod that is off turns it on: it goes up into the order from there.
    /// One that cannot come on stays.
    #[test]
    fn a_mod_goes_up_into_the_order_from_its_tile() {
        let (ctx, mut app, dir) = launcher("from_tile", &[("a", "", &[]), ("b", "", &[]), ("d", "", &[]), ("future", "requires_reborn = \"99.0\"\n", &[])]);
        app.config.mods.enabled = ids(&["a", "b"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        rest(&ctx, &mut app);
        let tile = |id: &str| ctx.read_response(Id::new(("load_order_off", id))).map(|response| response.rect);
        for events in click(tile("future").expect("its tile").center()) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["a", "b"]);
        let from = tile("d").expect("its tile");
        for events in click(from.center()) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["a", "b", "d"]);
        whole_frame(&ctx, &mut app, Vec::new());
        let way = row(&ctx, "d").top();
        let place = row(&ctx, "b").bottom();
        assert!((from.top() - way).abs() < (from.top() - place) * 0.5, "on its way from the tile at {from:?}: {way}, to {place}");
        rest(&ctx, &mut app);
        assert!((row(&ctx, "d").top() - row(&ctx, "b").bottom()).abs() < 0.5, "in its place");
        assert!(tile("d").is_none());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// In a window of 1120 by 720, six plates and the game's are in sight whole, with the mod sets' cards over them too.
    #[test]
    fn six_plates_are_in_sight_in_a_window_of_the_usual_size() {
        let many: Vec<String> = (0..12).map(|at| format!("m{at:02}")).collect();
        let (ctx, mut app, dir) = order_of("in_sight", &many.iter().map(String::as_str).collect::<Vec<_>>());
        app.mods_tab = ModsTab::LoadOrder;
        let mut frame = eframe::Frame::_new_kittest();
        for sets in [0, 1, 20] {
            for at in 0..sets { app.config.mods.save_set(&format!("Set {at}"), &ids(&["m00", "m01"])); }
            for _ in 0..4 {
                use eframe::App as _;
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))), ..Default::default() };
                let mut output = ctx.run_ui(raw, |ui| {
                    app.logic(ui.ctx(), &mut frame);
                    app.ui(ui, &mut frame);
                });
                output.textures_delta.clear();
            }
            // (What of each the list shows: all of it.)
            let whole = many.iter().filter(|id| ctx.read_response(Id::new(("load_order_row", id.as_str()))).is_some_and(|plate| plate.interact_rect.contains_rect(plate.rect.shrink(0.5)))).count();
            assert!(whole >= 6, "{whole} plates with {sets} sets, the first at {:?}", row(&ctx, "m00"));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The arrows go on from the order's last mod among those that are off, side by side, and back up; along
    /// a plate they go to its buttons still.
    #[test]
    fn the_arrows_go_on_among_the_mods_that_are_off() {
        let (ctx, mut app, dir) = order_of("arrows_off", &["a", "b", "c", "d", "e"]);
        app.config.mods.enabled = ids(&["a", "b"]);
        app.mods.refresh(&app.config.mods.enabled);
        rest(&ctx, &mut app);
        for events in click(words(row(&ctx, "b"))) { whole_frame(&ctx, &mut app, events); }
        let go = |app: &mut LauncherApp, to: Key| {
            whole_frame(&ctx, app, vec![key(to, Modifiers::NONE)]);
            whole_frame(&ctx, app, Vec::new());
            ctx.memory(|memory| memory.focused())
        };
        let (plate, tile) = (|id: &str| Some(Id::new(("load_order_row", id))), |id: &str| Some(Id::new(("load_order_off", id))));
        assert_eq!(go(&mut app, Key::ArrowDown), tile("c"));
        assert_eq!(go(&mut app, Key::ArrowRight), tile("d"), "beside it");
        assert_eq!(go(&mut app, Key::ArrowUp), plate("b"));
        assert_eq!(go(&mut app, Key::ArrowUp), plate("a"));
        let control = go(&mut app, Key::ArrowRight);
        assert!(control.is_some() && control != plate("a") && control != plate("b") && control != tile("c"), "in to its own buttons: {control:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A mod whose switch goes with it as it goes off (out of the order, out of the library's ON) is told
    /// of, with UNDO: the order exactly as it was. One whose card stays is not; and the notice goes once the
    /// mod is on again by hand.
    #[test]
    fn a_mod_that_leaves_the_page_as_it_goes_off_comes_back_with_undo() {
        let (ctx, mut app, dir) = order_of("undo_off", &["a", "b", "c"]);
        app.mods_tab = ModsTab::Library;
        app.apply(Action::DisableMod("b".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.mods.enabled, ["a", "c"]);
        assert_eq!(app.last_notice_words(), None, "its card stays, with its switch");
        app.apply(Action::EnableMod("b".into()), &eframe::Frame::_new_kittest());
        app.mod_library.filter = mod_library::Filter::Enabled;
        app.apply(Action::DisableMod("b".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.last_notice_words(), Some(("b mod is off.".into(), Some("UNDO"))));
        app.apply(Action::EnableMod("b".into()), &eframe::Frame::_new_kittest());
        assert_eq!(app.config.mods.enabled, ["a", "b", "c"], "by hand");
        rest(&ctx, &mut app);
        assert_eq!(app.last_notice_words(), None, "nothing to undo");
        app.mods_tab = ModsTab::LoadOrder;
        rest(&ctx, &mut app);
        let switch = pos2(row(&ctx, "a").right() - 36.0, row(&ctx, "a").center().y);
        for events in click(switch) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["b", "c"]);
        assert_eq!(app.last_notice_words(), Some(("a mod is off.".into(), Some("UNDO"))));
        undo(&ctx, &mut app);
        assert_eq!(app.config.mods.enabled, ["a", "b", "c"]);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Ctrl+Z takes back the changes made to the order since it is on show, one after the other, whatever
    /// made them; Ctrl+Y makes them again, until another is made. Come back to later, there is nothing to
    /// take back.
    #[test]
    fn changes_to_the_order_are_taken_back_one_by_one() {
        let (ctx, mut app, dir) = order_of("history", &["a", "b", "c"]);
        let press = |app: &mut LauncherApp, k: Key| { whole_frame(&ctx, app, vec![key(k, Modifiers::COMMAND)]); whole_frame(&ctx, app, Vec::new()); };
        press(&mut app, Key::Z);
        assert_eq!(app.config.mods.enabled, ["a", "b", "c"], "nothing yet");
        for events in click(down(row(&ctx, "a"))) { whole_frame(&ctx, &mut app, events); }
        rest(&ctx, &mut app);
        app.apply(Action::DisableMod("c".into()), &eframe::Frame::_new_kittest());
        rest(&ctx, &mut app);
        assert_eq!(app.config.mods.enabled, ["b", "a"]);
        press(&mut app, Key::Z);
        assert_eq!(app.config.mods.enabled, ["b", "a", "c"]);
        press(&mut app, Key::Z);
        assert_eq!(app.config.mods.enabled, ["a", "b", "c"]);
        press(&mut app, Key::Y);
        assert_eq!(app.config.mods.enabled, ["b", "a", "c"]);
        // (Another change: what was taken back before it is gone.)
        app.apply(Action::DisableMod("a".into()), &eframe::Frame::_new_kittest());
        rest(&ctx, &mut app);
        press(&mut app, Key::Y);
        assert_eq!(app.config.mods.enabled, ["b", "c"]);
        // (Away, and back.)
        app.mods_tab = ModsTab::Library;
        rest(&ctx, &mut app);
        app.mods_tab = ModsTab::LoadOrder;
        rest(&ctx, &mut app);
        press(&mut app, Key::Z);
        assert_eq!(app.config.mods.enabled, ["b", "c"]);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }
}
