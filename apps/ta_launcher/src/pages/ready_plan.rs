//! Where everything of the Play page's first screen stands ([`super::ready`]): the title over the great screen, beside
//! that the battles to go on with, what the game starts with and PLAY, and under them the bays of the ways into the
//! game. Reckoned from the page's width and what is in sight of it alone, so that every size can be tried without
//! drawing one.
//!
//! Steel stands on the lines of what it frames: a frame's rect here is the line the middles of its conduits run along,
//! and the great screen's left one is the left edge of the page's words. The bolts reach over that ([`Plan::reach`]),
//! into the page's margin.

use egui::{Pos2, Rangef, Rect, Vec2, pos2, vec2};
use ta_ui::steel;

/// The ways into the game.
pub(super) const BAYS: usize = 6;
/// A page narrower than this has PLAY under the great screen, or before it; not beside it.
const STACKED: f32 = 480.0;
/// The bays stand in one row from this width on, three in a row from the next, else two.
const ONE_ROW: f32 = 640.0;
const THREES: f32 = 420.0;
/// The great screen is no lower than this, whatever hangs under it.
const LEAST: f32 = 116.0;
/// The tallest it is: from there on what is under the first screen comes up into sight.
const MOST: f32 = 560.0;
/// A page as low as this has no caption over the bays: the great screen is lower than that with it.
const CAPTIONED: f32 = 200.0;
/// What stands between it and the bays takes of its height where it stays as tall as this; else they go down for it.
/// (In a window of the launcher's own size the card of a new version leaves it 189 points where it warns in German,
/// French, Italian or Russian: a line more has room.)
const YIELDS: f32 = 176.0;

/// What the column beside the great screen may show, the most first: battles; the switch between TA's way and TA
/// Reborn's with so many lines of what the game starts with under it (it goes before any of them), or none of that, for a
/// battle that waits; and how tall the first battle's bay is with them at the least.
const SHOWS: [(usize, Option<usize>, f32); 16] = [
    (3, Some(5), 112.0), (3, Some(4), 104.0), (3, Some(3), 100.0),
    (2, Some(5), 112.0), (2, Some(4), 104.0), (2, Some(3), 72.0), (2, Some(2), 62.0), (2, Some(1), 54.0),
    (1, Some(5), 130.0), (1, Some(4), 84.0), (1, Some(3), 62.0), (1, Some(2), 54.0), (1, Some(1), 50.0), (1, Some(0), 44.0),
    (1, None, 44.0), (0, None, 0.0),
];
/// How tall a battle's bay is after the first: at the least, and with room to spare; and how tall the first is at the most.
const FURTHER: (f32, f32) = (54.0, 84.0);
const FIRST: f32 = 300.0;

/// What there is to show, and the room for it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Asked {
    /// The page's width, and how much of it is in sight from where all this begins.
    pub width: f32,
    pub sight: f32,
    /// The weight of the window's steel.
    pub weight: f32,
    /// The battles there are a press away, how many of them (the first) wait for the player, and the lines of what the
    /// game starts with. (The map of the day waits for nobody.)
    pub ways: usize,
    pub waiting: usize,
    pub lines: usize,
    /// How tall the bay at the great screen's foot is that tells what wants telling; 0 without one.
    pub told: f32,
    /// How tall what hangs under them is, and how far it is down (0 to 1).
    pub strip: f32,
    pub open: f32,
    /// How tall what stands between all this and the bays is (the card of a new version, its air with it); 0 without one.
    pub card: f32,
}

