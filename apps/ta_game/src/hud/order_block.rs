//! The orders on the command deck, at its right end: one block of buttons that keep their places.
//! Two rows of six in a dark tray, moving and fighting above, work and the special orders below
//! (`orders::places`), each with its key; an order the selection cannot give leaves its place in
//! the tray empty, so the others stand where the hand knows them. Under them, in a tray of their
//! own, the standing orders (fire, movement, formation, the switches, duty, self-destruct), each
//! with the lamps of its settings and its key.
//!
//! The block answers what is done with it, by a click, a key or a click on the battlefield: the
//! button lights for a moment as its order goes out, and a standing order that changes says in
//! words what it is set to now, over its button.

use std::time::Instant;

use egui::{Align2, Color32, Pos2, Rect, Vec2 as EVec2};
use ta_sim::{Locomotion, Unit, UnitId, UnitType};
use ta_ui::i18n::{n, t};
use ta_ui::{metal, motion};

use super::Hud;
use super::deck::{CELL, FRAME, TRAY, socket};
use crate::game::{CommandMode, Game, MarkKind};
use crate::hud_icons::{Glyph, Lamp, order_button, stance_button};
use crate::orders::{Def, Kind};
use crate::theme::*;

/// How long a button stays lit after its order went out (seconds), and how long a standing order's
/// words stay over its button, the end of it fading.
const FLASH: f32 = 0.4;
const SAID: f32 = 1.5;
const SAID_FADE: f32 = 0.25;
/// The standing orders' places along their tray: as many as the orders stand across.
const STANCES: usize = crate::orders::COLUMNS;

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
/// cloak that is on), half lit (switches some on and some off), rusted (a countdown running), which
/// of its settings it is at.
struct Stance {
    what: Standing,
    glyph: Glyph,
    label: String,
    tip: String,
    lamp: Lamp,
    warn: bool,
    /// Its settings: which are lit (a bit each; more than one, a mixed selection), of how many.
    steps: Option<(u8, u8)>,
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
                self.light(s.what.action(), now);
            }
        } else {
            self.selection.clone_from(&game.selection);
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
    button: EVec2,
    stance: f32,
}

impl Block {
    /// The steel between the two trays.
    const SEAM: f32 = FRAME;

