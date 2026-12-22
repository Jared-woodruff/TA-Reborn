//! The orders on the command deck, at its right end: one block of buttons that keep their places.
//! Two rows of six in a dark tray, moving and fighting above, work and the special orders below
//! (`orders::places`), each with its key; an order the selection cannot give leaves its place in
//! the tray empty, so the others stand where the hand knows them. Under them, in a tray of their
//! own, the standing orders (fire, movement, formation, the switches, duty, self-destruct), each
//! with the lamps of its settings and its key.
//!
//! An army has none of the lower row's orders but Perspective, at its end. Its standing orders have
//! that room ([`Form::Rows`]): each a row that says in words what it is set to, beside a selector
//! with a place for each of its settings, so that the eye finds how the army stands and one click
//! sets it. What has one of them or none (a tower, a solar plant) takes one line for it, and its
//! plate is as much lower ([`Form::Line`]).
//!
//! The block answers what is done with it, by a click, a key or a click on the battlefield: the
//! button lights for a moment as its order goes out, and a standing order that changes says in
//! words what it is set to now, over its button (in a row, there).

use std::time::Instant;

use egui::{Align2, Color32, Pos2, Rect, Vec2 as EVec2};
use ta_sim::{Locomotion, Unit, UnitId, UnitType};
use ta_ui::i18n::{n, t};
use ta_ui::{metal, motion};

use super::Hud;
use super::deck::{CELL, FRAME, TRAY, socket};
use crate::game::{CommandMode, Game, MarkKind};
use crate::hud_icons::{self, Glyph, Lamp, order_button, stance_button};
use crate::orders::{self, Def, Kind, Setting};
use crate::theme::*;

/// How long a button stays lit after its order went out (seconds), and how long a standing order's
/// words stay over its button, the end of it fading.
const FLASH: f32 = 0.4;
const SAID: f32 = 1.5;
const SAID_FADE: f32 = 0.25;
/// The standing orders' places along their tray: as many as the orders stand across.
const STANCES: usize = orders::COLUMNS;
/// The most of them that stand in rows with their words ([`Form::Rows`]), and the letters of those,
/// at the most and at the least (points), before a word goes on two lines.
const ROWS: usize = 3;
const WORDS: (f32, f32) = (12.0, 8.5);

/// A standing order of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Fire,
    Move,
    Formation,
    Cloak,
    Toggle,
    Power,
    Duty,
    Destruct,
}

impl Standing {
    /// Its key binding's action (none: formation has no key).
    fn action(self) -> &'static str {
        match self {
            Standing::Fire => "fire_orders",
            Standing::Move => "move_orders",
            Standing::Formation => "",
            Standing::Cloak => "cloak",
            Standing::Toggle => "weapon_toggle",
            Standing::Power => "on_off",
            Standing::Duty => "duty",
            Standing::Destruct => "self_destruct",
        }
    }

    /// What its button is lit by ([`Answers`]): its key's action, or its own name without one.
    fn mark(self) -> &'static str {
        if self == Standing::Formation { "formation" } else { self.action() }
    }

    /// Whether it is one of a few settings, that a row can name and offer.
    fn named(self) -> bool {
        !matches!(self, Standing::Duty | Standing::Destruct)
    }

    /// Its place along the tray when that is free (self-destruct always at the end, away from the
    /// rest).
    fn home(self) -> usize {
        match self {
            Standing::Fire => 0,
            Standing::Move => 1,
            Standing::Formation => 2,
            Standing::Cloak | Standing::Toggle => 3,
            Standing::Power | Standing::Duty => 4,
            Standing::Destruct => STANCES - 1,
        }
    }
}

/// A standing order's button: what it is, its glyph, what it is set to and what that does, lit (a
/// cloak that is on), half lit (switches some on and some off), rusted (a countdown running), its
/// settings and which of them it is at.
struct Stance {
    what: Standing,
    glyph: Glyph,
    label: String,
    tip: String,
    lamp: Lamp,
    warn: bool,
    /// Its settings, and those that are set (a bit each; more than one, a mixed selection).
    settings: &'static [Setting],
    lit: u8,
}

impl Stance {
    /// What it is set to, in the words that stand over its button as it changes: its label, with a
    /// weapon toggle's setting (its label is the weapon's name), and no duty as the menu of duties
    /// calls it.
    fn words(&self) -> String {
        match self.what {
            Standing::Toggle => format!("{} · {}", self.label, t(if self.lamp == Lamp::Lit { n("ON") } else { n("OFF") })),
            Standing::Duty if self.lamp == Lamp::Out => t(crate::game::duty::choice_label(None)).to_string(),
            _ => self.label.clone(),
        }
    }

    /// Its key as the player has it bound (none: it has none).
    fn key(&self, game: &Game) -> String {
        if self.what.action().is_empty() { String::new() } else { game.keys.text_or(self.what.action(), "") }
    }

    /// The lamps on its key: its settings', where those are not simply on and off (its key is lit for
    /// that).
    fn steps(&self) -> Option<(u8, u8)> {
        matches!(self.what, Standing::Fire | Standing::Move | Standing::Formation).then_some((self.lit, self.settings.len() as u8))
    }

    /// Whether a click on its selector's `k`th place sets that; else (the one of two it is at) the
    /// other, as a switch goes over wherever it is pressed.
    fn sets(&self, k: usize) -> bool {
        self.settings.len() > 2 || self.lit != 1 << k
    }

    /// What its selector's `k`th place says to the pointer: what that setting does, or, of a switch,
    /// what it is at and what a click does (set both ways: what a click there does).
    fn place_tip(&self, k: usize, keys: &crate::keys::Bindings) -> String {
        let (_, label, what) = self.settings[k];
        match self.what {
            Standing::Power if self.lit.count_ones() > 1 => super::power_words(crate::game::Power::Mixed { first_on: k == 0 }, keys).1,
            _ if self.settings.len() == 2 => self.tip.clone(),
            _ => format!("{}\n{}", t(label), t(what)),
        }
    }
}

/// How the standing orders stand under the upper row of orders (which of them, by their number).
#[derive(Debug, PartialEq, Eq)]
enum Form {
    /// On keys along the block's foot, under both rows of orders.
    Keys,
    /// The lower row of orders free but for its end (an army, aircraft): in `rows` that name what
    /// each is set to, and beside them the lower row's end, so many columns of it: Perspective over
    /// self-destruct; and, where there is any of those, an order beside Perspective and the `keys` of
    /// the standing orders there is no row for.
    Rows { rows: Vec<usize>, keys: Vec<usize>, ends: usize },
    /// One to name, or none (a tower, a building with a switch, a wall): on one line with the orders
    /// at the lower row's end, those there are, and self-destruct: `ends` of them.
    Line { row: Option<usize>, ends: usize },
}

