//! The selection's card on the companion screen, beside the forces: who is selected, large. (The battle's own column has it
//! on a screen, `chosen.rs`, and in the bar along the foot, `foot.rs`: they take its queue, its pictures and its switches.)
//!
//! * One kind of unit: its picture, as tall as the card lets it be and never cut, over its gauges
//!   (health, a shield, a stockpile); beside it its name, what it is doing, its rank and what it
//!   carries; then a factory's or a constructor's queue, or what the kind is good for in figures.
//! * Several kinds: how many units, their health together, a picture of each kind with its count
//!   (a click keeps only that kind, Shift+click drops it), as large as they fit, and under them the
//!   switches that narrow the selection down, each with how many it would keep.
//!
//! Nothing on it scrolls: what does not fit is left out whole, the least needed first
//! ([`keep`]); the information page has everything.

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, Galley, Pos2, Rect, RichText, Vec2 as EVec2};
use ta_sim::{Command, UnitId, UnitType};
use ta_ui::i18n::{n, t, td, tf};
use ta_ui::metal::{self, Slab};
use ta_vfs::Vfs;

use super::deck::{SelectionSummary, activity, section_seam};
use super::{Hud, UnitPic, count, counted, hud_skin, pic_button, pic_frame, unit_facts};
use crate::game::{Game, SelectionFilter};
use crate::theme::*;

/// The gauges under the picture: health, then a shield's and a stockpile's, and the gap over each.
const HEALTH: f32 = 15.0;
const SHIELD: f32 = 12.0;
const STOCKPILE: f32 = 14.0;
const GAUGE_GAP: f32 = 4.0;
/// The steel round the picture.
const BEZEL: f32 = 2.0;
/// The queue's pictures, a mixed selection's at the most and the least, and the gap between
/// pictures.
const QUEUED: f32 = 34.0;
const KIND: (f32, f32) = (92.0, 26.0);
pub(super) const PIC_GAP: f32 = 3.0;
/// The line under a mixed selection's pictures that says what they are, where they stand in one row
/// at least so large.
const NAME: f32 = 17.0;
const NAMED: f32 = 44.0;
/// How large those pictures are on the companion screen, where there is the room, and what the
/// switches take under them there: two rows of two.
const EASY: f32 = 38.0;
const UNDER: f32 = 2.0 * CHIP_LEAST + 3.0 * CHIP_GAP;
/// The switches that narrow the selection down: how high one is in a row, how low they go in a column
/// or under a mixed selection's pictures, and the gap between two.
const CHIP: f32 = 22.0;
const CHIP_LEAST: f32 = 17.0;
const CHIP_GAP: f32 = 4.0;
/// A mixed selection's title, its health beside it, over the rest of the card.
const TITLE: f32 = 26.0;

/// How tall the card of `kinds` kinds of unit wants to be on the companion screen, `width` wide: its
/// pictures in one row or two, as large as [`EASY`], over its switches.
pub(super) fn height(kinds: usize, width: f32) -> f32 {
    let rows = if kinds as f32 * (EASY + PIC_GAP) - PIC_GAP <= width { 1 } else { 2 };
    let side = ((width + PIC_GAP) / kinds.div_ceil(rows) as f32 - PIC_GAP).clamp(KIND.1, EASY).floor();
    TITLE + rows as f32 * (side + PIC_GAP) - PIC_GAP + UNDER
}

/// How many pictures at their least stand side by side in `width`.
fn least_across(width: f32) -> usize {
    (((width + PIC_GAP) / (KIND.1 + PIC_GAP)).floor() as usize).max(1)
}

/// How large `count` pictures can be in `room`, [`KIND`]'s least to most, how many stand side by
/// side, and whether their names stand under them: in the number of rows that makes them largest
/// (one row with their names, where `names` are wanted and they are large enough to be named).
fn pictures(count: usize, room: EVec2, names: bool) -> (f32, usize, bool) {
    let mut best = (0.0, 1, false);
    for rows in 1..=count.max(1) {
        let across = count.div_ceil(rows).max(1);
        let side = |tall: f32| ((room.x + PIC_GAP) / across as f32 - PIC_GAP).min((tall + PIC_GAP) / rows as f32 - PIC_GAP).min(KIND.0).floor();
        let under = side(room.y - NAME);
        let (side, named) = if names && rows == 1 && under >= NAMED { (under, true) } else { (side(room.y), false) };
        if side > best.0 {
            best = (side, across, named);
        }
    }
    // (More of them than have room at their least: as many side by side as fit.)
    if best.0 < KIND.1 { (KIND.1, least_across(room.x), false) } else { best }
}

/// Which of the rows, each so needed (0 the most) and so tall, stand in `room`: the least needed
/// go first, of equals the last, until the rest fit.
pub(super) fn keep(rows: &[(u8, f32)], room: f32) -> Vec<bool> {
    let mut kept = vec![true; rows.len()];
    let mut height: f32 = rows.iter().map(|r| r.1).sum();
    while height > room + 0.5 {
        let Some(i) = (0..rows.len()).filter(|&i| kept[i] && rows[i].0 > 0).max_by_key(|&i| (rows[i].0, i)) else { break };
        kept[i] = false;
        height -= rows[i].1;
    }
    kept
}

/// The same type again and again in a queue as one entry: where its run begins, its type and how
/// many.
fn runs(queue: &[usize]) -> Vec<(usize, usize, usize)> {
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (i, &q) in queue.iter().enumerate() {
        match out.last_mut() {
            Some((_, kind, many)) if *kind == q => *many += 1,
            _ => out.push((i, q, 1)),
        }
    }
    out
}

/// What a row of the card's words holds.
enum Piece {
    /// Lettering, embossed when it is the name; more of it on the pointer.
    Words(Arc<Galley>, bool, Option<String>),
    /// The rank's stars, before its words.
    Rank(u8, Arc<Galley>),
    /// What it makes and uses a second: a line a resource, or side by side where they fit.
    Flows(Vec<Arc<Galley>>, String),
    /// The pictures of a queue, under its caption; or of a transport's cargo.
    Queue,
    Cargo,
}

struct Row {
    piece: Piece,
    height: f32,
    need: u8,
}

