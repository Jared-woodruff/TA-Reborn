//! What is in the air in a season: snow in three depths, the nearest flakes large and out of focus; scraps of foil turning
//! over as they fall, bright where they catch the lamps; a low fog over the floor and bats in it. Behind the pages and before
//! the wall: never over a word. One mesh, of the season's own sheet ([`super::parts`]), and never more of it than so much.
//!
//! Over a sky ([`sky`], a battle on its way) New Year has its fireworks as well: none with reduced flashes.

use egui::{Color32, Painter, Pos2, Rect, pos2, vec2};

use super::hang::Crew;
use super::parts::Hung;
use super::{Celebration, hash};
use crate::motion::{clamp01, smooth};

/// The season's air over `rect`, before a wall.
pub fn background(painter: &Painter, rect: Rect) { air(painter, rect, None); }

/// The season's air over `rect`, before the sky: `words` stand down its left side, and nothing goes off behind them.
pub fn sky(painter: &Painter, rect: Rect, words: Rect) { air(painter, rect, Some(words)); }

fn air(painter: &Painter, rect: Rect, sky: Option<Rect>) {
    let Some(crew) = Crew::on(painter.ctx()) else { return };
    if !rect.is_positive() || !rect.is_finite() { return; }
    let Some(mut hung) = crew.hung(1.0) else { return };
    // Each area its own: two gutters side by side must not mirror one another.
    let salt = (rect.min.x.to_bits() ^ rect.min.y.to_bits().rotate_left(13)).wrapping_mul(0x9e37_79b9) >> 8;
    match crew.season {
        Celebration::Christmas => snow(&crew, &mut hung, rect, salt),
        Celebration::NewYear => {
            if let Some(words) = sky && !crew.quiet { shells(&crew, &mut hung, rect, words, salt); }
            foil(&crew, &mut hung, rect, salt);
        }
        Celebration::Halloween => {
            fog(&crew, &mut hung, rect, salt);
            bats(&crew, &mut hung, rect, salt);
        }
    }
    hung.done(&painter.with_clip_rect(painter.clip_rect().intersect(rect)));
    crate::motion::next_frame(painter.ctx(), std::time::Duration::from_millis(33));
}

/// How many of something there are over an area: one for each so many points of it, within bounds.
fn many(rect: Rect, each: f32, least: usize, most: usize) -> usize { ((rect.area() / each) as usize).clamp(least, most) }

/// Snow in three depths: the far flakes small and slow, the near ones large, soft and quick.
fn snow(crew: &Crew, hung: &mut Hung, rect: Rect, salt: u32) {
    let (total, t) = (many(rect, 4300.0, 20, 240) as f32, crew.time);
    // (Their share of all, how large, how much of them is to be seen, how fast, how far they sway.)
    const DEPTHS: [(f32, [f32; 2], f32, [f32; 2], f32); 3] = [(0.50, [1.7, 2.6], 0.50, [9.0, 15.0], 4.0), (0.37, [2.8, 4.4], 0.72, [17.0, 28.0], 8.0), (0.13, [8.0, 15.0], 0.22, [36.0, 56.0], 18.0)];
    for (depth, (share, size, seen, speed, sway)) in DEPTHS.into_iter().enumerate() {
        for i in 0..(total * share) as u32 {
            let seed = ((depth as u32 + 1) * 1009 + i).wrapping_add(salt);
            let own = |k: u32| hash(seed.wrapping_mul(8).wrapping_add(k));
            let radius = egui::lerp(size[0]..=size[1], own(0));
            let round = rect.height() + 4.0 * radius;
            let y = (own(1) * round + t * egui::lerp(speed[0]..=speed[1], own(2))).rem_euclid(round) - 2.0 * radius;
            let x = (own(3) * rect.width() + (t * (0.25 + 0.2 * own(4)) + seed as f32).sin() * sway + t * 2.4).rem_euclid(rect.width());
            let colour = Color32::from_rgb(226, 235, 246).gamma_multiply(seen * (0.75 + 0.25 * own(5)));
            hung.spot(rect.min + vec2(x, y), radius, colour);
        }
    }
}

/// Foil's colours, as bright as it is where it faces the lamps.
const FOIL: [[f32; 3]; 5] = [[214.0, 224.0, 236.0], [92.0, 150.0, 232.0], [222.0, 66.0, 56.0], [214.0, 224.0, 236.0], [62.0, 176.0, 104.0]];

