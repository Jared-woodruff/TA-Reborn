//! Where the companion screen's plates stand: the map as large as the page leaves it, beside the
//! plates or over them, and the plates in columns, each as tall as what it holds. Laid out from
//! the page's size, the map's shape and what each plate would hold alone, so that the rules can
//! be tried on every screen.
//!
//! * A map beside its plates (the page wide for its shape): two columns of plates at the least,
//!   as many more as the room a tall map leaves (Rock Alley's, Ice Scream's: a third); room left
//!   under a wide one takes a plate of its own.
//! * A map across the top (a portrait screen, a 5:4 one, a map as wide as Shore to Shore's): the
//!   columns under it, and room left beside it a plate of its own.
//!
//! Whichever shows the map the larger (beside, where the two are alike).

use egui::{Rect, pos2, vec2};

/// Points between plates and inside them (the thin conduit round each among those).
pub(in crate::hud) const GAP: f32 = 7.0;
pub(in crate::hud) const PAD: f32 = 12.0;
/// The narrowest a column of plates is.
pub(in crate::hud) const COLUMN_LEAST: f32 = 230.0;
/// The least the plates under a map across the top have, and their least share of the page.
const BELOW_LEAST: f32 = 300.0;
const BELOW_SHARE: f32 = 0.3;
/// The least room under a map beside the plates (or beside one across the top) worth a plate: the
/// events' heading and three of them.
const UNDER_LEAST: f32 = 96.0;
/// The plates' least share of a wide page (on a large screen the map does not take it all).
const PLATES_SHARE: f32 = 0.3;
/// The smallest map worth drawing beside the plates.
const MAP_LEAST: f32 = 120.0;
/// How much larger the map across the top must be before it is chosen over beside the plates.
const TOP_BETTER: f32 = 1.05;

/// What the page shows in a plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::hud) enum Plate {
    /// The players head to head (watching).
    Players,
    Economy,
    Forces,
    Production,
    /// Our allies (a team game).
    Allies,
    Events,
    /// The battle's result and its statistics.
    Result,
}

/// What a plate would hold: the least it can be drawn in (shorter, it scrolls or leaves parts
/// out), what it holds whole, and whether it can use more than that (a list, charts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::hud) struct Want {
    pub plate: Plate,
    pub least: f32,
    pub whole: f32,
    pub grows: bool,
}

impl Want {
    pub fn new(plate: Plate, least: f32, whole: f32, grows: bool) -> Want {
        Want { plate, least: least.min(whole), whole, grows }
    }
}

/// Where the page's parts stand.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::hud) struct Regions {
    /// The map's place: the map in its frame, as large as fits keeping its shape, and its legend under it.
    pub map: Rect,
    /// The columns of plates: beside the map, as tall as the page; or under it, across the page.
    pub columns: Vec<Rect>,
    /// Room under a map beside the columns, as wide as its plate.
    pub under: Option<Rect>,
    /// Room beside a map across the top, as tall as its plate.
    pub beside: Option<Rect>,
}

/// What the map's place takes round the map itself: its frame, and under that its legend (`legend` points).
pub(in crate::hud) fn chrome(legend: f32) -> egui::Vec2 {
    let frame = 2.0 * crate::hud::frame::inset();
    vec2(frame, frame + legend)
}

/// The page's parts on `page` (points) for a map of shape `aspect` (its height over its width),
/// its plate's `chrome` round it ([`chrome`]), with up to `most_columns` columns of plates.
pub(in crate::hud) fn regions(page: Rect, aspect: f32, chrome: egui::Vec2, most_columns: usize) -> Regions {
    let aspect = aspect.clamp(0.1, 10.0);
    let most = most_columns.max(1);
    match (beside_the_plates(page, aspect, chrome, most), across_the_top(page, aspect, chrome, most)) {
        (Some((side, a)), Some((top, b))) => {
            if b > a * TOP_BETTER {
                top
            } else {
                side
            }
        }
        (Some((side, _)), None) => side,
        (None, Some((top, _))) => top,
        // (A page smaller than any screen: the map at the left, a column at the right.)
        (None, None) => {
            let width = (page.width() - COLUMN_LEAST - GAP).max(page.width() * 0.4);
            let map = Rect::from_min_size(page.min, vec2(width, page.height()));
            let column = Rect::from_min_max(pos2(map.right() + GAP, page.top()), page.max);
            Regions { map, columns: vec![column], under: None, beside: None }
        }
    }
}

