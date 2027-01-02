//! TA's unit information (F1): what the selected unit, or the one under the pointer, is and
//! what it can do. Its picture, cost and build time, health, how it moves, what it sees,
//! its weapons and what else it can do, from the game data (mods' units too).

use egui::{Align2, Color32, RichText, Vec2 as EVec2};
use ta_sim::{Fx, Locomotion, UnitType, WeaponType};
use ta_ui::i18n::{n, t, td, tf, upper};
use ta_ui::panel::{self, Exit, Panel};
use ta_vfs::Vfs;

use super::{Clearance, Hud, duration};
use crate::game::Game;
use crate::theme::*;

/// A column of the page, and the gap between two; the least one of two is wide, narrower to stand
/// beside the minimap.
const WIDTH: f32 = 420.0;
const BETWEEN: f32 = 28.0;
const NARROW: f32 = 330.0;
pub(crate) const PICTURE: f32 = 96.0;
/// Space kept over the page (under the interface's top bar) and under it.
const MARGIN: f32 = 14.0;

/// A part of the page (its head, its weapons...), drawn down a column.
type Part<'a> = &'a dyn Fn(&mut egui::Ui);

/// How tall each of `parts` comes out in a column of the page `width` wide (nothing for one with
/// nothing to say): laid out off the screen, unseen.
fn heights(ui: &mut egui::Ui, parts: &[Part], width: f32) -> Vec<f32> {
    let away = egui::Rect::from_min_size(egui::pos2(-20_000.0, -20_000.0), EVec2::new(width, 10_000.0));
    let mut measure = |i: usize, part: Part| {
        let mut unseen = ui.new_child(egui::UiBuilder::new().id_salt(("measured", i, width as u32)).max_rect(away).layout(egui::Layout::top_down(egui::Align::Min)).invisible());
        part(&mut unseen);
        unseen.min_rect().height()
    };
    parts.iter().enumerate().map(|(i, &part)| measure(i, part)).collect()
}

/// How tall parts of these `heights` stand one under another, `gap` between two.
fn stacked(heights: &[f32], gap: f32) -> f32 {
    let shown = heights.iter().filter(|h| **h > 0.0).count();
    heights.iter().sum::<f32>() + gap * shown.saturating_sub(1) as f32
}

/// Where the second of two columns begins among parts of these `heights`, read down one column and
/// then the other, for the taller of the two to be as short as it can.
fn second_column(heights: &[f32], gap: f32) -> usize {
    let taller = |k: usize| stacked(&heights[..k], gap).max(stacked(&heights[k..], gap));
    (1..=heights.len()).min_by(|&a, &b| taller(a).total_cmp(&taller(b))).unwrap_or(heights.len())
}

impl Hud {
    pub(super) fn unit_info_panel(&mut self, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, clear: Clearance) {
        let Some(info) = game.unit_info else { return };
        if info.type_id >= game.sim.types.types.len() {
            game.unit_info = None;
            return;
        }
        // The unit itself while it lives and is in sight; its kind after that.
        let unit = info.unit.and_then(|id| game.sim.unit(id)).filter(|u| u.type_id == info.type_id && game.seen(u) == ta_sim::Seen::Visible);
        let ty = game.sim.types.get(info.type_id);
        let title = upper(td(&ty.def.display_name));
        // (Escape closes it too.)
        let key = game.keys.text_or("help", "Esc");
        let subtitle = match unit.and_then(|u| game.sim.players.get(u.owner as usize).map(|p| (u, p))) {
            Some((u, _)) if u.owner == game.local_player && !game.spectator => tf("YOURS · {key} CLOSES", &[("key", &key)]),
            Some((u, p)) => {
                let who = upper(&game.player_label(u.owner));
                let ally = !game.spectator && game.sim.allied(u.owner, game.local_player);
                let side = upper(td(&p.side));
                if ally { tf("ALLY {player} · {side} · {key} CLOSES", &[("player", &who), ("side", &side), ("key", &key)]) } else { tf("{player} · {side} · {key} CLOSES", &[("player", &who), ("side", &side), ("key", &key)]) }
            }
            None => tf("{key} CLOSES", &[("key", &key)]),
        };
        // (In its owner's colours; a kind of unit in the player's.)
        let owner = unit.map_or(game.hud_player(), |u| u.owner);
        let pic = self.unit_pic_of(ctx, vfs, game, info.type_id, PICTURE, owner);
        // As tall as what it says, in one column or, where that does not fit between the interface's
        // bars, in two; only a page too long for those runs on over the foot bar, and one too long for
        // the screen scrolls. (Its frame and header round its list as laid out last frame, a guess
        // before.)
        let screen = ctx.content_rect();
        let chrome_id = egui::Id::new("unit_info_chrome");
        let chrome = ctx.data(|d| d.get_temp::<EVec2>(chrome_id)).unwrap_or(EVec2::new(56.0, 130.0));
        let top = clear.top + MARGIN;
        let between = screen.height() - top - clear.bottom - MARGIN - chrome.y;
        let most = screen.height() - top - MARGIN - chrome.y;
        // (Two columns where they have room, a little narrower if need be.)
        let free = screen.width() - clear.left;
        let half = ((free - 2.0 * MARGIN - chrome.x - BETWEEN) / 2.0).floor();
        let column = if half >= NARROW { half.min(WIDTH) } else { WIDTH };
        let wide = 2.0 * column + BETWEEN;
        let (facing, whole) = (&*game, screen.width() - clear.left - 2.0 * MARGIN >= wide + chrome.x);
        let parts: [Part; 6] = [
            &|ui| head(ui, facing, ty, unit, pic),
            &|ui| weapons(ui, facing, ty, unit, true),
            &|ui| economy(ui, ty),
            &|ui| abilities(ui, facing, ty, unit),
            &|ui| adjacency(ui, facing, ty, unit),
            &|ui| enhancements(ui, facing, ty, unit),
        ];
        // (How many columns it stood in last frame: what it is laid out in is known once it is drawn.)
        let columns_id = egui::Id::new("unit_info_columns");
        let columns = ctx.data(|d| d.get_temp::<usize>(columns_id)).unwrap_or(1);
        // In the middle of the battlefield, or as far to its right as leaves a transmission its place (whether or not one has
        // come: the page does not move as they come and go), where there is room for both.
        let across = if columns == 2 { wide } else { WIDTH } + chrome.x;
        let beside = clear.left + super::comms::reach(free) + MARGIN;
        let middle = clear.left + ((free - across) / 2.0).max(0.0);
        let left = if beside + across + MARGIN <= screen.width() { middle.max(beside) } else { middle };
        let mut close = false;
        egui::Area::new(egui::Id::new("unit_info")).anchor(Align2::LEFT_TOP, [left.round(), top]).order(egui::Order::Foreground).show(ctx, |ui| {
            let page = Panel::new(&title).subtitle(&subtitle).width(if columns == 2 { wide } else { WIDTH }).exit(Exit::Close);
            let mut list = egui::Rect::NOTHING;
            let response = page.show(ui, |ui| {
                let gap = ui.spacing().item_spacing.y + ta_ui::theme::space::L;
                let one = stacked(&heights(ui, &parts, WIDTH), gap);
                let heights = heights(ui, &parts, column);
                let split = second_column(&heights, gap);
                let two = stacked(&heights[..split], gap).max(stacked(&heights[split..], gap));
                let fits = if one <= between || !whole { 1 } else { 2 };
                if fits != columns {
                    ui.ctx().data_mut(|d| d.insert_temp(columns_id, fits));
                    ui.ctx().request_discard("the unit's page in another number of columns");
                }
                let takes = if columns == 2 { two } else { one } + 4.0;
                let height = takes.min(if takes <= between { between } else { most }).max(120.0);
                // (An area offers only the room it took last frame: ask for the height outright.)
                let area = egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, true]);
                list = ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
                    ui.set_width(ui.available_width());
                    // (Clear of the view's edge, which cut the top line off the picture's frame.)
                    ui.add_space(3.0);
                    if columns == 1 {
                        parts.iter().for_each(|part| part(ui));
                        return;
                    }
                    let gap = ui.spacing().item_spacing.x;
                    ui.spacing_mut().item_spacing.x = BETWEEN;
                    ui.columns(2, |sides| {
                        for (side, parts) in sides.iter_mut().zip([&parts[..split], &parts[split..]]) {
                            side.spacing_mut().item_spacing.x = gap;
                            crate::theme::left_in(side, |side| parts.iter().for_each(|part| part(side)));
                        }
                    });
                    ui.spacing_mut().item_spacing.x = gap;
                })
                .inner_rect;
            });
            if list.is_positive() {
                ctx.data_mut(|d| d.insert_temp(chrome_id, response.rect.size() - list.size()));
            }
            close = response.exit;
        });
        if close {
            game.unit_info = None;
        }
    }
}

