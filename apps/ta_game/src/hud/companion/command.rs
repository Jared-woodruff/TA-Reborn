//! The companion screen's command plates: the forces (the control groups, the selection, the
//! groups of units), production (the factories grouped by what they are and what they make, the
//! idle constructors and factories), and our allies in a team game. And the census they draw on:
//! what the page finds among the units, in one pass a tick.

use std::collections::HashMap;

use egui::{Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use glam::Vec3;
use ta_sim::{Fx, Order, UnitId};
use ta_ui::i18n::{t, tf};
use ta_vfs::Vfs;

use super::layout::{PAD, Plate, Want};
use crate::game::Game;
use crate::hud::Hud;
use crate::hud::deck::{FORCE_ROW, Force, TRAY, section};
use crate::hud::eta::Eta;
use crate::theme::*;

/// A caption's row; the selection's card at the least, and the gaps over it and under it; a
/// factory's row; the idle line under them; a control group's slot; an ally's card.
const CAPTION: f32 = 30.0;
const CARD: f32 = 96.0;
const AROUND: f32 = 14.0;
/// A group of units' row, its hairline with it, and the plate's width inside from which two columns
/// of them have room for their names.
const GROUP: f32 = 31.0;
const APART: f32 = 250.0;
const ROW: f32 = 30.0;
const FOOTER: f32 = 26.0;
const SLOT: egui::Vec2 = egui::Vec2::new(52.0, 40.0);
const ALLY: f32 = 92.0;
/// Ticks between counts of what spends the most (each a pass over what may spend, not over
/// everything every frame).
const SPENDING_EVERY: u64 = 10;

/// Something of ours being built: how far along, and how fast its builders would build it at
/// full speed (whole builds a second; none for none at it).
#[derive(Clone, Debug)]
pub(super) struct Frame {
    pub id: UnitId,
    pub kind: usize,
    pub done: f32,
    pub pace: f32,
}

/// A kind of unit of ours spending: how many, and what they spend a second together.
#[derive(Clone, Debug)]
pub(super) struct Spender {
    pub kind: usize,
    pub count: usize,
    pub metal: f32,
    pub energy: f32,
}

/// What a factory is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Doing {
    /// Nothing queued (as `Game::idle_factories` has it).
    Idle,
    /// Upgrading in place: at work, though it makes nothing.
    Upgrading,
    /// Making this kind of unit.
    Making(usize),
}

/// Factories of one kind doing one thing: a row of the production plate.
#[derive(Clone, Debug)]
pub(super) struct FactoryRow {
    pub kind: usize,
    pub doing: Doing,
    pub ids: Vec<UnitId>,
    /// Units queued in them all.
    pub queued: usize,
    /// The unit on a pad furthest along: it, how far, and its builders' pace (see [`Frame`]).
    pub furthest: Option<(UnitId, f32, f32)>,
}

/// One of our allies: the worth of its army, and its Commander's health and place.
#[derive(Clone, Debug)]
pub(super) struct Ally {
    pub player: u8,
    pub army: f32,
    pub commander: Option<(f32, Vec3)>,
}

/// What the page finds among the units, once a tick (the frames drawn between ticks use it again).
#[derive(Clone, Default)]
pub(super) struct Census {
    key: Option<(u64, u64, u8)>,
    /// When what spends the most was last counted.
    spent_at: Option<u64>,
    pub frames: Vec<Frame>,
    pub factories: Vec<FactoryRow>,
    pub spenders: Vec<Spender>,
    pub allies: Vec<Ally>,
}

