//! Where a season's parts hang ([`super::parts`]): the crew has dressed the hall. Everything keeps to the steelwork and the
//! bare wall: it lies on the conduits' upper sides and on the buttons' rails, hangs from the window's upper edge, and stands
//! where the wall is free. No word and no control is ever under any of it, and none of it takes a click.
//!
//! What lies where goes by the place alone: the same every time, and a window drawn larger shows more of it.

use egui::{Color32, Context, Painter, Pos2, Rangef, Rect, Vec2, pos2, vec2};

use super::parts::{self, Cut, Hung};
use super::{Celebration, Frame, frame, hash};
use crate::steel;

/// A season that is on, and its clock.
#[derive(Clone, Copy)]
pub(super) struct Crew<'a> {
    pub ctx: &'a Context,
    pub season: Celebration,
    pub time: f32,
    /// The clock of what goes off: it stands with reduced flashes.
    pub shells: f32,
    pub quiet: bool,
}

/// How long the parts are that lie along a conduit, the longest first.
fn lying(season: Celebration) -> &'static [(&'static str, f32)] {
    match season {
        Celebration::Christmas => &[("snow_f", 206.0), ("snow_e", 150.0), ("snow_d", 112.0), ("snow_c", 78.0), ("snow_b", 52.0), ("snow_a", 34.0)],
        Celebration::NewYear => &[("foil_d", 190.0), ("foil_c", 124.0), ("foil_b", 76.0), ("foil_a", 40.0)],
        Celebration::Halloween => &[("leaves_c", 122.0), ("leaves_b", 74.0), ("leaves_a", 38.0)],
    }
}

/// How far a lamp hangs down from the cable's middle, and a pennant; and half of a lamp's width.
const LAMP: f32 = 12.6;
const PENNANT: f32 = 28.0;
const BULB: f32 = 3.8;

/// A size in whole sixteenths, and not over `most`: a window drawn larger does not have them made anew all the way.
fn stepped(size: f32, most: f32) -> f32 { (size.min(most) * 16.0).floor() / 16.0 }