/// Where it all stands, from the page's upper left corner; the bays, from where their part begins.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Plan {
    pub weight: f32,
    pub reach: f32,
    /// The size of the title's letters, and the line they stand on.
    pub title: f32,
    pub line: f32,
    /// How large the captions are.
    pub caption: f32,
    /// The great screen, its foot's bay with it, and where that begins.
    pub screen: Rect,
    pub told: Option<f32>,
    /// The battles, in one frame; what the game starts with, the switch between TA's way and TA Reborn's at its head,
    /// a line so high; and PLAY, its button's own rect.
    pub ways: Vec<Rect>,
    pub table: Option<Rect>,
    pub switch: f32,
    pub lines: usize,
    pub pitch: f32,
    pub play: Rect,
    /// PLAY is beside the great screen, joined to it.
    pub beside: bool,
    /// Where what hangs under all this begins, and its part ends.
    pub hangs: f32,
    pub foot: f32,
    /// How far the caption over the bays is there (0 to 1), where their frame is under where their part begins, and how
    /// tall that is.
    pub captioned: f32,
    pub bays: Vec<Rect>,
    pub bays_tall: f32,
}

/// `a` to `b` as `x` goes from `from` to `to`.
fn between(x: f32, from: f32, to: f32, a: f32, b: f32) -> f32 { a + (b - a) * ((x - from) / (to - from)).clamp(0.0, 1.0) }

/// How tall the parts under one another are, with so much hanging between them.
#[derive(Clone, Copy, Debug)]
struct Tall {
    great: f32,
    /// The caption's room over the bays, and whether it is there (0 or 1).
    over: f32,
    captioned: f32,
    bay: f32,
}

impl Tall {
    fn mixed(self, other: Tall, t: f32) -> Tall {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Tall { great: mix(self.great, other.great), over: mix(self.over, other.over), captioned: mix(self.captioned, other.captioned), bay: mix(self.bay, other.bay) }
    }
}

impl Plan {
    pub(super) fn new(asked: &Asked) -> Plan {
        let Asked { width, sight, weight, .. } = *asked;
        let by = |a: f32, b: f32| between(weight, 0.62, 1.0, a, b);
        let reach = steel::reach(weight);
        let title = if sight < 450.0 { between(sight, 320.0, 450.0, 24.0, 28.0) } else { between(sight, 450.0, 704.0, 28.0, 46.0) + between(sight, 704.0, 1100.0, 0.0, 5.0) };
        let line = (3.0 + 0.74 * title).round();
        let head = (line + by(6.0, 10.0) + reach).round();
        let beside = width >= STACKED;
        // The column beside the great screen, and the space between them: each one's bolts, and a little more.
        let column = if !beside { width } else if width < 620.0 { (width * 0.42).clamp(200.0, 240.0) }
            else { (width * 0.308).clamp(between(width, 620.0, 760.0, 222.0, 250.0), 356.0) + between(width, 1156.0, 1500.0, 0.0, 44.0) }.round();
        let gap = (2.0 * reach + by(4.0, 11.0)).round();
        let screen = if beside { width - gap - column } else { width };
        let columns = if width >= ONE_ROW { BAYS } else if width >= THREES { 3 } else { 2 };
        let across = width / columns as f32;
        // What hangs there takes of both, once it is down: reckoned with it and without, and as far between the two as it
        // has come, so that nothing under it jumps.
        let hung = asked.strip + 2.0 * by(6.0, 9.0);
        let tall = |under: f32| tall(asked, head, screen, across, columns == BAYS, under);
        let card = if tall(asked.card + if asked.open > 0.0 { hung } else { 0.0 }).great >= YIELDS { asked.card } else { 0.0 };
        let tall = tall(card).mixed(tall(card + hung), asked.open.clamp(0.0, 1.0));
        let play = between(sight, 400.0, 700.0, 46.0, 58.0) + between(sight, 900.0, 1100.0, 0.0, 6.0);

        let mut plan = Plan {
            weight, reach, title, line, caption: by(11.5, 14.5), screen: Rect::NOTHING, told: None, ways: Vec::new(), table: None, switch: by(30.0, 38.0).round(), lines: 0,
            pitch: by(18.0, 22.0), play: Rect::NOTHING, beside, hangs: 0.0, foot: 0.0, captioned: tall.captioned, bays: Vec::new(), bays_tall: 0.0,
        };
        let foot = if beside { plan.side_by_side(asked, head, tall.great.round(), screen, screen + gap, play.round(), by) } else { plan.one_under_another(asked, head, tall.great.round(), play.round(), by) };
        if asked.told > 0.0 { plan.told = Some(plan.screen.max.y - asked.told); }
        plan.hangs = foot + reach + by(6.0, 9.0);
        plan.foot = foot + reach + (hung * asked.open.clamp(0.0, 1.0)).round();
        // The bays, under their caption.
        let top = tall.over.round() + reach;
        let bay = tall.bay.round();
        plan.bays = (0..BAYS).map(|k| {
            let (x, y) = ((k % columns) as f32, (k / columns) as f32);
            Rect::from_min_max(pos2((across * x).round(), top + bay * y), pos2((across * (x + 1.0)).round(), top + bay * (y + 1.0)))
        }).collect();
        plan.bays_tall = top + bay * BAYS.div_ceil(columns) as f32 + reach;
        plan
    }