impl Census {
    /// Counts again when the battle has gone on (or back) a tick, or another player is shown: one
    /// pass over the units, what spends the most every [`SPENDING_EVERY`] ticks of it.
    pub(super) fn update(&mut self, game: &Game) {
        let sim = &game.sim;
        let owner = game.hud_player();
        let key = (sim.tick, game.shown_version, owner);
        if self.key == Some(key) {
            return;
        }
        let spend = self.spent_at.is_none_or(|at| sim.tick >= at + SPENDING_EVERY || sim.tick < at || self.key.is_some_and(|k| k.2 != owner));
        self.key = Some(key);
        self.frames.clear();
        self.allies.clear();
        let allies = game.allies();
        self.allies.extend(allies.iter().map(|&player| Ally { player, army: 0.0, commander: None }));
        let mut spenders: Vec<Spender> = Vec::new();
        let mut rows: HashMap<(usize, Doing), FactoryRow> = HashMap::new();
        let mut paces: HashMap<UnitId, f32> = HashMap::new();
        for u in sim.units() {
            if u.dead {
                continue;
            }
            // (Whoever is building something of ours: how fast it goes.)
            if let Some(job) = u.build
                && let Some(target) = sim.unit(job.target).filter(|t| t.owner == owner && !t.is_complete())
            {
                let work = sim.unit_type(target).build_work.max(1) as f32;
                *paces.entry(job.target).or_default() += sim.unit_type(u).work_rate as f32 * ta_sim::cob::TICKS_PER_SECOND as f32 / work;
            }
            if u.owner == owner {
                if !u.is_complete() {
                    self.frames.push(Frame { id: u.id, kind: u.type_id, done: u.build_progress.to_f32().clamp(0.0, 1.0), pace: 0.0 });
                    continue;
                }
                let ty = sim.unit_type(u);
                if sim.types.makes_units(ty) {
                    let doing = if u.self_work.is_some() || matches!(u.orders.front(), Some(Order::Upgrade(_))) {
                        Doing::Upgrading
                    } else if let Some(&kind) = u.factory_queue.front() {
                        Doing::Making(kind)
                    } else if let Some(target) = u.build.and_then(|b| sim.unit(b.target)) {
                        Doing::Making(target.type_id)
                    } else {
                        Doing::Idle
                    };
                    let row = rows.entry((u.type_id, doing)).or_insert_with(|| FactoryRow { kind: u.type_id, doing, ids: Vec::new(), queued: 0, furthest: None });
                    row.ids.push(u.id);
                    row.queued += u.factory_queue.len();
                    if let Some(target) = u.build.and_then(|b| sim.unit(b.target)).filter(|t| !t.is_complete()) {
                        let done = target.build_progress.to_f32().clamp(0.0, 1.0);
                        if row.furthest.is_none_or(|(_, d, _)| done > d) {
                            row.furthest = Some((target.id, done, 0.0));
                        }
                    }
                }
                if spend && may_spend(sim, u, ty) {
                    let f = sim.unit_flows(u);
                    let (metal, energy) = (f.metal_use.to_f32(), f.energy_use.to_f32());
                    if metal >= 0.05 || energy >= 0.05 {
                        match spenders.iter_mut().find(|s| s.kind == u.type_id) {
                            Some(s) => {
                                s.count += 1;
                                s.metal += metal;
                                s.energy += energy;
                            }
                            None => spenders.push(Spender { kind: u.type_id, count: 1, metal, energy }),
                        }
                    }
                }
            } else if let Some(ally) = self.allies.iter_mut().find(|a| a.player == u.owner)
                && u.is_complete()
            {
                // (As the battle's ally strip counts them.)
                let ty = sim.unit_type(u);
                if ty.def.is_commander {
                    ally.commander = Some(((u.health / u.max_health(ty)).to_f32().clamp(0.0, 1.0), Vec3::from_array(u.pos.to_f32())));
                } else if ty.locomotion != ta_sim::Locomotion::Static && ty.weapons.iter().any(|w| w.is_some()) {
                    ally.army += ty.cost_metal.to_f32() + ty.cost_energy.to_f32() / 60.0;
                }
            }
        }
        for f in &mut self.frames {
            f.pace = paces.get(&f.id).copied().unwrap_or(0.0);
        }
        self.frames.sort_by(|a, b| b.done.total_cmp(&a.done).then(a.id.cmp(&b.id)));
        let mut factories: Vec<FactoryRow> = rows.into_values().collect();
        for row in &mut factories {
            if let Some((id, done, _)) = row.furthest {
                row.furthest = Some((id, done, paces.get(&id).copied().unwrap_or(0.0)));
            }
        }
        sort_rows(&mut factories);
        self.factories = factories;
        if spend {
            self.spent_at = Some(sim.tick);
            self.spenders = spenders;
        }
    }
}

/// Whether a unit may be spending, as `Sim::unit_flows` reckons it: building, paying an upkeep (a
/// metal maker, a radar; its enhancements', which may bring a shield; its shield's, a Supreme
/// Commander shield generator's `ShieldEnergyUse`; the modules a building has taken on), cloaked,
/// viewing from afar, or building its missiles (others' flows are not asked for).
fn may_spend(sim: &ta_sim::Sim, u: &ta_sim::Unit, ty: &ta_sim::UnitType) -> bool {
    u.build.is_some()
        || ty.energy_use > Fx::ZERO
        || u.boost.is_some()
        || ty.abilities.shield.is_some_and(|s| s.energy > Fx::ZERO)
        || ty.transport_capacity == 0 && !u.cargo.is_empty()
        || u.cloak_on
        || u.remote_view.is_some()
        || ty.weapons.iter().flatten().any(|&w| sim.weapon_types.get(w).def.stockpile)
}

