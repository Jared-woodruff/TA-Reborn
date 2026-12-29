//! Great words cut out of armour plate, as they stand on the wall over a battle's result. The letters are the
//! interface's own (the system's for the scripts those lack) with every curve of them cut straight, as plate is; the
//! word is put together of plates, seamed, riveted and scratched, and stands out deep from what is behind it, seen from
//! before its middle. A lost battle's is scorched, plates of it blown off. What makes it metal is what makes the medals
//! metal ([`super`]).
//!
//! It is worked out for the size it is shown at, on every core, in some hundredths of a second: from a thread of its own.

use std::f32::consts::{FRAC_PI_4, TAU};

use egui::{ColorImage, pos2};
use rayon::prelude::*;
use skrifa::MetadataProvider as _;
use skrifa::outline::{DrawSettings, OutlinePen};

use super::{ARMOUR, Grain, Light, Lit, Metal, Place, Press, blur, byte, dim, soft_shadow};
use super::{Color32, Vec2, Vec3, vec2, vec3};

/// How a word's plate has fared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Plate {
    /// Worn, and whole.
    Whole,
    /// Scorched, some of it gone.
    Burnt,
}

/// A word as a picture of it, its shadow round it.
#[derive(Clone)]
pub struct Word {
    pub image: ColorImage,
    /// Where its letters' faces stand in the picture, from the top of the tallest to the foot of the lowest (pixels).
    pub faces: egui::Rect,
}

// ---- Its letters -----------------------------------------------------------------------------

/// A word is laid out in units, capitals this many of them high; a sign of Chinese, Japanese or Korean as many as
/// stands level with them.
const CAPITALS: f32 = 200.0;
const SIGN: f32 = 236.0;
/// Between two lines of it, foot to head; between two words; and between two letters, where they stand side by side
/// and where they come nearest.
const LINES: f32 = 34.0;
const SPACE: f32 = 64.0;
const APART: f32 = 15.0;
const NEAREST: f32 = 8.0;
/// Between two signs of Chinese, Japanese or Korean.
const SIGNS_APART: f32 = 27.0;
/// How much wider than the typeface has them its letters stand.
const WIDER: f32 = 1.06;
/// A curve no larger than this was a corner; how much is left of what is cut off a round one.
const CORNER: f32 = 9.0;
const FULLER: f32 = 0.55;

/// A letter: its outlines and the holes in them, one after the other.
#[derive(Clone, Debug, Default)]
struct Letter {
    contours: Vec<Vec<Vec2>>,
    min: Vec2,
    max: Vec2,
}

impl Letter {
    fn of(contours: Vec<Vec<Vec2>>) -> Letter {
        let all = || contours.iter().flatten().copied();
        let (min, max) = (all().fold(Vec2::MAX, Vec2::min), all().fold(Vec2::MIN, Vec2::max));
        Letter { contours, min, max }
    }

    fn moved(&self, by: Vec2) -> Letter {
        let contours = self.contours.iter().map(|c| c.iter().map(|p| *p + by).collect()).collect();
        Letter { contours, min: self.min + by, max: self.max + by }
    }

    /// Every edge of it, from corner to corner, what is inside on the same hand of all of them.
    fn edges(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        self.contours.iter().flat_map(|c| (0..c.len()).map(move |k| (c[k], c[(k + 1) % c.len()])))
    }

    /// Its outline: what of its edges has the letter on one side and nothing on the other (some letters are drawn as
    /// parts that lie over each other), from where to where, and which way each faces.
    fn outline(&self) -> Vec<(Vec2, Vec2, Vec2)> {
        let all: Vec<(Vec2, Vec2)> = self.edges().filter(|(a, b)| a.distance(*b) > 1e-3).collect();
        // How often the outlines go round a place.
        let wound = |at: Vec2| all.iter().map(|(a, b)| {
            let side = (*b - *a).perp_dot(at - *a);
            if a.y <= at.y && b.y > at.y && side > 0.0 { 1 } else if a.y > at.y && b.y <= at.y && side < 0.0 { -1 } else { 0 }
        }).sum::<i32>();
        let mut outline: Vec<(Vec2, Vec2, Vec2)> = Vec::new();
        for &(a, b) in &all {
            let along = b - a;
            let mut cuts = vec![0.0, 1.0];
            for &(c, d) in &all {
                let other = d - c;
                let across = along.perp_dot(other);
                if across.abs() < 1e-3 * along.length() * other.length() {
                    // (Lying along each other in part: where the other one begins and ends on it.)
                    for end in [c, d] {
                        let here = (end - a).dot(along) / along.length_squared();
                        if here > 1e-4 && here < 1.0 - 1e-4 && (a + along * here).distance(end) < 2e-2 { cuts.push(here); }
                    }
                    continue;
                }
                let (here, there) = ((c - a).perp_dot(other) / across, (c - a).perp_dot(along) / across);
                if (-1e-4..=1.0 + 1e-4).contains(&there) && here > 1e-4 && here < 1.0 - 1e-4 { cuts.push(here); }
            }
            cuts.sort_by(f32::total_cmp);
            let faces = vec2(along.y, -along.x).normalize();
            for cut in cuts.windows(2) {
                let (from, to) = (a + along * cut[0], a + along * cut[1]);
                if from.distance(to) < 1e-2 { continue; }
                let middle = from.midpoint(to);
                let faces = match (wound(middle + faces * 0.04) != 0, wound(middle - faces * 0.04) != 0) {
                    (false, true) => faces,
                    (true, false) => -faces,
                    _ => continue,
                };
                // (Of two that lie on each other, one.)
                let same = |other: &(Vec2, Vec2, Vec2)| (other.0.distance(from) < 2e-2 && other.1.distance(to) < 2e-2) || (other.0.distance(to) < 2e-2 && other.1.distance(from) < 2e-2);
                if !outline.iter().any(same) { outline.push((from, to, faces)); }
            }
        }
        outline
    }

    /// How far to the left and to the right it goes in the band of its height from `top` to `foot`.
    fn reach(&self, top: f32, foot: f32) -> Option<(f32, f32)> {
        let mut found: Option<(f32, f32)> = None;
        for (a, b) in self.edges() {
            let (low, high) = (a.y.min(b.y), a.y.max(b.y));
            if high < top || low > foot {
                continue;
            }
            // (The part of the edge that is in the band.)
            for y in [a.y.clamp(top, foot), b.y.clamp(top, foot)] {
                let share = if (b.y - a.y).abs() < 1e-3 { None } else { Some((y - a.y) / (b.y - a.y)) };
                for x in share.map_or([a.x, b.x], |share| [a.x + (b.x - a.x) * share.clamp(0.0, 1.0); 2]) {
                    found = Some(found.map_or((x, x), |(from, to)| (from.min(x), to.max(x))));
                }
            }
        }
        found
    }
}

/// What a font file draws of a letter, its curves as they are.
#[derive(Default)]
struct Drawn {
    contours: Vec<Vec<Stroke>>,
    at: Vec2,
}

#[derive(Clone, Copy, Debug)]
enum Stroke {
    Line(Vec2, Vec2),
    /// From, by way of two, to.
    Curve([Vec2; 4]),
}

impl Drawn {
    fn put(&mut self, stroke: Stroke, to: Vec2) {
        if let Some(contour) = self.contours.last_mut() { contour.push(stroke); }
        self.at = to;
    }
}

