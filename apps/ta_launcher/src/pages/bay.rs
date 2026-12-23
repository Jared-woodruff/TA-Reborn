//! A bay of the hangar the mods stand in: a picture of TA Reborn's own (`tools/launcher/hangar.py`), kept in
//! three parts that are laid over one another. The bay with its lights out; what its floodlights add to
//! that; and what the lamps at its far end add, in the colour of whoever stands there. So a mod turned on
//! has its lights come on: the lamps catch first, flickering, and the floods come up after them.
//!
//! Whoever stands in it ([`Face`]) was pictured from the same height and as steeply as the hangar was: their
//! feet are on its floor wherever they are set, larger or smaller. A bay looked into from a little to one
//! side or the other shifts behind them, as a room does.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::{Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rect, TextureFilter, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use ta_ui::motion;

use crate::mod_faces::Face;

/// How much of the hangar its pictures show, either side of their middle and above and below it, over the
/// distance; and how much the pictures of those standing in it do (36 degrees from top to foot, twice as wide).
const HANGAR: Vec2 = vec2(1.04, 0.65);
const FIGURES: Vec2 = vec2(0.6498, 0.3249);
/// Where somebody stands in an empty bay, in the same measure (down from the middle): what it is looked at
/// for.
const NOBODY: Rect = Rect { min: Pos2 { x: -0.36, y: -0.15 }, max: Pos2 { x: 0.36, y: 0.15 } };
/// How far the view leans to a side, and up or down: the bay, and those standing in it before it.
const LEANS: [Vec2; 2] = [vec2(0.012, 0.004), vec2(0.026, 0.008)];
/// How much nearer they come under the pointer: the bay, and those before it.
const NEARER: [f32; 2] = [0.035, 0.075];
/// How those standing in the dark are seen: just.
const DARK: [f32; 3] = [0.43, 0.50, 0.65];

/// The parts of the bay's picture, each `PART` large. They are kept in one, each `APART` under the one before
/// it: a bay is one drawing for the graphics card then, not three, and a page has a score of them. (Smaller
/// where the card takes no picture as tall: [`unpack`].)
const PARTS: [&[u8]; 3] = [include_bytes!("../../bay/dark.jpg"), include_bytes!("../../bay/flood.jpg"), include_bytes!("../../bay/glow.jpg")];
const PART: [usize; 2] = [1536, 960];
const APART: usize = 1024;

/// The hangar's picture, unpacked the first time a page shows a bay.
#[derive(Default)]
pub(crate) struct Hangar {
    job: Option<Receiver<ColorImage>>,
    picture: Option<TextureHandle>,
    /// Since when it has been there (egui's time).
    since: Option<f64>,
}

