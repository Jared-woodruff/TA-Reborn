//! The game's name: TOTAL ANNIHILATION in polished steel, as TA's logo is, and REBORN in brass under
//! it beside a short rule. The title menu has it at the window's upper left; while the game itself
//! loads it stands large in the sky over a world at war, built from its first letter to its last as
//! the loading goes ([`crate::loading::opening`]), and the menu takes it from there to its corner
//! ([`Lockup::fly`]): one name on both, never away.

use std::sync::Arc;

use egui::emath::TSTransform;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, Context, CornerRadius, Galley, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, pos2, vec2};

use crate::i18n::t;
use crate::metal;
use crate::motion::{clamp01, in_out_cubic, lerp, smooth};
use crate::theme::*;

/// The title menu's margin on the left (points).
pub const LEFT: f32 = 64.0;
/// How long the name takes from the sky to its corner (seconds).
pub const FLIGHT: f32 = 0.62;

/// The nano-lathe's green, and what it has just laid down.
const NANO: [f32; 3] = [120.0, 236.0, 98.0];
/// The first sun on polished steel.
const SUN: [f32; 3] = [255.0, 178.0, 96.0];

/// The name, laid out.
pub struct Lockup {
    name: Arc<Galley>,
    reborn: Arc<Galley>,
    /// A window under 1000 points tall has the smaller one.
    compact: bool,
    /// How many times as large as the title menu has it.
    scale: f32,
}

/// The light the name has in the sky: where the sun stands (points), and how much of it is on the
/// steel (0..1; with none it has only the sky's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub sun: Pos2,
    pub dawn: f32,
}

/// How the name stands while the game loads ([`Lockup::rise`]).
#[derive(Clone, Copy, Debug)]
pub struct Rising {
    /// How much of it is built (0..1): the name's letters one after another, then REBORN.
    pub built: f32,
    /// The clock (seconds), and whether it is held still.
    pub time: f32,
    pub still: bool,
    pub light: Light,
}

impl Lockup {
    /// The name as the title menu has it in a window of `screen` (points).
    pub fn new(ctx: &Context, screen: Rect) -> Lockup {
        Self::scaled(ctx, screen.height() < 1000.0, 1.0)
    }

    fn scaled(ctx: &Context, compact: bool, scale: f32) -> Lockup {
        let (big, small) = if compact { (60.0, 20.0) } else { (84.0, 27.0) };
        let laid = |text: &str, size: f32, spacing: f32| {
            let format = TextFormat { font_id: display(size * scale), color: Color32::WHITE, extra_letter_spacing: spacing * scale, ..Default::default() };
            let job = LayoutJob { wrap: TextWrapping::no_max_width(), ..LayoutJob::single_section(text.to_owned(), format) };
            ctx.fonts_mut(|f| f.layout_job(job))
        };
        Lockup { name: laid(t("TOTAL ANNIHILATION"), big, 0.0), reborn: laid(t("REBORN"), small, if compact { 7.0 } else { 9.0 }), compact, scale }
    }

    /// As it stands in the sky over `screen` while the game loads: large, its place with it.
    pub fn in_the_sky(ctx: &Context, screen: Rect) -> (Lockup, Pos2) {
        let compact = screen.height() < 1000.0;
        let small = Self::scaled(ctx, compact, 1.0);
        let (top, base) = metal::cap_band(&small.name);
        let scale = (screen.width() * 0.64 / small.name.size().x.max(1.0)).min(screen.height() * 0.17 / (base - top).max(1.0)).clamp(0.25, 4.0);
        let lockup = Self::scaled(ctx, compact, scale);
        let ink = lockup.ink(Pos2::ZERO);
        // (A little over a third of the way down: over the world's edge, under the sky's middle.)
        let at = pos2(screen.center().x - ink.center().x, screen.min.y + screen.height() * 0.315 - ink.center().y);
        (lockup, at)
    }

    /// Where the title menu has it: the capitals a margin under the window's top.
    pub fn corner(&self, screen: Rect) -> Pos2 {
        pos2(screen.min.x + LEFT, (screen.min.y + if self.compact { 39.0 } else { 57.0 } - metal::cap_band(&self.name).0).round())
    }

    /// The name's own letters.
    pub fn name(&self) -> &Arc<Galley> {
        &self.name
    }