impl OutlinePen for Drawn {
    fn move_to(&mut self, x: f32, y: f32) {
        self.contours.push(Vec::new());
        self.at = vec2(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = vec2(x, y);
        if to.distance(self.at) > 1e-3 { self.put(Stroke::Line(self.at, to), to); }
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (from, by, to) = (self.at, vec2(cx, cy), vec2(x, y));
        self.put(Stroke::Curve([from, from + (by - from) * (2.0 / 3.0), to + (by - to) * (2.0 / 3.0), to]), to);
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let to = vec2(x, y);
        self.put(Stroke::Curve([self.at, vec2(ax, ay), vec2(bx, by), to]), to);
    }

    fn close(&mut self) {
        let Some(contour) = self.contours.last_mut() else { return };
        let Some(first) = contour.first().map(|s| match s { Stroke::Line(from, _) | Stroke::Curve([from, ..]) => *from }) else { return };
        if first.distance(self.at) > 1e-3 { contour.push(Stroke::Line(self.at, first)); }
    }
}

/// An angle as near to none as it can be said.
fn turned(angle: f32) -> f32 {
    (angle + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0
}

/// A curve (points along it, and which way it goes at each) cut straight: along the lines that touch it where it goes
/// across, down or half way between them, and those at its ends. The corners between the first of them and the last. A
/// small one was a corner itself, taken off: it is one again.
fn cut_straight(along: &[(Vec2, f32)]) -> Vec<Vec2> {
    let (Some(&(start, first)), Some(&(end, last))) = (along.first(), along.last()) else { return Vec::new() };
    // (Where two lines meet; between their points should that be far off.)
    let meeting = |(a, from): (Vec2, f32), (b, to): (Vec2, f32)| {
        let (go, come) = (Vec2::from_angle(from), Vec2::from_angle(to));
        let meet = a + go * ((b - a).perp_dot(come) / go.perp_dot(come));
        if meet.is_finite() && meet.distance(a) + meet.distance(b) <= 2.0 * a.distance(b) + 1e-3 { meet } else { a.midpoint(b) }
    };
    if along.iter().all(|(p, _)| p.distance(start) < CORNER) {
        return if turned(last - first).abs() < 0.10 { Vec::new() } else { vec![meeting((start, first), (end, last))] };
    }
    let mut touching = vec![(start, first)];
    let mut way = 0.0f32;
    for pair in along.windows(2) {
        let ((a, from), (b, to)) = (pair[0], pair[1]);
        let turn = turned(to - from);
        // (Where it begins to turn the other way it is cut too.)
        if turn * way < 0.0 && turn.abs() > 1e-3 { touching.push((a, from)); }
        if turn.abs() > 1e-3 { way = turn; }
        let (low, high) = (from.min(from + turn), from.max(from + turn));
        let mut eighths: Vec<f32> = ((low / FRAC_PI_4).ceil() as i32..=(high / FRAC_PI_4).floor() as i32).map(|k| k as f32 * FRAC_PI_4).collect();
        if turn < 0.0 { eighths.reverse(); }
        for eighth in eighths {
            let share = if turn.abs() < 1e-6 { 0.0 } else { ((eighth - from) / turn).clamp(0.0, 1.0) };
            touching.push((a.lerp(b, share), eighth));
        }
    }
    touching.push((end, last));
    // (One of each way only.)
    touching.dedup_by(|b, a| turned(b.1 - a.1).abs() < 0.10);
    let mut corners: Vec<Vec2> = touching.windows(2).map(|pair| meeting(pair[0], pair[1])).collect();
    // Round a whole corner, from across to down, it is fuller than the curve was: as plate is cut.
    let straight = |angle: f32| { let quarter = angle / (2.0 * FRAC_PI_4); (quarter - quarter.round()).abs() < 0.07 };
    for k in 0..touching.len().saturating_sub(2) {
        let (before, after) = (touching[k], touching[k + 2]);
        if straight(before.1) && straight(after.1) && !straight(touching[k + 1].1) {
            let whole = meeting(before, after);
            for corner in &mut corners[k..k + 2] { *corner = whole + (*corner - whole) * FULLER; }
        }
    }
    corners
}

/// A contour as plate is cut: its lines as they are, its curves straight ([`cut_straight`]); `k` makes units of what the
/// font counts in, up being down.
fn straight(contour: &[Stroke], to_units: impl Fn(Vec2) -> Vec2) -> Vec<Vec2> {
    const PARTS: usize = 12;
    let curve = |s: &Stroke| matches!(s, Stroke::Curve(_));
    let count = contour.len();
    // (Begun after a line, so that no run of curves is met half way.)
    let begin = contour.iter().rposition(|s| !curve(s)).map_or(0, |k| k + 1);
    let mut corners: Vec<Vec2> = Vec::new();
    let mut k = 0;
    while k < count {
        let at = |k: usize| &contour[(begin + k) % count];
        if let Stroke::Line(from, to) = at(k) {
            corners.extend([to_units(*from), to_units(*to)]);
            k += 1;
            continue;
        }
        let mut along: Vec<(Vec2, f32)> = Vec::new();
        while let (true, Stroke::Curve(by)) = (k < count, at(k.min(count - 1))) {
            let by = by.map(&to_units);
            // (Up to where the outline has a corner of its own.)
            let sets_out = [by[1], by[2], by[3]].into_iter().map(|p| p - by[0]).find(|goes| goes.length_squared() > 1e-4).map(Vec2::to_angle);
            if let (Some((_, before)), Some(goes)) = (along.last(), sets_out) && turned(goes - before).abs() > 0.30 { break; }
            for part in 0..=PARTS {
                let (t, u) = (part as f32 / PARTS as f32, 1.0 - part as f32 / PARTS as f32);
                let point = by[0] * (u * u * u) + by[1] * (3.0 * u * u * t) + by[2] * (3.0 * u * t * t) + by[3] * (t * t * t);
                let mut goes = (by[1] - by[0]) * (u * u) + (by[2] - by[1]) * (2.0 * u * t) + (by[3] - by[2]) * (t * t);
                if goes.length_squared() < 1e-6 { goes = by[3] - by[0]; }
                if goes.length_squared() < 1e-6 { continue; }
                let angle = goes.to_angle();
                // (Said on from the one before, so that nothing jumps by a whole turn.)
                let angle = along.last().map_or(angle, |(_, before)| before + turned(angle - before));
                if along.last().is_none_or(|(p, a)| p.distance(point) > 1e-3 || (a - angle).abs() > 1e-3) { along.push((point, angle)); }
            }
            k += 1;
        }
        if let (Some(first), Some(last)) = (along.first(), along.last()) {
            corners.push(first.0);
            let end = last.0;
            corners.extend(cut_straight(&along));
            corners.push(end);
        }
    }
    tidied(corners)
}

/// A contour without what is no corner of it: points on each other, and on a line between two others.
fn tidied(mut corners: Vec<Vec2>) -> Vec<Vec2> {
    loop {
        let count = corners.len();
        if count < 4 {
            return corners;
        }
        let spare = (0..count).find(|&k| {
            let (before, this, after) = (corners[(k + count - 1) % count], corners[k], corners[(k + 1) % count]);
            let along = after - before;
            let off = if along.length() < 1e-3 { 0.0 } else { (this - before).perp_dot(along).abs() / along.length() };
            this.distance(before) < 1.2 || (off < 0.45 && (this - before).dot(after - this) > 0.0)
        });
        match spare {
            Some(k) => {
                corners.remove(k);
            }
            None => return corners,
        }
    }
}

/// The faces a word is cut from: the interface's heaviest, then the system's for the scripts it lacks; each with how
/// high what stands level with capitals is in it (ems), and how high that is to be (units).
fn faces() -> Vec<(&'static [u8], u32, f32, f32)> {
    let own = crate::theme::ui_face(crate::theme::Weight::Display);
    let cap = ta_data::font::vmetrics(own, 0).map_or(0.7, |m| m.cap);
    std::iter::once((own, 0, cap, CAPITALS)).chain(crate::theme::heavy_faces().into_iter().map(|(bytes, index)| (bytes, index, 1.0, SIGN))).collect()
}

/// A line of letters, side by side from none on, their capitals' heads at none; nothing where a face for one of them is
/// not to be had.
fn set(words: &str, faces: &[(&'static [u8], u32, f32, f32)]) -> Option<Vec<Letter>> {
    let mut letters: Vec<Letter> = Vec::new();
    let mut space = 0.0;
    for sign in words.chars() {
        if sign.is_whitespace() {
            space = SPACE;
            continue;
        }
        let (letter, apart) = faces.iter().find_map(|&(bytes, index, level, high)| {
            let font = skrifa::FontRef::from_index(bytes, index).ok()?;
            let glyph = font.charmap().map(sign).filter(|glyph| *glyph != skrifa::GlyphId::NOTDEF)?;
            let em = f32::from(font.metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default()).units_per_em).max(1.0);
            let mut drawn = Drawn::default();
            font.outline_glyphs().get(glyph)?.draw(DrawSettings::unhinted(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default()), &mut drawn).ok()?;
            let k = high / (level * em);
            // (A sign stands on its em's foot, a little under a capital's.)
            let foot = if high == SIGN { CAPITALS + (SIGN - CAPITALS) / 2.0 - 0.12 * SIGN } else { CAPITALS };
            let mut contours: Vec<Vec<Vec2>> = drawn.contours.iter().map(|c| straight(c, |p| vec2(p.x * k * WIDER, foot - p.y * k))).filter(|c| c.len() >= 3).collect();
            // (Round letters are drawn a little taller than the others: cut straight, they are as tall.)
            for y in contours.iter_mut().flatten().map(|p| &mut p.y).filter(|_| high == CAPITALS) {
                for level in [0.0, CAPITALS] {
                    if (*y - level).abs() < 5.0 { *y = level; }
                }
            }
            (!contours.is_empty()).then(|| (Letter::of(contours), if high == SIGN { SIGNS_APART } else { APART }))
        })?;
        let left = match letters.last() {
            None => -letter.min.x,
            Some(before) => beside(before, &letter, apart) + space,
        };
        space = 0.0;
        letters.push(letter.moved(vec2(left, 0.0)));
    }
    (!letters.is_empty()).then_some(letters)
}

/// Where `letter` is moved to so as to stand beside `before`, as far from it to the eye as every other from the one
/// before it: by what there is between them, up to so far, over their whole height, `apart` of it in the mean.
fn beside(before: &Letter, letter: &Letter, apart: f32) -> f32 {
    const BANDS: usize = 24;
    const FAR: f32 = 44.0;
    let (top, foot) = (0.0f32, CAPITALS);
    let high = (foot - top) / BANDS as f32;
    // How far it is between them in each band, with the one's box beside the other's.
    let touching = before.max.x - letter.min.x;
    let between: Vec<f32> = (0..BANDS).map(|k| {
        let (a, b) = (top + k as f32 * high, top + (k + 1) as f32 * high);
        match (before.reach(a, b), letter.reach(a, b)) {
            (Some((_, right)), Some((left, _))) => (before.max.x - right) + (left - letter.min.x),
            _ => FAR,
        }
    }).collect();
    let mean = |move_: f32| between.iter().map(|b| (b + move_).min(FAR)).sum::<f32>() / BANDS as f32;
    let least = between.iter().copied().fold(FAR, f32::min);
    let (mut low, mut high) = (-FAR, FAR);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if mean(middle) < apart { low = middle } else { high = middle }
    }
    touching + high.max(NEAREST * apart / APART - least)
}

/// A word set in lines, one under the other from the left, from none on both ways; how large it is.
struct Setting {
    letters: Vec<Letter>,
    size: Vec2,
}

impl Setting {
    fn of(lines: &[&str], faces: &[(&'static [u8], u32, f32, f32)]) -> Option<Setting> {
        let lines: Vec<Vec<Letter>> = lines.iter().map(|line| set(line, faces)).collect::<Option<_>>()?;
        let wide = |line: &[Letter]| line.iter().map(|l| l.max.x).fold(0.0, f32::max);
        let most = lines.iter().map(|line| wide(line)).fold(0.0, f32::max);
        let (mut letters, mut top) = (Vec::new(), 0.0);
        for line in &lines {
            // (By what is tallest and lowest in it: accents are over capitals.)
            let (head, foot) = line.iter().fold((0.0f32, CAPITALS), |(head, foot), l| (head.min(l.min.y), foot.max(l.max.y)));
            letters.extend(line.iter().map(|l| l.moved(vec2(0.0, top - head))));
            top += foot - head + LINES;
        }
        Some(Setting { letters, size: vec2(most, top - LINES) })
    }

    /// `words` in as many lines as makes its letters the largest in `room`; and how many pixels a unit of it then is.
    fn largest(words: &str, room: Vec2) -> Option<(Setting, f32)> {
        let faces = faces();
        let parts: Vec<&str> = words.split_whitespace().collect();
        // (Every way to break it into up to three lines.)
        let count = parts.len();
        let mut ways: Vec<Vec<String>> = vec![vec![parts.join(" ")]];
        for a in 1..count {
            ways.push(vec![parts[..a].join(" "), parts[a..].join(" ")]);
            for b in a + 1..count { ways.push(vec![parts[..a].join(" "), parts[a..b].join(" "), parts[b..].join(" ")]); }
        }
        ways.into_iter().filter_map(|lines| {
            let set = Setting::of(&lines.iter().map(String::as_str).collect::<Vec<_>>(), &faces)?;
            let scale = (room.x / set.size.x).min(room.y / set.size.y);
            Some((set, scale))
        }).max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

// ---- The plates it is put together of --------------------------------------------------------

/// Chances, the same every time from the same beginning.
struct Chance(u32);

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut v = self.0;
        v = (v ^ (v >> 16)).wrapping_mul(0x21f0_aaad);
        v = (v ^ (v >> 15)).wrapping_mul(0x735a_2d97);
        ((v ^ (v >> 15)) >> 8) as f32 / 16_777_216.0
    }

    fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.next()
    }
}

/// A sheet of plate, or a cut through it and what is on either side of that.
enum Sheet {
    Cut { faces: Vec2, at: f32, near: Box<Sheet>, far: Box<Sheet> },
    Whole(Tile),
}

/// A plate of the word: how light it is, which way it leans a little, and whether it is gone.
#[derive(Clone, Copy)]
struct Tile {
    tone: f32,
    leans: Vec2,
    gone: bool,
}

/// About how much of a word a plate is (units each way), its letters as large as in the picture this is made after; and
/// how large those are there (pixels a unit).
const TILE: f32 = 96.0;
const LARGE: f32 = 1.2;
/// How much of a letter may be gone.
const LACKS: f32 = 0.42;

impl Sheet {
    /// `corners` of plate cut until its parts are about `tile` units each way, `rivets` put in beside the corners of some
    /// of them; where some are `gone`, no two of those stand close.
    fn cut(corners: Vec<Vec2>, tile: f32, chance: &mut Chance, plate: Plate, rivets: &mut Vec<Vec2>, gone: &mut Vec<Vec2>) -> Sheet {
        let (min, max) = (corners.iter().copied().fold(Vec2::MAX, Vec2::min), corners.iter().copied().fold(Vec2::MIN, Vec2::max));
        let (size, area) = (max - min, corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| a.perp_dot(*b)).sum::<f32>().abs() / 2.0);
        if area < tile * tile * chance.between(0.7, 1.5) || size.min_element() < 26.0 {
            let middle = corners.iter().sum::<Vec2>() / corners.len() as f32;
            rivets.extend(corners.iter().filter(|_| chance.next() < 0.26).map(|c| *c + (middle - *c).normalize_or_zero() * 11.0));
            let blown = plate == Plate::Burnt && chance.next() < 0.45 && gone.iter().all(|other| other.distance(middle) > tile * 2.1);
            if blown { gone.push(middle); }
            return Sheet::Whole(Tile { tone: chance.between(0.92, 1.06), leans: vec2(chance.between(-0.05, 0.05), chance.between(-0.06, 0.06)), gone: blown });
        }
        // Across what is long, now and then at a slant.
        let across = if size.x > size.y * 1.25 { true } else if size.y > size.x * 1.25 { false } else { chance.next() < 0.5 };
        let slant = if chance.next() < 0.30 { chance.between(0.45, 0.80) * if chance.next() < 0.5 { -1.0 } else { 1.0 } } else { chance.between(-0.05, 0.05) };
        let faces = Vec2::from_angle(slant + if across { 0.0 } else { FRAC_PI_4 * 2.0 });
        let through = min + size * vec2(chance.between(0.36, 0.64), chance.between(0.36, 0.64));
        let at = faces.dot(through);
        let half = |side: f32| {
            let mut part = Vec::new();
            for (k, a) in corners.iter().enumerate() {
                let b = corners[(k + 1) % corners.len()];
                let (from, to) = ((faces.dot(*a) - at) * side, (faces.dot(b) - at) * side);
                if from >= 0.0 { part.push(*a); }
                if (from >= 0.0) != (to >= 0.0) { part.push(a.lerp(b, from / (from - to))); }
            }
            part
        };
        let (near, far) = (half(-1.0), half(1.0));
        if near.len() < 3 || far.len() < 3 {
            return Sheet::Whole(Tile { tone: 1.0, leans: Vec2::ZERO, gone: false });
        }
        Sheet::Cut { faces, at, near: Box::new(Sheet::cut(near, tile, chance, plate, rivets, gone)), far: Box::new(Sheet::cut(far, tile, chance, plate, rivets, gone)) }
    }

    /// The plate at a place, to be put back or cut further.
    fn plate(&mut self, place: Vec2) -> &mut Sheet {
        match self {
            Sheet::Whole(_) => self,
            Sheet::Cut { faces, at, near, far } => if faces.dot(place) < *at { near.plate(place) } else { far.plate(place) },
        }
    }

    /// Sees to it that no letter lacks more than [`LACKS`] of itself, or it could not be read: of a plate too much of
    /// which is gone the upper part is there again (a letter is told by its head), cut off along a seam of its own.
    fn mend(&mut self, casts: &[Cast]) {
        const STEP: f32 = 7.0;
        /// What stays gone of a plate is more of the letter than this, or all of the plate is there again.
        const WORTH: f32 = 0.10;
        for (k, cast) in casts.iter().enumerate() {
            let size = cast.max - cast.min;
            let places: Vec<Vec2> = (0..(size.x / STEP) as usize)
                .flat_map(|x| (0..(size.y / STEP) as usize).map(move |y| vec2(x as f32 + 0.5, y as f32 + 0.5) * STEP))
                .map(|off| cast.min + off)
                .filter(|place| cast.inside(*place).0 > 0.0)
                .collect();
            loop {
                // (Each plate that is gone, with the letter's places in it.)
                let mut gone: Vec<(*const Sheet, Vec<Vec2>)> = Vec::new();
                for place in &places {
                    let sheet = self.plate(*place);
                    if !matches!(sheet, Sheet::Whole(tile) if tile.gone) { continue; }
                    let sheet: *const Sheet = sheet;
                    match gone.iter_mut().find(|(other, _)| *other == sheet) {
                        Some((_, of)) => of.push(*place),
                        None => gone.push((sheet, vec![*place])),
                    }
                }
                let all = places.len() as f32;
                let over = gone.iter().map(|(_, of)| of.len()).sum::<usize>() as f32 - all * LACKS;
                if over <= 0.0 { break; }
                let Some((_, of)) = gone.into_iter().max_by_key(|(_, of)| of.len()) else { break };
                let left = of.len() as f32 - over;
                let plate = self.plate(of[0]);
                let Sheet::Whole(tile) = *plate else { break };
                let whole = Tile { gone: false, tone: tile.tone * 0.97, leans: -tile.leans };
                *plate = if left < all * WORTH {
                    Sheet::Whole(whole)
                } else {
                    let faces = Vec2::from_angle(FRAC_PI_4 * 2.0 + if k % 2 == 0 { 0.5 } else { -0.38 });
                    let mut down: Vec<f32> = of.iter().map(|place| faces.dot(*place)).collect();
                    down.sort_by(f32::total_cmp);
                    let at = down[(over.ceil() as usize).min(down.len() - 1)] + 0.5;
                    Sheet::Cut { faces, at, near: Box::new(Sheet::Whole(whole)), far: Box::new(Sheet::Whole(tile)) }
                };
            }
        }
    }

    /// The plate at a place, how far it is from there to the nearest seam, and which way that lies.
    fn at(&self, place: Vec2) -> (Tile, f32, Vec2) {
        let (mut here, mut nearest, mut toward) = (self, f32::MAX, Vec2::ZERO);
        loop {
            match here {
                Sheet::Whole(tile) => return (*tile, nearest, toward),
                Sheet::Cut { faces, at, near, far } => {
                    let off = faces.dot(place) - at;
                    if off.abs() < nearest { (nearest, toward) = (off.abs(), if off < 0.0 { *faces } else { -*faces }); }
                    here = if off < 0.0 { near } else { far };
                }
            }
        }
    }
}

// ---- Its plates by themselves ----------------------------------------------------------------

/// A corner of a plate, and whether its edge from there to the next is a seam, a cut through the letter, or the letter's
/// own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: Vec2,
    pub seam: bool,
}

/// A plate of a line of letters, for whoever makes solid ones of them.
#[derive(Clone, Debug)]
pub struct Piece {
    /// Round it, and round each hole in it. Down being greater, what is solid lies to the right of every edge as one goes
    /// along it: `(to - from).perp_dot(solid - from) > 0`.
    pub loops: Vec<Vec<Corner>>,
    /// Which letter of the line it is of.
    pub letter: usize,
    /// How light it is beside the others, and which way it leans a little.
    pub tone: f32,
    pub leans: Vec2,
    pub rivets: Vec<Vec2>,
}

/// A line of letters as the plates it is put together of, in units: from none on to the right, its capitals' heads at
/// none and their feet at [`Line::CAPITALS`].
#[derive(Clone, Debug)]
pub struct Line {
    pub wide: f32,
    /// How far up its tallest letter goes (an accent over a capital: less than none), and how far down its lowest.
    pub head: f32,
    pub foot: f32,
    pub pieces: Vec<Piece>,
}

impl Line {
    pub const CAPITALS: f32 = CAPITALS;
}

/// The least of a letter a plate is (square units): what a cut would leave smaller stays with the rest.
const LEAST: f32 = 260.0;

/// `words` cut out of plate in one line, each letter into plates about `tile` units each way (`f32::INFINITY`: whole).
/// Nothing where the system has no letters for them.
pub fn pieces(words: &str, tile: f32) -> Option<Line> {
    let letters = set(words, &faces())?;
    let (head, foot) = letters.iter().fold((0.0f32, CAPITALS), |(head, foot), l| (head.min(l.min.y), foot.max(l.max.y)));
    let wide = letters.iter().map(|l| l.max.x).fold(0.0, f32::max);
    let mut chance = Chance(words.chars().fold(0x811c_9dc5u32, |sum, sign| (sum ^ sign as u32).wrapping_mul(0x0100_0193)));
    let mut rivets = Vec::new();
    let round = vec![vec2(-1.0, head - 1.0), vec2(wide + 1.0, head - 1.0), vec2(wide + 1.0, foot + 1.0), vec2(-1.0, foot + 1.0)];
    let sheet = Sheet::cut(round, tile, &mut chance, Plate::Whole, &mut rivets, &mut Vec::new());
    let mut pieces = Vec::new();
    for (letter, shape) in letters.iter().enumerate() {
        let mut parts = Vec::new();
        parted(border(shape), &sheet, &mut parts);
        for (part, tile) in parts {
            for loops in apart(joined(part)) {
                // (Rivets, whole on it and no two on each other, where it is large enough to be held by some.)
                let large = loops.iter().map(|l| round_area(l)).sum::<f32>() > LEAST * 4.0;
                let clear = |at: Vec2| within(&loops, at) && loops.iter().all(|l| l.iter().zip(l.iter().cycle().skip(1)).all(|(a, b)| off(at, a.at, b.at) > HEAD + 3.0));
                let mut held: Vec<Vec2> = Vec::new();
                for rivet in rivets.iter().filter(|_| large) {
                    if clear(*rivet) && held.iter().all(|other| other.distance(*rivet) > 12.0) { held.push(*rivet); }
                }
                pieces.push(Piece { loops, letter, tone: tile.tone, leans: tile.leans, rivets: held });
            }
        }
    }
    Some(Line { wide, head, foot, pieces })
}

/// How far `at` is from the edge between two corners.
fn off(at: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    at.distance(a + along * ((at - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0))
}

/// The edges round what is solid, in no order: from, to, and whether it is a seam.
type Border = Vec<(Vec2, Vec2, bool)>;

/// A letter's own, all of them going the same way round it, meeting where they meet.
fn border(letter: &Letter) -> Border {
    let mut corners: Vec<Vec2> = Vec::new();
    let mut corner = |at: Vec2| match corners.iter().find(|c| c.distance_squared(at) < 0.06 * 0.06) {
        Some(known) => *known,
        None => {
            corners.push(at);
            at
        }
    };
    letter.outline().into_iter().filter_map(|(from, to, faces)| {
        let (from, to) = (corner(from), corner(to));
        if from == to { return None; }
        Some(if (to - from).perp_dot(-faces) > 0.0 { (from, to, false) } else { (to, from, false) })
    }).collect()
}

/// How much there is inside of it (square units).
fn area(border: &Border) -> f32 {
    border.iter().map(|(a, b, _)| a.perp_dot(*b)).sum::<f32>() / 2.0
}

/// How much there is within a way round it: less than none round a hole.
fn round_area(corners: &[Corner]) -> f32 {
    corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| a.at.perp_dot(b.at)).sum::<f32>() / 2.0
}

/// What of it is on either side of a cut, the cut closing both: nearer than `at` along `faces`, and farther.
fn split(border: &Border, faces: Vec2, at: f32) -> (Border, Border) {
    // (Through no corner of it: a hair farther then.)
    let mut at = at;
    for _ in 0..32 {
        if border.iter().all(|(a, ..)| (faces.dot(*a) - at).abs() > 0.02) { break; }
        at += 0.047;
    }
    let along = faces.perp();
    let (mut near, mut far, mut through) = (Vec::new(), Vec::new(), Vec::new());
    for &(a, b, seam) in border {
        let (from, to) = (faces.dot(a) - at, faces.dot(b) - at);
        if from < 0.0 && to < 0.0 {
            near.push((a, b, seam));
        } else if from >= 0.0 && to >= 0.0 {
            far.push((a, b, seam));
        } else {
            let middle = a.lerp(b, from / (from - to));
            let (first, then) = if from < 0.0 { (&mut near, &mut far) } else { (&mut far, &mut near) };
            first.push((a, middle, seam));
            then.push((middle, b, seam));
            through.push(middle);
        }
    }
    // Along the cut it is solid from the first edge met to the second, from the third to the fourth.
    through.sort_by(|a, b| along.dot(*a).total_cmp(&along.dot(*b)));
    for pair in through.chunks_exact(2) {
        near.push((pair[0], pair[1], true));
        far.push((pair[1], pair[0], true));
    }
    (near, far)
}

/// A letter cut as `sheet` is, each part with its plate's looks.
fn parted(border: Border, sheet: &Sheet, out: &mut Vec<(Border, Tile)>) {
    match sheet {
        Sheet::Whole(tile) => out.push((border, *tile)),
        Sheet::Cut { faces, at, near, far } => {
            let (a, b) = split(&border, *faces, *at);
            let (of_a, of_b) = (area(&a), area(&b));
            if of_a < LEAST || of_b < LEAST {
                parted(border, if of_a < of_b { far } else { near }, out);
            } else {
                parted(a, near, out);
                parted(b, far, out);
            }
        }
    }
}

/// Edges put one after the other: every way round.
fn joined(mut border: Border) -> Vec<Vec<Corner>> {
    let mut loops = Vec::new();
    while let Some((from, to, seam)) = border.pop() {
        let (mut round, mut here, mut goes) = (vec![Corner { at: from, seam }], to, to - from);
        while here != from {
            // (Where two parts touch in a corner, the sharpest turn to the right: each stays itself.)
            let next = (0..border.len()).filter(|k| border[*k].0 == here).max_by(|a, b| {
                let turn = |k: usize| goes.angle_to(border[k].1 - border[k].0);
                turn(*a).total_cmp(&turn(*b))
            });
            let Some(next) = next else { break };
            let (a, b, seam) = border.swap_remove(next);
            round.push(Corner { at: a, seam });
            (here, goes) = (b, b - a);
        }
        if here == from { loops.push(simple(round)); }
    }
    loops.retain(|l| l.len() >= 3 && round_area(l).abs() > 1.0);
    loops
}

/// A way round without corners that are none: on the line from the one before to the one after, or on top of them.
fn simple(mut round: Vec<Corner>) -> Vec<Corner> {
    loop {
        let count = round.len();
        if count < 4 { return round; }
        let spare = (0..count).find(|&k| {
            let (before, this, after) = (round[(k + count - 1) % count], round[k], round[(k + 1) % count]);
            let (come, go) = (this.at - before.at, after.at - this.at);
            go.length() < 0.35 || (before.seam == this.seam && come.dot(go) > 0.0 && off(this.at, before.at, after.at) < 0.06)
        });
        match spare {
            Some(k) => { round.remove(k); }
            None => return round,
        }
    }
}

/// Whether `at` is inside of it, its holes left out.
fn within(loops: &[Vec<Corner>], at: Vec2) -> bool {
    let mut over = false;
    for (a, b) in loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1))) {
        let (a, b) = (a.at, b.at);
        if (a.y <= at.y) != (b.y <= at.y) && at.x < a.x + (b.x - a.x) * (at.y - a.y) / (b.y - a.y) { over = !over; }
    }
    over
}