/// The map at the left, as large as two columns of plates (one on a narrow page) and their share
/// of a wide page leave it; the columns in the rest. With the map's picture's area.
fn beside_the_plates(page: Rect, aspect: f32, chrome: egui::Vec2, most: usize) -> Option<(Regions, f32)> {
    let least_columns = if page.width() >= 2.0 * COLUMN_LEAST + 2.0 * GAP + MAP_LEAST + chrome.x { 2 } else { 1 };
    let plates = (least_columns as f32 * (COLUMN_LEAST + GAP) - GAP).max(page.width() * PLATES_SHARE);
    let width = (page.width() - plates - GAP - chrome.x).min((page.height() - chrome.y) / aspect).floor();
    if width < MAP_LEAST {
        return None;
    }
    // (As tall as the page where what it leaves under it is worth no plate: the slack under the
    // map, over its legend.)
    let tall = (width * aspect + chrome.y).ceil();
    let plate = vec2(width + chrome.x, if page.height() - tall - GAP < UNDER_LEAST { page.height() } else { tall });
    let map = Rect::from_min_size(page.min, plate);
    let rest = page.width() - plate.x - GAP;
    let n = (((rest + GAP) / (COLUMN_LEAST + GAP)).floor() as usize).clamp(least_columns.min(most), most);
    let columns = split(Rect::from_min_max(pos2(map.right() + GAP, page.top()), page.max), n);
    let under = (page.height() - plate.y - GAP >= UNDER_LEAST).then(|| Rect::from_min_max(pos2(page.left(), map.bottom() + GAP), pos2(map.right(), page.bottom())));
    Some((Regions { map, columns, under, beside: None }, width * width * aspect))
}

/// The map across the top, as large as it may be with the plates' least under it; the columns
/// under it, across the page; room beside a map narrower than the page a plate of its own. With
/// the map's picture's area.
fn across_the_top(page: Rect, aspect: f32, chrome: egui::Vec2, most: usize) -> Option<(Regions, f32)> {
    let below = BELOW_LEAST.max(page.height() * BELOW_SHARE);
    let width = (page.width() - chrome.x).min((page.height() - below - GAP - chrome.y) / aspect).floor();
    if width < MAP_LEAST {
        return None;
    }
    let tall = (width * aspect + chrome.y).ceil();
    let spare = page.width() - (width + chrome.x) - GAP;
    let (map, beside) = if spare >= COLUMN_LEAST {
        let map = Rect::from_min_size(page.min, vec2(width + chrome.x, tall));
        (map, Some(Rect::from_min_max(pos2(map.right() + GAP, page.top()), pos2(page.right(), map.bottom()))))
    } else {
        (Rect::from_min_size(page.min, vec2(page.width(), tall)), None)
    };
    let n = (((page.width() + GAP) / (COLUMN_LEAST + GAP)).floor() as usize).clamp(1, most);
    let columns = split(Rect::from_min_max(pos2(page.left(), map.bottom() + GAP), page.max), n);
    Some((Regions { map, columns, under: None, beside }, width * width * aspect))
}

/// `room` in `n` columns side by side, the gaps between them.
fn split(room: Rect, n: usize) -> Vec<Rect> {
    let n = n.max(1);
    let width = ((room.width() - GAP * (n - 1) as f32) / n as f32).floor();
    (0..n)
        .map(|k| {
            let left = room.left() + k as f32 * (width + GAP);
            // (The last to the edge: what the rounding left.)
            let right = if k + 1 == n { room.right() } else { left + width };
            Rect::from_min_max(pos2(left, room.top()), pos2(right, room.bottom()))
        })
        .collect()
}

/// How the page is being looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::hud) enum Mode {
    /// The player's battle.
    Playing,
    /// A replay, spectating: the players' plate a column of its own.
    Watching,
    /// The battle decided: its result in place of the columns.
    Over,
}