impl Hud {
    /// The selection's card in `ui`'s room, inside its plate's steel. (No key of the information page's
    /// on it: that opens over the battle.)
    pub(super) fn selection_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game) {
        let summary = self.selection_now(ctx, game);
        match summary.kinds.len() {
            0 => {}
            1 => self.unit_card(ui, ctx, vfs, game, &summary),
            _ => self.group_card(ui, ctx, vfs, game, &summary),
        }
    }

    /// One kind of unit: its picture over its gauges, and beside them what it is and does.
    fn unit_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, of: &SelectionSummary) {
        let Some(u) = game.selection.iter().find_map(|&id| game.sim.unit(id)) else { return };
        let types = game.sim.types.clone();
        let (first, owner, ty) = (u.id, u.owner, types.get(u.type_id));
        let many = of.many;
        let room = ui.max_rect();
        let shield = super::shield::reading(game);
        let stockpile = super::stockpile(&game.sim, u);
        // The picture, as large as the gauges under it and the words beside it let it be.
        let gauges = HEALTH + GAUGE_GAP + if shield.is_some() { SHIELD + GAUGE_GAP } else { 0.0 } + if stockpile.is_some() { STOCKPILE + GAUGE_GAP } else { 0.0 };
        let side = (room.height() - gauges).min(room.width() * 0.42).floor() - 2.0 * BEZEL;
        let picture = Rect::from_min_size(room.min + EVec2::splat(BEZEL), EVec2::splat(side));
        match self.unit_pic_of(ctx, vfs, game, ty.id, side, owner) {
            Some(pic) => pic.paint(ui.painter(), picture, Color32::WHITE),
            None => {
                ui.painter().rect_filled(picture, CornerRadius::ZERO, pal().inset);
            }
        }
        ui.painter().add(hud_skin::bezel(ctx, picture, BEZEL, false));
        if many > 1 {
            count(ui, picture.right_bottom() - EVec2::new(6.0, 3.0), Align2::RIGHT_BOTTOM, many, 24.0);
        }
        // What the kind is good for, on the pointer.
        let facts = unit_facts(&game.sim, ty);
        if !facts.is_empty() {
            ui.interact(picture, ui.id().with("card picture"), egui::Sense::hover()).on_hover_text(facts.join("\n"));
        }
        // The gauges under it, as wide: health, its shield, its stockpile.
        let bars = picture.expand2(EVec2::new(BEZEL, 0.0)).x_range();
        let mut y = picture.bottom() + BEZEL + GAUGE_GAP;
        let mut bar = |height: f32| {
            let r = Rect::from_x_y_ranges(bars, y..=y + height);
            y += height + GAUGE_GAP;
            r
        };
        health_gauge(ui, bar(HEALTH), of, self.card_of.1);
        let mut status = None;
        if let Some(shield) = shield {
            let r = bar(SHIELD);
            let fraction = if shield.most > 0.0 { (shield.health / shield.most).clamp(0.0, 1.0) } else { 0.0 };
            ui.painter().add(hud_skin::gauge(r, fraction, super::shield::COLOUR, 1));
            let words = tf("Shield {now} / {most}", &[("now", &format!("{:.0}", shield.health)), ("most", &format!("{:.0}", shield.most))]);
            gauge_words(ui, r, &words, 10.0);
            status = shield.status;
        }
        if let Some((words, next)) = stockpile {
            let r = bar(STOCKPILE);
            ui.painter().add(hud_skin::gauge(r, next, Color32::from_rgb(200, 120, 60), 4));
            gauge_words(ui, r, &words, 10.5);
        }
        // The words beside it: who it is, and under those its queue or its figures.
        let beside = Rect::from_min_max(Pos2::new(picture.right() + BEZEL + 9.0, room.top()), room.max);
        let queue = self.queue_of(game, ty, first, many, 2);
        let cargo: Vec<usize> = game.sim.unit(first).filter(|_| many == 1).map(|u| u.cargo.iter().filter_map(|&id| game.sim.unit(id)).map(|c| c.type_id).collect()).unwrap_or_default();
        let mut rows = self.who_rows(ui, game, ty, first, of, beside.width(), status);
        if queue.is_some() {
            rows.push(Row { piece: Piece::Queue, height: CAPTION + QUEUED, need: 1 });
        }
        if many == 1 && ty.carries_passengers() && !cargo.is_empty() {
            rows.push(Row { piece: Piece::Cargo, height: QUEUED + 4.0, need: 1 });
        }
        rows.extend(self.flow_row(ui, game, first, of, beside.width()));
        // (Of several, the damaged and the idle a click away, along the foot: side by side, or where a
        // long language's words have no room for that, one over the other.)
        let (across, tall) = if chips_fit(ui.painter(), &narrowing(of), beside.width(), 2) { (2, CHIP) } else { (1, 2.0 * CHIP_LEAST + CHIP_GAP) };
        let foot = if many > 1 { tall + 5.0 } else { 0.0 };
        let words = Rect::from_min_max(beside.min, Pos2::new(beside.right(), beside.bottom() - foot));
        let below = self.rows(ui, ctx, vfs, game, words, rows, &queue, &cargo, first, owner);
        if many > 1 {
            self.narrow_chips(ui, game, of, beside.with_min_y(beside.bottom() - tall), across);
        }
        if queue.is_none() && cargo.is_empty() {
            figures(ui, game, ty, (many == 1).then_some(first), Rect::from_min_max(Pos2::new(words.left(), below), words.max));
        }
    }

    /// The words that say who is selected, top to bottom: the name, what TA calls it, what it is
    /// doing, a weapon short of its price, its duty, why its shield is down, its rank, its cargo.
    #[allow(clippy::too_many_arguments)]
    fn who_rows(&self, ui: &egui::Ui, game: &Game, ty: &UnitType, first: UnitId, of: &SelectionSummary, width: f32, status: Option<(String, Color32)>) -> Vec<Row> {
        let painter = ui.painter();
        let words = |text: String, font: egui::FontId, color: Color32| painter.layout(text, font, color, width);
        let mut rows = Vec::new();
        let mut row = |galley: Arc<Galley>, gap: f32, need: u8, hover: Option<String>| {
            let height = galley.size().y + gap;
            rows.push(Row { piece: Piece::Words(galley, false, hover), height, need });
        };
        let name = crate::chat::unit_label(&game.sim, ty.id);
        let title = if of.many == 1 { name.clone() } else { tf("{name} × {n}", &[("name", &name), ("n", &of.many)]) };
        // (A long name in smaller letters, then on two lines.)
        let size = [16.0, 15.0, 14.0].into_iter().find(|&size| painter.layout_no_wrap(title.clone(), strong(size), Color32::WHITE).size().x <= width - 5.0).unwrap_or(14.0);
        let title = painter.layout(title, strong(size), hud_skin::name_ink(), width - 5.0);
        row(title, 3.0, 0, None);
        // What TA calls it, on one line: the whole of it on the pointer.
        let about = ty.def.description.trim();
        if !about.is_empty() && !about.eq_ignore_ascii_case(ty.def.display_name.trim()) && !td(about).eq_ignore_ascii_case(&name) {
            let mut job = egui::text::LayoutJob::simple(td(about).to_string(), body(11.5), pal().steel, width);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = false;
            job.wrap.overflow_character = Some('…');
            row(painter.layout_job(job), 2.0, 4, Some(td(about).to_string()));
        }
        let u = game.sim.unit(first);
        if of.many == 1 {
            if let Some(u) = u {
                // (That a building with nothing to give it but a stop stands idle is no news.)
                let (text, color) = activity(game, u);
                if ty.locomotion != ta_sim::Locomotion::Static || ty.is_builder || ty.is_factory || text != t("Idle") {
                    row(words(text, strong(12.0), color), 2.0, 0, None);
                }
                // (A shot it cannot store the price of, or one waiting for it: `info::price_lines`.)
                for (text, color) in super::info::price_lines(game, ty, Some(u)) {
                    row(words(text, strong(11.5), color), 1.0, 0, None);
                }
            }
            // A constructor sent to work by itself.
            if let Some(duty) = game.duty_of(first) {
                row(words(tf("ON DUTY · {duty}", &[("duty", &t(crate::game::duty::label(duty)))]), strong(11.5), pal().live), 1.0, 0, None);
            }
        } else if let Some(text) = on_duty(of) {
            row(words(text, strong(11.5), pal().live), 2.0, 0, None);
        }
        if let Some((text, color)) = status {
            row(words(text, strong(11.0), color), 1.0, 0, None);
        }
        if let Some(u) = u.filter(|u| of.many == 1 && u.kills > 0) {
            let title = t([n("Recruit"), n("Veteran"), n("Hardened"), n("Elite")][usize::from(u.rank().min(3))]);
            let line = if u.kills == 1 { tf("{rank}  ·  1 kill", &[("rank", &title)]) } else { tf("{rank}  ·  {n} kills", &[("rank", &title), ("n", &u.kills)]) };
            let galley = painter.layout(line, strong(11.5), pal().accent, width - STARS);
            let height = galley.size().y.max(14.0) + 2.0;
            rows.push(Row { piece: Piece::Rank(u.rank(), galley), height, need: 2 });
        }
        if of.many == 1 && ty.carries_passengers() {
            let aboard = u.map_or(0, |u| u.cargo.len());
            let galley = words(cargo_words(ty, aboard), strong(11.5), pal().accent);
            let height = galley.size().y + 2.0;
            rows.push(Row { piece: Piece::Words(galley, false, None), height, need: 0 });
        }
        if let Some(Row { piece: Piece::Words(_, embossed, _), .. }) = rows.first_mut() {
            *embossed = true;
        }
        rows
    }

    /// What the selection makes and uses a second now (none: nothing), as TA's unit bar gives it: the
    /// metal's line and the energy's, `width` for them.
    fn flow_row(&self, ui: &egui::Ui, game: &Game, first: UnitId, of: &SelectionSummary, width: f32) -> Option<Row> {
        let output = super::figure_rows(&of.flows);
        if output.is_empty() {
            return None;
        }
        let about = if of.many == 1 { t("What it makes and uses a second now") } else { t("What they make and use a second now, all together") };
        // (With what the buildings beside it give it: one building of ours.)
        let beside = game.sim.unit(first).filter(|u| of.many == 1 && game.may_inspect(u.owner) && u.is_complete()).map(|u| super::adjacency::card_lines(game, u)).unwrap_or_default();
        let about = if beside.is_empty() { about.to_string() } else { format!("{about}\n{}", beside.join("\n")) };
        let mut lines: Vec<Arc<Galley>> = output.iter().map(|row| ui.painter().layout_job(super::figure_job(row))).collect();
        if !beside.is_empty() {
            lines.push(ui.painter().layout(beside.join("  ·  "), body(11.5), pal().good, width));
        }
        let height = lay_flows(&lines, width).last().map_or(0.0, |r| r.bottom()) + 4.0;
        Some(Row { piece: Piece::Flows(lines, about), height, need: 3 })
    }

    /// The rows down `room`, those it has no room for left out ([`keep`]); a queue grows into the
    /// room the rest leave. Where the last of them ends.
    #[allow(clippy::too_many_arguments)]
    fn rows(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, room: Rect, rows: Vec<Row>, queue: &Option<Queue>, cargo: &[usize], first: UnitId, owner: u8) -> f32 {
        let kept = keep(&rows.iter().map(|r| (r.need, r.height)).collect::<Vec<_>>(), room.height());
        let used: f32 = rows.iter().zip(&kept).filter(|(_, k)| **k).map(|(r, _)| r.height).sum();
        let mut spare = (room.height() - used).max(0.0);
        let mut y = room.top();
        for (row, _) in rows.into_iter().zip(kept).filter(|(_, k)| *k) {
            let at = Pos2::new(room.left(), y);
            match row.piece {
                Piece::Words(galley, embossed, hover) => {
                    let rect = Rect::from_min_size(at, galley.size());
                    if embossed {
                        metal::embossed(ui.painter(), at, galley, hud_skin::name_ink());
                    } else {
                        ui.painter().galley(at, galley, pal().text);
                    }
                    if let Some(hover) = hover {
                        ui.interact(rect, ui.id().with(("card words", y as i32)), egui::Sense::hover()).on_hover_text(hover);
                    }
                }
                Piece::Rank(rank, galley) => {
                    let middle = y + row.height / 2.0 - 1.0;
                    for i in 0..3u8 {
                        let lit = i < rank;
                        super::deck::star(ui.painter(), Pos2::new(at.x + 6.0 + 13.0 * f32::from(i), middle), 5.5, if lit { pal().accent_bright } else { Color32::from_black_alpha(90) }, if lit { pal().accent_dim } else { pal().steel_dim });
                    }
                    ui.painter().galley(Pos2::new(at.x + STARS, middle - galley.size().y / 2.0), galley, pal().accent);
                }
                Piece::Flows(lines, about) => {
                    let places = lay_flows(&lines, room.width());
                    let end = places.last().map_or(0.0, |r| r.bottom());
                    for (galley, place) in lines.into_iter().zip(places) {
                        ui.painter().galley(at + EVec2::new(0.0, 2.0) + place.min.to_vec2(), galley, pal().text);
                    }
                    ui.interact(Rect::from_min_size(at, EVec2::new(room.width(), end)), ui.id().with("card flows"), egui::Sense::hover()).on_hover_text(about);
                }
                Piece::Queue => {
                    // (A second row of pictures, and a third, where there is the room.)
                    let across = (((room.width() + PIC_GAP) / (QUEUED + PIC_GAP)).floor() as usize).max(1);
                    let wanted = queue.as_ref().map_or(0, Queue::len).div_ceil(across).max(1);
                    let more = ((spare / (QUEUED + PIC_GAP)).floor() as usize).min(wanted - 1);
                    spare -= more as f32 * (QUEUED + PIC_GAP);
                    let height = row.height + more as f32 * (QUEUED + PIC_GAP);
                    if let Some(queue) = queue {
                        self.queue(ui, ctx, vfs, game, queue, Rect::from_min_size(at, EVec2::new(room.width(), height)), first, owner);
                    }
                    y += height;
                    continue;
                }
                Piece::Cargo => self.cargo(ui, ctx, vfs, game, cargo, Rect::from_min_size(at + EVec2::new(0.0, 2.0), EVec2::new(room.width(), QUEUED)), owner),
            }
            y += row.height;
        }
        y
    }

    /// What a transport carries, a picture each along `room`, as large as that is tall.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cargo(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &Game, cargo: &[usize], room: Rect, owner: u8) {
        let side = room.height();
        let across = (((room.width() + PIC_GAP) / (side + PIC_GAP)).floor() as usize).max(1);
        for (i, &kind) in cargo.iter().take(across).enumerate() {
            let slot = Rect::from_min_size(room.min + EVec2::new(i as f32 * (side + PIC_GAP), 0.0), EVec2::splat(side));
            if i + 1 == across && cargo.len() > across {
                // (The rest of them, counted.)
                ui.painter().text(slot.center(), Align2::CENTER_CENTER, format!("+{}", cargo.len() - i), strong(12.0), pal().text);
                break;
            }
            if let Some(pic) = self.unit_pic_of(ctx, vfs, game, kind, side, owner) {
                pic.paint(ui.painter(), slot, Color32::WHITE);
            }
            ui.painter().add(pic_frame(slot, false));
            ui.interact(slot, ui.id().with(("cargo", i)), egui::Sense::hover()).on_hover_text(crate::chat::unit_label(&game.sim, kind));
        }
    }

    /// What the first of the selection has queued: a factory's units, or a constructor's buildings from
    /// `least` of them on, the one it is at among them (none: nothing).
    pub(super) fn queue_of(&self, game: &Game, ty: &UnitType, first: UnitId, many: usize, least: usize) -> Option<Queue> {
        let u = game.sim.unit(first)?;
        if ty.is_factory {
            let queue: Vec<usize> = u.factory_queue.iter().copied().collect();
            if queue.is_empty() {
                return None;
            }
            // (The first order's: of a squad, how far all of it has come.)
            let under_way = game.sim.order_under_way(u).map(|(_, frame, done)| (frame, done.to_f32()));
            return Some(Queue::Units { runs: runs(&queue), making: under_way.or_else(|| u.build.map(|b| (b.target, game.sim.unit(b.target).map_or(0.0, |b| b.build_progress.to_f32())))) });
        }
        if !ty.is_builder || many != 1 {
            return None;
        }
        let later = game.builder_queue(first);
        (later.len() >= least.max(1)).then(|| {
            // (How far the one it is at has come, once its frame stands.)
            let making = u.build.and_then(|b| game.sim.unit(b.target)).filter(|b| !b.is_complete() && later.first().is_some_and(|&(_, kind)| kind == b.type_id)).map(|b| (b.id, b.build_progress.to_f32()));
            Queue::Buildings { later, making }
        })
    }

    /// A queue under its caption in `room` ([`Hud::queued`]).
    #[allow(clippy::too_many_arguments)]
    fn queue(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, queue: &Queue, room: Rect, first: UnitId, owner: u8) {
        section_seam(ui, Rect::from_min_size(room.min, EVec2::new(room.width(), CAPTION - 2.0)), queue.caption());
        self.queued(ui, ctx, vfs, game, queue, room.with_min_y(room.top() + CAPTION), QUEUED, first, owner);
    }

    /// A queue's pictures in `pictures`, each `side` large, in order. A factory's: the unit on the pad first, filling
    /// as it is made, the same unit several times over as one picture with its count; a click builds
    /// it next, a right-click takes one of those off ([`take_out`]). A constructor's buildings: the
    /// one it is at first; a click does one next, a right-click drops it. Someone else's battle
    /// watched: the pictures alone, named.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn queued(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, queue: &Queue, pictures: Rect, side: f32, first: UnitId, owner: u8) {
        let across = (((pictures.width() + PIC_GAP) / (side + PIC_GAP)).floor() as usize).max(1);
        let down = (((pictures.height() + PIC_GAP) / (side + PIC_GAP)).floor() as usize).max(1);
        let shown = across * down;
        let entries: Vec<(usize, usize)> = match queue {
            Queue::Units { runs, .. } => runs.iter().map(|&(_, kind, many)| (kind, many)).collect(),
            Queue::Buildings { later, .. } => later.iter().map(|&(_, kind)| (kind, 1)).collect(),
        };
        let works = !game.spectator;
        let mut act = None;
        for (i, &(kind, many)) in entries.iter().take(shown).enumerate() {
            let slot = Rect::from_min_size(pictures.min + EVec2::new((i % across) as f32, (i / across) as f32) * (side + PIC_GAP), EVec2::splat(side));
            if i + 1 == shown && entries.len() > shown {
                let rest: usize = entries[i..].iter().map(|e| e.1).sum();
                ui.painter().text(slot.center(), Align2::CENTER_CENTER, format!("+{rest}"), strong(12.0), pal().text);
                break;
            }
            let label = crate::chat::unit_label(&game.sim, kind);
            let pic = self.unit_pic_of(ctx, vfs, game, kind, side, owner);
            let resp = picture_at(ui, slot, ("queued", i), pic, &label, works);
            // (The one being made fills from its foot up.)
            let making = match queue {
                Queue::Units { making, .. } | Queue::Buildings { making, .. } => *making,
            };
            if let Some((frame, done)) = making.filter(|_| i == 0) {
                super::deck::filling(ui, slot, egui::Id::new(("queue filling", first)), super::deck::key_of(frame, kind), done);
            }
            if many > 1 {
                count(ui, slot.right_bottom() - EVec2::new(3.0, 1.0), Align2::RIGHT_BOTTOM, many, 14.0);
            }
            if i == 1 && matches!(queue, Queue::Buildings { .. }) {
                self.anchors.queue = Some(slot);
            }
            let tip = if matches!(queue, Queue::Units { .. }) { n("{name}: click to build it next, right-click to remove it") } else { n("{name}: click to build it next, right-click to drop it") };
            let resp = resp.on_hover_text(if works { tf(tip, &[("name", &label)]) } else { label });
            if !works {
                continue;
            }
            if resp.secondary_clicked() {
                act = Some((i, false));
            } else if resp.clicked() && i > 0 {
                act = Some((i, true));
            }
        }
        match (queue, act) {
            (Queue::Units { runs, .. }, Some((i, true))) => {
                let (index, type_id, _) = runs[i];
                game.issue(Command::EditQueue { player: game.local_player, unit: first, index: index as u32, type_id, pos: None, to_front: true });
            }
            (Queue::Units { runs, making }, Some((i, false))) => take_out(game.local_player, first, runs, i, making.is_some()).into_iter().for_each(|c| game.issue(c)),
            (Queue::Buildings { later, .. }, Some((i, next))) => game.edit_builder_queue(first, later[i].0, next),
            (_, None) => {}
        }
    }

    /// Several kinds of unit: how many, their health together, a picture of each kind and the
    /// switches that narrow them down.
    fn group_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, of: &SelectionSummary) {
        let Some(owner) = game.selection.iter().find_map(|&id| game.sim.unit(id)).map(|u| u.owner) else { return };
        let room = ui.max_rect();
        // How many, their health beside it, and what they make and use a second, all told.
        let painter = ui.painter().clone();
        let title = painter.layout_no_wrap(tf("{n} units", &[("n", &of.many)]), strong(16.0), hud_skin::name_ink());
        let named = Rect::from_min_size(room.min, title.size());
        metal::embossed(&painter, room.min + EVec2::new(1.0, -1.0), title, hud_skin::name_ink());
        let middle = room.top() + 9.0;
        let (mut left, mut right) = (named.right() + 14.0, room.right());
        let output = super::figure_rows(&of.flows);
        let mut about = Vec::new();
        for row in output.iter().rev() {
            let galley = painter.layout_job(super::net_job(row));
            if right - left - galley.size().x - 12.0 < GAUGE_LEAST {
                break;
            }
            right -= galley.size().x;
            painter.galley(Pos2::new(right, middle - galley.size().y / 2.0), galley, pal().text);
            right -= 12.0;
        }
        if !output.is_empty() {
            about.push(t("What they make and use a second now, all together").to_string());
            about.extend(output.iter().map(|row| super::figure_job(row).text));
        }
        if let Some(text) = on_duty(of) {
            let galley = painter.layout_no_wrap(text.clone(), strong(11.5), pal().live);
            if right - left - galley.size().x - 12.0 >= GAUGE_LEAST {
                painter.galley(Pos2::new(left, middle - galley.size().y / 2.0), galley.clone(), pal().live);
                left += galley.size().x + 12.0;
            }
            about.insert(0, text);
        }
        health_gauge(ui, Rect::from_min_max(Pos2::new(left, middle - 8.0), Pos2::new(right, middle + 8.0)), of, self.card_of.1);
        about.insert(0, tf("{n} kinds of unit", &[("n", &of.kinds.len())]));
        ui.interact(Rect::from_min_max(room.min, Pos2::new(right, room.top() + TITLE - 4.0)), ui.id().with("card flows"), egui::Sense::hover()).on_hover_text(about.join("\n"));
        // The switches under the pictures, two over two, while every picture still has its room.
        let rest = Rect::from_min_max(Pos2::new(room.left(), room.top() + TITLE), room.max);
        let over = rest.with_max_y(rest.bottom() - UNDER);
        let rows = ((over.height() + PIC_GAP) / (KIND.1 + PIC_GAP)).floor().max(0.0) as usize;
        let holds = rows * least_across(over.width()) >= of.kinds.len();
        self.kinds(ui, ctx, vfs, game, of, if holds { over } else { rest }, true, owner);
        if holds {
            self.narrow_chips(ui, game, of, rest.with_min_y(over.bottom() + 2.0 * CHIP_GAP), 2);
        }
    }

    /// A picture of each kind of the selection's with its count in `room`, its health along the foot once it is worn:
    /// a click keeps only that kind, Shift+click drops it. A row of them alone stands in the middle, with their names
    /// if they are wanted (`names`) and there is the room; kinds past the foot are counted in the last place.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn kinds(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, of: &SelectionSummary, room: Rect, names: bool, owner: u8) {
        let (side, across, named) = pictures(of.kinds.len(), room.size(), names);
        let tall = side + if named { NAME } else { 0.0 };
        let kinds = if across >= of.kinds.len() { room.with_min_y(room.top() + ((room.height() - tall) / 2.0).clamp(0.0, 12.0).floor()) } else { room };
        let places = across * (((kinds.height() + PIC_GAP + 1.0) / (side + PIC_GAP)).floor() as usize).max(1);
        let mut keep: Option<(usize, bool)> = None;
        for (i, &(kind, k)) in of.kinds.iter().take(places).enumerate() {
            let slot = Rect::from_min_size(kinds.min + EVec2::new((i % across) as f32, (i / across) as f32) * (side + PIC_GAP), EVec2::splat(side));
            if i + 1 == places && of.kinds.len() > places {
                ui.painter().text(slot.center(), Align2::CENTER_CENTER, format!("+{}", of.kinds.len() - i), strong(12.0), pal().text);
                break;
            }
            let label = crate::chat::unit_label(&game.sim, kind);
            let pic = self.unit_pic_of(ctx, vfs, game, kind, side, owner);
            let resp = picture_at(ui, slot, ("kind", kind), pic, &label, true).on_hover_text(tf("{name}: click to keep only these, Shift+click to drop them", &[("name", &label)]));
            let whole = of.whole[i];
            let worn = whole < 0.995;
            if worn {
                let foot = Rect::from_min_max(slot.left_bottom() + EVec2::new(3.0, -5.0), slot.right_bottom() - EVec2::new(3.0, 2.5));
                ui.painter().rect_filled(foot, 0.0, Color32::from_black_alpha(190));
                ui.painter().rect_filled(foot.with_max_x(foot.left() + foot.width() * whole), 0.0, hud_skin::health_color(whole));
            }
            count(ui, slot.right_bottom() - EVec2::new(4.0, if worn { 5.0 } else { 2.0 }), Align2::RIGHT_BOTTOM, k, if side < 34.0 { 12.0 } else if side < 60.0 { 16.0 } else { 20.0 });
            if named {
                let mut job = egui::text::LayoutJob::simple(label.clone(), strong(11.0), if resp.hovered() { pal().accent_bright } else { pal().steel }, side);
                (job.wrap.max_rows, job.wrap.break_anywhere) = (1, true);
                let name = ui.painter().layout_job(job);
                ui.painter().galley(Pos2::new(slot.center().x - name.size().x / 2.0, slot.bottom() + 3.0).round(), name, pal().steel);
            }
            if resp.clicked() {
                keep = Some((kind, ta_ui::widgets::click_modifiers(&resp, egui::PointerButton::Primary).shift));
            }
        }
        if let Some((kind, drop)) = keep {
            let sim = &game.sim;
            game.selection.retain(|&id| sim.unit(id).is_some_and(|o| (o.type_id == kind) != drop));
        }
    }

    /// The switches that narrow a selection down ([`narrowing`]) in `room`, `across` of them side by
    /// side: each with how many units it would keep, one that would keep none or all of them dimmed.
    fn narrow_chips(&mut self, ui: &mut egui::Ui, game: &mut Game, of: &SelectionSummary, room: Rect, across: usize) {
        let filters = narrowing(of);
        let part = |all: f32, many: usize| ((all - CHIP_GAP * (many - 1) as f32) / many as f32).floor();
        let size = EVec2::new(part(room.width(), across), part(room.height(), filters.len().div_ceil(across)).min(CHIP + 5.0));
        let column = across == 1;
        // (Lettered in one size: the largest at which every one's words and count fit.)
        let lettering = crate::hud_icons::family_size(ui.painter(), chip_words(ui.painter(), &filters, size.x, column));
        let mut chosen = None;
        for (i, (f, label, tip, many)) in filters.into_iter().enumerate() {
            let rect = Rect::from_min_size(room.min + EVec2::new((i % across) as f32, (i / across) as f32) * (size + EVec2::splat(CHIP_GAP)), size);
            if chip(ui, rect, t(label), many, lettering, many > 0 && many < of.many, column).on_hover_text(t(tip)).clicked() {
                chosen = Some(f);
            }
        }
        if let Some(f) = chosen {
            game.filter_selection(f);
        }
    }
}