/// Ways round sorted into what hangs together: each way round something solid with those round the holes in it.
fn apart(loops: Vec<Vec<Corner>>) -> Vec<Vec<Vec<Corner>>> {
    let (mut solid, holes): (Vec<_>, Vec<_>) = loops.into_iter().partition(|l| round_area(l) > 0.0);
    solid.sort_by(|a, b| round_area(a).total_cmp(&round_area(b)));
    let mut parts: Vec<Vec<Vec<Corner>>> = solid.into_iter().map(|l| vec![l]).collect();
    for hole in holes {
        // (The smallest it is in. By the middle of an edge: a corner may touch.)
        let at = hole[0].at.midpoint(hole[1].at);
        if let Some(part) = parts.iter_mut().find(|part| within(&part[..1], at)) { part.push(hole); }
    }
    parts
}

// ---- What is seen of it ----------------------------------------------------------------------

/// How much smaller its back is than its front, seen from before its middle: how deep it is.
const DEEP: f32 = 0.070;
/// How far round it its picture goes, for its shadow (units).
const ROUND: f32 = 44.0;
/// How wide the edge of its plate is (units).
const BEVEL: f32 = 2.1;
/// A rivet's head, from its middle (units); half a seam.
const HEAD: f32 = 2.9;
const SEAM: f32 = 0.95;

