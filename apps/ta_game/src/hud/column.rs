//! The battle's column down the window's left edge (see [`super::frame`]): its wall with the side's sign, the map in its
//! frame, the plates ORDERS and BUILD, and under them what the selection can be told, or can build; at its foot the chosen
//! unit's screen (`chosen.rs`). Each part is drawn by the module it belongs to: here they get their places, and the steel
//! between them. The bar with the stores (`top_bar.rs`) and the one along the foot (`foot.rs`) stand beside it, and the
//! conduits round the battlefield join the three.
//!
//! A builder opens at what it builds, its orders as small plates under the pictures; ORDERS shows them in words, as an
//! army's are. Which of the two a kind of builder was left at is kept for the battle.

use egui::emath::GuiRounding as _;
use egui::{Rect, pos2, vec2};
use ta_render::Camera;
use ta_ui::i18n::{n, t};
use ta_ui::steel::{self, Piece, Works};
use ta_vfs::Vfs;

use super::Hud;
use super::frame::{self, Asked, Frame};
use super::order_block::Orders;
use crate::game::Game;
use crate::hud_skin::Ground;
use crate::theme::{pal, strong};
use crate::{hud_icons, hud_skin};

/// How strongly the side's sign stands out of the wall, the least of the wall it takes, and how far it goes on behind what
/// hangs over it and under it.
const SIGN: f32 = 0.95;
const SIGN_LEAST: f32 = 84.0;
const SIGN_BEHIND: f32 = 1.5;

/// How far apart the couplings on the conduits over and under the battlefield are, and how far they and the post's sleeves
/// stand out over it.
pub(super) const COUPLINGS: f32 = 268.0;
const OVERHANG: f32 = 1.6;

