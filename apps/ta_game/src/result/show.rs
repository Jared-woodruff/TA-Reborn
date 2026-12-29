//! How a battle's result comes in: its word struck over the battlefield (a lost battle's comes up slowly, scorched), the
//! wall let down in front of that with the page's screens dark in it, the word moved to its place at the top, and the
//! screens lit. A key, a click or a gamepad's button goes straight on; with reduced motion all of it is there at once.

use std::sync::{Arc, Mutex, PoisonError};

use egui::{Color32, Context, Painter, Rect, RichText, Shape, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};
use ta_config::profiles::Allegiance;
use ta_ui::hall::{self, Sign, Stands};
use ta_ui::metal;
use ta_ui::mint::armour::{self, Plate, Word};
use ta_ui::motion::{in_cubic, in_out_cubic, out_cubic};
use ta_ui::panel::PAGE_BEYOND;
use ta_ui::steel::Works;
use ta_ui::widgets as w;

use super::plan::Plan;
use crate::theme::*;

/// When its parts come, in seconds from when the battle was decided: the word, the wall falling, that wall down, the
/// word in its place, the screens lit; and when all of it has come.
const STRUCK: f32 = 0.45;
const FALLS: f32 = 2.3;
const DOWN: f32 = 2.85;
const SET: f32 = 3.2;
const LIT: f32 = 3.0;
pub(crate) const WHOLE: f32 = 6.5;

/// How far below the window's foot the wall's own ends, so that nothing is seen of that once it is down.
pub(super) const FOOT: f32 = 26.0;

/// Where the show is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Show {
    pub t: f32,
    /// A lost battle's.
    lost: bool,
}

impl Show {
    /// The show `t` seconds in, a lost battle's or not.
    pub fn at(t: f32, lost: bool) -> Show {
        Show { t, lost }
    }

    /// Where a key takes it: to the wall down and the word in its place.
    pub fn onward() -> f32 {
        SET
    }

    /// `after` seconds after `from`, over `len`: 0 to 1.
    fn share(&self, from: f32, len: f32) -> f32 {
        ((self.t - from) / len).clamp(0.0, 1.0)
    }

    /// The wall hides the battlefield, all of it.
    pub fn walled(&self) -> bool {
        self.t >= DOWN
    }

    /// The page may be used.
    pub fn lit(&self) -> bool {
        self.t >= LIT
    }

    /// How far a part of the page has come that comes `after` seconds after the screens are lit, in `len` seconds.
    pub fn part(&self, after: f32, len: f32) -> f32 {
        out_cubic(self.share(LIT + after, len))
    }

    /// How far the battlefield is darkened behind the word.
    fn dark(&self) -> f32 {
        out_cubic(self.share(0.1, 1.0))
    }

    /// How far the wall has come down: faster and faster, as what falls does.
    fn fallen(&self) -> f32 {
        let k = self.share(FALLS, DOWN - FALLS);
        k * k
    }

    /// The blow of its landing, how far all of it is moved by that.
    fn jolt(&self) -> f32 {
        let since = self.t - DOWN;
        if (0.0..0.3).contains(&since) { (since * 62.0).cos() * 5.0 * (1.0 - since / 0.3).powi(2) } else { 0.0 }
    }

    /// The word: how strong it is, how much larger than it is to be, and how far it is moved by its own blow.
    fn struck(&self) -> (f32, f32, Vec2) {
        if self.lost {
            let k = out_cubic(self.share(STRUCK, 1.3));
            return (k, 1.07 - 0.07 * k, Vec2::ZERO);
        }
        let k = in_cubic(self.share(STRUCK, 0.26));
        let since = self.t - STRUCK - 0.26;
        let blow = if (0.0..0.35).contains(&since) { (1.0 - since / 0.35).powi(2) * 5.0 } else { 0.0 };
        (k, 1.7 - 0.7 * k, vec2((since * 71.0).sin() * 0.7, (since * 57.0).cos()) * blow)
    }

    /// How far the word is on its way from the middle of the battlefield to its place on the wall.
    fn set(&self) -> f32 {
        in_out_cubic(self.share(FALLS + 0.2, SET - FALLS - 0.2))
    }
}

