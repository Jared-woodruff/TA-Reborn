//! How the radial menu is painted (its shapes are `shape.rs`; where things go and when is
//! `hud/radial.rs`). Every plate is a bevelled piece of worn grey-green metal lit from the top left, as
//! the order plates are: a face shaded like a dome, a grain laid in it, a lit edge above and a shaded
//! one below, a shadow on what lies under it. What is set has a green light along its inner edge, what
//! is under the pointer is green glass alight and risen, what cannot be taken back is red, what would
//! do nothing is dull. Round it runs a steel rim with a rivet between the plates and a lamp where the
//! pointer is; in the middle sits the unit on its seat, with its health round it.

use std::sync::Arc;

use egui::{Color32, Context, Galley, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2 as EVec2, pos2, vec2};
use ta_ui::metal;

use super::shape::{self, Sector, facing, polar};
use crate::hud::UnitPic;
use crate::hud::deck::{cost_lettering, cost_strip};
use crate::hud_icons::{self, Glyph};
use crate::radial::{self, Entry, Id, Tone};
use crate::theme::*;

/// Where the ring is and how big, this frame: what every plate is measured from.
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub centre: Pos2,
    /// The interface's size for the ring (1 at 720 points high, up to 1.5).
    pub scale: f32,
    /// The radii of its inner and outer edge as drawn now (they swell as it opens).
    pub r0: f32,
    pub r1: f32,
    /// How opaque the whole of it is (0 to 1).
    pub alpha: f32,
    /// Reduced flashes: no bright pulses, a dimmer glow.
    pub calm: bool,
}

impl Space {
    /// How far from the middle the menu's parts may go: the room the menu asks of the screen (the
    /// middle is kept this far from the edges of the battlefield).
    pub fn reach(&self) -> f32 {
        (radial::OUTER + radial::MARGIN) * self.scale
    }

    /// A length in points at this size.
    fn pt(&self, v: f32) -> f32 {
        v * self.scale
    }

    /// The size of lettering that grows with the ring, but more slowly than it does.
    fn text(&self, v: f32) -> f32 {
        v * self.scale.sqrt()
    }
}

/// How one plate is drawn this frame: the values that move (see `radial_motion`).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// How lit it is: under the pointer or the stick, or the choice just made (0 to 1; a little
    /// over while the light swings past, when the plate rises a little more than it lights).
    pub hot: f32,
    /// How far it is pressed (0 to 1): the flash on it (which reduced flashes leaves out) ...
    pub press: f32,
    /// ... and how far it sinks (0 to 1; none with reduced motion).
    pub sink: f32,
    /// How refused it is (0 to 1): tinted red for a moment, whether or not it shakes.
    pub warn: f32,
    /// How opaque it is (0 to 1).
    pub alpha: f32,
    /// How far out from the middle it has come: 1 in place, less near the hub.
    pub grow: f32,
    /// How far it has turned from its place (radians, clockwise).
    pub swing: f32,
    /// How far it is pushed out (points at the smallest size) besides what the pointer's light gives.
    pub lift: f32,
    /// How far it is shaken to the side (points): a choice that cannot be made.
    pub nudge: f32,
    /// How far its count has popped (0 to 1): a unit queued.
    pub pop: f32,
}

impl Look {
    pub const REST: Look = Look { hot: 0.0, press: 0.0, sink: 0.0, warn: 0.0, alpha: 1.0, grow: 1.0, swing: 0.0, lift: 0.0, nudge: 0.0, pop: 0.0 };
}

/// A shade of what is on: TA Reborn's green light, or a theme's as bright.
fn lit(r: u8, g: u8, b: u8) -> Color32 {
    live_shade(Color32::from_rgb(r, g, b))
}

fn parts(c: Color32) -> [f32; 3] {
    [f32::from(c.r()), f32::from(c.g()), f32::from(c.b())]
}

/// The colours a plate is made in: its faces from the hub outwards, unlit and lit, and its inks.
struct Skin {
    inner: [f32; 3],
    outer: [f32; 3],
    lit_inner: [f32; 3],
    lit_outer: [f32; 3],
    /// The glow round it when it is lit.
    glow: [f32; 3],
    /// The light all over it while it is switched on or set.
    set: [f32; 3],
    /// The line round it, unlit and lit.
    edge: Color32,
    edge_lit: Color32,
    /// The lettering on it, unlit and lit (dark on the green, light on the red).
    ink: Color32,
    ink_lit: Color32,
    /// Whether the lit face is bright enough for dark lettering.
    dark_ink_lit: bool,
}

impl Skin {
    fn of(e: &Entry, depth: usize) -> Skin {
        // (A ring opened from another is a little cooler and darker than the first: one level in.)
        let deep = 1.0 - 0.1 * depth.min(2) as f32;
        let tint = |c: [f32; 3]| [c[0] * deep, c[1] * deep, (c[2] * deep + 2.0 * depth.min(2) as f32).min(255.0)];
        let set = parts(lit(2, 9, 0));
        if e.disabled {
            Skin { inner: [24.0, 26.0, 24.0], outer: [38.0, 41.0, 37.0], lit_inner: [31.0, 34.0, 31.0], lit_outer: [47.0, 51.0, 46.0], glow: [84.0, 90.0, 82.0], set, edge: Color32::from_rgb(30, 33, 29), edge_lit: Color32::from_rgb(66, 72, 64), ink: Color32::from_rgb(120, 122, 104), ink_lit: Color32::from_rgb(147, 149, 128), dark_ink_lit: false }
        } else if e.tone == Tone::Danger {
            Skin {
                inner: [64.0, 20.0, 13.0],
                outer: [112.0, 38.0, 26.0],
                lit_inner: [128.0, 36.0, 22.0],
                lit_outer: [214.0, 70.0, 46.0],
                glow: [244.0, 90.0, 68.0],
                set,
                edge: Color32::from_rgb(40, 14, 10),
                edge_lit: Color32::from_rgb(255, 150, 120),
                ink: Color32::from_rgb(250, 226, 212),
                ink_lit: Color32::from_rgb(255, 244, 236),
                dark_ink_lit: false,
            }
        } else {
            Skin {
                inner: tint([25.0, 29.0, 25.0]),
                outer: tint([72.0, 80.0, 70.0]),
                lit_inner: parts(lit(34, 92, 24)),
                lit_outer: parts(lit(98, 204, 72)),
                glow: parts(lit(75, 227, 79)),
                set,
                edge: Color32::from_rgb(11, 14, 11),
                edge_lit: pal().live_bright,
                ink: crate::hud_skin::plate_ink(true, 0.0),
                ink_lit: pal().on_live,
                dark_ink_lit: true,
            }
        }
    }

    /// The colour of the face at a point `v` of the way out, with `hot` of the pointer's light, and the dome's light on it.
    fn face(&self, v: f32, hot: f32, dome: f32, set: bool) -> [f32; 3] {
        let t = v.clamp(0.0, 1.0).powf(1.25);
        let mut c = [0.0; 3];
        for k in 0..3 {
            let unlit = self.inner[k] + (self.outer[k] - self.inner[k]) * t;
            let lit = self.lit_inner[k] + (self.lit_outer[k] - self.lit_inner[k]) * t;
            c[k] = unlit + (lit - unlit) * hot;
        }
        if set {
            // (What is switched on or set is a little greener all over.)
            for (c, light) in c.iter_mut().zip(self.set) {
                *c += light * (1.0 - hot);
            }
        }
        // The dome: the side towards the light brighter, the far side darker, less where it is bright already.
        let amp = 15.0 * (1.0 - 0.3 * hot);
        for k in c.iter_mut() {
            *k = (*k + dome * amp).clamp(0.0, 255.0);
        }
        c
    }
}

fn rgb(c: [f32; 3], alpha: f32) -> Color32 {
    Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8).gamma_multiply(alpha.clamp(0.0, 1.0))
}

/// Light that adds to what is under it (the glow round a lit plate).
fn glow(c: [f32; 3], strength: f32) -> Color32 {
    let k = strength.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied((c[0] * k) as u8, (c[1] * k) as u8, (c[2] * k) as u8, 0)
}

/// `c` with its alpha scaled by `k`.
fn fade(c: Color32, k: f32) -> Color32 {
    c.gamma_multiply(k.clamp(0.0, 1.0))
}

// ---- The plates ------------------------------------------------------------------------------

/// The pictures of a ring that offers units or buildings, one size on all its plates, their costs along
/// their feet in one lettering, as the build menu's are. (Their names are in the line under the ring.)
#[derive(Clone, Copy, Debug, Default)]
pub struct Tiles {
    pub side: f32,
    lettering: f32,
}

impl Tiles {
    /// How large they are at the most, at the ring's smallest size.
    pub const MOST: f32 = 52.0;

    /// For the ring `entries` as `sp` has it.
    pub fn of(p: &Painter, sp: &Space, entries: &[Entry]) -> Tiles {
        let costs: Vec<(f32, f32)> = entries.iter().filter_map(|e| e.cost).collect();
        if costs.is_empty() {
            return Tiles::default();
        }
        let side = tile_side(sp, entries.len());
        Tiles { side, lettering: cost_lettering(p, &costs, side, sp.text(10.5)) }
    }
}

/// How large a picture lies on every plate of a ring of `count`, a little clear of its edges: a plate at
/// a slant holds a smaller one than one that stands straight.
fn tile_side(sp: &Space, count: usize) -> f32 {
    let on = |rest: &Sector| {
        let at = polar(rest.centre, (rest.a0 + rest.a1) / 2.0, tile_radius(sp, rest));
        let (mut within, mut past) = (0.0f32, sp.pt(Tiles::MOST));
        while past - within > 0.2 {
            let side = (within + past) / 2.0;
            if rest.holds(Rect::from_center_size(at, EVec2::splat(side)), sp.pt(1.6)) { within = side } else { past = side }
        }
        within
    };
    (0..count).map(|i| on(&plate_at(sp, i, count))).fold(sp.pt(Tiles::MOST), f32::min).floor()
}

