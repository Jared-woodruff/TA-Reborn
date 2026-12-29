//! Where everything of the skirmish's page stands: the table of players under its headings, the battlefield under that
//! beside what there is to tell of it, and at the right the rules, one plate under the other, over the ways on. Worked
//! out without drawing any of it, so that every window and every number of players is tried in the tests.

use egui::{Rect, Vec2, pos2, vec2};
use ta_ui::screen::{self, Screen, by};
use ta_ui::steel;

/// The least room the page is laid out for (points): a smaller window shows it smaller.
pub(super) const LEAST: Vec2 = vec2(1000.0, 580.0);
/// How many plates there are for the rules, the mutators' the last of them.
pub(super) const RULES: usize = 8;
/// How many columns the table has.
pub(super) const COLUMNS: usize = 8;

/// The table's columns, as shares of its width: who plays, the side, the colour, the team; how well a computer player
/// plays, its character and its bonus; and the cross that takes it away.
const SHARES: [f32; COLUMNS] = [0.256, 0.138, 0.092, 0.084, 0.140, 0.150, 0.098, 0.042];

#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    /// How heavy the steel is, .62 in the smallest window to 1.
    pub weight: f32,
    /// The page's name: its capitals stand in this, from its left on.
    pub title: Rect,
    /// The line the headings over the table stand on.
    pub headings: f32,
    pub table: Screen,
    /// The edges of the table's columns.
    pub cuts: [f32; COLUMNS + 1],
    /// The rows, from the table's first to its last, each `row` high.
    pub rows: Rect,
    pub row: f32,
    /// The table's foot, under its rows.
    pub strip: Rect,
    /// The line over the battlefield its name stands on, and where that begins, clear of the rings.
    pub named: egui::Pos2,
    pub map: Screen,
    pub told: Screen,
    /// CHANGE MAP and ANY MAP, side by side.
    pub maps: Rect,
    /// The line the rules' heading stands on, and their plates.
    pub ruled: f32,
    pub rules: [Rect; RULES],
    /// BACK and LOAD, side by side.
    pub ways: Rect,
    pub start: Rect,
    /// The player's side in the wall.
    pub sign: Rect,
    /// The conduit between the table and the plates.
    pub upright: f32,
}

/// The most players there are to a battle: rows in the table.
const MOST: f32 = 10.0;

/// Where the page has words straight on the menus' wall in `window`, however many play: its name and the headings over the
/// table; the battlefield's name, wherever a longer table or a shorter one leaves it; the rules' heading.
pub fn on_the_wall(window: Rect) -> Vec<Rect> {
    let (few, many) = (Plan::of(window, 1.0), Plan::of(window, MOST));
    let letters = by(few.weight, 15.0, 21.0);
    vec![
        Rect::from_min_max(few.title.min - vec2(4.0, 4.0), pos2(few.title.max.x, few.table.path.min.y)),
        Rect::from_min_max(pos2(few.named.x, few.named.y - letters), pos2(few.table.path.max.x, many.named.y + 6.0)),
        Rect::from_min_max(pos2(few.rules[0].min.x, few.ruled - letters), pos2(few.rules[0].max.x, few.rules[0].min.y)),
    ]
}