/// A wall that has come down makes the sound of it: whether it began to, or landed, since `before`.
pub(crate) fn sounds(before: f32, now: f32) -> Option<ta_ui::sound::UiSound> {
    let passed = |at: f32| before < at && now >= at;
    if passed(DOWN) { Some(ta_ui::sound::UiSound::BigButton) } else if passed(FALLS) { Some(ta_ui::sound::UiSound::Panel) } else { None }
}

// ---- The word ------------------------------------------------------------------------------

/// What pictures of it are wanted: of which word, in which plate, as large as which rooms (pixels), and how many of
/// those a point is.
#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    words: String,
    plate: Plate,
    rooms: [[usize; 2]; 2],
    line: f32,
    /// In a theme's light, and so no pictures.
    lit: bool,
}

/// One of them, to be painted: how large it is, and where the letters' faces stand in it (points).
struct Picture {
    texture: TextureHandle,
    size: Vec2,
    faces: Rect,
}

type Cast = Arc<Mutex<Option<Option<[Word; 2]>>>>;

/// The great word: a picture of it for its place on the wall and a larger one for the battlefield, made on a thread of
/// its own; those there are stay until new ones are made (the window's size changed), a pair at a time. Where the steelwork is a
/// theme's own make it is no plate that is cut: it is lettered in the theme's light ([`Self::lettered`]).
#[derive(Default)]
pub(crate) struct Great {
    wanted: Option<Wanted>,
    cast: Cast,
    /// None in it: the typefaces lack one of its signs, and it is lettered as any title.
    made: Option<Option<[Picture; 2]>>,
}

impl Great {
    /// Takes in the pictures that are done, and has them made for these rooms (points) where they are others.
    pub fn keep(&mut self, ctx: &Context, words: &str, plate: Plate, rooms: [Vec2; 2]) {
        let idle = Arc::strong_count(&self.cast) == 1;
        let done = self.cast.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let (Some(words), Some(of)) = (done, &self.wanted) {
            self.made = Some(words.map(|words| {
                words.map(|word| {
                    let [across, down] = word.image.size;
                    let points = |pixels: egui::Pos2| (pixels.to_vec2() / of.line).to_pos2();
                    Picture { size: vec2(across as f32, down as f32) / of.line, faces: Rect::from_min_max(points(word.faces.min), points(word.faces.max)), texture: ctx.load_texture("the great word", word.image, TextureOptions::LINEAR) }
                })
            }));
        } else if idle && self.wanted.is_some() && self.made.is_none() {
            // (Its thread is gone and has left nothing: lettered as any title it is there all the same.)
            self.made = Some(None);
        }
        let line = ctx.pixels_per_point();
        let most = ctx.input(|i| i.max_texture_side).saturating_sub(160).max(64);
        let pixels = |points: f32| ((points * line).round().max(1.0) as usize).min(most);
        let wanted = Wanted { words: words.to_owned(), plate, rooms: rooms.map(|room| [pixels(room.x), pixels(room.y)]), line, lit: ta_ui::steel::is_themed() };
        // (A window being drawn larger wants another size every frame: the next is begun once the one before is done.)
        if wanted.lit {
            (self.wanted, self.made, self.cast) = (Some(wanted), Some(None), Cast::default());
        } else if idle && self.wanted.as_ref() != Some(&wanted) {
            self.cast = Cast::default();
            let (cast, own, ctx) = (self.cast.clone(), wanted.clone(), ctx.clone());
            let make = move || {
                let words = armour::word(&own.words, own.rooms, own.line, own.plate);
                *cast.lock().unwrap_or_else(PoisonError::into_inner) = Some(words);
                ctx.request_repaint();
            };
            if std::thread::Builder::new().name("the great word".into()).spawn(make).is_err() {
                self.made = Some(None);
            }
            self.wanted = Some(wanted);
        }
    }

    /// Whether the pictures asked for last are here (captures wait for them).
    pub fn ready(&self) -> bool {
        self.wanted.is_none() || self.made.is_some() && Arc::strong_count(&self.cast) == 1 && self.cast.lock().unwrap_or_else(PoisonError::into_inner).is_none()
    }