/// The plates `wants` (in the order they are read) placed in `regions` for `mode`: the events
/// under a map beside the columns, the economy beside one across the top (the players there,
/// watching, else a column of their own); the rest in the columns, in order, so that each column
/// holds what it can whole (the shortest column of what cannot), and stacked down each as tall
/// as they hold ([`stack`]). A plate with nowhere to go is left out.
pub(in crate::hud) fn place(regions: &Regions, mode: Mode, wants: &[Want]) -> Vec<(Plate, Rect)> {
    let mut placed = Vec::new();
    let mut rest: Vec<Want> = wants.to_vec();
    let take = |rest: &mut Vec<Want>, plate: Plate| rest.iter().position(|w| w.plate == plate).map(|k| rest.remove(k));
    let mut columns = regions.columns.clone();
    if mode == Mode::Over {
        if let Some(r) = take(&mut rest, Plate::Result) {
            let all = columns.iter().fold(Rect::NOTHING, |a, c| a.union(*c));
            placed.push((r.plate, all));
        }
        if let Some(room) = regions.under.or(regions.beside)
            && let Some(events) = take(&mut rest, Plate::Events)
        {
            placed.push((events.plate, room));
        }
        return placed;
    }
    // The players: beside a map across the top, else a column of their own.
    if mode == Mode::Watching
        && let Some(players) = take(&mut rest, Plate::Players)
    {
        match regions.beside {
            Some(room) => placed.push((players.plate, room)),
            None if columns.len() > 1 => placed.push((players.plate, columns.remove(0))),
            None => rest.insert(0, players),
        }
    } else if let Some(room) = regions.beside
        && let Some(economy) = take(&mut rest, Plate::Economy)
    {
        placed.push((economy.plate, room));
    }
    if let Some(room) = regions.under
        && let Some(events) = take(&mut rest, Plate::Events)
    {
        placed.push((events.plate, room));
    }
    if columns.is_empty() || rest.is_empty() {
        return placed;
    }
    // (No more columns than plates: what one would leave empty, the others share.)
    if columns.len() > rest.len() {
        let all = columns.iter().fold(Rect::NOTHING, |a, c| a.union(*c));
        columns = split(all, rest.len());
    }
    let height = columns[0].height();
    for (column, run) in columns.iter().zip(partition(&rest, columns.len(), height)) {
        let wants = &rest[run];
        placed.extend(wants.iter().map(|w| w.plate).zip(stack(*column, wants)));
    }
    placed
}

/// `wants` in order split into `n` runs (each a column `height` tall): the split that leaves the
/// least of them short of what they hold whole (those that grow, charts and lists, counted at
/// their least: they give up room first, [`stack`]), then the one that leaves the least room
/// empty under plates that cannot use it, then the one whose fullest column is the least full.
/// Every run holds a plate where there are as many plates as columns.
fn partition(wants: &[Want], n: usize, height: f32) -> Vec<std::ops::Range<usize>> {
    let n = n.clamp(1, wants.len().max(1));
    let need = |run: &[Want]| run.iter().map(|w| w.whole).sum::<f32>() + GAP * run.len().saturating_sub(1) as f32;
    let least = |run: &[Want]| run.iter().map(|w| w.least).sum::<f32>() + GAP * run.len().saturating_sub(1) as f32;
    let held = |run: &[Want]| run.iter().map(|w| if w.grows { w.least } else { w.whole }).sum::<f32>() + GAP * run.len().saturating_sub(1) as f32;
    let blank = |run: &[Want]| if run.iter().any(|w| w.grows) { 0.0 } else { (height - need(run)).max(0.0) };
    // (The split's score, the lowest best, and its runs.)
    type Split = ((f32, f32, f32, f32), Vec<std::ops::Range<usize>>);
    let mut best: Option<Split> = None;
    // Every way of cutting the list in n non-empty runs (five plates at most: a few dozen).
    let mut cuts: Vec<usize> = (1..n).collect();
    loop {
        let bounds: Vec<usize> = std::iter::once(0).chain(cuts.iter().copied()).chain(std::iter::once(wants.len())).collect();
        let runs: Vec<std::ops::Range<usize>> = bounds.windows(2).map(|b| b[0]..b[1]).collect();
        let squeezed: f32 = runs.iter().map(|r| (least(&wants[r.clone()]) - height).max(0.0)).sum();
        let short: f32 = runs.iter().map(|r| (held(&wants[r.clone()]) - height).max(0.0)).sum();
        let empty: f32 = runs.iter().map(|r| blank(&wants[r.clone()])).sum();
        let fullest = runs.iter().map(|r| need(&wants[r.clone()])).fold(0.0, f32::max);
        let score = (squeezed, short, empty, fullest);
        if best.as_ref().is_none_or(|(b, _)| score < *b) {
            best = Some((score, runs));
        }
        // The next cuts, in order.
        let mut k = cuts.len();
        loop {
            if k == 0 {
                return best.map_or_else(|| std::iter::once(0..wants.len()).collect(), |(_, runs)| runs);
            }
            k -= 1;
            if cuts[k] < wants.len() - (cuts.len() - k) {
                cuts[k] += 1;
                for j in k + 1..cuts.len() {
                    cuts[j] = cuts[j - 1] + 1;
                }
                break;
            }
        }
    }
}

