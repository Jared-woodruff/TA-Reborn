//! The companion screen's map plate: the battle's map (the minimap's, `minimap.rs`, in its
//! companion style) as large as the page leaves room for. Under it a strip: the orders that can be
//! given from it (the selection's MOVE, ATTACK, FIGHT, PATROL, GUARD and STOP, arming the order its
//! next click gives, as the command plate's do) and its layers (METAL, SIGHT, RANGES, and back to
//! the WHOLE MAP when zoomed in); under that a legend of its marks and shades, or, while the
//! pointer is on the map, what can be done there (watching, nothing is ordered). Over it a card
//! for the unit under the pointer: what it is, whose, its health and, ours or an ally's, what it is
//! doing; a contact on radar is only that.

use egui::{Align, Align2, Color32, Id, LayerId, Layout, Mesh, Order, Pos2, Rect, Sense, Shape, Stroke, UiBuilder, pos2, vec2};
use ta_render::Camera;
use ta_render::icons::IconShape;
use ta_ui::i18n::{n, t, td, tf};
use ta_ui::metal;
use ta_vfs::Vfs;

use super::Hud;
use crate::game::Game;
use crate::minimap::marks::{self, Mark, Sprite};
use crate::minimap::{Hovered, MapStyle, Minimap};
use crate::theme::*;

/// The strip of orders and layers under the map, the legend's two lines under it, and the gaps
/// above each (points).
const STRIP: f32 = 22.0;
const LINE: f32 = 14.0;
const LINES: usize = 2;
const ABOVE_STRIP: f32 = 6.0;
const ABOVE_LINE: f32 = 4.0;

/// Points under the map for its strip and legend: the page lays the plate out with this much more
/// than the map itself.
pub(super) const LEGEND: f32 = ABOVE_STRIP + STRIP + ABOVE_LINE + LINE * LINES as f32;

impl Hud {
    /// The map plate's contents in `ui` (its room inside the plate's padding): the map at the
    /// room's size over its strip and legend, and the card of what is under the pointer
    /// (`watching`: a replay or spectating, nothing is ordered from it).
    pub(super) fn companion_map(&mut self, ui: &mut egui::Ui, _vfs: &Vfs, game: &mut Game, camera: &mut Camera, minimap: &mut Minimap, watching: bool) {
        let started = std::time::Instant::now();
        let room = ui.available_rect_before_wrap();
        let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(room.min, vec2(room.width(), room.height() - LEGEND))));
        let drawn = minimap.draw(&mut inner, game, camera, room.width(), room.height() - LEGEND, MapStyle::Companion { watching });
        ui.painter().add(crate::hud_skin::bezel(drawn, 4.0, true));
        let strip = Rect::from_min_size(pos2(room.left(), drawn.bottom() + ABOVE_STRIP), vec2(room.width(), STRIP));
        map_strip(ui, strip, game, minimap, watching);
        let lines = Rect::from_min_size(pos2(room.left(), strip.bottom() + ABOVE_LINE), vec2(room.width(), LINE * LINES as f32));
        if minimap.pointer_over {
            controls(ui, lines, watching, game.order_button);
        } else {
            legend(ui, lines, game);
        }
        if let Some(hovered) = minimap.hovered.filter(|_| game.command_mode.is_none()) {
            card(ui, game, hovered);
        }
        draw_times(started.elapsed(), game.sim.unit_count());
    }
}