/// What a word is made of: brighter than the emblem's armour, and a burnt one's.
const PLATE: Metal = Metal(vec3(0.89, 0.88, 0.785), ARMOUR.1);
const IRON: Metal = Metal(vec3(0.66, 0.62, 0.57), vec3(1.0, 0.86, 0.74));

/// A letter as it is looked up: where it is, its edges and which way each faces, and what is on it.
struct Cast {
    min: Vec2,
    max: Vec2,
    edges: Vec<Edge>,
    rivets: Vec<Vec2>,
    scratches: Vec<Scratch>,
}

/// An edge: from, along (and how long that is, squared), the way it faces, and how far out in that it lies.
struct Edge { from: Vec2, along: Vec2, long: f32, faces: Vec2, out: f32 }

/// A scratch: from, along, how long that is squared, how deep.
struct Scratch { from: Vec2, along: Vec2, long: f32, deep: f32 }

impl Cast {
    fn of(letter: &Letter, rivets: &[Vec2], scratches: &mut Vec<Scratch>) -> Cast {
        let edges = letter.outline().into_iter().map(|(from, to, faces)| {
            let along = to - from;
            Edge { from, along, long: along.length_squared(), faces, out: faces.dot(from) }
        }).collect();
        let mut cast = Cast { min: letter.min, max: letter.max, edges, rivets: Vec::new(), scratches: Vec::new() };
        for rivet in rivets {
            // (Whole on the plate, and no two on each other.)
            if cast.over(*rivet, 0.0) && cast.inside(*rivet).0 > HEAD + 2.5 && cast.rivets.iter().all(|other| other.distance(*rivet) > 12.0) { cast.rivets.push(*rivet); }
        }
        let (min, max) = (cast.min - Vec2::splat(4.0), cast.max + Vec2::splat(4.0));
        let mut k = 0;
        while k < scratches.len() {
            let middle = scratches[k].from + scratches[k].along * 0.5;
            if middle.cmpge(min).all() && middle.cmple(max).all() { cast.scratches.push(scratches.swap_remove(k)); } else { k += 1; }
        }
        cast
    }