/// The production plate's rows in order: the idle first (they want something to do), then those
/// upgrading, then the furthest along; one kind and what it does after another alike.
fn sort_rows(rows: &mut [FactoryRow]) {
    let rank = |r: &FactoryRow| match r.doing {
        Doing::Idle => 0,
        Doing::Upgrading => 1,
        Doing::Making(_) => 2,
    };
    rows.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.furthest.map_or(0.0, |f| f.1).total_cmp(&a.furthest.map_or(0.0, |f| f.1))).then(a.kind.cmp(&b.kind)).then(a.ids.first().cmp(&b.ids.first())));
}

/// How tall the card of a selection of `kinds` kinds of unit wants to be, `inside` points wide
/// (nothing selected: none).
pub(super) fn card_height(kinds: usize, inside: f32) -> f32 {
    match kinds {
        0 => 0.0,
        1 => CARD,
        _ => crate::hud::card::height(kinds, inside).max(CARD),
    }
}

/// What the forces' plate would hold, `inside` points wide inside: the control groups (rows of
/// their slots, as many as they wrap onto), the selection's card (of `kinds` kinds of unit), `groups`
/// of units.
pub(super) fn forces_want(game: &Game, groups: usize, kinds: usize, inside: f32) -> Want {
    let set = if shows_groups(game) { game.groups.iter().filter(|g| !g.is_empty()).count() } else { 0 };
    let bar = slots_height(set, inside);
    let selection = if kinds > 0 { card_height(kinds, inside) + AROUND } else { 0.0 };
    let round = CAPTION + 4.0 + bar;
    Want::new(Plate::Forces, round + forces_least(groups, kinds, inside), round + selection + groups.max(1) as f32 * 43.0, false)
}

/// The least the plate has room for under its caption, `inside` points wide: a row to each of
/// `groups`, or with a selection (of `kinds` kinds of unit) the least card and the groups under it as
/// low as they go.
fn forces_least(groups: usize, kinds: usize, inside: f32) -> f32 {
    let rows = groups.max(1) as f32 * GROUP;
    if kinds > 0 { rows.max(CARD + AROUND + groups_least(groups.max(1), inside) + PAD) } else { rows }
}

/// The least height that `groups` take in a plate `inside` points wide: a row each, as low as they go;
/// past four of them, where two columns have room for their names, those.
fn groups_least(groups: usize, inside: f32) -> f32 {
    if groups > 4 && inside >= APART { 4.0 * GROUP } else { 2.0 * TRAY + groups as f32 * (FORCE_ROW.1 + 1.0) - 1.0 }
}

/// How many columns `groups` stand in over `room`: one while they fit it (as low as they go in a
/// narrow plate, where two would leave them no room for their names), else two past four of them.
fn group_columns(groups: usize, room: egui::Vec2) -> usize {
    let one = if room.x < APART { groups_least(groups, room.x) } else { groups as f32 * GROUP };
    if groups > 4 && one > room.y { 2 } else { 1 }
}

/// The control groups' slots, `count` of them, wrapped onto rows `inside` points wide: their
/// height and the room under them (none without groups).
fn slots_height(count: usize, inside: f32) -> f32 {
    if count == 0 {
        return 0.0;
    }
    const SPACING: f32 = 4.0;
    let across = (((inside + SPACING) / (SLOT.x + SPACING)).floor() as usize).max(1);
    let rows = count.div_ceil(across) as f32;
    rows * SLOT.y + (rows - 1.0) * SPACING + 6.0
}

/// What the production plate would hold: its rows and the idle line.
pub(super) fn production_want(census: &Census) -> Want {
    let rows = census.factories.len().max(1) as f32;
    // (The plate's padding, the caption's row and the idle lines, and the gaps between them.)
    let round = 2.0 * PAD + 26.0 + 2.0 * FOOTER + 8.0;
    Want::new(Plate::Production, round + rows.min(2.0) * (ROW + 3.0), round + rows * (ROW + 3.0), false)
}

/// What the allies' plate would hold: a card each.
pub(super) fn allies_want(census: &Census) -> Want {
    let cards = census.allies.len().max(1) as f32;
    Want::new(Plate::Allies, CAPTION + ALLY.min(cards * ALLY), CAPTION + cards * (ALLY + 4.0), false)
}

/// Whether the control groups are shown (as the battle's bar of them: not watching).
fn shows_groups(game: &Game) -> bool {
    !game.spectator && game.playback.as_ref().is_none_or(|p| p.resume)
}

impl Hud {
    /// How many kinds of unit the player has selected (none of theirs, or watching: none).
    pub(super) fn companion_kinds(&mut self, ctx: &egui::Context, game: &Game) -> usize {
        let ours = !game.spectator && game.selection.iter().any(|&id| game.sim.unit(id).is_some_and(|u| u.owner == game.local_player));
        if ours { self.selection_now(ctx, game).kinds.len() } else { 0 }
    }