/// What is queued: a factory's units, the same again and again as one entry ([`runs`]); or a
/// constructor's buildings (each its order's number and its type). And the frame of the first,
/// once it has one, with how far that has come.
pub(super) enum Queue {
    Units { runs: Vec<(usize, usize, usize)>, making: Option<(UnitId, f32)> },
    Buildings { later: Vec<(usize, usize)>, making: Option<(UnitId, f32)> },
}

/// The commands that take one unit out of `factory`'s queue for a right-click on the picture of its
/// `i`th run: the last of that very run, not the queue's last of the kind, which may stand elsewhere.
/// The one on the pad, alone (`on_pad`: something is being made), goes by TA's own way of taking one
/// off, which stops its build; with more of its kind further on, which would go before it, the whole
/// queue goes that way and the rest of it is asked for again.
fn take_out(player: u8, factory: UnitId, runs: &[(usize, usize, usize)], i: usize, on_pad: bool) -> Vec<Command> {
    let (start, type_id, many) = runs[i];
    let index = start + many - 1;
    if index > 0 || !on_pad {
        return vec![Command::EditQueue { player, unit: factory, index: index as u32, type_id, pos: None, to_front: false }];
    }
    let produce = |type_id: usize, count: i32| Command::Produce { player, factory, type_id, count };
    let later = &runs[1..];
    if later.iter().all(|r| r.1 != type_id) {
        return vec![produce(type_id, -1)];
    }
    // (Its own kind first, while it is at the head: that is what stops the build.)
    let mut kinds: Vec<(usize, i32)> = Vec::new();
    for &(_, kind, many) in runs {
        match kinds.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += many as i32,
            None => kinds.push((kind, many as i32)),
        }
    }
    kinds.into_iter().map(|(kind, n)| produce(kind, -n)).chain(later.iter().map(|&(_, kind, many)| produce(kind, many as i32))).collect()
}