impl Form {
    /// How the standing orders `kinds` stand with the orders in `places` (`columns` across), beside a
    /// build menu, which is two rows tall whatever they are, or not.
    fn of(places: &[Option<Def>], columns: usize, kinds: &[Standing], builds: bool) -> Form {
        let Some(lower) = places.get(columns..).filter(|lower| columns == STANCES && lower.len() == columns) else { return Form::Keys };
        if lower[..columns - 2].iter().any(Option::is_some) {
            return Form::Keys;
        }
        let rows: Vec<usize> = (0..kinds.len()).filter(|&i| kinds[i].named()).take(ROWS).collect();
        let keys: Vec<usize> = (0..kinds.len()).filter(|i| kinds[*i] != Standing::Destruct && !rows.contains(i)).collect();
        let beside = keys.len() + usize::from(lower[columns - 2].is_some());
        match rows.len() {
            0 | 1 if keys.is_empty() && !builds => Form::Line { row: rows.first().copied(), ends: 1 + lower.iter().flatten().count() },
            2.. if beside <= 2 => Form::Rows { rows, keys, ends: if beside > 0 { 2 } else { 1 } },
            _ => Form::Keys,
        }
    }
}

/// What the block shows this frame: the orders the selection can give in their places, and its
/// standing orders.
pub(super) struct Orders {
    offered: Vec<Def>,
    /// How many columns the orders stand in, and their places ([`orders::places`]).
    pub columns: usize,
    places: Vec<Option<Def>>,
    states: Vec<Stance>,
    form: Form,
}

impl Orders {
    /// The selection's, beside its build menu (`builds`) or not.
    pub(super) fn of(game: &Game, builds: bool) -> Orders {
        let offered = orders::available(game);
        let (columns, places) = orders::places(&offered);
        let states = standing_orders(game);
        let form = Form::of(&places, columns, &states.iter().map(|s| s.what).collect::<Vec<_>>(), builds);
        Orders { offered, columns, places, states, form }
    }

    /// Whether they take two lines, not three: their plate is as much lower ([`short`]).
    pub(super) fn short(&self) -> bool {
        matches!(self.form, Form::Line { .. })
    }
}

/// How tall the command plate of a deck `deck` tall is for orders on two lines ([`Orders::short`]):
/// without the lower row.
pub(super) fn short(deck: f32) -> f32 {
    deck - Block::lines(deck - 2.0 * FRAME).0 - CELL
}

/// What the block shows for a moment after something was done with it.
#[derive(Default)]
pub(super) struct Answers {
    /// The buttons lit, by their action, and since when (the interface's clock).
    lit: Vec<(&'static str, f64)>,
    /// The newest order marked on the battlefield already answered, and the order that was waiting
    /// for its click when the block was last drawn (what a mark is of: `given`).
    marked: Option<Instant>,
    waiting: Option<CommandMode>,
    /// The STOP key was pressed since the last frame ([`Hud::stop_pressed`]).
    stopped: bool,
    /// The standing orders as they were last drawn, and of which selection: what is set
    /// differently in the next frame of the same selection was just changed.
    settings: Vec<(Standing, String, Lamp)>,
    selection: Vec<UnitId>,
    /// How many selections there were before it (its selectors start where it has them set).
    turn: u32,
    /// The standing order that just changed, what it is set to now, and since when.
    said: Option<(Standing, String, f64)>,
}

impl Answers {
    /// Lights the button of `action` from now on.
    fn light(&mut self, action: &'static str, now: f64) {
        if action.is_empty() {
            return;
        }
        self.lit.retain(|(a, _)| *a != action);
        self.lit.push((action, now));
    }

    /// How brightly the button of `action` is lit at `now` (1 as its order goes out, 0 a moment
    /// after).
    fn flash(&self, action: &str, now: f64) -> f32 {
        self.lit.iter().find(|(a, _)| *a == action).map_or(0.0, |&(_, since)| 1.0 - motion::progress(now, since, FLASH))
    }

    /// The order that went out since the last frame, by a click on the battlefield or the STOP key:
    /// its button lights.
    fn hear(&mut self, game: &Game, offered: &[Def], now: f64) {
        self.lit.retain(|&(_, since)| now - since < f64::from(FLASH) && now >= since);
        if std::mem::take(&mut self.stopped) {
            self.light("stop", now);
        }
        // (A group's places are marked one by one as moves, small, whatever its order is: the
        // order's own mark speaks for them, where it has one.)
        let fresh = || game.order_marks.iter().filter(|m| self.marked.is_none_or(|seen| m.born > seen));
        if let Some(newest) = fresh().map(|m| m.born).max() {
            let mark = fresh().filter(|m| !m.small).max_by_key(|m| m.born).or_else(|| fresh().next());
            let action = mark.map(|m| {
                let target = m.unit.and_then(|id| game.sim.unit(id)).map(|u| (u, game.sim.unit_type(u)));
                let mobile = target.is_some_and(|(_, t)| t.locomotion != Locomotion::Static);
                let hurt = target.is_some_and(|(u, t)| !u.is_complete() || u.health < u.max_health(t));
                given(m.kind, self.waiting, mobile, hurt, |action| offered.iter().any(|d| d.action == action))
            });
            self.marked = Some(newest);
            if let Some(action) = action {
                self.light(action, now);
            }
        }
        self.waiting = game.command_mode;
    }

    /// The standing orders as `states` has them this frame: one the same selection has set
    /// differently from the last frame has just been changed, and says so.
    fn watch(&mut self, game: &Game, states: &[Stance], now: f64) {
        if self.said.as_ref().is_some_and(|&(_, _, since)| now - since >= f64::from(SAID) || now < since) {
            self.said = None;
        }
        if self.selection == game.selection {
            // (A self-destruct counting down says so by itself: in rust, aloud, over its units.)
            let changed = states.iter().filter(|s| s.what != Standing::Destruct).find(|s| self.settings.iter().any(|(what, label, lamp)| *what == s.what && (*label != s.label || *lamp != s.lamp)));
            if let Some(s) = changed {
                self.said = Some((s.what, s.words(), now));
                self.light(s.what.mark(), now);
            }
        } else {
            self.selection.clone_from(&game.selection);
            self.turn = self.turn.wrapping_add(1);
            self.said = None;
        }
        self.settings.clear();
        self.settings.extend(states.iter().map(|s| (s.what, s.label.clone(), s.lamp)));
    }
}

/// The key binding's action of the order a mark on the battlefield is of (`kind`): of the orders
/// marked alike, the one that was `waiting` for its click, or what a click there means by itself (a
/// constructor mends a `hurt` or unfinished unit, a transport picks a `mobile` one up, anything
/// else guards it), as far as the selection `can`.
fn given(kind: MarkKind, waiting: Option<CommandMode>, mobile: bool, hurt: bool, can: impl Fn(&str) -> bool) -> &'static str {
    use CommandMode as Mode;
    match (kind, waiting) {
        (MarkKind::Move, Some(Mode::Teleport)) => "teleport",
        (MarkKind::Move, _) => "move",
        (MarkKind::Fight, _) => "fight",
        (MarkKind::Patrol, _) => "patrol",
        (MarkKind::Attack, Some(Mode::DGun)) => "dgun",
        (MarkKind::Attack, Some(Mode::Capture)) => "capture",
        (MarkKind::Attack, _) => "attack",
        (MarkKind::Help, Some(Mode::Repair)) => "repair",
        (MarkKind::Help, Some(Mode::Load)) => "load",
        (MarkKind::Help, Some(Mode::Guard)) => "guard",
        (MarkKind::Help, _) if hurt && can("repair") => "repair",
        (MarkKind::Help, _) if mobile && can("load") => "load",
        (MarkKind::Help, _) => "guard",
        (MarkKind::Reclaim, Some(Mode::Resurrect)) => "resurrect",
        (MarkKind::Reclaim, _) => "reclaim",
        (MarkKind::Unload, _) => "unload",
    }
}

