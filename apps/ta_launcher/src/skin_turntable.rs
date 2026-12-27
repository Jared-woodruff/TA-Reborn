//! How a skin's units stand on the page's turntables (`ta_render::turntable`), and how one picture of them
//! follows another. The unit in front turns slowly under its lamp; dragged, it turns with the pointer, and on
//! from it once let go; the one behind, clicked, comes forward in its place. Another skin goes over them as a
//! coat of paint does, from one side to the other, both standing still the while: the last picture stays until
//! the next is there, and nothing but the paint is seen to change.

use std::f32::consts::{PI, TAU};

use egui::{Color32, Context, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2, pos2, vec2};
use ta_render::turntable::{HIGHEST, LOWEST, PITCH, PITCH_TALL, Shot, in_front};
use ta_ui::motion;

use super::Key;

/// How the two first stand: three quarters on, turned a little to each other (radians).
const FIRST: [f32; 2] = [0.62, -0.75];
/// How fast the one in front turns by itself (radians a second): once round in half a minute.
const STEADY: f32 = 0.22;
/// How far a point's drag turns it, and how far it raises the camera (radians).
const TURNS: f32 = 0.0105;
const RAISES: f32 = 0.0055;
/// The fastest it turns on once let go (radians a second), and how soon that wears off.
const FASTEST: f32 = 8.0;
const WEARS_OFF: f32 = 2.6;
/// How far an arrow key turns it (radians).
pub(super) const KEY_TURNS: f32 = PI / 12.0;
/// How long the two take to change places (seconds).
const CHANGES: f32 = 0.75;
/// How long a coat of paint takes to go over them, other units to come in place of these, and the lamps to go
/// on over the first (seconds).
const PAINTS: f32 = 0.55;
const FADES: f32 = 0.2;
const LIGHTS_UP: f32 = 0.45;
/// The coats that may be on their way over each other at once: going down the list one follows the other.
const COATS: usize = 6;

/// How high the camera stands before units so tall, left to itself.
fn rests(tall: f32) -> f32 { motion::lerp(PITCH, PITCH_TALL, tall) }

/// How the turntables stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stance {
    turned: [f32; 2],
    pitch: f32,
    /// How tall the camera takes the units to be (`Shot::tall`), and how tall they are: it goes there.
    tall: f32,
    taller: f32,
    /// How fast the one in front turns on after it was let go (radians a second), and which way it turns by
    /// itself since.
    spin: f32,
    way: f32,
    /// How much of its own turning it has taken up (0 to 1).
    flow: f32,
    /// How far the two have gone round each other (`Shot::round`), and what takes them on: from where, to
    /// where, and how much of the way is done.
    round: f32,
    goes: Option<(f32, f32, f32)>,
    /// How much light the one behind has of its own.
    lit: f32,
    straightening: bool,
    /// The player stopped it.
    pub stopped: bool,
}

/// What the player did to them this frame.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Touch {
    /// Dragged this far (points), or held.
    pub drag: Option<Vec2>,
    /// Let go, moving so fast (points a second).
    pub let_go: Option<Vec2>,
    /// The pointer is at the one behind.
    pub at_other: bool,
    /// The one behind is asked forward.
    pub change: bool,
    /// Turned so far by the keys (radians).
    pub turn: f32,
    /// Set as they first stood.
    pub straighten: bool,
}

impl Default for Stance {
    fn default() -> Self {
        Stance { turned: FIRST.map(|turned| turned.rem_euclid(TAU)), pitch: PITCH, tall: 0.0, taller: 0.0, spin: 0.0, way: 1.0, flow: 0.0, round: 0.0, goes: None, lit: 0.0, straightening: false, stopped: false }
    }
}

impl Stance {
    /// The units on the discs are so tall (`Shot::tall`): the camera goes to where it sees them whole, `at_once` or
    /// over the next moment.
    pub fn meet(&mut self, tall: f32, at_once: bool) {
        self.taller = tall;
        if at_once { self.stand_for(tall); }
    }

    /// The camera where it stands for units so tall, as much higher or lower as the player has it.
    fn stand_for(&mut self, tall: f32) {
        self.pitch = (self.pitch + rests(tall) - rests(self.tall)).clamp(LOWEST, HIGHEST);
        self.tall = tall;
    }