impl Queue {
    /// What it is called.
    fn caption(&self) -> &'static str {
        if matches!(self, Queue::Units { .. }) { n("QUEUE") } else { n("BUILD QUEUE") }
    }

    /// How many pictures it takes.
    fn len(&self) -> usize {
        match self {
            Queue::Units { runs, .. } => runs.len(),
            Queue::Buildings { later, .. } => later.len(),
        }
    }
}

/// The height of a caption over pictures, and the room the rank's stars take.
const CAPTION: f32 = 17.0;
const STARS: f32 = 42.0;

/// Whether how many units a transport of type `ty` takes is for its script to say, by their size: one that loads by its fire
/// orders, or an aircraft whose script picks up all the units round a place (Total Mayhem's Hercules).
pub(super) fn room_by_size(ty: &UnitType) -> bool {
    ty.loads_by_fire_orders || ty.locomotion == ta_sim::Locomotion::Air && ty.script_takes_units_on && ty.transport_slots.is_empty()
}

/// How many units a transport of type `ty` has aboard, and how many it has room for, where that is known.
pub(super) fn cargo_words(ty: &UnitType, aboard: usize) -> String {
    if room_by_size(ty) {
        tf("Cargo: {n}", &[("n", &aboard)])
    } else {
        tf("Cargo: {n} of {room}", &[("n", &aboard), ("room", &ty.transport_capacity)])
    }
}

