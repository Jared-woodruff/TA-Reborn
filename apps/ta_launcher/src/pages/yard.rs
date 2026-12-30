//! The head of the About page: the great logo as it hangs in the yard it is built in, on a riveted wall under lamps, the
//! nanolathe at work on its last letter. The letter is built out of its lattice, stands whole for a while with a light
//! passing over the metal once, is taken apart again and built anew: it is never done, as the logo has it. A press on it
//! takes the letter apart there and then. Beside it in the same frame, on dark glass, is what the page has to say of the
//! game; along the foot, of this version.
//!
//! Everything seen here was rendered (`tools/launcher/yard.py`): the logo and the wall as they stand, and what each light
//! adds to them, which are laid over one another as the lights come and go. Nothing follows the pointer. With reduced
//! motion, and once the launcher has been left alone for a while, all of it stands still.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::epaint::{Vertex, WHITE_UV};
use egui::{Color32, ColorImage, Context, Mesh, Painter, Pos2, Rect, Sense, Shape, TextureFilter, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use image::imageops::{self, FilterType};
use ta_ui::logo;
use ta_ui::motion::{self, clamp01, lerp, smooth};
use ta_ui::steel::{self, Works};

use super::deck;
use crate::library::screen;
use crate::theme::*;

// ---- The pictures ----------------------------------------------------------------------------

/// The page the logo was modelled on, in points of its own (`tools/branding/render.py`): where its plate is; the line its
/// last letter is built along, by a place on it and which way there is none of it yet; and where that letter is.
const PLATE: Rect = Rect { min: pos2(182.0, 121.0), max: pos2(1418.0, 779.0) };
const LAST: Pos2 = pos2(1262.0, 470.0);
const ONWARD: Vec2 = vec2(0.860_1, -0.510_1);
const LETTER: Rect = Rect { min: pos2(1171.0, 305.0), max: pos2(1411.0, 643.0) };
/// What each picture shows of it (as in `tools/launcher/yard.py`).
const WALL: Rect = Rect { min: pos2(-300.0, -120.0), max: pos2(1620.0, 1020.0) };
const FAR: Rect = Rect { min: pos2(1620.0, -120.0), max: pos2(2840.0, 1020.0) };
const LOGO: Rect = Rect { min: pos2(176.0, 110.0), max: pos2(1436.0, 790.0) };
const OPEN: Rect = Rect { min: pos2(1096.0, 110.0), max: pos2(1436.0, 790.0) };
const SPILL: Rect = Rect { min: pos2(1000.0, -60.0), max: pos2(2000.0, 1000.0) };
/// How far the logo reaches past its plate, on its left, top, right and bottom, for each point of that's width.
const REACHES: [f32; 4] = {
    let wide = PLATE.max.x - PLATE.min.x;
    [(PLATE.min.x - LOGO.min.x) / wide, (PLATE.min.y - LOGO.min.y) / wide, (LOGO.max.x - PLATE.max.x) / wide, (LOGO.max.y - PLATE.max.y) / wide]
};
/// How far beyond that line the nanolathe was pictured at work: the first place, and from one to the next; and how many
/// there are. And of the tube of light carried over the logo.
const LATHE: (f32, f32, usize) = (-160.0, 85.0, 6);
const GLINTS: usize = 15;
/// How many of these stand beside each other in a picture that has several.
const ACROSS: usize = 3;

const PICTURES: [(&[u8], Option<&[u8]>); 8] = [
    (include_bytes!("../../yard/wall.jpg"), None),
    (include_bytes!("../../yard/far.jpg"), None),
    (include_bytes!("../../yard/whole.jpg"), Some(include_bytes!("../../yard/whole_cover.png"))),
    (include_bytes!("../../yard/open.jpg"), Some(include_bytes!("../../yard/open_cover.png"))),
    (include_bytes!("../../yard/marks.jpg"), None),
    (include_bytes!("../../yard/lathe.jpg"), None),
    (include_bytes!("../../yard/spill.jpg"), None),
    (include_bytes!("../../yard/glint.jpg"), None),
];

/// The nanolathe's green, and what it has just laid down; and the tube of light.
const NANO: [f32; 3] = [70.0, 255.0, 88.0];
const HOT: [f32; 3] = [216.0, 255.0, 206.0];
const TUBE: [f32; 3] = [255.0, 251.0, 240.0];

/// The yard's pictures as the graphics card has them, made for a plate of so many pixels across.
struct Pictures {
    /// The wall, and more of it; the logo with its last letter whole, and what is about that letter while it is a lattice.
    solid: [TextureHandle; 4],
    /// Where the last letter's metal is, and the lattice in the hole of the plate; then what the lights add: the
    /// nanolathe's to the logo and to the wall, and the tube's. They hide nothing: they have no alpha at all.
    lit: [TextureHandle; 5],
}

/// What a worker makes of [`PICTURES`]: the four that are solid, then the five that are light.
type Made = (f32, Vec<ColorImage>);

/// A picture that hides what is behind it as much as its `cover` says, or altogether.
fn solid((colours, cover): (&[u8], Option<&[u8]>), fine: f32, side: usize) -> ColorImage {
    let colours = opened(colours).into_rgb8();
    let whole = match cover.map(|cover| opened(cover).into_luma8()) {
        Some(cover) => image::RgbaImage::from_fn(colours.width(), colours.height(), |x, y| {
            let ([r, g, b], [a]) = (colours.get_pixel(x, y).0, cover.get_pixel(x, y).0);
            image::Rgba([r.min(a), g.min(a), b.min(a), a])
        }),
        None => image::DynamicImage::ImageRgb8(colours).into_rgba8(),
    };
    let small = smaller(whole, fine, side);
    let pixels = small.pixels().map(|p| { let [r, g, b, a] = p.0; Color32::from_rgba_premultiplied(r.min(a), g.min(a), b.min(a), a) }).collect();
    ColorImage::new([small.width() as usize, small.height() as usize], pixels)
}

/// A picture that is light alone, each of its texels as `of` has it.
fn light(colours: &[u8], fine: f32, side: usize, of: impl Fn([u8; 3]) -> [u8; 3]) -> ColorImage {
    let small = smaller(opened(colours).into_rgb8(), fine, side);
    let pixels = small.pixels().map(|p| { let [r, g, b] = of(p.0); Color32::from_rgba_premultiplied(r, g, b, 0) }).collect();
    ColorImage::new([small.width() as usize, small.height() as usize], pixels)
}

/// (Built in, and tested: they all open.)
fn opened(bytes: &[u8]) -> image::DynamicImage { image::load_from_memory(bytes).expect("a picture of the yard") }

/// `picture` at `fine` of its size, never larger than it is nor than a graphics card takes (`side`).
fn smaller<P>(picture: image::ImageBuffer<P, Vec<u8>>, fine: f32, side: usize) -> image::ImageBuffer<P, Vec<u8>>
where
    P: image::Pixel<Subpixel = u8> + 'static,
{
    let (wide, high) = picture.dimensions();
    let fine = fine.min(side as f32 / wide.max(high) as f32);
    if fine >= 1.0 { return picture; }
    let to = |size: u32| ((size as f32 * fine).round() as u32).max(1);
    imageops::resize(&picture, to(wide), to(high), FilterType::CatmullRom)
}

/// How many pixels a point of the page the logo was made on is, with its plate so wide: as fine as its pictures need be.
fn fine_for(plate: f32, ppp: f32) -> f32 { plate * ppp / PLATE.width() }

/// The pictures for a page seen at `fine` pixels a point of its own.
fn make(fine: f32, side: usize) -> Vec<ColorImage> {
    // (How fine each of them is, by what it shows.)
    let of = |k: usize, shows: Rect| fine * shows.width() / image_width(PICTURES[k].0);
    let grey = |v: u8| [v; 3];
    std::thread::scope(|scope| {
        let solids = [(0, WALL), (1, FAR), (2, LOGO), (3, OPEN)].map(|(k, shows)| scope.spawn(move || solid(PICTURES[k], of(k, shows), side)));
        let lights = [
            scope.spawn(move || light(PICTURES[4].0, of(4, LOGO), side, |[there, _, _]| grey(there))),
            scope.spawn(move || light(PICTURES[4].0, of(4, LOGO), side, |[_, lattice, _]| grey(lattice))),
            scope.spawn(move || light(PICTURES[5].0, 1.0, side, |rgb| rgb)),
            scope.spawn(move || light(PICTURES[6].0, 1.0, side, |rgb| rgb)),
            scope.spawn(move || light(PICTURES[7].0, 1.0, side, |rgb| rgb)),
        ];
        solids.into_iter().chain(lights).filter_map(|made| made.join().ok()).collect()
    })
}

fn image_width(bytes: &[u8]) -> f32 {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).map_or(1.0, |(wide, _)| wide as f32)
}