impl<'a> Crew<'a> {
    /// The crew at work, in season.
    pub fn on(ctx: &'a Context) -> Option<Crew<'a>> {
        let Frame { celebration, elapsed, firework_elapsed, quiet, .. } = frame(ctx);
        Some(Crew { ctx, season: celebration?, time: elapsed as f32, shells: firework_elapsed as f32, quiet })
    }

    /// [`Crew::on`], for what lies on our own steelwork: a menu theme's is of another make.
    fn on_steel(ctx: &'a Context) -> Option<Crew<'a>> { if steel::is_themed() { None } else { Crew::on(ctx) } }

    /// Its parts at `size`.
    pub fn hung(&self, size: f32) -> Option<Hung> { Hung::new(self.ctx, self.season, size) }

    /// How brightly the lamp of this number burns: all but steadily, each in its own time; a flame flickers.
    pub fn burns(&self, lamp: u32) -> f32 {
        if self.quiet { return 0.92; }
        let (own, t) = (hash(lamp.wrapping_mul(193).wrapping_add(7)), self.time);
        match self.season {
            Celebration::Halloween => 0.87 + 0.08 * (t * 7.3 + own * 6.3).sin() * (t * 2.1 + own * 11.0).sin() + 0.05 * (t * 12.1 + own * 3.1).sin(),
            _ => 0.88 + 0.12 * (t * (0.7 + 0.6 * own) + own * 40.0).sin(),
        }
    }

    /// How brightly the lamps burn so far across a logo (0 to 1), of as many as hang there.
    fn burns_across(&self, across: f32, lamps: u32) -> f32 {
        let at = across.clamp(0.0, 1.0) * lamps as f32;
        egui::lerp(self.burns(at as u32)..=self.burns(at as u32 + 1), at.fract())
    }

    /// A cable on hooks beyond a window's upper edge at `top`, `across` it, with `room` for what hangs on it: lamps; cloth
    /// pennants between them where there is the room for those; torn webs from its hooks. Over what `stands` there it is drawn
    /// tight enough for the lamps to hang clear of it; what would only be seen in part, behind that, is left out.
    fn string(&self, hung: &mut Hung, across: Rangef, top: f32, room: f32, stands: &[Rect]) {
        let k = hung.size;
        let pitch = 116.0 * k;
        if room < (LAMP + 3.0) * k { return; }
        let clear = |place: Rect| !stands.iter().any(|stands| stands.expand(3.0).intersects(place));
        for hook in (across.min / pitch).ceil() as i32..(across.max / pitch).ceil() as i32 {
            let seed = (hook + 400) as u32;
            let from = pos2(hook as f32 * pitch, top - 2.0 * k);
            let under = stands.iter().filter(|stands| stands.min.y > top && stands.max.x > from.x && stands.min.x < from.x + pitch);
            let tight = under.map(|stands| stands.min.y - top - 3.4).fold(room, f32::min) / k - LAMP;
            let own = 8.0 + 3.5 * hash(seed * 3);
            let sag = if tight >= 1.5 { own.min(tight) } else { own.min(room / k - LAMP) } * k;
            let at = |t: f32| pos2(from.x + pitch * t, from.y + (sag + 2.0 * k) * 4.0 * t * (1.0 - t));
            cable(hung, &at);
            for j in 0..4 {
                let lamp = seed * 4 + j;
                let place = at((j as f32 + 0.5 + 0.16 * (hash(lamp * 7) - 0.5)) / 4.0);
                let sway = 0.05 * (self.time * (0.6 + 0.3 * hash(lamp)) + lamp as f32).sin() + 0.10 * (hash(lamp * 5) - 0.5);
                let hangs = |wide: f32, long: f32| Rect::from_min_max(place + vec2(-wide, -2.0) * k, place + vec2(wide, long) * k);
                let pennant = self.season == Celebration::NewYear && j % 2 == 1 && place.y + PENNANT * k <= top + room && clear(hangs(9.0, PENNANT));
                if pennant {
                    hung.placed(["pennant_red", "pennant_blue", "pennant_white", "pennant_yellow", "pennant_green"][(lamp / 2 % 5) as usize], place, sway * 0.7, 1.0, 1.0, 0.0);
                } else if let Some(name) = self.lamp(lamp) && clear(hangs(BULB, LAMP)) {
                    hung.placed(name, place, sway, 1.0, 1.0, self.burns(lamp));
                }
            }
            if self.season == Celebration::Halloween && hook.rem_euclid(2) == 0 {
                let (name, wide, deep) = [("rags_b", 88.0, 24.0), ("rags_a", 46.0, 18.0), ("rags_c", 140.0, 26.0)][(hash(seed * 11) * 3.0) as usize % 3];
                if deep * k <= room && clear(Rect::from_min_size(pos2(from.x, top), vec2(wide, deep) * k)) { hung.put(name, pos2(from.x, top - 1.0), 0.0); }
            }
        }
    }

    /// The lamp of this number on a cable: every colour the crew found at Christmas, warm ones and some of the others at New
    /// Year; amber at Halloween, and fewer of them.
    fn lamp(&self, lamp: u32) -> Option<&'static str> {
        match self.season {
            Celebration::Christmas => Some(["lamp_warm", "lamp_red", "lamp_green", "lamp_blue", "lamp_amber"][(lamp % 5) as usize]),
            Celebration::NewYear => Some(["lamp_warm", "lamp_red", "lamp_warm", "lamp_blue", "lamp_warm", "lamp_green"][(lamp / 2 % 6) as usize]),
            Celebration::Halloween => lamp.is_multiple_of(2).then_some("lamp_amber"),
        }
    }

    /// Puts up `part` of what lies along a conduit ([`lying`]), its left end at `at` on that one's middle. (Snow goes round
    /// it; leaves and scraps of foil are thin, and lie close on it.)
    fn lay(&self, hung: &mut Hung, part: &str, at: Pos2) {
        let close = if self.season == Celebration::Christmas { 0.0 } else { 1.5 * hung.size };
        hung.put(part, at + vec2(0.0, close), 0.0);
    }

    /// What lies along a conduit from `x0` to `x1`, its middle at `y`: here some of it and there none.
    fn lies(&self, hung: &mut Hung, x0: f32, x1: f32, y: f32, seed: u32) {
        let k = hung.size;
        if x1 <= x0 { return; }
        let pitch = 236.0 * k;
        let parts = lying(self.season);
        for i in (x0 / pitch).floor() as i32..=(x1 / pitch).floor() as i32 {
            let own = ((i + 400) as u32).wrapping_mul(31).wrapping_add(seed.wrapping_mul(977));
            if hash(own) < 0.14 { continue; }
            let from = (i as f32 * pitch + pitch * 0.42 * hash(own.wrapping_add(1))).max(x0);
            let wanted = pitch * (0.30 + 0.62 * hash(own.wrapping_add(2)));
            let room = (x1 - from).min((i + 1) as f32 * pitch + 10.0 * k - from);
            let Some((part, _)) = parts.iter().find(|(_, long)| long * k <= room && long * k <= wanted.max(40.0 * k)) else { continue };
            self.lay(hung, part, pos2(from, y));
        }
    }

    /// The longest part that lies within `room`, if any does.
    fn longest(&self, room: f32) -> Option<(&'static str, f32)> { lying(self.season).iter().copied().find(|(_, long)| *long <= room) }

    /// What lies on a button's upper rail and on its ends; the buttons one under the other each have their own.
    fn on_button(&self, hung: &mut Hung, rect: Rect, place: u32) {
        let k = hung.size;
        let (left, right, rail) = (rect.min.x + 16.0 * k, rect.max.x - 16.0 * k, rect.min.y + 4.0 * k);
        let room = (right - left).max(0.0);
        // As long as `share` of the rail at the most, so far along it.
        let mut lay = |share: f32, along: f32| {
            if let Some((part, long)) = self.longest(room * share / k) { self.lay(hung, part, pos2(left + (room - long * k) * along, rail)); }
        };
        match self.season {
            Celebration::Christmas => {
                match place % 5 {
                    0 => lay(0.62, 0.0),
                    1 => lay(0.45, 0.96),
                    2 => { lay(0.30, 0.10); lay(0.34, 0.92); }
                    3 => lay(0.72, 0.55),
                    _ => lay(0.40, 0.28),
                }
                if place % 5 != 1 && place % 5 != 4 { hung.put("end_l", rect.min, 0.0); }
                if place % 5 != 0 && place % 5 != 4 { hung.put("end_r", rect.right_top(), 0.0); }
            }
            Celebration::NewYear => match place % 3 {
                0 => lay(0.55, 0.9),
                1 => {}
                _ => lay(0.42, 0.12),
            },
            Celebration::Halloween => match place % 4 {
                0 => lay(0.6, 0.15),
                1 => {}
                2 => lay(0.45, 0.95),
                _ => lay(0.35, 0.6),
            },
        }
    }

    /// What a great frame wears, its conduits along `path`, as far as there is `room` round the upper one: what lies on the
    /// fittings at its ends and along it, and what hangs from it, ice, a garland of tinsel, webs in its corners.
    fn on_frame(&self, hung: &mut Hung, path: Rect, Room { words, below }: Room) {
        let k = hung.size;
        // (Nothing lies under words that stand over it, nor beside them within a letter or so.)
        let clear = |at: Pos2, part: Rect| !words.expand2(vec2(7.0, 3.0)).intersects(Rect::from_min_max(at + part.min.to_vec2() * k, at + part.max.to_vec2() * k));
        let seed = (path.min.y / 6.0).round() as i32 as u32 ^ ((path.min.x / 6.0).round() as i32 as u32) << 8;
        let (left, right, y) = (path.min.x + 25.0 * k, path.max.x - 25.0 * k, path.min.y);
        if right - left < 60.0 * k { return; }
        match self.season {
            Celebration::Christmas => {
                for (cap, at, part) in [("cap_tl", path.left_top(), Rect::from_min_max(pos2(-14.0, -18.0), pos2(19.0, 0.0))), ("cap_tr", path.right_top(), Rect::from_min_max(pos2(-19.0, -19.0), pos2(14.0, 0.0)))] {
                    if clear(at, part) { hung.put(cap, at, 0.0); }
                }
                self.ice(hung, left, right, y, below, seed);
            }
            Celebration::NewYear if below >= GARLAND * k => return self.garland(hung, left, right, y),
            Celebration::NewYear => {}
            Celebration::Halloween => {
                if below >= 80.0 * k && right - left > 260.0 * k {
                    hung.put("web_tl", path.left_top() + Vec2::splat(4.0 * k), 0.0);
                    hung.put("web_tr", path.right_top() + vec2(-4.0, 4.0) * k, 0.0);
                }
            }
        }
        if clear(pos2(0.0, y), Rect::from_x_y_ranges(left / k..=right / k, -13.0..=0.0)) { return self.lies(hung, left, right, y, seed); }
        self.lies(hung, left, right.min(words.min.x - 7.0), y, seed);
        self.lies(hung, left.max(words.max.x + 7.0), right, y, seed);
    }

    /// Ice under a conduit from `x0` to `x1`, its middle at `y`: here some of it and there none, as long as there is room
    /// for `below`.
    fn ice(&self, hung: &mut Hung, x0: f32, x1: f32, y: f32, below: f32, seed: u32) {
        const ICE: [(&str, f32, f32); 4] = [("ice_b", 52.0, 21.0), ("ice_a", 26.0, 15.0), ("ice_c", 92.0, 26.0), ("ice_d", 150.0, 23.0)];
        let k = hung.size;
        let own = |i: u32| hash(seed.wrapping_mul(53).wrapping_add(i));
        let mut x = x0 + 60.0 * own(0) * k;
        for i in 0..40 {
            let (part, wide, long) = ICE[(own(i * 2 + 1) * ICE.len() as f32) as usize % ICE.len()];
            if x + wide * k > x1 { return; }
            if long * k <= below { hung.put(part, pos2(x, y), 0.0); }
            x += (wide + 36.0 + 170.0 * own(i * 2 + 2)) * k;
        }
    }

    /// A garland of tinsel in swags under a conduit from `x0` to `x1`, its middle at `y`.
    fn garland(&self, hung: &mut Hung, x0: f32, x1: f32, y: f32) {
        let k = hung.size;
        let swags = ((x1 - x0) / (176.0 * k)).round().max(1.0);
        let wide = (x1 - x0) / swags;
        // (A piece is 27 points long: one goes into the next.)
        let pieces = (wide / (24.0 * k)).ceil().max(2.0) as u32;
        for swag in 0..swags as u32 {
            let at = |t: f32| pos2(x0 + wide * (swag as f32 + t), y + (3.0 + 14.0 * 4.0 * t * (1.0 - t)) * k);
            for i in 0..pieces {
                let t = (i as f32 + 0.5) / pieces as f32;
                let goes = at(t + 0.02) - at(t - 0.02);
                hung.placed(["tinsel_a", "tinsel_b", "tinsel_c"][((swag * pieces + i) % 3) as usize], at(t), goes.angle(), 1.0, 1.0, 0.0);
            }
        }
    }

    /// What stands on a great button's upper rail, clear of its middle: pumpkins and a candle.
    fn on_ledge(&self, hung: &mut Hung, rect: Rect) {
        if self.season != Celebration::Halloween { return; }
        let k = hung.size;
        for (part, from_right, lamp) in [("pumpkin_b", 36.0, 11), ("pumpkin_d", 62.0, 12), ("candle_a", 17.0, 13)] {
            hung.put(part, pos2(rect.max.x - from_right * k, rect.min.y + 0.8 * k), self.burns(lamp));
        }
    }

    /// The season's own place on the bare wall `room`; `floor`: the window's foot is that of it, and things stand there.
    fn on_the_wall(&self, painter: &Painter, room: Rect, floor: bool) {
        match self.season {
            Celebration::Christmas => {
                let Some((at, k)) = wreath(room, floor, 1.5) else { return };
                self.wreath(painter, at, k, 77);
            }
            Celebration::NewYear => self.board(painter, room, 1.5),
            Celebration::Halloween => self.pumpkins(painter, room, floor),
        }
    }

    fn wreath(&self, painter: &Painter, at: Pos2, k: f32, lamp: u32) {
        let Some(mut hung) = self.hung(k) else { return };
        hung.put("wreath", at, self.burns(lamp));
        hung.done(painter);
    }

    /// The board that counts the old year out, on two chains; afterwards it shows the new one. No larger than `most`.
    fn board(&self, painter: &Painter, room: Rect, most: f32) {
        let Some((at, k)) = board(room, most) else { return };
        let Some(mut hung) = self.hung(k) else { return };
        hung.put("board", at, 1.0);
        super::board::show(self, &mut hung, Rect::from_min_size(at, BOARD * k).shrink(8.0 * k));
        // Foil on its upper edge.
        hung.put("foil_b", at + vec2(26.0, 3.6) * k, 0.0);
        hung.done(painter);
        // (What its chains hang from.)
        let mut bolts = steel::Works::new(self.ctx, k.min(1.0));
        for x in [34.6, 152.6] { bolts.put(steel::Piece::Bolt, at + vec2(x, -30.0) * k); }
        painter.add(bolts.done());
    }

    /// Pumpkins and candles among fallen leaves at the wall's foot; where nothing stands, a web and its spider.
    fn pumpkins(&self, painter: &Painter, room: Rect, floor: bool) {
        let k = stepped(((room.width() - 8.0) / 196.0).min(room.height() / if floor { 74.0 } else { 104.0 }), 1.7);
        if k < 0.7 { return; }
        let Some(mut hung) = self.hung(k) else { return };
        hung.put(if room.height() > 150.0 * k { "web_great" } else { "web_tl" }, room.left_top(), 0.0);
        if floor {
            let foot = |x: f32, up: f32| pos2(room.center().x + x * k, room.max.y - up * k);
            for (part, x, up, lamp) in [("candle_c", -74.0, 3.0, 1), ("pumpkin_c", -32.0, 2.0, 2), ("candle_a", 74.0, 4.0, 3), ("pumpkin_b", 50.0, 1.0, 4), ("pumpkin_a", 14.0, -1.0, 5), ("pumpkin_d", -58.0, -2.0, 6)] {
                hung.put(part, foot(x, up), self.burns(lamp));
            }
            hung.put("leaves_c", foot(-62.0, 1.0), 0.0);
            hung.put("leaves_b", foot(20.0, 0.0), 0.0);
        }
        self.spider(&mut hung, pos2(room.max.x - 44.0 * k, room.min.y - 6.0 * k), room.height() * if floor { 0.24 } else { 0.5 });
        hung.done(painter);
    }

    /// What lies along a window's foot from side to side, `high` at the most; against the wall that comes down to it from
    /// `drift.min` to `drift.max` the snow is blown up higher.
    fn on_the_floor(&self, painter: &Painter, window: Rect, high: f32, drift: Option<Rangef>) {
        if self.season != Celebration::Christmas {
            let k = stepped(high / 11.0, 1.0);
            if k < 0.25 { return; }
            let Some(mut hung) = self.hung(k) else { return };
            self.lies(&mut hung, window.min.x, window.max.x, window.max.y + 3.4 * k, 23);
            return hung.done(painter);
        }
        // (The bank's highest crest is some 38 points over its foot, of which 3 are sunk.)
        const CREST: f32 = 35.0;
        let low = high / CREST;
        let k = stepped(if drift.is_some() { DRIFT / CREST } else { low }, 0.9);
        if k < 0.2 || low < 0.1 { return; }
        let Some(mut hung) = self.hung(k) else { return };
        hung.tiled(window.x_range(), window.max.y + 3.0 * k, &|x| {
            let blown = drift.map_or(0.0, |wall| 1.0 - crate::motion::smooth((x - egui::lerp(wall.min..=wall.max, 0.3)) / (wall.span() * 0.7).max(1.0)));
            egui::lerp((low / k).min(1.0)..=1.0, blown)
        });
        hung.done(painter);
    }

    /// A spider that lets itself down from `from` on its thread, `far` at the most, waits, and climbs up again.
    fn spider(&self, hung: &mut Hung, from: Pos2, far: f32) {
        let k = hung.size;
        let round = (self.time / 26.0).fract();
        let down = 0.45 + 0.55 * (crate::motion::smooth(round / 0.32) - crate::motion::smooth((round - 0.62) / 0.2));
        let at = from + vec2(0.8 * (self.time * 0.9).sin() * k, far * down);
        for (by, half, colour) in [(Vec2::splat(8.0 * k), 0.35 * k, Color32::from_black_alpha(70)), (Vec2::ZERO, 0.3 * k, Color32::from_rgba_unmultiplied(196, 206, 214, 150))] {
            let corner = |p: Pos2, side: f32| (p + by + vec2(side * half, 0.0), colour);
            hung.plain(&[corner(from, -1.0), corner(from, 1.0), corner(at, -1.0), corner(at, 1.0)], &[[0, 1, 2], [1, 3, 2]]);
        }
        hung.placed("spider", at + vec2(0.0, 6.0 * k), 0.05 * (self.time * 1.1).sin(), 1.0, 1.0, 0.0);
    }
}

/// A black cable along `at` (0 to 1), lit from above, and its shadow on the wall.
fn cable(hung: &mut Hung, at: &dyn Fn(f32) -> Pos2) {
    const PARTS: u32 = 18;
    let k = hung.size;
    let (dark, lit) = (Color32::from_rgb(15, 16, 19), Color32::from_rgb(70, 80, 92));
    for (by, half, [upper, lower]) in [(vec2(8.0, 8.0) * k, 0.9 * k, [Color32::from_black_alpha(84); 2]), (Vec2::ZERO, 0.85 * k, [lit, dark])] {
        let corners: Vec<(Pos2, Color32)> = (0..=PARTS).map(|i| at(i as f32 / PARTS as f32) + by).flat_map(|place| [(place - vec2(0.0, half), upper), (place + vec2(0.0, half), lower)]).collect();
        let faces: Vec<[u32; 3]> = (0..PARTS).map(|i| i * 2).flat_map(|b| [[b, b + 1, b + 2], [b + 1, b + 3, b + 2]]).collect();
        hung.plain(&corners, &faces);
    }
}

/// How high the snow is blown up against a wall that comes down to a window's foot.
const DRIFT: f32 = 27.0;
/// How much room under a conduit a garland takes.
const GARLAND: f32 = 26.0;

/// Where the wreath hangs in `room`, over the snow where that has the window's foot for its `floor`: its middle, and how
/// large it is, `most` at the most; none where there is not the room to make it out.
fn wreath(room: Rect, floor: bool, most: f32) -> Option<(Pos2, f32)> {
    // (From its middle: its sprigs to either side and over it, the ends of its bow under it.)
    const REACH: [f32; 4] = [86.0, 87.0, 96.0, 112.0];
    let room = if floor { room.with_max_y((room.max.y - 0.6 * DRIFT).max(room.min.y)) } else { room };
    let k = stepped(((room.width() - 6.0) / (REACH[0] + REACH[2])).min((room.height() - 6.0) / (REACH[1] + REACH[3])), most);
    let spare = room.size() - vec2(REACH[0] + REACH[2], REACH[1] + REACH[3]) * k;
    (k >= 0.4).then(|| (room.min + spare / 2.0 + vec2(REACH[0], REACH[1]) * k, k))
}

/// The board's own size, points (its cell has room for its chains and its shadow).
const BOARD: Vec2 = Vec2::new(186.0, 62.0);

/// How much of a wreath there is within its ring: the side of the square a sign has in it.
const WITHIN: f32 = 104.0;

/// Where the board hangs in `room`: its upper left corner, and how large it is, `most` at the most.
fn board(room: Rect, most: f32) -> Option<(Pos2, f32)> {
    let k = stepped(((room.width() - 10.0) / (BOARD.x + 12.0)).min((room.height() - 6.0) / (BOARD.y + 40.0)), most);
    (k >= 0.6).then(|| (pos2(room.center().x - BOARD.x * k / 2.0, room.center().y - (BOARD.y / 2.0 - 13.0) * k), k))
}

// ---- What the launcher and the game ask for -------------------------------------------------

/// What there is of a window to dress ([`hall`]).
pub struct Hall<'a> {
    pub window: Rect,
    /// From where to where a cable may hang along its upper edge, and how far down there is room for it.
    pub top: Rangef,
    pub room: f32,
    /// What stands there: nothing of the season is half behind it.
    pub stands: &'a [Rect],
    /// The wall that is free, and whether that goes down to the window's foot.
    pub wall: Option<Rect>,
    pub floor: bool,
    /// How high may lie what lies along the window's foot.
    pub foot: f32,
}

/// A window's bare wall in season: a cable of lamps along its upper edge, the season's own place on the wall, and what lies
/// along its foot. (Before the controls that hang there.)
pub fn hall(painter: &Painter, hall: &Hall) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    if let Some(mut hung) = crew.hung(1.0) {
        crew.string(&mut hung, hall.top, hall.window.min.y, hall.room, hall.stands);
        hung.done(painter);
    }
    if let Some(wall) = hall.wall { crew.on_the_wall(painter, wall, hall.floor); }
    crew.on_the_floor(painter, hall.window, hall.foot, hall.wall.filter(|_| hall.floor).map(|wall| wall.x_range()));
    crate::motion::next_frame(painter.ctx(), std::time::Duration::from_millis(33));
}