/// The block laid out in a room: the orders' tray and the standing orders' under it, how large the
/// orders' buttons are and how tall the standing orders'.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    orders: Rect,
    stances: Rect,
    /// With the standing orders named ([`Form::Rows`], [`Form::Line`]): how many rows of them, and the
    /// tray at their right for the lower row's end.
    rows: usize,
    ends: Option<Ends>,
    button: EVec2,
    stance: f32,
}

/// The tray of the lower row's end: how many columns it has, and how many lines.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ends {
    tray: Rect,
    columns: usize,
    lines: usize,
}

impl Block {
    /// The steel between the two trays.
    const SEAM: f32 = FRAME;

    /// How tall the orders' buttons and the standing orders' keys are in a block of all three lines
    /// `height` tall.
    fn lines(height: f32) -> (f32, f32) {
        let rest = height - (2.0 * TRAY + CELL) - Block::SEAM - 2.0 * TRAY;
        let stance = (rest * 0.25).round().clamp(28.0, 34.0);
        (((rest - stance) / 2.0).floor(), stance)
    }

    /// The block of a selection's orders in `room`, in a deck `height` tall inside its steel.
    fn of(room: Rect, height: f32, orders: &Orders) -> Block {
        match orders.form {
            Form::Keys => Block::fit(room, orders.columns),
            Form::Rows { ref rows, ends, .. } => Block::named(room, height, orders.columns, rows.len(), (ends, 2)),
            Form::Line { ends, .. } => Block::named(room, height, orders.columns, 1, (ends, 1)),
        }
    }

    fn fit(room: Rect, columns: usize) -> Block {
        let (tall, stance) = Block::lines(room.height());
        let wide = Block::wide(room, columns);
        let orders = Rect::from_min_size(room.min, EVec2::new(room.width(), 2.0 * tall + CELL + 2.0 * TRAY));
        let stances = Rect::from_min_max(Pos2::new(room.left(), room.bottom() - stance - 2.0 * TRAY), room.max);
        Block { orders, stances, rows: 0, ends: None, button: EVec2::new(wide, tall), stance }
    }

    fn wide(room: Rect, columns: usize) -> f32 {
        ((room.width() - 2.0 * TRAY - CELL * (columns - 1) as f32) / columns as f32).floor()
    }

    /// The block with the standing orders in so many `rows`: the upper row of orders as it is with all
    /// three lines (`height` tall), and under it their tray and that of the lower row's end, so many
    /// columns and lines of it.
    fn named(room: Rect, height: f32, columns: usize, rows: usize, (ends, lines): (usize, usize)) -> Block {
        let (tall, stance) = Block::lines(height);
        let button = EVec2::new(Block::wide(room, columns), tall);
        let orders = Rect::from_min_size(room.min, EVec2::new(room.width(), tall + 2.0 * TRAY));
        let top = orders.bottom() + Block::SEAM;
        // (Each of its columns under the upper row's.)
        let left = room.left() + (columns - ends) as f32 * (button.x + CELL);
        let tray = Rect::from_min_max(Pos2::new(left, top), room.max);
        let stances = Rect::from_min_max(Pos2::new(room.left(), top), Pos2::new(left - Block::SEAM, room.bottom()));
        Block { orders, stances, rows, ends: Some(Ends { tray, columns: ends, lines }), button, stance }
    }

    /// Where each of the orders in `places` (`columns` across) stands, and the sockets of those that
    /// are not there (none: the standing orders have the place, or, on one line, nothing has).
    fn places(&self, places: &[Option<Def>], columns: usize) -> Vec<Option<Rect>> {
        let mut along = 0;
        let mut lower = |column: usize, taken: bool| match self.ends {
            None => Some(self.order(columns + column, columns)),
            // (On one line: those there are, side by side.)
            Some(ends) if ends.lines == 1 => taken.then(|| {
                along += 1;
                self.end(0, along - 1)
            }),
            Some(ends) => (column + ends.columns).checked_sub(columns).map(|column| self.end(0, column)),
        };
        places.iter().enumerate().map(|(i, place)| if i < columns { Some(self.order(i, columns)) } else { lower(i - columns, place.is_some()) }).collect()
    }

    /// The place in the end's tray on `line` (0, over 1) and in `column`.
    fn end(&self, line: usize, column: usize) -> Rect {
        let Some(Ends { tray, lines, .. }) = self.ends else { return Rect::NOTHING };
        let inside = tray.shrink(TRAY);
        let tall = ((inside.height() - CELL * (lines - 1) as f32) / lines as f32).floor();
        let at = inside.min + EVec2::new(column as f32 * (self.button.x + CELL), line as f32 * (inside.height() - tall));
        Rect::from_min_size(at, EVec2::new(self.button.x, tall))
    }

    /// The `i`th row of the standing orders: its selector, and the room for its words. (What is over
    /// of the tray's height goes between the rows.)
    fn row(&self, i: usize) -> (Rect, Rect) {
        let inside = self.stances.shrink(TRAY);
        let between = self.rows.saturating_sub(1) as f32;
        let tall = ((inside.height() - CELL * between) / self.rows.max(1) as f32).floor();
        let down = if between > 0.0 { i as f32 * (inside.height() - tall) / between } else { 0.0 };
        let at = Pos2::new(inside.left(), (inside.top() + down).round());
        // (Keys as wide as the orders' at the most, of three settings; of two, half as wide again.)
        let wide = (3.0 * (tall + 4.0).min(self.button.x * 0.72)).min(inside.width() * 0.42).round();
        let selector = Rect::from_min_size(at, EVec2::new(wide, tall));
        (selector, Rect::from_min_max(Pos2::new(selector.right() + 2.0, at.y), Pos2::new(inside.right(), at.y + tall)))
    }

    /// The place of the `i`th order (`columns` to a row).
    fn order(&self, i: usize, columns: usize) -> Rect {
        let (row, column) = (i / columns, i % columns);
        let at = self.orders.min + EVec2::splat(TRAY) + EVec2::new(column as f32 * (self.button.x + CELL), row as f32 * (self.button.y + CELL));
        Rect::from_min_size(at, self.button)
    }

    /// The place of the `i`th of `of` standing orders along their tray.
    fn stance(&self, i: usize, of: usize) -> Rect {
        let across = self.stances.width() - 2.0 * TRAY;
        let wide = ((across - CELL * (of - 1) as f32) / of as f32).floor();
        Rect::from_min_size(self.stances.min + EVec2::splat(TRAY) + EVec2::new(i as f32 * (wide + CELL), 0.0), EVec2::new(wide, self.stance))
    }
}