// ---- Where everything is ---------------------------------------------------------------------

/// Room for the words beside the logo from this width on; else they stand under it.
const BESIDE: f32 = 620.0;

/// Where everything is on the head, from its upper left corner. All of it is measured to the line its conduits' middles
/// run along.
#[derive(Clone, Debug)]
struct Plan {
    size: Vec2,
    /// The words beside the logo, or under it.
    beside: bool,
    /// What is seen of the yard, and the logo's plate in it.
    picture: Rect,
    plate: Rect,
    /// The glass the words are on, and they on it.
    bay: Rect,
    words: Rect,
    /// The glass along the foot, and what stands on it.
    foot: Rect,
    strip: Rect,
}

impl Plan {
    /// A head `width` across on a page `tall`, its words and what is on its strip as tall as they were the frame before.
    fn of(width: f32, tall: f32, words: f32, strip: f32, weight: f32) -> Plan {
        let by = |least: f32, most: f32| screen::by(weight, least, most).round();
        let (pad, inset) = (by(12.0, 26.0), by(14.0, 24.0));
        // (How much room the logo takes for each point of its plate's width: as much on one side as on the other.)
        let [left, above, right, below] = REACHES;
        let (spread, stands) = (1.0 + 2.0 * left.max(right), logo::plate_height(1.0) + above + below);
        let plate = |room: Rect, across: f32| {
            let whole = Rect::from_center_size(room.center(), vec2(across * spread, across * stands));
            Rect::from_min_size(pos2(whole.min.x, whole.min.y + across * above).round(), vec2(across, logo::plate_height(across)))
        };
        let beside = width >= BESIDE;
        let (picture, plate, bay) = if beside {
            let high = (tall * 0.56).clamp(200.0, (width * 0.44).clamp(200.0, 560.0)).max(words + 2.0 * inset).round();
            // (As large as there is height for, the words keeping their room; what is left over is theirs too, up to a measure.)
            let (least, most) = (by(262.0, 330.0), by(380.0, 460.0));
            let across = ((high - 2.0 * pad) / stands).min((width - 2.0 * pad - least) / spread).max(1.0).floor();
            let line = (2.0 * pad + across * spread).max(width - most).round();
            // (In the widest windows it stands left of the middle of its bay: the wall ends somewhere.)
            let middle = plate(Rect::from_min_size(Pos2::ZERO, vec2(line, high)), across);
            let plate = middle.translate(vec2(-Page::of(middle).place(WALL).min.x.max(0.0).ceil(), 0.0));
            (Rect::from_min_size(Pos2::ZERO, vec2(width, high)), plate, Rect::from_min_max(pos2(line, 0.0), pos2(width, high)))
        } else {
            let across = ((width - 2.0 * pad) / spread).min((tall * 0.5).max(150.0) / stands).max(1.0).floor();
            let picture = Rect::from_min_size(Pos2::ZERO, vec2(width, (across * stands + 2.0 * pad).round()));
            (picture, plate(picture, across), Rect::from_min_size(picture.left_bottom(), vec2(width, words + 2.0 * inset)))
        };
        let top = (bay.center().y - words / 2.0).max(bay.min.y + inset).round();
        let words = Rect::from_min_max(pos2(bay.min.x + inset, top), pos2(bay.max.x - inset, bay.max.y - inset + 1.0));
        let air = by(8.0, 11.0);
        let foot = Rect::from_min_size(pos2(0.0, bay.max.y), vec2(width, (strip + 2.0 * air).round()));
        Plan { size: vec2(width, foot.max.y), beside, picture, plate, bay, words, strip: foot.shrink2(vec2(inset, air)), foot }
    }
}