    /// REBORN's place and its rule's, the name at `at`: a gap under the name's capitals.
    fn under(&self, at: Pos2) -> (Pos2, Rect) {
        let s = self.scale;
        let foot = metal::cap_band(&self.name).1;
        let y = at.y + foot + if self.compact { 28.0 } else { 38.0 } * s - metal::cap_band(&self.reborn).0;
        let y = if s == 1.0 { y.round() } else { y };
        let mut rule = Rect::from_min_size(pos2(at.x + 3.0 * s, y + self.reborn.size().y / 2.0 - 2.0 * s), vec2(44.0, 4.0) * s);
        if s == 1.0 {
            rule = rule.translate(vec2(0.0, rule.min.y.round() - rule.min.y));
        }
        (pos2(at.x + 60.0 * s, y), rule)
    }

    /// Where it all ends: REBORN's foot, the name at `at`.
    pub fn foot(&self, at: Pos2) -> f32 {
        self.under(at).0.y + self.reborn.size().y
    }

    /// Where an emblem would be whose top is the last letter's, tipped over its corner: for the season's
    /// hat ([`crate::seasonal::logo`]).
    pub(crate) fn hat(&self, at: Pos2) -> Rect {
        let (top, base) = metal::cap_band(&self.name);
        let size = (base - top) * 1.02;
        Rect::from_min_size(pos2(at.x + self.name.mesh_bounds.max.x - size * 0.62, at.y + top - size * 0.27), vec2(size, size))
    }

    /// How far it reaches to the right of its place, its shadow with it and in season its hat (which
    /// stands out from its own square by a fifth of it at most).
    pub fn reach(&self, ctx: &Context) -> f32 {
        let hat = self.hat(Pos2::ZERO);
        (self.name.size().x + 3.0).max(if crate::seasonal::celebrating(ctx) { hat.max.x + hat.width() * 0.21 } else { 0.0 })
    }

    /// The capitals of the name and REBORN under them, from edge to edge.
    fn ink(&self, at: Pos2) -> Rect {
        let (top, _) = metal::cap_band(&self.name);
        let (reborn, _) = self.under(at);
        let (_, foot) = metal::cap_band(&self.reborn);
        Rect::from_min_max(pos2(at.x + self.name.mesh_bounds.min.x, at.y + top), pos2(at.x + self.name.mesh_bounds.max.x, reborn.y + foot))
    }

    /// The name with its place at `at` ([`Self::corner`]): steel, and brass under it, in season the
    /// season's hat on its last letter.
    pub fn paint(&self, painter: &Painter, at: Pos2) {
        self.steel(painter, at, None);
        self.paint_reborn(painter, at);
        crate::seasonal::logo(painter, self.hat(at));
    }

    /// The name's letters in polished steel. `sky`: the light they stand in up there, and how much of
    /// the night is round them (0..1; none in the menu).
    fn steel(&self, painter: &Painter, at: Pos2, sky: Option<(Light, f32)>) {
        let s = self.scale;
        let letters = |painter: &Painter, offset: egui::Vec2, colour: Color32| {
            painter.galley_with_override_text_color(at + offset, self.name.clone(), colour);
        };
        for (dx, dy, a) in [(0.0, 5.0, 90), (3.0, 9.0, 45)] {
            letters(painter, vec2(dx, dy) * s, Color32::from_black_alpha(a));
        }
        metal::chrome(painter, at, self.name.clone());
        let Some((light, night)) = sky.filter(|&(_, night)| night > 0.0) else { return };
        let (top, base) = metal::cap_band(&self.name);
        let caps = Rect::from_min_max(pos2(at.x + self.name.mesh_bounds.min.x, at.y + top), pos2(at.x + self.name.mesh_bounds.max.x, at.y + base));
        let whole = painter.clip_rect();
        // Before the sun is up the steel has only the sky's light, the air's blue on its foot.
        letters(painter, egui::Vec2::ZERO, Color32::from_rgba_unmultiplied(4, 8, 20, (168.0 * night * (1.0 - 0.94 * light.dawn)) as u8));
        const ROWS: usize = 7;
        for k in 0..ROWS {
            let (a, b) = (k as f32 / ROWS as f32, (k + 1) as f32 / ROWS as f32);
            let row = Rect::from_x_y_ranges(whole.x_range(), lerp(caps.min.y, caps.max.y, a)..=if k + 1 == ROWS { caps.max.y + 6.0 * s } else { lerp(caps.min.y, caps.max.y, b) });
            letters(&painter.with_clip_rect(row), egui::Vec2::ZERO, additive([70.0, 132.0, 220.0], ((a + b) * 0.5).powi(3) * 0.52 * night * (1.0 - 0.7 * light.dawn)));
        }
        // The sun's own on it, strongest where it stands.
        if light.dawn > 0.0 {
            let reach = caps.width() * 0.34;
            strips(painter, Rect::from_x_y_ranges(caps.x_range(), whole.y_range()), 28, |p, u| {
                let off = (lerp(caps.min.x, caps.max.x, u * 0.5 + 0.5) - light.sun.x) / reach;
                letters(p, egui::Vec2::ZERO, additive(SUN, light.dawn * night * (0.10 + 0.46 * (-off * off).exp())));
            });
        }
    }