    /// Whether `at` is over the box the letter is in, `round` wider each way.
    fn over(&self, at: Vec2, round: f32) -> bool {
        at.x > self.min.x - round && at.x < self.max.x + round && at.y > self.min.y - round && at.y < self.max.y + round
    }

    /// How far inside of it `at` is (outside of it, less than none), and which way the edge next to that faces.
    fn inside(&self, at: Vec2) -> (f32, Vec2) {
        let (mut nearest, mut faces, mut over) = (f32::MAX, Vec2::ZERO, false);
        for edge in &self.edges {
            let off = at - edge.from;
            let share = (off.dot(edge.along) / edge.long).clamp(0.0, 1.0);
            let away = off - edge.along * share;
            let far = away.length_squared();
            // (At a corner both edges are as near: the one it lies more before.)
            if far < nearest - 1e-4 || (far < nearest + 1e-4 && away.dot(edge.faces).abs() > away.dot(faces).abs()) { (nearest, faces) = (far, edge.faces); }
            // (Inside, an odd number of edges lie to the one side.)
            let (a, b) = (edge.from.y, edge.from.y + edge.along.y);
            if (a <= at.y) != (b <= at.y) && (a <= at.y) == (edge.along.perp_dot(off) > 0.0) { over = !over; }
        }
        let far = nearest.sqrt();
        (if over { far } else { -far }, faces)
    }

    /// Its side as seen at `at`, outside of its front, from before `eye`: how deep in that is (none at the front, one at
    /// its back), and which way it faces.
    fn side(&self, at: Vec2, eye: Vec2) -> Option<(f32, Vec2)> {
        let ray = at - eye;
        let mut found: Option<(f32, Vec2)> = None;
        for edge in &self.edges {
            // Where the look past `at`, going in, meets the plane its side is in.
            let toward = edge.faces.dot(ray);
            let grown = (edge.out - edge.faces.dot(eye)) / toward;
            if !(1.0..=1.0 / (1.0 - DEEP)).contains(&grown) {
                continue;
            }
            let share = (eye + ray * grown - edge.from).dot(edge.along) / edge.long;
            let deep = (1.0 - 1.0 / grown) / DEEP;
            if (-1e-4..=1.0 + 1e-4).contains(&share) && found.is_none_or(|(d, _)| deep < d) { found = Some((deep, edge.faces)); }
        }
        found
    }
}

/// `words` cut out of armour plate, a picture of it as large as fits in each of `rooms` (pixels): one word, its plates the
/// same in all of them. It is cut for the first of the rooms, and is in as many lines as makes its letters the largest
/// there, one under the other from the left. `line`: how many of the pictures' pixels a line is that is to be seen. Nothing
/// where the system has no letters for them.
pub fn word<const N: usize>(words: &str, rooms: [[usize; 2]; N], line: f32, plate: Plate) -> Option<[Word; N]> {
    let rooms = rooms.map(|room| vec2(room[0] as f32, room[1] as f32));
    let (set, first) = Setting::largest(words, *rooms.first()?)?;
    let scales = rooms.map(|room| (room / set.size).min_element());
    if !scales.iter().all(|scale| (0.02..40.0).contains(scale)) {
        return None;
    }
    let seed = words.chars().fold(0x811c_9dc5u32, |sum, sign| (sum ^ sign as u32).wrapping_mul(0x0100_0193));
    let mut chance = Chance(seed);
    let mut rivets = Vec::new();
    let (min, max) = (Vec2::ZERO, set.size);
    // (Fewer plates in small letters: seams there would be all there is to see.)
    let tile = TILE * (LARGE * line / first).clamp(1.0, 2.2).powf(0.8);
    let mut sheet = Sheet::cut(vec![min, vec2(max.x, min.y), max, vec2(min.x, max.y)], tile, &mut chance, plate, &mut rivets, &mut Vec::new());
    let mut scratches: Vec<Scratch> = (0..(set.size.x * set.size.y / 1500.0) as usize).map(|_| {
        let from = vec2(chance.between(0.0, max.x), chance.between(0.0, max.y));
        // (Along, rather than down; most of them faint.)
        let along = Vec2::from_angle(chance.between(-1.15, 0.55)) * chance.between(8.0, 58.0);
        Scratch { from, along, long: along.length_squared(), deep: chance.next().powi(2) * 0.9 + 0.14 }
    }).collect();
    let casts: Vec<Cast> = set.letters.iter().map(|letter| Cast::of(letter, &rivets, &mut scratches)).collect();
    if plate == Plate::Burnt { sheet.mend(&casts); }
    Some(scales.map(|scale| pictured(set.size, &casts, &sheet, plate, seed, scale, line)))
}