/// Where a side's sign hangs in season on the free wall `room` ([`Hall::wall`], [`Hall::floor`]), in place of where it does
/// else: in the middle of the wreath (Christmas), or nowhere, something else having its place (New Year's board). None:
/// where it always does.
pub fn sign(ctx: &Context, room: Rect, floor: bool) -> Option<Option<Rect>> {
    match Crew::on_steel(ctx)?.season {
        Celebration::Christmas => wreath(room, floor, 1.5).map(|(at, k)| Some(Rect::from_center_size(at, Vec2::splat(WITHIN * k)))),
        Celebration::NewYear => board(room, 1.5).map(|_| None),
        Celebration::Halloween => None,
    }
}

/// A hall with a great plate in its middle and a side's sign on the wall either side of that ([`sides`]): the title's, a
/// loading screen's.
pub struct Sides<'a> {
    pub window: Rect,
    /// How large everything in it is (1: in a window of 1600 by 900).
    pub size: f32,
    /// Where the signs hang out of season; none in a window without the room for them.
    pub signs: Option<[Rect; 2]>,
    /// The great plate between them.
    pub plate: Rect,
    /// What stands along its upper edge: no lamp is half behind it.
    pub stands: &'a [Rect],
    /// How high may lie what lies along its foot.
    pub foot: f32,
}