/// The words of a selection's constructors that work by themselves (none: none do).
pub(super) fn on_duty(of: &SelectionSummary) -> Option<String> {
    let duty = &of.duty;
    if duty.idle > 0 {
        Some(tf("{n} on duty ({idle} idle)", &[("n", &duty.on_duty), ("idle", &duty.idle)]))
    } else if duty.on_duty > 0 {
        Some(tf("{n} on duty", &[("n", &duty.on_duty)]))
    } else {
        None
    }
}

/// Where the lines of what a unit makes and uses stand, `width` for them (from nothing): side by
/// side while they fit, else one under another.
fn lay_flows(lines: &[Arc<Galley>], width: f32) -> Vec<Rect> {
    let (mut x, mut y, mut tall) = (0.0f32, 0.0f32, 0.0f32);
    lines
        .iter()
        .map(|g| {
            let size = g.size();
            if x > 0.0 && x + size.x > width {
                (x, y, tall) = (0.0, y + tall + 1.0, 0.0);
            }
            let r = Rect::from_min_size(Pos2::new(x, y), size);
            x += size.x + 16.0;
            tall = tall.max(size.y);
            r
        })
        .collect()
}

/// The least a mixed selection's health gauge is worth.
const GAUGE_LEAST: f32 = 92.0;