    /// The word where it is by now (its page's painter, over the wall).
    pub fn draw(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        let (strong, larger, blow) = show.struck();
        let Some(made) = self.made.as_ref().filter(|_| strong > 0.0) else { return };
        let set = show.set();
        let Some([place, first]) = made else { return self.lettered(ui, plan, show) };
        let at_place = Rect::from_min_size(pos2(plan.word.min.x, plan.word.max.y - place.faces.height()), place.faces.size());
        let over = Rect::from_center_size(plan.first.center() + blow, first.faces.size() * larger);
        let faces = Rect::from_min_max(over.min.lerp(at_place.min, set), over.max.lerp(at_place.max, set));
        let picture = if set >= 1.0 { place } else { first };
        let mut faces = faces.translate(vec2(0.0, if show.walled() { show.jolt() } else { 0.0 }));
        // (At rest each of its pixels is one of the screen's.)
        if set >= 1.0 {
            let ppp = ui.ctx().pixels_per_point();
            let corner = faces.min - picture.faces.min.to_vec2();
            faces = faces.translate((corner * ppp).round() / ppp - corner);
        }
        paint(ui.painter(), picture, faces, strong);
    }

    /// The word in the interface's own letters: where it cannot be cut out of plate, and in a theme's light. It is struck
    /// and goes to its place as the plate does, its capitals where that has them.
    fn lettered(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        let Some(wanted) = &self.wanted else { return };
        let ((strong, larger, blow), set) = (show.struck(), show.set());
        // (Its capitals as high as the room, unless that is not wide enough for them: how high they are in letters of a size is
        // measured in some.)
        let laid = [plan.word, plan.first].map(|room| {
            let of = |ui: &Ui, size: f32, wide: f32| w::fitted_letters(ui, |size| RichText::new(&wanted.words).font(display(size)), size, 0.0, wide, 0.2);
            let (top, foot) = metal::cap_band(&of(ui, room.height(), f32::INFINITY));
            let words = of(ui, room.height() * room.height() / (foot - top).max(1.0), room.width());
            let (top, foot) = metal::cap_band(&words);
            (Rect::from_x_y_ranges(0.0..=words.size().x, top..=foot), words)
        });
        let [place, first] = &laid;
        let at_place = Rect::from_min_size(pos2(plan.word.min.x, plan.word.max.y - place.0.height()), place.0.size());
        let over = Rect::from_center_size(plan.first.center() + blow, first.0.size() * larger);
        let mut faces = Rect::from_min_max(over.min.lerp(at_place.min, set), over.max.lerp(at_place.max, set)).translate(vec2(0.0, if show.walled() { show.jolt() } else { 0.0 }));
        let (from, words) = if set >= 1.0 { place } else { first };
        if set >= 1.0 { faces = Rect::from_min_size(faces.min.round(), faces.size()); }
        let scaling = faces.height() / from.height().max(1.0);
        let color = if wanted.plate == Plate::Burnt { RED } else { CREAM_BRIGHT };
        ui.with_visual_transform(egui::emath::TSTransform::new(faces.min.to_vec2() - from.min.to_vec2() * scaling, scaling), |ui| {
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(strong);
            metal::embossed(&painter, egui::Pos2::ZERO, words.clone(), color);
        });
    }
}

/// `picture` with its letters' faces over `faces`.
fn paint(painter: &Painter, picture: &Picture, faces: Rect, strong: f32) {
    let scale = vec2(faces.width() / picture.faces.width().max(1.0), faces.height() / picture.faces.height().max(1.0));
    let rect = Rect::from_min_size(faces.min - picture.faces.min.to_vec2() * scale, picture.size * scale);
    painter.image(picture.texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha((255.0 * strong.clamp(0.0, 1.0)) as u8));
}

// ---- The wall ------------------------------------------------------------------------------

/// The battlefield darkened behind the word, more for a defeat, until the wall hides it.
pub(crate) fn darken(painter: &Painter, window: Rect, show: &Show) {
    if show.walled() {
        return;
    }
    let dim = |alpha: f32| Color32::from_black_alpha((alpha * show.dark()) as u8);
    painter.rect_filled(window, 0.0, dim(if show.lost { 150.0 } else { 105.0 }));
    let edge = window.height() * 0.34;
    painter.add(metal::vgrad(window.with_max_y(window.min.y + edge), dim(120.0), dim(0.0)));
    painter.add(metal::vgrad(window.with_min_y(window.max.y - edge), dim(0.0), dim(140.0)));
}

/// How far up out of its place all that hangs in the wall is by now; nothing of it is seen before that falls.
pub(crate) fn up(window: Rect, show: &Show) -> Option<Vec2> {
    let fallen = show.fallen();
    (fallen > 0.0).then(|| vec2(0.0, -(window.height() + FOOT + 60.0) * (1.0 - fallen) + show.jolt()))
}