/// The wall round a sign that is free for what hangs there with it: clear of the great `plate` beside it, which may hide the
/// end of a sign (a conduit runs under it on the title).
fn around(sign: Rect, plate: Rect) -> Rect {
    let wall = Rect::from_center_size(sign.center() - vec2(0.0, 0.05 * sign.width()), vec2(0.9, 1.24) * sign.width());
    let clear = plate.expand(0.02 * sign.width());
    if sign.center().x < plate.center().x { wall.with_max_x(wall.max.x.min(clear.min.x)) } else { wall.with_min_x(wall.min.x.max(clear.max.x)) }
}

/// Where both sides' signs hang in season, either side of the great `plate`: at Christmas each in a wreath, and small enough
/// for that.
pub fn signs(ctx: &Context, signs: [Rect; 2], plate: Rect) -> [Rect; 2] {
    if !Crew::on_steel(ctx).is_some_and(|crew| crew.season == Celebration::Christmas) { return signs; }
    signs.map(|sign| wreath(around(sign, plate), false, f32::INFINITY).map_or(sign, |(at, k)| Rect::from_center_size(at, Vec2::splat(WITHIN * k))))
}

/// Such a hall in season: the cable of lamps from side to side; a wreath round each sign, the year's board over the first of
/// them, webs in the corners and a spider; and what lies along its foot. (Before anything else there is on the wall.)
pub fn sides(painter: &Painter, hall: &Sides) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let (window, size) = (hall.window, stepped(hall.size, 2.5));
    if size < 0.5 { return crew.on_the_floor(painter, window, hall.foot, None); }
    if let Some(mut hung) = crew.hung(size) {
        crew.string(&mut hung, window.x_range(), window.min.y, 60.0 * size, hall.stands);
        hung.done(painter);
    }
    if let Some([first, second]) = hall.signs {
        match crew.season {
            Celebration::Christmas => for (lamp, sign) in [(77, first), (78, second)] {
                if let Some((at, k)) = wreath(around(sign, hall.plate), false, f32::INFINITY) { crew.wreath(painter, at, k, lamp); }
            },
            Celebration::NewYear => {
                let over = Rangef::new(window.min.y + 32.0 * size, first.center().y - 0.40 * first.height());
                if over.span() > 0.0 { crew.board(painter, Rect::from_x_y_ranges(around(first, hall.plate).x_range(), over), 1.5 * size); }
            }
            Celebration::Halloween => if let Some(mut hung) = crew.hung(size) {
                let corners = [("web_great", window.left_top(), vec2(200.0, 170.0)), ("web_tr", window.right_top(), vec2(-88.0, 80.0))];
                for (web, corner, reach) in corners {
                    let place = Rect::from_two_pos(corner, corner + reach * size);
                    if !hall.stands.iter().any(|stands| stands.intersects(place)) { hung.put(web, corner, 0.0); }
                }
                crew.spider(&mut hung, pos2(first.center().x + 0.22 * first.width(), window.min.y - 4.0), 0.62 * first.width());
                hung.done(painter);
            },
        }
    }
    crew.on_the_floor(painter, window, hall.foot, None);
}