impl Hangar {
    /// Takes in the picture once it is unpacked; asks for it the first time.
    pub(crate) fn poll(&mut self, ctx: &Context) {
        if self.since.is_some() { return; }
        if self.job.is_none() {
            let (tx, rx) = channel();
            let (ctx, side) = (ctx.clone(), ctx.input(|i| i.max_texture_side));
            let spawned = std::thread::Builder::new().name("launcher hangar".into()).spawn(move || {
                let _ = tx.send(unpack(side));
                ctx.request_repaint();
            });
            match spawned {
                Ok(_) => self.job = Some(rx),
                Err(error) => log::warn!("the mods' hangar: {error}"),
            }
        }
        let Some(rx) = &self.job else { return };
        match rx.try_recv() {
            Ok(image) => {
                let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
                self.picture = Some(ctx.load_texture("hangar", image, options));
                self.since = Some(ctx.input(|i| i.time));
                self.job = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.job = None,
        }
    }

    /// Still unpacking it (for captures).
    pub(crate) fn loading(&self) -> bool { self.job.is_some() }

    /// The lights of the bay of the mod `id`, which is `on` or off: the first time it is looked at they come
    /// on after those of the `turn` bays before it, once the hangar is there.
    pub(super) fn lights(&self, ctx: &Context, id: &str, on: bool, turn: usize) -> Lights {
        const FIRST: f64 = 0.25;
        const APART: f64 = 0.07;
        match self.since {
            Some(since) => Lights::of(ctx, Id::new(("mod_bay", id)), on, since + FIRST + turn.min(16) as f64 * APART),
            None => Lights::OFF,
        }
    }

    /// A bay in `frame`, looked at so that whoever stands in it fills the `room` they are given, their feet
    /// at its foot.
    pub(super) fn paint(&self, painter: &Painter, frame: Rect, room: Rect, bay: &Bay<'_>) {
        let ctx = painter.ctx();
        let come = self.since.map_or(0.0, |since| super::posters::come(ctx, since));
        let stand = bay.face.filter(|face| face.cut);
        let held = stand.map_or(NOBODY, |face| Rect::from_min_max(measure(face.held.min), measure(face.held.max)));
        let eye = Eye::on(held, frame, room);
        if come > 0.0 && let Some(picture) = &self.picture {
            let uv = eye.nearer(held, NEARER[0] * bay.near).kept(frame).leaning(LEANS[0] * bay.lean).sees(frame);
            let light = |strength: f32, colour: [f32; 3]| { let [r, g, b] = colour.map(|c| (c * strength * come * 255.0).clamp(0.0, 255.0) as u8); Color32::from_rgb(r, g, b) };
            let mut laid = Mesh::with_texture(picture.id());
            laid.add_rect_with_uv(frame, of_part(0, uv), Color32::from_gray((255.0 * come) as u8));
            // (These two add to what is under them: their pictures cover nothing.)
            if bay.lights.floods > 0.003 { laid.add_rect_with_uv(frame, of_part(1, uv), light(bay.lights.floods, bay.hue.map(|c| 0.74 + 0.26 * c))); }
            if bay.lights.lamps > 0.003 { laid.add_rect_with_uv(frame, of_part(2, uv), light(bay.lights.lamps, bay.hue)); }
            painter.add(laid);
        } else {
            painter.rect_filled(frame, 0.0, Color32::from_rgb(7, 8, 11));
        }
        if let Some(face) = stand {
            let fits = eye.fits(held, frame, room);
            let whole = eye.nearer(held, fits * (1.0 + NEARER[1] * bay.near) - 1.0).leaning(LEANS[1] * bay.lean).place(frame, FIGURES);
            let seen = whole.intersect(frame);
            if seen.is_positive() {
                let uv = Rect::from_min_max(((seen.min - whole.min) / whole.size()).to_pos2(), ((seen.max - whole.min) / whole.size()).to_pos2());
                let lit = 0.7 * bay.lights.floods + 0.3 * bay.lights.lamps;
                let come = super::posters::come(ctx, face.since);
                let [r, g, b] = DARK.map(|c| ((c + (1.0 - c) * lit) * 255.0 * come) as u8);
                painter.image(face.picture.id(), seen, uv, Color32::from_rgba_premultiplied(r, g, b, (255.0 * come) as u8));
            }
        }
    }
}

/// What a bay shows: who stands in it, the colour its lamps burn in, how far they are lit, and how it is
/// looked into (`lean`: -1 to 1 each way; `near`: 0, or 1 under the pointer).
pub(super) struct Bay<'a> {
    pub face: Option<&'a Face>,
    pub hue: [f32; 3],
    pub lights: Lights,
    pub lean: Vec2,
    pub near: f32,
}