    /// REBORN and its rule on a soft dark halo of their own shapes: brass reads over a lava world's
    /// bright melt as over the night, with no pool's edge to show on bright fog.
    fn paint_reborn(&self, painter: &Painter, at: Pos2) {
        let (reborn, rule) = self.under(at);
        let reborn = if self.scale == 1.0 { reborn.round() } else { reborn };
        let radius = if self.compact { 6.0 } else { 8.0 } * self.scale;
        metal::halo(painter, radius, 2.2, |d, c| Shape::galley_with_override_text_color(reborn + d, self.reborn.clone(), c));
        metal::halo(painter, radius, 2.2, |d, c| Shape::rect_filled(rule.expand(1.0).translate(d), CornerRadius::same(1), c));
        painter.rect_filled(rule.expand(1.0), CornerRadius::same(1), metal::STEEL_EDGE);
        painter.add(metal::vgrad(rule, AMBER_BRIGHT, AMBER_DIM));
        metal::embossed(painter, reborn, self.reborn.clone(), AMBER);
    }

    /// The name as the loading has built it so far: what is still to come drawn in the nano-lathe's
    /// green, the front running through it from letter to letter, and steel behind it, hot at first,
    /// lit by what there is of the sun. REBORN's brass comes last.
    pub fn rise(&self, painter: &Painter, at: Pos2, r: &Rising) {
        let s = self.scale;
        let (top, base) = metal::cap_band(&self.name);
        let caps = Rect::from_min_max(pos2(at.x + self.name.mesh_bounds.min.x, at.y + top), pos2(at.x + self.name.mesh_bounds.max.x, at.y + base));
        let (name, brass) = if r.still { (1.0, 1.0) } else { (clamp01(r.built / BRASS), smooth((r.built - BRASS) / (1.0 - BRASS))) };
        let front = lerp(caps.min.x - 4.0 * s, caps.max.x + 4.0 * s, name);
        let whole = painter.clip_rect();
        let left = painter.with_clip_rect(Rect::from_min_max(whole.min, pos2(front, whole.max.y)));
        let right = painter.with_clip_rect(Rect::from_min_max(pos2(front, whole.min.y), whole.max));
        let letters = |painter: &Painter, offset: egui::Vec2, colour: Color32| {
            painter.galley_with_override_text_color(at + offset, self.name.clone(), colour);
        };

        if name < 1.0 {
            // Still to come: the letters' rims, a pulse of light going along them.
            let rim = (1.1 * s).clamp(0.8, 2.2);
            let green = |k: f32| Color32::from_rgba_unmultiplied(NANO[0] as u8, NANO[1] as u8, NANO[2] as u8, (255.0 * k) as u8);
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)] {
                letters(&right, vec2(dx, dy) * rim, green(0.11));
            }
            letters(&right, egui::Vec2::ZERO, Color32::from_rgba_unmultiplied(5, 13, 9, 222));
            letters(&right, egui::Vec2::ZERO, green(0.055));
            let run = front + (r.time * 0.62).fract() * (caps.max.x - front + 160.0 * s) - 80.0 * s;
            strips(&right, Rect::from_x_y_ranges(run - 80.0 * s..=run + 80.0 * s, whole.y_range()), 12, |p, u| {
                let k = (1.0 - u * u).powi(2) * 0.16;
                letters(p, egui::Vec2::ZERO, additive(NANO, k));
            });
        }
        if name > 0.0 {
            self.steel(&left, at, Some((r.light, 1.0)));
        }
        if name > 0.0 && name < 1.0 {
            // Hot from the lathe, and cooling behind the front.
            let long = 150.0 * s;
            strips(&left, Rect::from_x_y_ranges(front - long..=front, whole.y_range()), 14, |p, u| {
                let k = (u * 0.5 + 0.5).powi(3);
                letters(p, egui::Vec2::ZERO, additive([lerp(NANO[0], 226.0, k), 255.0, lerp(NANO[2], 214.0, k)], k * 0.82));
            });
            lathe(painter, front, caps, s, if r.still { 0.0 } else { r.time });
        }
        if brass > 0.0 {
            let mut coming = painter.clone();
            coming.multiply_opacity(brass);
            self.paint_reborn(&coming, at);
            // (Out of the mould: bright, and then brass.)
            let hot = brass * (1.0 - smooth((r.built - 0.985) / 0.015));
            let (reborn, rule) = self.under(at);
            painter.galley_with_override_text_color(reborn, self.reborn.clone(), additive([255.0, 214.0, 140.0], hot * 0.7));
            painter.rect_filled(rule, CornerRadius::same(1), additive([255.0, 214.0, 140.0], hot * 0.7));
        }
    }

    /// The name on its way from the sky to its corner in the title menu, `since` seconds after the
    /// loading ended, `ctx`'s window being `screen`: on a layer of its own over the menu, going out of
    /// the `light` it had up there. False once it is there (the menu has it then, [`Self::paint`]).
    pub fn fly(ctx: &Context, screen: Rect, since: f32, light: Light, opacity: f32) -> bool {
        let layer = LayerId::new(Order::Middle, Id::new("ta_ui::lockup"));
        let come = in_out_cubic(clamp01(since / FLIGHT));
        if since >= FLIGHT {
            ctx.set_transform_layer(layer, TSTransform::IDENTITY);
            return false;
        }
        let (big, from) = Self::in_the_sky(ctx, screen);
        let to = Self::new(ctx, screen).corner(screen);
        let scale = lerp(1.0, 1.0 / big.scale, come);
        let place = from.lerp(to, come);
        ctx.set_transform_layer(layer, TSTransform::new(place - from * scale, scale));
        let mut painter = ctx.layer_painter(layer).with_clip_rect(Rect::EVERYTHING);
        painter.multiply_opacity(opacity);
        big.steel(&painter, from, Some((light, 1.0 - come)));
        big.paint_reborn(&painter, from);
        crate::seasonal::logo(&painter, big.hat(from));
        true
    }
}