    /// The great screen with the column beside it, as tall. Where the lowest of their conduits run.
    fn side_by_side(&mut self, asked: &Asked, head: f32, great: f32, screen: f32, left: f32, play: f32, by: impl Fn(f32, f32) -> f32) -> f32 {
        self.screen = Rect::from_min_size(pos2(0.0, head), vec2(screen, great));
        let right = asked.width;
        // PLAY's foot is on a line with the great screen's bolts.
        let foot = head + great + (0.7 * self.reach).round();
        self.play = Rect::from_min_max(pos2(left, foot - play), pos2(right, foot));
        // The battles from the top, the lines over PLAY: as much of both as there is the height for.
        let (over_play, over_table) = (by(16.0, 28.0).round(), (2.0 * self.reach + by(6.0, 14.0)).round());
        let room = self.play.min.y - over_play - head;
        let (pad, switch) = (by(9.0, 12.0).round(), self.switch);
        let table = |lines: usize, pitch: f32| switch + if lines == 0 { 0.0 } else { lines as f32 * pitch + pad };
        let pitch = self.pitch;
        let first = |ways: usize, lines: Option<usize>| room - lines.map_or(0.0, |lines| table(lines, pitch) + over_table) - ways.saturating_sub(1) as f32 * FURTHER.0;
        let fits = |&&(ways, lines, least): &&(usize, Option<usize>, f32)| ways <= lines.map_or(asked.waiting, |_| asked.ways) && lines.is_none_or(|lines| lines <= asked.lines) && first(ways, lines) >= least;
        let (ways, lines, _) = SHOWS.iter().find(fits).copied().unwrap_or((0, None, 0.0));
        // (No battle is known of, or one that has the room: the switch and the lines have the column to themselves.)
        let lines = if ways == 0 { (room >= switch).then(|| asked.lines.min(((room - switch - pad) / pitch).floor().max(0.0) as usize)) } else { lines };
        if let Some(lines) = lines {
            // (With room to spare, further apart.)
            let spare = if ways > 0 { first(ways, Some(lines)) - 230.0 } else { room - table(lines, pitch) };
            self.pitch += (spare / lines.max(1) as f32).clamp(0.0, 4.0).floor();
            self.lines = lines;
            self.table = Some(Rect::from_min_max(pos2(left, self.play.min.y - over_play - table(lines, self.pitch)), pos2(right, self.play.min.y - over_play)));
        }
        if ways > 0 {
            let room = self.table.map_or(self.play.min.y - over_play, |table| table.min.y - over_table) - head;
            let further = (room * 0.28).clamp(FURTHER.0, FURTHER.1).round();
            let first = (room - (ways - 1) as f32 * further).min(FIRST).round();
            let mut top = head;
            for k in 0..ways {
                let tall = if k == 0 { first } else { further };
                self.ways.push(Rect::from_min_max(pos2(left, top), pos2(right, top + tall)));
                top += tall;
            }
        }
        head + great
    }

