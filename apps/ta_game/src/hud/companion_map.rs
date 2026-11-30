//! The companion screen's map plate: the battle's map (the minimap's, `minimap.rs`) as large as
//! the page leaves room for, and its legend under it.

use egui::{Align2, Rect, UiBuilder, pos2, vec2};
use ta_render::Camera;
use ta_ui::i18n::t;
use ta_vfs::Vfs;

use super::Hud;
use crate::game::Game;
use crate::minimap::Minimap;
use crate::theme::*;

/// Points under the map for its legend: the page lays the plate out with this much more than
/// the map itself.
pub(super) const LEGEND: f32 = 18.0;

impl Hud {
    /// The map plate's contents in `ui` (its room inside the plate's padding): the map at the
    /// room's size over the legend, which tells what a click does (watching, `watching`, a click
    /// only looks).
    pub(super) fn companion_map(&mut self, ui: &mut egui::Ui, _vfs: &Vfs, game: &mut Game, camera: &mut Camera, minimap: &mut Minimap, watching: bool) {
        let room = ui.available_rect_before_wrap();
        let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(room.min, vec2(room.width(), room.height() - LEGEND))));
        let drawn = minimap.draw(&mut inner, game, camera, room.width(), room.height() - LEGEND);
        ui.painter().add(crate::hud_skin::bezel(drawn, 4.0, true));
        let legend = if watching { t("Click: look") } else { t("Click: look · Right-click: send the selection · Alt+click: ping") };
        ui.painter().text(pos2(room.center().x, room.bottom() - 2.0), Align2::CENTER_BOTTOM, legend, body(11.5), pal().steel);
    }
}