/// The room between the picture and what is beside it.
const BESIDE_GAP: f32 = 10.0;
/// The figures sit beside the picture where it leaves them this much room, else under it.
const BESIDE_MIN: f32 = 200.0;
/// A row of the figures, and the health bar.
pub(crate) const FIGURE_ROW: f32 = 19.0;
const BAR: f32 = 18.0;
/// The gap between a figure's two halves of a row, and the least between a caption and its
/// value.
const FIGURE_GAP: f32 = 14.0;
const CAPTION_GAP: f32 = 10.0;

/// The picture, and beside it what the unit is and its key figures: TA's word for it, how it
/// moves, its health (a bar on one in play), what it costs, how long it takes to build and
/// what it sees. The figures are a table of two to a row (a figure too wide for half a row
/// has one of its own), beside the picture where there is room and across the card under it
/// where there is not. The picture's frame stands as tall as what is beside it; what is
/// beside a taller picture is centred on it.
pub(crate) fn head(ui: &mut egui::Ui, game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>, pic: Option<super::UnitPic>) {
    let width = ui.available_width();
    let picture = (width * 0.23).clamp(48.0, PICTURE);
    let column = width - picture - BESIDE_GAP;
    let painter = ui.painter().clone();

    // What it is (where TA's description says more than its name) and how it moves.
    let mut lines = Vec::new();
    let description = ty.def.description.trim();
    if !description.is_empty() && !description.eq_ignore_ascii_case(ty.def.display_name.trim()) {
        lines.push(painter.layout(td(description).to_owned(), body(13.5), pal().text_bright, column));
    }
    lines.push(painter.layout(moves(ty, &game.sim.data.move_classes), body(12.5), pal().text, column));
    // A unit in play: its health as a bar, how far it is built and its rank.
    let bar = unit.map(|u| {
        let max = u.max_health(ty).to_f32();
        let health = u.health.to_f32().max(0.0);
        let mut state = Vec::new();
        if !u.is_complete() {
            state.push(tf("{pct}% built", &[("pct", &format!("{:.0}", (u.build_progress.to_f32() * 100.0).floor()))]));
        }
        match game.sim.self_work_progress(u).filter(|_| game.may_inspect(u.owner)) {
            Some((ta_sim::SelfJob::Upgrade(to), done)) => {
                state.push(tf("Upgrading into {name}: {pct}%", &[("name", &crate::orders::upgrade_name(&game.sim, u.type_id, to)), ("pct", &format!("{:.0}", (done.to_f32() * 100.0).floor()))]));
            }
            Some((ta_sim::SelfJob::Enhance(index), done)) => {
                state.push(tf("Installing {name}: {pct}%", &[("name", &super::enhance::name(ty, index)), ("pct", &format!("{:.0}", (done.to_f32() * 100.0).floor()))]));
            }
            None => {}
        }
        if u.kills > 0 {
            let rank = [n("Recruit"), n("Veteran"), n("Hardened"), n("Elite")][usize::from(u.rank().min(3))];
            state.push(if u.kills == 1 { tf("{rank} · 1 kill", &[("rank", &t(rank))]) } else { tf("{rank} · {n} kills", &[("rank", &t(rank)), ("n", &u.kills)]) });
        }
        let state = (!state.is_empty()).then(|| painter.layout(state.join("  ·  "), body(12.0), pal().text, column));
        ((health / max.max(1.0)).clamp(0.0, 1.0), tf("Health {now} / {max}", &[("now", &figure(health)), ("max", &figure(max))]), state)
    });
    let figures = key_figures(game, ty, unit, unit.is_none());
    let beside = column >= BESIDE_MIN;
    let rows = figure_rows(&painter, &figures, if beside { column } else { width });

    // How tall what stands beside the picture is.
    let mut stack = lines.iter().map(|l| l.size().y).sum::<f32>() + 3.0 * (lines.len() - 1) as f32;
    if let Some((_, _, state)) = &bar {
        stack += 7.0 + BAR + state.as_ref().map_or(0.0, |s| 3.0 + s.size().y);
    }
    if beside {
        stack += 7.0 + rows.len() as f32 * FIGURE_ROW;
    }
    // (A frame a little taller than the picture keeps it whole, the ground round it.)
    let frame = stack.clamp(picture, picture * 1.4);
    let (rect, _) = ui.allocate_exact_size(EVec2::new(width, frame.max(stack)), egui::Sense::hover());
    let plate = egui::Rect::from_min_size(rect.min, EVec2::new(picture, frame));
    let square = egui::Rect::from_center_size(plate.center(), EVec2::splat(picture));
    match pic {
        Some(p) => {
            p.paint_framed(&painter, plate, square, Color32::WHITE);
            painter.rect_stroke(plate.expand(1.0), 0.0, egui::Stroke::new(1.0, pal().line_hi), egui::StrokeKind::Outside);
        }
        None => crate::encyclopaedia::no_picture(&painter, plate, td(&ty.def.display_name)),
    }

    let left = plate.max.x + BESIDE_GAP;
    let mut y = rect.min.y + ((frame - stack) / 2.0).max(0.0);
    for (i, l) in lines.into_iter().enumerate() {
        if i > 0 {
            y += 3.0;
        }
        let height = l.size().y;
        painter.galley(egui::pos2(left, y), l, pal().text);
        y += height;
    }
    if let Some((frac, label, state)) = bar {
        y += 7.0;
        health_bar(&painter, egui::Rect::from_min_size(egui::pos2(left, y), EVec2::new(column, BAR)), frac, label);
        y += BAR;
        if let Some(s) = state {
            y += 3.0;
            let height = s.size().y;
            painter.galley(egui::pos2(left, y), s, pal().text);
            y += height;
        }
    }
    if beside {
        paint_figures(ui, egui::pos2(left, y + 7.0), column, &figures, &rows);
    } else {
        ui.add_space(6.0);
        let (table, _) = ui.allocate_exact_size(EVec2::new(width, rows.len() as f32 * FIGURE_ROW), egui::Sense::hover());
        paint_figures(ui, table.min, width, &figures, &rows);
    }
}