// ---- What goes on ----------------------------------------------------------------------------

/// What the yard is at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    /// How far beyond [`LAST`] the line is that the letter is built up to.
    line: f32,
    /// How much of the nanolathe's light there is.
    lathe: f32,
    /// How far the light has passed over the metal (0 to 1), if one does.
    glint: Option<f32>,
}

impl Moment {
    /// The logo as it is known: its last letter half built.
    const STANDS: Moment = Moment { line: 96.0, lathe: 1.0, glint: None };
    /// Where the line is with none of the letter there, and with all of it.
    const NONE: f32 = -172.0;
    const ALL: f32 = 224.0;
    /// How long each part of a round takes: the letter taken apart, built, and the lathe gone out after it; how long after
    /// that the light sets out, how long it takes, and how long the logo stands then.
    const APART: f32 = 1.9;
    const BUILDS: f32 = 13.0;
    const COOLS: f32 = 1.3;
    const PASSES: f32 = 2.4;
    const RESTS: f32 = 6.0;
    /// A whole round, from one letter whole to the next.
    const ROUND: f32 = Self::APART + Self::BUILDS + Self::COOLS + Self::PASSES + Self::RESTS;

    /// `t` seconds after the line was at `from`, the letter to be taken apart from there first.
    fn of(t: f32, from: f32) -> Moment {
        // (The first round's is as long as there is of it.)
        let first = Self::APART * clamp01((from - Self::NONE) / (Self::ALL - Self::NONE));
        let (t, from) = if t < first + Self::ROUND - Self::APART { (t + Self::APART - first, from) } else { ((t - first - Self::ROUND + Self::APART).rem_euclid(Self::ROUND), Self::ALL) };
        let first = if from >= Self::ALL { Self::APART } else { first };
        let built = t - Self::APART;
        if built < 0.0 {
            // (The lathe comes on for it as the letter goes.)
            let gone = clamp01(1.0 + built / first.max(0.001));
            return Moment { line: lerp(from, Self::NONE, motion::in_out_cubic(gone)), lathe: if from >= Self::ALL { smooth(gone * 5.0) } else { 1.0 }, glint: None };
        }
        if built < Self::BUILDS {
            // (In strokes: on, a little slower, and on.)
            let share = built / Self::BUILDS;
            let strokes = share - (share * std::f32::consts::TAU * 5.0).sin() / (std::f32::consts::TAU * 5.0) * 0.8;
            return Moment { line: lerp(Self::NONE, Self::ALL, strokes), lathe: 1.0, glint: None };
        }
        let done = built - Self::BUILDS;
        let passes = (done - Self::COOLS * 0.6) / Self::PASSES;
        Moment { line: Self::ALL, lathe: 1.0 - smooth(clamp01(done / Self::COOLS)), glint: (0.0..1.0).contains(&passes).then_some(passes) }
    }
}