impl Hud {
    /// The column and, beside it, the two bars and the conduits round the battlefield.
    pub(super) fn surround(&mut self, root: &mut egui::Ui, vfs: &Vfs, game: &mut Game, camera: &mut Camera, minimap: &mut crate::minimap::Minimap) {
        let ctx = root.ctx().clone();
        let selection = self.selection_now(&ctx, game);
        let commanding = selection.many > 0 && !game.spectator;
        let mut menu = if commanding && selection.kinds.len() == 1 { self.build_menu(vfs, game) } else { None };
        let building = menu.as_ref().is_some_and(|menu| !self.telling.contains(&menu.builder));
        let orders = commanding.then(|| Orders::of(game));
        let asked = Asked {
            aspect: game.map.height_px() as f32 / game.map.width_px().max(1) as f32,
            chosen: selection.many > 0,
            orders: commanding,
            building,
            tabs: menu.as_ref().filter(|_| building).map_or(0, |menu| menu.tab_rows()),
            queue: self.has_queue(game, &selection),
            stances: orders.as_ref().map_or(0, Orders::rows),
            words: orders.as_ref().map_or(0, Orders::words),
        };
        let frame = Frame::of(ctx.content_rect(), &asked);
        self.top_bar_bottom = frame.bar.bottom();
        self.anchors.side_panel = Some(frame.column);
        let panel = |panel: egui::Panel, size: f32| panel.exact_size(size).resizable(false).show_separator_line(false).frame(egui::Frame::new());
        // The wall is of three plates: a seam behind the switch, one over the orders.
        let seams = [frame.map.bottom() + frame::GAP + 12.0, frame.icons.or(frame.words).map_or(frame.foot.top() + steel::half(frame::ROWS), |orders| orders.top() - 3.0)];
        panel(egui::Panel::left("battle_column"), frame.column.width()).show(root, |ui| {
            ui.painter().add(self.skin.ground(&ctx, frame.column, Ground::Column));
            for y in seams {
                let y = (y - 1.0).round_ui();
                ui.painter().rect_filled(Rect::from_x_y_ranges(frame.column.x_range(), egui::Rangef::new(y, y + 2.0)), 0.0, egui::Color32::from_black_alpha(185));
                ui.painter().hline(frame.column.x_range(), y - 0.5, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(9)));
            }
            self.wall_sign(ui, game, &frame, building);
            self.map_frame(ui, &frame, game, camera, minimap);
            if let Some(rect) = frame.switch {
                self.orders_or_build(ui, rect, menu.as_ref().map(|menu| menu.builder), building);
            }
            if let (Some(menu), Some(tray)) = (&mut menu, frame.build) {
                if let Some(tabs) = frame.tabs {
                    self.build_tabs(ui, tabs, game, menu);
                }
                self.build_pictures(ui, tray, &ctx, vfs, game, menu);
            }
            if let Some(orders) = &orders {
                match frame.icons {
                    Some(room) => self.order_block(ui, room, game, orders),
                    None => self.order_words(ui, frame.stances, frame.words, game, orders),
                }
            }
            if let Some(rect) = frame.queue {
                self.queue_strip(ui, rect, vfs, game);
            }
            // (Last: a click on one of its kinds changes the selection, which the rest of this frame still shows
            // as it was.)
            if let Some(rect) = frame.chosen {
                self.chosen_screen(ui, rect, vfs, game);
            }
        });
        panel(egui::Panel::top("resources"), frame::BAR).show(root, |ui| {
            ui.painter().add(self.skin.ground(&ctx, frame.bar, Ground::Bar));
            self.top_bar(ui, Rect::from_min_max(frame.bar.min + vec2(10.0, 0.0), frame.bar.max - vec2(8.0, frame::pipe(frame::ROWS))), game);
        });
        panel(egui::Panel::bottom("battle_foot"), frame::FOOT).show(root, |ui| {
            ui.painter().add(self.skin.ground(&ctx, frame.foot, Ground::Foot));
            self.foot_bar(ui, Rect::from_min_max(frame.foot.min + vec2(10.0, frame::pipe(frame::ROWS)), frame.foot.max - vec2(8.0, 0.0)), vfs, game);
        });
        steelwork(root.painter(), &frame, seams);
    }

    /// The side's sign in what is left of the wall, where that is enough of it: as wide as the column if it can be, its
    /// points behind the plates over it and under it.
    fn wall_sign(&self, ui: &egui::Ui, game: &Game, frame: &Frame, building: bool) {
        let side = &game.sim.players[game.hud_player() as usize].side;
        let arm = side.eq_ignore_ascii_case("ARM");
        if building || frame.wall.height() < SIGN_LEAST || !(arm || side.eq_ignore_ascii_case("CORE")) {
            return;
        }
        let wide = frame.wall.width().min(frame.wall.height() * SIGN_BEHIND).floor();
        ui.painter().add(steel::sign(ui.ctx(), Rect::from_center_size(frame.wall.center(), vec2(wide, wide)), arm, SIGN));
    }

    /// The map on its glass, in its frame.
    fn map_frame(&mut self, ui: &mut egui::Ui, frame: &Frame, game: &mut Game, camera: &mut Camera, minimap: &mut crate::minimap::Minimap) {
        let [glass, steel] = frame_round(ui.ctx(), frame.map);
        ui.painter().add(glass);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(frame.glass));
        minimap.draw(&mut inner, game, camera, frame.glass.width(), frame.glass.height(), crate::minimap::MapStyle::Battle);
        ui.painter().add(steel);
    }

    /// The plates that turn the column: ORDERS, and BUILD for what builds (`builder`: its kind).
    fn orders_or_build(&mut self, ui: &mut egui::Ui, rect: Rect, builder: Option<usize>, building: bool) {
        let wide = ((rect.width() - frame::SEAM) / 2.0).floor();
        let places = [Rect::from_min_size(rect.min, vec2(wide, rect.height())), Rect::from_min_max(pos2(rect.right() - wide, rect.top()), rect.max)];
        let words = [n("ORDERS"), n("BUILD")];
        let size = hud_icons::family_size_of(ui.painter(), words.map(|word| (t(word), wide - 18.0)), 12.5, 8.0);
        for (k, (place, word)) in places.into_iter().zip(words).enumerate() {
            let (builds, shown, can) = (k == 1, building == (k == 1), k == 0 || builder.is_some());
            let turns = can && !shown;
            let response = ui.interact(place, ui.id().with(("orders or build", k)), if turns { egui::Sense::click() } else { egui::Sense::hover() });
            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, can, shown, t(word)));
            let mut painter = ui.painter().clone();
            if !can {
                painter.multiply_opacity(0.45);
            }
            let galley = painter.layout_no_wrap(t(word).to_string(), strong(size), egui::Color32::WHITE);
            let hot = if turns && response.hovered() { 1.0 } else { 0.0 };
            hud_skin::switch_plate(&painter, place, galley, Some(shown), hot, turns && response.is_pointer_button_down_on());
            if builds && turns {
                self.anchors.build_page(place);
            }
            if turns && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && let Some(kind) = builder {
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
                if builds { self.telling.remove(&kind) } else { self.telling.insert(kind) };
            }
        }
    }
}

