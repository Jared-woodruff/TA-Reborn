//! The companion's view of its map: how far in it is zoomed, and where (the window of the map it
//! shows). The wheel zooms on the pointer, a drag pans; zoomed in, the ground in view is drawn
//! again at the size it is shown (`map_preview::render_area`, on a worker), the whole map's
//! picture standing in meanwhile and round it.

use egui::Rect;
use glam::Vec2;

/// The farthest in the view zooms (the whole map this many times across).
pub(crate) const ZOOM_MOST: f32 = 12.0;

/// How far in the view is zoomed and on what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    /// 1: the whole map; more, that many times closer.
    pub zoom: f32,
    /// The middle of what is shown (world pixels): none, the map's.
    pub centre: Option<Vec2>,
}

impl Default for View {
    fn default() -> View {
        View { zoom: 1.0, centre: None }
    }
}

impl View {
    /// The whole map is shown.
    pub fn whole(&self) -> bool {
        self.zoom <= 1.0 + 1e-3
    }

    /// The ground shown on a map `map` world pixels large: its top left and size (world pixels).
    pub fn window(&self, map: Vec2) -> (Vec2, Vec2) {
        let size = map / self.zoom.max(1.0);
        let centre = self.centre.unwrap_or(map / 2.0);
        let min = (centre - size / 2.0).clamp(Vec2::ZERO, (map - size).max(Vec2::ZERO));
        (min, size)
    }

    /// Zooms `factor` times closer (less than 1: farther) on `at` (world pixels), which stays
    /// where it is on the screen (as far as the map's edges let it).
    pub fn zoom_on(&mut self, map: Vec2, at: Vec2, factor: f32) {
        let (min, size) = self.window(map);
        let share = (at - min) / size.max(Vec2::splat(1e-3));
        self.zoom = (self.zoom * factor).clamp(1.0, ZOOM_MOST);
        let size = map / self.zoom;
        self.centre = Some(at - share * size + size / 2.0);
        self.settle(map);
    }

    /// Moves what is shown `by` world pixels.
    pub fn pan(&mut self, map: Vec2, by: Vec2) {
        let (min, size) = self.window(map);
        self.centre = Some(min + size / 2.0 + by);
        self.settle(map);
    }

    /// Back to the whole map.
    pub fn reset(&mut self) {
        *self = View::default();
    }

    /// The middle kept where the window stays on the map.
    fn settle(&mut self, map: Vec2) {
        let (min, size) = self.window(map);
        self.centre = Some(min + size / 2.0);
        if self.whole() {
            self.reset();
        }
    }
}

/// The ground in view drawn sharp (the view zoomed in): its texture, and the ground it shows
/// (world pixels).
pub(crate) struct Detail {
    pub texture: egui::TextureHandle,
    pub area: Rect,
}

/// The ground a sharp picture is wanted of for a view showing `window` (top left, size; world
/// pixels) `pixels` screen pixels across, on a map `map` large: the window with a quarter of it
/// round it (a pan a little way stays sharp), on the map; and how many pixels along its longer
/// side it is to be drawn (the size it is shown at, no more than the art has, a world pixel a
/// pixel).
pub(crate) fn wanted(window: (Vec2, Vec2), pixels: f32, map: Vec2) -> (Rect, u32) {
    let (min, size) = window;
    let margin = size * 0.25;
    let lo = (min - margin).max(Vec2::ZERO);
    let hi = (min + size + margin).min(map);
    let per = (pixels / size.x.max(1.0)).min(1.0);
    let long = ((hi - lo).max_element() * per).min(4096.0);
    (Rect::from_min_max(egui::pos2(lo.x, lo.y), egui::pos2(hi.x, hi.y)), long.max(16.0) as u32)
}

/// How sharp (picture pixels a world pixel) a picture made as [`wanted`] asks for a view of
/// `window` shown `pixels` across is: the screen's, no more than the art's, and no more than its
/// 4,096 pixels a side leave. A picture as sharp as this is sharp enough: one asked for and made
/// is never asked for again while the view keeps still.
pub(crate) fn density(window: (Vec2, Vec2), pixels: f32, map: Vec2) -> f32 {
    let (area, across) = wanted(window, pixels, map);
    across as f32 / area.width().max(area.height()).max(1.0)
}