    /// The forces: the control groups (a click selects one, Shift adds it, Ctrl sets it to the
    /// selection), the selection as the deck shows it, and the groups of units (a click selects
    /// them).
    pub(super) fn companion_forces(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, forces: &[Force]) {
        let ctx = ui.ctx().clone();
        super::super::companion_watch::heading(ui, "FORCES", game);
        if shows_groups(game) {
            self.group_slots(ui, vfs, game);
        }
        let kinds = self.companion_kinds(&ctx, game);
        if kinds > 0 {
            ui.add_space(2.0);
            let under = AROUND - 2.0;
            // (As tall as it wants to be while the groups under it keep their room: their rows as they
            // are, or where even the least card leaves too little for that, the least they take.)
            let (room, rows) = (ui.available_height() - under, forces.len() as f32 * GROUP);
            let rows = if room - CARD >= rows { rows } else { groups_least(forces.len(), ui.available_width()) };
            let tall = card_height(kinds, ui.available_width()).min(room - rows).max(CARD);
            let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
            // (In a child of its own: the card is painted, and laid out in the plate it would let what
            // follows begin where its last button ends.)
            let mut card = ui.new_child(egui::UiBuilder::new().max_rect(room).id_salt("selection"));
            self.selection_card(&mut card, &ctx, vfs, game, false);
            ui.add_space(under - ui.spacing().item_spacing.y);
        }
        if forces.is_empty() {
            ui.label(RichText::new(t("No units left.")).font(body(12.0)).color(pal().steel_dim));
            return;
        }
        let columns = group_columns(forces.len(), ui.available_size());
        self.force_grid(ui, &ctx, vfs, game, forces, columns, FORCE_ROW.1);
    }