    /// `dt` seconds on, with what the player did. `still`: nothing moves by itself; `waits`: they stand as they
    /// are for another coat of paint.
    pub fn step(&mut self, dt: f32, touch: &Touch, still: bool, waits: bool) {
        if touch.change {
            // (Always onward: asked again on the way, they go on round to where they were.)
            let to = self.goes.map_or(self.round, |(_, to, _)| to) + 1.0;
            self.goes = Some((self.round, to, 0.0));
        }
        if let Some((from, to, done)) = &mut self.goes {
            *done = if still { 1.0 } else { (*done + dt / CHANGES).min(1.0) };
            self.round = motion::lerp(*from, *to, motion::in_out_cubic(*done));
            if *done >= 1.0 {
                self.round = to.rem_euclid(2.0);
                self.goes = None;
            }
        }
        if self.tall != self.taller {
            let left = (self.taller - self.tall) * if still { 0.0 } else { (-dt * 7.0).exp() };
            self.stand_for(if left.abs() < 0.01 { self.taller } else { self.taller - left });
        }
        let front = self.front();
        if let Some(by) = touch.drag {
            self.turned[front] += by.x * TURNS;
            self.pitch = (self.pitch + by.y * RAISES).clamp(LOWEST, HIGHEST);
            (self.spin, self.flow, self.straightening) = (0.0, 0.0, false);
        } else if let Some(speed) = touch.let_go.filter(|speed| !still && speed.length() >= 40.0) {
            self.spin = (speed.x * TURNS).clamp(-FASTEST, FASTEST);
            if self.spin.abs() > STEADY { self.way = self.spin.signum(); }
        }
        if touch.turn != 0.0 {
            self.turned[front] += touch.turn;
            (self.spin, self.flow, self.straightening) = (0.0, 0.0, false);
        }
        if touch.straighten { (self.spin, self.flow, self.way, self.straightening) = (0.0, 0.0, 1.0, true); }
        if self.straightening {
            let k = if still { 1.0 } else { 1.0 - (-dt * 9.0).exp() };
            let rests = rests(self.tall);
            let mut off = (rests - self.pitch).abs();
            for (turned, first) in self.turned.iter_mut().zip(FIRST) {
                // (The short way round.)
                let by = (first - *turned + PI).rem_euclid(TAU) - PI;
                off = off.max(by.abs());
                *turned += by * k;
            }
            self.pitch += (rests - self.pitch) * k;
            self.straightening = off * (1.0 - k) > 2e-3;
        }
        if self.spin != 0.0 {
            self.turned[front] += self.spin * dt;
            self.spin *= (-dt * WEARS_OFF).exp();
            if self.spin.abs() < 0.05 { self.spin = 0.0; }
        }
        // Its own turning, taken up slowly after anything else, and never while it waits for paint.
        if still || waits || self.stopped {
            self.flow = 0.0;
        } else if touch.drag.is_none() && !self.straightening {
            self.flow += (1.0 - self.flow) * (1.0 - (-dt * 2.4).exp());
        }
        self.turned[front] += STEADY * self.way * self.flow * dt;
        self.turned = self.turned.map(|turned| turned.rem_euclid(TAU));
        let lit = if touch.at_other && self.goes.is_none() { 1.0 } else { 0.0 };
        self.lit += (lit - self.lit) * if still { 1.0 } else { 1.0 - (-dt * 12.0).exp() };
        if (lit - self.lit).abs() < 0.02 { self.lit = lit; }
    }

    /// Whether they move faster than left to themselves: each picture as soon as there can be one.
    pub fn moves(&self) -> bool {
        self.goes.is_some() || self.spin != 0.0 || self.straightening || self.tall != self.taller || (self.lit > 0.0 && self.lit < 1.0)
    }

    /// Whether the one in front turns, or takes it up again, by itself.
    pub fn turns(&self) -> bool { !self.stopped }

    /// Which of the two stands in front.
    pub fn front(&self) -> usize { in_front(self.round) }

    pub fn shot(&self) -> Shot {
        Shot { turned: self.turned, round: self.round, pitch: self.pitch, behind: self.lit, tall: self.tall }
    }

    /// Stands as `shot` has it, the last picture there is: the next, of another skin, shows the same view. (Not
    /// while they are on the move.)
    pub fn back_to(&mut self, shot: &Shot) {
        if !self.moves() { (self.turned, self.pitch, self.round, self.tall, self.taller, self.flow) = (shot.turned, shot.pitch, shot.round, shot.tall, shot.tall, 0.0); }
    }
}