/// A word (as large as that in units, its letters `casts`, its plates `sheet`) as a picture of `scale` pixels a unit.
fn pictured(whole: Vec2, casts: &[Cast], sheet: &Sheet, plate: Plate, seed: u32, scale: f32, line: f32) -> Word {
    let round = Vec2::splat(ROUND);
    let size = ((whole + round * 2.0) * scale).ceil();
    let (wide, high) = (size.x as usize, size.y as usize);
    let press = Press { unit: scale, fine: 1.0 / scale, line, grain: Grain::get().at(scale), from: [(seed >> 5) as usize % Grain::SIDE, (seed >> 17) as usize % Grain::SIDE], brushed: 1.0 };
    let lamp = Light::STILL.lamp.normalize();
    let lit = Lit { lamp, half: (lamp + Vec3::Z).normalize(), low: Vec3::ZERO, turn: Light::STILL.turn };
    let eye = whole / 2.0;
    let seen = Seen { press: &press, lit: &lit, sheet, plate, high: whole.y };

    // Its front and its sides, and how much of each pixel they are.
    let mut pixels = vec![[0.0f32; 4]; wide * high];
    pixels.par_chunks_mut(wide).enumerate().for_each(|(y, row)| {
        for (x, out) in row.iter_mut().enumerate() {
            let at = (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * press.fine - round;
            // (A letter's side is seen toward the middle of the word: from there, the letter is on the way out.)
            let grown = eye + (at - eye) * (1.0 / (1.0 - DEEP));
            let near = |cast: &&Cast| cast.over(at, 2.0) || cast.over(grown, 2.0) || (cast.min.x - 2.0 < at.x.max(grown.x) && cast.max.x + 2.0 > at.x.min(grown.x) && cast.min.y - 2.0 < at.y.max(grown.y) && cast.max.y + 2.0 > at.y.min(grown.y));
            let front = casts.iter().filter(near).map(|cast| (cast, cast.inside(at))).max_by(|a, b| a.1.0.total_cmp(&b.1.0));
            let mut colour = Vec3::ZERO;
            let mut covered = 0.0;
            if let Some((cast, (inside, faces))) = front {
                covered = press.cover(inside);
                if covered > 0.0 { colour = seen.front(cast, at, inside, faces) * covered; }
            }
            if covered < 1.0 {
                // (Four looks a pixel, for its edges.)
                let (mut sides, mut hits) = (Vec3::ZERO, 0.0);
                for off in [vec2(-0.25, -0.25), vec2(0.25, -0.25), vec2(-0.25, 0.25), vec2(0.25, 0.25)] {
                    let look = at + off * press.fine;
                    if let Some((deep, faces)) = casts.iter().filter(near).filter_map(|cast| cast.side(look, eye)).min_by(|a, b| a.0.total_cmp(&b.0)) {
                        sides += seen.side(look, deep, faces);
                        hits += 0.25;
                    }
                }
                let left = 1.0 - covered;
                colour += sides * 0.25 * left;
                covered += hits * left;
            }
            *out = [colour.x, colour.y, colour.z, covered];
        }
    });

    // What it throws on the wall behind it: soft, down and to the right; and close round its foot, all round.
    let shadow = Shadow::of(&pixels, wide, high, scale);
    let picture = pixels.par_iter().enumerate().map(|(k, [r, g, b, covered])| {
        let dark = shadow.at((k % wide) as f32, (k / wide) as f32) * (1.0 - covered);
        Color32::from_rgba_premultiplied(byte(*r), byte(*g), byte(*b), byte(covered + dark))
    }).collect();
    let faces = egui::Rect::from_min_max(pos2(ROUND * scale, ROUND * scale), pos2((ROUND + whole.x) * scale, (ROUND + whole.y) * scale));
    Word { image: ColorImage::new([wide, high], picture), faces }
}

/// What the front and the sides of a word are seen by.
struct Seen<'a> { press: &'a Press<'a>, lit: &'a Lit, sheet: &'a Sheet, plate: Plate, high: f32 }

impl Seen<'_> {
    /// Its front at `at`, `inside` units in from an edge that `faces` that way.
    fn front(&self, cast: &Cast, at: Vec2, inside: f32, faces: Vec2) -> Vec3 {
        let press = self.press;
        let (tile, seam, toward) = self.sheet.at(at);
        let speck = press.speck(at * 0.37 + vec2(19.0, 53.0));
        let grime = f32::from(speck.grime) / 255.0;
        let wide = SEAM.max(press.line * press.fine * 0.35);
        // (Where a plate is gone, its edge alone is there.)
        let gone = if tile.gone { press.cover(inside - BEVEL * 0.6) } else { 0.0 };
        if gone >= 1.0 {
            return self.gone(at, seam - wide, toward, inside);
        }
        // (Brushed from side to side, in long fine lines.)
        let mut place = press.metal(at * vec2(0.20, 1.45), 1.0, inside, faces, BEVEL, 0.7);
        let leans = tile.leans.to_array().map(|v| (v * 8192.0) as i16);
        for k in 0..2 { place.leans[k] = place.leans[k].saturating_add(leans[k]); }
        for scratch in &cast.scratches {
            // (Deepest where it began.)
            let off = at - scratch.from;
            let share = (off.dot(scratch.along) / scratch.long).clamp(0.0, 1.0);
            let deep = press.cover((0.42f32).max(press.line * press.fine * 0.4) - (off - scratch.along * share).length()) * scratch.deep * (1.0 - 0.85 * share);
            if deep > 0.0 { place.tone = place.tone.saturating_add((74.0 * deep) as u8); }
        }
        if inside > BEVEL {
            // The seam, dark; the lip of the plate under it, or to its right, catches the light.
            let lip = (1.0 - ((seam - wide) / 0.9).abs()).max(0.0) * (toward.dot(self.lit.lamp.truncate())).max(0.0);
            place.worn = place.worn.max(byte(0.42 * lip));
        }
        dim(&mut place, 0.93 * press.cover(wide - seam));
        for rivet in &cast.rivets {
            let away = at - *rivet;
            let far = away.length();
            if far < HEAD {
                let much = press.cover(HEAD - far);
                let head = press.head(at, 1.0, away, HEAD);
                if much >= 0.5 { place = Place { tone: head.tone.saturating_add(12), ..head }; } else { dim(&mut place, 0.6); }
            } else if far < HEAD * 2.2 {
                // (Round it its shadow.)
                dim(&mut place, 0.62 * soft_shadow(HEAD * 0.9 - (away - vec2(0.7, 1.0)).length(), 0.9));
            }
        }
        // A little lighter toward its head than at its foot.
        let level = 1.07 - 0.17 * (at.y / self.high).clamp(0.0, 1.0);
        let metal = match self.plate {
            Plate::Whole => self.lit.metal(&place, PLATE) * (tile.tone * level),
            Plate::Burnt => {
                // Scorched in patches, more toward its foot, where it burnt.
                let coarse = f32::from(press.speck(at * 0.16 + vec2(71.0, 7.0)).grime) / 255.0;
                let burnt = ((coarse * 0.8 + grime * 0.35 + 0.30 * at.y / self.high - 0.52) / 0.30).clamp(0.0, 1.0);
                let metal = self.lit.metal(&place, IRON) * (tile.tone * level);
                // (Fires still burn down there: their light on every edge that looks that way.)
                let edge = press.cover(BEVEL - inside) * faces.dot(vec2(0.25, 0.97)).max(0.0);
                metal.lerp(metal * vec3(0.20, 0.17, 0.16), burnt) + vec3(0.62, 0.17, 0.06) * edge * (0.35 + 0.65 * at.y / self.high)
            }
        };
        if gone > 0.0 { metal.lerp(self.gone(at, seam - wide, toward, inside), gone) } else { metal }
    }

    /// Where a plate is gone: the dark behind it, in the shadow of what still stands round it.
    fn gone(&self, at: Vec2, seam: f32, toward: Vec2, inside: f32) -> Vec3 {
        let press = self.press;
        let speck = press.speck(at * 0.8 + vec2(5.0, 90.0));
        let (grime, rough) = (f32::from(speck.grime) / 255.0, f32::from(speck.rough) / 255.0);
        // (Deep under the edges the light comes over, less so under the others.)
        let from = -self.lit.lamp.truncate().normalize();
        let under = |edge: f32, way: Vec2| soft_shadow(7.0 * way.dot(-from).max(0.0) + 1.5 - edge, 1.6);
        let dark = under(seam.max(0.0), toward).max(soft_shadow(1.2 - inside + BEVEL, 1.2));
        // Ribs that held it, across and down.
        let rib = |v: f32| ((v / 17.0).rem_euclid(1.0) - 0.5).abs() * 17.0;
        let (across, down) = (rib(at.y), rib(at.x));
        let bar = press.cover(1.9 - across).max(press.cover(1.9 - down));
        let back = vec3(0.045, 0.046, 0.046) * (0.6 + 0.8 * grime);
        let steel = vec3(0.165, 0.160, 0.150) * (0.55 + 0.6 * rough);
        // (The torn edge that looks up to the light.)
        let lip = (1.0 - (seam / 0.9).abs()).max(0.0) * toward.dot(from).max(0.0);
        back.lerp(steel, bar) * (1.0 - 0.88 * dark) + vec3(0.42, 0.38, 0.32) * lip * 0.7
    }

    /// Its side, so deep in, that faces that way.
    fn side(&self, at: Vec2, deep: f32, faces: Vec2) -> Vec3 {
        let speck = self.press.speck(at * vec2(0.6, 0.6) + vec2(31.0, 11.0));
        let grime = f32::from(speck.grime) / 255.0;
        let light = faces.dot(self.lit.lamp.truncate().normalize()).max(0.0);
        let steel = match self.plate { Plate::Whole => vec3(0.30, 0.325, 0.34), Plate::Burnt => vec3(0.17, 0.155, 0.145) };
        let mut seen = steel * ((0.11 + 0.75 * light) * (0.55 + 0.8 * grime) * (1.0 - 0.72 * deep.clamp(0.0, 1.0)));
        if self.plate == Plate::Burnt { seen += vec3(0.30, 0.075, 0.025) * (faces.y.max(0.0) * (1.0 - deep) * (0.3 + 0.7 * at.y / self.high)); }
        seen
    }
}