    fn fit(room: Rect, columns: usize) -> Block {
        let rest = room.height() - (2.0 * TRAY + CELL) - Block::SEAM - 2.0 * TRAY;
        let stance = (rest * 0.25).round().clamp(28.0, 34.0);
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
    if let Some(gunner) = first(&armed) {
        let (glyph, label, what) = [
            (Glyph::HoldFire, n("HOLD FIRE"), n("Hold fire: never shoots")),
            (Glyph::ReturnFire, n("RETURN FIRE"), n("Return fire: shoots back when shot at")),
            (Glyph::FireAtWill, n("FIRE AT WILL"), n("Fire at will: shoots whatever comes in range")),
        ][usize::from(gunner.fire_state.min(2))];
        let lit = settings(&armed, &|x| x.fire_state);
        let (glyph, label, what) = if lit.count_ones() > 1 { (Glyph::Mixed, n("MIXED FIRE"), n("Mixed: the selection's units have different fire orders")) } else { (glyph, label, what) };
        let tip = format!("{}\n{}", t(what), game.keys.tip(n("Click for the next fire order ({key})"), "fire_orders"));
        states.push(Stance { what: Standing::Fire, glyph, label: t(label).to_string(), tip, lamp: Lamp::Out, warn: false, steps: Some((lit, 3)) });
    }
    if let Some(mover) = first(&mobile) {
        let (glyph, label, what) = [
            (Glyph::HoldPosition, n("HOLD POSITION"), n("Hold position: stays where it is")),
            (Glyph::Maneuver, n("MANEUVER"), n("Maneuver: moves to answer fire nearby")),
            (Glyph::Roam, n("ROAM"), n("Roam: chases the enemy anywhere")),
        ][usize::from(mover.move_state.min(2))];
        let lit = settings(&mobile, &|x| x.move_state);
        let (glyph, label, what) = if lit.count_ones() > 1 { (Glyph::Mixed, n("MIXED MOVE"), n("Mixed: the selection's units have different move orders")) } else { (glyph, label, what) };
        let tip = format!("{}\n{}", t(what), game.keys.tip(n("Click for the next move order ({key})"), "move_orders"));
        states.push(Stance { what: Standing::Move, glyph, label: t(label).to_string(), tip, lamp: Lamp::Out, warn: false, steps: Some((lit, 3)) });
    }
    // In formation with the group it is sent with, or free of it (the rule "modern movement").
    if let Some(f) = game.selection_formation() {
        // (Two settings, its lamps as the fire and move orders have theirs: a mixed selection, some
        // in formation and some free, a neutral glyph and both lit; a click sets them all to the
        // other of its first unit's.)
        let free = f.pressed();
        let mixed = matches!(f, crate::game::Power::Mixed { .. });
        let (glyph, label, what) = if mixed {
            (Glyph::Mixed, n("MIXED FORMATION"), n("Mixed: some of the selection keep formation, some move freely"))
        } else if free {
            (Glyph::FreeMovement, n("FREE MOVEMENT"), n("Free movement: goes at its own speed when sent with a group. Click to keep formation"))
        } else {
            (Glyph::Formation, n("FORMATION"), n("Formation: keeps pace and shape with the group it is sent with. Click to move freely"))
        };
        let lit = if mixed { 0b11 } else { 1 << free as u8 };
        states.push(Stance { what: Standing::Formation, glyph, label: t(label).to_string(), tip: t(what).to_string(), lamp: Lamp::Out, warn: false, steps: Some((lit, 2)) });
    }
    if let Some(x) = first(&|t| t.def.cloak_cost > 0.0) {
        let ty = game.sim.unit_type(x);
        let (cost, moving) = (format!("{:.0}", ty.def.cloak_cost), format!("{:.0}", ty.def.cloak_cost_moving.max(ty.def.cloak_cost)));
        let (glyph, label, words) = if x.cloak_on {
            (Glyph::Cloaked, t("CLOAKED"), n("Cloaked ({key}): click to show yourself. Cloaking costs {cost} energy/s ({moving} while moving)"))
        } else {
            (Glyph::Visible, t("VISIBLE"), n("Visible ({key}): click to cloak, for {cost} energy/s ({moving} while moving)"))
        };
        let tip = game.keys.tip_with(words, "cloak", &[("cost", &cost), ("moving", &moving)]);
        states.push(Stance { what: Standing::Cloak, glyph, label: label.to_string(), tip, lamp: Lamp::of(x.cloak_on, false), warn: false, steps: None });
    }
    // A weapon toggle (`game/abilities.rs`): its name, lit while its weapons are in use.
    if let Some(toggle) = game.weapon_toggle() {
        states.push(Stance { what: Standing::Toggle, glyph: Glyph::DGun, label: game.weapon_toggle_label(), tip: game.weapon_toggle_tip(), lamp: Lamp::of(toggle.on, toggle.mixed), warn: false, steps: None });
    }
    // The switches: all on, all off, or some of each, which the button says as TA's does.
    if let Some(power) = game.selection_power() {
        let (label, tip) = super::power_words(power, &game.keys);
        let lamp = Lamp::of(power == crate::game::Power::On, matches!(power, crate::game::Power::Mixed { .. }));
        states.push(Stance { what: Standing::Power, glyph: Glyph::Power, label, tip, lamp, warn: false, steps: None });
    }
    // The constructors' duty: what they do by themselves (a menu of them opens from it).
    if let Some(duty) = game.duty_control() {
        states.push(Stance { what: Standing::Duty, glyph: Glyph::Duty, label: duty.label, tip: duty.tip, lamp: Lamp::of(duty.lit, false), warn: false, steps: None });
    }
    // Self-destruct last, quiet (red while it counts down).
    let counting = u.self_destruct_at.is_some() && u.self_destruct_manual;
    let (label, tip) = if counting {
        (t("CANCEL"), t("Counting down: click to cancel").to_string())
    } else {
        (t("SELF-DESTRUCT"), game.keys.tip(n("Self-destruct: blow up the selection after a five-second countdown ({key}); again to cancel"), "self_destruct"))
    };
    states.push(Stance { what: Standing::Destruct, glyph: Glyph::SelfDestruct, label: label.to_string(), tip, lamp: Lamp::Out, warn: counting, steps: None });
    states
}

impl Hud {
    /// The STOP key was pressed with something of ours selected: its button answers as to a click.
    pub fn stop_pressed(&mut self) {
        self.answers.stopped = true;
    }