/// The standing orders' places along the tray, left to right (which of `of` stands there; none: it
/// stays empty): each at its home, or in the next free place when that is taken, self-destruct at
/// the end; as many places as there are standing orders where those are more than [`STANCES`].
fn stance_places(of: &[Standing]) -> Vec<Option<usize>> {
    if of.len() > STANCES {
        return (0..of.len()).map(Some).collect();
    }
    let mut places = vec![None; STANCES];
    let mut homeless = Vec::new();
    for (i, s) in of.iter().enumerate() {
        let place = &mut places[s.home()];
        if place.is_none() { *place = Some(i) } else { homeless.push(i) }
    }
    for i in homeless {
        // (From the switches' places on, then back to the first.)
        if let Some(free) = (3..STANCES).chain(0..3).find(|&k| places[k].is_none()) {
            places[free] = Some(i);
        }
    }
    places
}

/// The settings (of three: fire or move orders) a selection's units are at, a bit each: one bit,
/// all alike; more, a mixed selection, a lamp lit for each (as TA's panel lights them).
fn settings_lit(values: impl Iterator<Item = u8>) -> u8 {
    values.fold(0, |lit, v| lit | 1 << v.min(2))
}

/// The selection's standing orders, each shown when any of its units has it (the keys set it for
/// all of them), as the first such unit has it set.
fn standing_orders(game: &Game) -> Vec<Stance> {
    let Some(u) = game.selection.first().and_then(|&id| game.sim.unit(id)) else { return Vec::new() };
    let units: Vec<&Unit> = game.selection.iter().filter_map(|&id| game.sim.unit(id)).collect();
    let first = |f: &dyn Fn(&UnitType) -> bool| units.iter().copied().find(|x| f(game.sim.unit_type(x)));
    let armed = |t: &UnitType| t.weapons.iter().any(|w| w.is_some());
    let mobile = |t: &UnitType| armed(t) && t.locomotion != Locomotion::Static;
    // Every setting the selection's units have, one bit each: more than one, a mixed selection,
    // shown as TA's panel shows it (no one setting; a lamp lit for each there is).
    let settings = |f: &dyn Fn(&UnitType) -> bool, of: &dyn Fn(&Unit) -> u8| settings_lit(units.iter().copied().filter(|x| f(game.sim.unit_type(x))).map(of));
    let mut states: Vec<Stance> = Vec::new();
    let button = |what: Standing, (glyph, label, _): Setting, tip: String, settings: &'static [Setting], lit: u8| Stance { what, glyph, label: t(label).to_string(), tip, lamp: Lamp::Out, warn: false, settings, lit };
    if let Some(gunner) = first(&armed) {
        let lit = settings(&armed, &|x| x.fire_state);
        let now = if lit.count_ones() > 1 { (Glyph::MixedFire, n("MIXED FIRE"), n("Mixed: the selection's units have different fire orders")) } else { orders::FIRE[usize::from(gunner.fire_state.min(2))] };
        let tip = format!("{}\n{}", t(now.2), game.keys.tip(n("Click for the next fire order ({key})"), "fire_orders"));
        states.push(button(Standing::Fire, now, tip, &orders::FIRE, lit));
    }
    if let Some(mover) = first(&mobile) {
        let lit = settings(&mobile, &|x| x.move_state);
        let now = if lit.count_ones() > 1 { (Glyph::MixedMove, n("MIXED MOVE"), n("Mixed: the selection's units have different move orders")) } else { orders::MOVEMENT[usize::from(mover.move_state.min(2))] };
        let tip = format!("{}\n{}", t(now.2), game.keys.tip(n("Click for the next move order ({key})"), "move_orders"));
        states.push(button(Standing::Move, now, tip, &orders::MOVEMENT, lit));
    }
    // In formation with the group it is sent with, or free of it (the rule "modern movement").
    if let Some(f) = game.selection_formation() {
        // (Two settings, its lamps as the fire and move orders have theirs: a mixed selection, some
        // in formation and some free, a neutral glyph and both lit; a click sets them all to the
        // other of its first unit's.)
        let free = usize::from(f.pressed());
        let mixed = matches!(f, crate::game::Power::Mixed { .. });
        let now = if mixed { (Glyph::MixedFormation, n("MIXED FORMATION"), n("Mixed: some of the selection keep formation, some move freely")) } else { orders::FORMATION[free] };
        states.push(button(Standing::Formation, now, t(now.2).to_string(), &orders::FORMATION, if mixed { 0b11 } else { 1 << free }));
    }
    let cloaks = |t: &UnitType| t.def.cloak_cost > 0.0;
    if let Some(x) = first(&cloaks) {
        let ty = game.sim.unit_type(x);
        let (cost, moving) = (format!("{:.0}", ty.def.cloak_cost), format!("{:.0}", ty.def.cloak_cost_moving.max(ty.def.cloak_cost)));
        // (Some cloaked and some not: half lit, and a click cloaks them all.)
        let lit = settings(&cloaks, &|x| u8::from(x.cloak_on));
        let on = lit == 0b10;
        let words = if on { n("Cloaked ({key}): click to show yourself. Cloaking costs {cost} energy/s ({moving} while moving)") } else { n("Visible ({key}): click to cloak, for {cost} energy/s ({moving} while moving)") };
        let tip = game.keys.tip_with(words, "cloak", &[("cost", &cost), ("moving", &moving)]);
        states.push(Stance { lamp: Lamp::of(on, lit == 0b11), ..button(Standing::Cloak, orders::CLOAK[usize::from(on)], tip, &orders::CLOAK, lit) });
    }
    // (On, off, or some of each.)
    let switched = |on: bool, mixed: bool| if mixed { 0b11 } else { 1 << u8::from(on) };
    // A weapon toggle (`game/abilities.rs`): its name, lit while its weapons are in use.
    if let Some(toggle) = game.weapon_toggle() {
        let lit = switched(toggle.on, toggle.mixed);
        states.push(Stance { what: Standing::Toggle, glyph: Glyph::DGun, label: game.weapon_toggle_label(), tip: game.weapon_toggle_tip(), lamp: Lamp::of(toggle.on, toggle.mixed), warn: false, settings: &orders::SWITCH, lit });
    }
    // The switches: all on, all off, or some of each, which the button says as TA's does.
    if let Some(power) = game.selection_power() {
        let (label, tip) = super::power_words(power, &game.keys);
        let (on, mixed) = (power == crate::game::Power::On, matches!(power, crate::game::Power::Mixed { .. }));
        states.push(Stance { what: Standing::Power, glyph: Glyph::Power, label, tip, lamp: Lamp::of(on, mixed), warn: false, settings: &orders::SWITCH, lit: switched(on, mixed) });
    }
    // The constructors' duty: what they do by themselves (a menu of them opens from it).
    if let Some(duty) = game.duty_control() {
        states.push(Stance { what: Standing::Duty, glyph: Glyph::Duty, label: duty.label, tip: duty.tip, lamp: Lamp::of(duty.lit, false), warn: false, settings: &[], lit: 0 });
    }
    // Self-destruct last, quiet (red while it counts down).
    let counting = u.self_destruct_at.is_some() && u.self_destruct_manual;
    let (label, tip) = if counting {
        (t("CANCEL"), t("Counting down: click to cancel").to_string())
    } else {
        (t("SELF-DESTRUCT"), game.keys.tip(n("Self-destruct: blow up the selection after a five-second countdown ({key}); again to cancel"), "self_destruct"))
    };
    states.push(Stance { what: Standing::Destruct, glyph: Glyph::SelfDestruct, label: label.to_string(), tip, lamp: Lamp::Out, warn: counting, settings: &[], lit: 0 });
    states
}