    /// The control groups in slots across the plate (as many rows as they need): each its number,
    /// its commonest unit's picture, its size and health; a click selects it (Shift adds it, a
    /// second click looks at it), Ctrl+click sets it to the selection.
    fn group_slots(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game) {
        let ctx = ui.ctx().clone();
        let groups: Vec<(usize, Vec<UnitId>)> = (1..=10).map(|k| k % 10).map(|g| (g, game.group_units(g))).filter(|(_, units)| !units.is_empty()).collect();
        if groups.is_empty() {
            return;
        }
        let selection: rustc_hash::FxHashSet<UnitId> = game.selection.iter().copied().collect();
        let mut clicked: Option<(usize, bool, bool)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (g, units) in &groups {
                let mut kinds: Vec<(usize, usize)> = Vec::new();
                let (mut health, mut most) = (0.0f32, 0.0f32);
                for &id in units {
                    let Some(u) = game.sim.unit(id) else { continue };
                    match kinds.iter_mut().find(|(k, _)| *k == u.type_id) {
                        Some((_, n)) => *n += 1,
                        None => kinds.push((u.type_id, 1)),
                    }
                    health += u.health.to_f32();
                    most += u.max_health(game.sim.unit_type(u)).to_f32();
                }
                let picture = kinds.iter().max_by_key(|&&(k, n)| (n, std::cmp::Reverse(k))).map(|&(k, _)| k);
                let chosen = units.len() == selection.len() && units.iter().all(|id| selection.contains(id));
                let (rect, response) = ui.allocate_exact_size(SLOT, Sense::click());
                let hot = if response.hovered() { 1.0 } else { 0.0 };
                ui.painter().add(ta_ui::metal::slab(&ctx, rect, ta_ui::metal::Slab::Slot, hot, response.is_pointer_button_down_on()));
                if let Some(pic) = picture.and_then(|k| self.unit_pic(&ctx, vfs, game, k, 26.0)) {
                    let r = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(26.0, 26.0));
                    pic.paint(ui.painter(), r, Color32::WHITE);
                    ui.painter().add(crate::hud::pic_frame(r, false));
                }
                let p = ui.painter();
                p.text(pos2(rect.right() - 5.0, rect.top() + 2.0), Align2::RIGHT_TOP, g.to_string(), display(15.0), if chosen { pal().accent_bright } else { pal().button_text });
                p.text(pos2(rect.right() - 5.0, rect.bottom() - 6.0), Align2::RIGHT_BOTTOM, units.len().to_string(), strong(10.5), pal().text_bright);
                let fraction = if most > 0.0 { (health / most).clamp(0.0, 1.0) } else { 1.0 };
                let bar = Rect::from_min_max(pos2(rect.left() + 4.0, rect.bottom() - 4.0), pos2(rect.right() - 4.0, rect.bottom() - 2.0));
                p.rect_filled(bar, 0.0, Color32::from_black_alpha(160));
                p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * fraction, bar.height())), 0.0, crate::hud_skin::health_color(fraction));
                if chosen {
                    p.rect_stroke(rect.shrink(1.0), 2.0, Stroke::new(1.5, pal().accent_bright), StrokeKind::Inside);
                }
                let tip = tf("{group}. Click to select it (Shift adds it), double-click to look at it; Ctrl+click sets it to the units selected now", &[("group", &crate::chat::group_words(*g, units.len()))]);
                let response = response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    // (Shift as the battle has it too: the keyboard stays the battle window's.)
                    let m = ta_ui::widgets::click_modifiers(&response, egui::PointerButton::Primary);
                    clicked = Some((*g, m.shift || game.shift_held, m.ctrl || m.command));
                    ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Button);
                }
            }
        });
        ui.add_space(2.0);
        match clicked {
            Some((g, _, true)) => game.assign_group(g),
            Some((g, add, false)) => game.recall_group(g, add, false),
            None => {}
        }
    }

    /// The factories, a row for each kind doing one thing (how many of them, what they make and how
    /// far along, when it will be done, STALLED where it goes nowhere; the idle first), scrolling
    /// when they are more than the plate holds; a click on a row selects its factories and looks.
    /// Under them the idle constructors and factories, as the battle counts them (NEXT).
    pub(super) fn companion_production(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, census: &Census) {
        let seam = section(ui, "PRODUCTION");
        let footer = 2.0 * FOOTER + 4.0;
        let width = ui.available_width();
        if census.factories.is_empty() {
            ui.label(RichText::new(t("No factories.")).font(body(12.5)).color(pal().steel_dim));
        } else {
            let room = super::whole_rows(ui.available_height() - footer - 4.0, census.factories.len(), ROW, 3.0);
            let mut chosen: Option<Vec<UnitId>> = None;
            let shown = egui::ScrollArea::vertical().id_salt("companion_production").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                let width = ui.available_width();
                for row in &census.factories {
                    if self.factory_row(ui, vfs, game, row, width) {
                        chosen = Some(row.ids.clone());
                    }
                }
            });
            super::more_below(ui, seam, &shown, ROW + 3.0);
            if let Some(ids) = chosen {
                match ids.as_slice() {
                    [one] => game.select_and_look(*one),
                    _ => {
                        let at = ids.first().and_then(|&id| game.sim.unit(id)).map(|u| Vec3::from_array(u.pos.to_f32()));
                        game.selection = ids;
                        game.focus_request = at;
                    }
                }
            }
        }
        // The idle constructors and factories, at the foot: a click on either selects the next.
        let left = ui.available_height() - footer;
        if left > 0.0 {
            ui.add_space(left);
        }
        ui.spacing_mut().item_spacing.y = 4.0;
        let builders = game.idle_builders().len();
        let factories = game.idle_factories().len();
        if idle_line(ui, &tf("Idle constructors: {count}", &[("count", &builders)]), builders, t("Next idle constructor"), width) {
            game.select_next_idle_builder();
        }
        if idle_line(ui, &tf("Idle factories: {count}", &[("count", &factories)]), factories, t("Next idle factory"), width) {
            game.select_next_idle_factory();
        }
    }

    /// One row of factories (see [`Hud::companion_production`]): their picture; their name and how
    /// many over what they make (how far along, when it will be done, STALLED where it goes
    /// nowhere), its picture at the right; or IDLE, UPGRADING there. True when it was clicked.
    fn factory_row(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &Game, row: &FactoryRow, width: f32) -> bool {
        let ctx = ui.ctx().clone();
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
        if !ui.is_rect_visible(rect) {
            return false;
        }
        let factory = self.unit_pic(&ctx, vfs, game, row.kind, 26.0);
        let making = match row.doing {
            Doing::Making(kind) => self.unit_pic(&ctx, vfs, game, kind, 24.0),
            _ => None,
        };
        let clock = ctx.input(|i| i.time) as f32;
        let eta = row.furthest.and_then(|(id, done, pace)| self.etas.of(id, game.sim.tick, done, pace, clock));
        let p = ui.painter();
        p.rect_filled(rect, 3.0, if response.hovered() { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(60) });
        let tile = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(26.0, 26.0));
        match factory {
            Some(pic) => pic.paint(p, tile, Color32::WHITE),
            None => {
                p.rect_filled(tile, 2.0, pal().inset);
            }
        }
        let left = tile.right() + 8.0;
        let label = crate::chat::unit_label(&game.sim, row.kind);
        let name = if row.ids.len() > 1 { tf("{name} ×{n}", &[("name", &label), ("n", &row.ids.len())]) } else { label.clone() };
        match row.doing {
            Doing::Idle | Doing::Upgrading => {
                // One line: the name, and what it is doing at the right.
                let (word, tone) = if row.doing == Doing::Idle { (t("IDLE"), pal().accent_bright) } else { (t("UPGRADING"), pal().accent) };
                let word = p.layout_no_wrap(word.to_string(), strong(11.5), tone);
                let x = rect.right() - 8.0 - word.size().x;
                p.galley(pos2(x, rect.center().y - word.size().y / 2.0), word, tone);
                let galley = super::one_line(p, name, strong(12.0), pal().text, x - 8.0 - left);
                p.galley(pos2(left, rect.center().y - galley.size().y / 2.0), galley, pal().text);
            }
            Doing::Making(_) => {
                // Its unit's picture at the right; the name over the build's bar and time left.
                let pic = Rect::from_min_size(pos2(rect.right() - 4.0 - 24.0, rect.top() + 3.0), vec2(24.0, 24.0));
                if let Some(making) = making {
                    making.paint(p, pic, Color32::WHITE);
                }
                let right = pic.left() - 8.0;
                let queued = (row.queued > row.ids.len()).then(|| p.layout_no_wrap(format!("×{}", row.queued), strong(11.0), pal().steel));
                let name_right = right - queued.as_ref().map_or(0.0, |q| q.size().x + 6.0);
                let galley = super::one_line(p, name, strong(12.0), pal().text, name_right - left);
                p.galley(pos2(left, rect.top() + 9.0 - galley.size().y / 2.0), galley, pal().text);
                if let Some(q) = queued {
                    p.galley(pos2(right - q.size().x, rect.top() + 9.0 - q.size().y / 2.0), q, pal().steel);
                }
                let (time, tone) = match eta {
                    Some(Eta::Left(seconds, _)) => (crate::hud::eta::clock_text(seconds), pal().text),
                    Some(Eta::Stalled(_)) => (t("STALLED").to_string(), pal().bad),
                    None => (String::new(), pal().steel),
                };
                let time = p.layout_no_wrap(time, strong(10.5), tone);
                let line = rect.bottom() - 8.0;
                p.galley(pos2(right - time.size().x, line - time.size().y / 2.0), time.clone(), tone);
                let bar = Rect::from_min_max(pos2(left, line - 2.0), pos2(right - time.size().x.max(26.0) - 6.0, line + 2.0));
                if bar.width() > 8.0 {
                    p.add(ta_ui::metal::well(bar.expand(1.0), pal().inset));
                    let done = row.furthest.map_or(0.0, |f| f.1);
                    let stalled = matches!(eta, Some(Eta::Stalled(_)));
                    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * done, bar.height())), 1.0, if stalled { pal().bad } else { pal().good });
                }
            }
        }
        let tip = match row.doing {
            Doing::Idle if row.ids.len() > 1 => tf("{n} × {name} with nothing to build. Click to select them", &[("n", &row.ids.len()), ("name", &label)]),
            Doing::Idle => tf("{name} with nothing to build. Click to select it and look at it", &[("name", &label)]),
            Doing::Upgrading => tf("{name}: upgrading. Click to select it and look at it", &[("name", &label)]),
            Doing::Making(kind) => tf("{name}: making {unit}. Click to select it and look at it", &[("name", &label), ("unit", &crate::chat::unit_label(&game.sim, kind))]),
        };
        response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }
}