/// How it moves, and how fast (or that it is a building). Whether it goes under the water too, or a
/// ship ashore, is as the simulation moves it (`Domain::of`, `UnitType::goes_ashore`): by its
/// movement class (`classes`), which many mods' units leave their depths to.
fn moves(ty: &UnitType, classes: &[ta_data::MoveClass]) -> String {
    let d = &ty.def;
    let speed = format!("{:.1}", d.max_velocity);
    match ty.locomotion {
        Locomotion::Static => t("A building").to_string(),
        // (TA's categories say which: KBOT walks, TANK drives; the Commander walks. Its
        // movement classes don't: kbots have TANK ones.)
        Locomotion::Ground => {
            let says = |word: &str| d.category.split_whitespace().any(|c| c.eq_ignore_ascii_case(word));
            let deep = super::domain::Domain::of(ty, classes) == super::domain::Domain::Both;
            match (says("KBOT") || d.is_commander, says("TANK"), deep) {
                (true, _, true) => tf("Walks, under water too · speed {speed}", &[("speed", &speed)]),
                (true, _, false) => tf("Walks · speed {speed}", &[("speed", &speed)]),
                (false, true, true) => tf("Drives, under water too · speed {speed}", &[("speed", &speed)]),
                (false, true, false) => tf("Drives · speed {speed}", &[("speed", &speed)]),
                (false, false, true) => tf("Walks or drives, under water too · speed {speed}", &[("speed", &speed)]),
                (false, false, false) => tf("Walks or drives · speed {speed}", &[("speed", &speed)]),
            }
        }
        Locomotion::Hover => tf("Hovers over land and water · speed {speed}", &[("speed", &speed)]),
        Locomotion::Naval if ty.goes_ashore => tf("Sails, and goes ashore · speed {speed}", &[("speed", &speed)]),
        Locomotion::Naval => tf("Sails · speed {speed}", &[("speed", &speed)]),
        Locomotion::Air => tf("Flies · speed {speed}", &[("speed", &speed)]),
    }
}

/// A figure of the head's table: its caption, its value in its colour (and a second one beside it in
/// its own: a cost's metal and energy), and what hovering over it says.
pub(crate) struct KeyFigure {
    caption: &'static str,
    value: String,
    color: Color32,
    also: Option<(String, Color32)>,
    pub hover: Option<String>,
}

impl KeyFigure {
    /// Its caption and its value side by side on one line, `size` points high.
    pub fn on_a_line(&self, painter: &egui::Painter, size: f32) -> std::sync::Arc<egui::Galley> {
        let format = |color: Color32| egui::TextFormat { valign: egui::Align::Center, ..egui::TextFormat::simple(strong(size), color) };
        let mut job = egui::text::LayoutJob::single_section(upper(t(self.caption)), format(pal().steel));
        job.append(&self.value, 5.0, format(self.color));
        if let Some((value, color)) = &self.also {
            job.append(value, 6.0, format(*color));
        }
        job.wrap.max_rows = 1;
        painter.layout_job(job)
    }
}

/// What it costs and how long it takes to build, its health (`health`: a kind of unit's; one
/// in play shows its own as a bar) and how far it sees, by eye, radar and sonar (`unit`: one
/// in play, as its enhancements have it).
fn key_figures(game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>, health: bool) -> Vec<KeyFigure> {
    let d = &ty.def;
    let plain = |caption: &'static str, value: String| KeyFigure { caption, value, color: pal().text_bright, also: None, hover: None };
    let mut out = vec![
        KeyFigure { color: pal().metal_bar, ..plain(n("METAL"), figure(ty.cost_metal.to_f32())) },
        KeyFigure { color: pal().energy_bar, ..plain(n("ENERGY"), figure(ty.cost_energy.to_f32())) },
    ];
    if let Some(builder) = usual_builder(&game.sim, ty) {
        let time = duration((ty.build_work as f64 / builder.work_rate.max(1) as f64 / 30.0) as f32);
        let hover = tf("Build time {time} ({builder})", &[("time", &time), ("builder", &unbroken(td(&builder.def.display_name)))]);
        // (With TA's own figure for it, the work it takes, whoever builds it.)
        out.push(KeyFigure { hover: Some(hover), also: Some((figure(ty.build_time.to_f32()), pal().steel)), ..plain(n("BUILD TIME"), time) });
    }
    if health {
        out.push(plain(n("HEALTH"), figure(ty.max_health.to_f32())));
    }
    let (sight, radar, sonar) = match unit {
        Some(u) => (u.sight(ty).to_f32(), u.radar(ty).to_f32(), u.sonar(ty).to_f32()),
        None => (d.sight_distance as f32, d.radar_distance as f32, d.sonar_distance as f32),
    };
    out.push(plain(n("SIGHT"), figure(sight)));
    if radar > 0.0 {
        out.push(plain(n("RADAR"), figure(radar)));
    }
    if sonar > 0.0 {
        out.push(plain(n("SONAR"), figure(sonar)));
    }
    out
}