/// What a word throws on the wall, a quarter as large each way.
struct Shadow { side: [usize; 2], far: Vec<f32>, close: Vec<f32>, moved: Vec2 }

impl Shadow {
    const LESS: usize = 4;

    fn of(pixels: &[[f32; 4]], wide: usize, high: usize, scale: f32) -> Shadow {
        let side = [wide.div_ceil(Self::LESS), high.div_ceil(Self::LESS)];
        // (`blur` softens a square: as wide as the longer way.)
        let square = side[0].max(side[1]);
        let mut close = vec![0.0f32; square * square];
        for y in 0..side[1] {
            for x in 0..side[0] {
                let at = ((y * Self::LESS + Self::LESS / 2).min(high - 1)) * wide + (x * Self::LESS + Self::LESS / 2).min(wide - 1);
                close[y * square + x] = pixels[at][3];
            }
        }
        let small = scale / Self::LESS as f32;
        let mut far = close.clone();
        blur(&mut close, square, 2.4 * small);
        blur(&mut far, square, 7.0 * small);
        let cropped = |field: Vec<f32>| (0..side[1]).flat_map(|y| field[y * square..][..side[0]].to_vec()).collect();
        Shadow { side, far: cropped(far), close: cropped(close), moved: vec2(9.0, 13.0) * small }
    }