/// The hangar's parts, one under another in one picture no larger than `side` either way: at half their size,
/// or a quarter, where the graphics card takes no larger one (egui ends the program over one that is). The
/// last two are light added, which covers nothing: they have no alpha at all.
fn unpack(side: usize) -> ColorImage {
    let by = (0..4).map(|k| 1 << k).find(|by| APART * PARTS.len() / by <= side).unwrap_or(8);
    let ([wide, tall], apart) = (PART.map(|size| size / by), APART / by);
    let mut pixels = vec![Color32::TRANSPARENT; wide * apart * PARTS.len()];
    for (at, part) in PARTS.iter().enumerate() {
        // (Built in and tested: they all open, and are as large.)
        let Some(part) = image::load_from_memory(part).ok().map(|part| part.into_rgb8()).filter(|part| part.dimensions() == (PART[0] as u32, PART[1] as u32)) else { continue };
        let part = if by == 1 { part } else { image::imageops::thumbnail(&part, wide as u32, tall as u32) };
        let row = |y: usize| part.as_raw()[y * wide * 3..][..wide * 3].chunks_exact(3).map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], if at == 0 { 255 } else { 0 }));
        // (Its first and last rows go on between it and the next: seen from far off, a row of the picture is
        // many of these, and none of them may be the next one's.)
        let beyond = (apart - tall) / 2;
        for to in (at * apart).saturating_sub(beyond)..at * apart + tall + beyond {
            let from = to.saturating_sub(at * apart).min(tall - 1);
            for (pixel, colour) in pixels[to * wide..][..wide].iter_mut().zip(row(from)) { *pixel = colour; }
        }
    }
    ColorImage::new([wide, apart * PARTS.len()], pixels)
}

/// Where in the picture the place `uv` in its part `at` is.
fn of_part(at: usize, uv: Rect) -> Rect {
    let down = |y: f32| (at as f32 * APART as f32 + y * PART[1] as f32) / (APART * PARTS.len()) as f32;
    Rect::from_min_max(pos2(uv.min.x, down(uv.min.y)), pos2(uv.max.x, down(uv.max.y)))
}

/// The colour a picture is painted in that is lit so far (0: as in a bay with its lights out; 1: as it is).
pub(super) fn in_light(share: f32) -> Color32 {
    let [r, g, b] = DARK.map(|c| (motion::lerp(c, 1.0, share.clamp(0.0, 1.0)) * 255.0) as u8);
    Color32::from_rgb(r, g, b)
}

/// A place in a picture of those who stand there (0..1 each way), in the bay's measure.
fn measure(at: Pos2) -> Pos2 { ((at.to_vec2() * 2.0 - Vec2::splat(1.0)) * FIGURES).to_pos2() }

/// How a bay is looked at: what of it is at the frame's middle, and how many points one of its measure is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Eye {
    at: Vec2,
    scale: f32,
}

impl Eye {
    /// So that what is `held` fills `room` of the `frame`, its foot at the room's; from no farther off than
    /// the hangar's picture reaches past the frame.
    fn on(held: Rect, frame: Rect, room: Rect) -> Eye {
        let least = frame.size() * 0.5 / Self::reach();
        let scale = (room.width() / held.width().max(0.01)).min(room.height() / held.height().max(0.01)).max(least.x).max(least.y);
        Eye { at: held.center_bottom().to_vec2() - (room.center_bottom() - frame.center()) / scale, scale }.kept(frame)
    }

    /// How far from its middle the hangar may be seen: a little less than its pictures show, for the view to
    /// lean.
    fn reach() -> Vec2 { HANGAR - LEANS[0] - Vec2::splat(0.002) }

    fn kept(self, frame: Rect) -> Eye {
        let room = (Self::reach() - frame.size() * 0.5 / self.scale).max(Vec2::ZERO);
        Eye { at: self.at.clamp(-room, room), ..self }
    }

    /// `share` nearer to what is `held` (farther, below 0), its foot staying where it is.
    fn nearer(self, held: Rect, share: f32) -> Eye {
        let foot = vec2(held.center().x, held.max.y);
        let shown = (foot - self.at) * self.scale;
        let scale = self.scale * (1.0 + share);
        Eye { at: foot - shown / scale, scale }
    }

    /// How large those `held` may be for their heads to stay in the `frame`, their feet at the `room`'s foot
    /// (1: as they are): one low and wide sees no farther than the hangar's pictures reach, and they were too
    /// tall for it.
    fn fits(self, held: Rect, frame: Rect, room: Rect) -> f32 {
        let clear = (room.max.y - frame.min.y - 0.03 * frame.height()).max(1.0);
        (clear / (held.height() * self.scale).max(1.0)).min(1.0)
    }

    fn leaning(self, by: Vec2) -> Eye { Eye { at: self.at + by, ..self } }