/// How far from the middle of the ring a plate's picture stands: where it has as much room to the plate's
/// sides as to the rim, and never further in than halfway between the hub and the rim.
fn tile_radius(sp: &Space, rest: &Sector) -> f32 {
    let half = ((rest.a1 - rest.a0) / 2.0).min(std::f32::consts::FRAC_PI_2);
    (sp.r1 / (1.0 + half.sin())).max((sp.r0 + sp.r1) / 2.0)
}

/// The plate `i` of a ring of `count` in its place.
fn plate_at(sp: &Space, i: usize, count: usize) -> Sector {
    let (a, half) = (radial::angle(i, count), if count == 1 { 3.0 } else { std::f32::consts::PI / count as f32 });
    Sector { centre: sp.centre, r0: sp.r0, r1: sp.r1, a0: a - half, a1: a + half, gap: sp.pt(3.2) }
}

/// One plate of the ring, with its glyph and its words or its picture (`tiles`), its badges and its key.
#[allow(clippy::too_many_arguments)]
pub fn wedge(p: &Painter, ctx: &Context, sp: &Space, i: usize, count: usize, e: &Entry, pic: Option<UnitPic>, tiles: Tiles, look: &Look, depth: usize) {
    let alpha = sp.alpha * look.alpha;
    if alpha <= 0.01 {
        return;
    }
    let skin = Skin::of(e, depth);
    // Where it stands: its sector turned by what it is doing, risen by the light on it.
    let a = radial::angle(i, count) + look.swing;
    let width = std::f32::consts::TAU / count.max(1) as f32;
    let (a0, a1) = if count == 1 { (a - 3.0, a + 3.0) } else { (a - width / 2.0, a + width / 2.0) };
    let strength = if e.disabled { 0.25 } else { 1.0 };
    let hot = look.hot.clamp(0.0, 1.0) * strength;
    // It rises towards the viewer as the light comes on: larger all round (and over its
    // neighbours' edges), its shadow further off; pressed, it goes back down.
    let rise = sp.pt(5.0) * look.hot.clamp(0.0, 1.3) * strength + sp.pt(look.lift) - sp.pt(2.5) * look.sink;
    let offset = vec2(look.nudge * sp.scale, 0.0);
    let centre = sp.centre + offset;
    let (r0, r1) = (sp.r0 * look.grow - 0.45 * rise, sp.r1 * look.grow + 0.55 * rise);
    let sector = Sector { centre, r0, r1, a0, a1, gap: (sp.pt(3.2) - 0.9 * rise).max(-sp.pt(4.0)) };
    let tess = sector.tessellate();

    // The shadow it casts on what is under it: further off the more it has risen.
    let off = vec2(1.4, 2.6) * sp.scale * (1.0 + 1.4 * hot);
    let under = Sector { centre: centre + off, ..sector }.tessellate();
    let shade = (if e.disabled { 0.30 } else { 0.50 }) * alpha;
    let mut mesh = under.fill(|_, _, _| Color32::from_black_alpha((255.0 * shade) as u8));
    mesh.append(under.strip((0.0, sp.pt(4.0 + 5.0 * hot)), |_, _| (Color32::from_black_alpha((255.0 * shade * 0.8) as u8), Color32::TRANSPARENT)));
    p.add(Shape::mesh(mesh));

    // The pointer's light, round it, before the plate goes over it.
    if hot > 0.01 {
        let k = hot * if sp.calm { 0.38 } else { 0.62 } * alpha;
        p.add(Shape::mesh(tess.strip((sp.pt(-1.0), sp.pt(9.0)), |_, n| (glow(skin.glow, k * (0.55 + 0.45 * facing(n).max(0.0) + 0.2)), glow(skin.glow, 0.0)))));
    }

    // Its face: shaded like a dome from the hub outwards and from the light across.
    let body = tess.fill(|at, _, v| {
        let d = (at - sp.centre).normalized();
        rgb(skin.face(v, hot, facing(d), e.lit), alpha * 0.97)
    });
    p.add(Shape::mesh(body));
    // The grain in the metal, laid in the plate's own shape (faint where it is lit).
    let grain = ((1.0 - 0.55 * hot) * if e.disabled { 0.5 } else { 0.9 }) * alpha;
    let a8 = (grain.clamp(0.0, 1.0) * 255.0) as u8;
    p.add(Shape::mesh(tess.textured(metal::grime(ctx), 256.0, Color32::from_rgba_premultiplied(a8, a8, a8, a8))));

    // What is set: a lit line along its inner edge.
    if e.lit && !e.disabled {
        let inner = Sector { r1: r0 + sp.pt(2.4), ..sector }.tessellate();
        let lamp = parts(lit(125, 255, 106));
        p.add(Shape::mesh(inner.fill(|_, _, v| glow(lamp, (0.55 - 0.3 * v) * alpha * (1.0 - 0.6 * hot)))));
    }

    // Its edge, a chamfer: lit on the sides that face the light, shaded on the others (a hard
    // band, then a soft one inside it), and a line round it.
    let shine = if e.disabled { 0.35 } else { 1.0 };
    let chamfer = |n: egui::Vec2, soft: f32| {
        let f = facing(n);
        let light = (f.max(0.0).powf(0.8) * (0.42 + 0.22 * hot) * shine).min(0.8) * soft;
        let dark = (-f).max(0.0).powf(0.8) * 0.62 * soft;
        if light >= dark { Color32::from_white_alpha((255.0 * light * alpha) as u8) } else { Color32::from_black_alpha((255.0 * dark * alpha) as u8) }
    };
    p.add(Shape::mesh(tess.bevel((0.0, sp.pt(1.3)), |n| (chamfer(n, 1.0), chamfer(n, 1.0)))));
    p.add(Shape::mesh(tess.bevel((sp.pt(1.3), sp.pt(3.6)), |n| (chamfer(n, 0.5), Color32::TRANSPARENT))));
    let line = fade(skin.edge, alpha).lerp_to_gamma(fade(skin.edge_lit, alpha), hot);
    p.add(Shape::closed_line(tess.outline_points(), Stroke::new(if hot > 0.5 { 1.6 } else { 1.2 }, line)));
    if look.warn > 0.01 {
        // A refusal: the plate takes a red tint for a moment (dimmer for those who asked for no flashes).
        let k = look.warn * alpha * if sp.calm { 0.55 } else { 1.0 };
        p.add(Shape::mesh(tess.fill(|_, _, _| Color32::from_rgba_unmultiplied(206, 74, 52, (96.0 * k) as u8))));
    }
    if look.press > 0.01 && !sp.calm {
        // The flash of a press: a brief white over the plate.
        p.add(Shape::mesh(tess.fill(|_, _, _| glow([255.0, 244.0, 214.0], 0.22 * look.press * alpha))));
    }

    // Its contents, fitted to the room the plate has.
    let ink = fade(if hot > 0.5 { skin.ink_lit } else { skin.ink }, alpha);
    let ink = if hot > 0.01 && hot <= 0.5 { skin.ink.lerp_to_gamma(skin.ink_lit, hot * 2.0).gamma_multiply(alpha) } else { ink };
    let rest = plate_at(sp, i, count);
    content(p, sp, a, &sector, &rest, e, pic, tiles, &skin, hot, alpha, ink, look.pop);

    // Its key, on the rim outside; and a lamp where it is set.
    if let Some(key) = &e.key {
        key_cap(p, sp, polar(centre, a, r1 + sp.pt(14.0 - 1.0 * (1.0 - hot))), key, hot, alpha);
    }
}

/// How large a picture is that stands on a plate with its words, at the ring's smallest size (a kind of building's:
/// that of its first).
pub const PICTURE: f32 = 34.0;

/// How a plate's contents are stacked for words `word` points tall: the size of the glyph, or of the
/// picture in its place (`pictured`), and from the middle of the stack down its top and that of the
/// words. Round the top of the ring the words stand over it (`over`), elsewhere under it: on the side
/// towards the rim, where a plate is widest.
fn stack(sp: &Space, pictured: bool, over: bool, word: f32) -> (f32, f32, f32) {
    let gap = sp.pt(2.0);
    let icon = sp.pt(if pictured { PICTURE } else { 26.0 }).min((sp.r1 - sp.r0 - sp.pt(18.0) - gap - word).max(sp.pt(18.0)));
    let top = -(icon + gap + word) / 2.0;
    if over { (icon, top + word + gap, top) } else { (icon, top, top + icon + gap) }
}

/// Whether the words on a plate whose middle is at the angle `a` stand over its glyph.
fn words_over(a: f32) -> bool {
    a.cos() > 0.6
}

/// The middle of a plate's contents, a little in from its own.
fn middle(sp: &Space, centre: Pos2, a: f32, (r0, r1): (f32, f32), over: bool) -> Pos2 {
    polar(centre, a, (r0 + r1) / 2.0 - sp.pt(2.0)) - vec2(0.0, sp.pt(if over { 1.0 } else { 2.0 }))
}

/// Where words of `size` stand on the plate `rest`, a margin clear of its edges: over or under the glyph
/// or the picture (`pictured`) in the middle of it, or as little to the side of that as gives them the room
/// (a plate at a slant has more on its outer side); none where it has no room for them.
fn word_box(sp: &Space, rest: &Sector, pictured: bool, size: EVec2) -> Option<Rect> {
    let a = (rest.a0 + rest.a1) / 2.0;
    let over = words_over(a);
    let at = middle(sp, rest.centre, a, (rest.r0, rest.r1), over);
    let top = at.y + stack(sp, pictured, over, size.y).2;
    let holds = |from: f32, to: f32| rest.holds(Rect::from_min_max(pos2(from, top), pos2(to, top + size.y)), sp.pt(1.6));
    if !holds(at.x, at.x) {
        return None;
    }
    // (How far the room reaches to the left and to the right, to a fraction of a point.)
    let reach = |side: f32| {
        let (mut within, mut past) = (0.0f32, size.x);
        while past - within > 0.2 {
            let x = (within + past) / 2.0;
            if holds((at.x + side * x).min(at.x), (at.x + side * x).max(at.x)) { within = x } else { past = x }
        }
        within
    };
    let (from, to) = (at.x - reach(-1.0) + size.x / 2.0, at.x + reach(1.0) - size.x / 2.0);
    (from <= to + 0.5).then(|| Rect::from_min_size(pos2(at.x.clamp(from.min(to), from.max(to)) - size.x / 2.0, top), size))
}

