//! Where everything of a battle's result stands: the great word with the victor's sign standing out of the wall beside
//! it, and the line that says where it was; under them the screen with everyone's figures, and beside that the one with
//! what the battle did for the career, over the ways on. Worked out without drawing any of it, so that every window and
//! every number of players is tried in the tests.

use egui::{Rect, Vec2, pos2, vec2};
use ta_ui::screen::{Screen, by};
use ta_ui::steel;

/// The least room the page is laid out for (points): a smaller window shows it smaller.
pub(crate) const LEAST: Vec2 = vec2(1000.0, 580.0);
/// How many figures there are of each player.
pub(super) const FIGURES: usize = 5;
/// Where their columns begin, as shares of the screen's width; who they are of stands before the first.
const COLUMNS: [f32; FIGURES] = [0.390, 0.516, 0.638, 0.758, 0.880];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    /// How heavy the steel is, .62 in the smallest window to 1.
    pub weight: f32,
    /// The room of the great word: its letters stand on the foot of it, from its left on.
    pub word: Rect,
    /// Where it comes up before the wall is down: in the middle of the battlefield.
    pub first: Rect,
    /// The victor's sign in the wall.
    pub sign: Rect,
    /// The line under the word stands on the foot of this.
    pub line: Rect,
    /// The screen with everyone's figures.
    pub told: Screen,
    /// What it shows over its strip, whichever page of it that is.
    pub page: Rect,
    pub headings: Rect,
    /// The rows, from the first to the last, each `row` high.
    pub rows: Rect,
    pub row: f32,
    /// What there is to say of the battle, under them.
    pub words: Rect,
    /// The choice of its pages, along its foot.
    pub strip: Rect,
    /// Where its dividers run: under the headings, under the rows, over the strip.
    pub dividers: [f32; 3],
    pub career: Screen,
    /// The career's rank and what it won, over a divider at the foot of this.
    pub rank: Rect,
    /// What else there is to tell of it.
    pub earned: Rect,
    /// The best unit and the key moments: beside each other, a divider between them.
    pub best: Rect,
    pub moments: Rect,
    pub great: Rect,
    /// The other ways on, two to a row; the last alone on its row where there is an odd number of them.
    pub ways: Vec<Rect>,
}