/// What the kind of unit is good for, in as many whole rows as `room` holds.
fn figures(ui: &mut egui::Ui, game: &Game, ty: &UnitType, unit: Option<UnitId>, room: Rect) {
    let row = super::info::FIGURE_ROW;
    let unit = unit.and_then(|id| game.sim.unit(id));
    let figures = super::info::summary_figures(game, ty, unit);
    let width = room.width();
    let mut rows = super::info::figure_rows(ui.painter(), &figures, width);
    let fit = ((room.height() - 2.0) / row).floor().max(0.0) as usize;
    let whole = rows.len() <= fit;
    rows.truncate(fit);
    if rows.is_empty() {
        return;
    }
    let at = Pos2::new(room.left(), room.top() + 2.0);
    super::info::paint_figures(ui, at, width, &figures, &rows);
    // (Its economy under them where there is still room: what it stores, how it makes metal.)
    let economy = super::info::economy_lines(ty);
    if whole && !economy.is_empty() {
        let galley = ui.painter().layout(economy.join("  ·  "), body(11.5), pal().steel, width);
        let y = at.y + rows.len() as f32 * row + 3.0;
        if y + galley.size().y <= room.bottom() + 1.0 {
            ui.painter().galley(Pos2::new(room.left(), y), galley, pal().steel);
        }
    }
}

/// A unit's picture as a button at `rect` (its name in place of one that could not be drawn); not
/// `live`, the picture alone.
fn picture_at(ui: &mut egui::Ui, rect: Rect, salt: impl egui::AsIdSalt, pic: Option<UnitPic>, label: &str, live: bool) -> egui::Response {
    if !live && let Some(pic) = &pic {
        pic.paint(ui.painter(), rect, Color32::WHITE);
        ui.painter().add(pic_frame(rect, false));
        return ui.interact(rect, ui.id().with(salt), egui::Sense::hover());
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(salt), |ui| match pic {
        Some(p) => pic_button(ui, &p, rect.size()),
        None => ui.add_sized(rect.size(), egui::Button::new(RichText::new(label).size(8.0))),
    })
    .inner
}