/// How far round the rim from the middle of the plate `rest` its arrowhead stands (radians): as little
/// as keeps it clear of its words `on`, which on the ring's lower half reach the rim there.
fn arrow_turn(sp: &Space, rest: &Sector, on: Option<Rect>) -> f32 {
    let (a, half) = ((rest.a0 + rest.a1) / 2.0, (rest.a1 - rest.a0) / 2.0);
    let clear = |turn: f32| on.is_none_or(|words| !words.intersects(Rect::from_center_size(polar(rest.centre, a + turn, rest.r1 - sp.pt(6.0)), EVec2::splat(sp.pt(10.0)))));
    (0..=8).flat_map(|i| [1.0, -1.0].map(|way| way * half * 0.1 * i as f32)).find(|&turn| clear(turn)).unwrap_or(0.0)
}

/// A plate's words, in the room it has where they stand: in capitals, as on the command plate.
fn words_on(p: &Painter, sp: &Space, rest: &Sector, e: &Entry, ink: Color32) -> Arc<Galley> {
    worded(p, &ta_ui::i18n::upper(&e.label), sp.text(10.5), ink, &|size| word_box(sp, rest, e.picture.is_some(), size).is_some())
}

/// The glyph (or a small picture) and the words, or the picture with its cost, and the badges of a plate: `plate` as it stands
/// now, at the angle `a`, and `rest` as it is in its place (what its words are fitted to: they keep their
/// size as it comes, rises and shakes).
#[allow(clippy::too_many_arguments)]
fn content(p: &Painter, sp: &Space, a: f32, plate: &Sector, rest: &Sector, e: &Entry, pic: Option<UnitPic>, tiles: Tiles, skin: &Skin, hot: f32, alpha: f32, ink: Color32, pop: f32) {
    let (centre, r0, r1) = (plate.centre, plate.r0, plate.r1);
    if let Some((metal_cost, energy_cost)) = e.cost {
        // (As the plate rises its picture swells.)
        let out = tile_radius(sp, rest) + ((r0 + r1) - (rest.r0 + rest.r1)) / 2.0;
        let rect = Rect::from_center_size(polar(centre, a, out), EVec2::splat(tiles.side * (1.0 + 0.08 * hot)));
        let faint = alpha * if e.disabled { 0.5 } else { 1.0 };
        p.rect_filled(rect.expand(1.0), 0.0, Color32::from_black_alpha((200.0 * alpha) as u8));
        match pic {
            Some(pic) => pic.paint_on(p, rect, Color32::WHITE.gamma_multiply(faint), e.ground),
            None => {
                // (Its name in place of a picture that could not be drawn, as in the build menu.)
                let name = p.layout(e.label.clone(), strong(sp.text(8.5)), fade(pal().text_bright, faint), rect.width() - 4.0);
                p.with_clip_rect(rect.intersect(p.clip_rect())).galley(rect.min + vec2(2.0, 2.0), name, Color32::PLACEHOLDER);
            }
        }
        cost_strip(p, rect, metal_cost, energy_cost, tiles.lettering, faint);
        if alpha > 0.5 {
            p.add(crate::hud::pic_frame(rect, hot > 0.5));
        }
        if e.count > 0 {
            // (How many are queued, on the picture's corner. A unit just queued: the count swells and settles.)
            let radius = sp.pt(8.0) * (1.0 + 0.45 * pop);
            badge(p, rect.right_top() + vec2(-6.0, 6.0) * sp.scale, radius, &count_text(e.count), alpha, matches!(e.id, Id::Produce(_)), sp);
        }
        return;
    }
    let over = words_over((rest.a0 + rest.a1) / 2.0);
    let label = words_on(p, sp, rest, e, ink);
    // (Where long words have to stand a little to the side, the glyph goes with them.)
    let on = word_box(sp, rest, e.picture.is_some(), label.size());
    let side = on.map_or(0.0, |b| b.center().x - middle(sp, rest.centre, (rest.a0 + rest.a1) / 2.0, (rest.r0, rest.r1), over).x);
    let at = middle(sp, centre, a, (r0, r1), over) + vec2(side, 0.0);
    let (icon, icon_top, word_top) = stack(sp, e.picture.is_some(), over, label.size().y);
    // (As the plate rises its glyph swells and its word moves off it, towards the rim.)
    let off = sp.pt(1.4) * hot * if over { -1.0 } else { 1.0 };
    let icon_rect = Rect::from_center_size(pos2(at.x, at.y + icon_top + icon / 2.0), EVec2::splat(icon * (1.0 + 0.1 * hot)));
    if let Some(pic) = pic {
        pic.paint_on(p, icon_rect, Color32::WHITE.gamma_multiply(alpha * if e.disabled { 0.5 } else { 1.0 }), e.ground);
        if alpha > 0.5 {
            p.add(crate::hud::pic_frame(icon_rect, hot > 0.5));
        }
    } else if let Some(glyph) = e.glyph {
        stamp(p, icon_rect, glyph, ink, alpha, skin.dark_ink_lit && hot > 0.5);
    }
    outlined(p, pos2(at.x, at.y + word_top + off), label, ink, alpha, !(skin.dark_ink_lit && hot > 0.5));
    if e.opens {
        // A small arrowhead at its outer edge, pointing out: it opens a ring of its own.
        let at = a + arrow_turn(sp, rest, on);
        let out = vec2(at.sin(), -at.cos());
        let side = vec2(-out.y, out.x) * sp.pt(4.4);
        let tip = polar(centre, at, r1 - sp.pt(4.2 - 1.2 * hot));
        let foot = tip - out * sp.pt(4.2);
        let (fill, edge) = if skin.dark_ink_lit && hot > 0.5 { (pal().on_live, Color32::from_white_alpha(70)) } else { (pal().accent, Color32::from_black_alpha(170)) };
        p.add(Shape::convex_polygon(vec![tip, foot + side, foot - side], fade(fill, alpha), Stroke::new(1.0, fade(edge, alpha))));
    }
    // How many choices there are within: a roundel on the glyph's corner (lower on one whose word stands over it).
    if e.count > 0 {
        let from = if over { vec2(3.0, 7.0) } else { vec2(1.0, 1.0) } * sp.scale;
        badge(p, icon_rect.right_top() + from, sp.pt(7.0) * (1.0 + 0.45 * pop), &count_text(e.count), alpha, false, sp);
    }
    // On or the setting it has: a lamp on the inner edge.
    if e.lit && !e.disabled {
        p.add(metal::faded_lamp(polar(centre, a, r0 + sp.pt(7.5)), sp.pt(2.6), pal().live, 1.0, alpha));
    }
}

fn count_text(n: usize) -> String {
    if n > 99 { "99+".to_string() } else { n.to_string() }
}

/// `text` in lettering `size` points high, where there is room for it (`holds`, of its lines' size): on
/// one line, a little smaller where it has to be, else on two or three broken between its words, smaller
/// still where that takes it; and a word too long for any of that broken itself, with a hyphen. Its
/// lines are centred: it is drawn from the middle of its top ([`outlined`]).
fn worded(p: &Painter, text: &str, size: f32, ink: Color32, holds: &dyn Fn(EVec2) -> bool) -> Arc<Galley> {
    const TRIES: [(usize, f32); 12] = [(1, 1.0), (1, 0.92), (1, 0.84), (2, 0.92), (2, 0.84), (2, 0.76), (1, 0.76), (3, 0.84), (3, 0.76), (1, 0.7), (2, 0.7), (3, 0.7)];
    let laid = |text: &str, k: f32| {
        let mut job = egui::text::LayoutJob::simple(text.to_string(), strong(size * k), ink, f32::INFINITY);
        job.halign = egui::Align::Center;
        p.layout_job(job)
    };
    let width = |part: &str| p.layout_no_wrap(part.to_string(), strong(size), ink).size().x;
    let on = |lines: usize| if lines == 1 { Some(text.to_string()) } else { broken(text, lines, &between_words(text), &width) };
    let found = TRIES.into_iter().find_map(|(lines, k)| on(lines).map(|text| laid(&text, k)).filter(|galley| holds(galley.size())));
    found.unwrap_or_else(|| {
        let mut breaks = between_words(text);
        breaks.extend(in_words(text));
        breaks.sort_unstable();
        let parts = |lines: usize| broken(text, lines, &breaks, &width).unwrap_or_else(|| text.to_string());
        [(2, 0.84), (2, 0.76), (3, 0.84), (3, 0.76)].into_iter().map(|(lines, k)| laid(&parts(lines), k)).find(|galley| holds(galley.size())).unwrap_or_else(|| laid(&parts(3), 0.7))
    })
}

/// Where a line may end in `text` (as bytes into it, and whether it takes a hyphen there): at a space
/// or after a hyphen; in writing without spaces, between two signs, but not before one that belongs
/// to the one before it.
fn between_words(text: &str) -> Vec<(usize, bool)> {
    let sign = |c: char| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}');
    let tied = |c: char| "ー・ァィゥェォッャュョぁぃぅぇぉっゃゅょ".contains(c);
    text.char_indices().zip(text.chars().skip(1)).map(|((i, before), c)| (i + before.len_utf8(), before, c)).filter(|&(_, before, c)| c == ' ' || before == '-' && c != ' ' || sign(before) && sign(c) && !tied(c)).map(|(i, ..)| (i, false)).collect()
}

