//! How far work has come: a row of lights in a small steel frame, coming on one after another from the left, the next
//! of them breathing while it is worked towards and a brighter one running along those that are on. Work of unknown
//! length is a few lights going to and fro, nothing pretending to be done.
//!
//! Only active work moves, and not when it is complete, off screen or under reduced motion; career and history meters
//! stay quiet and keep their exact values. Nothing flashes.
use std::f32::consts::TAU;
use std::time::Duration;

use egui::{Color32, Painter, Rect, Ui};

use crate::motion;
use crate::steel::{self, Lamp, Works};
use crate::theme::LINE_HI;

pub fn fraction(value: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

/// Paint inside an existing allocation. `None` is ongoing work of unknown length;
/// it never pretends that a particular percentage has completed.
pub fn paint(ui: &Ui, rect: Rect, value: Option<f32>, active: bool) {
    if !rect.is_finite() || !rect.is_positive() || !ui.is_rect_visible(rect) {
        return;
    }
    paint_at(ui.painter(), rect, value, active, ui.input(|i| i.time));
}

/// The dark the lights stand in.
const SLOT: Color32 = Color32::from_rgb(4, 7, 3);
/// A rail at least this high has a steel frame round it; one of this a thin edge.
const FRAMED: f32 = 13.0;
const EDGED: f32 = 7.0;

/// Where the lights of a rail over `rect` are.
fn lights_of(rect: Rect) -> Rect {
    let high = rect.height();
    rect.shrink(if high >= FRAMED { 4.5 } else if high >= EDGED { 2.0 } else { 0.0 })
}

/// A rail's lights over `rect`: as many as `value` says, the next of them half lit while the work is `active`, and all of
/// them alive while it is `moving` (at `time`, in seconds).
pub(crate) fn lit(works: &mut Works, rect: Rect, value: Option<f32>, active: bool, moving: bool, time: f64) {
    // (A clock that wraps slowly enough never to jump visibly.)
    let t = if moving && time.is_finite() { time.rem_euclid(3_600.0) as f32 } else { 0.0 };
    match value {
        Some(done) => {
            let breath = if moving { 0.5 + 0.5 * (t * TAU / 1.3).sin() } else { 0.5 };
            works.lights_by(rect, |k, count| {
                let (k, reached) = (k as f32, done * count as f32);
                let on = (reached - k).clamp(0.0, 1.0);
                if !active || done >= 1.0 {
                    (Lamp::Green, on, 0.0)
                } else if on < 1.0 {
                    // The one being worked towards, brighter the nearer it is; those after it are dark.
                    (Lamp::Green, if k <= reached { on.max(0.14 + 0.24 * breath) } else { 0.0 }, 0.0)
                } else if moving {
                    // A light running along those there are.
                    let run = (t / 1.8).fract() * (reached + 8.0) - 4.0;
                    (Lamp::Green, 1.0, 0.55 * (1.0 - (k - run).abs() / 3.0).max(0.0))
                } else {
                    (Lamp::Green, 1.0, 0.0)
                }
            });
        }
        None => {
            // To and fro, slower at either end (in the middle, when nothing moves).
            let at = if moving { 0.5 - 0.5 * (t * TAU / 2.8).cos() } else { 0.5 };
            works.lights_by(rect, |k, count| {
                let wide = (count as f32 * 0.14).clamp(1.5, 7.0);
                let near = (1.0 - (k as f32 - at * (count - 1) as f32).abs() / wide).clamp(0.0, 1.0);
                (Lamp::Green, near.sqrt(), 0.4 * near * near)
            });
        }
    }
}

/// The same rail for full-window loading screens, on their own animation clock.
pub fn paint_at(painter: &Painter, rect: Rect, value: Option<f32>, active: bool, time: f64) {
    if !rect.is_finite() || !rect.is_positive() || !painter.clip_rect().intersects(rect) {
        return;
    }
    let ctx = painter.ctx();
    let value = value.map(fraction);
    let moving = active && value.is_none_or(|f| f < 1.0) && !motion::still(ctx);
    let framed = rect.height() >= FRAMED && rect.width() >= 24.0;
    let mut works = Works::new(ctx, 0.62);
    works.of(rect).fill(if framed { rect.shrink(2.0) } else { rect }, SLOT);
    lit(&mut works, lights_of(rect), value, active, moving, time);
    if framed {
        works.slim(rect);
    } else if rect.height() >= EDGED {
        works.border(rect, rect.shrink(1.0), LINE_HI, LINE_HI);
    }
    painter.add(works.done());
    if moving {
        motion::next_frame(ctx, Duration::from_millis(33));
    }
}

/// How a [`great`] bar's lights burn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Burn {
    /// For work under way: all of them alive.
    Working,
    /// Quietly, with nothing under way to tell of.
    Calm,
}