/// How much of the lamps' light there is `t` seconds after the yard was looked into: they catch, go out, and burn;
/// `gently`: they come up.
fn lamps(t: f32, gently: bool) -> f32 {
    const DARK: f32 = 0.13;
    const CATCH: [(f32, f32); 7] = [(0.0, DARK), (0.30, DARK), (0.34, 0.8), (0.42, 0.24), (0.50, 0.92), (0.58, 0.5), (0.80, 1.0)];
    if gently { return lerp(DARK, 1.0, smooth(clamp01(t / 0.5))); }
    match CATCH.iter().position(|(at, _)| *at > t) {
        Some(0) => DARK,
        Some(next) => { let ((a, from), (b, to)) = (CATCH[next - 1], CATCH[next]); lerp(from, to, (t - a) / (b - a)) }
        None => 1.0,
    }
}

/// Between which two of `count` places a light was pictured at `at` lies (in places), and how much of each there is.
fn between(at: f32, count: usize) -> [(usize, f32); 2] {
    let at = at.clamp(0.0, (count - 1) as f32);
    let first = (at as usize).min(count - 2);
    [(first, first as f32 + 1.0 - at), (first + 1, at - first as f32)]
}

// ---- The head --------------------------------------------------------------------------------

/// What the head keeps between frames.
#[derive(Default)]
pub(crate) struct Yard {
    pictures: Option<(f32, Pictures)>,
    coming: Option<Receiver<Made>>,
    /// The frame it was drawn in last; when it was asked for then, and since when there has been something of it
    /// to see (egui's time).
    drawn: u64,
    asked: f64,
    since: Option<f64>,
    /// Since when the round goes on (the launcher's own clock for what moves by itself), and where the line was then.
    round: Option<(f64, f32)>,
    /// Its lamps have come on before.
    lit: bool,
    /// How tall its words were, and what is on its strip.
    words: f32,
    strip: f32,
}

/// Where the page's own parts go on the head.
pub(super) struct Places {
    pub words: Rect,
    pub strip: Rect,
    /// How far the words have come (0 to 1).
    pub come: f32,
}