    /// What of the hangar's pictures shows in the `frame`.
    fn sees(&self, frame: Rect) -> Rect {
        let half = frame.size() * 0.5 / self.scale;
        let uv = |p: Vec2| (p / HANGAR * 0.5 + Vec2::splat(0.5)).to_pos2();
        Rect::from_min_max(uv(self.at - half), uv(self.at + half))
    }

    /// Where a picture that reaches `half` either side of the middle lies.
    fn place(&self, frame: Rect, half: Vec2) -> Rect { Rect::from_center_size(frame.center() - self.at * self.scale, half * 2.0 * self.scale) }
}

/// How far a bay's lights are up (0 to 1): the lamps at its far end, and the floods.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lights {
    pub lamps: f32,
    pub floods: f32,
}

impl Lights {
    pub(super) const ON: Lights = Lights { lamps: 1.0, floods: 1.0 };
    pub(super) const OFF: Lights = Lights { lamps: 0.0, floods: 0.0 };
    /// How long they take, coming on or going out.
    const TAKES: f32 = 0.45;

    /// The lights `seconds` after they were switched; `gently`: with no flicker.
    fn after(on: bool, seconds: f32, gently: bool) -> Lights {
        if seconds >= Self::TAKES { return if on { Self::ON } else { Self::OFF }; }
        let seconds = seconds.max(0.0);
        if gently {
            let share = motion::smooth(seconds / Self::TAKES);
            let share = if on { share } else { 1.0 - share };
            return Lights { lamps: share, floods: share };
        }
        if on {
            // A tube catching: twice, and then for good.
            const CATCH: [(f32, f32); 7] = [(0.0, 0.0), (0.03, 0.75), (0.07, 0.12), (0.12, 0.9), (0.17, 0.4), (0.23, 1.0), (Lights::TAKES, 1.0)];
            let next = CATCH.iter().position(|(at, _)| *at > seconds).unwrap_or(CATCH.len() - 1).max(1);
            let ((a, from), (b, to)) = (CATCH[next - 1], CATCH[next]);
            Lights { lamps: motion::lerp(from, to, (seconds - a) / (b - a)), floods: motion::out_cubic(((seconds - 0.13) / 0.3).clamp(0.0, 1.0)) }
        } else {
            Lights { lamps: (1.0 - seconds / Self::TAKES).powi(3), floods: (1.0 - seconds / 0.2).max(0.0).powi(2) }
        }
    }