    /// In a narrow page: the great screen where it leaves PLAY on the first screen, PLAY, and what else there is.
    fn one_under_another(&mut self, asked: &Asked, head: f32, great: f32, play: f32, by: impl Fn(f32, f32) -> f32) -> f32 {
        let apart = (2.0 * self.reach + by(4.0, 9.0)).round();
        let (width, least) = (asked.width, 70.0 + asked.told);
        let under = (self.reach + by(4.0, 9.0)).round();
        let mut top = head;
        let left = asked.sight - head - under - play;
        let screen = |top: f32, tall: f32| Rect::from_min_size(pos2(0.0, top), vec2(width, tall));
        let first = left >= least;
        if first {
            self.screen = screen(top, left.min(great).max(least).floor());
            top = self.screen.max.y + under;
        } else {
            // (PLAY's own steel ends at its edges.)
            top = (top - self.reach).round();
        }
        self.play = Rect::from_min_size(pos2(0.0, top), vec2(width, play));
        top = self.play.max.y + under;
        if !first {
            self.screen = screen(top, (width * 0.46).max(least).round());
            top = self.screen.max.y + apart;
        }
        let ways = asked.ways.min(3);
        for k in 0..ways {
            let tall = if k == 0 { 84.0 } else { FURTHER.0 };
            self.ways.push(screen(top, tall));
            top += tall;
        }
        if ways > 0 { top += apart; }
        self.lines = asked.lines;
        self.pitch = by(20.0, 24.0).round();
        let table = screen(top, self.switch + if asked.lines > 0 { asked.lines as f32 * self.pitch + by(9.0, 12.0).round() } else { 0.0 });
        self.table = Some(table);
        table.max.y
    }

    /// How large all of it is but the bays.
    pub(super) fn size(&self) -> Vec2 { vec2(self.screen.width().max(self.play.max.x), self.foot) }

    /// Where the left end of the conduits that join the great screen to the column is, and their right.
    pub(super) fn joints(&self) -> Option<(f32, f32)> { self.beside.then_some((self.screen.max.x, self.play.min.x)) }

    /// What hangs under all this hangs from the lowest of its conduits: from where to where that runs, and at what height.
    pub(super) fn hung_from(&self) -> Rangef { if self.beside { self.screen.x_range() } else { Rangef::new(0.0, self.size().x) } }

    /// Where the middle of the switch's own caption goes, over it: half-way from what stands there; beside a great screen
    /// with nothing over it, as high over it as the title's is over that. None where there is not the room for it.
    pub(super) fn over_switch(&self) -> Option<f32> {
        let table = self.table?;
        let half = steel::half(self.weight);
        let under = |rect: &&Rect| rect.max.y < table.min.y && rect.x_range().intersects(table.x_range());
        let over = self.ways.iter().chain([&self.screen, &self.play]).filter(under).map(|rect| rect.max.y).reduce(f32::max);
        match over {
            Some(over) => (table.min.y - over - 2.0 * half >= self.caption * 0.72 + 8.0).then_some((over + table.min.y) / 2.0),
            None => Some(table.min.y - (self.screen.min.y - self.line) - 9.0 * self.weight),
        }
    }

    pub(super) fn foot_line(&self) -> f32 { self.ways.iter().chain(&self.table).chain([&self.screen]).map(|rect| rect.max.y).fold(0.0, f32::max) }

    /// The middle of the line a caption over `rect` has: as the title's.
    pub(super) fn over(&self, rect: Rect) -> Pos2 { pos2(rect.min.x + 4.0, self.line) }
}