/// The figures of a kind of unit at a glance: what it fights with (the damage
/// a second of its ordinary weapons together, their longest range), how fast it goes, how far it
/// sees, how hard it builds; then what it costs, in one figure, and how long it takes to build.
pub(crate) fn summary_figures(game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>) -> Vec<KeyFigure> {
    let plain = |caption: &'static str, value: String| KeyFigure { caption, value, color: pal().text_bright, also: None, hover: None };
    let mut out = Vec::new();
    let (mut dps, mut blow, mut range) = (0.0f32, 0.0f32, 0.0f32);
    for w in unit.map_or(&ty.weapons, |u| u.weapon_slots(ty)).iter().flatten().map(|&w| game.sim.weapon_types.get(w)) {
        // (Nor a range circle drawn with a weapon, TA: Escalation's: it never fires.)
        if w.command_fire || w.def.stockpile || w.paralyzer || w.def.range_ring() {
            continue;
        }
        let damage = w.default_damage.to_f32() * w.burst.max(1) as f32;
        // (One that uses up its unit strikes once.)
        if w.def.dies_on_hit {
            blow = blow.max(damage);
        } else {
            dps += damage * 30.0 / w.reload_ticks.max(1) as f32;
        }
        range = range.max(w.range.to_f32());
    }
    if dps > 0.0 || blow > 0.0 {
        out.push(plain(n("DAMAGE"), if dps > 0.0 { tf("{rate}/s", &[("rate", &figure(dps))]) } else { figure(blow) }));
        out.push(plain(n("RANGE"), figure(range)));
    }
    if ty.locomotion != Locomotion::Static {
        out.push(KeyFigure { hover: Some(moves(ty, &game.sim.data.move_classes)), ..plain(n("SPEED"), format!("{:.1}", ty.def.max_velocity)) });
    }
    if ty.worker_rate > Fx::ZERO && (ty.is_builder || ty.is_factory) {
        let power = unit.map_or(ty.def.worker_time, |u| u.work_rate(ty) as f64 / 65536.0);
        out.push(plain(n("BUILD POWER"), figure(power as f32)));
    }
    // (Its cost and its build time, which the head begins with, after what it can do.)
    let mut rest = key_figures(game, ty, unit, false);
    let known = rest.iter().position(|f| f.caption == "SIGHT").unwrap_or(rest.len());
    let does = rest.split_off(known);
    let place = out.iter().position(|f| f.caption == "BUILD POWER").unwrap_or(out.len());
    out.splice(place..place, does);
    let mut costs = rest.into_iter();
    if let (Some(metal), Some(energy)) = (costs.next(), costs.next()) {
        out.push(KeyFigure { caption: n("COST"), also: Some((energy.value, energy.color)), ..metal });
    }
    // (How long it takes, at a glance: the work it takes is for the page.)
    out.extend(costs.map(|f| KeyFigure { also: None, ..f }));
    out
}

fn figure_caption(painter: &egui::Painter, caption: &str) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        upper(t(caption)),
        egui::TextFormat::simple(strong(10.5), pal().steel_dim),
    );
    job.wrap.max_rows = 1;
    painter.layout_job(job)
}

fn figure_value(painter: &egui::Painter, f: &KeyFigure) -> std::sync::Arc<egui::Galley> {
    let format = |color: Color32| egui::TextFormat::simple(strong(13.5), color);
    let mut job = egui::text::LayoutJob::single_section(f.value.clone(), format(f.color));
    if let Some((value, color)) = &f.also {
        job.append(value, 12.0, format(*color));
    }
    painter.layout_job(job)
}

/// The figures (by index) in rows `width` across: two to a row, a figure whose caption and
/// value are too wide for half a row on one of its own, and the next that is not beside the one
/// before it.
pub(crate) fn figure_rows(painter: &egui::Painter, figures: &[KeyFigure], width: f32) -> Vec<Vec<usize>> {
    let half = (width - FIGURE_GAP) / 2.0;
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut open: Option<usize> = None;
    for (i, f) in figures.iter().enumerate() {
        let wide = f.also.is_some() || figure_caption(painter, f.caption).size().x + CAPTION_GAP + figure_value(painter, f).size().x > half;
        match open.take() {
            Some(row) if !wide => rows[row].push(i),
            was => {
                open = if wide { was } else { Some(rows.len()) };
                rows.push(vec![i]);
            }
        }
    }
    rows
}

/// The figures' table from `top_left`, `width` across: each caption at its cell's left, its
/// value at the right, the capitals of both on one line, a faint rule between the rows.
pub(crate) fn paint_figures(ui: &egui::Ui, top_left: egui::Pos2, width: f32, figures: &[KeyFigure], rows: &[Vec<usize>]) {
    let painter = ui.painter();
    let half = (width - FIGURE_GAP) / 2.0;
    // (The middle of the capitals, by an H of each size and not by a word's own first letter: an S
    // reaches past the line, the mark on an É further, and of two captions in a row the one stood
    // up to a point lower than the other.)
    let capitals = |size: f32| {
        let (top, foot) = ta_ui::metal::cap_band(&painter.layout_no_wrap("H".to_string(), strong(size), Color32::WHITE));
        (top + foot) / 2.0
    };
    let (caption_middle, value_middle) = (capitals(10.5), capitals(13.5));
    for (r, row) in rows.iter().enumerate() {
        let y = top_left.y + r as f32 * FIGURE_ROW;
        if r > 0 {
            painter.hline(top_left.x..=top_left.x + width, y.round() + 0.5, egui::Stroke::new(1.0, pal().line.gamma_multiply(0.7)));
        }
        for (k, &i) in row.iter().enumerate() {
            let f = &figures[i];
            let x = top_left.x + k as f32 * (half + FIGURE_GAP);
            let caption = figure_caption(painter, f.caption);
            let value = figure_value(painter, f);
            // (A figure alone in its row keeps to the left half where it fits there.)
            let wide = row.len() == 1 && (f.also.is_some() || caption.size().x + CAPTION_GAP + value.size().x > half);
            let cell = egui::Rect::from_min_size(egui::pos2(x, y), EVec2::new(if wide { width } else { half }, FIGURE_ROW));
            // (Both lines of lettering centred on their capitals, in the middle of the row.)
            let middle = cell.center().y + 0.5;
            painter.galley(egui::pos2(cell.min.x, (middle - caption_middle).round()), caption, pal().steel_dim);
            painter.galley(egui::pos2(cell.max.x - value.size().x, (middle - value_middle).round()), value, f.color);
            if let Some(hover) = &f.hover {
                ui.interact(cell, ui.id().with(("key_figure", i)), egui::Sense::hover()).on_hover_text(hover);
            }
        }
    }
}

/// The weapons of a kind of unit, what it makes and what else it can do: for the encyclopaedia,
/// where it is nobody's (no storage its shots' price could be past).
pub(crate) fn facts(ui: &mut egui::Ui, game: &Game, ty: &UnitType) {
    weapons(ui, game, ty, None, false);
    economy(ui, ty);
    abilities(ui, game, ty, None);
}