/// Scraps of foil turning over as they fall: dark while they stand on edge, and bright for a moment as they catch a lamp
/// (not with reduced flashes).
fn foil(crew: &Crew, hung: &mut Hung, rect: Rect, salt: u32) {
    let t = crew.time;
    for i in 0..many(rect, 11_000.0, 10, 96) as u32 {
        let seed = i.wrapping_add(salt).wrapping_mul(12);
        let own = |k: u32| hash(seed.wrapping_add(k));
        let near = own(0);
        let half = vec2(egui::lerp(1.1..=2.0, near), egui::lerp(1.8..=3.4, near));
        let round = rect.height() + 12.0;
        let y = (own(1) * round + t * egui::lerp(11.0..=26.0, 0.6 * near + 0.4 * own(2))).rem_euclid(round) - 6.0;
        let x = (own(3) * rect.width() + (t * (0.4 + 0.3 * own(4)) + own(5) * 6.3).sin() * 11.0).rem_euclid(rect.width());
        let middle = rect.min + vec2(x, y);
        // It turns about its long side as it falls, and slowly about the eye's line.
        let (turn, over) = (own(6) * 6.3 + t * (own(7) - 0.5) * 1.6, own(8) * 6.3 + t * (1.4 + 1.8 * own(9)));
        let ((s, c), (tilt, face)) = (turn.sin_cos(), over.sin_cos());
        let corner = |a: f32, b: f32| middle + vec2(a * half.x * face * c - b * half.y * s, a * half.x * face * s + b * half.y * c);
        // (The lamps are over it, to the left.)
        let facing = clamp01(0.55 * face.abs() + 0.45 * (tilt * (c * 0.6 - s * 0.8)));
        let glint = if crew.quiet { 0.0 } else { smooth((facing - 0.82) / 0.16) };
        let bright = 0.26 + 0.62 * facing;
        let [r, g, b] = FOIL[i as usize % FOIL.len()].map(|v| ((v * bright) * (1.0 - glint) + 255.0 * glint).min(255.0) as u8);
        let colour = Color32::from_rgb(r, g, b).gamma_multiply(0.55 + 0.45 * near);
        hung.plain(&[(corner(-1.0, -1.0), colour), (corner(1.0, -1.0), colour), (corner(-1.0, 1.0), colour), (corner(1.0, 1.0), colour)], &[[0, 1, 2], [1, 3, 2]]);
    }
}

/// A low fog along the area's foot, drifting: soft puffs one over the other, thinner the higher they are.
fn fog(crew: &Crew, hung: &mut Hung, rect: Rect, salt: u32) {
    let t = crew.time;
    let deep = (rect.height() * 0.3).min(230.0);
    for i in 0..many(rect, 42_000.0, 6, 26) as u32 {
        let seed = i.wrapping_add(salt).wrapping_mul(8);
        let own = |k: u32| hash(seed.wrapping_add(k));
        let (up, radius) = (own(0) * own(0), deep * egui::lerp(0.55..=1.1, own(1)));
        let round = rect.width() + 2.0 * radius;
        let way = if own(2) < 0.6 { 1.0 } else { -1.0 };
        let x = (own(3) * round + way * t * egui::lerp(4.0..=11.0, own(4))).rem_euclid(round) - radius;
        let much = (0.10 - 0.06 * up) * (0.8 + 0.2 * (t * 0.21 + own(5) * 6.3).sin());
        hung.spot(pos2(rect.min.x + x, rect.max.y - deep * 0.55 * up), radius, Color32::from_rgb(142, 140, 164).gamma_multiply(much));
    }
}

/// Bats on their way across, each at its own height, beating their wings and gliding now and then.
fn bats(crew: &Crew, hung: &mut Hung, rect: Rect, salt: u32) {
    let t = crew.time;
    for i in 0..many(rect, 190_000.0, 1, 7) as u32 {
        let seed = i.wrapping_add(salt).wrapping_mul(12);
        let own = |k: u32| hash(seed.wrapping_add(k));
        let near = own(0);
        let round = rect.width() + 160.0;
        let way = if own(1) < 0.5 { 1.0 } else { -1.0 };
        let along = own(2) * round + t * egui::lerp(34.0..=74.0, near);
        let lap = (along / round).floor() as u32;
        let x = along.rem_euclid(round) - 80.0;
        let height = |at: f32| rect.height() * (0.08 + 0.5 * hash(seed.wrapping_add(20 + lap))) + 15.0 * (at * 1.1 + own(3) * 6.3).sin() + 5.0 * (at * 2.7 + own(4) * 6.3).sin();
        let place = rect.min + vec2(if way > 0.0 { x } else { rect.width() - x }, height(t));
        // (Up to a wing's highest, down to its lowest and back; still for a while on a glide.)
        let beat = t * egui::lerp(3.4..=2.4, near) + own(5);
        let glides = hash(seed.wrapping_add(40).wrapping_add((beat / 5.0).floor() as u32)) < 0.25;
        let wing = if glides { 2 } else { ((beat.fract() * 8.0) as usize).min(7) };
        let part = ["bat_0", "bat_1", "bat_2", "bat_3", "bat_4", "bat_3", "bat_2", "bat_1"][wing];
        let climbs = (height(t + 0.1) - height(t)) * 0.02 * way;
        hung.placed(part, place, climbs.clamp(-0.35, 0.35), egui::lerp(0.45..=1.0, near), egui::lerp(0.55..=0.95, near), 0.0);
    }
}

/// How far a shell's stars fly out at the most, points in a window 900 high; the quickest a little further.
const OPENS: f32 = 128.0;
const QUICK: [f32; 2] = [0.86, 1.14];

