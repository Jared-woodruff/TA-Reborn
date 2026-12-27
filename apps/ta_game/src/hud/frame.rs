//! Where the battle's interface stands, in TA's own arrangement: a column down the window's left edge, with the map at its
//! head, what the selection can build or be told under it and the chosen unit on a screen at its foot; and beside it, over
//! and under the battlefield, a bar with the stores and one that says of what is chosen how it stands. The steel between
//! them and the battlefield is one run of conduit. Nothing here stands on the battlefield itself.

use egui::{Rect, pos2, vec2};
use ta_ui::steel;

/// The steel round the battlefield: the weight of the conduits over and under it, and of the one down the column's edge,
/// the heavier; and how thick each is.
pub(super) const ROWS: f32 = 0.74;
pub(super) const POST: f32 = 0.86;
pub(super) fn pipe(weight: f32) -> f32 {
    (steel::CONDUIT * steel::made_at(weight)).round()
}

/// What the column's own parts keep from its edges, and from each other.
pub(super) const EDGE: f32 = 7.0;
pub(super) const GAP: f32 = 6.0;

/// The weight of the frames in the column (the map's, the chosen unit's).
pub(super) const FRAMES: f32 = 0.62;

/// How tall the bar over the battlefield is, its conduit with it, and the one under it.
pub(super) const BAR: f32 = 42.0;
pub(super) const FOOT: f32 = 34.0;

/// The plates that turn the column from the orders to what can be built.
const SWITCH: f32 = 24.0;
/// A row of the build menu's tabs, and how many rows they take.
const TAB: f32 = 21.0;
/// The space between two plates, side by side or one over the other.
pub(super) const SEAM: f32 = 4.0;
/// The builder's or the factory's queue over the chosen unit's screen.
const QUEUE: f32 = 34.0;
/// The lowest a plate with an order's word may be: where there is no room for that, the small plates stand in their place.
const WORD_LEAST: f32 = 17.0;

/// What the interface has to show this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Asked {
    /// The map's shape: its height over its width.
    pub aspect: f32,
    /// Something is chosen; it can be given orders (a spectator's cannot).
    pub chosen: bool,
    pub orders: bool,
    /// It builds something, and that is what the column shows; the rows its tabs take.
    pub building: bool,
    pub tabs: usize,
    /// It has a queue to show.
    pub queue: bool,
    /// Its standing orders, a row each, and its orders in words, two to a row.
    pub stances: usize,
    pub words: usize,
}

/// Where each part stands (what is not there has no place).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    /// The column, the window's whole height, its conduit with it; the bars over and under the battlefield,
    /// theirs with them; and the battlefield's own room.
    pub column: Rect,
    pub bar: Rect,
    pub foot: Rect,
    pub view: Rect,
    /// In the column: the map's frame, and the glass in it that the map stands on.
    pub map: Rect,
    pub glass: Rect,
    /// ORDERS and BUILD.
    pub switch: Option<Rect>,
    /// Shown while it builds: the tabs, the pictures, and the orders as small plates under them (those in a window too
    /// low for their words as well).
    pub tabs: Option<Rect>,
    pub build: Option<Rect>,
    pub icons: Option<Rect>,
    /// Shown otherwise: the standing orders, and at the foot the orders in words.
    pub stances: Option<Rect>,
    pub words: Option<Rect>,
    /// The queue's strip, and the chosen unit's screen.
    pub queue: Option<Rect>,
    pub chosen: Option<Rect>,
    /// What is left of the wall, where the side's sign stands.
    pub wall: Rect,
}

/// How wide the column is on `screen`: as the window's shape lets it be, a sixth of it at the most, and
/// in a small window as wide as the build menu's smallest pictures are four abreast.
pub(super) fn column_width(screen: Rect) -> f32 {
    (screen.width() * 0.165).min(screen.height() * 0.295).clamp(204.0, 288.0).round()
}

/// How far a frame's glass stands inside its rectangle.
pub(super) fn inset() -> f32 {
    (steel::reach(FRAMES) + steel::half(FRAMES)).round()
}