/// Its weapons (`unit`: one in play, as its enhancements have it); `owned`: with what keeps them
/// from firing for their price ([`price_lines`]).
fn weapons(ui: &mut egui::Ui, game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>, owned: bool) {
    // (Weapons that read the same, in several of its slots, once, with how many it carries.)
    let mut weapons: Vec<(WeaponBlock, usize)> = Vec::new();
    for &id in unit.map_or(&ty.weapons, |u| u.weapon_slots(ty)).iter().flatten() {
        // (Not a range circle drawn with a weapon, TA: Escalation's: it never fires.)
        if game.sim.weapon_types.get(id).def.range_ring() {
            continue;
        }
        let block = WeaponBlock::of(game.sim.weapon_types.get(id), &|unit| crate::chat::unit_label(&game.sim, unit));
        match weapons.iter_mut().find(|(seen, _)| *seen == block) {
            Some((_, count)) => *count += 1,
            None => weapons.push((block, 1)),
        }
    }
    if !weapons.is_empty() {
        panel::section(ui, n("WEAPONS"));
        // (First, a shot its owner cannot store the price of, or one waiting for it.)
        for (text, color) in if owned { price_lines(game, ty, unit) } else { Vec::new() } {
            ui.add(egui::Label::new(RichText::new(text).font(strong(12.0)).color(color)).wrap());
        }
        for (block, count) in weapons {
            block.show(ui, count);
        }
    }
}

fn economy(ui: &mut egui::Ui, ty: &UnitType) {
    let economy = economy_lines(ty);
    if !economy.is_empty() {
        panel::section(ui, n("ECONOMY"));
        for e in economy {
            line(ui, &e);
        }
    }
}

/// What else it can do.
fn abilities(ui: &mut egui::Ui, game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>) {
    let whole = |v: f64| format!("{v:.0}");
    let d = &ty.def;
    let mut can = Vec::new();
    let power = unit.map_or(d.worker_time, |u| u.work_rate(ty) as f64 / 65536.0);
    if ty.worker_rate > Fx::ZERO && (ty.is_builder || ty.is_factory) {
        let what = if ty.is_factory { tf("Builds units: build power {n}", &[("n", &whole(power))]) } else { tf("Builds: build power {n}, reach {range}", &[("n", &whole(power)), ("range", &whole(d.build_distance))]) };
        can.push(what);
    }
    if d.can_reclaim && ty.is_builder && !ty.is_factory {
        can.push(t("Repairs and reclaims").to_string());
    }
    if d.can_capture {
        can.push(t("Captures enemy units").to_string());
    }
    if d.can_resurrect && ty.raises.is_none() {
        can.push(t("Raises wrecks as units").to_string());
    }
    if super::card::room_by_size(ty) {
        can.push(t("Carries units: how many depends on their size").to_string());
    } else if ty.transport_capacity == 1 {
        can.push(t("Carries 1 unit").to_string());
    } else if ty.transport_capacity > 1 {
        can.push(tf("Carries {n} units", &[("n", &ty.transport_capacity)]));
    }
    let cloak = match unit {
        Some(u) => u.cloak_costs(ty).map(|(still, moving, _)| (still.to_f64(), moving.to_f64())),
        None => (d.cloak_cost > 0.0).then_some((d.cloak_cost, d.cloak_cost_moving)),
    };
    if let Some((still, moving)) = cloak {
        can.push(if moving > still {
            tf("Cloaks for {rate} energy a second, {moving} on the move", &[("rate", &whole(still)), ("moving", &whole(moving))])
        } else {
            tf("Cloaks for {rate} energy a second", &[("rate", &whole(still))])
        });
    }
    if d.radar_jam > 0.0 {
        can.push(tf("Jams radar {range}", &[("range", &whole(d.radar_jam))]));
    }
    if d.sonar_jam > 0.0 {
        can.push(tf("Jams sonar {range}", &[("range", &whole(d.sonar_jam))]));
    }
    if unit.map_or(d.stealth, |u| u.stealthy(ty)) {
        can.push(t("Stealthy: not on radar").to_string());
    }
    // TA Reborn's abilities: stealth fields, remote viewing, an aura, a weapon toggle (`abilities`;
    // a unit's with its enhancements', its jamming told above from its file).
    can.extend(super::abilities::lines(unit.map_or(&ty.abilities, |u| u.abilities(ty)), false));
    can.extend(super::abilities::toggle_line(ty));
    // (Logistics: a transport's slots, a teleport, `logistics`.)
    can.extend(super::logistics::lines(&game.sim, ty, unit));
    can.extend(super::logistics::fate_lines(&game.sim, ty, unit.filter(|u| game.may_inspect(u.owner))));
    can.extend(super::squads::lines(ty));
    if d.on_offable {
        can.push(t("Switches on and off").to_string());
    }
    if let Some(to) = ty.upgrades_to {
        let kind = game.sim.types.get(to);
        can.push(tf(
            "Upgrades in place into {name}: metal {metal}, energy {energy}",
            &[("name", &crate::orders::upgrade_name(&game.sim, ty.id, to)), ("metal", &whole(kind.cost_metal.to_f64())), ("energy", &whole(kind.cost_energy.to_f64()))],
        ));
    }
    if d.is_airbase {
        can.push(t("Repairs aircraft that land on it").to_string());
    }
    if d.immune_to_paralyzer {
        can.push(t("Cannot be paralysed").to_string());
    }
    if d.kamikaze {
        can.push(t("Blows itself up near enemies").to_string());
    }
    if !can.is_empty() {
        panel::section(ui, n("ABILITIES"));
        for c in can {
            line(ui, &c);
        }
    }
}

/// Its adjacency (Supreme Commander's: `[ADJACENCY]`, `AdjacencySize`): its size class, what it
/// gives the buildings beside it, and, one in play of ours, what those give it now and how many it
/// helps.
pub(crate) fn adjacency(ui: &mut egui::Ui, game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>) {
    // Its size class, then what the buildings beside it give it and how many it helps, then
    // what it gives.
    let mut lines = super::adjacency::type_lines(ty);
    if let Some(u) = unit.filter(|u| game.may_inspect(u.owner) && u.is_complete()) {
        let at = usize::from(ty.adjacency_size > 0);
        lines.splice(at..at, super::adjacency::card_lines(game, u));
    }
    if lines.is_empty() {
        return;
    }
    panel::section(ui, n("ADJACENCY"));
    for l in lines {
        line(ui, &l);
    }
}