/// How much of the building is the name's, REBORN's the rest.
const BRASS: f32 = 0.90;

/// Light of `colour`, `k` strong, added to what is there.
fn additive(colour: [f32; 3], k: f32) -> Color32 {
    let c = |v: f32| (v * k).clamp(0.0, 255.0).round() as u8;
    Color32::from_rgb_additive(c(colour[0]), c(colour[1]), c(colour[2]))
}

/// `area` painted in `n` upright strips, each with where its middle is across it (-1..1).
fn strips(painter: &Painter, area: Rect, n: usize, paint: impl Fn(&Painter, f32)) {
    let whole = painter.clip_rect();
    for k in 0..n {
        let strip = Rect::from_x_y_ranges(egui::lerp(area.x_range(), k as f32 / n as f32)..=egui::lerp(area.x_range(), (k + 1) as f32 / n as f32), area.y_range());
        if strip.intersect(whole).is_positive() {
            paint(&painter.with_clip_rect(strip), (k as f32 + 0.5) / n as f32 * 2.0 - 1.0);
        }
    }
}

/// The front at `x` through the capitals `caps`: a line of white heat in the lathe's green, and what it
/// throws off.
fn lathe(painter: &Painter, x: f32, caps: Rect, s: f32, time: f32) {
    let (top, base) = (caps.min.y - 13.0 * s, caps.max.y + 13.0 * s);
    glow(painter, Rect::from_min_max(pos2(x - 54.0 * s, top - 26.0 * s), pos2(x + 54.0 * s, base + 26.0 * s)), additive(NANO, 0.26));
    glow(painter, Rect::from_min_max(pos2(x - 13.0 * s, top), pos2(x + 13.0 * s, base)), additive(NANO, 0.62));
    glow(painter, Rect::from_min_max(pos2(x - 2.6 * s, top), pos2(x + 2.6 * s, base)), additive([226.0, 255.0, 216.0], 1.0));
    for k in 0..34u32 {
        let own = |n: u32| crate::loading::hash(k * 8 + n);
        let turn = time * (1.3 + 1.1 * own(0)) + own(1);
        let (life, round) = (turn.fract(), turn.floor() as u32);
        let own = |n: u32| crate::loading::hash((k + round * 34) * 8 + n);
        let from = pos2(x, lerp(caps.min.y, caps.max.y, own(2)));
        // (Thrown ahead and up, for the most part, and falling.)
        let (dx, dy) = ((own(3) - 0.30) * 118.0 * s, (own(4) - 0.72) * 96.0 * s);
        let to = from + vec2(dx * life, dy * life + 58.0 * s * life * life);
        let fade = (1.0 - life).powi(2);
        let tail = vec2(dx, dy + 116.0 * s * life) * 0.035;
        painter.line_segment([to - tail, to], egui::Stroke::new((1.5 * s).max(1.0), additive([206.0, 255.0, 178.0], 0.9 * fade)));
        painter.circle_filled(to, (1.0 * s).max(0.7), additive([236.0, 255.0, 226.0], fade));
    }
}