impl Plan {
    /// The page in `window` for so many `rows` of figures and `others` ways on besides the main one.
    pub fn of(window: Rect, rows: usize, others: usize) -> Plan {
        let weight = (window.width() / 1600.0).min(window.height() / 900.0).clamp(0.62, 1.0);
        let by = |small, large| by(weight, small, large);
        let (half, rib) = (steel::half(weight), steel::rib_half(weight));
        let count = rows.max(1) as f32;

        // The block it all stands in, and its two columns.
        let wide = (window.width() - 2.0 * by(40.0, 99.0)).min(window.height() * 1.75).min(1800.0).round();
        let left = (window.center().x - wide / 2.0).round();
        let right = left + wide;
        let across = (wide * 0.301).clamp(by(262.0, 380.0), 470.0).round();
        let beside = right - across;
        let told_right = beside - by(36.0, 58.0).round();

        // How high the two screens are: as the rows want it, and the career's with the ways on under it; what the window
        // leaves under the word at most.
        let (over, under) = (by(24.0, 72.0), by(28.0, 62.0));
        let room = window.height() - over - under;
        let (line, clear) = (by(33.0, 56.0).round(), by(15.0, 19.0).round());
        let (great, way) = (by(46.0, 72.0).round(), by(28.0, 44.0).round());
        let (between, under_great, over_great) = (by(9.0, 16.0).round(), by(12.0, 28.0).round(), by(16.0, 38.0).round());
        let below = others.div_ceil(2) as f32;
        let ways = if below > 0.0 { under_great + below * way + (below - 1.0) * between } else { 0.0 };
        let (rank, earned) = (by(88.0, 131.0).round(), by(91.0, 110.0));
        let (headings, words, strip) = (by(24.0, 40.0).round(), by(28.0, 78.0), by(33.0, 46.0).round());
        let fixed = 2.0 * half + 6.0 * rib + headings + strip;
        let tallest = by(40.0, 61.5);
        let wanted = (fixed + words + count * tallest).max(rank + earned + 2.0 * (half + rib) + over_great + great + ways).max(by(330.0, 424.0));
        // (The word gives some of its room where they need it.)
        let word = (room - line - clear - wanted).clamp(by(110.0, 184.0), by(120.0, 222.0)).round();
        let high = wanted.min(room - word - line - clear).floor();
        let row = ((high - fixed - words) / count).min(tallest);

        // From the top down, in the middle of what room there is.
        let top = (window.min.y + over + (room - word - line - clear - high) / 2.0).round();
        let line = Rect::from_min_max(pos2(left + by(3.0, 6.0), top + word), pos2(told_right, top + word + line));
        let path_top = line.max.y + clear;
        let foot = path_top + high;
        let told = Screen { path: Rect::from_min_max(pos2(left, path_top), pos2(told_right, foot)), weight };
        let view = told.view();
        let bay = |from: f32, to: f32| Rect::from_min_max(pos2(view.min.x, from), pos2(view.max.x, to));
        let headings = bay(view.min.y, view.min.y + headings);
        let rows = bay(headings.max.y + 2.0 * rib, headings.max.y + 2.0 * rib + count * row);
        let strip = bay(view.max.y - strip, view.max.y);
        let words = bay(rows.max.y + 2.0 * rib, strip.min.y - 2.0 * rib);

        // The career's screen over the ways on, whose foot is level with the other screen's.
        let ground = foot + half;
        let great_top = ground - ways - great;
        let great = Rect::from_min_max(pos2(beside, great_top), pos2(right, great_top + great));
        let career = Screen { path: Rect::from_min_max(pos2(beside, path_top), pos2(right, great_top - over_great)), weight };
        let within = career.view();
        let rank = Rect::from_min_max(within.min, pos2(within.max.x, (within.min.y + rank).min(within.max.y)));
        let earned = Rect::from_min_max(pos2(within.min.x, (rank.max.y + 2.0 * rib).min(within.max.y)), within.max);
        let half_way = ((across - ta_ui::screen::between(weight)) / 2.0).floor();
        let ways = (0..others)
            .map(|k| {
                let y = great.max.y + under_great + (k / 2) as f32 * (way + between);
                let (from, wide) = if k + 1 == others && k % 2 == 0 { (beside, across) } else if k % 2 == 0 { (beside, half_way) } else { (right - half_way, half_way) };
                Rect::from_min_size(pos2(from, y), vec2(wide, way))
            })
            .collect();

        // The word from the outer edge of the screen under it, as far as the sign; the sign over the other column.
        let word = Rect::from_min_max(pos2(left - steel::reach(weight), top), pos2(beside - by(2.0, 8.0), top + word));
        let middle = word.center().y;
        let side = (word.height() * 1.36).min(2.0 * (middle - window.min.y - 3.0)).min(across);
        let sign = Rect::from_center_size(pos2(career.path.center().x, middle), Vec2::splat(side));
        let first = Rect::from_center_size(pos2(window.center().x, window.min.y + window.height() * 0.44), vec2((window.width() * 0.74).min(1500.0), word.height() * 1.42));
        let page = bay(view.min.y, strip.min.y - 2.0 * rib);
        let between = (page.min.x + page.width() * 0.36).round();
        Plan {
            weight, word, first, sign, line, told, page,
            best: page.with_max_x(between - rib).shrink2(vec2(by(9.0, 20.0), by(8.0, 16.0))),
            moments: page.with_min_x(between + rib),
            dividers: [headings.max.y + rib, rows.max.y + rib, strip.min.y - rib],
            headings, rows, row, words, strip, career, rank, earned, great, ways,
        }
    }

    /// Where the divider between the best unit and the key moments runs.
    pub fn between(&self) -> f32 {
        self.moments.min.x - steel::rib_half(self.weight)
    }

    /// Row `k` of the figures.
    pub fn row(&self, k: usize) -> Rect {
        Rect::from_min_size(pos2(self.rows.min.x, self.rows.min.y + k as f32 * self.row), vec2(self.rows.width(), self.row))
    }

    /// Where column `k` of the figures begins, and how much room it has.
    pub fn column(&self, k: usize) -> (f32, f32) {
        let at = |share: f32| self.told.path.min.x + share * self.told.path.width();
        let from = at(COLUMNS[k]);
        let to = COLUMNS.get(k + 1).map_or(self.rows.max.x, |next| at(*next));
        (from.round(), to - from - by(self.weight, 7.0, 12.0))
    }

    /// The name's colour, the sign beside it and the name: where each begins, from the screen's edge on.
    pub fn name(&self) -> [f32; 3] {
        let from = self.rows.min.x;
        [from + by(self.weight, 7.0, 15.0), from + by(self.weight, 18.0, 34.0), from + by(self.weight, 44.0, 83.0)]
    }