/// The part of `rect` over which shells of that `scale` open: clear of `words` down its left side. None where there is not
/// the room for them beside those.
fn beside(rect: Rect, words: Rect, scale: f32) -> Option<Rect> {
    let clear = if words.is_positive() { words.max.x + (OPENS * QUICK[1] + 8.0) * scale } else { rect.min.x };
    let over = rect.with_min_x(clear.max(rect.min.x + 0.08 * rect.width())).with_max_x(rect.max.x - 0.08 * rect.width());
    (over.width() > 0.15 * rect.width()).then_some(over)
}

/// What a shell's stars burn like.
const STARS: [[f32; 3]; 5] = [[255.0, 206.0, 128.0], [150.0, 200.0, 255.0], [255.0, 112.0, 92.0], [150.0, 255.0, 170.0], [236.0, 236.0, 255.0]];

/// Shells over the land: a spark climbs, opens, and its stars fly out to every side, slow in the air, fall and go out.
/// (All of it light: nothing behind it is hidden, and there is no flash where one opens.) They go up to the right of
/// `words`, clear of them.
fn shells(crew: &Crew, hung: &mut Hung, rect: Rect, words: Rect, salt: u32) {
    const CLIMBS: f32 = 1.1;
    const BURNS: f32 = 2.6;
    let scale = (rect.height() / 900.0).clamp(0.5, 1.6);
    let Some(over) = beside(rect, words, scale) else { return };
    for k in 0..many(over, 330_000.0, 1, 5) as u32 {
        let own = |i: u32| hash(k.wrapping_add(salt).wrapping_mul(8).wrapping_add(i));
        let period = 4.6 + 3.0 * own(0);
        let time = crew.shells + own(1) * period;
        let (since, round) = (time.rem_euclid(period), (time / period).floor() as u32);
        let own = |i: u32| hash(k.wrapping_add(salt).wrapping_mul(977).wrapping_add(round.wrapping_mul(131)).wrapping_add(i));
        let middle = pos2(egui::lerp(over.x_range(), own(0)), rect.min.y + rect.height() * (0.10 + 0.24 * own(1)));
        let colour = STARS[(own(2) * STARS.len() as f32) as usize % STARS.len()];
        let light = |colour: [f32; 3], much: f32| { let [r, g, b] = colour.map(|v| (v * much).clamp(0.0, 255.0) as u8); Color32::from_rgba_premultiplied(r, g, b, 0) };
        if since < CLIMBS {
            let up = |s: f32| middle + vec2((own(3) - 0.5) * 60.0 * scale * (1.0 - s / CLIMBS), rect.height() * 0.42 * (1.0 - s / CLIMBS).powi(2));
            let (at, from) = (up(since), up((since - 0.16).max(0.0)));
            streak(hung, from, at, 0.9 * scale, Color32::TRANSPARENT, light([255.0, 190.0, 120.0], 0.55 * (1.0 - since / CLIMBS) + 0.1));
            continue;
        }
        let s = since - CLIMBS;
        if s > BURNS { continue; }
        // (How far a star has got: thrown out, and held by the air; and how far it has fallen.)
        let far = |s: f32| (1.0 - (-2.6 * s).exp()) * egui::lerp(82.0..=OPENS, own(4)) * scale;
        let falls = |s: f32| 26.0 * scale * s * s / (1.0 + 0.5 * s);
        let stars = 54u32;
        for i in 0..stars {
            // Evenly over a ball, each a little off.
            let z = 1.0 - 2.0 * (i as f32 + 0.5) / stars as f32;
            let around = i as f32 * 2.399_963 + own(5) * 6.3;
            let flat = (1.0 - z * z).sqrt();
            let quick = egui::lerp(QUICK[0]..=QUICK[1], hash(i.wrapping_mul(31).wrapping_add(round).wrapping_add(k)));
            let goes = vec2(around.cos() * flat, z) * quick;
            let at = |s: f32| middle + goes * far(s) + vec2(0.0, falls(s));
            let life = BURNS * (0.62 + 0.38 * hash(i.wrapping_mul(17).wrapping_add(round * 7).wrapping_add(k)));
            let left = clamp01(1.0 - s / life);
            if left <= 0.0 { continue; }
            // (White hot at first.)
            let hot = clamp01(1.0 - s / 0.35);
            let burns = [0, 1, 2].map(|c| egui::lerp(colour[c]..=255.0, 0.7 * hot));
            let twinkles = if left < 0.45 { 0.55 + 0.45 * (crew.shells * 21.0 + i as f32 * 2.7).sin() } else { 1.0 };
            let much = left.powf(0.8) * twinkles;
            streak(hung, at((s - 0.22).max(0.0)), at(s), 0.8 * scale, Color32::TRANSPARENT, light(burns, 0.55 * much));
            hung.spot(at(s), 3.0 * scale, light(burns, 0.85 * much));
        }
    }
}

/// A streak of light from `a` to `b`, `half` across each side of it.
fn streak(hung: &mut Hung, a: Pos2, b: Pos2, half: f32, from: Color32, to: Color32) {
    let side = (b - a).normalized().rot90() * half;
    if !side.is_finite() || side == egui::Vec2::ZERO { return; }
    hung.plain(&[(a - side, from), (a + side, from), (b - side, to), (b + side, to)], &[[0, 1, 2], [1, 3, 2]]);
}