/// Where a word may be broken with a hyphen: between two syllables, as near as its letters tell them
/// (before the last consonant between two vowels, or before the last two where they are said as one:
/// "tele-trans-por-tar"), or where they tell nothing of it, anywhere.
fn in_words(text: &str) -> Vec<(usize, bool)> {
    let letters: Vec<(usize, char)> = text.char_indices().map(|(i, c)| (i, c.to_lowercase().next().unwrap_or(c))).collect();
    let at = |k: usize| letters.get(k).map_or(' ', |&(_, c)| c);
    let is = |k: usize| "aeiouyäöüáéíóúàèìòùâêîôûãõåæøœąęıаеёиоуыэюяіїє".contains(at(k));
    let not = |k: usize| at(k).is_alphabetic() && !is(k);
    let as_one = |k: usize| "bcdfgkptvбвгдкптф".contains(at(k)) && "lrлр".contains(at(k + 1));
    let syllable = |k: usize| not(k) && is(k + 1) && !as_one(k - 1) || as_one(k) && is(k + 2);
    // (Never so near an end that a letter is left alone, nor in the middle of a word with no vowel before it.)
    let inside = |k: usize| at(k - 1).is_alphabetic() && at(k).is_alphabetic() && at(k + 1).is_alphabetic() && at(k - 2).is_alphabetic();
    let voiced = |k: usize| (0..k).rev().take_while(|&i| at(i).is_alphabetic()).any(is);
    let breaks = |test: &dyn Fn(usize) -> bool| -> Vec<(usize, bool)> { (2..letters.len().saturating_sub(1)).filter(|&k| inside(k) && test(k)).map(|k| (letters[k].0, true)).collect() };
    let told = breaks(&|k| voiced(k) && syllable(k));
    if told.is_empty() { breaks(&|_| true) } else { told }
}

/// `text` on so many `lines`, as even as can be, `width` measuring a piece of it: broken at some of
/// `breaks`, sooner between its words than in one; none where there are not enough of those.
fn broken(text: &str, lines: usize, breaks: &[(usize, bool)], width: &dyn Fn(&str) -> f32) -> Option<String> {
    if lines <= 1 {
        return Some(text.to_string());
    }
    let mut best: Option<(f32, String)> = None;
    for (k, &(at, hyphen)) in breaks.iter().enumerate() {
        let first = format!("{}{}", text[..at].trim_end(), if hyphen { "-" } else { "" });
        let rest = &text[at..];
        let after: Vec<(usize, bool)> = breaks[k + 1..].iter().map(|&(i, h)| (i - at, h)).collect();
        let Some(rest) = broken(rest, lines - 1, &after, width) else { continue };
        let lines = format!("{first}\n{}", rest.trim_start());
        let hyphens = lines.matches("-\n").count() - text.matches('-').count().min(lines.matches("-\n").count());
        let wide = lines.lines().map(width).fold(0.0, f32::max) * (1.0 + 0.15 * hyphens as f32);
        if best.as_ref().is_none_or(|&(was, _)| wide < was) {
            best = Some((wide, lines));
        }
    }
    best.map(|(_, lines)| lines)
}

/// Lettering with the dark edge TA's has (and its own shadow below), from the middle of its top at `at`:
/// `thick` for light letters on dark.
fn outlined(p: &Painter, at: Pos2, galley: Arc<Galley>, ink: Color32, alpha: f32, thick: bool) {
    // (Its first line's left edge on a whole point, as lettering is sharpest.)
    let left = at.x + galley.rect.left();
    let at = pos2(at.x + left.round() - left, at.y.round());
    if thick {
        let edge = Color32::from_black_alpha((205.0 * alpha) as u8);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
            p.galley_with_override_text_color(at + vec2(dx, dy), galley.clone(), edge);
        }
    } else {
        // (Dark letters on what is alight: a light edge below.)
        p.galley_with_override_text_color(at + vec2(0.0, 1.0), galley.clone(), Color32::from_white_alpha((90.0 * alpha) as u8));
    }
    p.galley_with_override_text_color(at, galley, ink);
}

/// A die-stamped glyph: a dark edge below it, or on a plate alight (`dark`) a light one.
fn stamp(p: &Painter, rect: Rect, glyph: Glyph, ink: Color32, alpha: f32, dark: bool) {
    if dark {
        hud_icons::paint(p, rect.translate(vec2(0.8, 1.0)), glyph, Color32::from_white_alpha((120.0 * alpha) as u8));
    } else {
        hud_icons::paint(p, rect.translate(vec2(1.0, 1.0)), glyph, Color32::from_black_alpha((180.0 * alpha) as u8));
    }
    hud_icons::paint(p, rect, glyph, ink);
}

/// A roundel with a figure in it: of cream metal, how many are queued; for what is not a queue, of steel.
fn badge(p: &Painter, c: Pos2, r: f32, text: &str, alpha: f32, queued: bool, sp: &Space) {
    p.circle_filled(c + vec2(0.7, 1.2), r + 0.6, Color32::from_black_alpha((150.0 * alpha) as u8));
    p.circle_filled(c, r + 1.0, fade(metal::STEEL_EDGE, alpha));
    let (body, shine) = if queued { (Color32::from_rgb(166, 163, 126), Color32::from_rgb(238, 235, 198)) } else { (Color32::from_rgb(76, 83, 87), Color32::from_rgb(142, 150, 155)) };
    p.circle_filled(c, r, fade(body, alpha));
    p.circle_filled(c + vec2(-r * 0.22, -r * 0.28), r * 0.72, fade(shine, 0.55 * alpha));
    p.circle_filled(c + vec2(r * 0.12, r * 0.2), r * 0.62, fade(body, 0.85 * alpha));
    let ink = if queued { Color32::from_rgb(20, 22, 10) } else { pal().text_bright };
    let galley = p.layout_no_wrap(text.to_string(), display(sp.text(if text.len() > 2 { 9.5 } else { 11.0 })), ink);
    let at = c - galley.size() / 2.0 + vec2(0.0, 0.5);
    if queued {
        p.galley_with_override_text_color(at + vec2(0.0, 0.8), galley.clone(), Color32::from_white_alpha((90.0 * alpha) as u8));
    }
    p.galley_with_override_text_color(at, galley, fade(ink, alpha));
}

/// A key as a small cap centred at `at` (moved in where a long key would go out of the room the
/// menu has): sunk into the rim, alight with its plate.
pub fn key_cap(p: &Painter, sp: &Space, at: Pos2, key: &str, hot: f32, alpha: f32) {
    let text: String = key.split('+').map(|part| part.trim().to_uppercase()).collect::<Vec<_>>().join(" ");
    if text.chars().count() > 8 {
        return;
    }
    let ink = Color32::from_rgb(222, 218, 186).lerp_to_gamma(pal().live_bright, hot);
    let galley = p.layout_no_wrap(text, strong(sp.text(9.5)), ink);
    // (A lit key swells a little.)
    let mut cap = Rect::from_center_size(at, (galley.size() + vec2(9.0, 3.5) * sp.scale.sqrt()) * (1.0 + 0.1 * hot));
    let room = Rect::from_center_size(sp.centre, EVec2::splat(2.0 * sp.reach()));
    cap = cap.translate(vec2((room.min.x - cap.min.x).max(0.0) - (cap.max.x - room.max.x).max(0.0), (room.min.y - cap.min.y).max(0.0) - (cap.max.y - room.max.y).max(0.0)));
    p.rect_filled(cap.translate(vec2(0.0, 1.0)), 0.0, Color32::from_white_alpha((18.0 * alpha) as u8));
    let fill = Color32::from_black_alpha(196).lerp_to_gamma(pal().live_deep, hot);
    p.rect_filled(cap, 0.0, fade(fill, alpha));
    p.rect_stroke(cap, 0.0, Stroke::new(1.0, fade(metal::STEEL_SHADE.lerp_to_gamma(pal().live_bright, hot), alpha)), StrokeKind::Inside);
    p.hline(cap.shrink2(vec2(3.0, 0.0)).x_range(), cap.min.y + 1.5, Stroke::new(1.0, Color32::from_white_alpha((20.0 * alpha) as u8)));
    p.galley_with_override_text_color(cap.center() - galley.size() / 2.0, galley, fade(ink, alpha));
}

// ---- The rim and the hub -----------------------------------------------------------------------