/// The health of a selection (`whose`: another's another number) together on its gauge, the figures
/// counting rather than jumping, never to more than the most it could have.
fn health_gauge(ui: &egui::Ui, rect: Rect, of: &SelectionSummary, whose: u64) {
    let health = counted(ui.ctx(), egui::Id::new("card health"), whose, of.health).min(of.max_health);
    let fraction = if of.max_health > 0.0 { (health / of.max_health).clamp(0.0, 1.0) } else { 1.0 };
    ui.painter().add(hud_skin::gauge(rect, fraction, hud_skin::health_color(fraction), 1));
    gauge_words(ui, rect, &format!("{health:.0} / {:.0}", of.max_health), 11.5);
}

/// The words on a gauge, outlined so that they read over its fill and its well.
fn gauge_words(ui: &egui::Ui, rect: Rect, words: &str, size: f32) {
    let size = (rect.width() / 118.0 * size).clamp(8.5, size);
    let text = ta_ui::widgets::galley(ui, RichText::new(words).font(strong(size)));
    metal::slab_text(ui.painter(), rect.center(), text, pal().text_bright, false);
}

/// A switch that narrows a selection down: what it keeps, its words, what it says on the pointer, and
/// how many units it would keep.
pub(super) type Narrowing = (SelectionFilter, &'static str, &'static str, usize);

/// The switches that narrow a selection down. For one kind of unit, only those that part it: the
/// damaged and the idle.
pub(super) fn narrowing(of: &SelectionSummary) -> Vec<Narrowing> {
    use SelectionFilter as F;
    let all = [
        (F::Combat, n("COMBAT"), n("Keep only the armed units")),
        (F::Builders, n("BUILDERS"), n("Keep only the constructors")),
        (F::Damaged, n("DAMAGED"), n("Keep only the damaged units")),
        (F::Idle, n("IDLE"), n("Keep only the units with nothing to do")),
    ];
    all.into_iter().filter(|(f, _, _)| of.kinds.len() > 1 || matches!(f, F::Damaged | F::Idle)).map(|(f, label, tip)| (f, label, tip, of.narrowed[f as usize])).collect()
}

/// The words of `filters`' switches, each `wide`, and the room each count leaves them.
fn chip_words(painter: &egui::Painter, filters: &[Narrowing], wide: f32, column: bool) -> Vec<(&'static str, f32)> {
    let figure = |many: usize| painter.layout_no_wrap(many.to_string(), display(14.0), Color32::WHITE).size().x;
    filters.iter().map(|&(_, label, _, many)| (t(label), wide - if column { 22.0 } else { 15.0 } - figure(many))).collect()
}

/// Whether `filters`' switches have room for their words on one line, `across` of them side by side
/// in `width`.
fn chips_fit(painter: &egui::Painter, filters: &[Narrowing], width: f32, across: usize) -> bool {
    let words = chip_words(painter, filters, ((width - CHIP_GAP * (across - 1) as f32) / across as f32).floor(), across == 1);
    let size = crate::hud_icons::family_size(painter, words.clone());
    words.iter().all(|&(text, room)| painter.layout_no_wrap(text.to_string(), strong(size), Color32::WHITE).size().x <= room)
}