impl Plan {
    /// The page in `window` with `rows` rows in its table (between two whole numbers while one is coming in or going).
    pub fn of(window: Rect, rows: f32) -> Plan {
        let weight = (window.width() / 1600.0).min(window.height() / 900.0).clamp(0.62, 1.0);
        let by = |small, large| by(weight, small, large);
        let half = steel::half(weight);

        // The block it all stands in, in the middle of a window wider or taller than it is good for.
        let wide = (window.width() - 2.0 * by(40.0, 99.0)).min(window.height() * 1.75).min(1800.0).round();
        let (over, under) = (by(28.0, 60.0), by(28.0, 64.0));
        let room = window.height() - over - under;
        let high = room.min(wide * 0.8);
        let left = (window.center().x - wide / 2.0).round();
        let top = (window.min.y + over + (room - high) / 2.0).round();
        let (right, foot) = (left + wide, (top + high).round());

        // At the right: the ways on from the foot up, and the rules in what is left over them.
        let across = by(244.0, 370.0).max(wide * 0.235).min(420.0).round();
        let gap = by(44.0, 128.0).round();
        let beside = right - across;
        let title = Rect::from_min_max(pos2(left, top), pos2(beside - gap, top + by(27.0, 45.0)));
        let start = Rect::from_min_max(pos2(beside, foot - by(48.0, 78.0).round()), pos2(right, foot));
        let ways = {
            let foot = start.min.y - by(10.0, 28.0).round();
            Rect::from_min_max(pos2(beside, foot - by(28.0, 44.0).round()), pos2(right, foot))
        };
        let (first, last) = ((title.max.y + by(9.0, 15.0)).round(), ways.min.y - by(12.0, 36.0));
        let apart = by(7.0, 11.0);
        let plate = ((last - first - (RULES - 1) as f32 * apart) / RULES as f32).min(84.0).floor();
        let step = ((last - first - plate) / (RULES - 1) as f32).min(plate + 26.0);
        let rules = std::array::from_fn(|k| Rect::from_min_size(pos2(beside, (first + k as f32 * step).round()), vec2(across, plate)));

        // The table: as many rows as there are starts, each as high as leaves the battlefield its room.
        let headings = (title.max.y + by(22.0, 46.0)).round();
        let table_top = (headings + by(9.0, 14.0)).round();
        let table_right = beside - gap;
        let (pad, strip) = (half + by(3.0, 5.0), by(30.0, 44.0).round());
        let hung = by(42.0, 66.0).round();
        let row = ((foot - half - table_top - hung - by(172.0, 250.0) - strip - 2.0 * pad) / rows.max(1.0)).clamp(by(22.0, 34.0), by(30.0, 43.2));
        let (width, first_row) = (table_right - left, table_top + pad);
        let rows = Rect::from_min_max(pos2(left, first_row), pos2(table_right, first_row + rows * row));
        let strip = Rect::from_min_max(pos2(left, rows.max.y), pos2(table_right, rows.max.y + strip));
        let table = Screen { path: Rect::from_min_max(pos2(left, table_top), pos2(table_right, strip.max.y + pad)), weight };
        let mut cuts = [left; COLUMNS + 1];
        for (k, share) in SHARES.iter().enumerate() {
            cuts[k + 1] = cuts[k] + share * width;
        }
        cuts[COLUMNS] = table_right;

        // The battlefield, what is told of it beside it, and the way to another under that.
        let map_top = table.path.max.y + hung;
        let map_foot = foot - half;
        let told_least = (width * 0.36).max(by(230.0, 325.0));
        let map_across = ((map_foot - map_top) * 1.42).min(width - screen::apart(weight) - told_least).round();
        let map = Screen { path: Rect::from_min_max(pos2(left, map_top), pos2(left + map_across, map_foot)), weight };
        let told_left = map.path.max.x + screen::apart(weight);
        let maps = Rect::from_min_max(pos2(told_left, foot - by(28.0, 42.0).round()), pos2(table_right, foot));
        let told = Screen { path: Rect::from_min_max(pos2(told_left, map_top), pos2(table_right, maps.min.y - by(20.0, 36.0).round())), weight };

        // The sign, clear of the headings and of the plates.
        let sign = (150.0 * weight).min(headings - 14.0 - window.min.y);
        let sign = Rect::from_center_size(pos2((table_right + 38.0 * weight).min(beside - sign / 2.0 - 2.0), title.center().y.max(window.min.y + sign / 2.0)), Vec2::splat(sign));
        Plan {
            weight, title, headings, table, cuts, rows, row, strip,
            named: pos2(left + by(92.0, 138.0), (map_top - steel::reach(weight) - by(1.5, 2.0)).round()),
            map, told, maps, ruled: title.max.y, rules, ways, start, sign,
            upright: (table_right + gap * 0.53).round(),
        }
    }

    /// With the ways to another map `across` wide together, as their words need it, where they were narrower: the
    /// battlefield beside them gives the room, as far as it has any to give.
    pub fn with_ways(mut self, across: f32) -> Plan {
        let spare = self.map.path.width() - by(self.weight, 250.0, 380.0);
        let more = (across - self.maps.width()).min(spare).max(0.0).ceil();
        self.map.path.max.x -= more;
        self.told.path.min.x -= more;
        self.maps.min.x -= more;
        self
    }