/// The strip under the map: the orders the selection can be given from it at the left (or, with
/// nothing of ours selected, how to select), the layers at the right.
fn map_strip(ui: &mut egui::Ui, strip: Rect, game: &mut Game, minimap: &mut Minimap, watching: bool) {
    // The layers, from the right: WHOLE MAP while zoomed in, RANGES, SIGHT, METAL.
    let font = strong(10.5);
    let mut right = strip.right();
    let mut place = |ui: &egui::Ui, label: &str, lamp: bool| {
        let width = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x + if lamp { 28.0 } else { 18.0 };
        let rect = Rect::from_min_size(pos2(right - width, strip.top() + 1.0), vec2(width, STRIP - 2.0));
        right = rect.left() - 5.0;
        rect
    };
    if minimap.zoomed() {
        let rect = place(ui, t("WHOLE MAP"), false);
        if switch(ui, rect, "whole", t("WHOLE MAP"), None, t("Back to the whole map (or double-click the map)")) {
            minimap.whole_map();
        }
    }
    let ranges_tip = if watching { t("How far the defences, radars, sonars and jammers of the player watched reach") } else { t("How far your defences, radars, sonars and jammers reach") };
    let layers = [
        ("ranges", t("RANGES"), minimap.layers.ranges, ranges_tip),
        ("sight", t(crate::overlay::Overlay::Sight.label()), minimap.layers.sight, t(crate::overlay::Overlay::Sight.legend())),
        ("metal", t(crate::overlay::Overlay::Metal.label()), minimap.layers.metal, t(crate::overlay::Overlay::Metal.legend())),
    ];
    for (id, label, on, tip) in layers {
        let rect = place(ui, label, true);
        if switch(ui, rect, id, label, Some(on), tip) {
            match id {
                "ranges" => minimap.layers.ranges ^= true,
                "sight" => minimap.layers.sight ^= true,
                _ => minimap.layers.metal ^= true,
            }
        }
    }
    if watching {
        return;
    }
    let left = Rect::from_min_max(strip.min, pos2(right - 8.0, strip.bottom()));
    if !game.can_order() {
        ui.painter().with_clip_rect(left).text(pos2(left.left(), left.center().y), Align2::LEFT_CENTER, t("Drag on the map to select units"), body(11.5), pal().steel_dim);
        return;
    }
    // The selection's orders: those of the command plate's first row it can give, and STOP.
    use crate::orders::{Group, Kind};
    let defs: Vec<crate::orders::Def> = crate::orders::available(game).into_iter().filter(|d| d.group == Group::Command && matches!(d.kind, Kind::Mode(_) | Kind::Stop)).collect();
    let mut row = ui.new_child(UiBuilder::new().max_rect(left).layout(Layout::left_to_right(Align::Center)));
    row.spacing_mut().item_spacing.x = 4.0;
    let size = vec2(30.0, STRIP - 2.0);
    let mut chosen = None;
    for def in defs {
        if row.available_width() < size.x {
            break;
        }
        let armed = matches!(def.kind, Kind::Mode(m) if game.command_mode == Some(m));
        let lamp = crate::hud_icons::Lamp::of(armed, false);
        if crate::hud_icons::stance_button(&mut row, def.glyph, size, lamp, false, None, "", 0.0).on_hover_text(def.tip(game)).clicked() {
            chosen = Some(def.kind);
        }
    }
    match chosen {
        Some(Kind::Stop) => {
            game.stop_selection();
            game.command_mode = None;
        }
        Some(Kind::Mode(mode)) => game.set_command_mode(if game.command_mode == Some(mode) { None } else { Some(mode) }),
        _ => {}
    }
}

/// A switch on the strip at `rect`: a steel button, its lamp lit while it is on (`on`; none for a
/// button that is no switch), its name stencilled on it, `tip` on the pointer. True when clicked.
fn switch(ui: &mut egui::Ui, rect: Rect, id: &str, label: &str, on: Option<bool>, tip: &str) -> bool {
    let response = ui.interact(rect, ui.id().with(("companion map", id)), Sense::click());
    let hot = if response.hovered() { 1.0 } else { 0.0 };
    let down = on == Some(true) || response.is_pointer_button_down_on();
    let dy = if down { 1.0 } else { 0.0 };
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), rect, metal::Slab::Steel, hot, down));
    let mut middle = rect.center().x;
    if let Some(on) = on {
        painter.add(metal::lamp(pos2(rect.left() + 10.0, rect.center().y + dy), 2.6, pal().good, if on { 1.0 } else { 0.0 }));
        middle += 6.0;
    }
    let colour = if hot > 0.0 || on == Some(true) { pal().accent_bright } else { pal().button_text };
    let galley = painter.layout_no_wrap(label.to_string(), strong(10.5), colour);
    metal::slab_text(painter, pos2(middle, rect.center().y + dy), galley, true, colour, down);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// What the legend shows of a mark or a shade.
enum Key {
    Mark(Sprite),
    /// A shade over the ground (its colour over a grey of land).
    Shade(Color32),
    /// A line of a colour.
    Line(Color32),
}