    /// How dark the pixel at `x`, `y` is.
    fn at(&self, x: f32, y: f32) -> f32 {
        let on = (vec2(x, y) + Vec2::splat(0.5)) / Self::LESS as f32 - Vec2::splat(0.5);
        let read = |field: &[f32], at: Vec2| {
            let at = at.clamp(Vec2::ZERO, vec2(self.side[0] as f32 - 1.001, self.side[1] as f32 - 1.001).max(Vec2::ZERO));
            let (x, y) = (at.x as usize, at.y as usize);
            let (fx, fy) = (at.x - x as f32, at.y - y as f32);
            let of = |x: usize, y: usize| field[y.min(self.side[1] - 1) * self.side[0] + x.min(self.side[0] - 1)];
            (of(x, y) * (1.0 - fx) + of(x + 1, y) * fx) * (1.0 - fy) + (of(x, y + 1) * (1.0 - fx) + of(x + 1, y + 1) * fx) * fy
        };
        1.0 - (1.0 - 0.80 * read(&self.far, on - self.moved)) * (1.0 - 0.72 * read(&self.close, on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(sign: char) -> Letter {
        set(&sign.to_string(), &faces()).expect("a letter of the interface's own").remove(0)
    }

    /// Every round letter is cut straight: its edges go across, down or half way between them, as plate is cut, and it
    /// stays as large as it was drawn.
    #[test]
    fn round_letters_are_cut_straight() {
        for sign in ['O', 'D', 'C', '0', 'О', 'U'] {
            let cut = letter(sign);
            let edges: Vec<(Vec2, Vec2)> = cut.edges().collect();
            assert!((8..=44).contains(&edges.len()), "{sign} has {} edges", edges.len());
            let across: f32 = edges.iter().map(|(a, b)| a.distance(*b)).sum();
            // (The curves' own ends may lean a little; what is long does not.)
            let crooked: f32 = edges.iter().filter(|(a, b)| {
                let eighth = (*b - *a).to_angle() / FRAC_PI_4;
                (eighth - eighth.round()).abs() > 0.12
            }).map(|(a, b)| a.distance(*b)).sum();
            assert!(crooked < across * 0.16, "{sign}: {crooked} of {across} is at no right or half right angle");
            assert!(cut.min.y > -7.0 && cut.max.y < CAPITALS + 7.0 && cut.max.y - cut.min.y > CAPITALS * 0.96, "{sign} from {} to {}", cut.min.y, cut.max.y);
        }
        assert_eq!(letter('I').edges().count(), 4, "what was straight is as it was");
        // (One drawn as nothing but a curve, all the way round, is there too.)
        let ring: Vec<Stroke> = (0..4).map(|k| {
            let [a, b] = [k, k + 1].map(|k| Vec2::from_angle(k as f32 * FRAC_PI_4 * 2.0) * 60.0);
            let out = |p: Vec2, q: Vec2| p + (p + q - p - p * p.dot(q) / 3600.0) * 0.5523;
            Stroke::Curve([a, out(a, b), out(b, a), b])
        }).collect();
        let round = straight(&ring, |p| p);
        assert_eq!(round.len(), 8, "{round:?}");
    }

    /// Letters stand as far apart to the eye: nearer than their boxes where they lean from each other, and never on each
    /// other.
    #[test]
    fn letters_stand_apart_to_the_eye() {
        let faces = faces();
        for words in ["VICTORY", "DEFEAT", "AVATAR", "ПЕРЕМОГА", "LTJA"] {
            let letters = set(words, &faces).expect("letters");
            for pair in letters.windows(2) {
                let nearest = (0..40).filter_map(|k| {
                    let (top, foot) = (k as f32 * 5.0, (k + 1) as f32 * 5.0);
                    Some(pair[1].reach(top, foot)?.0 - pair[0].reach(top, foot)?.1)
                }).fold(f32::MAX, f32::min);
                assert!(nearest > NEAREST - 1.5, "{words}: {nearest} apart");
            }
        }
        let [upright, leaning] = ["HH", "AV"].map(|words| { let l = set(words, &faces).expect("letters"); l[1].min.x - l[0].max.x });
        assert!(leaning < upright - 4.0, "A and V go into each other's room: {leaning}, and {upright} between two H");
    }

    /// The inside of a letter is inside, its holes are not, whichever way round the font draws its outlines.
    #[test]
    fn a_letters_holes_are_holes() {
        for sign in ['O', 'A', 'R', 'D', 'Й', 'Ä'] {
            let cut = letter(sign);
            let cast = Cast::of(&cut, &[], &mut Vec::new());
            let stem = vec2(cut.min.x + 12.0, 150.0);
            assert!(cast.inside(stem).0 > 0.0 || sign == 'A', "{sign}'s stem");
            assert!(cast.inside(cut.min - Vec2::splat(9.0)).0 < 0.0, "beside {sign}");
            // Just inside an edge it is inside, just outside not.
            for edge in &cast.edges {
                let middle = edge.from + edge.along * 0.5;
                if edge.long < 64.0 { continue; }
                assert!(cast.inside(middle - edge.faces * 0.5).0 > 0.0 && cast.inside(middle + edge.faces * 0.5).0 < 0.0, "{sign} at {middle:?}");
            }
        }
    }

    /// However a burnt word's plates are cut, and however many of them are gone, most of every letter is there; the others
    /// that are gone stay so.
    #[test]
    fn a_burnt_word_is_still_read() {
        let set = Setting::of(&["DEFEAT"], &faces()).expect("letters");
        let casts: Vec<Cast> = set.letters.iter().map(|letter| Cast::of(letter, &[], &mut Vec::new())).collect();
        let mut lacking = 0;
        for seed in 0..40 {
            let tile = TILE * (1.0 + seed as f32 * 0.03);
            let size = set.size;
            let mut sheet = Sheet::cut(vec![Vec2::ZERO, vec2(size.x, 0.0), size, vec2(0.0, size.y)], tile, &mut Chance(seed * 7919 + 1), Plate::Burnt, &mut Vec::new(), &mut Vec::new());
            sheet.mend(&casts);
            for cast in &casts {
                let (mut all, mut gone) = (0, 0);
                for k in 0..4000 {
                    let place = cast.min + (cast.max - cast.min) * vec2((k % 50) as f32 + 0.5, (k / 50) as f32 + 0.5) / vec2(50.0, 80.0);
                    if cast.inside(place).0 <= 0.0 { continue; }
                    all += 1;
                    gone += usize::from(sheet.at(place).0.gone);
                }
                assert!(gone as f32 <= all as f32 * (LACKS + 0.05), "{gone} of {all} is gone, from seed {seed}");
                lacking += usize::from(gone > 0);
            }
        }
        assert!(lacking > 40, "a burnt word has been through something: {lacking}");
    }

    /// A word is in as many lines as makes its letters the largest, as large as its room, and always the same.
    #[test]
    fn a_word_fills_its_room() {
        let (one, _) = Setting::largest("VICTORY", vec2(800.0, 220.0)).expect("a word");
        let (two, scale) = Setting::largest("MISSION ACCOMPLISHED", vec2(800.0, 220.0)).expect("two words");
        assert!((one.size.y - CAPITALS).abs() < 0.01, "{}", one.size.y);
        assert!(two.size.y > 2.0 * CAPITALS, "in two lines");
        assert!((two.size.x * scale).max(two.size.y * scale / 220.0 * 800.0) > 799.0);
        let [a, b] = [0, 1].map(|_| word("DEFEAT", [[300, 90]], 1.0, Plate::Burnt).expect("a word")[0].clone());
        assert_eq!(a.image.pixels, b.image.pixels);
        assert!(a.faces.width() <= 301.0 && a.faces.height() <= 91.0 && a.faces.width() > 200.0, "{:?}", a.faces);
        let [wide, high] = a.image.size;
        // All of it is in the picture, its shadow too: nothing at the edges.
        let edge = (0..wide).flat_map(|x| [x, (high - 1) * wide + x]).chain((0..high).flat_map(|y| [y * wide, y * wide + wide - 1]));
        assert!(edge.map(|k| a.image.pixels[k].a()).max().unwrap_or(255) < 30);
        // Its letters' faces are lighter than its sides, and both are there.
        let light = a.image.pixels.iter().filter(|p| p.a() == 255 && p.r() > 70).count();
        let dark = a.image.pixels.iter().filter(|p| p.a() == 255 && p.r() <= 40).count();
        assert!(light > 1500 && dark > 400, "{light} light, {dark} dark");
    }

    /// Two sizes of a word are one word: what is gone of the one is gone of the other, and it is in as many lines. (Shown
    /// large over the battlefield, then smaller in its place: its plates do not change on the way.)
    #[test]
    fn a_word_in_two_sizes_is_one_word() {
        for (words, rooms) in [("DEFEAT", [[300, 90], [660, 240]]), ("MISSION FAILED", [[360, 160], [900, 200]])] {
            let made = word(words, rooms, 1.0, Plate::Burnt).expect("a word");
            // How light each is in so many places of its letters.
            let [small, large] = made.each_ref().map(|word| {
                let (from, size) = (word.faces.min, word.faces.size());
                (0..60 * 18).map(|k| {
                    let middle = from + size * egui::vec2(((k % 60) as f32 + 0.5) / 60.0, ((k / 60) as f32 + 0.5) / 18.0);
                    let half = size / egui::vec2(120.0, 36.0);
                    let (mut sum, mut count) = (0.0, 0.0);
                    for y in (middle.y - half.y) as usize..=(middle.y + half.y) as usize {
                        for x in (middle.x - half.x) as usize..=(middle.x + half.x) as usize {
                            sum += f32::from(word.image.pixels[y * word.image.size[0] + x].r());
                            count += 1.0;
                        }
                    }
                    sum / count
                }).collect::<Vec<f32>>()
            });
            assert!((made[0].faces.aspect_ratio() - made[1].faces.aspect_ratio()).abs() < 0.01, "{words} in as many lines");
            let apart = small.iter().zip(&large).map(|(a, b)| (a - b).abs()).sum::<f32>() / small.len() as f32;
            assert!(apart < 5.5, "{words}: {apart} apart");
        }
    }

    /// What the results say, in every language: letters for all of it (where the system has the script).
    #[test]
    fn every_languages_letters_are_there() {
        let faces = faces();
        for words in ["SIEG NIEDERLAGE ÜBERRANNT", "DÉFAITE", "ZWYCIĘSTWO", "VITÓRIA MISSÃO", "ПОБЕДА ПОРАЖЕНИЕ", "ПЕРЕМОГА ПОРАЗКА Ї Ґ", "ZAFER YENİLGİ GÖREV BAŞARISIZ", "VITTORIA È Ù"] {
            assert!(set(words, &faces).is_some(), "{words}");
        }
        assert!(set("\u{e000}", &faces).is_none(), "no box in place of a letter there is not");
    }

    /// A picture of what it makes, for the eye (`TA_LOOK_OUT=<folder>`; `TA_LOOK_WORDS=a,b`).
    /// Cut into plates by themselves, a letter is all there, once: every place in it is in one plate and no more, every
    /// plate is closed, and holds its rivets.
    #[test]
    fn a_letters_plates_are_the_whole_letter_once() {
        const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789&.,'-/()!?:ÄÖÜÉÈÊÀÂÇÑÍÓÚÃÕĄĆĘŁŃŚŹŻİĞŞБГДЖЗИЙЛПФЦЧШЩЪЫЬЭЮЯЄІЇҐabcdefghijklmnopqrstuvwxyz";
        let own = faces();
        for sign in LETTERS.chars() {
            let whole = set(&sign.to_string(), &own[..1]).unwrap_or_else(|| panic!("{sign} is the interface's own")).remove(0);
            let whole = whole.moved(vec2(-whole.min.x, 0.0));
            let round = border(&whole);
            for (from, ..) in &round {
                let (out, back) = (round.iter().filter(|e| e.0 == *from).count(), round.iter().filter(|e| e.1 == *from).count());
                assert_eq!(out, back, "{sign}: its border is open at {from}");
            }
            let all = area(&round);
            assert!(all > 60.0, "{sign}: {all}");
            for tile in [38.0, 62.0, TILE, f32::INFINITY] {
                let line = pieces(&sign.to_string(), tile).unwrap();
                let sum: f32 = line.pieces.iter().flat_map(|p| &p.loops).map(|l| round_area(l)).sum();
                assert!((sum - all).abs() < all * 0.004 + 0.5, "{sign} in plates of {tile}: {sum} of {all}");
                for piece in &line.pieces {
                    assert!(piece.loops.iter().all(|l| l.len() >= 3) && round_area(&piece.loops[0]) > 0.0, "{sign}");
                    assert!(piece.loops[1..].iter().all(|l| round_area(l) < 0.0), "{sign}");
                    assert!(piece.rivets.iter().all(|r| within(&piece.loops, *r)), "{sign}: a rivet beside its plate");
                }
                let mut chance = Chance(7 + sign as u32);
                for _ in 0..160 {
                    let at = vec2(chance.between(whole.min.x, whole.max.x), chance.between(whole.min.y, whole.max.y));
                    // (Not on an edge, where it is a matter of the last digit.)
                    let near = |a: Vec2, b: Vec2| off(at, a, b) < 0.6;
                    if round.iter().any(|(a, b, _)| near(*a, *b)) || line.pieces.iter().flat_map(|p| &p.loops).any(|l| l.iter().zip(l.iter().cycle().skip(1)).any(|(a, b)| near(a.at, b.at))) { continue; }
                    let inside = round.iter().filter(|(a, b, _)| (a.y <= at.y) != (b.y <= at.y) && at.x < a.x + (b.x - a.x) * (at.y - a.y) / (b.y - a.y)).count() % 2 == 1;
                    let held = line.pieces.iter().filter(|p| within(&p.loops, at)).count();
                    assert_eq!(held, usize::from(inside), "{sign} in plates of {tile}: {at} is in {held}");
                }
            }
        }
    }

    /// Smaller plates are more of them; whole letters are one each, but for what stands by itself (an accent, a dot).
    #[test]
    fn plates_are_as_large_as_asked() {
        let count = |tile: f32| pieces("PROJECT LEAD", tile).unwrap().pieces.len();
        assert_eq!(count(f32::INFINITY), 11);
        let more = [200.0, 150.0, TILE, 50.0].map(count);
        assert!(more[0] > 14 && more.windows(2).all(|w| w[1] > w[0]) && more[3] < 260, "{more:?}");
        let line = pieces("ÉTÉ", f32::INFINITY).unwrap();
        assert_eq!((line.pieces.len(), line.head < -10.0, line.foot), (5, true, CAPITALS));
        assert!(line.pieces.iter().any(|p| p.letter == 2) && line.wide > 200.0);
    }

    #[test]
    #[ignore = "writes pictures"]
    fn great_words_on_a_sheet() {
        let Some(out) = std::env::var_os("TA_LOOK_OUT").map(std::path::PathBuf::from) else { return };
        let words = std::env::var("TA_LOOK_WORDS").unwrap_or_else(|_| "VICTORY,DEFEAT,MISSION ACCOMPLISHED,ПОБЕДА,勝利,승리".into());
        for (k, words) in words.split(',').enumerate() {
            for (plate, of) in [(Plate::Whole, "whole"), (Plate::Burnt, "burnt")] {
                let began = std::time::Instant::now();
                let Some([made]) = word(words, [[1245, 333]], 1.0, plate) else { println!("{words}: no letters"); continue };
                println!("{words} {of}: {:?} in {:?}", made.image.size, began.elapsed());
                let [wide, high] = made.image.size;
                let pixels: Vec<u8> = made.image.pixels.iter().flat_map(|p| { let left = 255 - u32::from(p.a()); [p.r(), p.g(), p.b()].map(|v| (u32::from(v) + 34 * left / 255).min(255) as u8) }).collect();
                image::save_buffer(out.join(format!("armour_{k}_{of}.png")), &pixels, wide as u32, high as u32, image::ColorType::Rgb8).expect("a picture");
            }
        }
    }
}