/// The idle line of a kind (`count` of them): lit, with an arrow, when there are some; true when
/// clicked (the next of them).
fn idle_line(ui: &mut egui::Ui, text: &str, count: usize, tip: &str, width: f32) -> bool {
    let some = count > 0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, FOOTER - 2.0), if some { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(rect, 3.0, if some && response.hovered() { super::lit_brass(Color32::from_rgb(70, 52, 30)) } else { Color32::from_black_alpha(60) });
    if some {
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, pal().accent.gamma_multiply(0.5)), StrokeKind::Inside);
    }
    let colour = if some { pal().accent_bright } else { pal().steel };
    let galley = super::one_line(p, text.to_string(), strong(12.0), colour, rect.width() - 30.0);
    p.galley(pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0), galley, colour);
    if !some {
        return false;
    }
    let tip_at = pos2(rect.right() - 12.0, rect.center().y);
    p.add(egui::Shape::convex_polygon(vec![tip_at + vec2(-6.0, -5.0), tip_at + vec2(2.0, 0.0), tip_at + vec2(-6.0, 5.0)], colour, Stroke::NONE));
    response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Our allies (a team game), a card each as the battle's ally strip has them: their colour and
/// name, UNDER ATTACK with LOOK while they are, their army's worth and income, their Commander's
/// health; SHARE (resources) and GIVE (the selected units).
pub(super) fn allies(ui: &mut egui::Ui, game: &mut Game, census: &Census) {
    let seam = section(ui, "ALLIES");
    let now = game.sim.tick as f32 / 30.0;
    let clock = ui.input(|i| i.time) as f32;
    let width = ui.available_width();
    let mut look = None;
    let mut share: Option<(u8, i64, i64)> = None;
    let mut give = None;
    // (Whole cards: how many more there are stands beside the heading.)
    let room = super::whole_rows(ui.available_height(), census.allies.len(), ALLY, 4.0);
    let shown = egui::ScrollArea::vertical().id_salt("companion_allies").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for ally in &census.allies {
            let Some(player) = game.sim.players.get(ally.player as usize) else { continue };
            let colour = crate::palette::team_color(player.color);
            let attacked = game.attacks.iter().rev().find(|(_, t, who)| *who == Some(ally.player) && now - *t < 8.0).map(|(at, ..)| *at);
            let (rect, _) = ui.allocate_exact_size(vec2(width, ALLY), Sense::hover());
            let pulse = if attacked.is_some() { 0.5 + 0.5 * (clock * 6.0).sin() } else { 0.0 };
            let p = ui.painter();
            p.rect_filled(rect, 3.0, Color32::from_black_alpha(70));
            if attacked.is_some() {
                p.rect_stroke(rect, 3.0, Stroke::new(1.5, pal().bad.gamma_multiply(0.4 + 0.6 * pulse)), StrokeKind::Inside);
                ui.ctx().request_repaint();
            }
            p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(4.0, ALLY - 8.0)), 1.5, colour);
            let left = rect.left() + 12.0;
            // Its name, and UNDER ATTACK with LOOK at the right while it is.
            let top = rect.top() + 12.0;
            let mut name_room = rect.right() - 8.0 - left;
            if let Some(at) = attacked {
                let button = Rect::from_min_size(pos2(rect.right() - 8.0 - 44.0, top - 9.0), vec2(44.0, 18.0));
                if super::look_button(ui, button, ui.id().with(("ally_look", ally.player))) {
                    look = Some(at);
                }
                let p = ui.painter();
                let tag = p.layout_no_wrap(t("UNDER ATTACK").to_string(), strong(10.5), pal().bad);
                let tag_x = button.left() - 8.0 - tag.size().x;
                name_room = tag_x - 8.0 - left;
                p.galley(pos2(tag_x, top - tag.size().y / 2.0), tag, pal().bad);
            }
            let p = ui.painter();
            let name = super::one_line(p, game.player_label(ally.player), strong(13.0), crate::hud::cast::readable(colour), name_room);
            p.galley(pos2(left, top - name.size().y / 2.0), name, Color32::WHITE);
            // Its army and income.
            let worth = if ally.army >= 1000.0 { format!("{:.1}k", ally.army / 1000.0) } else { format!("{:.0}", ally.army) };
            let line = top + 18.0;
            let mut x = left;
            for (text, tone) in [(tf("ARMY {army}", &[("army", &worth)]), pal().steel), (format!("+{:.1}", player.economy.metal_income.to_f32()), pal().metal_bar), (format!("+{:.0}", player.economy.energy_income.to_f32()), pal().energy_bar)] {
                let g = p.layout_no_wrap(text, strong(11.0), tone);
                let w = g.size().x;
                if x + w > rect.right() - 8.0 {
                    break;
                }
                p.galley(pos2(x, line - g.size().y / 2.0), g, tone);
                x += w + 10.0;
            }
            // Its Commander's health.
            let bar_y = line + 15.0;
            match ally.commander {
                Some((health, _)) => {
                    let label = p.layout_no_wrap(tf("COMMANDER {health}%", &[("health", &((health * 100.0).round() as i32))]), strong(10.0), crate::hud_skin::health_color(health));
                    let label_w = label.size().x;
                    p.galley(pos2(left, bar_y - label.size().y / 2.0), label, Color32::WHITE);
                    let bar = Rect::from_min_max(pos2(left + label_w + 8.0, bar_y - 2.0), pos2(rect.right() - 8.0, bar_y + 2.0));
                    if bar.width() > 10.0 {
                        p.rect_filled(bar, 1.0, Color32::from_white_alpha(25));
                        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * health, bar.height())), 1.0, crate::hud_skin::health_color(health));
                    }
                }
                None => {
                    p.text(pos2(left, bar_y), Align2::LEFT_CENTER, t("No Commander"), strong(10.0), pal().steel_dim);
                }
            }
            // SHARE and GIVE.
            let buttons = Rect::from_min_max(pos2(left, bar_y + 9.0), pos2(rect.right() - 8.0, rect.bottom() - 5.0));
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(egui::Layout::left_to_right(egui::Align::Center)));
            row.spacing_mut().item_spacing.x = 6.0;
            row.menu_button(RichText::new(format!("{} ▾", t("SHARE"))).font(strong(11.0)).color(pal().accent_bright), |ui| {
                for (m, e) in [(100, 0), (500, 0), (0, 1000), (0, 5000)] {
                    let label = if m > 0 { tf("{n} metal", &[("n", &m)]) } else { tf("{n} energy", &[("n", &e)]) };
                    if ui.button(label).clicked() {
                        share = Some((ally.player, m, e));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(t("Send them metal or energy"));
            let count = game.selection.len();
            let give_label = if count > 0 { tf("GIVE {n}", &[("n", &count)]) } else { t("GIVE").to_string() };
            let gave = row.add_enabled(count > 0, egui::Button::new(RichText::new(give_label).font(strong(11.0)).color(if count > 0 { pal().accent_bright } else { pal().steel_dim })));
            if gave.on_hover_text(t("Give them the selected units (Commanders stay with you)")).on_disabled_hover_text(t("Select units of yours to give them")).clicked() {
                give = Some(ally.player);
            }
        }
    });
    super::more_below(ui, seam, &shown, ALLY + 4.0);
    if let Some(at) = look {
        game.focus_request = Some(at);
    }
    if let Some((to, m, e)) = share {
        game.share(to, m, e);
    }
    if let Some(to) = give {
        game.give_selection(to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The control groups' slots wrap onto as many rows as the plate's width leaves them, and the
    /// plate is budgeted for all of them (ten groups in the narrowest column take four rows).
    #[test]
    fn the_group_slots_are_budgeted_for_every_row_they_wrap_onto() {
        assert_eq!(slots_height(0, 210.0), 0.0, "no groups, no bar");
        let rows = |count, inside| ((slots_height(count, inside) - 6.0 + 4.0) / (SLOT.y + 4.0)).round() as usize;
        assert_eq!(rows(3, 210.0), 1);
        assert_eq!(rows(10, 210.0), 4, "three across in the narrowest column");
        assert_eq!(rows(10, 300.0), 2, "five across in a wider one");
        assert_eq!(rows(1, 20.0), 1, "however narrow, one a row");
    }

    /// In the least plate the forces ask for with units selected, the groups stand whole under the
    /// least card, in one column in a narrow plate (two would leave out their names); given more
    /// room, each has its row's height.
    #[test]
    fn the_groups_stand_whole_under_the_selections_card() {
        for inside in [205.0, 213.0, 266.0, 340.0] {
            for groups in 1..=6 {
                for kinds in [1, 3, 10, 24] {
                    let room = vec2(inside, forces_least(groups, kinds, inside) - CARD - AROUND - PAD);
                    let columns = group_columns(groups, room);
                    assert_eq!(columns, if groups > 4 && inside >= APART { 2 } else { 1 }, "{groups} in {room:?}");
                    let head = usize::from(columns > 1);
                    let (taken, trays) = crate::hud::deck::force_trays(room, groups, head, columns, FORCE_ROW.1);
                    assert!(taken.y <= room.y + 0.01, "{groups} in {room:?} take {taken:?}");
                    assert_eq!(trays.iter().map(|t| t.1).sum::<usize>(), groups);
                }
                let room = vec2(inside, groups as f32 * GROUP + 4.0);
                let (taken, _) = crate::hud::deck::force_trays(room, groups, 0, group_columns(groups, room), FORCE_ROW.1);
                assert!(group_columns(groups, room) == 1 && taken.y <= room.y && taken.y >= groups as f32 * (GROUP - 1.0), "{groups} in {room:?} take {taken:?}");
            }
        }
    }

    fn row(kind: usize, doing: Doing, furthest: Option<f32>, slot: u32) -> FactoryRow {
        let id = UnitId { slot, generation: 1 };
        FactoryRow { kind, doing, ids: vec![id], queued: 0, furthest: furthest.map(|d| (id, d, 0.1)) }
    }

    /// The idle first, then those upgrading, then the furthest along; alike, by kind.
    #[test]
    fn the_idle_factories_come_first() {
        let mut rows = vec![row(3, Doing::Making(9), Some(0.2), 1), row(5, Doing::Idle, None, 2), row(4, Doing::Making(9), Some(0.8), 3), row(2, Doing::Upgrading, None, 4), row(1, Doing::Idle, None, 5)];
        sort_rows(&mut rows);
        let order: Vec<(usize, Doing)> = rows.iter().map(|r| (r.kind, r.doing)).collect();
        assert_eq!(order, vec![(1, Doing::Idle), (5, Doing::Idle), (2, Doing::Upgrading), (4, Doing::Making(9)), (3, Doing::Making(9))]);
    }
}