/// How a picture comes over the one before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Comes {
    AtOnce,
    /// Another skin on the same units: its paint goes over them from left to right.
    Painted,
    /// Other units in the place of these.
    Fading,
    /// The first: the lamps go on over it.
    LightsUp,
}

/// A picture of the turntables on the page.
pub(super) struct Layer {
    pub key: Key,
    pub texture: TextureHandle,
    since: f64,
    comes: Comes,
}

impl Layer {
    /// `texture`, a picture of `key`, over what is on top of `under`. `still`: nothing moves.
    pub fn over(under: &[Layer], key: Key, texture: TextureHandle, now: f64, still: bool) -> Layer {
        let comes = match under.last() {
            _ if still => Comes::AtOnce,
            None => Comes::LightsUp,
            Some(last) if last.key.units == key.units && last.key.data() == key.data() => Comes::Painted,
            Some(_) => Comes::Fading,
        };
        Layer { key, texture, since: now, comes }
    }

    /// How much of it is there (0 to 1).
    fn there(&self, now: f64) -> f32 {
        match self.comes {
            Comes::AtOnce => 1.0,
            Comes::Painted => motion::progress(now, self.since, PAINTS),
            Comes::Fading => motion::progress(now, self.since, FADES),
            Comes::LightsUp => motion::progress(now, self.since, LIGHTS_UP),
        }
    }
}

/// Lets go of the pictures another has come over whole, and of the lowest where too many are on their way.
pub(super) fn tidy(layers: &mut Vec<Layer>, now: f64) {
    let whole = layers.iter().rposition(|layer| layer.there(now) >= 1.0).unwrap_or(0);
    let over = layers.len().saturating_sub(COATS);
    layers.drain(..whole.max(over));
}

/// Whether a picture is still on its way over another.
pub(super) fn coming(layers: &[Layer], now: f64) -> bool { layers.last().is_some_and(|layer| layer.there(now) < 1.0) }

/// Draws the pictures in `rect`, each as far as it has come over the last.
pub(super) fn paint(ctx: &Context, painter: &Painter, rect: Rect, layers: &[Layer], now: f64) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(9, 9, 8));
    for layer in layers {
        let there = layer.there(now);
        let seen = covering(layer.texture.size_vec2(), rect.size());
        match layer.comes {
            Comes::Painted if there < 1.0 => coat(ctx, painter, rect, layer, seen, motion::smooth(there)),
            Comes::AtOnce | Comes::Painted => { painter.image(layer.texture.id(), rect, seen, Color32::WHITE); }
            Comes::Fading | Comes::LightsUp => { painter.image(layer.texture.id(), rect, seen, Color32::WHITE.gamma_multiply(motion::smooth(there))); }
        }
    }
}

/// The part of a picture `size` large shown in room of another shape (`room`), undistorted, its middle in the
/// middle.
fn covering(size: Vec2, room: Vec2) -> Rect {
    let scale = (room.x / size.x.max(1.0)).max(room.y / size.y.max(1.0)).max(1e-6);
    let part = vec2((room.x / scale / size.x.max(1.0)).min(1.0), (room.y / scale / size.y.max(1.0)).min(1.0));
    Rect::from_center_size(pos2(0.5, 0.5), part)
}