    /// Row `k` of the table.
    pub fn row(&self, k: usize) -> Rect {
        Rect::from_min_size(pos2(self.rows.min.x, self.rows.min.y + k as f32 * self.row), vec2(self.rows.width(), self.row))
    }

    /// Row `k` from column `from` to column `to`, inside the conduits at its sides.
    pub fn cell(&self, k: usize, from: usize, to: usize) -> Rect {
        let rib = steel::rib_half(self.weight);
        let edge = |at: usize| if at == 0 || at == COLUMNS { steel::half(self.weight) } else { rib };
        let row = self.row(k);
        Rect::from_min_max(pos2(self.cuts[from] + edge(from), row.min.y), pos2(self.cuts[to] - edge(to), row.max.y))
    }

    /// How far words stand in from the edge of a cell.
    pub fn inset(&self) -> f32 {
        by(self.weight, 8.0, 12.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows from the smallest the page is laid out for to the largest there are, wide ones and high ones.
    const WINDOWS: [(f32, f32); 16] = [
        (1000.0, 580.0), (1067.0, 600.0), (1067.0, 667.0), (1138.0, 640.0), (1280.0, 720.0), (1280.0, 800.0), (1333.0, 1000.0), (1366.0, 768.0),
        (1600.0, 900.0), (1707.0, 960.0), (1920.0, 1080.0), (1920.0, 1200.0), (2293.0, 960.0), (2560.0, 1440.0), (3840.0, 2160.0), (1080.0, 1920.0),
    ];

    fn plans() -> impl Iterator<Item = (Rect, f32, Plan)> {
        WINDOWS.into_iter().flat_map(|(w, h)| {
            let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
            // (As they are, and with words as long as any language has them on the ways to another map.)
            [1.0, 2.0, 3.0, 3.4, 4.0, 5.0, 6.0, 7.5, 8.0, 9.0, 10.0].into_iter().flat_map(move |rows| [0.0, 420.0].map(|across| (window, rows, Plan::of(window, rows).with_ways(across))))
        })
    }

    /// Everything the page has, by its name: the screens with the steel round them.
    fn parts(plan: &Plan) -> Vec<(String, Rect)> {
        let steel = |screen: &Screen| screen.path.expand(steel::half(screen.weight));
        let headings = Rect::from_min_max(pos2(plan.rows.min.x, plan.headings - 10.0), pos2(plan.rows.max.x, plan.headings));
        let named = Rect::from_min_max(pos2(plan.named.x, plan.named.y - 11.0), pos2(plan.rows.max.x, plan.named.y));
        let mut parts = vec![
            ("the title".to_string(), plan.title), ("the headings".into(), headings), ("the table".into(), steel(&plan.table)), ("the battlefield's name".into(), named),
            ("the battlefield".into(), steel(&plan.map)), ("what is told of it".into(), steel(&plan.told)), ("another map".into(), plan.maps),
            ("the ways".into(), plan.ways), ("START".into(), plan.start),
        ];
        parts.extend(plan.rules.iter().enumerate().map(|(k, rule)| (format!("rule {k}"), *rule)));
        parts
    }

    /// In every window and with any number of players all of it is in the window, with nothing over anything else.
    #[test]
    fn everything_has_its_place() {
        for (window, rows, plan) in plans() {
            let parts = parts(&plan);
            for (k, (name, rect)) in parts.iter().enumerate() {
                assert!(window.shrink(20.0).contains_rect(*rect), "{name} at {rect:?} is in {window:?} with {rows} rows");
                for (other, at) in &parts[k + 1..] {
                    assert!(!rect.shrink(0.5).intersects(at.shrink(0.5)), "{name} at {rect:?} is clear of {other} at {at:?} in {window:?} with {rows} rows");
                }
            }
            assert!(!plan.sign.intersects(plan.rules[0]) || plan.sign.max.x <= plan.rules[0].min.x + 1.0, "the sign at {:?} is clear of the plates in {window:?}", plan.sign);
        }
    }

    /// The menus' wall has no seam through the page's words, however many play.
    #[test]
    fn the_wall_is_whole_behind_its_words() {
        let ctx = egui::Context::default();
        ta_ui::title::set_pages(&ctx, on_the_wall);
        let mut through = 0;
        for (window, rows, plan) in plans() {
            let stands = ta_ui::title::stands(&ctx, window);
            let words = parts(&plan).into_iter().filter(|(name, _)| ["the title", "the headings", "the battlefield's name"].contains(&name.as_str())).map(|(_, rect)| rect);
            let ruled = Rect::from_min_max(pos2(plan.rules[0].min.x, plan.ruled - 11.0), pos2(plan.rules[0].max.x, plan.ruled));
            for words in words.chain([ruled]) {
                assert!(!stands.ends_across(window, words), "a seam through {words:?} in {window:?} with {rows} rows");
                through += usize::from(ta_ui::hall::Stands::default().ends_across(window, words));
            }
        }
        assert!(through > 20, "and one that knows nothing of them has: {through}");
    }

    /// Nothing is too small to read or to press: rows, plates, buttons, the battlefield.
    #[test]
    fn everything_has_room() {
        for (window, rows, plan) in plans() {
            let of = format!("in {window:?} with {rows} rows");
            assert!(plan.row >= 22.0, "rows of {} {of}", plan.row);
            assert!(plan.rules.iter().all(|r| r.height() >= 40.0 && r.width() >= 240.0), "plates of {:?} {of}", plan.rules[0].size());
            assert!(plan.map.view().height() >= 136.0 && plan.map.view().width() >= 180.0, "a battlefield of {:?} {of}", plan.map.view().size());
            assert!(plan.told.view().height() >= 84.0 && plan.told.view().width() >= 220.0, "{:?} to tell of it {of}", plan.told.view().size());
            assert!(plan.start.height() >= 48.0 && plan.ways.height() >= 28.0 && plan.maps.height() >= 28.0, "the buttons {of}");
            assert!(plan.strip.height() >= 30.0, "the strip {of}");
        }
    }

    /// The table holds its rows and its strip, its columns go from one side of it to the other, and the plates stand one
    /// under the other alike far apart.
    #[test]
    fn the_table_holds_its_rows() {
        for (window, rows, plan) in plans() {
            let view = plan.table.view();
            assert!(view.contains_rect(Rect::from_x_y_ranges(view.x_range(), plan.rows.y_range())) && plan.strip.max.y <= view.max.y, "{rows} rows in {window:?}");
            assert!((plan.rows.height() - rows * plan.row).abs() < 0.1);
            assert!(plan.cuts.windows(2).all(|c| c[1] - c[0] >= 26.0), "columns {:?} in {window:?}", plan.cuts);
            assert_eq!((plan.cuts[0], plan.cuts[COLUMNS]), (plan.table.path.min.x, plan.table.path.max.x));
            let steps: Vec<f32> = plan.rules.windows(2).map(|r| r[1].min.y - r[0].min.y).collect();
            assert!(steps.iter().all(|s| (s - steps[0]).abs() <= 1.0), "{steps:?} in {window:?}");
        }
        assert!((SHARES.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }

    /// The fewer play, the more there is to see of the battlefield; and one more row moves nothing by a jump.
    #[test]
    fn the_battlefield_takes_what_the_table_leaves() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0));
        let (two, ten) = (Plan::of(window, 2.0), Plan::of(window, 10.0));
        assert!(two.map.path.area() > 1.8 * ten.map.path.area());
        let (a, b) = (Plan::of(window, 3.0), Plan::of(window, 3.01));
        assert!((a.map.path.min.y - b.map.path.min.y).abs() < 2.0);
        assert_eq!(a.start, b.start);
        // (Longer words on the ways to another map take of it what they need, and no more than it can give.)
        let wider = two.with_ways(two.maps.width() + 40.0);
        assert_eq!((wider.maps.width(), wider.map.path.width()), (two.maps.width() + 40.0, two.map.path.width() - 40.0));
        assert_eq!(wider.told.path.min.x - wider.map.path.max.x, two.told.path.min.x - two.map.path.max.x);
        assert!(two.with_ways(9_000.0).map.path.width() > 240.0);
    }
}