/// What a map is framed with over `rect`: the glass under it, and the frame over its edges with its shade on it.
pub(super) fn frame_round(ctx: &egui::Context, rect: Rect) -> [egui::Shape; 2] {
    let inside = framed_glass(rect);
    let mut under = Works::new(ctx, frame::FRAMES);
    if !under.of(rect).own_pane(steel::frame_path(rect, frame::FRAMES)) {
        under.glass(inside, pal().panel);
    }
    let mut over = Works::new(ctx, frame::FRAMES);
    over.of(rect).shade_inside(inside, 5.0, 0.5);
    over.frame(rect);
    [under.done(), over.done()]
}

/// The glass inside a frame of the column's over `rect`.
pub(super) fn framed_glass(rect: Rect) -> Rect {
    steel::frame_path(rect, frame::FRAMES).shrink(steel::half(frame::FRAMES))
}

/// The conduits round the battlefield, over the edges of the column and the two bars: the column's post, sleeved where the
/// two others come to it and where its wall's plates meet (`seams`), and a coupling here and there along those. They
/// throw no shadow on the battlefield, which is no part of the wall: it lies in its frame under a soft shade, as
/// everything framed does.
fn steelwork(painter: &egui::Painter, frame: &Frame, seams: [f32; 2]) {
    let clear = frame.view.shrink(OVERHANG);
    let half = steel::half(frame::ROWS);
    let x = frame.column.right() - steel::half(frame::POST);
    let rows = [frame.bar.bottom() - half, frame.foot.top() + half];
    let mut works = Works::new(painter.ctx(), frame::ROWS);
    // (It ends past the window's edge, where there is no steel.)
    works.shade_inside(frame.view.with_max_x(frame.view.right() + 40.0), 7.0, 0.42);
    works.clear_of(clear.with_max_x(frame.view.right() + 40.0));
    for y in rows {
        works.conduit(pos2(x, y), pos2(frame.bar.right() + 8.0, y));
        let mut along = x + COUPLINGS;
        while along < frame.bar.right() - 40.0 {
            works.put(Piece::SleeveH, pos2(along, y));
            along += COUPLINGS;
        }
    }
    painter.add(works.done());
    let mut works = Works::new(painter.ctx(), frame::POST);
    works.clear_of(clear);
    works.conduit(pos2(x, frame.column.top() - 8.0), pos2(x, frame.column.bottom() + 8.0));
    for y in rows.into_iter().chain(seams.into_iter().filter(|seam| rows.iter().all(|row| (seam - row).abs() > 1.0))) {
        works.put(Piece::SleeveV, pos2(x, y));
    }
    painter.add(works.done());
}