impl Hud {
    /// The STOP key was pressed with something of ours selected: its button answers as to a click.
    pub fn stop_pressed(&mut self) {
        self.answers.stopped = true;
    }

    /// The orders' block in `room` (inside the command plate's steel): the `orders` the selection can
    /// give in their places, and its standing orders under them, on keys or in rows. A click gives
    /// one: STOP at once, a targeted order with the next click on the battlefield, a standing order
    /// for the whole selection.
    pub(super) fn order_block(&mut self, ui: &mut egui::Ui, room: Rect, game: &mut Game, orders: &Orders) {
        let now = ui.input(|i| i.time);
        self.answers.hear(game, &orders.offered, now);
        let block = Block::of(room, super::deck::deck_height(ui.ctx().content_rect()) - 2.0 * FRAME, orders);
        let Orders { columns, places, states, form, .. } = orders;
        let columns = *columns;
        for tray in [Some(block.orders), Some(block.stances), block.ends.map(|ends| ends.tray)].into_iter().flatten() {
            ui.painter().add(metal::well(tray, pal().inset));
        }
        let mut chosen: Option<Def> = None;
        for (place, rect) in places.iter().zip(block.places(places, columns)) {
            let Some(rect) = rect else { continue };
            let Some(def) = place else {
                socket(ui.painter(), rect);
                continue;
            };
            let on = matches!(def.kind, Kind::Mode(m) if game.command_mode == Some(m));
            let flash = self.answers.flash(def.action, now);
            let resp = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(("order", def.action)), |ui| order_button(ui, def.glyph, on, &def.key(game), rect.size(), flash)).inner;
            self.anchors.order(def.action, resp.rect);
            if resp.on_hover_text(def.tip(game)).clicked() {
                chosen = Some(*def);
            }
        }
        if let Some(def) = chosen {
            match def.kind {
                Kind::Stop => {
                    self.answers.light("stop", now);
                    game.stop_selection();
                    game.command_mode = None;
                }
                Kind::Mode(mode) => game.set_command_mode(if game.command_mode == Some(mode) { None } else { Some(mode) }),
                Kind::Perspective(id) => game.perspective_request = Some(id),
                // (Shift: queued after the upgrade under way.)
                Kind::Upgrade => {
                    self.answers.light(def.action, now);
                    game.upgrade_selection(ui.input(|i| i.modifiers.shift));
                }
            }
        }
        // The standing orders: those on keys, in their places along the foot or at the rows' end.
        self.answers.watch(game, states, now);
        let destruct = states.iter().position(|s| s.what == Standing::Destruct);
        let (keys, rows): (Vec<(Rect, Option<usize>)>, &[usize]) = match form {
            Form::Keys => {
                let places = stance_places(&states.iter().map(|s| s.what).collect::<Vec<_>>());
                (places.iter().enumerate().map(|(i, &place)| (block.stance(i, places.len()), place)).collect(), &[])
            }
            Form::Rows { rows, keys, ends } => {
                // (The first of the keys by self-destruct, a second over it.)
                let beside = (0..keys.len().max(1)).filter(|_| *ends > 1).map(|i| (block.end(1 - i, 0), keys.get(i).copied()));
                (beside.chain([(block.end(1, ends - 1), destruct)]).collect(), rows)
            }
            Form::Line { row, ends } => (vec![(block.end(0, ends - 1), destruct)], row.as_slice()),
        };
        let mut clicked = None;
        let mut duty_button = None;
        let mut said_at = None;
        for (rect, place) in keys {
            let Some(s) = place.map(|k| &states[k]) else {
                socket(ui.painter(), rect);
                continue;
            };
            let key = s.key(game);
            let flash = self.answers.flash(s.what.mark(), now);
            let resp = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(("stance", s.what as u8)), |ui| stance_button(ui, s.glyph, rect.size(), s.lamp, s.warn, s.steps(), &key, flash)).inner;
            match s.what {
                Standing::Fire => self.anchors.order("fire_state", resp.rect),
                Standing::Duty => duty_button = Some(resp.clone()),
                _ => {}
            }
            if self.answers.said.as_ref().is_some_and(|(what, _, _)| *what == s.what) {
                said_at = Some(resp.rect);
            }
            if resp.on_hover_text(format!("{}\n{}", s.label, s.tip)).clicked() {
                clicked = Some((s.what, None));
            }
        }
        // Those in rows: a click on a place of the selector sets that, one on the words the next.
        let rows: Vec<&Stance> = rows.iter().map(|&i| &states[i]).collect();
        let lettered: Vec<(&'static [Setting], String, &str)> = rows.iter().map(|s| (if s.what == Standing::Toggle { &[] } else { s.settings }, s.key(game), s.label.as_str())).collect();
        let size = row_letters(ui.painter(), &block, &lettered);
        for (i, s) in rows.into_iter().enumerate() {
            let (at, words) = block.row(i);
            let id = egui::Id::new(("standing order", s.what as u8, self.answers.turn));
            let glyphs: Vec<Glyph> = s.settings.iter().map(|&(glyph, ..)| glyph).collect();
            for (k, place) in hud_icons::selector(ui, at, id, &glyphs, s.lit).into_iter().enumerate() {
                if place.on_hover_text(s.place_tip(k, &game.keys)).clicked() {
                    clicked = Some((s.what, s.sets(k).then_some(k as u8)));
                }
            }
            let resp = hud_icons::setting_words(ui, words, id.with("words"), &s.label, size, &s.key(game), self.answers.flash(s.what.mark(), now));
            if resp.on_hover_text(format!("{}\n{}", s.label, s.tip)).clicked() {
                clicked = Some((s.what, None));
            }
            if s.what == Standing::Fire {
                self.anchors.order("fire_state", at.union(words));
            }
        }
        if let Some((what, setting)) = clicked {
            self.answers.light(what.mark(), now);
            set(game, what, setting);
        }
        if let Some(button) = duty_button {
            super::deck::duty_menu(&button, game);
        }
        // What a standing order was just set to, in words over its button.
        if let (Some((_, words, since)), Some(at)) = (&self.answers.said, said_at) {
            say(ui.ctx(), at, words, (now - since) as f32);
        }
        if !self.answers.lit.is_empty() || self.answers.said.is_some() {
            ui.ctx().request_repaint();
        }
    }
}

