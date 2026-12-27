//! The Maps page's chosen map on the war room's table, as the game's own pages lay it there
//! (`ta_render::sand_table`; `crate::relief` draws it), on the grid of a screen's glass: its flat picture lies on the
//! table, tips over, and its ground rises out of it. Dragging turns and tips it, a double click sets it straight;
//! left to itself it sways, its water moving. Each start stands on a pin.
//!
//! Where there can be no reliefs (`Reliefs::refused`), or none of this map, its flat picture stays.

use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use ta_render::sand_table::{FROM_ABOVE, Pose, Sight, Stance, Touch};
use ta_ui::i18n::t;
use ta_ui::motion;
use ta_ui::tooltip::TooltipExt as _;

use crate::app::LauncherApp;
use crate::maps::Entry;
use crate::relief::{Look, Place, Shown, View, War};
use crate::theme::*;
use crate::widgets;

/// How long a map has been the chosen one before its land is read (seconds): going down the list reads
/// none on the way.
const SETTLE: f64 = 0.15;
/// How long the table takes to come over the flat picture, to tip over, and its ground to rise (seconds).
const COMES: f32 = 0.16;
const TIPS_OVER: f32 = 0.62;
const RISES: f32 = 0.5;
/// The room kept round the map, for its pins (points).
const MARGIN: f32 = 18.0;
/// A start's marker (points).
const RADIUS: f32 = 9.0;

/// How the chosen map's table stands.
#[derive(Default)]
pub(crate) struct MapTable {
    /// The map ([`Entry::picture`]), and since when it is the chosen one (egui's time).
    map: String,
    since: f64,
    stance: Stance,
    /// When it last moved.
    moved: f64,
}

/// A map's flat picture, and the ground it shows (world pixels).
#[derive(Clone, Copy)]
pub(super) struct Flat<'a> {
    pub texture: Option<&'a TextureHandle>,
    /// It could not be made.
    pub failed: bool,
    pub area: Option<(f32, f32)>,
}

/// Between the lines of the grid behind the map (points).
const GRID: f32 = 25.0;

/// The grid of a screen that a land stands on, in `rect` from its middle out.
pub(super) fn grid(painter: &egui::Painter, rect: Rect) {
    let line = Stroke::new(1.0, crate::library::screen::WASH.gamma_multiply(0.3));
    for k in 0..=(rect.width() / GRID / 2.0) as i32 {
        for x in [rect.center().x - k as f32 * GRID, rect.center().x + k as f32 * GRID] { painter.vline(x.round(), rect.y_range(), line); }
    }
    for k in 0..=(rect.height() / GRID / 2.0) as i32 {
        for y in [rect.center().y - k as f32 * GRID, rect.center().y + k as f32 * GRID] { painter.hline(rect.x_range(), y.round(), line); }
    }
}

impl LauncherApp {
    /// Whether the chosen map stands on the table, or never will: for captures its last picture, for a film
    /// its first (they never stop coming).
    pub(crate) fn table_ready(&self) -> bool {
        self.reliefs.idle() || self.capture.is_none() && self.reliefs.last(Place::Details).is_some_and(|shown| shown.key == self.map_table.map)
    }

    /// `entry`'s map in `rect`, a part of its screen's glass from conduit to conduit: on the table, once its land is
    /// read, and till then (or for good) flat; over the `band` its name has at the foot.
    pub(super) fn map_on_table(&mut self, ui: &mut Ui, entry: &Entry, flat: Flat, rect: Rect, band: f32) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let rect = rect.round_ui();
        let edge = ta_ui::steel::half(crate::library::screen::weight(&ctx));
        let inner = Rect::from_min_max(rect.min + vec2(edge, edge), pos2(rect.max.x - edge, (rect.max.y - band).max(rect.min.y + 48.0))).round_ui();
        if self.map_table.map != entry.picture {
            self.map_table = MapTable { map: entry.picture.clone(), since: now, moved: now, ..MapTable::default() };
        }
        let held = self.capture.is_some();
        let source = (!self.maps.released() && entry.unreadable.is_none()).then(|| entry.land(&self.maps.catalogue.game));
        let last = self.reliefs.last(Place::Details).filter(|shown| shown.key == entry.picture);