/// A conduit something can lie on, from side to side, its middle at `y`; `below` it so much is free.
#[derive(Clone, Copy, Debug)]
pub struct Ledge {
    pub across: Rangef,
    pub y: f32,
    pub below: f32,
}

/// The season on conduits of so much `weight` on a wall: along these `ledges` (pumpkins and candles on the long ones), and on
/// the `corners` where one goes on down, to its right or (`false`) to its left.
pub fn conduits(painter: &Painter, weight: f32, ledges: &[Ledge], corners: &[(Pos2, bool)]) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let Some(mut hung) = crew.hung(steel::made_at(weight)) else { return };
    let k = hung.size;
    let long = |ledge: &Ledge| ledge.across.span() >= 150.0 * k;
    for (i, ledge) in ledges.iter().enumerate() {
        let (x0, x1, seed) = (ledge.across.min + 3.0 * k, ledge.across.max - 3.0 * k, 41 + i as u32 * 5);
        if crew.season == Celebration::Christmas { crew.ice(&mut hung, x0, x1, ledge.y, ledge.below, seed); }
        if !long(ledge) { crew.lies(&mut hung, x0, x1, ledge.y, seed); continue; }
        // (A long one always has some of it, one more than the other.)
        for (share, along) in if i % 2 == 0 { [(0.46, 0.30), (0.26, 0.96)] } else { [(0.72, 0.42), (0.16, 0.0)] } {
            if let Some((part, wide)) = crew.longest((x1 - x0) * share / k) { crew.lay(&mut hung, part, pos2(x0 + (x1 - x0 - wide * k) * along, ledge.y)); }
        }
    }
    if crew.season == Celebration::Christmas {
        for &(at, right) in corners { hung.put(if right { "cap_tl" } else { "cap_tr" }, at, 0.0); }
    }
    hung.done(painter);
    // Pumpkins and candles stand on the long ones, large enough to be made out from there.
    if crew.season != Celebration::Halloween || !ledges.iter().any(long) { return; }
    let Some(mut hung) = crew.hung(1.5 * steel::made_at(weight)) else { return };
    for (i, ledge) in ledges.iter().enumerate().filter(|(_, ledge)| long(ledge)) {
        let group = if i % 2 == 0 { [("candle_c", 0.20), ("pumpkin_c", 0.44), ("pumpkin_b", 0.64), ("candle_a", 0.80)] } else { [("candle_a", 0.20), ("pumpkin_a", 0.38), ("pumpkin_d", 0.56), ("candle_b", 0.78)] };
        for (j, (part, share)) in group.into_iter().enumerate() {
            hung.put(part, pos2(egui::lerp(ledge.across.min..=ledge.across.max, share), ledge.y - 3.6 * k), crew.burns(20 + 4 * i as u32 + j as u32));
        }
    }
    hung.done(painter);
}