/// Its enhancements (`[ENHANCEMENTS]`): each with its slot, price, what it needs first and
/// what it does; those `unit` has installed marked, and the one it is installing.
pub(crate) fn enhancements(ui: &mut egui::Ui, game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>) {
    if ty.enhancements.is_empty() {
        return;
    }
    panel::section(ui, n("ENHANCEMENTS"));
    let whole = |v: Fx| format!("{:.0}", v.to_f32());
    let installing = unit.and_then(|u| game.sim.self_work_progress(u)).and_then(|(job, done)| match job {
        ta_sim::SelfJob::Enhance(i) => Some((i, done)),
        ta_sim::SelfJob::Upgrade(_) => None,
    });
    for (k, e) in ty.enhancements.iter().enumerate() {
        let index = k as u16;
        let name = super::enhance::name(ty, index);
        let on = unit.is_some_and(|u| u.enhancements.contains(&index));
        let title = match installing {
            _ if on => tf("{name} · installed", &[("name", &name)]),
            Some((i, done)) if i == index => tf("{name} · installing, {pct}%", &[("name", &name), ("pct", &format!("{:.0}", (done.to_f32() * 100.0).floor()))]),
            _ => name,
        };
        ui.label(RichText::new(title).font(strong(13.0)).color(if on { pal().good } else { pal().text_bright }));
        let mut costs = tf("Slot {slot} · metal {metal} · energy {energy}", &[("slot", &super::enhance::slot_name(ty, index)), ("metal", &whole(e.cost_metal)), ("energy", &whole(e.cost_energy))]);
        if let Some(p) = e.prerequisite {
            costs = tf("{costs} · needs {name}", &[("costs", &costs), ("name", &super::enhance::name(ty, p))]);
        }
        line(ui, &costs);
        for effect in super::enhance::effects(game, ty, index) {
            line(ui, &effect);
        }
        ui.add_space(4.0);
    }
}

/// What keeps a unit's weapons from firing for their price, a line each and the colour to say it
/// in (the F1 page, the chosen unit's tips). A shot priced in energy or metal (`energypershot`,
/// `metalpershot`) is paid whole from storage as it goes, as in TA: a weapon whose shot costs more
/// than its owner can store never fires (TA: Escalation's Olympus, 750,000 energy a shot, stores
/// none itself), and one with a target, loaded, waits while the store is short. For a unit whose
/// owner the player may look into (a kind of unit: the storage of the player the interface
/// follows); never for missiles kept in stock, paid for as they are built.
pub(crate) fn price_lines(game: &Game, ty: &UnitType, unit: Option<&ta_sim::Unit>) -> Vec<(String, Color32)> {
    if unit.is_some_and(|u| !game.may_inspect(u.owner)) {
        return Vec::new();
    }
    let owner = unit.map_or(game.hud_player(), |u| u.owner);
    let yours = owner == game.local_player && !game.spectator;
    price_warnings(&game.sim, ty, unit, owner, yours).into_iter().map(|(text, never)| (text, if never { pal().bad } else { crate::theme::caution() })).collect()
}

/// [`price_lines`]' words for weapons of `ty` (`unit`'s, one in play) whose shots are paid for by
/// `owner` (`yours`: the player's own), each with whether the weapon can never fire (its price
/// past the storage) rather than waits.
fn price_warnings(sim: &ta_sim::Sim, ty: &UnitType, unit: Option<&ta_sim::Unit>, owner: u8, yours: bool) -> Vec<(String, bool)> {
    let Some(player) = sim.players.get(owner as usize) else { return Vec::new() };
    let e = &player.economy;
    let mut lines: Vec<(String, bool)> = Vec::new();
    for (slot, id) in unit.map_or(&ty.weapons, |u| u.weapon_slots(ty)).iter().enumerate() {
        let Some(id) = *id else { continue };
        let w = sim.weapon_types.get(id);
        if w.def.stockpile || w.def.range_ring() {
            continue;
        }
        let energy = unit.map_or(w.energy_per_shot, |u| sim.shot_energy(u.id, w));
        let metal = w.metal_per_shot;
        // (Its figures whole where the line wraps: egui breaks lines at the narrow space between
        // a figure's threes, never at a no-break space.)
        let whole = |v: Fx| figure(v.to_f32()).replace('\u{202f}', "\u{a0}");
        let say = |text: &str, need: Fx, have: Fx| tf(text, &[("need", &whole(need)), ("have", &whole(have))]);
        // (Something to fire at and loaded: only its price holds it.)
        let waiting = unit.is_some_and(|u| u.weapons[slot].target.is_some() && u.weapons[slot].ready());
        let line = if energy > e.energy_capacity {
            let text = if yours { n("Each shot needs {need} energy in storage; you can store {have}") } else { n("Each shot needs {need} energy in storage; its player can store {have}") };
            Some((say(text, energy, e.energy_capacity), true))
        } else if metal > e.metal_capacity {
            let text = if yours { n("Each shot needs {need} metal in storage; you can store {have}") } else { n("Each shot needs {need} metal in storage; its player can store {have}") };
            Some((say(text, metal, e.metal_capacity), true))
        } else if waiting && e.energy < energy {
            Some((say(n("Waiting for energy to fire: {have} of {need}"), energy, e.energy), false))
        } else if waiting && e.metal < metal {
            Some((say(n("Waiting for metal to fire: {have} of {need}"), metal, e.metal), false))
        } else {
            None
        };
        if let Some(line) = line.filter(|l| !lines.contains(l)) {
            lines.push(line);
        }
    }
    lines
}

/// The energy a second a unit of `ty` makes less what it uses, by its definition (solar plants "use"
/// negative energy; many units make what they use): without a use that never counts
/// (`UnitType::uses_energy`).
pub(crate) fn net_energy(ty: &UnitType) -> f64 {
    ty.def.energy_make - if ty.uses_energy() { ty.def.energy_use } else { 0.0 }
}

/// What it makes, uses and stores, a line each.
pub(crate) fn economy_lines(ty: &UnitType) -> Vec<String> {
    let d = &ty.def;
    let mut economy = Vec::new();
    let energy = net_energy(ty);
    let rate = |v: f64| if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") };
    if energy >= 0.05 {
        economy.push(tf("Makes {rate} energy a second", &[("rate", &rate(energy))]));
    }
    if d.wind_generator > 0.0 {
        economy.push(t("Energy from the wind").to_string());
    }
    if d.tidal_generator > 0.0 {
        economy.push(t("Energy from the tide").to_string());
    }
    let metal = d.metal_make + d.makes_metal;
    if metal >= 0.05 {
        economy.push(tf("Makes {rate} metal a second", &[("rate", &rate(metal))]));
    }
    if d.extracts_metal > 0.0 {
        economy.push(t("Extracts metal from the ground under it").to_string());
    }
    if energy <= -0.05 {
        economy.push(tf("Uses {rate} energy a second", &[("rate", &rate(-energy))]));
    }
    if d.metal_storage > 0.0 {
        economy.push(tf("Stores {n} metal", &[("n", &figure(d.metal_storage as f32))]));
    }
    if d.energy_storage > 0.0 {
        economy.push(tf("Stores {n} energy", &[("n", &figure(d.energy_storage as f32))]));
    }
    economy
}