/// `wants` stacked down `column`: each as tall as it holds whole, what is left shared by those
/// that grow (else left under them). Short of room, those that grow (charts, lists) give up
/// toward their least first, in proportion, then the others; short of even their least, each
/// its share of the room.
pub(in crate::hud) fn stack(column: Rect, wants: &[Want]) -> Vec<Rect> {
    if wants.is_empty() {
        return Vec::new();
    }
    let room = column.height() - GAP * (wants.len() - 1) as f32;
    let whole: f32 = wants.iter().map(|w| w.whole).sum();
    let least: f32 = wants.iter().map(|w| w.least).sum();
    let growers = wants.iter().filter(|w| w.grows).count();
    // (What the growers can give, and the others.)
    let spare = |grows: bool| wants.iter().filter(|w| w.grows == grows).map(|w| w.whole - w.least).sum::<f32>().max(0.001);
    let heights: Vec<f32> = if whole <= room {
        let more = if growers > 0 { (room - whole) / growers as f32 } else { 0.0 };
        wants.iter().map(|w| w.whole + if w.grows { more } else { 0.0 }).collect()
    } else if least <= room {
        let deficit = whole - room;
        let first = deficit.min(spare(true));
        let then = (deficit - first).max(0.0);
        wants.iter().map(|w| w.whole - (w.whole - w.least) * if w.grows { first / spare(true) } else { then / spare(false) }).collect()
    } else {
        wants.iter().map(|w| room * w.least / least.max(0.001)).collect()
    };
    let mut y = column.top();
    heights
        .iter()
        .map(|&h| {
            let h = h.floor().max(0.0);
            let rect = Rect::from_min_size(pos2(column.left(), y), vec2(column.width(), h));
            y += h + GAP;
            rect
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map's picture in its place `map` (`chrome` round it), as large as fits keeping its shape, in
    /// the middle across and at the top (as the page draws it).
    fn picture(map: Rect, aspect: f32, chrome: egui::Vec2) -> Rect {
        let aspect = aspect.clamp(0.1, 10.0);
        let room = vec2(map.width() - chrome.x, map.height() - chrome.y);
        let width = room.x.min(room.y / aspect).max(0.0);
        Rect::from_min_size(pos2(map.center().x - width / 2.0, map.top() + chrome.x / 2.0), vec2(width, width * aspect))
    }

    /// Pages in points: 1080p, 1440p (a 27-inch at 100%), 1366 x 768, the 3440 x 1440 ultrawide
    /// at 150% and at 100%, 1080 x 1920 standing up, 1280 x 1024, 4K at 100%; less the margins
    /// and the header.
    const PAGES: [(f32, f32); 8] = [(1067.0, 600.0), (1422.0, 800.0), (1067.0, 600.0), (1433.0, 600.0), (1911.0, 800.0), (600.0, 1067.0), (1024.0, 819.0), (2133.0, 1200.0)];
    /// Maps' shapes: Shore to Shore, Biggie Biggs, Coast To Coast, Metal Heck, Red River, Rock
    /// Alley, Ice Scream.
    const SHAPES: [f32; 7] = [5.0 / 30.0, 16.0 / 36.0, 4.0 / 7.0, 1.0, 30.0 / 21.0, 21.0 / 10.0, 39.0 / 15.0];
    /// What the map's place has round the map, as the page lays it out.
    fn round_map() -> egui::Vec2 {
        chrome(crate::hud::companion_map::LEGEND)
    }

    fn page(w: f32, h: f32) -> Rect {
        Rect::from_min_max(pos2(10.0, 60.0), pos2(w - 10.0, h - 10.0))
    }

    fn wants(mode: Mode, allies: bool) -> Vec<Want> {
        let mut w = Vec::new();
        if mode == Mode::Watching {
            w.push(Want::new(Plate::Players, 200.0, 260.0, true));
        }
        if mode == Mode::Over {
            w.push(Want::new(Plate::Result, 300.0, 600.0, true));
        }
        w.push(Want::new(Plate::Economy, 280.0, 420.0, true));
        w.push(Want::new(Plate::Forces, 170.0, 290.0, false));
        if mode != Mode::Watching {
            w.push(Want::new(Plate::Production, 120.0, 160.0, false));
        }
        if allies {
            w.push(Want::new(Plate::Allies, 150.0, 150.0, false));
        }
        w.push(Want::new(Plate::Events, 120.0, 200.0, true));
        w
    }

    fn apart(a: Rect, b: Rect) -> bool {
        a.right() + GAP <= b.left() + 0.5 || b.right() + GAP <= a.left() + 0.5 || a.bottom() + GAP <= b.top() + 0.5 || b.bottom() + GAP <= a.top() + 0.5
    }

    /// Every shape on every screen, playing (with allies and without), watching and over: the map
    /// and every plate inside the page and apart, the map keeping its shape and never smaller
    /// than a fifth of the page's shorter side, every column at least its least wide, every plate
    /// placed.
    #[test]
    fn every_plate_stands_inside_the_page_and_apart() {
        for (w, h) in PAGES {
            let page = page(w, h);
            for aspect in SHAPES {
                let regions = regions(page, aspect, round_map(), 4);
                let picture = picture(regions.map, aspect, round_map());
                assert!(page.contains_rect(regions.map), "{w}x{h} {aspect}: the map {:?}", regions.map);
                assert!(regions.map.contains_rect(picture), "{w}x{h} {aspect}");
                assert!((picture.height() / picture.width() - aspect).abs() < 0.01, "{w}x{h}: the map's shape {aspect}");
                assert!(picture.width().max(picture.height()) >= page.width().min(page.height()) / 5.0, "{w}x{h} {aspect}: {picture:?}");
                for column in &regions.columns {
                    assert!(column.width() >= COLUMN_LEAST - 0.5, "{w}x{h} {aspect}: {column:?}");
                }
                for (mode, allies) in [(Mode::Playing, false), (Mode::Playing, true), (Mode::Watching, false), (Mode::Over, false)] {
                    let wants = wants(mode, allies);
                    let placed = place(&regions, mode, &wants);
                    let mut all: Vec<(Plate, Rect)> = vec![(Plate::Events, regions.map)];
                    all.extend(placed.iter().copied());
                    for (k, (plate, rect)) in all.iter().enumerate() {
                        assert!(page.expand(0.5).contains_rect(*rect), "{w}x{h} {aspect} {mode:?}: {plate:?} {rect:?} out of {page:?}");
                        assert!(rect.height() >= 40.0, "{w}x{h} {aspect} {mode:?}: {plate:?} {rect:?}");
                        for (other, r) in &all[k + 1..] {
                            assert!(apart(*rect, *r), "{w}x{h} {aspect} {mode:?}: {plate:?} {rect:?} on {other:?} {r:?}");
                        }
                    }
                    let left_out: Vec<Plate> = wants.iter().map(|w| w.plate).filter(|p| !placed.iter().any(|(q, _)| q == p)).collect();
                    // (Over, the events go only where there is room for them beside the result.)
                    let allowed = if mode == Mode::Over && regions.under.is_none() && regions.beside.is_none() { vec![Plate::Economy, Plate::Forces, Plate::Production, Plate::Events] } else if mode == Mode::Over { vec![Plate::Economy, Plate::Forces, Plate::Production] } else { vec![] };
                    assert!(left_out.iter().all(|p| allowed.contains(p)), "{w}x{h} {aspect} {mode:?}: {left_out:?} left out");
                }
            }
        }
    }

    /// Standing up, and on a 5:4 screen: the map across the top, the plates under it.
    #[test]
    fn a_tall_screen_has_the_map_across_the_top() {
        for (w, h) in [(600.0, 1067.0), (1024.0, 819.0)] {
            let page = page(w, h);
            let r = regions(page, 4.0 / 7.0, round_map(), 4);
            assert_eq!(r.map.top(), page.top());
            assert!(r.columns.iter().all(|c| c.top() > r.map.bottom()), "{w}x{h}: {r:?}");
            assert!(r.map.width() + r.beside.map_or(0.0, |b| b.width() + GAP) >= page.width() - 0.5, "{w}x{h}: the map's plate (and beside it) across the page");
            assert!(r.columns.len() >= 2, "{w}x{h}");
        }
    }

    /// A tall map beside a narrower panel than a square one's, with three columns of plates.
    #[test]
    fn a_tall_map_leaves_room_for_a_third_column() {
        let page = page(1067.0, 600.0);
        for aspect in [21.0 / 10.0, 39.0 / 15.0] {
            let r = regions(page, aspect, round_map(), 4);
            assert_eq!(r.columns.len(), 3, "{aspect}: {r:?}");
            assert!(r.map.width() < page.width() * 0.3, "{aspect}: {:?}", r.map);
            assert!((r.map.height() - page.height()).abs() < 1.0, "{aspect}: as tall as the page");
        }
        let square = regions(page, 1.0, round_map(), 4);
        assert_eq!(square.columns.len(), 2);
    }

    /// Shore to Shore across the whole width, wherever it is shown.
    #[test]
    fn a_wide_map_goes_across_the_page() {
        for (w, h) in [(1067.0, 600.0), (1422.0, 800.0), (600.0, 1067.0)] {
            let page = page(w, h);
            let r = regions(page, 5.0 / 30.0, round_map(), 4);
            assert!(r.map.width() >= page.width() - 0.5, "{w}x{h}: {:?}", r.map);
            assert!(r.columns.iter().all(|c| c.top() > r.map.bottom()));
        }
    }

    /// The ultrawide keeps its layout (the map at its full height, two columns beside it); a
    /// wide map on a 16:9 screen leaves its events room under it, as it did.
    #[test]
    fn the_ultrawide_and_a_sixteen_by_nine_screen_keep_their_layout() {
        let uw = regions(page(1433.0, 600.0), 4.0 / 7.0, round_map(), 4);
        assert_eq!(uw.columns.len(), 2);
        assert!((uw.map.height() - page(1433.0, 600.0).height()).abs() < 1.0);
        let wide = regions(page(1067.0, 600.0), 4.0 / 7.0, round_map(), 4);
        assert_eq!(wide.columns.len(), 2);
        assert!(wide.under.is_some(), "{wide:?}");
        let placed = place(&wide, Mode::Playing, &wants(Mode::Playing, false));
        let events = placed.iter().find(|(p, _)| *p == Plate::Events).unwrap().1;
        assert_eq!(events, wide.under.unwrap(), "the events under the map");
    }

    /// Larger screens show more: the same map larger on a 1440p screen than on 1080p, and the
    /// columns wider or more of them.
    #[test]
    fn a_larger_screen_shows_more() {
        let small = regions(page(1067.0, 600.0), 1.0, round_map(), 4);
        let large = regions(page(1422.0, 800.0), 1.0, round_map(), 4);
        assert!(picture(large.map, 1.0, round_map()).width() > picture(small.map, 1.0, round_map()).width() * 1.3);
        let room = |r: &Regions| r.columns.iter().map(|c| c.width() * c.height()).sum::<f32>();
        assert!(room(&large) > room(&small) * 1.3);
    }

    /// Watching, the players' plate is a column of its own, as tall as the page (beside the map);
    /// standing up, a column under the map.
    #[test]
    fn the_players_have_a_column_of_their_own() {
        for (w, h) in [(1067.0, 600.0), (1433.0, 600.0), (600.0, 1067.0)] {
            let page = page(w, h);
            let r = regions(page, 4.0 / 7.0, round_map(), 4);
            let placed = place(&r, Mode::Watching, &wants(Mode::Watching, false));
            let players = placed.iter().find(|(p, _)| *p == Plate::Players).unwrap().1;
            assert!(r.columns.iter().any(|c| *c == players) || r.beside == Some(players), "{w}x{h}: {players:?}");
            let room = if players.top() > r.map.bottom() { page.bottom() - r.map.bottom() - GAP } else { page.height() };
            assert!(players.height() >= room - 1.0 || r.beside == Some(players), "{w}x{h}: {players:?}");
        }
    }

    /// Over, the result takes the columns.
    #[test]
    fn the_result_takes_the_columns() {
        let page = page(1067.0, 600.0);
        let r = regions(page, 1.0, round_map(), 4);
        let placed = place(&r, Mode::Over, &wants(Mode::Over, false));
        let result = placed.iter().find(|(p, _)| *p == Plate::Result).unwrap().1;
        let all = r.columns.iter().fold(Rect::NOTHING, |a, c| a.union(*c));
        assert_eq!(result, all);
    }

    /// Plates as tall as they hold, what is left to those that grow; short of room, each gives up
    /// toward its least; production with two factories no taller than they are, the events under
    /// it taking the rest.
    #[test]
    fn plates_are_as_tall_as_what_they_hold() {
        let column = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 500.0));
        let production = Want::new(Plate::Production, 90.0, 120.0, false);
        let events = Want::new(Plate::Events, 120.0, 200.0, true);
        let s = stack(column, &[production, events]);
        assert_eq!(s[0].height(), 120.0, "production as tall as its rows");
        assert_eq!(s[1].top(), 120.0 + GAP);
        assert_eq!(s[1].bottom(), 500.0, "the events take the rest");
        // Nothing that grows: the room left under them.
        let s = stack(column, &[production]);
        assert_eq!(s[0].height(), 120.0);
        // Short of room: each toward its least.
        let tall = Want::new(Plate::Economy, 200.0, 400.0, true);
        let s = stack(column, &[tall, events]);
        assert!(s[1].bottom() <= 500.0 && s[0].height() >= 200.0 && s[1].height() >= 120.0, "{s:?}");
        // The charts give up their room before production its rows.
        let s = stack(column, &[tall, production]);
        assert_eq!(s[1].height(), 120.0, "{s:?}");
        assert!(s[0].height() < 400.0 && s[1].bottom() <= 500.5, "{s:?}");
        // Short of even that: their shares.
        let s = stack(Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0)), &[tall, events]);
        assert!(s[1].bottom() <= 200.5, "{s:?}");
    }

    /// The plates split between columns so that each holds what it can whole: the economy alone
    /// when the forces would not fit under it.
    #[test]
    fn the_columns_hold_their_plates_whole_where_they_can() {
        let economy = Want::new(Plate::Economy, 280.0, 420.0, true);
        let forces = Want::new(Plate::Forces, 170.0, 290.0, false);
        let production = Want::new(Plate::Production, 90.0, 120.0, false);
        let runs = partition(&[economy, forces, production], 2, 530.0);
        assert_eq!(runs, vec![0..1, 1..3]);
        // Three columns beside a tall map: the forces and production together, the events (which
        // can use the room) a column of their own, rather than the forces alone over empty room.
        let events = Want::new(Plate::Events, 120.0, 250.0, true);
        let production = Want::new(Plate::Production, 120.0, 160.0, false);
        assert_eq!(partition(&[economy, forces, production, events], 3, 530.0), vec![0..1, 1..3, 3..4]);
        // Every run a plate, as many plates as columns.
        assert_eq!(partition(&[economy, forces], 2, 530.0), vec![0..1, 1..2]);
        assert_eq!(partition(&[economy], 3, 530.0), vec![0..1]);
    }
}