    /// The orders' block in `room` (inside the command plate's steel): the orders the selection can
    /// give (`offered`) in their places, and its standing orders under them. A click gives one: STOP
    /// at once, a targeted order with the next click on the battlefield, a standing order for the
    /// whole selection.
    pub(super) fn order_block(&mut self, ui: &mut egui::Ui, room: Rect, game: &mut Game, offered: &[Def]) {
        let now = ui.input(|i| i.time);
        self.answers.hear(game, offered, now);
        let (columns, places) = crate::orders::places(offered);
        let block = Block::fit(room, columns);
        for tray in [block.orders, block.stances] {
            ui.painter().add(metal::well(tray, pal().inset));
        }
        let mut chosen: Option<Def> = None;
        for (i, place) in places.iter().enumerate() {
            let rect = block.order(i, columns);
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
        // The standing orders.
        let states = standing_orders(game);
        self.answers.watch(game, &states, now);
        let kinds: Vec<Standing> = states.iter().map(|s| s.what).collect();
        let places = stance_places(&kinds);
        let mut clicked = None;
        let mut duty_button = None;
        let mut said_at = None;
        for (i, place) in places.iter().enumerate() {
            let rect = block.stance(i, places.len());
            let Some(s) = place.map(|k| &states[k]) else {
                socket(ui.painter(), rect);
                continue;
            };
            let key = if s.what.action().is_empty() { String::new() } else { game.keys.text_or(s.what.action(), "") };
            let flash = self.answers.flash(s.what.action(), now);
            let resp = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(("stance", s.what as u8)), |ui| stance_button(ui, s.glyph, rect.size(), s.lamp, s.warn, s.steps, &key, flash)).inner;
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
        if let Some(what) = clicked {
            self.answers.light(what.action(), now);
            let first = |f: &dyn Fn(&UnitType) -> bool| game.selection.iter().filter_map(|&id| game.sim.unit(id)).find(|u| f(game.sim.unit_type(u)));
            let armed = |t: &UnitType| t.weapons.iter().any(|w| w.is_some());
            match what {
                Standing::Fire => {
                    let next = first(&armed).map_or(0, |u| (u.fire_state + 1) % 3);
                    game.set_states(Some(next), None);
                }
                Standing::Move => {
                    let next = first(&|t| armed(t) && t.locomotion != Locomotion::Static).map_or(0, |u| (u.move_state + 1) % 3);
                    game.set_states(None, Some(next));
                }
                Standing::Cloak => game.toggle_cloak(),
                Standing::Toggle => game.toggle_selection_weapons(),
                // (Some on and some off: all one way, as TA's button and its key do.)
                Standing::Power => {
                    if let Some(power) = game.selection_power() {
                        game.set_active(power.pressed());
                    }
                }
                Standing::Formation => game.toggle_formation(),
                Standing::Destruct => game.self_destruct_selection(),
                // (The duty button opens its menu by itself.)
                Standing::Duty => {}
            }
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
}