/// One of the switches that narrow a selection down, at `rect`, lettered `size` points high, with
/// how many units it would keep (at its right end in a `column` of them); dimmed and not to be clicked
/// unless `live`.
pub(super) fn chip(ui: &mut egui::Ui, rect: Rect, label: &str, many: usize, size: f32, live: bool, column: bool) -> egui::Response {
    let response = ui.interact(rect, ui.id().with(("narrow", label)), if live { egui::Sense::click() } else { egui::Sense::hover() });
    let hot = if live && response.hovered() { 1.0 } else { 0.0 };
    let down = live && response.is_pointer_button_down_on();
    let painter = ui.painter();
    painter.add(if live { metal::slab(ui.ctx(), rect, Slab::Plate, hot, down) } else { metal::slab_off(ui.ctx(), rect, Slab::Plate) });
    let (ink, figure) = if live { (hud_skin::plate_ink(true, hot), pal().accent_bright) } else { (pal().steel_dim, pal().steel_dim) };
    let words = crate::hud_icons::lettering(painter, label, size, rect.width() - 22.0, ink);
    let number = painter.layout_no_wrap(many.to_string(), display(14.0), figure);
    // (In a row the words and the number together in the middle of it.)
    let wide = words.size().x + 5.0 + number.size().x;
    let (left, right) = if column { (rect.left() + 8.0, rect.right() - 8.0) } else { (rect.center().x - wide / 2.0, rect.center().x + wide / 2.0) };
    let middle = rect.center().y;
    let (at, beside) = (Pos2::new(left + words.size().x / 2.0, middle), Pos2::new(right - number.size().x / 2.0, middle));
    metal::slab_text(painter, at, words, ink, false);
    metal::slab_text(painter, beside, number, figure, false);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    if live { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What does not fit is left out whole, the least needed first, of equals the last; what is
    /// needed always stays.
    #[test]
    fn the_card_leaves_out_the_least_needed() {
        let rows = [(0, 20.0), (4, 14.0), (0, 15.0), (2, 16.0), (1, 50.0), (3, 30.0)];
        assert_eq!(keep(&rows, 145.0), [true; 6], "all of it fits");
        assert_eq!(keep(&rows, 140.0), [true, false, true, true, true, true], "the description goes first");
        assert_eq!(keep(&rows, 105.0), [true, false, true, true, true, false], "then what it makes");
        assert_eq!(keep(&rows, 90.0), [true, false, true, false, true, false]);
        assert_eq!(keep(&rows, 10.0), [true, false, true, false, false, false], "never its name, nor what it does");
        assert_eq!(keep(&[(2, 10.0), (2, 10.0), (2, 10.0)], 20.0), [true, true, false], "of equals, the last");
        assert!(keep(&[], 0.0).is_empty());
    }

    /// A transport tells how many it has room for where that is known: not one whose script goes by their size.
    #[test]
    fn a_transport_tells_its_room_where_that_is_known() {
        let yard = crate::game::clicks::tests::Yard::new();
        let ty = |name: &str| yard.sim.types.by_name(name).unwrap().clone();
        assert_eq!(cargo_words(&ty("TRANSPORT"), 1), "Cargo: 1 of 2");
        assert_eq!(cargo_words(&ty("FERRY"), 3), "Cargo: 3");
        let (mut hull, mut lifter) = (ty("TRANSPORT"), ty("AIRTRANSPORT"));
        (hull.script_takes_units_on, lifter.script_takes_units_on) = (true, true);
        assert_eq!((cargo_words(&hull, 0), cargo_words(&lifter, 0)), ("Cargo: 0 of 2".to_string(), "Cargo: 0".to_string()));
        assert_ne!(cargo_words(&ty("AIRTRANSPORT"), 0), "Cargo: 0");
    }

    /// The same unit queued several times over is one picture, its run's first place kept (what a
    /// click moves up), the same unit later on another.
    #[test]
    fn a_queue_counts_the_same_unit_again_and_again() {
        assert_eq!(runs(&[7, 7, 7, 4, 7, 9, 9]), [(0, 7, 3), (3, 4, 1), (4, 7, 1), (5, 9, 2)]);
        assert!(runs(&[]).is_empty());
    }

    /// A right-click in a factory's queue takes out the unit pointed at, not another of its kind that
    /// stands elsewhere in it; the one on the pad is cancelled.
    #[test]
    fn a_right_click_takes_out_the_unit_pointed_at() {
        use ta_formats::tnt::{FEATURE_NONE, TntMap};
        use ta_sim::{Fx, FxVec3, Sim};
        let dir = std::env::temp_dir().join(format!("ta_queue_card_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("units")).unwrap();
        std::fs::create_dir_all(dir.join("download")).unwrap();
        for (name, properties) in [("LAB", "Builder=1;"), ("PEEWEE", "CanMove=1; MaxVelocity=1;"), ("ROCKO", "CanMove=1; MaxVelocity=1;")] {
            std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; MaxDamage=100; BuildTime=1000; WorkerTime=100; {properties} }}")).unwrap();
        }
        std::fs::write(dir.join("download/lab.tdf"), "[MENUENTRY1] { UNITMENU=LAB; UNITNAME=PEEWEE; MENU=1; BUTTON=0; } [MENUENTRY2] { UNITMENU=LAB; UNITNAME=ROCKO; MENU=1; BUTTON=1; }").unwrap();
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&dir, "queue-card-tests").unwrap();
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        std::fs::remove_dir_all(&dir).unwrap();
        let map = TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; 4096], features: vec![FEATURE_NONE; 4096], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players = [ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }];
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &players, 7);
        let (lab, peewee, rocko) = (sim.types.id("LAB").unwrap(), sim.types.id("PEEWEE").unwrap(), sim.types.id("ROCKO").unwrap());
        let factory = sim.spawn_unit(lab, 0, FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
        let queued = |sim: &Sim| sim.unit(factory).unwrap().factory_queue.iter().copied().collect::<Vec<usize>>();
        let mut left = |queue: &[usize], run: usize, on_pad: bool| -> Vec<usize> {
            let produce = |types: &[usize], count: i32| types.iter().map(|&type_id| Command::Produce { player: 0, factory, type_id, count }).collect::<Vec<_>>();
            // (A lab without a script begins nothing: what its queue comes to is what is looked at.)
            sim.step(&produce(&queued(&sim), -1));
            sim.step(&produce(queue, 1));
            assert_eq!(queued(&sim), queue);
            sim.step(&take_out(0, factory, &runs(queue), run, on_pad));
            queued(&sim)
        };
        for on_pad in [false, true] {
            // Two, one, two: the first picture's right-click leaves the last picture's alone.
            assert_eq!(left(&[peewee, peewee, rocko, peewee, peewee], 0, on_pad), [peewee, rocko, peewee, peewee]);
            assert_eq!(left(&[peewee, rocko, peewee], 1, on_pad), [peewee, peewee]);
            assert_eq!(left(&[peewee, rocko, peewee], 2, on_pad), [peewee, rocko]);
            // The first alone, on the pad or not yet: it goes, those after it stay as they stood.
            assert_eq!(left(&[peewee, rocko, peewee], 0, on_pad), [rocko, peewee]);
            assert_eq!(left(&[peewee, rocko, rocko, peewee, rocko], 0, on_pad), [rocko, rocko, peewee, rocko]);
            assert_eq!(left(&[peewee, rocko], 0, on_pad), [rocko]);
        }
        // On the pad and the only one of its kind: TA's own way of taking one off, which stops its build.
        assert!(matches!(take_out(0, factory, &runs(&[peewee, rocko]), 0, true)[..], [Command::Produce { count: -1, .. }]));
        assert!(matches!(take_out(0, factory, &runs(&[peewee, peewee]), 0, true)[..], [Command::EditQueue { index: 1, to_front: false, .. }]), "one queued behind it goes first");
    }

    /// A mixed selection's pictures are as large as fit, all of them shown, in rows as even as they
    /// come, inside their room: the card's, and the chosen units' screen in the battle's column.
    #[test]
    fn a_mixed_selections_pictures_fill_their_room() {
        for room in [EVec2::new(330.0, 117.0), EVec2::new(218.0, 90.0), EVec2::new(169.0, 88.0), EVec2::new(169.0, 63.0)] {
            for count in 2..=24 {
                for names in [false, true] {
                    let (side, across, named) = pictures(count, room, names);
                    let rows = count.div_ceil(across);
                    let what = format!("{count} in {room:?}: {across} of {side}, {rows} rows");
                    assert!((KIND.1..=KIND.0).contains(&side), "{what}");
                    assert!(across as f32 * (side + PIC_GAP) - PIC_GAP <= room.x + 0.01, "{what}");
                    // (Those past the foot, of very many kinds in a low room, are counted in the last place.)
                    assert!(rows as f32 * (side + PIC_GAP) - PIC_GAP <= room.y + 0.01 || side == KIND.1, "{what}");
                    assert!(names || !named, "{what}");
                }
            }
        }
        // A few are large, with their names under them where those are wanted.
        let (side, across, named) = pictures(3, EVec2::new(330.0, 117.0), true);
        assert!(across == 3 && side >= 80.0 && named, "{across} across at {side}");
        // The usual army's ten kinds in the column: five over five.
        let (side, across, _) = pictures(10, EVec2::new(169.0, 88.0), false);
        assert!(across == 5 && side >= 31.0, "{across} across at {side}");
        // More kinds than there is room for stay at their least, inside the room's width.
        let small = EVec2::new(392.0, 99.0);
        let (side, across, _) = pictures(60, small, true);
        assert!(side == KIND.1 && across as f32 * (side + PIC_GAP) - PIC_GAP <= small.x, "{across} of {side}");
    }

    /// The companion screen's card, narrow, has room for every kind of the usual army and the
    /// switches under them, at the height it asks for; its pictures keep their names to themselves
    /// where only a few letters of one would fit.
    #[test]
    fn a_narrow_card_holds_the_pictures_and_the_switches() {
        for width in [210.0, 218.0, 260.0, 330.0] {
            for kinds in 2..=2 * least_across(width) {
                let over = height(kinds, width) - TITLE - UNDER;
                let (side, across, named) = pictures(kinds, EVec2::new(width, over), true);
                let rows = kinds.div_ceil(across) as f32;
                assert!(rows * (side + PIC_GAP) - PIC_GAP <= over + 0.01 && across as f32 * (side + PIC_GAP) - PIC_GAP <= width + 0.01, "{kinds} kinds in {width}: {across} across at {side}");
                assert!(!named || side >= NAMED);
            }
        }
        // (The usual army's ten kinds, five over five at their largest there.)
        assert_eq!(pictures(10, EVec2::new(218.0, height(10, 218.0) - TITLE - UNDER), true), (EASY, 5, false));
    }
}