impl Yard {
    /// The head across the room there is, on a page `tall`: all of it but its words and what is on its strip. `ambient`:
    /// the launcher's clock for what moves by itself. `settled`: as it stands once everything has come (a capture's).
    pub(super) fn show(&mut self, ui: &mut Ui, tall: f32, ambient: f64, settled: bool) -> Places {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let weight = screen::weight(&ctx);
        let plan = Plan::of(ui.available_width(), tall, self.words, self.strip.max(32.0), weight);
        let (rect, head) = ui.allocate_exact_size(plan.size, Sense::hover());
        let rect = rect.round_ui();
        let place = |part: Rect| part.translate(rect.min.to_vec2());
        let still = settled || motion::reduced(&ctx);
        let moves = !still && !motion::still(&ctx);

        self.poll(&ctx, plan.plate.width());
        let frame = ctx.cumulative_frame_nr();
        if self.drawn + 1 < frame || self.drawn == 0 {
            (self.asked, self.since, self.round) = (now, None, None);
        }
        self.drawn = frame;
        if self.since.is_none() && self.pictures.is_some() {
            self.since = Some(now);
        }
        let plate = place(plan.plate);
        let logo = ui.interact(plate, head.id.with("logo"), Sense::CLICK);
        logo.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "Total Annihilation Reborn"));
        // (Some of the letter is there already when the page opens.)
        let (began, from) = *self.round.get_or_insert((ambient - 3.0, Moment::NONE));
        let mut moment = if still { Moment::STANDS } else { Moment::of((ambient - began) as f32, from) };
        if moves && logo.clicked() && moment.line > Moment::NONE + 40.0 {
            self.round = Some((ambient, moment.line));
            moment = Moment::of(0.0, moment.line);
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::BigButton);
        }
        // (The words are there at once: they wait for nothing.)
        let words = if still { 1.0 } else { motion::progress(now, self.asked, 0.25) };
        let places = Places { words: place(plan.words), strip: place(plan.strip), come: motion::out_cubic(words) };
        let lamps = match self.since {
            _ if still => 1.0,
            Some(since) => lamps((now - since) as f32, self.lit || motion::reduced_flashes(&ctx)),
            None => 0.0,
        };
        self.lit |= lamps >= 1.0;
        if words < 1.0 || lamps < 1.0 && self.since.is_some() {
            ctx.request_repaint();
        }
        if !ui.is_rect_visible(rect) {
            return places;
        }
        if moves { motion::next_frame(&ctx, Duration::from_millis(33)); }

        let painter = ui.painter().clone();
        let frame = rect.expand(steel::reach(weight));
        let mut works = Works::new(&ctx, weight);
        works.of(frame).glass(rect, PANEL);
        painter.add(works.done());
        let picture = place(plan.picture);
        if let Some((_, pictures)) = &self.pictures {
            let inside = painter.with_clip_rect(painter.clip_rect().intersect(picture));
            let calm = motion::reduced_flashes(&ctx);
            Seen { page: Page::of(plate), pictures, painter: &inside }.paint(moment, lamps, (!still).then_some(ambient), calm);
            inside.add(deck::eaves(picture));
        }

        // The glass its words are on, and the steel round all of it.
        let (bay, foot) = (place(plan.bay), place(plan.foot));
        let mut works = Works::new(&ctx, weight);
        works.of(frame);
        works.shade_inside(if plan.beside { picture.with_max_x(bay.min.x) } else { picture }, 16.0 * weight, 0.8);
        if plan.beside { works.fill(bay, Color32::from_rgba_unmultiplied(PANEL.r(), PANEL.g(), PANEL.b(), 212)); }
        for glass in [bay, foot] { works.shade_inside(glass, 13.0 * weight, 0.75); }
        if plan.beside { works.divider(bay.min.x, picture.min.y, picture.max.y); } else { works.divider_across(bay.min.y, rect.min.x, rect.max.x); }
        works.divider_across(foot.min.y, rect.min.x, rect.max.x);
        works.frame(frame);
        painter.add(works.done());
        ta_ui::seasonal::frame_on(&painter, rect, weight, Default::default());
        places
    }

    /// How tall the words and what is on the strip came out: the next frame has room for them.
    pub(super) fn took(&mut self, ctx: &Context, words: f32, strip: f32) {
        if (words - self.words).abs() > 0.5 || (strip - self.strip).abs() > 0.5 {
            (self.words, self.strip) = (words, strip);
            ctx.request_repaint();
        }
    }

    /// Lets go of its pictures, which are large, while another page is shown.
    pub(crate) fn away(&mut self) { (self.pictures, self.coming) = (None, None); }

    /// Whether its pictures are still being made (for captures).
    pub(crate) fn loading(&self) -> bool { self.coming.is_some() }

    #[cfg(test)]
    pub(super) fn there(&self) -> bool { self.pictures.is_some() }

    /// Takes in the pictures once they are made; asks for them the first time, and again for a plate of another size (those
    /// there are do until then).
    fn poll(&mut self, ctx: &Context, plate: f32) {
        match self.coming.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok((fine, images))) => {
                self.coming = None;
                let smaller = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
                // (Made to the display's own pixels, but for the lights, which are as they come.)
                let mut textures = images.into_iter().enumerate().map(|(k, image)| ctx.load_texture(format!("yard {k}"), image, if k < 6 { TextureOptions::LINEAR } else { smaller }));
                let solid = std::array::from_fn(|_| textures.next());
                let lit = std::array::from_fn(|_| textures.next());
                if let ([Some(a), Some(b), Some(c), Some(d)], [Some(e), Some(f), Some(g), Some(h), Some(i)]) = (solid, lit) {
                    self.pictures = Some((fine, Pictures { solid: [a, b, c, d], lit: [e, f, g, h, i] }));
                }
            }
            Some(Err(TryRecvError::Disconnected)) => self.coming = None,
            _ => {}
        }
        let fine = fine_for(plate, ctx.pixels_per_point());
        if self.coming.is_some() || self.pictures.as_ref().is_some_and(|(made, _)| (made / fine - 1.0).abs() < 0.03) { return; }
        let (tx, rx) = channel();
        let (ctx, side) = (ctx.clone(), ctx.input(|i| i.max_texture_side));
        match std::thread::Builder::new().name("launcher yard".into()).spawn(move || {
            let _ = tx.send((fine, make(fine, side)));
            ctx.request_repaint();
        }) {
            Ok(_) => self.coming = Some(rx),
            Err(error) => log::warn!("the logo's yard: {error}"),
        }
    }
}

/// Where the page the logo was made on lies on the window: its corner, and how many points one of its own is.
#[derive(Clone, Copy)]
struct Page {
    corner: Pos2,
    k: f32,
}

impl Page {
    fn of(plate: Rect) -> Page {
        let k = plate.width() / PLATE.width();
        Page { corner: plate.min - PLATE.min.to_vec2() * k, k }
    }

    fn at(self, p: Pos2) -> Pos2 { self.corner + p.to_vec2() * self.k }

    fn place(self, of: Rect) -> Rect { Rect::from_min_max(self.at(of.min), self.at(of.max)) }

    /// Adds as much of `of` as lies between two lines across the logo (how far beyond [`LAST`] they are), its colour going
    /// from one line's to the other's: a part of the picture that `shows` so much of the page.
    fn band(self, mesh: &mut Mesh, shows: Rect, of: Rect, [from, to]: [f32; 2], colours: [Color32; 2]) {
        let beyond = |p: Pos2| (p - LAST).dot(ONWARD);
        let mut part = vec![of.left_top(), of.right_top(), of.right_bottom(), of.left_bottom()];
        if from.is_finite() { part = cut(&part, |p| beyond(p) - from); }
        if to.is_finite() { part = cut(&part, |p| to - beyond(p)); }
        if from >= to || part.len() < 3 { return; }
        let first = mesh.vertices.len() as u32;
        for p in &part {
            let share = if from.is_finite() && to.is_finite() { clamp01((beyond(*p) - from) / (to - from)) } else { 0.0 };
            mesh.vertices.push(Vertex { pos: self.at(*p), uv: ((*p - shows.min) / shows.size()).to_pos2(), color: colours[0].lerp_to_gamma(colours[1], share) });
        }
        for k in 2..part.len() as u32 { mesh.add_triangle(first, first + k - 1, first + k); }
    }
}