/// How tall a plate with an order's word is, and one of the small ones with its picture.
pub(super) fn word_height(screen: Rect) -> f32 {
    (screen.height() * 0.0385).round().clamp(22.0, 34.0)
}

/// How tall the chosen unit's screen is: lower while the column shows what a builder builds, whose pictures take the room.
fn chosen_height(screen: Rect, building: bool) -> f32 {
    if building { (screen.height() * 0.15).round().clamp(92.0, 156.0) } else { (screen.height() * 0.185).round().clamp(104.0, 190.0) }
}

/// The battlefield's own room on `screen`: beside the column, between the two bars.
pub(super) fn view(screen: Rect) -> Rect {
    Rect::from_min_max(screen.min + vec2(column_width(screen), BAR), screen.max - vec2(0.0, FOOT))
}

/// What is left of the column, parts being taken from its head and from its foot.
struct Room(Rect);

impl Room {
    fn down(&mut self, high: f32, gap: f32) -> Rect {
        let part = self.0.with_max_y(self.0.top() + high);
        self.0.min.y = (part.bottom() + gap).min(self.0.bottom());
        part
    }

    fn up(&mut self, high: f32, gap: f32) -> Rect {
        let part = self.0.with_min_y(self.0.bottom() - high);
        self.0.max.y = (part.top() - gap).max(self.0.top());
        part
    }
}

impl Frame {
    pub(super) fn of(screen: Rect, asked: &Asked) -> Frame {
        let view = view(screen);
        let column = screen.with_max_x(view.left());
        let bar = Rect::from_min_max(pos2(view.left(), screen.top()), view.right_top());
        let foot = Rect::from_min_max(view.left_bottom(), screen.max);
        // The column's parts, from its head and from its foot; what is between them is the wall's.
        let mut left = Room(Rect::from_min_max(pos2(column.left() + EDGE, column.top() + EDGE), pos2(column.right() - pipe(POST) - EDGE, column.bottom() - EDGE)));
        let across = left.0.width();
        // The map: as wide as the column, unless it is taller than wide; then as tall as that lets it be.
        let aspect = asked.aspect.clamp(0.2, 5.0);
        // (And no taller than a low window lets it be, whatever is chosen: it stays as it is.)
        let (wide, tall) = (across - 2.0 * inset(), across.min((screen.height() * 0.262).round()) - 2.0 * inset());
        let picture = if wide * aspect > tall { vec2((tall / aspect).round(), tall) } else { vec2(wide, (wide * aspect).round()) };
        let map = left.down(picture.y + 2.0 * inset(), GAP);
        let glass = Rect::from_center_size(map.center(), picture);
        let switch = asked.orders.then(|| left.down(SWITCH, GAP));
        let chosen = asked.chosen.then(|| left.up(chosen_height(screen, asked.building), GAP));
        // The orders in words: a row to each of the standing orders, two of the others to a row, all of one height, as
        // tall as what is left lets them be. In a low window the queue, which is BUILD's, makes room for them; and where
        // they would still be too low to read, they are the small plates BUILD has.
        let in_words = asked.orders && !asked.building;
        let rows = [asked.stances, asked.words.div_ceil(2)];
        let tall = |room: f32| ((room + 2.0 * SEAM - GAP) / rows.iter().sum::<usize>().max(1) as f32 - SEAM).floor().min(word_height(screen));
        let small = in_words && tall(left.0.height()) < WORD_LEAST;
        let queue = (asked.queue && (!in_words || small || tall(left.0.height() - QUEUE - GAP) >= WORD_LEAST)).then(|| left.up(QUEUE, GAP));
        let (mut tabs, mut icons, mut stances, mut words) = (None, None, None, None);
        if asked.building {
            tabs = (asked.tabs > 0).then(|| left.down(asked.tabs as f32 * (TAB + SEAM) - SEAM, SEAM));
            icons = asked.orders.then(|| left.up(icons_height(across, (screen.height() * 0.0375).round().max(24.0)), GAP));
        } else if small {
            icons = Some(left.up(icons_height(across, f32::INFINITY), GAP));
        } else if in_words {
            let tall = tall(left.0.height());
            let [standing, given] = rows.map(|rows| (rows > 0).then(|| rows as f32 * (tall + SEAM) - SEAM));
            stances = standing.map(|high| left.down(high, GAP));
            words = given.map(|high| left.up(high, GAP));
        }
        let wall = left.0;
        let build = asked.building.then_some(wall);
        Frame { column, bar, foot, view, map, glass, switch, tabs, build, icons, stances, words, queue, chosen, wall }
    }
}

