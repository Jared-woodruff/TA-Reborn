//! The orders in the battle's column, in one of two forms.
//!
//! In words ([`Hud::order_words`]), as TA's own panel has them: the standing orders (fire, movement, formation, the
//! switches, duty) a plate each across the column, that says what it is set to beside a lamp for each of its settings; and
//! at the column's foot the orders, two plates to a row, each with its key; self-destruct last.
//!
//! As small plates ([`Hud::order_block`]) under a builder's pictures: two rows of six, moving and fighting above, work and
//! the special orders below (`orders::places`), each with its picture and its key; an order the selection cannot give
//! leaves its place empty, so the others stand where the hand knows them. Under them the standing orders, each with the
//! lamps of its settings and its key.
//!
//! Both answer what is done with them, by a click, a key or a click on the battlefield: the plate lights for a moment as
//! its order goes out, and a standing order that changes on a small plate says in words what it is set to now, over it.

use std::time::Instant;

use egui::{Align2, Color32, Pos2, Rect, Vec2 as EVec2};
use ta_sim::{Locomotion, Unit, UnitId, UnitType};
use ta_ui::i18n::{n, t};
use ta_ui::{metal, motion};

use super::Hud;
use super::deck::{CELL, TRAY, socket};
use super::frame;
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
/// The letters of the plates in words (points): the most, and the least they shrink to.
const WORDS: (f32, f32) = (13.0, 8.0);

/// A standing order of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Fire,
    Move,
    Formation,
    Cloak,
    Toggle,
    Power,
    /// A metal maker's: off by itself while the metal store is full.
    Auto,
    Duty,
    Destruct,
}