/// What of a convex shape is where `inside` is not under 0, straight between its corners.
fn cut(shape: &[Pos2], inside: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    let mut left = Vec::with_capacity(shape.len() + 1);
    for (k, &p) in shape.iter().enumerate() {
        let q = shape[(k + 1) % shape.len()];
        let (a, b) = (inside(p), inside(q));
        if a >= 0.0 { left.push(p); }
        if (a >= 0.0) != (b >= 0.0) { left.push(p + (q - p) * (a / (a - b))); }
    }
    left
}

/// `colour` as light added to what is there, this much of it.
fn added(colour: [f32; 3], power: f32) -> Color32 {
    let [r, g, b] = colour.map(|v| (v * power).clamp(0.0, 255.0) as u8);
    Color32::from_rgba_premultiplied(r, g, b, 0)
}

/// The yard as it is painted.
struct Seen<'a> {
    page: Page,
    pictures: &'a Pictures,
    painter: &'a Painter,
}

impl Seen<'_> {
    /// All of it at a `moment`, its lamps burning so much. (`time`: the clock for what flickers and flies, none for a
    /// picture that stands still; `calm`: nothing flickers.)
    fn paint(&self, moment: Moment, lamps: f32, time: Option<f64>, calm: bool) {
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let [wall, far, stands, open] = &self.pictures.solid;
        let [there, lattice, lathe, spill, glint] = &self.pictures.lit;
        let shade = |share: f32| { let v = (share * 255.0) as u8; Color32::from_rgb(v, v, v) };
        let wave = |fast: f32, turned: f32| time.map_or(0.0, |time| ((time * f64::from(fast) + f64::from(turned)) % std::f64::consts::TAU).sin() as f32);
        let flicker = if calm { 1.0 } else { 0.93 + 0.05 * wave(9.1, 0.0) + 0.03 * wave(23.7, 1.0) };
        let power = moment.lathe * flicker;
        // The wall by its lamps.
        for (texture, shows) in [(wall, WALL), (far, FAR)] {
            self.painter.image(texture.id(), self.page.place(shows), whole, shade(lamps));
        }
        self.lights(spill, SPILL, LATHE.2, (moment.line - LATHE.0) / LATHE.1, NANO_ITSELF, power);
        // The logo up to the line, and the lattice beyond it. (That shines of itself.)
        let (line, all) = (moment.line, [shade(lamps); 2]);
        let mut mesh = Mesh::with_texture(stands.id());
        self.page.band(&mut mesh, LOGO, LOGO.with_max_x(OPEN.min.x), [f32::NEG_INFINITY, f32::INFINITY], all);
        self.page.band(&mut mesh, LOGO, OPEN, [f32::NEG_INFINITY, line], all);
        self.add(mesh);
        let mut mesh = Mesh::with_texture(open.id());
        self.page.band(&mut mesh, OPEN, OPEN, [line, f32::INFINITY], [shade(lamps.max(0.55)); 2]);
        self.add(mesh);
        self.painter.image(lattice.id(), self.page.place(LOGO), whole, added(NANO, 0.78 + 0.12 * wave(1.3, 0.0)));
        // What the lathe's light adds, and the light that passes.
        self.lights(lathe, LOGO, LATHE.2, (moment.line - LATHE.0) / LATHE.1, NANO_ITSELF, power);
        if let Some(share) = moment.glint {
            // (Under its full strength: the metal keeps its cream in the middle of it.)
            let much = 0.76 * smooth(clamp01(share / 0.16)) * smooth(clamp01((1.0 - share) / 0.16));
            self.lights(glint, LOGO, GLINTS, share * (GLINTS - 1) as f32, TUBE, much);
        }
        // The metal hot where it was laid last, and cooling; the line itself.
        let mut mesh = Mesh::with_texture(there.id());
        for (from, to, colours) in [
            (-120.0, -48.0, [Color32::TRANSPARENT, added(NANO, 0.18 * power)]),
            (-48.0, 0.0, [added(NANO, 0.18 * power), added(NANO, 0.6 * power)]),
            (-5.0, 0.0, [Color32::TRANSPARENT, added(HOT, power)]),
            (0.0, 4.0, [added(HOT, power), Color32::TRANSPARENT]),
        ] {
            self.page.band(&mut mesh, LOGO, LETTER, [line + from, line + to], colours);
        }
        self.add(mesh);
        if let Some(time) = time { self.spray(line, time, power); }
    }

    fn add(&self, mesh: Mesh) {
        if !mesh.is_empty() { self.painter.add(Shape::mesh(mesh)); }
    }

    /// A light that was pictured at `count` places, as it is at `at` (in places): of the two it is between.
    fn lights(&self, texture: &TextureHandle, shows: Rect, count: usize, at: f32, colour: [f32; 3], power: f32) {
        if power <= 0.004 { return; }
        let down = count.div_ceil(ACROSS);
        let mut mesh = Mesh::with_texture(texture.id());
        for (k, share) in between(at, count) {
            let cell = vec2(1.0 / ACROSS as f32, 1.0 / down as f32);
            // (Half a texel in from its edges: the next one's begins there.)
            let uv = Rect::from_min_size(pos2((k % ACROSS) as f32 * cell.x, (k / ACROSS) as f32 * cell.y), cell).shrink2(Vec2::splat(0.5) / texture.size_vec2());
            mesh.add_rect_with_uv(self.page.place(shows), uv, added(colour, share * power));
        }
        self.add(mesh);
    }

    /// What the nanolathes throw at the line, from where they stand out of sight beyond the plate: a stream of sparks from
    /// each, as thick as the light is strong, to as much of the line as the letter has.
    fn spray(&self, line: f32, time: f64, power: f32) {
        const FROM: [Pos2; 2] = [pos2(1700.0, 236.0), pos2(1680.0, 742.0)];
        const EACH: u32 = 46;
        let along = ONWARD.rot90();
        let middle = LAST + ONWARD * line;
        // (Where the line comes into the letter, and leaves it.)
        let reach = |low: f32, high: f32, at: f32, goes: f32| { let (a, b) = ((low - at) / goes, (high - at) / goes); (a.min(b), a.max(b)) };
        let ((a, b), (c, d)) = (reach(LETTER.min.x, LETTER.max.x, middle.x, along.x), reach(LETTER.min.y, LETTER.max.y, middle.y, along.y));
        let (first, last) = (a.max(c), b.min(d));
        if first >= last || power <= 0.05 { return; }
        let mut mesh = Mesh::default();
        for k in 0..EACH * FROM.len() as u32 {
            let own = |of: u32, which: u32| hash(of.wrapping_mul(8) + which);
            let turn = time * (0.75 + 0.5 * f64::from(own(k, 0))) + f64::from(own(k, 1));
            let (life, round) = (turn.fract() as f32, (turn as u64 % 100_000) as u32);
            let this = k + round.wrapping_mul(EACH * FROM.len() as u32);
            let to = middle + along * lerp(first, last, own(this, 2));
            let from = FROM[(k / EACH) as usize] + vec2(own(this, 3) - 0.5, own(this, 4) - 0.5) * 26.0;
            // (Thrown out a little to one side or the other, and drawn in to where it is to go.)
            let bow = (to - from).rot90() * (own(this, 5) - 0.5) * 0.24 * (life * std::f32::consts::PI).sin();
            let at = from + (to - from) * (life * (1.25 - 0.25 * life)) + bow;
            let half = ((1.5 + 1.9 * own(this, 6)) * self.page.k).max(0.5);
            let seen = power * smooth(clamp01(life / 0.12)) * (1.0 - 0.45 * life) * 0.9;
            let colour = added(if own(this, 7) < 0.3 { HOT } else { [110.0, 255.0, 120.0] }, seen);
            let rect = Rect::from_center_size(self.page.at(at), Vec2::splat(2.0 * half));
            mesh.add_rect_with_uv(rect, Rect::from_min_max(WHITE_UV, WHITE_UV), colour);
        }
        self.add(mesh);
    }
}