/// The great bar of lights, for all that a window is at: the lights of [`paint`] between a button's bolted ends.
pub fn great(painter: &Painter, rect: Rect, value: Option<f32>, burn: Burn) {
    great_at(painter, rect, value, burn, painter.ctx().input(|i| i.time));
}

/// The same bar for full-window loading screens, on their own animation clock.
pub fn great_at(painter: &Painter, rect: Rect, value: Option<f32>, burn: Burn, time: f64) {
    if !rect.is_finite() || !rect.is_positive() || !painter.clip_rect().intersects(rect) { return; }
    let ctx = painter.ctx();
    let value = value.map(fraction);
    let moving = burn == Burn::Working && value.is_none_or(|f| f < 1.0) && !motion::still(ctx);
    let weight = steel::button_weight(rect.height());
    let mut works = Works::new(ctx, weight);
    let glass = works.of(rect).glass_of(rect);
    works.glass(glass, SLOT);
    let lights = Rect::from_center_size(glass.center(), egui::vec2(glass.width() - 14.0 * weight, (rect.height() * 0.375).round()));
    match burn {
        Burn::Working => lit(&mut works, lights, value, true, moving, time),
        Burn::Calm => works.lights_by(lights, |_, _| (Lamp::Green, 0.42, 0.0)),
    }
    works.button(rect);
    painter.add(works.done());
    if moving { motion::next_frame(ctx, Duration::from_millis(33)); }
}

#[cfg(test)]
mod tests {
    use egui::{Shape, pos2, vec2};

    use super::*;

    #[test]
    fn construction_animation_stops_when_complete_reduced_hidden_or_inactive() {
        let ctx = egui::Context::default();
        let run = |value, active, reduced, visible, time| {
            motion::set_reduced(&ctx, reduced);
            let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
                let rect = if visible { Rect::from_min_size(pos2(12.0, 12.0), vec2(220.0, 18.0)) } else { Rect::from_min_size(pos2(-500.0, -500.0), vec2(220.0, 18.0)) };
                paint(ui, rect, value, active);
            });
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        for i in 0..5 {
            run(Some(1.0), false, false, true, i as f64);
        }
        assert!(run(Some(0.5), true, false, true, 5.0) <= Duration::from_millis(34));
        assert!(run(None, true, false, true, 6.0) <= Duration::from_millis(34));
        for (value, active, reduced, visible) in [(Some(1.0), true, false, true), (Some(0.5), false, false, true), (None, true, true, true), (None, true, false, false)] {
            assert!(run(value, active, reduced, visible, 7.0) > Duration::from_secs(1));
        }
    }

    #[test]
    fn malformed_fractions_and_tiny_meters_are_bounded() {
        assert_eq!([fraction(f32::NAN), fraction(f32::INFINITY), fraction(-0.5), fraction(1.5)], [0.0, 0.0, 0.0, 1.0]);
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| {
            for width in [0.0, 1.0, 8.0, 40.0, 600.0] {
                for height in [2.0, 5.0, 9.0, 22.0] {
                    for value in [Some(f32::NAN), Some(0.0), Some(0.5), Some(1.0), None] {
                        paint(ui, Rect::from_min_size(pos2(8.0, 8.0), vec2(width, height)), value, true);
                    }
                }
            }
        })
        .drop_without_applying_deltas();
    }

    /// Lights are on for as much of the rail as is done, to a light's width; the one being worked towards shows only while
    /// the work goes on.
    #[test]
    fn as_many_lights_are_on_as_is_done() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        motion::set_reduced(&ctx, true);
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 20.0));
        let inner = lights_of(rect);
        let lit_to = |done: f32, active: bool, least: u8| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(300.0, 60.0))), ..Default::default() }, |ui| paint(ui, rect, Some(done), active));
            out.textures_delta.clear();
            let meshes = out.shapes.iter().filter_map(|c| match &c.shape { Shape::Mesh(mesh) => Some(mesh), _ => None });
            let bright = |v: &&egui::epaint::Vertex| v.color.g() >= least && v.color.g() > v.color.r() && v.color.a() == 255;
            meshes.flat_map(|mesh| mesh.vertices.iter().filter(bright)).map(|v| v.pos.x).fold(inner.min.x, f32::max)
        };
        for done in [0.0, 0.25, 0.5, 0.8, 1.0] {
            let wanted = inner.min.x + inner.width() * done;
            assert!((lit_to(done, false, 60) - wanted).abs() <= 8.0, "{done}: to {}, not {wanted}", lit_to(done, false, 60));
        }
        assert!(lit_to(0.5, true, 60) > lit_to(0.5, false, 60) + 4.0, "the next one, while it is worked towards");
        assert_eq!(lit_to(1.0, true, 60), lit_to(1.0, false, 60));
    }
}