        // What the pointer does to it: bare ground, not a stop of the keyboard's (it does nothing that a key
        // could want).
        let response = ui.interact(inner, Id::new(("map_table", &entry.key)), if last.is_some() { Sense::CLICK | Sense::DRAG } else { Sense::hover() });
        let still = motion::still(&ctx);
        let since = |length: f32, after: f32| last.as_ref().map_or(0.0, |shown| if still || held { 1.0 } else { motion::progress(now - f64::from(after), shown.since, length) });
        let (come, tipped, rise) = (since(COMES, 0.0), since(TIPS_OVER, 0.04), since(RISES, 0.2));
        let coming = last.is_some() && (tipped < 1.0 || rise < 1.0);
        // (Left to itself it moves a picture at a time, as far apart as the card can well do; not at all on
        // one too slow for that.)
        let pace = self.reliefs.pace(Place::Details);
        let apart = 1.0 / pace.rate();
        let busy = coming || response.dragged() || response.drag_stopped() || self.map_table.stance.moves();
        let dt = now - self.map_table.moved;
        if !held && ctx.current_pass_index() == 0 && (busy || response.double_clicked() || dt >= apart - 0.004) {
            let touch = Touch {
                drag: (response.dragged() && !response.drag_started()).then(|| response.drag_delta().into()),
                let_go: response.drag_stopped().then(|| ctx.input(|i| i.pointer.velocity()).into()),
                over: ui.rect_contains_pointer(inner),
                straighten: response.double_clicked(),
            };
            self.map_table.stance.step(dt.clamp(0.0, 0.1) as f32, touch, still || pace.stands());
            self.map_table.moved = now;
        }
        if last.is_some() {
            if response.dragged() {
                ctx.set_cursor_icon(CursorIcon::Grabbing);
            } else if response.hovered() {
                ctx.set_cursor_icon(CursorIcon::Grab);
            }
        }

        // Its next picture.
        let scale = ctx.pixels_per_point();
        let size = self.reliefs.pixels(Place::Details, inner.size(), scale);
        let margin = MARGIN * scale * size[0] as f32 / (inner.width() * scale).max(1.0);
        let pose = self.map_table.stance.pose(motion::in_out_cubic(tipped), motion::smooth(rise));
        let settled = held || last.is_some() || now - self.map_table.since >= SETTLE;
        let shown = match source {
            Some(source) if settled => {
                let look = Look { view: View::Whole { pose, margin }, rise: pose.rise, time: Look::STANDING.time + self.map_table.stance.clock as f32, war: War::default() };
                self.reliefs.show(&ctx, Place::Details, &source, look, size, !busy)
            }
            _ => last,
        };
        if !settled {
            ctx.request_repaint_after(Duration::from_secs_f64((SETTLE - (now - self.map_table.since)).max(0.01)));
        } else if busy || shown.as_ref().is_some_and(|_| come < 1.0) {
            ctx.request_repaint();
        } else if shown.is_some() && !held && !pace.stands() {
            motion::next_frame(&ctx, Duration::from_secs_f64(apart));
        }

        let painter = ui.painter_at(rect);
        grid(&painter, rect);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let table = shown.as_ref().filter(|_| !self.reliefs.failed(Place::Details));
        // The flat picture, lying where the table has it seen from straight above.
        let area = flat.area.or_else(|| flat.texture.map(|texture| texture.size_vec2().into()));
        let above = area.map(|area| Sight::of_card(area, Pose { tip: FROM_ABOVE, rise: 0.0, ..Pose::default() }, inner.size().into(), MARGIN));
        let come = if table.is_some() { come } else { 0.0 };
        if come < 1.0 {
            match (flat.texture, &above, area) {
                (Some(texture), Some(above), Some(area)) => {
                    let corner = |x: f32, z: f32| inner.min + Vec2::from(above.at(x, z));
                    let at = Rect::from_two_pos(corner(0.0, 0.0), corner(area.0, area.1));
                    painter.image(texture.id(), at, whole, Color32::WHITE);
                    painter.rect_stroke(at, 1.0, Stroke::new(1.0, Color32::from_black_alpha(120)), StrokeKind::Inside);
                }
                _ if flat.failed => {
                    painter.text(inner.center(), Align2::CENTER_CENTER, t("Preview unavailable"), body(13.0), STEEL);
                }
                _ => {
                    let rail = Rect::from_center_size(inner.center(), vec2((inner.width() * 0.4).clamp(40.0, 140.0), 8.0));
                    ta_ui::progress::paint(ui, rail, None, true);
                }
            }
        }
        if let Some(shown) = table {
            // (Its glass goes over into the screen's under it.)
            let tint = Color32::WHITE.gamma_multiply(come);
            let fade = (inner.height() * 0.16).min(44.0);
            let mut mesh = egui::Mesh::with_texture(shown.texture.id());
            for (y, colour) in [(inner.min.y, tint), (inner.max.y - fade, tint), (inner.max.y, Color32::TRANSPARENT)] {
                let v = (y - inner.min.y) / inner.height();
                for (x, u) in [(inner.min.x, 0.0), (inner.max.x, 1.0)] { mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv: pos2(u, v), color: colour }); }
            }
            for at in [0, 2] { mesh.indices.extend([at, at + 1, at + 2, at + 2, at + 1, at + 3]); }
            painter.add(egui::Shape::mesh(mesh));
        }
        painter.add(ta_ui::metal::shade_inside(rect, 16.0, 0.8));

        // The starts, those further off first: on the table or the flat picture, never on nothing.
        let place = Stood { table: table.filter(|_| come > 0.0), above: above.as_ref().filter(|_| flat.texture.is_some()), at: inner };
        let mut starts: Vec<(Pos2, Pos2, usize)> = entry.starts.iter().enumerate().filter_map(|(slot, &(x, z))| place.start(x, z).map(|(foot, head)| (foot, head, slot + 1))).collect();
        starts.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        for (foot, head, slot) in starts {
            if let Some(shown) = place.table {
                ta_ui::metal::pin(&painter, foot, head, shown.sight.level(), shown.sight.rise(), CREAM);
            }
            start_marker(ui, head, slot);
        }
        if table.is_some() && !response.dragged() {
            response.hover_tip(t("Drag bare ground to turn the map; double-click to set it straight."));
        }
    }
}