/// A soft light over `rect`: full in its middle, nothing at its edges.
fn glow(painter: &Painter, rect: Rect, colour: Color32) {
    const N: u32 = 8;
    let mut mesh = Mesh::default();
    let part = |u: f32| (1.0 - (u * 2.0 - 1.0) * (u * 2.0 - 1.0)).powi(2);
    for y in 0..=N {
        for x in 0..=N {
            let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
            // (Up and down it holds its strength longer than across.)
            let k = part(u) * part(v).powf(0.4);
            mesh.colored_vertex(rect.lerp_inside(vec2(u, v)), Color32::from_rgb_additive((colour.r() as f32 * k) as u8, (colour.g() as f32 * k) as u8, (colour.b() as f32 * k) as u8));
            if x > 0 && y > 0 {
                let i = y * (N + 1) + x;
                mesh.add_triangle(i, i - 1, i - N - 1);
                mesh.add_triangle(i - 1, i - N - 2, i - N - 1);
            }
        }
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(size: egui::Vec2, scale: f32, mut show: impl FnMut(&Context, Rect)) -> egui::FullOutput {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        ctx.options_mut(|o| o.zoom_factor = scale);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(0.0), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let screen = ui.ctx().viewport_rect();
            show(ui.ctx(), screen);
        });
        out.textures_delta.clear();
        out
    }

    /// In the sky the name fits every window with a margin either side and stands over the world's edge
    /// (three fifths of the way down), larger than in the menu wherever there is room.
    #[test]
    fn in_the_sky_the_name_fits() {
        for size in [vec2(640.0, 480.0), vec2(940.0, 600.0), vec2(1280.0, 720.0), vec2(1600.0, 900.0), vec2(1920.0, 1080.0), vec2(3440.0, 1440.0), vec2(1080.0, 1920.0)] {
            run(size, 1.0, |ctx, screen| {
                let (lockup, at) = Lockup::in_the_sky(ctx, screen);
                let ink = lockup.ink(at);
                assert!(screen.shrink2(vec2(screen.width() * 0.1, screen.height() * 0.08)).contains_rect(ink), "{ink:?} in {size:?}");
                assert!(ink.max.y < screen.min.y + screen.height() * 0.5, "over the limb: {ink:?} in {size:?}");
                assert!((ink.center().x - screen.center().x).abs() < 1.0);
                let menu = Lockup::new(ctx, screen);
                if size.x >= 1280.0 {
                    assert!(ink.width() > menu.ink(Pos2::ZERO).width() * 1.2, "{size:?}");
                }
            });
        }
    }

    /// The flight begins where the loading screen had the name and ends where the menu has it.
    #[test]
    fn it_flies_from_the_sky_to_the_corner() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let layer = LayerId::new(Order::Middle, Id::new("ta_ui::lockup"));
        let (mut first, mut last) = (None, None);
        for (k, since) in [0.0, FLIGHT * 0.5, FLIGHT * 0.99, FLIGHT].into_iter().enumerate() {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))), time: Some(k as f64), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                let (ctx, screen) = (ui.ctx(), ui.ctx().viewport_rect());
                let light = Light { sun: screen.center(), dawn: 1.0 };
                assert_eq!(Lockup::fly(ctx, screen, since, light, 1.0), since < FLIGHT);
                let (big, from) = Lockup::in_the_sky(ctx, screen);
                let to = Lockup::new(ctx, screen).corner(screen);
                let t = ctx.layer_transform_to_global(layer);
                if k == 0 {
                    first = Some((t.unwrap_or(TSTransform::IDENTITY) * from, from));
                }
                if k == 2 {
                    last = Some((t.unwrap() * from, to, t.unwrap().scaling * big.scale));
                }
                if k == 3 {
                    assert!(t.is_none(), "the layer is left as it was");
                }
            });
            out.textures_delta.clear();
        }
        let (at, from) = first.unwrap();
        assert!((at - from).length() < 0.01);
        let (at, to, scale) = last.unwrap();
        assert!((at - to).length() < 0.5 && (scale - 1.0).abs() < 0.01, "{at:?} for {to:?}, {scale}");
    }

    /// In season the name keeps its hat on: in the sky, on its way and in the menu, where what stands
    /// beside the name is told how far the hat reaches. Out of season there is none.
    #[test]
    fn the_name_keeps_its_hat_on() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let hats = |season: bool, since: f32, k: f64| {
            let settings = ta_config::Launcher { seasonal_effects: season, seasonal_theme: ta_config::SeasonalTheme::Christmas, ..Default::default() };
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), time: Some(k), ..Default::default() };
            let mut reach = 0.0;
            let mut out = ctx.run_ui(input, |ui| {
                let (ctx, screen) = (ui.ctx(), ui.ctx().viewport_rect());
                crate::seasonal::begin(ctx, &settings, false);
                let lockup = Lockup::new(ctx, screen);
                reach = lockup.corner(screen).x + lockup.reach(ctx);
                if !Lockup::fly(ctx, screen, since, Light { sun: screen.center(), dawn: 1.0 }, 1.0) {
                    lockup.paint(&ctx.layer_painter(LayerId::background()), lockup.corner(screen));
                }
            });
            out.textures_delta.clear();
            let red = out.shapes.iter().filter(|s| matches!(&s.shape, Shape::Path(p) if p.fill == Color32::from_rgb(198, 43, 52))).count();
            let white: Vec<Rect> = out.shapes.iter().filter_map(|s| if let Shape::Circle(c) = &s.shape { Some(c.visual_bounding_rect()) } else { None }).collect();
            (red, white.iter().fold(Rect::NOTHING, |all, r| all.union(*r)), reach)
        };
        for (k, since) in [0.0, FLIGHT * 0.5, FLIGHT].into_iter().enumerate() {
            assert_eq!(hats(true, since, k as f64).0, 1, "at {since}");
            assert_eq!(hats(false, since, k as f64 + 0.5).0, 0, "at {since}");
        }
        let (_, brim, reach) = hats(true, FLIGHT, 3.0);
        assert!(brim.max.x <= reach && brim.min.y > 4.0, "{brim:?}, {reach}");
        assert!(reach > hats(false, FLIGHT, 3.5).2);
    }

    /// Building it, nothing is drawn beyond the front but the green, nothing behind it but steel; and
    /// built, or held still, there is no green left.
    #[test]
    fn it_is_built_from_its_first_letter_to_its_last() {
        let green = |built: f32, still: bool| {
            let out = run(vec2(1600.0, 900.0), 1.0, |ctx, screen| {
                let (lockup, at) = Lockup::in_the_sky(ctx, screen);
                let painter = ctx.layer_painter(LayerId::background());
                lockup.rise(&painter, at, &Rising { built, time: 0.4, still, light: Light { sun: screen.center(), dawn: 0.5 } });
            });
            let mut green = Rect::NOTHING;
            let mut steel = Rect::NOTHING;
            for clipped in &out.shapes {
                if let Shape::Text(text) = &clipped.shape
                    && let Some(c) = text.override_text_color
                    && text.galley.text() == "TOTAL ANNIHILATION"
                {
                    if c.a() == 255 && c.r() == c.g() {
                        steel = steel.union(clipped.clip_rect);
                    } else if c.a() > 0 && c.g() > c.r() && c.g() > c.b() {
                        green = green.union(clipped.clip_rect);
                    }
                }
            }
            (green, steel)
        };
        let (todo, done) = green(0.45, false);
        assert!(todo.is_positive() && done.is_positive() && done.max.x <= todo.min.x + 0.01, "{done:?} then {todo:?}");
        assert!((done.max.x - 800.0).abs() < 40.0, "half way: {done:?}");
        assert!(!green(1.0, false).0.is_positive() && !green(0.2, true).0.is_positive());
        assert!(!green(0.0, false).1.is_positive());
    }
}