/// What a weapon's block says: its name, its damage, range and pace, the damage it does a
/// second (none for weapons fired on command or stockpiled; neither for one that uses up its unit,
/// which strikes once), and what is special about it.
#[derive(PartialEq)]
struct WeaponBlock {
    name: String,
    figures: Vec<String>,
    per_second: Option<f32>,
    special: Vec<String>,
}

impl WeaponBlock {
    /// `name`: what a type of unit is called.
    fn of(w: &WeaponType, name: &dyn Fn(usize) -> String) -> WeaponBlock {
        let called = name;
        let name = crate::perspective::weapon_name(w);
        let shots = w.burst.max(1);
        let damage = w.default_damage.to_f32();
        let every = w.reload_ticks.max(1) as f32 / 30.0;
        let damage_text = if shots > 1 { tf("Damage {d} x{n}", &[("d", &figure(damage)), ("n", &shots)]) } else { tf("Damage {d}", &[("d", &figure(damage))]) };
        let range = if w.def.interceptor {
            tf("Missile defence {range}", &[("range", &figure(w.interceptor_coverage().to_f32()))])
        } else {
            tf("Range {range}", &[("range", &figure(w.range.to_f32()))])
        };
        let once = w.def.dies_on_hit;
        let mut figures = vec![damage_text, range];
        if !once {
            figures.push(tf("Every {secs} s", &[("secs", &format!("{every:.1}"))]));
        }
        let per_second = (!w.command_fire && !w.def.stockpile && !w.paralyzer && !once).then(|| damage * shots as f32 / every);
        let mut special = Vec::new();
        if w.paralyzer {
            special.push(t("Paralyses instead of harming"));
        }
        if w.command_fire {
            special.push(t("Fires only on command"));
        }
        if w.def.stockpile {
            special.push(t("Builds up missiles to fire"));
        }
        if w.def.interceptor {
            special.push(t("Shoots down missiles"));
        }
        if w.to_air {
            special.push(t("Aircraft only"));
        }
        if w.water {
            special.push(t("Under water"));
        }
        if w.aoe_radius > Fx::from_int(24) {
            special.push(t("Splash damage"));
        }
        let mut special: Vec<String> = special.into_iter().map(str::to_string).collect();
        if w.energy_per_shot > Fx::ZERO {
            let text = if w.def.stockpile { n("{n} energy per missile") } else { n("{n} energy a shot") };
            special.push(tf(text, &[("n", &format!("{:.0}", w.energy_per_shot.to_f32()))]));
        }
        if w.metal_per_shot > Fx::ZERO {
            let text = if w.def.stockpile { n("{n} metal per missile") } else { n("{n} metal a shot") };
            special.push(tf(text, &[("n", &format!("{:.0}", w.metal_per_shot.to_f32()))]));
        }
        // (TA Reborn's: its minimum range, its stun, what it takes over, that it uses its unit up.)
        special.extend(super::abilities::weapon_lines(w, called));
        WeaponBlock { name, figures, per_second, special }
    }

    /// The block, for `count` of the weapon: its name with their number, the damage a second
    /// of them all (after the other figures where the line has room, else under them).
    fn show(&self, ui: &mut egui::Ui, count: usize) {
        let name = if count > 1 { tf("{name} x{n}", &[("name", &self.name), ("n", &count)]) } else { self.name.clone() };
        ui.label(RichText::new(name).font(strong(12.0)).color(pal().text_bright));
        let figures = stats(&self.figures);
        match self.per_second {
            Some(rate) => {
                let rate = tf("{dps} damage a second", &[("dps", &figure(rate * count as f32))]);
                let whole = stats(&[figures.clone(), rate.clone()]);
                if ta_ui::widgets::galley(ui, RichText::new(&whole).font(body(12.5))).size().x <= ui.available_width() {
                    line(ui, &whole);
                } else {
                    line(ui, &figures);
                    line(ui, &rate);
                }
            }
            None => line(ui, &figures),
        }
        if !self.special.is_empty() {
            ui.label(RichText::new(self.special.join("  ·  ")).font(body(11.5)).color(pal().steel));
        }
        ui.add_space(3.0);
    }
}

/// Figures in a line that wraps between them, never inside one: each one's spaces don't
/// break, nor the one before the dot after it.
fn stats(parts: &[String]) -> String {
    parts.iter().map(|p| p.replace(' ', "\u{a0}")).collect::<Vec<_>>().join("\u{a0}\u{a0}·\u{a0} ")
}

/// A whole number, its digits grouped in threes by narrow spaces from 10 000 up (as SI writes
/// them, the same in every language).
pub(crate) fn figure(v: f32) -> String {
    let digits = format!("{:.0}", v.max(0.0));
    if digits.len() < 5 {
        return digits;
    }
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// A unit's name kept on one line when the text it is in wraps (egui never breaks a line at a
/// no-break space).
pub(crate) fn unbroken(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join("\u{a0}")
}

fn line(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(body(12.5)).color(pal().text)).wrap());
}

/// A unit's health on a gauge over `rect`, its words on it: as on the unit's card.
fn health_bar(p: &egui::Painter, rect: egui::Rect, frac: f32, text: String) {
    p.add(crate::hud_skin::gauge(rect, frac, crate::hud_skin::health_color(frac), 1));
    let label = p.layout_no_wrap(text, strong(11.5), pal().text_bright);
    ta_ui::metal::slab_text(p, rect.center(), label, pal().text_bright, false);
}