/// Where a map's places stand on the page: on the table as it was last drawn, or on the flat picture.
struct Stood<'a> {
    table: Option<&'a Shown>,
    above: Option<&'a Sight>,
    at: Rect,
}

impl Stood<'_> {
    /// Where a start's pin stands in the ground, and where its marker is, over it; none for one that is not
    /// on the picture.
    fn start(&self, x: f32, z: f32) -> Option<(Pos2, Pos2)> {
        let (foot, head) = match (self.table, self.above) {
            (Some(shown), _) => {
                let points = self.at.width() / shown.size[0].max(1) as f32;
                let on = |over: f32| self.at.min + Vec2::from(shown.sight.raised(x, z, over)) * points;
                let (foot, up) = (on(0.0), on(0.1));
                (foot, foot + (up - foot).normalized() * (RADIUS + 13.0) * (shown.sight.level() * 1.55).min(1.25) * shown.sight.rise())
            }
            (None, Some(above)) => {
                let foot = self.at.min + Vec2::from(above.at(x, z));
                (foot, foot)
            }
            (None, None) => return None,
        };
        let inside = self.at.shrink(RADIUS + 2.0);
        self.at.contains(foot).then(|| (foot, inside.clamp(head)))
    }
}

/// A start position's marker: its slot's number on a small dark plate, a line of steel round it, as TA's
/// pickers number them.
pub(super) fn start_marker(ui: &Ui, at: Pos2, slot: usize) {
    let painter = ui.painter();
    let number = widgets::galley(ui, RichText::new(slot.to_string()).font(strong(12.0)));
    let plate = Rect::from_center_size(at, vec2((number.size().x + 9.0).max(RADIUS * 2.0), RADIUS * 2.0 - 2.0)).round_ui();
    painter.rect_filled(plate.translate(vec2(1.0, 1.5)).expand(1.0), 0.0, Color32::from_black_alpha(130));
    painter.rect_filled(plate, 0.0, Color32::from_rgb(9, 13, 7));
    painter.rect_stroke(plate, 0.0, Stroke::new(1.0, CREAM_DIM), StrokeKind::Inside);
    let place = crate::library::screen::level_with(&number, plate.center().x - number.size().x / 2.0, plate.center().y);
    painter.galley_with_override_text_color(place, number, CREAM_BRIGHT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A start's marker stands on its place on the flat picture; one off the picture has none.
    #[test]
    fn starts_stand_on_their_places() {
        let at = Rect::from_min_size(pos2(50.0, 20.0), vec2(300.0, 200.0));
        let above = Sight::of_card((2000.0, 1000.0), Pose { tip: FROM_ABOVE, rise: 0.0, ..Pose::default() }, at.size().into(), MARGIN);
        let stood = Stood { table: None, above: Some(&above), at };
        let (foot, head) = stood.start(1000.0, 500.0).expect("in the middle");
        assert!((foot - at.center()).length() < 1.0 && foot == head, "{foot:?} {head:?}");
        let (left, right) = (stood.start(100.0, 500.0).unwrap().0, stood.start(1900.0, 500.0).unwrap().0);
        assert!(left.x < at.center().x && right.x > at.center().x && (left.y - right.y).abs() < 0.5);
        assert!(stood.start(9000.0, 500.0).is_none());
        assert!(Stood { table: None, above: None, at }.start(10.0, 10.0).is_none());
    }
}