/// The legend: the marks and the shades of the fog, over its lines, as many as they have room for
/// (the units' marks first, then the fog's, then the ground's); with everything in sight
/// (watching with everyone's eyes), nothing of the fog's.
fn legend(ui: &egui::Ui, lines: Rect, game: &Game) {
    // (What, its words, and whether it belongs to the fog.)
    let entries: [(Key, &str, bool); 15] = [
        (Key::Mark(Sprite::Icon(IconShape::Star)), n("Commander"), false),
        (Key::Mark(Sprite::Icon(IconShape::Circle)), n("unit"), false),
        (Key::Mark(Sprite::Icon(IconShape::HollowCircle)), n("constructor"), false),
        (Key::Mark(Sprite::Icon(IconShape::Triangle)), n("aircraft"), false),
        (Key::Mark(Sprite::Icon(IconShape::Diamond)), n("ship"), false),
        (Key::Mark(Sprite::Icon(IconShape::Square)), n("building"), false),
        (Key::Mark(Sprite::Icon(IconShape::HollowSquare)), n("factory"), false),
        (Key::Mark(Sprite::Icon(IconShape::Hexagon)), n("defence"), false),
        (Key::Mark(Sprite::Contact), n("radar contact"), true),
        (Key::Shade(Color32::from_black_alpha(97)), n("out of sight"), true),
        (Key::Shade(Color32::from_rgba_unmultiplied(15, 18, 23, 158)), n("never seen"), true),
        (Key::Line(crate::hud::ranges::Reach::Radar.colour()), n("radar's reach"), true),
        (Key::Mark(Sprite::Metal), n("metal"), false),
        (Key::Mark(Sprite::Wreck), n("wreck"), false),
        (Key::Mark(Sprite::Remembered), n("last seen"), true),
    ];
    let fogged = game.viewer().is_some() && game.sim.los_enabled;
    let entries = entries.into_iter().filter(|e| fogged || !e.2).map(|(key, words, _)| (key, words));
    let ctx = ui.ctx();
    let painter = ui.painter().with_clip_rect(lines);
    let ppp = ctx.pixels_per_point();
    let font = body(11.0);
    let mut mesh = Mesh::with_texture(marks::atlas(ctx).id());
    let (mut x, mut y) = (lines.left(), lines.top() + LINE / 2.0);
    // (Each mark in the colour it would be: the player's own where it has one.)
    let own = crate::palette::team_color(game.sim.players.get(game.hud_player() as usize).map_or(0, |p| p.color));
    for (key, words) in entries {
        let galley = painter.layout_no_wrap(t(words).to_string(), font.clone(), pal().steel);
        let width = 14.0 + galley.size().x;
        if x + width > lines.right() {
            // (On to the next line, while there is one.)
            (x, y) = (lines.left(), y + LINE);
            if y > lines.bottom() {
                break;
            }
        }
        let swatch = Rect::from_center_size(pos2(x + 5.0, y), vec2(10.0, 10.0));
        match key {
            Key::Mark(sprite) => {
                let tint = match sprite {
                    Sprite::Contact => Color32::WHITE,
                    Sprite::Metal => Color32::from_rgb(196, 208, 222),
                    Sprite::Wreck => Color32::from_rgb(150, 132, 112),
                    _ => own,
                };
                marks::add(&mut mesh, swatch.center(), sprite, 10.5, tint, ppp);
            }
            Key::Shade(shade) => {
                painter.rect_filled(swatch, 2.0, Color32::from_rgb(150, 140, 118));
                painter.rect_filled(swatch, 2.0, shade);
                painter.rect_stroke(swatch, 2.0, Stroke::new(1.0, Color32::from_black_alpha(160)), egui::StrokeKind::Inside);
            }
            Key::Line(colour) => {
                painter.line_segment([swatch.left_center(), swatch.right_center()], Stroke::new(3.2, Color32::from_black_alpha(110)));
                painter.line_segment([swatch.left_center(), swatch.right_center()], Stroke::new(1.4, colour));
            }
        }
        painter.galley(pos2(x + 13.0, y - galley.size().y / 2.0), galley, pal().steel);
        x += width + 10.0;
    }
    painter.add(Shape::mesh(mesh));
}