/// Whether a sharp picture of `area` covers a view showing `window` (world pixels).
pub(crate) fn covers(area: Rect, window: (Vec2, Vec2)) -> bool {
    let (min, size) = window;
    area.min.x <= min.x + 0.5 && area.min.y <= min.y + 0.5 && area.max.x >= min.x + size.x - 0.5 && area.max.y >= min.y + size.y - 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: Vec2 = Vec2::new(4000.0, 2000.0);

    /// A picture made as `wanted` asks is as sharp as `density` asks, however large the screen:
    /// on one 4,000 pixels across, the picture's 4,096-pixel side short of the screen's density,
    /// it is not asked for again and again while the view keeps still.
    #[test]
    fn a_picture_made_as_asked_is_sharp_enough() {
        let map = Vec2::new(8000.0, 8000.0);
        for (window, pixels) in [((Vec2::new(2000.0, 2000.0), Vec2::new(4000.0, 2250.0)), 4000.0), ((Vec2::new(1000.0, 500.0), Vec2::new(500.0, 250.0)), 1200.0), ((Vec2::new(100.0, 100.0), Vec2::new(900.0, 1600.0)), 1080.0)] {
            let (area, across) = wanted(window, pixels, map);
            // (As a picture of it is made: its long side `across`, its width over its ground's.)
            let width = if area.width() >= area.height() { across as f32 } else { across as f32 * area.width() / area.height() };
            let made = width / area.width();
            assert!(made >= density(window, pixels, map) * 0.99, "{window:?} on {pixels}: made {made}, wanted {}", density(window, pixels, map));
        }
        let capped = density((Vec2::new(2000.0, 2000.0), Vec2::new(4000.0, 2250.0)), 4000.0, map);
        assert!(capped < 0.8, "the cap leaves it short of the screen's: {capped}");
    }

    #[test]
    fn the_whole_map_at_first() {
        let view = View::default();
        assert!(view.whole());
        assert_eq!(view.window(MAP), (Vec2::ZERO, MAP));
    }

    /// The wheel zooms on the pointer: the ground under it stays under it.
    #[test]
    fn zooming_keeps_the_ground_under_the_pointer() {
        let mut view = View::default();
        let at = Vec2::new(1000.0, 500.0);
        let share = |view: &View| {
            let (min, size) = view.window(MAP);
            (at - min) / size
        };
        let before = share(&view);
        view.zoom_on(MAP, at, 2.0);
        assert_eq!(view.zoom, 2.0);
        assert!((share(&view) - before).length() < 1e-4, "{:?} against {before:?}", share(&view));
        view.zoom_on(MAP, at, 3.0);
        assert!((share(&view) - before).length() < 1e-4);
        assert_eq!(view.window(MAP).1, MAP / 6.0);
    }

    /// Never past the map: zoomed in near its edge, the window stays on it; never farther out than
    /// the whole map, nor closer than the most.
    #[test]
    fn the_view_stays_on_the_map() {
        let mut view = View::default();
        view.zoom_on(MAP, Vec2::new(10.0, 10.0), 4.0);
        let (min, size) = view.window(MAP);
        assert!(min.cmpge(Vec2::ZERO).all() && (min + size).cmple(MAP).all());
        view.pan(MAP, Vec2::new(-5000.0, -5000.0));
        assert_eq!(view.window(MAP).0, Vec2::ZERO);
        view.pan(MAP, Vec2::new(9000.0, 9000.0));
        assert_eq!(view.window(MAP).0 + view.window(MAP).1, MAP);
        view.zoom_on(MAP, Vec2::new(10.0, 10.0), 1000.0);
        assert_eq!(view.zoom, ZOOM_MOST);
        view.zoom_on(MAP, Vec2::new(10.0, 10.0), 0.0001);
        assert_eq!(view, View::default(), "all the way out is the whole map again");
    }

    /// The sharp picture wanted: the view and a margin round it, on the map, no larger in pixels
    /// than the ground it shows; and whether one covers the view.
    #[test]
    fn a_sharp_picture_covers_the_view_with_a_margin() {
        let window = (Vec2::new(1000.0, 500.0), Vec2::new(1000.0, 500.0));
        let (area, pixels) = wanted(window, 1800.0, MAP);
        assert_eq!(area, Rect::from_min_max(egui::pos2(750.0, 375.0), egui::pos2(2250.0, 1125.0)));
        assert_eq!(pixels, 1500, "no more pixels than world pixels");
        assert!(covers(area, window));
        assert!(!covers(area, (Vec2::new(2000.0, 500.0), Vec2::new(1000.0, 500.0))));
        let (edge, _) = wanted((Vec2::ZERO, Vec2::new(1000.0, 500.0)), 800.0, MAP);
        assert_eq!(edge.min, egui::pos2(0.0, 0.0), "kept on the map");
    }
}