    /// The lights of the bay `id`, which are to be `on`: as they were when last looked at and changing from
    /// there, or, looked at for the first time, coming on at the time `first` (egui's; at once, once that is
    /// past).
    fn of(ctx: &Context, id: Id, on: bool, first: f64) -> Lights {
        let now = ctx.input(|i| i.time);
        if motion::reduced(ctx) {
            ctx.data_mut(|d| d.insert_temp(id, (on, f64::NEG_INFINITY)));
            return if on { Self::ON } else { Self::OFF };
        }
        let (was, since) = ctx.data(|d| d.get_temp::<(bool, f64)>(id)).unwrap_or((on, if on { first.max(now) } else { f64::NEG_INFINITY }));
        let since = if was == on { since } else { now };
        ctx.data_mut(|d| d.insert_temp(id, (on, since)));
        let seconds = (now - since) as f32;
        if seconds < Self::TAKES { ctx.request_repaint(); }
        // (Not lit yet: dark until its turn comes.)
        if on && seconds < 0.0 { return Self::OFF; }
        Self::after(on, seconds, motion::reduced_flashes(ctx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever stands in a bay, however its frame is shaped and wherever in it they are given room: no edge
    /// of the hangar shows, leant into or not, near or not, and they stand within their room, their feet at
    /// its foot, unless that would show one.
    #[test]
    fn a_bay_fills_its_frame() {
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)).expand(1e-4);
        for size in [vec2(226.0, 124.0), vec2(371.0, 232.0), vec2(90.0, 50.0), vec2(300.0, 300.0), vec2(640.0, 180.0), vec2(390.0, 110.0)] {
            let frame = Rect::from_min_size(pos2(30.0, 40.0), size);
            let room = Rect::from_min_max(frame.min + size * 0.06, frame.max - vec2(size.x * 0.06, size.y * 0.3));
            for held in [NOBODY, Rect::from_min_max(pos2(-0.6, -0.25), pos2(0.6, 0.2)), Rect::from_min_max(pos2(-0.1, -0.3), pos2(0.12, 0.24)), Rect::from_min_max(pos2(-0.64, 0.05), pos2(0.64, 0.12))] {
                let eye = Eye::on(held, frame, room);
                for (near, lean) in [(0.0, Vec2::ZERO), (1.0, vec2(1.0, 1.0)), (0.4, vec2(-1.0, -1.0)), (1.0, vec2(1.0, -1.0))] {
                    let uv = eye.nearer(held, NEARER[0] * near).kept(frame).leaning(LEANS[0] * lean).sees(frame);
                    assert!(whole.contains_rect(uv), "{size:?} {held:?}: {uv:?}");
                    // (As wide as it is high: nothing drawn out.)
                    assert!((uv.width() * HANGAR.x / (uv.height() * HANGAR.y) - size.x / size.y).abs() < 0.01);
                }
                let place = |p: Pos2| frame.center() + (p.to_vec2() - eye.at) * eye.scale;
                let (head, foot) = (place(held.min), place(held.max));
                let far = eye.scale <= (size * 0.5 / Eye::reach()).max_elem() * 1.001;
                let moved = (place(held.center_bottom()) - room.center_bottom()).length();
                assert!(far || moved < 0.5 || eye.at.x.abs() + size.x * 0.5 / eye.scale > Eye::reach().x - 0.001 || eye.at.y.abs() + size.y * 0.5 / eye.scale > Eye::reach().y - 0.001, "{size:?} {held:?}: {moved}");
                assert!(far || foot.x - head.x <= room.width() + 0.5 && foot.y - head.y <= room.height() + 0.5);
                // (Under the pointer they come nearer, and keep their feet where they are.)
                let near = eye.nearer(held, NEARER[1]);
                let at = |eye: Eye, p: Pos2| frame.center() + (p.to_vec2() - eye.at) * eye.scale;
                assert!(near.scale > eye.scale && (at(near, held.center_bottom()) - at(eye, held.center_bottom())).length() < 0.5);
                // (However low the frame, no head is over its top; nobody is made larger for it.)
                let fits = eye.fits(held, frame, room);
                let shown = eye.nearer(held, fits - 1.0);
                assert!(fits <= 1.0 && (fits == 1.0 || at(shown, held.min).y >= frame.min.y - 0.5), "{size:?} {held:?}: {fits}, {:?}", at(shown, held.min));
                assert!((at(shown, held.center_bottom()) - at(eye, held.center_bottom())).length() < 0.5, "their feet where they were");
            }
        }
    }

    /// The hangar's three pictures are of one shape, the measure theirs, each in its place in the one they are
    /// kept in, which is never larger than the graphics card takes; its lights cover nothing; and past the edge
    /// of each it goes on as it ends, not as the next begins.
    #[test]
    fn the_hangars_pictures_fit() {
        assert!((PART[0] as f32 / PART[1] as f32 - HANGAR.x / HANGAR.y).abs() < 0.01);
        for (side, by) in [(16384, 1), (3072, 1), (3071, 2), (2048, 2), (1024, 4)] {
            let image = unpack(side);
            assert_eq!(image.size, [PART[0] / by, APART * PARTS.len() / by]);
            assert!(image.size.iter().all(|size| *size <= side), "{side}: {:?}", image.size);
            let [wide, tall] = image.size;
            let row = |y: usize| &image.pixels[y * wide..][..wide];
            for at in 0..PARTS.len() {
                let whole = of_part(at, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)));
                let (top, foot) = ((whole.min.y * tall as f32).round() as usize, (whole.max.y * tall as f32).round() as usize);
                assert_eq!((top, foot), (at * APART / by, (at * APART + PART[1]) / by));
                let part = &image.pixels[top * wide..foot * wide];
                assert!(part.iter().all(|p| p.a() == if at > 0 { 0 } else { 255 }), "{side}, {at}");
                let share = |over: u8| part.iter().filter(|p| p.r().max(p.g()).max(p.b()) > over).count() as f32 / part.len() as f32;
                assert!(share(12) > 0.2 && share(200) < 0.08, "{side}, {at}: {} of it to be seen, {} burnt out", share(12), share(200));
                for off in 1..=20 / by {
                    assert!(row(foot - 1 + off) == row(foot - 1), "{side}, {at}: {off} under it");
                    assert!(at == 0 || row(top - off) == row(top), "{side}, {at}: {off} over it");
                }
            }
        }
    }

    /// The lights come on, the lamps before the floods and not without a flicker, and are on at the end; go
    /// out; and with fewer flashes never go down on their way up.
    #[test]
    fn the_lights_come_on_and_go_out() {
        let at = |on: bool, gently: bool| (0..=60).map(|k| Lights::after(on, k as f32 * 0.01, gently)).collect::<Vec<_>>();
        for gently in [false, true] {
            let (up, down) = (at(true, gently), at(false, gently));
            assert!(up[0].lamps < 0.01 && up[0].floods < 0.01 && *up.last().unwrap() == Lights::ON);
            assert!(down[0].lamps > 0.99 && down[0].floods > 0.99 && *down.last().unwrap() == Lights::OFF);
            assert!(up.iter().chain(&down).all(|l| (0.0..=1.0).contains(&l.lamps) && (0.0..=1.0).contains(&l.floods)));
            let falls = up.windows(2).filter(|two| two[1].lamps < two[0].lamps - 1e-4).count();
            assert_eq!(falls == 0, gently);
            assert!(down.windows(2).all(|two| two[1].lamps <= two[0].lamps && two[1].floods <= two[0].floods));
        }
        assert!(Lights::after(true, 0.12, false).floods < Lights::after(true, 0.12, false).lamps);
    }

    /// Looked at for the first time a bay that is on lights up, when its turn comes; switched, it changes
    /// from then on, and rests once it has: with reduced motion it only is what it is.
    #[test]
    fn a_bay_lights_up_in_its_turn() {
        let ctx = Context::default();
        let frame = |time: f64, id: &str, on: bool, first: f64| {
            let mut lights = None;
            let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| lights = Some(Lights::of(ui.ctx(), Id::new(id), on, first)));
            output.textures_delta.clear();
            (lights.unwrap(), output.viewport_output[&egui::ViewportId::ROOT].repaint_delay)
        };
        frame(0.0, "warm", false, 0.0);
        assert_eq!(frame(1.0, "one", true, 1.5).0, Lights::OFF);
        assert_eq!(frame(1.4, "one", true, 1.5).0, Lights::OFF);
        let (coming, soon) = frame(1.65, "one", true, 1.5);
        assert!(coming.lamps > 0.3 && coming != Lights::ON && soon.is_zero());
        assert_eq!(frame(2.5, "one", true, 1.5).0, Lights::ON);
        assert_eq!(frame(3.0, "one", false, 1.5).0, Lights { lamps: 1.0, floods: 1.0 });
        let (half, soon) = frame(3.1, "one", false, 1.5);
        assert!(half.lamps < 0.9 && half.floods < half.lamps && soon.is_zero());
        frame(4.0, "one", false, 1.5);
        let (out, rests) = frame(4.1, "one", false, 1.5);
        assert!(out == Lights::OFF && !rests.is_zero(), "nothing more to draw: {rests:?}");
        // (One come upon later lights up as it is come upon.)
        assert_eq!(frame(5.0, "two", true, 1.5).0, Lights { lamps: 0.0, floods: 0.0 });
        assert_eq!(frame(6.0, "two", true, 1.5).0, Lights::ON);
        motion::set_reduced(&ctx, true);
        assert_eq!(frame(7.0, "three", true, 9.0).0, Lights::ON);
        assert_eq!(frame(7.0, "three", false, 9.0).0, Lights::OFF);
    }
}