/// The season on the upper edge of one of the title's plates.
pub fn plate(painter: &Painter, rect: Rect) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let Some(mut hung) = crew.hung(stepped(rect.height() / 46.0, 2.5).max(0.5)) else { return };
    let k = hung.size;
    let place = (rect.min.x / 97.0) as u32 + (rect.min.y / 41.0) as u32 * 3;
    let (left, room) = (rect.min.x + 8.0 * k, rect.width() - 16.0 * k);
    let mut lay = |share: f32, along: f32| {
        if let Some((part, long)) = crew.longest(room * share / k) { crew.lay(&mut hung, part, pos2(left + (room - long * k) * along, rect.min.y + 3.4 * k)); }
    };
    match place % 4 {
        0 => { lay(0.30, 0.06); lay(0.42, 0.86); }
        1 => lay(0.56, 0.24),
        2 => { lay(0.24, 0.98); lay(0.36, 0.34); }
        _ => lay(0.62, 0.92),
    }
    hung.done(painter);
}

/// The season on the button of the page `place` down the list of them: what lies on its upper rail. Nothing of it is over
/// the button's words.
pub fn navigation(painter: &Painter, button: Rect, place: u32) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let Some(mut hung) = crew.hung(steel::button_weight(button.height())) else { return };
    crew.on_button(&mut hung, button, place);
    // (A small pumpkin on one of them.)
    if crew.season == Celebration::Halloween && place == 5 { hung.put("pumpkin_d", pos2(button.max.x - 34.0 * hung.size, button.min.y + 0.6), crew.burns(place)); }
    hung.done(painter);
}