impl Standing {
    /// Its key binding's action (none: formation and a metal maker's automatic switch have no key).
    fn action(self) -> &'static str {
        match self {
            Standing::Fire => "fire_orders",
            Standing::Move => "move_orders",
            Standing::Formation | Standing::Auto => "",
            Standing::Cloak => "cloak",
            Standing::Toggle => "weapon_toggle",
            Standing::Power => "on_off",
            Standing::Duty => "duty",
            Standing::Destruct => "self_destruct",
        }
    }

    /// What its button is lit by ([`Answers`]): its key's action, or its own name without one.
    fn mark(self) -> &'static str {
        match self {
            Standing::Formation => "formation",
            Standing::Auto => "auto_switch",
            _ => self.action(),
        }
    }

    /// Its place along the tray when that is free (self-destruct always at the end, away from the
    /// rest).
    fn home(self) -> usize {
        match self {
            Standing::Fire => 0,
            Standing::Move => 1,
            Standing::Formation => 2,
            Standing::Cloak | Standing::Toggle | Standing::Auto => 3,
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
    /// weapon toggle's setting (its label is the weapon's name) or an automatic switch's, and no duty as the menu of duties
    /// calls it.
    fn words(&self) -> String {
        match self.what {
            Standing::Toggle | Standing::Auto => format!("{} · {}", self.label, t(if self.lamp == Lamp::Lit { n("ON") } else { n("OFF") })),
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

    /// The lamps of its plate in words: those alight, a bit each, and how many there are: one for each setting, or the one of
    /// what is simply on or off.
    fn lamps(&self) -> (u8, u8) {
        self.steps().unwrap_or((u8::from(self.lamp == Lamp::Lit), 1))
    }
}

/// The selection's orders as the column shows them this frame: those it can give, with their places, and its standing orders.
pub(super) struct Orders {
    offered: Vec<Def>,
    /// How many columns the small plates stand in, and their places ([`orders::places`]).
    columns: usize,
    places: Vec<Option<Def>>,
    states: Vec<Stance>,
}

impl Orders {
    pub(super) fn of(game: &Game) -> Orders {
        let offered = orders::available(game);
        let (columns, places) = orders::places(&offered);
        Orders { columns, places, states: standing_orders(game), offered }
    }

    /// Its standing orders that have a plate across the column: all but self-destruct, which stands with the orders.
    fn standing(&self) -> impl Iterator<Item = &Stance> {
        self.states.iter().filter(|s| s.what != Standing::Destruct)
    }

    /// How many plates those take, and how many the orders in words, self-destruct's with them.
    pub(super) fn rows(&self) -> usize {
        self.standing().count()
    }
    pub(super) fn words(&self) -> usize {
        self.offered.len() + 1
    }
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

/// The small plates laid out in a room: the orders' two rows and the standing orders' under them, how large the orders'
/// plates are and how tall the standing orders'.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    orders: Rect,
    stances: Rect,
    button: EVec2,
    stance: f32,
}

impl Block {
    fn fit(room: Rect, columns: usize) -> Block {
        let rest = room.height() - (2.0 * TRAY + CELL) - frame::SEAM - 2.0 * TRAY;
        let stance = (rest * 0.31).round().clamp(22.0, 34.0);
        let tall = ((rest - stance) / 2.0).floor();
        let wide = ((room.width() - 2.0 * TRAY - CELL * (columns - 1) as f32) / columns as f32).floor();
        let orders = Rect::from_min_size(room.min, EVec2::new(room.width(), 2.0 * tall + CELL + 2.0 * TRAY));
        let stances = Rect::from_min_max(Pos2::new(room.left(), room.bottom() - stance - 2.0 * TRAY), room.max);
        Block { orders, stances, button: EVec2::new(wide, tall), stance }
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

/// The places of `count` orders in words in `room`, two to a row: from its head on, the last (self-destruct) in its lower
/// right corner.
fn word_places(room: Rect, count: usize) -> Vec<Rect> {
    let rows = count.div_ceil(2).max(1);
    let wide = ((room.width() - frame::SEAM) / 2.0).floor();
    let tall = ((room.height() + frame::SEAM) / rows as f32 - frame::SEAM).floor();
    let at = |i: usize| {
        let left = if i.is_multiple_of(2) { room.left() } else { room.right() - wide };
        Rect::from_min_size(Pos2::new(left, room.top() + (i / 2) as f32 * (tall + frame::SEAM)), EVec2::new(wide, tall))
    };
    (0..count).map(|i| at(if i + 1 == count { 2 * rows - 1 } else { i })).collect()
}

/// An order's name on its plate where its own would not go on a line of it (the hint has that one).
fn short_name(kind: Kind) -> Option<&'static str> {
    matches!(kind, Kind::Mode(CommandMode::AreaMex)).then(|| t(n("EXTRACTORS")))
}

/// The order the plates in words go in: moving first, then what stands beside it in the column.
fn in_words(offered: &[Def]) -> Vec<Def> {
    const FIRST: [&str; 6] = ["move", "stop", "guard", "patrol", "attack", "fight"];
    let place = |def: &Def| FIRST.iter().position(|&action| action == def.action).unwrap_or(FIRST.len());
    let mut sorted = offered.to_vec();
    sorted.sort_by_key(place);
    sorted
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
    // Factories alone: the fire and move orders they give the units they make.
    let made = orders::made(&game.sim, &game.selection);
    if let Some(made) = made.as_ref().filter(|made| made.armed) {
        let lit = made.lit(|f| f.made.fire);
        let (now, tip) = made.shown(&orders::FIRE, lit, (Glyph::MixedFire, n("MIXED FIRE"), n("Mixed: the factories give different fire orders")), &game.keys.tip(n("Click for the next fire order ({key})"), "fire_orders"));
        states.push(button(Standing::Fire, now, tip, &orders::FIRE, lit));
        let lit = made.lit(|f| f.made.movement);
        let (now, tip) = made.shown(&orders::MOVEMENT, lit, (Glyph::MixedMove, n("MIXED MOVE"), n("Mixed: the factories give different move orders")), &game.keys.tip(n("Click for the next move order ({key})"), "move_orders"));
        states.push(button(Standing::Move, now, tip, &orders::MOVEMENT, lit));
    }
    let made = made.is_some_and(|made| made.armed);
    // (A transport's that loads as its fire orders say: load, unload, carry.)
    if !made && let Some(fire) = orders::fire_orders(&game.sim, &game.selection) {
        let now = fire.shown();
        let mut tip = format!("{}\n{}", t(now.2), game.keys.tip(fire.next(), "fire_orders"));
        if fire.loading && fire.units.iter().all(|&u| !ta_sim::ferry::by_script(u, game.sim.unit_type(u))) {
            tip = format!("{}\n{tip}", t("Switched off: it loads and unloads by orders alone"));
        }
        states.push(button(Standing::Fire, now, tip, fire.settings(), settings_lit(fire.units.iter().map(|u| u.fire_state))));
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
        let factories = orders::made(&game.sim, &game.selection).is_some();
        let tip = if factories { format!("{}\n{}", t("For every unit made here from now on:"), t(now.2)) } else { t(now.2).to_string() };
        states.push(button(Standing::Formation, now, tip, &orders::FORMATION, if mixed { 0b11 } else { 1 << free }));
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
    // A metal maker's own hand on its switch.
    if let Some(auto) = game.selection_auto_switch() {
        let (on, mixed) = (auto == crate::game::Power::On, matches!(auto, crate::game::Power::Mixed { .. }));
        states.push(Stance { what: Standing::Auto, glyph: Glyph::Duty, label: t(super::AUTO_SWITCH).to_string(), tip: t(super::AUTO_SWITCH_TIP).to_string(), lamp: Lamp::of(on, mixed), warn: false, settings: &orders::SWITCH, lit: switched(on, mixed) });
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

    /// The orders as small plates in `room`: those the selection can give in their places, and its standing orders under
    /// them. A click gives one: STOP at once, a targeted order with the next click on the battlefield, a standing order for
    /// the whole selection.
    pub(super) fn order_block(&mut self, ui: &mut egui::Ui, room: Rect, game: &mut Game, orders: &Orders) {
        let now = ui.input(|i| i.time);
        self.answers.hear(game, &orders.offered, now);
        let Orders { columns, places, states, .. } = orders;
        let block = Block::fit(room, *columns);
        for tray in [block.orders, block.stances] {
            ui.painter().add(metal::well(tray, pal().inset));
        }
        let mut chosen: Option<Def> = None;
        for (i, place) in places.iter().enumerate() {
            let rect = block.order(i, *columns);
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
            self.give(ui, game, def, now);
        }
        self.answers.watch(game, states, now);
        let (mut clicked, mut duty_button, mut said_at) = (None, None, None);
        let kinds = stance_places(&states.iter().map(|s| s.what).collect::<Vec<_>>());
        for (i, place) in kinds.iter().enumerate() {
            let rect = block.stance(i, kinds.len());
            let Some(s) = place.map(|k| &states[k]) else {
                socket(ui.painter(), rect);
                continue;
            };
            let flash = self.answers.flash(s.what.mark(), now);
            let resp = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(("stance", s.what as u8)), |ui| stance_button(ui, s.glyph, rect.size(), s.lamp, s.warn, s.steps(), &s.key(game), flash)).inner;
            match s.what {
                Standing::Fire => self.anchors.order("fire_state", resp.rect),
                Standing::Duty => duty_button = Some(resp.clone()),
                _ => {}
            }
            if self.answers.said.as_ref().is_some_and(|(what, _, _)| *what == s.what) {
                said_at = Some(resp.rect);
            }
            if resp.on_hover_text(format!("{}\n{}", s.label, s.tip)).clicked() {
                clicked = Some(s.what);
            }
        }
        self.stand(game, clicked, duty_button, now);
        // What a standing order was just set to, in words over its plate.
        if let (Some((_, words, since)), Some(at)) = (&self.answers.said, said_at) {
            say(ui.ctx(), at, words, (now - since) as f32);
        }
        self.keep_lit(ui);
    }

    /// The orders in words: the standing orders a plate each down `stances`, and in `words` those the selection can give,
    /// self-destruct last.
    pub(super) fn order_words(&mut self, ui: &mut egui::Ui, stances: Option<Rect>, words: Option<Rect>, game: &mut Game, orders: &Orders) {
        let now = ui.input(|i| i.time);
        self.answers.hear(game, &orders.offered, now);
        self.answers.watch(game, &orders.states, now);
        let (mut clicked, mut duty_button) = (None, None);
        if let Some(room) = stances {
            let count = orders.rows().max(1);
            let tall = ((room.height() + frame::SEAM) / count as f32 - frame::SEAM).floor();
            // (One size for them all, that every setting of each has room in: it stays as they change.)
            let labels: Vec<(&str, f32)> = orders.standing().flat_map(|s| {
                let within = hud_icons::standing_room(room.width(), tall, s.lamps().1);
                s.settings.iter().filter(|_| !matches!(s.what, Standing::Toggle | Standing::Auto)).map(|&(_, label, _)| t(label)).chain([s.label.as_str()]).map(move |label| (label, within))
            }).collect();
            let size = hud_icons::family_size_of(ui.painter(), labels, WORDS.0.min(tall * 0.52), WORDS.1);
            for (i, s) in orders.standing().enumerate() {
                let rect = Rect::from_min_size(room.min + EVec2::new(0.0, i as f32 * (tall + frame::SEAM)), EVec2::new(room.width(), tall));
                let resp = hud_icons::standing_plate(ui, rect, egui::Id::new(("standing order", s.what as u8)), &s.label, size, s.lamps(), self.answers.flash(s.what.mark(), now));
                match s.what {
                    Standing::Fire => self.anchors.order("fire_state", rect),
                    Standing::Duty => duty_button = Some(resp.clone()),
                    _ => {}
                }
                if resp.on_hover_text(s.tip.as_str()).clicked() {
                    clicked = Some(s.what);
                }
            }
        }
        if let Some(room) = words {
            let offered = in_words(&orders.offered);
            let destruct = orders.states.iter().find(|s| s.what == Standing::Destruct);
            let names: Vec<String> = offered.iter().map(|def| short_name(def.kind).map_or_else(|| ta_ui::i18n::upper(def.name(game)), str::to_string)).chain([match destruct {
                Some(s) if s.warn => s.label.clone(),
                _ => t(n("SELF-D")).to_string(),
            }]).collect();
            let places = word_places(room, names.len());
            let tall = places[0].height();
            // (One too long for a line in the smallest letters stands on two, in those: the others are none the smaller for it.)
            let within = places[0].width() - 14.0;
            let on_a_line = |name: &str| hud_icons::lettering(ui.painter(), name, WORDS.1, within, egui::Color32::WHITE).rows.len() < 2;
            let sizes: Vec<Option<f32>> = names.iter().map(|name| (!on_a_line(name)).then_some(WORDS.1)).collect();
            let size = hud_icons::family_size_of(ui.painter(), names.iter().zip(&sizes).filter(|(_, size)| size.is_none()).map(|(name, _)| (name.as_str(), within)).collect::<Vec<_>>(), WORDS.0.min(tall * 0.52), WORDS.1);
            let mut chosen = None;
            for (((name, own), rect), def) in names.iter().zip(sizes).zip(places).zip(offered.iter().map(Some).chain([None])) {
                let id = egui::Id::new(("order in words", def.map_or("self_destruct", |def| def.action)));
                let on = def.is_some_and(|def| matches!(def.kind, Kind::Mode(m) if game.command_mode == Some(m)));
                let (action, tip) = match (def, destruct) {
                    (Some(def), _) => (def.action, def.tip(game)),
                    (None, Some(s)) => (s.what.mark(), s.tip.clone()),
                    (None, None) => continue,
                };
                let warn = def.is_none() && destruct.is_some_and(|s| s.warn);
                let key = game.keys.text_or(action, "");
                let resp = hud_icons::word_plate(ui, rect, id, name, own.unwrap_or(size), &key, on, warn, self.answers.flash(action, now));
                self.anchors.order(action, rect);
                if resp.on_hover_text(tip).clicked() {
                    match def {
                        Some(def) => chosen = Some(*def),
                        None => clicked = Some(Standing::Destruct),
                    }
                }
            }
            if let Some(def) = chosen {
                self.give(ui, game, def, now);
            }
        }
        self.stand(game, clicked, duty_button, now);
        self.keep_lit(ui);
    }

    /// An order's plate was clicked.
    fn give(&mut self, ui: &egui::Ui, game: &mut Game, def: Def, now: f64) {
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

    /// A standing order's plate was `clicked`: it goes to its next setting; the duty's opens its menu (`duty`: its plate).
    fn stand(&mut self, game: &mut Game, clicked: Option<Standing>, duty: Option<egui::Response>, now: f64) {
        if let Some(what) = clicked {
            self.answers.light(what.mark(), now);
            set(game, what);
        }
        if let Some(button) = duty {
            super::deck::duty_menu(&button, game);
        }
    }

    fn keep_lit(&self, ui: &egui::Ui) {
        if !self.answers.lit.is_empty() || self.answers.said.is_some() {
            ui.ctx().request_repaint();
        }
    }
}

/// Sets the selection's standing order `what` to its next setting, as its key does.
fn set(game: &mut Game, what: Standing) {
    let armed = |t: &UnitType| t.weapons.iter().any(|w| w.is_some());
    match what {
        Standing::Fire => {
            if game.step_made_fire(false).is_some() {
                return;
            }
            let next = orders::fire_orders(&game.sim, &game.selection).map_or(0, |fire| (fire.first() + 1) % 3);
            game.set_states(Some(next), None);
        }
        Standing::Move => {
            if game.step_made_movement(false).is_some() {
                return;
            }
            let mobile = |u: &&Unit| armed(game.sim.unit_type(u)) && game.sim.unit_type(u).locomotion != Locomotion::Static;
            let next = game.selection.iter().filter_map(|&id| game.sim.unit(id)).find(mobile).map_or(0, |u| (u.move_state + 1) % 3);
            game.set_states(None, Some(next));
        }
        Standing::Formation => game.toggle_formation(),
        Standing::Cloak => game.toggle_cloak(),
        Standing::Toggle => game.toggle_selection_weapons(),
        // (Some on and some off: all one way, as TA's button and its key do.)
        Standing::Power => {
            if let Some(power) = game.selection_power() {
                game.set_active(power.pressed());
            }
        }
        Standing::Auto => game.toggle_auto_switch(),
        Standing::Destruct => game.self_destruct_selection(),
        // (The duty button opens its menu by itself.)
        Standing::Duty => {}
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
    painter.add(egui::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha((150.0 * opacity) as u8) }.as_shape(tag, 0.0));
    painter.rect_filled(tag.expand(1.0), 0.0, metal::STEEL_EDGE.gamma_multiply(opacity));
    painter.rect_filled(tag, 0.0, pal().panel_hi.gamma_multiply(opacity));
    painter.rect_stroke(tag, 0.0, egui::Stroke::new(1.0, pal().live_dim.gamma_multiply(opacity)), egui::StrokeKind::Inside);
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
        assert_eq!(places(&[Power, Auto, Destruct]), [None, None, None, Some(Auto), Some(Power), Some(Destruct)]);
        assert_eq!(places(&[Formation, Duty, Destruct]), [None, None, Some(Formation), None, Some(Duty), Some(Destruct)]);
        // The Commander: every place taken.
        assert_eq!(places(&[Fire, Move, Formation, Cloak, Duty, Destruct]), [Some(Fire), Some(Move), Some(Formation), Some(Cloak), Some(Duty), Some(Destruct)]);
        // Two that share a place: the second goes to a free one.
        assert_eq!(places(&[Formation, Power, Duty, Destruct]), [None, None, Some(Formation), Some(Duty), Some(Power), Some(Destruct)]);
        // Everything at once: nine across, in order.
        let every = [Fire, Move, Formation, Cloak, Toggle, Power, Auto, Duty, Destruct];
        assert_eq!(places(&every), every.map(Some));
    }

    const WINDOWS: [(f32, f32); 5] = [(1024.0, 576.0), (1280.0, 720.0), (1680.0, 720.0), (1600.0, 900.0), (2560.0, 1440.0)];

    fn screen(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, EVec2::new(w, h))
    }

    fn apart(all: &[Rect]) -> bool {
        all.iter().enumerate().all(|(i, a)| all[i + 1..].iter().all(|b| !a.shrink(0.5).intersects(b.shrink(0.5))))
    }

    /// Under a builder's pictures its orders stand in their trays, off each other, each large enough to click.
    #[test]
    fn the_small_plates_stand_in_their_trays() {
        for (w, h) in WINDOWS {
            let asked = frame::Asked { aspect: 1.0, chosen: true, orders: true, building: true, tabs: 2, stances: 5, words: 13, ..Default::default() };
            let room = frame::Frame::of(screen(w, h), &asked).icons.unwrap();
            let block = Block::fit(room, 6);
            let buttons: Vec<Rect> = (0..12).map(|i| block.order(i, 6)).collect();
            let stances: Vec<Rect> = (0..6).map(|i| block.stance(i, 6)).collect();
            assert!(buttons.iter().all(|b| block.orders.shrink(TRAY - 0.01).contains_rect(*b)), "{w}x{h}: {block:?}");
            assert!(stances.iter().all(|b| block.stances.shrink(TRAY - 0.01).contains_rect(*b)), "{w}x{h}: {block:?}");
            assert!(room.contains_rect(block.orders) && room.contains_rect(block.stances) && block.orders.bottom() < block.stances.top(), "{block:?}");
            assert!(apart(&buttons.into_iter().chain(stances).collect::<Vec<_>>()), "{w}x{h}");
            assert!(block.button.min_elem() >= 24.0 && block.stance >= 22.0, "{w}x{h}: {block:?}");
        }
    }

    /// The orders in words fill their room two to a row, self-destruct in its last corner whatever their number.
    #[test]
    fn the_plates_in_words_fill_their_rows() {
        for (w, h) in WINDOWS {
            for words in 2..=13 {
                let asked = frame::Asked { aspect: 1.0, chosen: true, orders: true, stances: 4, words, ..Default::default() };
                let room = frame::Frame::of(screen(w, h), &asked).words.unwrap();
                let places = word_places(room, words);
                assert_eq!(places.len(), words);
                assert!(places.iter().all(|r| room.expand(0.5).contains_rect(*r) && r.height() >= 17.0), "{w}x{h}, {words}: {places:?} in {room:?}");
                assert!(apart(&places), "{w}x{h}, {words}");
                let last = places[words - 1];
                assert!((last.right() - room.right()).abs() < 0.5 && places.iter().all(|r| r.top() <= last.top()), "{w}x{h}, {words}: {last:?}");
            }
        }
    }

    /// The extractors' plate has a name of its own, short enough for a line of it in every language: "Extractors in an area" is
    /// for the hint, and stood there in two lines of the smallest letters.
    #[test]
    fn the_extractors_name_goes_on_a_line() {
        assert_eq!(short_name(Kind::Mode(CommandMode::Repair)), None);
        let name = || short_name(Kind::Mode(CommandMode::AreaMex)).unwrap();
        crate::hud::languages::each("hud::order_block::tests::the_extractors_name_goes_on_a_line", &crate::hud::languages::ALL, |code| {
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            for (w, h) in WINDOWS {
                let asked = frame::Asked { aspect: 1.0, chosen: true, orders: true, stances: 4, words: 13, ..Default::default() };
                let within = word_places(frame::Frame::of(screen(w, h), &asked).words.unwrap(), 13)[0].width() - 14.0;
                ctx.run_ui(Default::default(), |ui| {
                    let set = hud_icons::lettering(ui.painter(), name(), WORDS.1, within, egui::Color32::WHITE);
                    assert_eq!(set.rows.len(), 1, "{code}, {w}x{h}: {within} points");
                }).drop_without_applying_deltas();
            }
        });
    }

    /// Moving, stopping, guarding and fighting come first, two by two as they stand; what else there is after them.
    #[test]
    fn the_words_go_as_they_are_used() {
        let defs: Vec<Def> = ["stop", "move", "attack", "fight", "patrol", "guard", "repair", "reclaim", "perspective"].iter().map(|&action| Def { kind: Kind::Stop, glyph: Glyph::Stop, action, group: orders::Group::Command }).collect();
        let order: Vec<&str> = in_words(&defs).iter().map(|def| def.action).collect();
        assert_eq!(order, ["move", "stop", "guard", "patrol", "attack", "fight", "repair", "reclaim", "perspective"]);
    }
}