/// (The pictures of the lathe's light have its colour.)
const NANO_ITSELF: [f32; 3] = [255.0; 3];

/// A number from 0 to 1 for each `k`, the same every time.
fn hash(k: u32) -> f32 {
    let mut v = k.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    v = (v ^ (v >> 15)).wrapping_mul(0x85EB_CA6B);
    v = (v ^ (v >> 13)).wrapping_mul(0xC2B2_AE35);
    ((v ^ (v >> 16)) >> 8) as f32 / 16_777_215.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADS: [(f32, f32, f32, f32, f32); 13] = [
        (340.0, 420.0, 230.0, 90.0, 0.62), (430.0, 420.0, 190.0, 90.0, 0.62), (619.0, 420.0, 180.0, 60.0, 0.62), (620.0, 420.0, 200.0, 60.0, 0.62), (671.0, 440.0, 196.0, 40.0, 0.74),
        (720.0, 420.0, 330.0, 60.0, 0.62), (858.0, 424.0, 170.0, 32.0, 0.62), (920.0, 590.0, 200.0, 32.0, 0.86), (1156.0, 680.0, 210.0, 32.0, 1.0), (1290.0, 730.0, 260.0, 40.0, 1.0),
        (1600.0, 1250.0, 270.0, 120.0, 1.0), (1910.0, 1000.0, 200.0, 32.0, 1.0), (2200.0, 1200.0, 200.0, 32.0, 1.0),
    ];

    /// On every width and height of a page the words are clear of the logo and what it throws, and all of it is in the
    /// frame; and the wall goes on as far as anything of it is seen.
    #[test]
    fn the_logo_and_the_words_have_their_places() {
        for (width, tall, words, strip, weight) in HEADS {
            let plan = Plan::of(width, tall, words, strip, weight);
            let whole = Rect::from_min_size(Pos2::ZERO, plan.size);
            for part in [plan.picture, plan.plate, plan.bay, plan.words, plan.foot, plan.strip] {
                assert!(whole.expand(0.1).contains_rect(part) && part.is_positive(), "{width}x{tall}: {plan:?}");
            }
            let logo = Page::of(plan.plate).place(LOGO);
            assert!(plan.picture.contains_rect(logo) && !logo.intersects(plan.bay), "{width}x{tall}: {plan:?}");
            assert!(plan.plate.width() > 130.0 && plan.words.height() >= words - 0.5 && plan.words.width() >= 230.0 && plan.strip.height() >= strip - 0.5, "{width}x{tall}: {plan:?}");
            assert!(plan.foot.min.y >= plan.words.max.y && plan.beside == (width >= BESIDE), "{width}x{tall}: {plan:?}");
            let page = Page::of(plan.plate);
            let wall = page.place(WALL).union(page.place(FAR));
            assert!(wall.contains_rect(plan.picture), "{width}x{tall}: the wall ends at {wall:?}, the picture at {:?}", plan.picture);
        }
        assert!((logo::plate_height(PLATE.width()) - PLATE.height()).abs() < 0.01, "the plate is the logo's own");
        assert_eq!(WALL.right_top(), FAR.left_top());
    }

    /// The pictures there are show what they are said to, each in its own shape, and fit any graphics card.
    #[test]
    fn the_pictures_are_whole() {
        let cells = |shows: Rect, count: usize| vec2(shows.width() * ACROSS as f32, shows.height() * count.div_ceil(ACROSS) as f32);
        let shapes = [WALL.size(), FAR.size(), LOGO.size(), OPEN.size(), LOGO.size(), cells(LOGO, LATHE.2), cells(SPILL, LATHE.2), cells(LOGO, GLINTS)];
        for (k, ((bytes, cover), shape)) in PICTURES.into_iter().zip(shapes).enumerate() {
            let picture = opened(bytes);
            let (wide, high) = (picture.width() as f32, picture.height() as f32);
            assert!((wide / high / (shape.x / shape.y) - 1.0).abs() < 0.01, "{k}: {wide} x {high} for {shape:?}");
            assert!(wide.max(high) <= 2048.0, "{k}: {wide} x {high}");
            if let Some(cover) = cover { assert_eq!((opened(cover).width(), opened(cover).height()), (picture.width(), picture.height()), "{k}"); }
        }
        for (fine, side) in [(0.2, 2048), (0.8, 2048), (3.0, 2048), (0.8, 512)] {
            let made = make(fine, side);
            assert_eq!(made.len(), 9);
            assert!(made.iter().all(|image| image.size.iter().all(|&size| size <= side)), "{fine}, {side}");
            assert!(made[4..].iter().all(|image| image.pixels.iter().all(|c| c.a() == 0)), "light hides nothing");
            assert!(made[..2].iter().all(|image| image.pixels.iter().all(|c| c.a() == 255)), "a wall is a wall");
            let wide = made[2].size[0] as f32;
            assert!(wide <= (LOGO.width() * fine).ceil().max(1.0) && (fine > 1.2 || side < 2048 || (wide - LOGO.width() * fine).abs() < 1.5), "{fine}: {wide}");
        }
    }

    /// The letter is built, stands whole while a light passes, is taken apart, and all of that again: with no jump in any of
    /// it, from wherever it was pressed.
    #[test]
    fn a_letter_is_built_and_taken_apart_for_ever() {
        for from in [Moment::NONE, -40.0, 96.0, 180.0, Moment::ALL] {
            let mut last = Moment::of(0.0, from);
            assert!((last.line - from).abs() < 0.5, "from {from}: {last:?}");
            let (mut whole, mut none, mut passed) = (0, 0, 0);
            for k in 1..(3.2 * Moment::ROUND / 0.02) as usize {
                let next = Moment::of(k as f32 * 0.02, from);
                assert!((Moment::NONE..=Moment::ALL).contains(&next.line) && (0.0..=1.0).contains(&next.lathe));
                assert!((next.line - last.line).abs() < 14.0, "from {from}, {}: {last:?}, {next:?}", k as f32 * 0.02);
                assert!((next.lathe - last.lathe).abs() < 0.12, "from {from}, {}: {last:?}, {next:?}", k as f32 * 0.02);
                if next.line == Moment::ALL && last.line < Moment::ALL { whole += 1; }
                if next.line < Moment::NONE + 1.0 && last.line >= Moment::NONE + 1.0 { none += 1; }
                if let (Some(a), Some(b)) = (last.glint, next.glint) { assert!(b > a && next.line == Moment::ALL); }
                if next.glint.is_none() && last.glint.is_some() { passed += 1; }
                last = next;
            }
            assert!(whole == 3 && passed == 3 && (2..=4).contains(&none), "from {from}: whole {whole}, none of it {none}, passed {passed}");
        }
    }

    /// The lamps burn in the end, whichever way they come on; and a light between two places is all there.
    #[test]
    fn the_lights_come_on() {
        for gently in [true, false] {
            assert!(lamps(0.0, gently) < 0.2 && lamps(0.9, gently) == 1.0);
            assert!((0..100).all(|k| (0.0..=1.0).contains(&lamps(k as f32 * 0.01, gently))));
        }
        for count in [LATHE.2, GLINTS] {
            for k in 0..200 {
                let [(a, share), (b, other)] = between(k as f32 * 0.1 - 2.0, count);
                assert!(b == a + 1 && b < count && (share + other - 1.0).abs() < 1e-4 && share >= 0.0 && other >= 0.0);
            }
        }
    }
}