/// How tall the orders are as small plates in the column's width, each no taller than `most`: two lines of six, and the
/// standing orders' line. (Under what a builder builds they are lower than they are wide in a low window: the height is
/// the pictures'.)
fn icons_height(across: f32, most: f32) -> f32 {
    let side = ((across + SEAM) / 6.0 - SEAM).floor().min(most);
    (3.0 * (side + SEAM) - SEAM + GAP).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: [(f32, f32); 9] = [(1280.0, 720.0), (1024.0, 576.0), (1120.0, 700.0), (1024.0, 768.0), (1680.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1080.0), (853.0, 480.0)];

    fn screen(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
    }

    fn parts(f: &Frame) -> Vec<(&'static str, Rect)> {
        let named = [("switch", f.switch), ("tabs", f.tabs), ("build", f.build), ("icons", f.icons), ("stances", f.stances), ("words", f.words), ("queue", f.queue), ("chosen", f.chosen)];
        std::iter::once(("map", f.map)).chain(named.into_iter().filter_map(|(name, rect)| Some((name, rect?)))).collect()
    }

    fn asked(aspect: f32) -> [(&'static str, Asked); 8] {
        let bare = Asked { aspect, ..Asked::default() };
        let army = Asked { chosen: true, orders: true, stances: 3, words: 8, ..bare };
        let builder = Asked { stances: 4, words: 12, queue: true, ..army };
        [
            ("nothing chosen", bare),
            ("watched", Asked { chosen: true, ..bare }),
            ("an army", army),
            ("a Commander's orders", Asked { stances: 5, words: 13, ..builder }),
            ("every order there is", Asked { stances: 7, words: 18, ..builder }),
            ("a builder's orders", builder),
            ("a builder's menu", Asked { building: true, tabs: 2, ..builder }),
            ("a factory's menu", Asked { building: true, tabs: 1, ..builder }),
        ]
    }

    /// The bars and the column share the window out between them, the battlefield in the middle.
    #[test]
    fn the_battlefield_has_the_rest_of_the_window() {
        for (w, h) in WINDOWS {
            let f = Frame::of(screen(w, h), &asked(1.0)[2].1);
            assert_eq!((f.column.left(), f.column.height()), (0.0, h));
            assert_eq!(f.view, Rect::from_min_max(pos2(f.column.right(), f.bar.bottom()), pos2(w, f.foot.top())));
            assert!(f.view.width() > w * 0.76, "{w}x{h}: the column is {} wide", f.column.width());
            assert!(f.view.height() > h * 0.83, "{w}x{h}: {}", f.view.height());
        }
    }

    /// Whatever is chosen, on a map of any shape, the column's parts keep inside it and off each other.
    #[test]
    fn the_columns_parts_keep_apart() {
        for (w, h) in WINDOWS.into_iter().chain([(1067.0, 600.0), (1138.0, 640.0), (1067.0, 667.0)]) {
            for aspect in [0.5, 1.0, 2.0] {
                for (what, asked) in asked(aspect) {
                    let f = Frame::of(screen(w, h), &asked);
                    let parts = parts(&f);
                    for (i, (name, rect)) in parts.iter().enumerate() {
                        assert!(rect.is_positive() && f.column.contains_rect(*rect), "{w}x{h}, {aspect}, {what}: {name} at {rect:?}");
                        for (other, at) in &parts[i + 1..] {
                            assert!(!rect.shrink(0.5).intersects(at.shrink(0.5)), "{w}x{h}, {aspect}, {what}: {name} {rect:?} over {other} {at:?}");
                        }
                    }
                }
            }
        }
    }

    /// A selection's orders stand in words, on plates of one height that are tall enough to read, as long as the window
    /// lets them: a Commander's in every window but the lowest, with its queue under them in the usual one. In a window
    /// too low for that they are small plates, in a block as large as the column is wide.
    #[test]
    fn the_orders_are_in_words_where_there_is_room() {
        for (w, h) in WINDOWS.into_iter().chain([(1067.0, 600.0), (1138.0, 640.0), (1067.0, 667.0)]) {
            for (what, asked) in asked(1.0).into_iter().filter(|(_, asked)| asked.orders && !asked.building) {
                let f = Frame::of(screen(w, h), &asked);
                let Some((stances, words)) = f.stances.zip(f.words) else {
                    assert!(f.icons.is_some_and(|icons| icons.height() >= 90.0) && f.stances.is_none() && f.words.is_none(), "{w}x{h}, {what}: {f:?}");
                    assert!(h < 500.0 || asked.words > 13 && h < 720.0, "{w}x{h}, {what}: no words");
                    continue;
                };
                let high = |room: Rect, rows: usize| (room.height() + SEAM) / rows as f32 - SEAM;
                let [standing, given] = [high(stances, asked.stances), high(words, asked.words.div_ceil(2))];
                assert!(f.icons.is_none() && (standing - given).abs() < 0.01 && given >= WORD_LEAST && given <= word_height(screen(w, h)), "{w}x{h}, {what}: {standing} and {given}");
                assert!(h < 720.0 || asked.words > 13 || given >= 20.0 && f.queue.is_some() == asked.queue, "{w}x{h}, {what}: {given}, {:?}", f.queue);
            }
        }
    }

    /// The map keeps its shape, inside its frame, and is as large as the column lets it be.
    #[test]
    fn the_map_keeps_its_shape() {
        for (w, h) in WINDOWS {
            for aspect in [0.4, 1.0, 1.7] {
                let f = Frame::of(screen(w, h), &Asked { aspect, ..Asked::default() });
                assert!((f.glass.height() / f.glass.width() - aspect).abs() < 0.03, "{w}x{h}: {:?} for {aspect}", f.glass);
                assert!(f.map.contains_rect(f.glass));
                // (As wide as the column, or as tall as the window lets it be.)
                let tallest = f.map.width().min((h * 0.262).round()) - 2.0 * inset();
                assert!(f.glass.width() >= f.map.width() - 2.0 * inset() - 1.0 || f.glass.height() >= tallest - 1.0, "{w}x{h}, {aspect}: {:?}", f.glass);
            }
        }
    }

    /// A builder's pictures have the room for three rows and more at the least, on a square map too, and a
    /// factory's, with a row of tabs less, still more.
    #[test]
    fn a_builders_pictures_have_room() {
        for (w, h) in [(1280.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0), (1680.0, 720.0)] {
            let [.., builder, factory] = asked(1.0);
            let tall = |asked: &Asked| Frame::of(screen(w, h), asked).build.unwrap().height();
            assert!(tall(&builder.1) >= 0.23 * h, "{w}x{h}: {}", tall(&builder.1));
            assert!(tall(&factory.1) >= tall(&builder.1) + TAB, "{w}x{h}: {}", tall(&factory.1));
        }
        // On a small screen a constructor's eleven at once, four abreast (a laptop's 1366 by 768, a handheld's 1280 by 800);
        // in the smallest window at its usual size, two rows over the pager.
        for (w, h, rows) in [(1138.0, 640.0, 3.0), (1067.0, 667.0, 3.0), (1067.0, 600.0, 2.0)] {
            let room = Frame::of(screen(w, h), &asked(1.0)[6].1).build.unwrap();
            let (across, tall) = super::super::deck::pictures(4, rows as usize, rows < 3.0);
            assert!(room.width() >= across && room.height() >= tall, "{w}x{h}: {room:?} for {across} by {tall}");
        }
    }
}