/// `layer`'s picture (`seen` of it) over what is under it as far as `at` (0 to 1) of the way across: its edge
/// leans, wet and bright.
fn coat(ctx: &Context, painter: &Painter, rect: Rect, layer: &Layer, seen: Rect, at: f32) {
    let lean = rect.height() * 0.32;
    let foot = rect.left() - lean - 4.0 + (rect.width() + lean + 8.0) * at;
    // (What reaches past the picture's sides is cut off by the painter's edge.)
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let place = |p: Pos2| seen.min + (p - rect.min) / rect.size() * seen.size();
    let left = rect.left() - lean - 8.0;
    let mut mesh = Mesh::with_texture(layer.texture.id());
    for p in [pos2(left, rect.top()), pos2(foot + lean, rect.top()), pos2(left, rect.bottom()), pos2(foot, rect.bottom())] {
        mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: place(p), color: Color32::WHITE });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
    // The edge: light that trails off over the fresh paint, and a fine bright line. (Added to what is there: no
    // alpha.)
    let bright = if motion::reduced_flashes(ctx) { 0.35 } else { 1.0 } * (1.0 - (2.0 * at - 1.0).powi(8));
    let glow = |share: f32| { let c = |v: f32| (v * share * bright) as u8; Color32::from_rgba_premultiplied(c(255.0), c(222.0), c(164.0), 0) };
    let mut light = Mesh::default();
    let mut band = |from: f32, to: f32, a: f32, b: f32| {
        let k = light.vertices.len() as u32;
        for (x, share) in [(from, a), (to, b)] {
            light.colored_vertex(pos2(foot + lean + x, rect.top()), glow(share));
            light.colored_vertex(pos2(foot + x, rect.bottom()), glow(share));
        }
        light.add_triangle(k, k + 2, k + 1);
        light.add_triangle(k + 1, k + 2, k + 3);
    };
    band(-54.0, -14.0, 0.0, 0.07);
    band(-14.0, 0.0, 0.07, 0.3);
    band(0.0, 12.0, 0.16, 0.0);
    painter.add(Shape::mesh(light));
    painter.line_segment([pos2(foot + lean, rect.top()), pos2(foot, rect.bottom())], Stroke::new(1.5, glow(0.85)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn run(stance: &mut Stance, seconds: f32, touch: Touch, still: bool, waits: bool) {
        for _ in 0..(seconds / FRAME).round() as usize { stance.step(FRAME, &touch, still, waits); }
    }

    /// Left alone the one in front turns, the other stands; stopped, waiting for paint or held still, neither.
    #[test]
    fn the_one_in_front_turns_by_itself() {
        let mut stance = Stance::default();
        let first = stance.shot();
        run(&mut stance, 4.0, Touch::default(), false, false);
        let turned = stance.shot().turned;
        assert!((turned[0] - first.turned[0]) > 0.5 && (turned[0] - first.turned[0]) < STEADY * 4.0, "{turned:?}");
        assert_eq!(turned[1], first.turned[1].rem_euclid(TAU));
        assert!(!stance.moves(), "slowly: a picture now and then is enough");
        for (still, waits, stopped) in [(true, false, false), (false, true, false), (false, false, true)] {
            let mut other = Stance { stopped, ..stance };
            run(&mut other, 2.0, Touch::default(), still, waits);
            assert_eq!(other.shot(), stance.shot());
        }
    }

    /// Dragged it follows the pointer; let go it turns on, slower and slower, and from then on that way round. A
    /// hand at rest leaves it as it is.
    #[test]
    fn it_turns_with_the_hand_and_on_from_it() {
        let mut stance = Stance::default();
        stance.step(FRAME, &Touch { drag: Some(vec2(-40.0, 30.0)), ..Touch::default() }, false, false);
        assert!((stance.shot().turned[0] - (FIRST[0] - 40.0 * TURNS)).abs() < 1e-4);
        assert!(stance.shot().pitch > PITCH, "drawn down: more from above");
        stance.step(FRAME, &Touch { let_go: Some(vec2(-600.0, 0.0)), ..Touch::default() }, false, false);
        assert!(stance.moves());
        run(&mut stance, 4.0, Touch::default(), false, false);
        assert!(!stance.moves(), "it has slowed down to its own pace");
        let before = stance.shot().turned[0];
        stance.step(FRAME, &Touch::default(), false, false);
        assert!(stance.shot().turned[0] < before, "and goes on the way it was turned");
        for speed in [vec2(5.0, 5.0), vec2(9000.0, 0.0)] {
            let mut other = Stance::default();
            other.step(FRAME, &Touch { let_go: Some(speed), ..Touch::default() }, false, false);
            assert!(other.spin.abs() <= FASTEST && (speed.x > 100.0 || other.spin == 0.0));
        }
        let mut high = Stance::default();
        high.step(FRAME, &Touch { drag: Some(vec2(0.0, 5000.0)), ..Touch::default() }, false, false);
        assert_eq!(high.shot().pitch, HIGHEST);
        run(&mut high, 2.0, Touch { straighten: true, ..Touch::default() }, false, false);
        run(&mut high, 2.0, Touch::default(), true, false);
        assert!((high.shot().pitch - PITCH).abs() < 0.01 && (high.shot().turned[0] - FIRST[0]).abs() < 0.01, "set straight: {high:?}");
    }

    /// The one behind comes forward and stays there; asked again on the way, the first is in front once more; with
    /// nothing moving they change places at once.
    #[test]
    fn the_two_change_places() {
        let ask = Touch { change: true, ..Touch::default() };
        let mut stance = Stance::default();
        stance.step(FRAME, &ask, false, false);
        assert!(stance.moves() && stance.front() == 0);
        run(&mut stance, 1.0, Touch::default(), false, false);
        assert!(!stance.moves() && stance.front() == 1 && stance.shot().round == 1.0);
        let turned = stance.shot().turned;
        run(&mut stance, 1.0, Touch::default(), false, false);
        assert!(stance.shot().turned[1] != turned[1] && stance.shot().turned[0] == turned[0], "the one now in front turns");
        stance.step(FRAME, &ask, false, false);
        run(&mut stance, 0.2, Touch::default(), false, false);
        let on_the_way = stance.shot().round;
        stance.step(FRAME, &ask, false, false);
        assert!((stance.shot().round - on_the_way).abs() < 0.05, "from where they are, no leap");
        run(&mut stance, 1.0, Touch::default(), false, false);
        assert_eq!((stance.front(), stance.shot().round), (1, 1.0));
        stance.step(FRAME, &ask, true, false);
        assert_eq!((stance.front(), stance.moves()), (0, false));
    }

    fn key(skin: &str, unit: &str) -> Key {
        Key { source: "game".into(), root: Default::default(), skin: skin.into(), revision: 0, textures: 0, version: 0, units: [unit.into(), String::new()], reborn: false }
    }

    /// The last picture stays under the next until that has come over it whole; going down the list the coats
    /// follow each other, never more than a few; with nothing moving each is there at once.
    #[test]
    fn a_coat_of_paint_goes_over_the_last_picture() {
        let ctx = Context::default();
        let texture = || ctx.load_texture("picture", egui::ColorImage::filled([8, 8], Color32::WHITE), Default::default());
        let mut layers: Vec<Layer> = Vec::new();
        let add = |layers: &mut Vec<Layer>, key: Key, now: f64, still: bool| {
            let layer = Layer::over(layers, key, texture(), now, still);
            layers.push(layer);
            tidy(layers, now);
        };
        add(&mut layers, key("desert", "ARMSTUMP"), 0.0, false);
        assert_eq!(layers[0].comes, Comes::LightsUp);
        add(&mut layers, key("navy", "ARMSTUMP"), 5.0, false);
        assert_eq!((layers.len(), layers[1].comes), (2, Comes::Painted));
        assert!(coming(&layers, 5.1));
        tidy(&mut layers, 5.0 + f64::from(PAINTS));
        assert!(layers.len() == 1 && layers[0].key.skin == "navy" && !coming(&layers, 6.0));
        add(&mut layers, key("navy", "ARMCOM"), 7.0, false);
        assert_eq!(layers[1].comes, Comes::Fading, "other units: nothing to paint over");
        for k in 0..20 { add(&mut layers, key(&k.to_string(), "ARMCOM"), 8.0 + f64::from(k) * 0.01, false); }
        assert_eq!(layers.len(), COATS);
        assert_eq!(layers.last().unwrap().key.skin, "19");
        add(&mut layers, key("last", "ARMCOM"), 8.3, true);
        assert_eq!(layers.len(), 1, "at once: the rest are gone");
        // (On the way over it is drawn whole, in as many pieces as it is made of.)
        add(&mut layers, key("next", "ARMCOM"), 9.0, false);
        ctx.run_ui(Default::default(), |ui| {
            let painter = ui.painter().clone();
            for at in [9.0, 9.2, 9.5, 12.0] { paint(&ctx, &painter, Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0)), &layers, at); }
        }).drop_without_applying_deltas();
    }

    #[test]
    fn a_picture_of_another_shape_is_cut_not_stretched() {
        for (size, room) in [(vec2(400.0, 300.0), vec2(300.0, 300.0)), (vec2(400.0, 300.0), vec2(900.0, 300.0)), (vec2(400.0, 300.0), vec2(200.0, 150.0))] {
            let part = covering(size, room);
            assert!(part.min.x >= -1e-6 && part.max.x <= 1.0 + 1e-6 && part.min.y >= -1e-6 && part.max.y <= 1.0 + 1e-6, "{part:?}");
            let (across, down) = (room.x / (part.width() * size.x), room.y / (part.height() * size.y));
            assert!((across - down).abs() < 1e-3, "one scale both ways: {across} {down}");
        }
    }
}