fn tall(asked: &Asked, head: f32, screen: f32, across: f32, one_row: bool, hung: f32) -> Tall {
    let by = |a: f32, b: f32| between(asked.weight, 0.62, 1.0, a, b);
    let reach = steel::reach(asked.weight);
    let most = (screen / 1.5).clamp(LEAST, MOST);
    if !one_row {
        // (The bays are under the first screen, or for the most part: they are as tall as suits them.)
        let great = (asked.sight - head - reach - hung).clamp(LEAST, most.max(LEAST));
        return Tall { great, over: by(24.0, 34.0), captioned: 1.0, bay: (across * 0.62).clamp(84.0, 124.0) };
    }
    let share = |captioned: bool| {
        let over = if captioned { by(24.0, 34.0) } else { by(6.0, 10.0) };
        let free = asked.sight - head - 3.0 * reach - over - hung;
        let bay = (free * 0.31).clamp(88.0, 176.0);
        Tall { great: (free - bay).max(LEAST), over, captioned: if captioned { 1.0 } else { 0.0 }, bay }
    };
    let mut tall = share(true);
    if tall.great < CAPTIONED { tall = share(false); }
    if tall.great > most {
        tall.bay = (tall.bay + tall.great - most).min(204.0);
        tall.great = most;
    }
    tall
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pages of windows from the smallest there is, the interface twice as large, to a 4K one: width, what is in
    /// sight, and the steel's weight.
    fn pages() -> impl Iterator<Item = (f32, f32, f32)> {
        let ours = [(388.0, 148.0), (545.0, 248.0), (665.0, 328.0), (878.0, 388.0), (858.0, 448.0), (808.0, 548.0), (920.0, 628.0), (1156.0, 704.0), (1600.0, 900.0), (1600.0, 1244.0), (1600.0, 1960.0)];
        let others = (0..14).flat_map(|w| (0..12).map(move |h| (300.0 + 100.0 * w as f32, 140.0 + 100.0 * h as f32)));
        ours.into_iter().chain(others).flat_map(|(w, h)| [0.62, 0.74, 0.86, 1.0].map(|k| (w, h, k)))
    }

    fn asked() -> impl Iterator<Item = Asked> {
        pages().flat_map(|(width, sight, weight)| {
            (0..5).flat_map(move |ways| [(0.0, 0.0), (44.0, 0.0), (88.0, 1.0), (0.0, 1.0), (60.0, 0.5)].map(move |(told, open)| Asked { width, sight, weight, ways, waiting: ways / 2, lines: 4 + ways % 2, told, strip: 46.0, open, card: 0.0 }))
        })
    }

    /// Nothing stands over anything else, bolts and all, nor outside the page.
    #[test]
    fn nothing_stands_over_anything_else() {
        for asked in asked() {
            let plan = Plan::new(&asked);
            // (The steel of two frames may pass each other by half of what their bolts reach.)
            let steel = |rect: Rect| rect.expand(plan.reach * 0.5);
            let mut parts = vec![("the great screen", steel(plan.screen)), ("PLAY", plan.play)];
            if let Some(ways) = plan.ways.iter().copied().reduce(Rect::union) { parts.push(("the battles", steel(ways))); }
            parts.extend(plan.table.map(|table| ("the lines", steel(table))));
            let page = Rect::from_min_max(pos2(-plan.reach, plan.line), pos2(asked.width + plan.reach, plan.foot));
            for (k, (name, rect)) in parts.iter().enumerate() {
                assert!(page.contains_rect(*rect), "{name} {rect:?} outside {page:?}: {asked:?}");
                assert!(rect.width() > 60.0 && rect.height() > 30.0, "{name} {rect:?}: {asked:?}");
                for (other, at) in &parts[..k] {
                    assert!(!rect.intersects(*at), "{name} {rect:?} over {other} {at:?}: {asked:?}");
                }
            }
            for pair in plan.ways.windows(2) { assert_eq!(pair[0].max.y, pair[1].min.y, "one frame: {asked:?}"); }
            if let Some(told) = plan.told { assert!(told - plan.screen.min.y >= 25.0, "a strip of the land over what is told: {asked:?} {plan:?}"); }
            for (k, bay) in plan.bays.iter().enumerate() {
                assert!(bay.min.x >= 0.0 && bay.max.x <= asked.width + 0.5 && bay.min.y >= plan.reach && bay.max.y + plan.reach <= plan.bays_tall + 0.5, "{bay:?}: {asked:?}");
                assert!(bay.width() >= 100.0 && bay.height() >= 84.0, "{bay:?}: {asked:?}");
                for other in &plan.bays[..k] { assert!(!bay.shrink(0.5).intersects(other.shrink(0.5)), "{asked:?}"); }
            }
        }
    }

    /// The switch between TA's way and TA Reborn's is there in every window the launcher has: over PLAY, beside the great
    /// screen, or under them in a narrow page. Only a battle that waits for the player goes before it, where there is not the height for
    /// both: less than 350 points of the page, 450 with something told on the great screen and more hanging under it, or a
    /// column beside a great screen that is hardly wider than itself.
    #[test]
    fn the_switch_is_there_in_every_window() {
        for asked in asked() {
            let plan = Plan::new(&asked);
            let low = if asked.told > 0.0 || asked.open > 0.0 { 450.0 } else { 350.0 };
            let Some(table) = plan.table else {
                assert!(asked.waiting > 0 && (asked.sight < low || asked.width < 540.0), "no switch: {asked:?}");
                continue;
            };
            assert!(table.height() >= plan.switch, "{table:?}: {asked:?}");
            if plan.beside { assert!(table.min.y + plan.switch < plan.play.min.y && table.min.x == plan.play.min.x, "{asked:?}"); }
        }
        // (The window the launcher opens in with its interface at 150%.)
        assert!(Plan::new(&Asked { width: 665.0, sight: 328.0, weight: 0.62, ways: 1, waiting: 1, lines: 4, told: 0.0, strip: 46.0, open: 0.0, card: 0.0 }).table.is_some());
    }

    /// PLAY is whole on the first screen, and the bays with it where they stand in one row, whatever is told or hangs
    /// there: down to a page 380 points high.
    #[test]
    fn the_first_screen_has_play_and_the_ways_into_the_game() {
        for asked in asked().filter(|asked| asked.sight >= 148.0) {
            let plan = Plan::new(&asked);
            if asked.sight >= 330.0 || asked.told == 0.0 && asked.open == 0.0 {
                assert!(plan.play.max.y <= asked.sight, "PLAY {:?} under the fold: {asked:?}", plan.play);
            }
            if asked.width >= ONE_ROW && asked.sight >= 380.0 {
                let foot = plan.foot + plan.bays[0].max.y;
                assert!(foot <= asked.sight + 1.0, "the bays end at {foot}: {asked:?}");
            }
        }
    }

    /// As what hangs there comes down, a frame at a time, nothing under it jumps.
    #[test]
    fn nothing_jumps_as_the_strip_comes_down() {
        for (width, sight, weight) in pages() {
            let at = |open: f32| Plan::new(&Asked { width, sight, weight, ways: 2, waiting: 1, lines: 4, told: 0.0, strip: 52.0, open, card: 0.0 });
            let mut was = at(0.0);
            for step in 1..=13 {
                let plan = at(step as f32 / 13.0);
                let top = |plan: &Plan| plan.foot + plan.bays[0].min.y;
                assert!((top(&plan) - top(&was)).abs() < 24.0, "{width} × {sight}: {} to {}", top(&was), top(&plan));
                assert!((plan.play.min.y - was.play.min.y).abs() < 14.0 && (plan.screen.max.y - was.screen.max.y).abs() < 14.0, "{width} × {sight}");
                was = plan;
            }
        }
    }

    /// A new version's card stands between the first screen and the bays, which stay in sight under it wherever the great
    /// screen is still as tall as [`YIELDS`] then; in a window lower than that they go down for it, and all the rest is
    /// as it was without. The windows from the default one on have the room.
    #[test]
    fn a_new_versions_card_leaves_the_bays_in_sight() {
        for asked in asked().filter(|asked| asked.width >= ONE_ROW) {
            for card in [64.0, 100.0, 140.0] {
                let (with, without) = (Plan::new(&Asked { card, ..asked }), Plan::new(&asked));
                let foot = with.foot + card + with.bays[0].max.y;
                if foot <= asked.sight + 1.0 {
                    assert!(with.screen.height() >= YIELDS - 1.0, "{} for the great screen: {asked:?}, {card}", with.screen.height());
                } else {
                    assert_eq!(with, without, "{asked:?}, {card}");
                    assert!(without.screen.height() < YIELDS + card + 1.0, "there was room: the bays end at {foot}: {asked:?}, {card}");
                }
            }
        }
        for (width, sight, weight) in [(808.0, 548.0, 0.74), (920.0, 628.0, 0.86), (1156.0, 704.0, 1.0), (1600.0, 1244.0, 1.0)] {
            let plan = Plan::new(&Asked { width, sight, weight, ways: 2, waiting: 1, lines: 4, told: 0.0, strip: 0.0, open: 0.0, card: 100.0 });
            assert!(plan.foot + 100.0 + plan.bays[0].max.y <= sight + 1.0, "{width} × {sight}: {plan:?}");
        }
    }

    #[test]
    #[ignore = "prints where everything stands"]
    fn measures() {
        for (name, width, sight, weight) in [("1600x900", 1156.0, 704.0, 1.0), ("1280x800", 920.0, 628.0, 0.86), ("1120x720", 808.0, 548.0, 0.74), ("940x600", 858.0, 448.0, 0.62), ("960x540", 878.0, 388.0, 0.62), ("747x480", 665.0, 328.0, 0.62), ("627x400", 545.0, 248.0, 0.62), ("470x300", 388.0, 148.0, 0.62), ("2560x1440", 1600.0, 1244.0, 1.0), ("1920x1080", 1476.0, 884.0, 1.0)] {
            for (ways, told, open) in [(1, 0.0, 0.0), (2, 0.0, 0.0), (3, 0.0, 0.0), (3, 88.0, 1.0)] {
                let plan = Plan::new(&Asked { width, sight, weight, ways, waiting: 0, lines: 4, told, strip: 46.0, open, card: 0.0 });
                println!("{name} ways {ways} told {told} open {open}: title {:.0} at {:.0}; screen {:.0}x{:.0} from {:.0}; ways {:?}; lines {} of {:.0} in {:?}; play {:.0}x{:.0} to {:.0}; foot {:.0}; captioned {:.0}; bays {:.0}x{:.0} to {:.0} of {sight:.0}",
                    plan.title, plan.line, plan.screen.width(), plan.screen.height(), plan.screen.min.y, plan.ways.iter().map(|way| way.height()).collect::<Vec<_>>(), plan.lines, plan.pitch, plan.table.map(|table| table.height()), plan.play.width(), plan.play.height(), plan.play.max.y, plan.foot, plan.captioned, plan.bays[0].width(), plan.bays[0].height(), plan.foot + plan.bays[5].max.y);
            }
        }
    }

    /// The pages of the windows people have: how much the column shows in each of them.
    #[test]
    fn the_column_shows_what_there_is_the_height_for() {
        let shows = |width, sight, weight, ways| {
            let plan = Plan::new(&Asked { width, sight, weight, ways, waiting: 0, lines: 4, told: 0.0, strip: 0.0, open: 0.0, card: 0.0 });
            assert!(plan.table.is_some_and(|table| table.height() >= plan.switch), "the switch: {width} × {sight}");
            (plan.ways.len(), plan.lines, plan.captioned > 0.5)
        };
        assert_eq!(shows(1156.0, 704.0, 1.0, 1), (1, 4, true), "1600 × 900");
        assert_eq!(shows(1156.0, 704.0, 1.0, 2), (2, 3, true));
        assert_eq!(shows(920.0, 628.0, 0.86, 2), (2, 3, true), "1280 × 800");
        assert_eq!(shows(808.0, 548.0, 0.74, 2), (2, 2, true), "1120 × 720");
        assert_eq!(shows(858.0, 448.0, 0.62, 2), (2, 1, true), "940 × 600");
        assert_eq!(shows(858.0, 448.0, 0.62, 1), (1, 3, true));
        assert_eq!(shows(1600.0, 1244.0, 1.0, 4), (3, 4, true), "2560 × 1440");
        assert!(shows(878.0, 388.0, 0.62, 2).0 >= 1, "1920 × 1080 at twice the size");
    }
}