/// The season on a great button in `button` with nothing written over it.
pub fn ledge(painter: &Painter, button: Rect) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let Some(mut hung) = crew.hung(steel::button_weight(button.height())) else { return };
    crew.on_button(&mut hung, button, 2);
    crew.on_ledge(&mut hung, button);
    hung.done(painter);
}

/// The season on the button a page is for, in `button` ([`crate::panel::hero_button`]): what lies on its upper rail, no more
/// than eight points over it.
pub fn way_on(painter: &Painter, button: Rect) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let Some(mut hung) = crew.hung(steel::button_weight(button.height())) else { return };
    crew.on_button(&mut hung, button, 2);
    hung.done(painter);
}

/// The room there is round a great frame's upper conduit: where there are `words` over it, if there are any, and so much
/// `below` its middle for what hangs from it (0: nothing does).
#[derive(Clone, Copy, Debug)]
pub struct Room { pub words: Rect, pub below: f32 }

impl Default for Room {
    fn default() -> Self { Room { words: Rect::NOTHING, below: 0.0 } }
}

/// The season on a great frame's steel of so much `weight` ([`crate::screen::Screen`]), its conduits along `path`, as far as
/// there is `room` for it.
pub fn frame_on(painter: &Painter, path: Rect, weight: f32, room: Room) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let Some(mut hung) = crew.hung(steel::made_at(weight)) else { return };
    crew.on_frame(&mut hung, path, room);
    hung.done(painter);
}