    /// Whether what became of a player stands under the name; else beside it.
    pub fn told_under(&self) -> bool {
        self.row >= by(self.weight, 33.0, 44.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows from the smallest the page is laid out for to the largest there are, wide ones and high ones.
    pub(in crate::result) const WINDOWS: [(f32, f32); 16] = [
        (1000.0, 580.0), (1067.0, 600.0), (1067.0, 667.0), (1138.0, 640.0), (1280.0, 720.0), (1280.0, 800.0), (1333.0, 1000.0), (1366.0, 768.0),
        (1600.0, 900.0), (1707.0, 960.0), (1920.0, 1080.0), (1920.0, 1200.0), (2293.0, 960.0), (2560.0, 1440.0), (3840.0, 2160.0), (1080.0, 1920.0),
    ];

    fn plans() -> impl Iterator<Item = (Rect, usize, usize, Plan)> {
        WINDOWS.into_iter().flat_map(|(w, h)| {
            let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
            [1, 2, 3, 4, 6, 8, 10, 12].into_iter().flat_map(move |rows| (0..=4).map(move |others| (window, rows, others, Plan::of(window, rows, others))))
        })
    }

    /// Everything the page has, by its name: the screens with the steel round them.
    fn parts(plan: &Plan) -> Vec<(String, Rect)> {
        let steel = |screen: &Screen| screen.path.expand(steel::half(screen.weight));
        let line = Rect::from_min_max(pos2(plan.line.min.x, plan.line.max.y - 14.0), plan.line.max);
        let mut parts = vec![("the word".to_string(), plan.word), ("the line".into(), line), ("the figures".into(), steel(&plan.told)), ("the career".into(), steel(&plan.career)), ("the way on".into(), plan.great)];
        parts.extend(plan.ways.iter().enumerate().map(|(k, way)| (format!("way {k}"), *way)));
        parts
    }

    /// In every window, with any number of players and ways on, all of it is in the window, with nothing over anything
    /// else, and the sign stands clear of the word.
    #[test]
    fn everything_has_its_place() {
        for (window, rows, others, plan) in plans() {
            let of = format!("in {window:?} with {rows} rows and {others} other ways");
            let parts = parts(&plan);
            for (k, (name, rect)) in parts.iter().enumerate() {
                assert!(window.shrink(16.0).contains_rect(*rect), "{name} at {rect:?} {of}");
                assert!(rect.is_positive(), "{name} at {rect:?} {of}");
                for (other, at) in &parts[k + 1..] {
                    assert!(!rect.shrink(0.5).intersects(at.shrink(0.5)), "{name} at {rect:?} is clear of {other} at {at:?} {of}");
                }
            }
            assert!(window.contains_rect(plan.sign) && plan.sign.max.y < plan.career.path.min.y, "the sign at {:?} {of}", plan.sign);
            assert!(window.contains_rect(plan.first), "the word at first at {:?} {of}", plan.first);
            assert_eq!(plan.ways.len(), others);
        }
    }

    /// Nothing is too small to read or to press.
    #[test]
    fn everything_has_room() {
        for (window, rows, others, plan) in plans() {
            let of = format!("in {window:?} with {rows} rows and {others} other ways");
            assert!(plan.row >= 21.0, "rows of {} {of}", plan.row);
            assert!(plan.words.height() >= 27.0, "{} for what there is to say {of}", plan.words.height());
            assert!(plan.strip.height() >= 32.0, "the strip {of}");
            assert!(plan.page.height() >= 200.0 && plan.page.width() >= 560.0, "a page of {:?} {of}", plan.page.size());
            assert!(plan.rank.height() >= 87.0 && plan.earned.height() >= 88.0, "{} for the rank, {} for what was earned {of}", plan.rank.height(), plan.earned.height());
            assert!(plan.great.height() >= 46.0 && plan.great.width() >= 262.0, "the way on {of}");
            assert!(plan.ways.iter().all(|way| way.height() >= 28.0 && way.width() >= 120.0), "the other ways {of}");
            assert!(plan.word.height() >= 108.0 && plan.word.width() >= 600.0, "a word of {:?} {of}", plan.word.size());
            for k in 0..FIGURES {
                assert!(plan.column(k).1 >= 58.0, "column {k} of {:?} {of}", plan.column(k));
            }
            assert!(plan.column(0).0 - plan.name()[2] >= 165.0, "a name of {} {of}", plan.column(0).0 - plan.name()[2]);
        }
    }

    /// The screen holds what it shows, one bay under the other, a divider between them; its last row ends where the words
    /// begin.
    #[test]
    fn the_screen_holds_its_bays() {
        for (window, rows, others, plan) in plans() {
            let of = format!("in {window:?} with {rows} rows and {others} other ways");
            let (view, rib) = (plan.told.view(), steel::rib_half(plan.weight));
            let bays = [plan.headings, plan.rows, plan.words, plan.strip];
            assert!(bays.iter().all(|bay| view.expand(0.1).contains_rect(*bay)), "{bays:?} {of}");
            for (two, divider) in bays.windows(2).zip(plan.dividers) {
                assert!((two[0].max.y + rib - divider).abs() < 0.1 && (two[1].min.y - rib - divider).abs() < 0.1, "{two:?} and {divider} {of}");
            }
            assert!((plan.row(rows - 1).max.y - plan.rows.max.y).abs() < 0.1);
            assert!((plan.great.max.y.max(plan.ways.iter().map(|way| way.max.y).fold(0.0, f32::max)) - plan.told.path.max.y - steel::half(plan.weight)).abs() <= 1.5, "both columns end alike {of}");
        }
    }

    /// In season its two screens are dressed, in every window; what lies on them is clear of the word and the line over them,
    /// of the ways on and of what the screens say.
    #[test]
    fn what_lies_on_its_steel_is_clear_of_its_words() {
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        for seasonal_theme in [ta_config::SeasonalTheme::Christmas, ta_config::SeasonalTheme::NewYear, ta_config::SeasonalTheme::Halloween] {
            let settings = ta_config::Launcher { seasonal_theme, ..Default::default() };
            for (w, h) in WINDOWS {
                let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
                for (rows, others) in [(2, 1), (4, 3), (12, 4)] {
                    let plan = Plan::of(window, rows, others);
                    let shown = |time: f64| {
                        let input = egui::RawInput { screen_rect: Some(window), time: Some(time), max_texture_side: Some(8192), ..Default::default() };
                        let mut output = ctx.run_ui(input, |ui| {
                            ta_ui::seasonal::begin(ui.ctx(), &settings, false);
                            plan.told.steel(ui, |_| {});
                            plan.career.steel(ui, |_| {});
                            ta_ui::seasonal::way_on(ui.painter(), plan.great);
                        });
                        output.textures_delta.clear();
                        ta_ui::seasonal::hangs(&ctx, &output.shapes)
                    };
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                    while { shown(1.0); !ta_ui::seasonal::idle(&ctx) } {
                        assert!(std::time::Instant::now() < until, "the season never comes");
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    let hung = shown(2.0);
                    let of = format!("{seasonal_theme:?} in {window:?} with {rows} rows and {others} other ways");
                    // The line under the word, down to where a letter goes under it.
                    let line = Rect::from_min_max(pos2(plan.line.min.x, plan.line.min.y), pos2(plan.line.max.x, plan.line.max.y - by(plan.weight, 5.0, 9.0) + 0.24 * by(plan.weight, 13.5, 17.0)));
                    let great = plan.great.with_min_y(plan.great.min.y + 0.3 * plan.great.height());
                    let mut clear = vec![("the word", plan.word), ("the line", line), ("the headings", plan.headings), ("the rank", plan.rank), ("the page", plan.page), ("what was earned", plan.earned), ("the way on", great)];
                    clear.extend(plan.ways.iter().map(|way| ("a way on", *way)));
                    assert!(hung.len() >= 4, "{of}: {hung:?}");
                    for (part, at) in &hung {
                        for (name, rect) in &clear { assert!(!at.shrink(0.6).intersects(*rect), "{of}: {part} at {at:?} over {name} at {rect:?}"); }
                    }
                }
            }
        }
    }

    /// The last way on, where there is an odd number of them, has a row to itself (a page's name fits there); two share
    /// theirs.
    #[test]
    fn an_odd_way_has_a_row_to_itself() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0));
        for others in 1..=4 {
            let plan = Plan::of(window, 4, others);
            let whole = plan.great.width();
            for (k, way) in plan.ways.iter().enumerate() {
                let alone = k + 1 == others && others % 2 == 1;
                assert_eq!(way.width() == whole, alone, "way {k} of {others}");
            }
        }
    }
}