/// Who usually builds it, for its build time: a factory, else the Commander, else the first
/// constructor that can.
fn usual_builder<'a>(sim: &'a ta_sim::Sim, ty: &UnitType) -> Option<&'a UnitType> {
    let builders: Vec<&UnitType> = sim.types.types.iter().filter(|b| b.worker_rate > Fx::ZERO && b.build_options.contains(&ty.id)).collect();
    builders.iter().find(|b| b.is_factory).or_else(|| builders.iter().find(|b| b.def.is_commander)).or(builders.first()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missile_cards_show_both_construction_costs_and_the_defended_range() {
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        let doc = ta_formats::tdf::parse("[ANTI]{ stockpile=1; interceptor=1; range=32000; coverage=2000; energypershot=10000; metalpershot=200; reloadtime=120; }");
        data.weapons.push(ta_data::WeaponDef::from_tdf(&doc.sections[0]));
        let weapons = ta_sim::WeaponTypes::compile(&data);
        let block = WeaponBlock::of(weapons.get(0), &|_| String::new());
        assert!(block.special.contains(&"10000 energy per missile".to_string()));
        assert!(block.special.contains(&"200 metal per missile".to_string()));
        assert!(block.figures.contains(&"Missile defence 2000".to_string()));
        assert!(!block.figures.iter().any(|s| s.contains("32000")));
    }

    /// A weapon that uses up the unit firing it strikes once: neither its pace nor a damage a second is told.
    #[test]
    fn a_weapon_that_uses_up_its_unit_is_told_by_its_one_blow() {
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        for more in ["diesonhit=1;", ""] {
            let doc = ta_formats::tdf::parse(&format!("[BITE]{{ range=40; reloadtime=0.5; {more} [DAMAGE]{{ default=900; }} }}"));
            data.weapons.push(ta_data::WeaponDef::from_tdf(&doc.sections[0]));
        }
        let weapons = ta_sim::WeaponTypes::compile(&data);
        let block = |k| WeaponBlock::of(weapons.get(k), &|_| String::new());
        assert_eq!((block(0).figures, block(0).per_second), (vec!["Damage 900".to_string(), "Range 40".to_string()], None));
        assert_eq!((block(1).figures.len(), block(1).per_second), (3, Some(1800.0)));
    }

    /// The campaigns' Galactic Gates, whose 3,000 energy a second is never asked for, are not said to use
    /// any; a metal maker is, and a solar collector makes its own. Skipped without a TA install.
    #[test]
    fn a_use_of_energy_that_never_counts_is_not_told() {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let module: Option<ta_vfs::mods::ModInfo> = None;
        let vfs = ta_vfs::mods::mount(Some(&install.root), None, &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone()).vfs;
        let types = ta_sim::UnitTypes::compile(&ta_data::GameData::load(&vfs), &|p| vfs.read_opt(p));
        let net = |name: &str| net_energy(types.get(types.id(name).unwrap()));
        for gate in ["ARMGATE", "CORGATE"] {
            let ty = types.get(types.id(gate).unwrap());
            assert!(ty.def.energy_use > 1000.0 && net(gate) >= 0.0, "{gate}: {}", net(gate));
            assert!(!economy_lines(ty).iter().any(|l| l.starts_with("Uses")), "{gate}: {:?}", economy_lines(ty));
        }
        assert_eq!((net("ARMMAKR"), net("ARMSOLAR")), (-60.0, 20.0));
    }

    #[test]
    fn figures_are_grouped_in_threes_from_ten_thousand() {
        assert_eq!(figure(0.0), "0");
        assert_eq!(figure(9999.4), "9999");
        assert_eq!(figure(10_000.0), "10\u{202f}000");
        assert_eq!(figure(1_234_567.0), "1\u{202f}234\u{202f}567");
        assert_eq!(figure(999_999.6), "1\u{202f}000\u{202f}000", "rounded first");
        assert_eq!(figure(-5.0), "0", "never below nothing");
        assert_eq!(figure(f32::NAN), "0");
    }

    #[test]
    fn names_and_lines_of_figures_keep_together() {
        assert_eq!(unbroken("Big  Bertha "), "Big\u{a0}Bertha");
        assert_eq!(stats(&["12 kills".into(), "3 lost".into()]), "12\u{a0}kills\u{a0}\u{a0}·\u{a0} 3\u{a0}lost");
    }

    /// A gun whose shot costs more energy than its owner can store says it never fires (TA:
    /// Escalation's Olympus, 750,000 a shot); with the storage, nothing, until it has a target and
    /// waits for its store to fill; a cheap gun, a missile in stock and an enemy's storage never.
    #[test]
    fn a_shot_dearer_than_the_storage_says_so_and_one_waiting_for_its_price_how_far() {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-info-price-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let files = [
            ("units/cannon.fbi", "[UNITINFO] { UnitName=CANNON; MaxDamage=1000; SightDistance=600; Weapon1=BIG; }"),
            ("units/rifle.fbi", "[UNITINFO] { UnitName=RIFLE; MaxDamage=1000; SightDistance=600; Weapon1=SMALL; Weapon2=MISSILE; }"),
            ("units/target.fbi", "[UNITINFO] { UnitName=TARGET; MaxDamage=1000; }"),
            (
                "weapons/guns.tdf",
                "[BIG] { range=400; reloadtime=1; weaponvelocity=400; rendertype=0; energypershot=750000; [DAMAGE] { default=1; } }
                 [SMALL] { range=400; reloadtime=1; weaponvelocity=400; rendertype=0; energypershot=10; [DAMAGE] { default=1; } }
                 [MISSILE] { range=400; reloadtime=1; stockpile=1; commandfire=1; energypershot=900000; [DAMAGE] { default=1; } }",
            ),
        ];
        for (path, text) in files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let cells = 64 * 64;
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![ta_formats::tnt::FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players: Vec<ta_sim::PlayerSetup> = (0..2).map(|i| ta_sim::PlayerSetup { side: "ARM".into(), color: i, start: ta_sim::FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
        let mut sim = ta_sim::Sim::new(types.clone(), data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let (cannon, rifle) = (types.by_name("CANNON").unwrap(), types.by_name("RIFLE").unwrap());
        // (Its figures kept whole where the line wraps: no-break spaces between their threes.)
        let whole = |v: f32| figure(v).replace('\u{202f}', "\u{a0}");
        let never = |need: f32, have: f32, whose: &str| (format!("Each shot needs {} energy in storage; {whose} can store {}", whole(need), whole(have)), true);

        // A kind of unit, with the storage every player starts with.
        assert_eq!(price_warnings(&sim, cannon, None, 0, true), [never(750_000.0, 1000.0, "you")]);
        assert_eq!(price_warnings(&sim, cannon, None, 0, false), [never(750_000.0, 1000.0, "its player")]);
        assert!(price_warnings(&sim, rifle, None, 0, true).is_empty(), "a cheap gun, and a missile in stock, paid for as it is built");

        // With storage for its price but its store short, nothing while it has nothing to fire at;
        // an enemy beside it, it waits, and says how far its store has come.
        sim.set_starting_resources(0, Fx::from_int(1000), Fx::from_int(800_000));
        sim.step(&[]);
        sim.players[0].economy.energy = Fx::from_int(200_000);
        let id = sim.spawn_unit(cannon.id, 0, ta_sim::FxVec3::from_ints(300, 60, 300), 0, true).unwrap();
        assert!(price_warnings(&sim, cannon, sim.unit(id), 0, true).is_empty(), "nothing to fire at");
        sim.spawn_unit(types.id("TARGET").unwrap(), 1, ta_sim::FxVec3::from_ints(300, 60, 500), 0, true).unwrap();
        let mut waiting = Vec::new();
        for _ in 0..60 {
            sim.step(&[]);
            sim.players[0].economy.energy = Fx::from_int(200_000);
            waiting = price_warnings(&sim, cannon, sim.unit(id), 0, true);
            if !waiting.is_empty() {
                break;
            }
        }
        assert_eq!(waiting, [(format!("Waiting for energy to fire: {} of {}", whole(200_000.0), whole(750_000.0)), false)]);
        assert_eq!(whole(200_000.0), "200\u{a0}000");
    }
}