/// What can be done on the map, in the legend's place while the pointer is on it: watching, only
/// looking and zooming; played, the clicks that look and send by the button that gives orders.
fn controls(ui: &egui::Ui, lines: Rect, watching: bool, order_button: ta_config::OrderButton) {
    let words = if watching {
        t("Click: look · Wheel: zoom · Middle-drag: move the view · Double-click: the whole map")
    } else if order_button == ta_config::OrderButton::Left {
        // (TA's left-click interface: the left button sends, the right one looks,
        // `minimap/buttons.rs`.)
        t("Click: send · Drag: select · Right-click: look · Right-drag: line up · Wheel: zoom · Middle-drag: move the view · Alt+click: ping")
    } else {
        t("Click: look · Drag: select · Right-click: send · Right-drag: line up · Wheel: zoom · Middle-drag: move the view · Alt+click: ping")
    };
    let painter = ui.painter().with_clip_rect(lines);
    // (Over the legend's lines, as large as fits, down to small print.)
    let mut size = 11.5;
    let mut galley = painter.layout(words.to_string(), body(size), pal().steel, lines.width());
    while galley.size().y > lines.height() && size > 9.0 {
        size -= 0.5;
        galley = painter.layout(words.to_string(), body(size), pal().steel, lines.width());
    }
    painter.galley(pos2(lines.left(), lines.top() + (lines.height() - galley.size().y).max(0.0) / 2.0), galley, pal().steel);
}

/// The card of the unit under the pointer, over everything: as the battlefield's hover card has
/// it, what it is, whose, and its health, and, ours or an ally's, what it is doing; a radar contact
/// is only that.
fn card(ui: &egui::Ui, game: &Game, hovered: Hovered) {
    let Some(u) = game.sim.unit(hovered.unit) else { return };
    let ctx = ui.ctx();
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("companion map card")));
    let mouse: Pos2 = ctx.pointer_hover_pos().unwrap_or(hovered.at);
    let bounds = ctx.content_rect();
    if let Mark::Contact { .. } = hovered.mark {
        super::hover_card(bounds, &painter, mouse, vec![(t("Radar contact").to_string(), Color32::WHITE, 13.0)], None, Vec::new());
        return;
    }
    let ty = game.sim.unit_type(u);
    let mut lines = vec![(td(&ty.def.display_name).to_string(), Color32::WHITE, 14.0)];
    let owner = game.sim.players.get(u.owner as usize);
    let who = if game.team_markers {
        let marker = crate::team_markers::player(game, u.owner);
        format!("{} {} · {}", marker.label(), game.player_label(u.owner), marker.relation.name())
    } else if !game.spectator && u.owner != game.local_player && game.sim.allied(u.owner, game.local_player) {
        tf("Ally: {name}", &[("name", &game.player_label(u.owner))])
    } else {
        game.player_label(u.owner)
    };
    let colour = if game.team_markers { Color32::WHITE } else { crate::palette::team_color(owner.map_or(0, |p| p.color)).lerp_to_gamma(Color32::WHITE, 0.25) };
    lines.push((format!("{who} · {}", owner.map_or("", |p| p.side.as_str())), colour, 11.5));
    // (What it is doing, for a unit of ours or an ally's: an enemy's orders are not to be seen.)
    if game.may_inspect(u.owner) {
        let (doing, colour) = super::deck::activity(game, u);
        lines.push((doing, colour, 11.5));
    }
    let max = u.max_health(ty);
    let health = (u.health / max).to_f32().clamp(0.0, 1.0);
    super::hover_card(bounds, &painter, mouse, lines, Some((health, format!("{:.0} / {:.0}", u.health.to_f32().max(0.0), max.to_f32()))), Vec::new());
}

/// Captures: `TA_COMPANION_MAP_TIMES=1` logs how long the map plate takes to draw, the mean and
/// the most of every 150 draws.
fn draw_times(took: std::time::Duration, units: usize) {
    use std::sync::Mutex;
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static TIMES: Mutex<Vec<f32>> = Mutex::new(Vec::new());
    if !*ON.get_or_init(|| std::env::var("TA_COMPANION_MAP_TIMES").is_ok_and(|v| v == "1")) {
        return;
    }
    let mut times = TIMES.lock().unwrap_or_else(|e| e.into_inner());
    times.push(took.as_secs_f32() * 1000.0);
    if times.len() >= 150 {
        let mean = times.iter().sum::<f32>() / times.len() as f32;
        let most = times.iter().copied().fold(0.0, f32::max);
        log::info!("companion map: {mean:.3} ms a draw, {most:.3} at most ({} draws, {units} units)", times.len());
        times.clear();
    }
}