/// A steel tube bent into a circle, as the colour at `angle` (clockwise from up) and across its
/// width `w` (-1 at the inner edge, 1 at the outer): lit on the side that faces the light, with a
/// glint, dark along its two edges.
fn tube(angle: f32, w: f32, body: Color32) -> Color32 {
    let out = vec2(angle.sin(), -angle.cos());
    let nz = (1.0 - w * w).max(0.0).sqrt();
    let n = [out.x * w, out.y * w, nz];
    let l = norm([shape::LIGHT.x * 0.78, shape::LIGHT.y * 0.78, 0.62]);
    let diffuse = dot(n, l).clamp(0.0, 1.0);
    let half = norm([l[0], l[1], l[2] + 1.0]);
    let spec = dot(n, half).clamp(0.0, 1.0).powf(20.0);
    let shade = 0.26 + 0.74 * diffuse;
    let edge = 1.0 - 0.62 * w.abs().powi(6);
    let c = |v: u8| ((v as f32 * shade + 150.0 * spec) * edge).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(c(body.r()), c(body.g()), c(body.b()))
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// A rivet head with the light on it.
fn rivet(p: &Painter, c: Pos2, r: f32, alpha: f32) {
    p.circle_filled(c + vec2(0.5, 0.9), r, Color32::from_black_alpha((150.0 * alpha) as u8));
    p.circle_filled(c, r + 0.6, fade(metal::STEEL_EDGE, alpha));
    p.circle_filled(c, r, fade(Color32::from_rgb(106, 114, 120), alpha));
    p.circle_filled(c + vec2(-r * 0.3, -r * 0.32), r * 0.45, Color32::from_white_alpha((150.0 * alpha) as u8));
}

/// The rim round the plates: a steel tube with a rivet where two plates meet, a lamp over each
/// plate that is lit (`lamps`: where it reaches round the ring, and how strongly) and a bead of
/// light riding it to the plate the pointer is on (`bead`: its angle and how bright). `depth` rings
/// opened from rings add a thin band of cream metal each outside.
pub fn bezel(p: &Painter, sp: &Space, count: usize, lamps: &[(f32, f32, f32)], bead: Option<(f32, f32)>, depth: usize) {
    let (a, s) = (sp.alpha, sp.scale);
    let (r_in, r_out) = (sp.r1 + 2.0 * s, sp.r1 + 7.0 * s);
    let body = metal::STEEL_BODY;
    let mut tube_mesh = shape::ring(sp.centre, (r_in, r_out), (0.0, std::f32::consts::TAU), 6, |ang, w| tube(ang, w, body).gamma_multiply(a));
    // (A shadow under it, towards the bottom right.)
    let under = shape::ring(sp.centre + vec2(1.2, 2.2) * s, (r_in - 0.5, r_out + 0.5), (0.0, std::f32::consts::TAU), 1, |_, _| Color32::from_black_alpha((120.0 * a) as u8));
    p.add(Shape::mesh(under));
    tube_mesh.indices.shrink_to_fit();
    p.add(Shape::mesh(tube_mesh));
    for k in 1..=depth.min(2) {
        let r = r_out + 3.0 * s * k as f32;
        p.add(Shape::mesh(shape::ring(sp.centre, (r - 1.0 * s, r + 1.0 * s), (0.0, std::f32::consts::TAU), 2, |ang, w| tube(ang, w, Color32::from_rgb(150, 150, 118)).gamma_multiply(a))));
    }
    if count > 1 {
        let step = std::f32::consts::TAU / count as f32;
        for k in 0..count {
            rivet(p, polar(sp.centre, (k as f32 - 0.5) * step, (r_in + r_out) / 2.0), 1.7 * s, a);
        }
    }
    let light = parts(lit(96, 240, 88));
    for &(lo, hi, strength) in lamps {
        let k = strength * if sp.calm { 0.7 } else { 1.0 } * a;
        let mesh = shape::ring(sp.centre, (r_in + 1.3 * s, r_out - 1.3 * s), (lo, hi), 4, |_, w| glow(light, k * (1.0 - w * w * 0.8)));
        p.add(Shape::mesh(mesh));
    }
    if let Some((angle, strength)) = bead {
        // The bead: a small bright lamp on the rim (its halo is left out for those who asked for no flashes).
        let c = polar(sp.centre, angle, (r_in + r_out) / 2.0);
        let k = strength.clamp(0.0, 1.0) * a;
        if !sp.calm {
            for (reach, strength) in [(4.4, 0.10), (3.2, 0.17), (2.2, 0.30)] {
                p.circle_filled(c, 1.6 * s * reach, glow(light, strength * k));
            }
        }
        p.circle_filled(c, 2.3 * s, fade(pal().live_bright.lerp_to_gamma(Color32::WHITE, 0.25), k));
        p.circle_filled(c + vec2(-0.5, -0.6) * s, 1.1 * s, Color32::from_white_alpha((230.0 * k) as u8));
    }
}

/// A ring of light that spreads from `at` and thins as it goes (`t` 0 to 1): the choice that was
/// made, going. (Not drawn with reduced flashes: it is a pulse of light.)
pub fn ripple(p: &Painter, sp: &Space, at: Pos2, t: f32) {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 || sp.calm {
        return;
    }
    let spread = 1.0 - (1.0 - t).powi(3);
    let fall = (1.0 - t).powi(2);
    p.circle_stroke(at, sp.pt(7.0 + 44.0 * spread), Stroke::new(sp.text(2.4) * (1.0 - 0.6 * t), glow(parts(lit(110, 244, 100)), 0.55 * fall)));
}

/// The soft shade under the whole ring: darker near it, gone by the time it has a hand's breadth.
pub fn pool(p: &Painter, sp: &Space) {
    let a = sp.alpha;
    let r = sp.r1 + 8.0 * sp.scale;
    let stops = [
        (0.0, Color32::from_black_alpha((120.0 * a) as u8)),
        (r, Color32::from_black_alpha((120.0 * a) as u8)),
        (r + 14.0 * sp.scale, Color32::from_black_alpha((78.0 * a) as u8)),
        (r + 30.0 * sp.scale, Color32::from_black_alpha((34.0 * a) as u8)),
        (r + 48.0 * sp.scale, Color32::TRANSPARENT),
    ];
    p.add(Shape::mesh(shape::disc(sp.centre + vec2(0.0, 3.0 * sp.scale), &stops)));
}

/// What the middle of the menu shows.
pub struct Hub<'a> {
    pub picture: Option<UnitPic>,
    pub name: &'a str,
    /// The share of health left (none: no ring).
    pub health: Option<f32>,
    /// In a ring opened from another: the ring's name, how many plates the ring before had and which
    /// of them opened this one.
    pub back: Option<(&'a str, usize, Option<usize>)>,
    /// Which page of how many, the page the dots were on a moment ago and how far they have come
    /// from it (0 to 1).
    pub page: Option<(usize, usize)>,
    pub page_from: Option<usize>,
    pub page_mix: f32,
    /// How much the hub is lit, when the pointer is over it (it goes back).
    pub hot: f32,
}

/// The hub: the seat, and on it the unit (or the way back).
pub fn hub(p: &Painter, sp: &Space, h: &Hub, face_alpha: f32) {
    hub_seat(p, sp, h.hot);
    hub_face(p, sp, h, face_alpha);
}

/// The hub's seat: a steel ring, and in it the well.
pub fn hub_seat(p: &Painter, sp: &Space, hot: f32) {
    let (a, s) = (sp.alpha, sp.scale);
    let r = (sp.r0 - 5.0 * s).max(8.0);
    let c = sp.centre;
    p.add(Shape::mesh(shape::ring(c + vec2(0.8, 1.6) * s, (r - 1.0, r + 4.5 * s), (0.0, std::f32::consts::TAU), 1, |_, _| Color32::from_black_alpha((130.0 * a) as u8))));
    p.add(Shape::mesh(shape::ring(c, (r, r + 4.0 * s), (0.0, std::f32::consts::TAU), 5, |ang, w| tube(ang, w, metal::STEEL_BODY).gamma_multiply(a))));
    let well = Color32::from_rgb(27, 34, 25).lerp_to_gamma(lit(40, 84, 24), hot);
    p.add(Shape::mesh(shape::disc(c, &[(0.0, well.gamma_multiply(a)), (r * 0.72, Color32::from_rgb(17, 23, 15).lerp_to_gamma(lit(20, 46, 12), hot).gamma_multiply(a)), (r, Color32::from_rgb(7, 10, 6).gamma_multiply(a))])));
}

/// What is on the hub's seat: the unit and its health and name, or the way back, and the dots of a
/// long ring's pages; `face_alpha` fades it (one face goes as the next comes).
pub fn hub_face(p: &Painter, sp: &Space, h: &Hub, face_alpha: f32) {
    let (a, s) = (sp.alpha * face_alpha, sp.scale);
    let r = (sp.r0 - 5.0 * s).max(8.0);
    let c = sp.centre;
    // Its health, round the well: a track and what is left of it (on the unit's own ring, not on
    // the way back).
    if let Some(health) = h.health.filter(|_| h.back.is_none()) {
        let (ri, ro) = (r - 6.5 * s, r - 3.2 * s);
        p.add(Shape::mesh(shape::ring(c, (ri, ro), (0.0, std::f32::consts::TAU), 2, |_, w| Color32::from_black_alpha((150.0 * (1.0 - 0.4 * w.abs()) * a) as u8))));
        let colour = if health > 0.6 { pal().good } else if health > 0.3 { caution() } else { pal().bad };
        if health > 0.004 {
            p.add(Shape::mesh(shape::ring(c, (ri + 0.4, ro - 0.4), (0.0, std::f32::consts::TAU * health), 3, |_, w| {
                let lift = 1.0 - 0.55 * w.abs();
                Color32::from_rgb((colour.r() as f32 * lift) as u8, (colour.g() as f32 * lift) as u8, (colour.b() as f32 * lift) as u8).gamma_multiply(a)
            })));
        }
    }
    if let Some((ring, parts, from)) = h.back {
        // A way back: a small dial of the ring before with the plate this ring came from lit, the arrow
        // over it, and the ring's name.
        let dial = Pos2::new(c.x, c.y - 12.0 * s);
        let (di, dr) = (9.0 * s, 18.5 * s);
        let step = std::f32::consts::TAU / parts.max(1) as f32;
        p.add(Shape::mesh(shape::ring(dial, (di - 1.0, dr + 1.0), (0.0, std::f32::consts::TAU), 1, |_, _| Color32::from_black_alpha((190.0 * a) as u8))));
        for k in 0..parts.max(1) {
            let ours = from == Some(k);
            let (lo, hi) = if parts <= 1 { (0.0, std::f32::consts::TAU) } else { (k as f32 * step - step / 2.0 + 0.06, k as f32 * step + step / 2.0 - 0.06) };
            let (inner, outer) = if ours { (lit(40, 124, 28), lit(112, 224, 92)) } else { (Color32::from_rgb(45, 51, 44), Color32::from_rgb(82, 90, 79)) };
            p.add(Shape::mesh(shape::ring(dial, (di, dr), (lo, hi), 1, |_, w| if w < 0.0 { inner.gamma_multiply(a) } else { outer.gamma_multiply(a) })));
        }
        stamp(p, Rect::from_center_size(dial, EVec2::splat(13.0 * s)), Glyph::Back, fade(pal().button_text, a.min(1.0)), a, false);
        let ink = fade(pal().button_text, a);
        let (name, top) = under(p, ring, sp.text(9.5), ink, r - 3.0 * s, (13.0 * s, 8.5 * s));
        let foot = top + name.size().y;
        outlined(p, pos2(c.x, c.y + top), name, ink, a, true);
        let caption = p.layout_no_wrap(ta_ui::i18n::t("BACK").to_string(), strong(sp.text(8.0)), fade(pal().steel, a));
        p.galley(pos2(c.x - caption.size().x / 2.0, c.y + foot - 0.5 * s), caption, fade(pal().steel, a));
    } else {
        let ink = fade(pal().button_text, a);
        let (name, top) = under(p, h.name, sp.text(9.5), ink, r - 8.0 * s, (13.0 * s, 7.0 * s));
        let two = name.rows.len() > 1;
        if let Some(pic) = h.picture {
            // (A little smaller, and higher, over a name on two lines.)
            let (size, up) = if two { (32.0, 11.0) } else { (36.0, 8.0) };
            let rect = Rect::from_center_size(pos2(c.x, c.y - up * s), EVec2::splat(size * s));
            pic.paint(p, rect, Color32::WHITE.gamma_multiply(a));
            p.add(crate::hud::pic_frame(rect, false));
        }
        if !h.name.is_empty() {
            outlined(p, pos2(c.x, c.y + top), name, ink, a, true);
        }
    }
    // The pages of a ring too long for one: a dot to each, the one it is on lit.
    if let Some((at, of)) = h.page {
        let y = c.y + r - 1.0 * s;
        let spacing = 6.0 * s;
        let x0 = c.x - spacing * (of as f32 - 1.0) / 2.0;
        for k in 0..of.min(9) {
            let now = if k == at.min(of - 1) { 1.0 } else { 0.0 };
            // (The light moves from the page it was on to the one it is on.)
            let lit = match h.page_from {
                Some(from) if from != at => {
                    let was = if k == from { 1.0 } else { 0.0 };
                    was + (now - was) * h.page_mix.clamp(0.0, 1.0)
                }
                _ => now,
            };
            p.add(metal::faded_lamp(pos2(x0 + spacing * k as f32, y), 1.6 * s, pal().live, lit, a));
        }
    }
}

/// A name under the middle of the hub, in a well of radius `room`: laid out, and how far under the
/// middle its top is (`tops`: of one on a line, and on two).
fn under(p: &Painter, text: &str, size: f32, ink: Color32, room: f32, tops: (f32, f32)) -> (Arc<Galley>, f32) {
    let top = |tall: f32| if tall > 1.6 * size { tops.1 } else { tops.0 };
    // (Its letters stand a little inside their lines, at the foot most of all.)
    let name = worded(p, text, size, ink, &|lines| (lines.x / 2.0).hypot(top(lines.y) + lines.y - 0.2 * size) <= room);
    let top = top(name.size().y);
    (name, top)
}

// ---- The line of words ---------------------------------------------------------------------

/// What the plate under the ring says, on a plate of its own: its words over dark glass with a steel
/// edge and a strip of green light. When the words change (`mix`, 0 to 1, is how far the change has
/// come) the new words slide up into the plate as the old slide out, and the plate takes the size
/// of the new on the way; with no words before (or none after) the plate itself comes (or goes).
/// The words slide `slide` points (at the smallest size) as they change: none with reduced motion,
/// when they only cross over. With no room under the ring the plate stands `over` it.
#[allow(clippy::too_many_arguments)]
pub fn plate(p: &Painter, sp: &Space, cur: &str, prev: &str, mix: f32, wrap: f32, slide: f32, over: bool) {
    let m = mix.clamp(0.0, 1.0);
    let e = m * m * (3.0 - 2.0 * m);
    let prev = if m < 1.0 { prev } else { "" };
    if cur.is_empty() && prev.is_empty() {
        return;
    }
    // (The old words go sooner than the new come, so that the two are not read over each other, and the
    // plate has the size of the new words before they are clear: they do not show cut at its sides.)
    let (k_cur, k_prev) = (((m - 0.3) / 0.7).clamp(0.0, 1.0), (1.0 - m * 2.2).clamp(0.0, 1.0));
    let grown = (m * 1.7).min(1.0);
    let grown = grown * grown * (3.0 - 2.0 * grown);
    let layout = |text: &str, k: f32| (!text.is_empty()).then(|| p.layout(text.to_string(), body(sp.text(12.5)), fade(pal().text_bright, sp.alpha * k), wrap));
    let (g_cur, g_prev) = (layout(cur, k_cur), layout(prev, k_prev));
    let size = match (&g_cur, &g_prev) {
        (Some(c), Some(o)) => vec2(o.size().x + (c.size().x - o.size().x) * grown, o.size().y + (c.size().y - o.size().y) * grown),
        (Some(c), None) => c.size(),
        (None, Some(o)) => o.size(),
        (None, None) => return,
    };
    // The plate's own opacity: what it was, to what it is (it comes with its first words, goes with its last).
    let a = sp.alpha * (if prev.is_empty() { 0.0 } else { 1.0 } + ((if cur.is_empty() { 0.0 } else { 1.0 }) - (if prev.is_empty() { 0.0 } else { 1.0 })) * e);
    if a <= 0.01 {
        return;
    }
    let top = if over { sp.centre.y - sp.r1 - sp.pt(31.0) - size.y } else { sp.centre.y + sp.r1 + sp.pt(31.0) };
    // (Under the middle of the ring, or beside a window's edge as near to that as they are whole.)
    let (screen, half) = (p.clip_rect(), size.x / 2.0 + 11.0 + 5.0);
    let middle = if screen.width() > 2.0 * half { sp.centre.x.clamp(screen.left() + half, screen.right() - half) } else { screen.center().x };
    let rect = Rect::from_min_size(pos2(middle - size.x / 2.0, top), size).expand2(vec2(11.0, 5.5));
    p.rect_filled(rect.translate(vec2(1.0, 2.0)), 0.0, Color32::from_black_alpha((90.0 * a) as u8));
    p.add(metal::vgrad(rect, Color32::from_rgba_unmultiplied(16, 24, 12, (232.0 * a) as u8), Color32::from_rgba_unmultiplied(7, 11, 5, (238.0 * a) as u8)));
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, fade(metal::STEEL_BODY, a)), StrokeKind::Outside);
    p.hline(rect.shrink2(vec2(3.0, 0.0)).x_range(), rect.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha((24.0 * a) as u8)));
    // A strip of green light down its left edge.
    let strip = Rect::from_min_max(rect.min + vec2(0.5, 2.0), pos2(rect.min.x + 3.5, rect.max.y - 2.0));
    p.add(metal::vgrad(strip, fade(pal().live, a), fade(pal().live_dim, a)));
    let words = p.with_clip_rect(rect.shrink(1.0).intersect(p.clip_rect()));
    if let Some(g) = g_prev {
        words.galley(pos2(middle - g.size().x / 2.0, top - sp.pt(slide) * e), g, fade(pal().text_bright, sp.alpha * k_prev));
    }
    if let Some(g) = g_cur {
        words.galley(pos2(middle - g.size().x / 2.0, top + sp.pt(slide) * (1.0 - e)), g, fade(pal().text_bright, sp.alpha * k_cur));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &str, glyph: Glyph) -> Entry {
        Entry::new(Id::Info, glyph, label, "what it does")
    }

    /// Runs `draw` in one frame of a 1280 by 720 screen: the bounds of everything it painted.
    fn painted(draw: impl FnOnce(&Painter, &Context)) -> Vec<Rect> {
        let ctx = Context::default();
        crate::theme::install_compact(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let mut draw = Some(draw);
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), max_texture_side: Some(8192), ..Default::default() }, |ui| {
            if let Some(draw) = draw.take() {
                draw(ui.painter(), ui.ctx());
            }
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        shapes.iter().map(|s| s.shape.visual_bounding_rect()).filter(|r| r.is_finite()).collect()
    }

    /// The whole of the menu, plates risen and keys and all, keeps inside the room round its
    /// middle that the menu asks of the screen (`reach` in `Hud::radial_menu`), at every size and
    /// however many plates; the soft shade under it, which is not a part that can be cut, goes beyond.
    #[test]
    fn the_whole_ring_stays_inside_the_room_the_menu_asks_the_screen_for() {
        for scale in [1.0f32, 1.33, 1.5] {
            for count in [1usize, 2, 3, 6, 9] {
                let centre = pos2(640.0, 360.0);
                let sp = Space { centre, scale, r0: radial::INNER * scale, r1: radial::OUTER * scale, alpha: 1.0, calm: false };
                let entries: Vec<Entry> = (0..count)
                    .map(|i| {
                        let mut e = entry(&format!("Choice number {i}"), Glyph::Move);
                        e.key = Some("ALT F".into());
                        e.opens = i % 2 == 0;
                        e.cost = (i % 3 == 0).then_some((1234.0, 56789.0));
                        e.count = i;
                        e
                    })
                    .collect();
                let rects = painted(|p, ctx| {
                    bezel(p, &sp, count, &[(0.0, 1.0, 1.0)], Some((0.4, 1.0)), 2);
                    let tiles = Tiles::of(p, &sp, &entries);
                    for (i, e) in entries.iter().enumerate() {
                        // (The first lit and pressed, risen past its place as a spring swings, the second turned and shrunk.)
                        let look = match i {
                            0 => Look { hot: 1.2, press: 0.5, pop: 1.0, ..Look::REST },
                            1 => Look { grow: 0.6, swing: 0.8, alpha: 0.5, nudge: 3.5, ..Look::REST },
                            _ => Look::REST,
                        };
                        wedge(p, ctx, &sp, i, count, e, None, tiles, &look, 1);
                    }
                    let hub_of = Hub { picture: None, name: "Construction KBot × 12", health: Some(0.5), back: None, page: Some((1, 3)), page_from: Some(0), page_mix: 0.5, hot: 0.0 };
                    hub(p, &sp, &hub_of, 1.0);
                    let back = Hub { back: Some(("BUILD", 9, Some(2))), ..hub_of };
                    hub(p, &sp, &back, 1.0);
                    ripple(p, &sp, polar(centre, 0.0, 90.0 * scale), 0.4);
                });
                let room = Rect::from_center_size(centre, vec2(2.0 * sp.reach(), 2.0 * sp.reach()));
                for r in &rects {
                    assert!(room.expand(0.5).contains_rect(*r), "scale {scale}, {count} plates: {r:?} reaches out of {room:?}");
                }
                assert!(rects.len() > count * 8, "it painted something");
                // (The shade is wider, and soft all the way out.)
                let shade = painted(|p, _| pool(p, &sp));
                let widest = shade.iter().fold(Rect::NOTHING, |a, b| a.union(*b));
                assert!(widest.width() < 2.0 * (sp.r1 + 60.0 * scale), "the shade is a pool, not a floodlight: {widest:?}");
            }
        }
    }

    /// The line under the ring says nothing with no words, comes with its first and goes with its last,
    /// and between two sets of words stays between their sizes, under the ring.
    #[test]
    fn the_line_under_the_ring_changes_from_one_set_of_words_to_the_next() {
        let sp = Space { centre: pos2(640.0, 360.0), scale: 1.0, r0: radial::INNER, r1: radial::OUTER, alpha: 1.0, calm: false };
        let shapes = |cur: &str, prev: &str, mix: f32| painted(|p, _| plate(p, &sp, cur, prev, mix, 330.0, 5.0, false));
        let bounds = |cur: &str, prev: &str, mix: f32| shapes(cur, prev, mix).iter().fold(Rect::NOTHING, |a, b| a.union(*b));
        assert!(shapes("", "", 0.5).is_empty(), "no words, no plate");
        assert!(!shapes("Hold fire", "", 1.0).is_empty());
        assert!(!shapes("", "Hold fire", 0.3).is_empty(), "going");
        assert!(shapes("", "Hold fire", 1.0).is_empty(), "gone");
        let (short, long) = ("Hold fire: never shoots", "Attack (A): click an enemy to destroy it, or the ground to shell it; drag a circle for everything in it");
        let (small, large) = (bounds(short, "", 1.0), bounds(long, "", 1.0));
        for k in 0..=10 {
            let mid = bounds(long, short, k as f32 / 10.0);
            assert!(mid.top() >= sp.centre.y + sp.r1, "under the ring: {mid:?}");
            assert!(mid.width() >= small.width() - 8.0 && mid.width() <= large.width() + 8.0, "step {k}: {mid:?} between {small:?} and {large:?}");
        }
    }

    /// Under a ring by a side of the window the words are whole all the same, and no further from under its
    /// middle than that takes.
    #[test]
    fn the_words_under_the_ring_keep_on_the_screen() {
        let words = "Fusion Reactor\nProduces Energy\nMetal 5130 · Energy 36058 · Build time 93768 (9 min 46 s)";
        let at = |x: f32| {
            let sp = Space { centre: pos2(x, 360.0), scale: 1.0, r0: radial::INNER, r1: radial::OUTER, alpha: 1.0, calm: false };
            painted(|p, _| plate(p, &sp, words, "", 1.0, 330.0, 5.0, false)).iter().fold(Rect::NOTHING, |a, b| a.union(*b))
        };
        let reach = radial::OUTER + radial::MARGIN;
        let (left, middle, right) = (at(reach), at(640.0), at(1280.0 - reach));
        assert!((middle.center().x - 640.0).abs() < 3.0, "{middle:?}");
        assert!(left.left() >= 0.0 && left.left() < 8.0 && right.right() <= 1280.0 && right.right() > 1272.0, "{left:?} and {right:?}");
        assert!((left.width() - middle.width()).abs() < 1.0 && (right.width() - middle.width()).abs() < 1.0);
    }

    /// The words under the ring slide as they change, and with a slide of nothing (reduced motion) they
    /// only cross over: their places do not change from one step to the next.
    #[test]
    fn the_words_slide_only_when_they_are_asked_to() {
        let sp = Space { centre: pos2(640.0, 360.0), scale: 1.0, r0: radial::INNER, r1: radial::OUTER, alpha: 1.0, calm: false };
        // The top of each line of words painted, at several steps of the change.
        let tops = |slide: f32| -> Vec<Vec<f32>> {
            [0.3f32, 0.5, 0.7, 0.9]
                .iter()
                .map(|&mix| {
                    let ctx = Context::default();
                    crate::theme::install_compact(&ctx);
                    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
                    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| plate(ui.painter(), &sp, "Fight: move there", "Attack: shell it", mix, 330.0, slide, false));
                    let shapes = std::mem::take(&mut out.shapes);
                    out.drop_without_applying_deltas();
                    shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some(t.pos.y) } else { None }).collect()
                })
                .collect()
        };
        let slid = tops(5.0);
        let still = tops(0.0);
        let spread = |steps: &[Vec<f32>]| {
            let all: Vec<f32> = steps.iter().filter_map(|t| t.first().copied()).collect();
            all.iter().copied().fold(f32::MIN, f32::max) - all.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!(spread(&slid) > 1.0, "the words slide when asked: {slid:?}");
        assert!(spread(&still) < 1e-3, "and stay where they are with no slide: {still:?}");
    }

    /// What a frame of a full ring costs to paint and to tessellate, and how many vertices go to the
    /// graphics card: at rest, and in a change of ring (the ring that is going under the one that is
    /// coming, as the interface draws them). Run with `--ignored --nocapture`; the figures are the PR's.
    #[test]
    #[ignore]
    fn what_a_frame_of_the_ring_costs() {
        use std::time::{Duration, Instant};
        let ctx = Context::default();
        crate::theme::install_compact(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let count = 9;
        let sp = Space { centre: pos2(640.0, 360.0), scale: 1.0, r0: radial::INNER, r1: radial::OUTER, alpha: 1.0, calm: false };
        let entries: Vec<Entry> = (0..count)
            .map(|i| {
                let mut e = entry(&format!("Choice {i}"), Glyph::Move);
                e.key = Some("ALT F".into());
                e.cost = Some((120.0, 2410.0));
                e.count = i;
                e
            })
            .collect();
        // (RING_PARTS=bare: plates with no words, glyph, key or cost; =none: no plates; for finding what a frame is spent on.)
        let parts = std::env::var("RING_PARTS").unwrap_or_default();
        let entries: Vec<Entry> = if parts == "bare" {
            entries.into_iter().map(|e| Entry { label: String::new(), glyph: None, key: None, cost: None, count: 0, ..e }).collect()
        } else if parts == "none" {
            Vec::new()
        } else {
            entries
        };
        for rings in [1usize, 2] {
            let (mut build, mut tessellate, mut vertices, mut triangles) = (Duration::ZERO, Duration::ZERO, 0usize, 0usize);
            let frames = 200;
            for frame in 0..frames + 20 {
                let t0 = Instant::now();
                let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                    let p = ui.painter();
                    pool(p, &sp);
                    bezel(p, &sp, count, &[(0.0, 1.0, 1.0)], Some((0.4, 1.0)), 1);
                    let tiles = Tiles::of(p, &sp, &entries);
                    for _ in 0..rings {
                        for (i, e) in entries.iter().enumerate() {
                            wedge(p, ui.ctx(), &sp, i, count, e, None, tiles, &Look { hot: if i == 2 { 1.0 } else { 0.0 }, ..Look::REST }, 0);
                        }
                    }
                    hub(p, &sp, &Hub { picture: None, name: "Stumpy", health: Some(0.8), back: None, page: None, page_from: None, page_mix: 1.0, hot: 0.0 }, 1.0);
                    plate(p, &sp, "Attack (A): click an enemy to destroy it", "", 1.0, 330.0, 5.0, false);
                });
                let built = t0.elapsed();
                let t1 = Instant::now();
                let primitives = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
                let tessellated = t1.elapsed();
                out.drop_without_applying_deltas();
                if frame >= 20 {
                    build += built;
                    tessellate += tessellated;
                    for prim in &primitives {
                        if let egui::epaint::Primitive::Mesh(m) = &prim.primitive {
                            vertices += m.vertices.len();
                            triangles += m.indices.len() / 3;
                        }
                    }
                }
            }
            println!(
                "{} ring{} of {count}: {:.0} us to paint, {:.0} us to tessellate, {} vertices and {} triangles a frame",
                rings,
                if rings == 1 { "" } else { "s (a change)" },
                build.as_secs_f64() * 1e6 / frames as f64,
                tessellate.as_secs_f64() * 1e6 / frames as f64,
                vertices / frames,
                triangles / frames
            );
        }
    }

    /// Lit, set, dangerous and dead plates are told apart by their faces: the pointer's light is green,
    /// what is set a little greener, the danger red and what would do nothing duller than any.
    #[test]
    fn a_lit_plate_is_green_a_set_one_greener_and_a_disabled_one_dull() {
        let plain = entry("A", Glyph::Info);
        let mut danger = plain.clone();
        danger.tone = Tone::Danger;
        let mut off = plain.clone();
        off.disabled = true;
        let luma = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        let worn = Skin::of(&plain, 0);
        assert!(luma(worn.face(0.5, 1.0, 0.0, false)) > luma(worn.face(0.5, 0.0, 0.0, false)) + 40.0, "a plate alight is brighter");
        let lit = worn.face(0.5, 1.0, 0.0, false);
        assert!(lit[1] > lit[0] * 1.8 && lit[1] > lit[2] * 1.8, "and it is green, not grey: {lit:?}");
        let red = Skin::of(&danger, 0).face(0.5, 0.0, 0.0, false);
        assert!(red[0] > red[1] * 1.8 && red[0] > red[2] * 1.8, "danger is red: {red:?}");
        let dull = Skin::of(&off, 0).face(0.5, 0.0, 0.0, false);
        assert!(luma(dull) < luma(worn.face(0.5, 0.0, 0.0, false)), "dead is duller than a worn plate");
        let (set, plain_face) = (worn.face(0.5, 0.0, 0.0, true), worn.face(0.5, 0.0, 0.0, false));
        assert!(set[1] - set[0] > plain_face[1] - plain_face[0] + 4.0, "what is set is greener");
        assert!(luma(worn.face(0.5, 0.0, 1.0, false)) > luma(worn.face(0.5, 0.0, -1.0, false)), "the dome's lit side is brighter");
        // A ring opened from another is a little darker than the first.
        assert!(luma(Skin::of(&plain, 2).face(0.5, 0.0, 0.0, false)) < luma(worn.face(0.5, 0.0, 0.0, false)));
    }

    /// The faces are valid colours at the ends of every range they are asked for.
    #[test]
    fn the_faces_stay_valid_colours() {
        for e in [entry("A", Glyph::Info), Entry { tone: Tone::Danger, ..entry("B", Glyph::Info) }, Entry { disabled: true, ..entry("C", Glyph::Info) }] {
            let skin = Skin::of(&e, 1);
            for v in [-1.0, 0.0, 0.5, 1.0, 3.0] {
                for hot in [0.0, 0.5, 1.0] {
                    for dome in [-1.0, 0.0, 1.0] {
                        let c = skin.face(v, hot, dome, true);
                        assert!(c.iter().all(|x| (0.0..=255.0).contains(x)), "{c:?}");
                    }
                }
            }
        }
    }

    /// A steel ring is lit where it faces the light: the outer side of its upper left, the inner
    /// side of its lower right; and dark along its edges.
    #[test]
    fn a_steel_tube_is_lit_on_the_side_that_faces_the_light() {
        let body = metal::STEEL_BODY;
        let lum = |c: Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
        let up_left = std::f32::consts::TAU * 0.875;
        assert!(lum(tube(up_left, 0.6, body)) > lum(tube(up_left, -0.6, body)));
        assert!(lum(tube(up_left + std::f32::consts::PI, -0.6, body)) > lum(tube(up_left + std::f32::consts::PI, 0.6, body)));
        assert!(lum(tube(up_left, 1.0, body)) < lum(tube(up_left, 0.0, body)), "the edge is dark");
    }

    /// A picture lies on its plate wherever that stands and however many there are, as large on one as on
    /// another, and no smaller than a build menu's in a small window; its costs stand apart along its foot.
    #[test]
    fn the_pictures_lie_on_their_plates() {
        painted(|p, _| {
            for scale in [1.0f32, 1.25, 1.5] {
                let sp = Space { centre: pos2(640.0, 360.0), scale, r0: radial::INNER * scale, r1: radial::OUTER * scale, alpha: 1.0, calm: false };
                for count in 1..=9usize {
                    let costs = [(120.0, 987.0), (1234.0, 5678.0), (9876.0, 99_400.0)];
                    let entries: Vec<Entry> = (0..count).map(|i| Entry { id: Id::Place(i), picture: Some(i), cost: Some(costs[i % 3]), ..entry("Moho Metal Extractor", Glyph::Build) }).collect();
                    let tiles = Tiles::of(p, &sp, &entries);
                    assert!(tiles.side >= 40.0 * scale && tiles.side <= Tiles::MOST * scale, "{count} at {scale}: {tiles:?}");
                    for i in 0..count {
                        let rest = plate_at(&sp, i, count);
                        let at = polar(rest.centre, (rest.a0 + rest.a1) / 2.0, tile_radius(&sp, &rest));
                        assert!(rest.holds(Rect::from_center_size(at, EVec2::splat(tiles.side)), 1.0), "plate {i} of {count} at {scale}: {} points", tiles.side);
                    }
                    let wide = |text: &str| p.layout_no_wrap(text.to_string(), strong(tiles.lettering), Color32::WHITE).size().x;
                    let widest = if count == 1 { wide("120") + wide("987") } else { wide("1234") + wide("5678") };
                    assert!(widest + 8.0 <= tiles.side, "{count} at {scale}: costs {widest} points wide on {tiles:?}");
                }
            }
        });
    }

    /// A kind of building stands on its plate as the picture of its first over its words (it has no cost of its own):
    /// the picture inside the plate, and larger than a glyph.
    #[test]
    fn a_kind_of_building_shows_its_picture() {
        let pic = UnitPic { id: egui::TextureId::User(7), portrait: false, allegiance: None };
        for scale in [1.0f32, 1.5] {
            for count in [3usize, 4, 6] {
                let sp = Space { centre: pos2(640.0, 360.0), scale, r0: radial::INNER * scale, r1: radial::OUTER * scale, alpha: 1.0, calm: false };
                let shown = |i: usize| {
                    let e = Entry { id: Id::Place(i), glyph: None, picture: Some(i), count: 11, opens: true, ..entry("Economy", Glyph::Build) };
                    let ctx = Context::default();
                    crate::theme::install_compact(&ctx);
                    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
                    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), max_texture_side: Some(8192), ..Default::default() }, |ui| {
                        wedge(ui.painter(), ui.ctx(), &sp, i, count, &e, Some(pic), Tiles::of(ui.painter(), &sp, std::slice::from_ref(&e)), &Look::REST, 1);
                    });
                    let shapes = std::mem::take(&mut out.shapes);
                    out.drop_without_applying_deltas();
                    shapes.iter().find(|s| s.shape.texture_id() == pic.id).map(|s| s.shape.visual_bounding_rect())
                };
                for i in 0..count {
                    let at = shown(i).unwrap_or_else(|| panic!("plate {i} of {count} at {scale} has no picture"));
                    assert!(at.width() > 26.0 * scale && plate_at(&sp, i, count).holds(at, 0.0), "plate {i} of {count} at {scale}: {at:?}");
                }
            }
        }
    }

    /// Whatever a ring offers says it on its own plate in every language, wherever the plate stands and
    /// however many there are, on three lines at the most: an order in capitals (the few words broken for it
    /// are listed).
    #[test]
    fn the_words_lie_on_their_plates() {
        crate::hud::languages::each("hud::radial::paint::tests::the_words_lie_on_their_plates", &crate::hud::languages::ALL, |code| {
            let words = every_word();
            painted(|p, _| {
                for scale in [1.0f32, 1.5] {
                    let sp = Space { centre: pos2(640.0, 360.0), scale, r0: radial::INNER * scale, r1: radial::OUTER * scale, alpha: 1.0, calm: false };
                    for count in [4usize, 6, 8, 9] {
                        for i in 0..count {
                            let rest = plate_at(&sp, i, count);
                            for word in &words {
                                let e = entry(word, Glyph::Move);
                                let lines = words_on(p, &sp, &rest, &e, Color32::WHITE);
                                let on = word_box(&sp, &rest, false, lines.size());
                                assert!(on.is_some() && lines.rows.len() <= 3, "{code}, plate {i} of {count} at {scale}: {:?} takes {:?}", lines.text(), lines.size());
                                // (And the arrowhead of one that opens a ring stands clear of them.)
                                let tip = polar(rest.centre, (rest.a0 + rest.a1) / 2.0 + arrow_turn(&sp, &rest, on), rest.r1 - sp.pt(4.2));
                                assert!(!on.is_some_and(|on| on.contains(tip)), "{code}, plate {i} of {count} at {scale}: the arrowhead on {:?}", lines.text());
                                if lines.text().contains("-\n") && !word.contains('-') {
                                    println!("{code}, plate {i} of {count} at {scale}: {:?}", lines.text());
                                }
                            }
                        }
                    }
                }
            });
        });
    }

    /// What the ring's plates of orders, settings and menus say, in the language in use.
    fn every_word() -> Vec<String> {
        use crate::game::CommandMode;
        use crate::orders::{CLOAK, FIRE, LOADING, MOVEMENT};
        let t = ta_ui::i18n::t;
        let modes = [CommandMode::Move, CommandMode::Fight, CommandMode::Attack, CommandMode::Patrol, CommandMode::Guard, CommandMode::Repair, CommandMode::Reclaim, CommandMode::Capture, CommandMode::Resurrect, CommandMode::Load, CommandMode::Unload, CommandMode::DGun, CommandMode::AreaMex, CommandMode::RemoteView, CommandMode::Teleport];
        let mut words: Vec<String> = modes.iter().map(|mode| t(mode.label()).to_string()).collect();
        words.extend(["Stop", "Perspective", "Upgrade", "Repeat", "FOLLOW", "MORE", "BUILD", "QUEUE", "INFO", "CANCEL", "SELF-DESTRUCT", "DUTY", "DUTIES"].map(|word| t(word).to_string()));
        words.extend(FIRE.iter().chain(&LOADING).chain(&MOVEMENT).chain(&CLOAK).map(|setting| t(setting.1).to_string()));
        words.extend(crate::hud::Purpose::ALL.iter().map(|p| t(p.short()).to_string()));
        words.extend([None].into_iter().chain(ta_ai::Duty::ALL.into_iter().map(Some)).map(|duty| t(crate::game::duty::choice_label(duty)).to_string()));
        words
    }

    /// A long word takes a smaller size before a second line, and a short one keeps its size.
    #[test]
    fn a_long_word_takes_a_smaller_size_and_then_a_second_line() {
        let mut found = Vec::new();
        painted(|p, _| {
            for room in [200.0, 80.0, 50.0] {
                found.push(worded(p, "SELF-DESTRUCT", 10.5, Color32::WHITE, &|size| size.x <= room));
            }
            found.push(worded(p, "MANEUVER", 10.5, Color32::WHITE, &|size| size.x <= 20.0));
        });
        let said = |galley: &Galley| galley.text().to_string();
        assert_eq!(found[0].rows.len(), 1);
        assert_eq!(found[1].rows.len(), 1, "smaller, on one line");
        assert!(found[1].size().x <= 80.0 && found[1].size().y < found[0].size().y + 0.1);
        assert_eq!(said(&found[2]), "SELF-\nDESTRUCT", "two lines, broken after its hyphen, where it cannot fit on one");
        assert!(found[2].size().x <= 50.0);
        assert_eq!(said(&found[3]), "MA-\nNEU-\nVER", "a word too long for its place is broken between its syllables, with hyphens");
    }
}