/// The flat cut's letters as they are drawn, and what the picture of them in their dress shows, from their upper left
/// corner (`tools/look/seasons.py`: `FLAT_SHOWN`).
const FLAT: Vec2 = Vec2::new(246.0, 98.0);
const FLAT_SHOWN: Rect = Rect { min: pos2(-18.0, -24.0), max: pos2(264.0, 110.0) };

/// The season on the logo's flat cut ([`crate::logo::flat`], its letters over `rect`).
pub fn logo_flat(painter: &Painter, rect: Rect) {
    let Some(crew) = Crew::on(painter.ctx()) else { return };
    let (k, ppp) = (rect.width() / FLAT.x, painter.pixels_per_point());
    let snap = |v: f32| (v * ppp).round() / ppp;
    let corner = rect.min + FLAT_SHOWN.min.to_vec2() * k;
    let page = Rect::from_min_size(pos2(snap(corner.x), snap(corner.y)), FLAT_SHOWN.size() * k);
    parts::logo(painter, crew.season, Cut::Flat, page, page.size(), |_| 1.0, |across| crew.burns_across(across, 9));
}

/// What the picture of the great logo in its dress shows of the page that was rendered on (`GREAT_SHOWN` there).
const GREAT_SHOWN: Rect = Rect { min: pos2(130.0, 40.0), max: pos2(1550.0, 830.0) };

/// The season on the great logo ([`crate::logo::great`]) with its plate at `plate`, on as much of it as is `built` (0 to 1),
/// in the pictures of a plate `made_for` points across ([`crate::logo::great_for`]).
pub fn logo_great(painter: &Painter, plate: Rect, made_for: f32, built: f32) {
    let Some(crew) = Crew::on(painter.ctx()) else { return };
    let page = crate::logo::on_the_page(painter, plate, GREAT_SHOWN);
    let size = page.size() * (made_for / plate.width().max(1.0));
    let front = if built >= 1.0 { f32::INFINITY } else { plate.min.x + crate::logo::front(built) * plate.width() };
    // (Each letter is dressed once it has cooled.)
    let there = |across: f32| crate::motion::smooth((front - egui::lerp(page.x_range(), across)) / (plate.width() * 0.10) - 0.7);
    parts::logo(painter, crew.season, Cut::Great, page, size, there, |across| crew.burns_across(across, 26));
}

/// The season on a small emblem in `rect`: a hat on it, or foil that came down there.
pub fn logo(painter: &Painter, rect: Rect) {
    let Some(crew) = Crew::on(painter.ctx()) else { return };
    let k = rect.width() / 48.0;
    let Some(mut hung) = crew.hung(k) else { return };
    match crew.season {
        Celebration::NewYear => hung.put("foil_a", rect.left_top() + vec2(rect.width() / 2.0 - 20.0 * k, 5.0 * k), 0.0),
        _ => hung.placed("hat", rect.center_top() + vec2(-2.0, 8.0) * k, -0.16, 1.0, 1.0, 0.0),
    }
    hung.done(painter);
}

/// The season on a loading screen's bar of lights, and on the `conduits` at its left and right end (none in a window without
/// the room for them): `above` it there is so much room, `below` it so much.
pub fn rail(painter: &Painter, rail: Rect, conduits: Option<[Rect; 2]>, above: f32, below: f32) {
    let Some(crew) = Crew::on_steel(painter.ctx()) else { return };
    let Some(mut hung) = crew.hung(steel::button_weight(rail.height())) else { return };
    let k = hung.size;
    if crew.season == Celebration::Christmas {
        hung.put("end_l", rail.min, 0.0);
        hung.put("end_r", rail.right_top(), 0.0);
        crew.ice(&mut hung, rail.min.x + 30.0 * k, rail.max.x - 30.0 * k, rail.max.y - 4.0 * k, below, 5);
    }
    if above >= 10.0 * k { crew.lies(&mut hung, rail.min.x + 18.0 * k, rail.max.x - 18.0 * k, rail.min.y + 4.0 * k, 7); }
    if crew.season == Celebration::Halloween && above >= 24.0 * k {
        for (part, share, lamp) in [("pumpkin_b", 0.965, 3), ("pumpkin_d", 0.925, 4)] { hung.put(part, pos2(egui::lerp(rail.x_range(), share), rail.min.y + 0.6 * k), crew.burns(lamp)); }
    }
    for (i, conduit) in conduits.into_iter().flatten().enumerate() {
        crew.lies(&mut hung, conduit.min.x + 4.0 * k, conduit.max.x - 6.0 * k, conduit.center().y, 11 + i as u32);
    }
    hung.done(painter);
}