/// The letters of the rows' words (points): one size for them all, that every setting of each has
/// room in, so that it stays as they change. `rows`: each one's settings, its key and its label (a
/// weapon toggle's word is its name, whatever it is set to).
fn row_letters(painter: &egui::Painter, block: &Block, rows: &[(&'static [Setting], String, &str)]) -> f32 {
    let mut labels: Vec<(&str, f32)> = Vec::new();
    for (i, (settings, key, label)) in rows.iter().enumerate() {
        let room = hud_icons::words_room(block.row(i).1.width(), hud_icons::cap_width(painter, key));
        labels.extend(settings.iter().map(|&(_, setting, _)| (t(setting), room)));
        labels.push((label, room));
    }
    hud_icons::family_size_of(painter, labels, WORDS.0, WORDS.1)
}

/// Sets the selection's standing order `what`: to `setting` (by its number), or with none to its
/// next, as its key does.
fn set(game: &mut Game, what: Standing, setting: Option<u8>) {
    let first = |f: &dyn Fn(&UnitType) -> bool| game.selection.iter().filter_map(|&id| game.sim.unit(id)).find(|u| f(game.sim.unit_type(u)));
    let armed = |t: &UnitType| t.weapons.iter().any(|w| w.is_some());
    match (what, setting) {
        (Standing::Fire, _) => {
            let next = setting.unwrap_or_else(|| first(&armed).map_or(0, |u| (u.fire_state + 1) % 3));
            game.set_states(Some(next), None);
        }
        (Standing::Move, _) => {
            let next = setting.unwrap_or_else(|| first(&|t| armed(t) && t.locomotion != Locomotion::Static).map_or(0, |u| (u.move_state + 1) % 3));
            game.set_states(None, Some(next));
        }
        (Standing::Formation, Some(k)) => game.set_free_movement(k == 1),
        (Standing::Formation, None) => game.toggle_formation(),
        (Standing::Cloak, Some(k)) => game.set_cloak(k == 1),
        (Standing::Cloak, None) => game.toggle_cloak(),
        (Standing::Toggle, Some(k)) => game.switch_selection_weapons(k == 1),
        (Standing::Toggle, None) => game.toggle_selection_weapons(),
        (Standing::Power, Some(k)) => game.set_active(k == 1),
        // (Some on and some off: all one way, as TA's button and its key do.)
        (Standing::Power, None) => {
            if let Some(power) = game.selection_power() {
                game.set_active(power.pressed());
            }
        }
        (Standing::Destruct, _) => game.self_destruct_selection(),
        // (The duty button opens its menu by itself.)
        (Standing::Duty, _) => {}
    }
}

/// `words` on a small tag over the button at `at`, `age` seconds after they were first said: over
/// everything, clear of the pointer, gone in a second and a half.
fn say(ctx: &egui::Context, at: Rect, words: &str, age: f32) {
    let opacity = motion::clamp01((SAID - age) / SAID_FADE);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("stance_said")));
    let galley = painter.layout_no_wrap(ta_ui::i18n::upper(words), strong(12.0), pal().accent_bright);
    let size = galley.size() + EVec2::new(18.0, 9.0);
    // (Its foot at the button's top; whole, inside the screen.)
    let screen = ctx.content_rect();
    let x = at.center().x.clamp(screen.left() + size.x / 2.0 + 6.0, screen.right() - size.x / 2.0 - 6.0);
    // (It comes up into place in a tenth of a second; at once with reduced motion.)
    let rise = if motion::reduced(ctx) { 0.0 } else { 4.0 * (1.0 - motion::out_cubic(motion::clamp01(age / 0.12))) };
    let tag = Align2::CENTER_BOTTOM.anchor_size(Pos2::new(x, at.top() - 4.0 + rise), size);
    painter.add(egui::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha((150.0 * opacity) as u8) }.as_shape(tag, 2.0));
    painter.rect_filled(tag.expand(1.0), 3.0, metal::STEEL_EDGE.gamma_multiply(opacity));
    painter.rect_filled(tag, 2.0, Color32::from_rgb(30, 29, 24).gamma_multiply(opacity));
    painter.rect_stroke(tag, 2.0, egui::Stroke::new(1.0, pal().accent_dim.gamma_multiply(opacity)), egui::StrokeKind::Inside);
    let color = pal().accent_bright.gamma_multiply(opacity);
    painter.galley_with_override_text_color((tag.center() - galley.size() / 2.0).round(), galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A selection's standing orders: one setting lit when its units agree, each of theirs when
    /// they don't (TA's mixed panel), the setting past the last taken as the last.
    #[test]
    fn a_mixed_selection_lights_each_of_its_settings() {
        assert_eq!(settings_lit([2, 2, 2].into_iter()), 0b100);
        assert_eq!(settings_lit([0, 2, 0].into_iter()), 0b101);
        assert_eq!(settings_lit([0, 1, 2].into_iter()), 0b111);
        assert_eq!(settings_lit([7].into_iter()), 0b100);
        assert_eq!(settings_lit(std::iter::empty()), 0);
    }

    /// An order given on the battlefield lights its own button: the one that was waiting for its
    /// click where several are marked alike, else what the click means by itself.
    #[test]
    fn an_order_given_lights_its_button() {
        use CommandMode as Mode;
        let can = |actions: &'static [&'static str]| move |action: &str| actions.contains(&action);
        let army = can(&["stop", "move", "attack", "fight", "patrol", "guard"]);
        let builder = can(&["stop", "move", "guard", "repair", "reclaim"]);
        let transport = can(&["stop", "move", "guard", "load", "unload"]);
        assert_eq!(given(MarkKind::Move, None, false, false, army), "move");
        assert_eq!(given(MarkKind::Attack, None, false, false, army), "attack");
        assert_eq!(given(MarkKind::Attack, Some(Mode::DGun), false, false, builder), "dgun");
        assert_eq!(given(MarkKind::Attack, Some(Mode::Capture), false, false, builder), "capture");
        assert_eq!(given(MarkKind::Help, None, true, true, army), "guard");
        assert_eq!(given(MarkKind::Help, None, true, true, builder), "repair");
        assert_eq!(given(MarkKind::Help, None, true, false, builder), "guard", "a sound unit is guarded");
        assert_eq!(given(MarkKind::Help, Some(Mode::Guard), true, true, builder), "guard");
        assert_eq!(given(MarkKind::Help, None, true, false, transport), "load");
        assert_eq!(given(MarkKind::Help, None, false, false, transport), "guard", "a building is not picked up");
        assert_eq!(given(MarkKind::Reclaim, Some(Mode::Resurrect), false, false, builder), "resurrect");
        assert_eq!(given(MarkKind::Move, Some(Mode::Teleport), false, false, army), "teleport");
    }

    /// The standing orders keep their places along the tray whoever is selected: fire, movement
    /// and formation first, the switches after them, self-destruct at the end; none is lost, and
    /// more than the tray's six share its width.
    #[test]
    fn the_standing_orders_keep_their_places() {
        use Standing::*;
        let places = |of: &[Standing]| -> Vec<Option<Standing>> { stance_places(of).into_iter().map(|p| p.map(|i| of[i])).collect() };
        assert_eq!(places(&[Fire, Move, Formation, Destruct]), [Some(Fire), Some(Move), Some(Formation), None, None, Some(Destruct)]);
        // A metal maker's switch and a constructor's duty stand in one place, a radar's too.
        assert_eq!(places(&[Power, Destruct]), [None, None, None, None, Some(Power), Some(Destruct)]);
        assert_eq!(places(&[Formation, Duty, Destruct]), [None, None, Some(Formation), None, Some(Duty), Some(Destruct)]);
        // The Commander: every place taken.
        assert_eq!(places(&[Fire, Move, Formation, Cloak, Duty, Destruct]), [Some(Fire), Some(Move), Some(Formation), Some(Cloak), Some(Duty), Some(Destruct)]);
        // Two that share a place: the second goes to a free one.
        assert_eq!(places(&[Formation, Power, Duty, Destruct]), [None, None, Some(Formation), Some(Duty), Some(Power), Some(Destruct)]);
        // Everything at once: eight across, in order.
        let every = [Fire, Move, Formation, Cloak, Toggle, Power, Duty, Destruct];
        assert_eq!(places(&every), every.map(Some));
    }

    /// The buttons stand in their trays, apart, whole and large enough to click and to hold a key
    /// under a glyph, at every size the deck has.
    #[test]
    fn the_block_holds_its_buttons_at_every_size() {
        for (w, h) in [(1024.0, 600.0), (1067.0, 600.0), (1280.0, 720.0), (1297.0, 730.0), (2560.0, 1440.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, EVec2::new(w, h));
            for columns in [6, 9] {
                let room = Rect::from_min_size(Pos2::new(500.0, 400.0), EVec2::new(super::super::deck::orders_width(screen, columns), super::super::deck::deck_height(screen) - 2.0 * FRAME));
                let block = Block::fit(room, columns);
                let buttons: Vec<Rect> = (0..2 * columns).map(|i| block.order(i, columns)).collect();
                let stances: Vec<Rect> = (0..6).map(|i| block.stance(i, 6)).collect();
                assert!(buttons.iter().all(|b| block.orders.shrink(TRAY - 0.01).contains_rect(*b)), "{w}x{h}: {block:?}");
                assert!(stances.iter().all(|b| block.stances.shrink(TRAY - 0.01).contains_rect(*b)), "{w}x{h}: {block:?}");
                assert!(room.contains_rect(block.orders) && room.contains_rect(block.stances) && block.orders.bottom() < block.stances.top(), "{block:?}");
                let all: Vec<Rect> = buttons.into_iter().chain(stances).collect();
                for (i, a) in all.iter().enumerate() {
                    assert!(all[i + 1..].iter().all(|b| !a.shrink(0.5).intersects(b.shrink(0.5))), "{a:?}");
                }
                assert!(block.button.y >= 36.0 && block.stance >= 28.0, "{w}x{h}: {block:?}");
                assert!(columns > 6 || block.button.x >= super::super::deck::ORDER_LEAST, "{block:?}");
            }
        }
    }

    fn defs(actions: &[&'static str]) -> (usize, Vec<Option<Def>>) {
        let defs: Vec<Def> = actions.iter().map(|&action| Def { kind: Kind::Stop, glyph: Glyph::Stop, action, group: orders::Group::Command }).collect();
        orders::places(&defs)
    }

    const ARMY: [&str; 7] = ["stop", "move", "attack", "fight", "patrol", "guard", "perspective"];

    /// An army's standing orders stand in rows with their words, the lower row having no other use
    /// for the room; a constructor's, whose work stands there, on keys; a building's one switch, or
    /// a tower's fire orders, on a line of its own, its plate as much lower, unless its build menu
    /// stands beside it. None is ever lost.
    #[test]
    fn standing_orders_are_named_where_there_is_room() {
        use Standing::*;
        let of = |actions: &[&'static str], kinds: &[Standing], builds: bool| {
            let (columns, places) = defs(actions);
            let form = Form::of(&places, columns, kinds, builds);
            // (Every one of them somewhere: in a row, on a key, or self-destruct at the end.)
            let shown = match &form {
                Form::Keys => kinds.len(),
                Form::Rows { rows, keys, .. } => rows.len() + keys.len() + usize::from(kinds.contains(&Destruct)),
                Form::Line { row, .. } => usize::from(row.is_some()) + usize::from(kinds.contains(&Destruct)),
            };
            assert_eq!(shown, kinds.len(), "{actions:?} {kinds:?}: {form:?}");
            form
        };
        assert_eq!(of(&ARMY, &[Fire, Move, Formation, Destruct], false), Form::Rows { rows: vec![0, 1, 2], keys: vec![], ends: 1 });
        // Aircraft hold no formation; a spy has no gun.
        assert_eq!(of(&ARMY, &[Fire, Move, Destruct], false), Form::Rows { rows: vec![0, 1], keys: vec![], ends: 1 });
        assert_eq!(of(&["stop", "move", "guard", "perspective"], &[Formation, Cloak, Destruct], false), Form::Rows { rows: vec![0, 1], keys: vec![], ends: 1 });
        // More than three: the rest on keys in a second column, two at the most beside it.
        assert_eq!(of(&ARMY, &[Fire, Move, Formation, Cloak, Destruct], false), Form::Rows { rows: vec![0, 1, 2], keys: vec![3], ends: 2 });
        assert_eq!(of(&ARMY, &[Fire, Move, Formation, Cloak, Power, Destruct], false), Form::Rows { rows: vec![0, 1, 2], keys: vec![3, 4], ends: 2 });
        assert_eq!(of(&ARMY, &[Fire, Move, Formation, Cloak, Toggle, Power, Destruct], false), Form::Keys);
        // Work in the lower row: a Commander's, a constructor's, a transport's.
        assert_eq!(of(&["stop", "move", "repair", "reclaim", "capture", "dgun", "perspective"], &[Fire, Move, Formation, Cloak, Duty, Destruct], true), Form::Keys);
        assert_eq!(of(&["stop", "move", "repair", "reclaim"], &[Formation, Duty, Destruct], false), Form::Keys);
        assert_eq!(of(&["stop", "move", "load", "unload"], &[Formation, Destruct], false), Form::Keys);
        // Buildings: a tower, one that can be upgraded, a switch, a wall.
        assert_eq!(of(&["stop", "attack", "perspective"], &[Fire, Destruct], false), Form::Line { row: Some(0), ends: 2 });
        assert_eq!(of(&["stop", "attack", "upgrade", "perspective"], &[Fire, Destruct], false), Form::Line { row: Some(0), ends: 3 });
        assert_eq!(of(&["stop"], &[Power, Destruct], false), Form::Line { row: Some(0), ends: 1 });
        assert_eq!(of(&["stop"], &[Destruct], false), Form::Line { row: None, ends: 1 });
        // A factory's stand beside its build menu, two rows of pictures tall.
        assert_eq!(of(&["stop", "move", "patrol"], &[Destruct], true), Form::Keys);
        assert_eq!(of(&["stop"], &[Power, Destruct], true), Form::Keys);
    }

    const SCREENS: [(f32, f32); 6] = [(1024.0, 576.0), (1067.0, 600.0), (1280.0, 720.0), (1433.0, 600.0), (1920.0, 1080.0), (2560.0, 1440.0)];

    /// The block's room on a screen, and the deck's height inside its steel; `short`, on two lines.
    fn room(w: f32, h: f32, short: bool) -> (Rect, f32) {
        let screen = Rect::from_min_size(Pos2::ZERO, EVec2::new(w, h));
        let deck = super::super::deck::deck_height(screen);
        let plate = if short { super::short(deck) } else { deck };
        (Rect::from_min_size(Pos2::new(500.0, 300.0), EVec2::new(super::super::deck::orders_width(screen, 6), plate - 2.0 * FRAME)), deck - 2.0 * FRAME)
    }

    /// With the standing orders in rows or on a line, the upper row is where it is without, its
    /// buttons as large; every row, its words and the lower row's end stand in their trays, apart,
    /// whole, large enough to click, that end under the columns it always stands in.
    #[test]
    fn the_named_orders_have_room_at_every_size() {
        for (w, h) in SCREENS {
            for (rows, ends, lines) in [(3, 1, 2), (3, 2, 2), (2, 1, 2), (2, 2, 2), (1, 1, 1), (1, 2, 1), (1, 3, 1), (0, 1, 1)] {
                let (room, height) = room(w, h, lines == 1);
                let block = Block::named(room, height, 6, rows.max(1), (ends, lines));
                let keys = Block::fit(Rect::from_min_size(room.min, EVec2::new(room.width(), height)), 6);
                let what = format!("{w}x{h}, {rows} rows, {ends} at the end on {lines}: {block:?}");
                assert_eq!(block.button, keys.button, "{what}");
                assert!((0..6).all(|i| block.order(i, 6) == keys.order(i, 6) && block.orders.shrink(TRAY - 0.01).contains_rect(block.order(i, 6))), "{what}");
                let tray = block.ends.unwrap().tray;
                assert!([block.orders, block.stances, tray].iter().all(|r| room.expand(0.01).contains_rect(*r)), "{what}");
                assert!(block.orders.bottom() < block.stances.top() && block.stances.right() < tray.left(), "{what}");
                let mut all = Vec::new();
                for line in 0..lines {
                    for column in 0..ends {
                        let end = block.end(line, column);
                        assert!(tray.shrink(TRAY - 0.01).contains_rect(end) && end.height() >= 28.0, "{what}: {end:?}");
                        assert_eq!(end.left(), block.order(6 - ends + column, 6).left(), "{what}: under its column");
                        all.push(end);
                    }
                }
                for i in 0..rows {
                    let (selector, words) = block.row(i);
                    assert!(block.stances.shrink(TRAY - 0.51).contains_rect(selector) && block.stances.shrink(TRAY - 0.51).contains_rect(words), "{what}: {selector:?} {words:?}");
                    assert!(selector.height() >= 22.0 && selector.width() / 3.0 >= 15.0, "{what}: {selector:?}");
                    all.extend([selector, words]);
                }
                for (i, a) in all.iter().enumerate() {
                    assert!(all[i + 1..].iter().all(|b| !a.shrink(0.5).intersects(b.shrink(0.5))), "{what}: {a:?}");
                }
            }
        }
    }

    /// On one line the lower row's orders that there are stand side by side before self-destruct,
    /// and those that are not leave no sockets.
    #[test]
    fn a_line_has_no_empty_places() {
        let (room, height) = room(1280.0, 720.0, true);
        let shown = |actions: &[&'static str], ends: usize| -> Vec<(&'static str, Rect)> {
            let (columns, places) = defs(actions);
            let block = Block::named(room, height, columns, 1, (ends, 1));
            places.iter().zip(block.places(&places, columns)).skip(columns).filter_map(|(def, rect)| rect.map(|rect| (def.map_or("", |d| d.action), rect))).collect()
        };
        assert_eq!(shown(&["stop"], 1), []);
        let block = |ends| Block::named(room, height, 6, 1, (ends, 1));
        assert_eq!(shown(&["stop", "attack", "perspective"], 2), [("perspective", block(2).end(0, 0))]);
        assert_eq!(shown(&["stop", "upgrade"], 2), [("upgrade", block(2).end(0, 0))]);
        assert_eq!(shown(&["stop", "upgrade", "perspective"], 3), [("upgrade", block(3).end(0, 0)), ("perspective", block(3).end(0, 1))]);
    }

    /// Every setting's words have room beside its selector, on two lines at the most and inside the
    /// row, in every language, on every screen the deck is laid out for.
    #[test]
    fn a_settings_words_fit_their_row() {
        crate::hud::languages::each("hud::order_block::tests::a_settings_words_fit_their_row", &crate::hud::languages::ALL, |_| the_words_fit());
    }

    fn the_words_fit() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let army: [(&'static [Setting], &str, Setting); 3] = [
            (&orders::FIRE, "F", (Glyph::MixedFire, "MIXED FIRE", "")),
            (&orders::MOVEMENT, "V", (Glyph::MixedMove, "MIXED MOVE", "")),
            (&orders::FORMATION, "", (Glyph::MixedFormation, "MIXED FORMATION", "")),
        ];
        ctx.run_ui(Default::default(), |ui| {
            for (w, h) in SCREENS {
                let check = |rows: &[(&'static [Setting], &str, Setting)], lines: usize, ends: usize| {
                    let (room, height) = room(w, h, lines == 1);
                    let block = Block::named(room, height, 6, rows.len(), (ends, lines));
                    for mixed in [false, true] {
                        let lettered: Vec<(&'static [Setting], String, &str)> = rows.iter().map(|&(settings, key, both)| (settings, key.to_string(), t(if mixed { both.1 } else { settings[0].1 }))).collect();
                        let size = row_letters(ui.painter(), &block, &lettered);
                        for (i, (settings, key, now)) in lettered.iter().enumerate() {
                            let words = block.row(i).1;
                            let room = hud_icons::words_room(words.width(), hud_icons::cap_width(ui.painter(), key));
                            for word in settings.iter().map(|&(_, label, _)| t(label)).chain([*now]) {
                                let galley = hud_icons::lettering(ui.painter(), word, size, room, Color32::WHITE);
                                assert!(galley.size().x <= room + 0.5 && galley.rows.len() <= 2 && galley.size().y <= words.height() + 1.0, "{w}x{h}: {word:?} at {size} takes {:?} of {room} by {}", galley.size(), words.height());
                            }
                        }
                    }
                };
                check(&army, 2, 1);
                check(&army, 2, 2);
                check(&army[..2], 2, 1);
                check(&army[..1], 1, 2);
                check(&[(&orders::SWITCH, "X", (Glyph::Power, "ON/OFF", ""))], 1, 2);
                check(&[(&orders::FORMATION, "", army[2].2), (&orders::CLOAK, "K", orders::CLOAK[1])], 2, 1);
            }
        })
        .drop_without_applying_deltas();
    }
}