/// The wall in its place: the hall's plates over the whole window and a little more, the `victor`'s sign on them, on the
/// heavy conduit it comes down on, whose shadow goes before it.
pub(crate) fn wall(ui: &Ui, window: Rect, plan: &Plan, victor: Option<Allegiance>) {
    let foot = window.max.y + FOOT;
    // (The blow of its landing moves it: it goes on past the window's edges.)
    let plates = Rect::from_min_max(pos2(window.min.x - 8.0, window.min.y - 12.0), pos2(window.max.x + 8.0, foot));
    let painter = ui.painter();
    let sign = victor.map(|side| Sign { rect: plan.sign, arm: side == Allegiance::Arm, strength: 0.9, plate: None });
    hall::paint(painter, plates, &Stands { column: None, words: vec![plan.word, plan.line] }, sign.as_slice());
    painter.add(metal::vgrad(Rect::from_min_max(pos2(plates.min.x, foot), pos2(plates.max.x, foot + 36.0)), Color32::from_black_alpha(190), Color32::TRANSPARENT));
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(plates.expand(PAGE_BEYOND));
    works.conduit(pos2(plates.min.x, foot), pos2(plates.max.x, foot));
    let shape = works.done();
    if shape != Shape::Noop {
        painter.add(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The word stands alone on the battlefield long enough to be read; then the wall comes down and stays, the word goes
    /// to its place, and the page is lit: each once, none before what it follows.
    #[test]
    fn one_thing_follows_the_other() {
        assert!(FALLS - STRUCK >= 1.5, "the word is read before the wall falls");
        for lost in [false, true] {
            let steps: Vec<Show> = (0..=700).map(|k| Show::at(k as f32 / 100.0, lost)).collect();
            for two in steps.windows(2) {
                let (a, b) = (two[0], two[1]);
                assert!(b.fallen() >= a.fallen() && b.set() >= a.set() && b.struck().0 >= a.struck().0 && b.part(0.0, 0.4) >= a.part(0.0, 0.4), "at {}", a.t);
                assert!(!a.walled() || b.walled());
            }
            let (first, last) = (steps[0], Show::at(WHOLE, lost));
            assert!(first.fallen() == 0.0 && first.struck().0 == 0.0 && !first.walled() && !first.lit());
            assert!(last.fallen() == 1.0 && last.set() == 1.0 && last.struck() == (1.0, 1.0, last.struck().2) && last.jolt() == 0.0 && last.walled() && last.lit());
            assert_eq!(last.struck().2, Vec2::ZERO, "at rest");
            let on = Show::at(Show::onward(), lost);
            assert!(on.walled() && on.set() == 1.0 && on.lit(), "a key goes to where the page is lit");
        }
    }

    /// A window being drawn larger wants the word in another size every frame: a pair of pictures is begun once nobody is
    /// at work on the one before, and those of the last size are there in the end.
    #[test]
    fn the_word_is_made_one_size_after_the_other() {
        let ctx = Context::default();
        let mut great = Great::default();
        let keep = |great: &mut Great, wide: f32| great.keep(&ctx, "DEFEAT", Plate::Burnt, [vec2(wide, 40.0), vec2(300.0, 60.0)]);
        for k in 0..60 {
            let before = Arc::downgrade(&great.cast);
            keep(&mut great, 200.0 + k as f32);
            assert!(before.strong_count() == 0 || before.ptr_eq(&Arc::downgrade(&great.cast)), "size {k} is begun with another still being made");
        }
        let began = std::time::Instant::now();
        while !(great.ready() && great.wanted.as_ref().is_some_and(|w| w.rooms[0][0] == 259)) {
            assert!(began.elapsed().as_secs() < 60, "the last size comes");
            std::thread::sleep(std::time::Duration::from_millis(5));
            keep(&mut great, 259.0);
        }
        let Some(Some([place, _])) = &great.made else { panic!("the word is there") };
        assert!(place.faces.width() <= 259.5 && place.faces.height() <= 40.5, "{:?}", place.faces);
    }

    /// Where its thread left nothing the word is lettered as any title, rather than missing.
    #[test]
    fn a_word_that_cannot_be_made_is_lettered() {
        let ctx = Context::default();
        let rooms = [vec2(200.0, 40.0), vec2(300.0, 60.0)];
        let wanted = Wanted { words: "VICTORY".into(), plate: Plate::Whole, rooms: rooms.map(|r| [r.x as usize, r.y as usize]), line: 1.0, lit: false };
        let mut great = Great { wanted: Some(wanted), ..Default::default() };
        great.keep(&ctx, "VICTORY", Plate::Whole, rooms);
        assert!(matches!(great.made, Some(None)) && great.ready());
    }

    /// In a theme with a make of its own the word is lettered in the theme's light, from the first frame on, with no picture made
    /// of it: over the battlefield where the plate would be struck, and on the wall with its capitals standing where the plate
    /// would, from the word's left on and no wider than its room; a lost battle's is red.
    #[test]
    fn in_a_themes_light_the_word_stands_where_the_plate_would() {
        let _up = crate::menu_theme::tests::Up::new();
        let ctx = Context::default();
        crate::theme::install_compact(&ctx);
        for (window, words, plate) in [(vec2(1280.0, 720.0), "VICTORY", Plate::Whole), (vec2(1067.0, 600.0), "SURRENDERED BY THE COMMANDER", Plate::Burnt)] {
            let plan = Plan::of(Rect::from_min_size(egui::Pos2::ZERO, window), 4, 2);
            let mut great = Great::default();
            let mut at = |t: f32| {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, window)), ..Default::default() };
                let output = ctx.run_ui(input, |ui| {
                    great.keep(ui.ctx(), words, plate, [plan.word.size(), plan.first.size()]);
                    assert!(great.ready() && matches!(great.made, Some(None)), "no picture is made of it");
                    great.draw(ui, &plan, &Show::at(t, plate == Plate::Burnt));
                });
                // (The letters themselves, over their edges: the last text drawn.)
                let letters = output.shapes.iter().rev().find_map(|shape| match &shape.shape { Shape::Text(text) => Some(text.clone()), _ => None });
                output.drop_without_applying_deltas();
                letters.map(|text| {
                    let (top, foot) = metal::cap_band(&text.galley);
                    let ink = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                    let colour = text.galley.rows[0].row.visuals.mesh.vertices[4].color;
                    (Rect::from_x_y_ranges(ink.x_range(), text.pos.y + top..=text.pos.y + foot), colour)
                })
            };
            assert!(at(0.2).is_none(), "nothing of it before it is struck");
            let (over, colour) = at(2.0).expect("over the battlefield");
            assert!((over.center() - plan.first.center()).length() < 6.0 && plan.first.expand(4.0).contains_rect(over), "{over:?} in {:?}", plan.first);
            assert_eq!(colour.r() / 2 > colour.g(), plate == Plate::Burnt, "{colour:?}");
            let (there, _) = at(WHOLE).expect("on the wall");
            assert!((there.max.y - plan.word.max.y).abs() < 2.0 && (there.min.x - plan.word.min.x).abs() < 4.0, "{there:?} on the foot of {:?}", plan.word);
            assert!(there.max.x < plan.word.max.x + 4.0 && there.height() < plan.word.height() + 2.0);
            // (As high as the room, but where that is not wide enough for them.)
            assert!(there.height() > plan.word.height() * 0.94 || there.width() > plan.word.width() * 0.9, "{there:?} in {:?}", plan.word);
        }
    }

    /// Nothing of the wall is seen before it falls, and once it is down it stays put but for its blow, which never bares
    /// the battlefield at an edge.
    #[test]
    fn the_wall_falls_once_and_covers_the_window() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0));
        assert_eq!(up(window, &Show::at(1.0, false)), None);
        for k in 0..400 {
            let show = Show::at(FALLS + k as f32 / 100.0, false);
            let Some(moved) = up(window, &show) else { continue };
            if show.walled() {
                assert!(moved.y.abs() <= 5.1, "{moved:?} at {}", show.t);
            } else {
                assert!(moved.y < 0.0 && moved.y >= -(window.height() + FOOT + 60.0));
            }
        }
        assert_eq!(up(window, &Show::at(WHOLE, false)), Some(Vec2::ZERO));
        assert_eq!((sounds(2.2, 2.31), sounds(2.8, 2.9), sounds(3.0, 3.1)), (Some(ta_ui::sound::UiSound::Panel), Some(ta_ui::sound::UiSound::BigButton), None));
    }
}
