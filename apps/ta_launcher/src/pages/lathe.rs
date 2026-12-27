//! What is still coming in, pictured as TA builds: from the ground up, by nanolathe. As much of its picture as
//! has come is there; the rest stands over it as the green frame it is to fill; and along the edge between the
//! two the beam goes to and fro, sparks flying where it meets the work.
//!
//! Only what is being worked on moves, never off screen nor with reduced motion; nothing of it flashes.

use std::time::Duration;

use egui::{Color32, Rect, Shape, Stroke, Ui, pos2, vec2};
use ta_ui::{metal, motion};

/// The nanolathe's light, and its sparks'.
const NANO: Color32 = Color32::from_rgb(110, 246, 96);
const SPARK: Color32 = Color32::from_rgb(222, 255, 190);

/// How long a picture shines once all of it has come (seconds).
const SHINES: f32 = 0.55;

/// Over the picture in `frame`, which is seen down to `foot` (its words begin there): built as far as `share` (0
/// to 1), the rest of it still to come. `at_work`: it comes in now; else it waits, and nothing moves.
pub(super) fn over(ui: &Ui, frame: Rect, foot: f32, share: f32, at_work: bool) {
    let share = ta_ui::progress::fraction(share);
    if share >= 1.0 || !frame.is_positive() || !ui.is_rect_visible(frame) { return; }
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(frame));
    let foot = foot.clamp(frame.min.y + 1.0, frame.max.y);
    let begun = share > 0.0 || at_work;
    let edge = foot - (foot - frame.min.y) * share;
    // What is to come: the picture just to be made out in the dark, behind the frame (a little better while
    // nothing of it is there yet to be seen).
    let rest = Rect::from_min_max(frame.min, pos2(frame.max.x, if begun { edge } else { frame.max.y }));
    painter.rect_filled(rest, 0.0, Color32::from_rgba_unmultiplied(3, 12, 8, if begun { 200 } else { 172 }));
    frame_of(&painter, rest, begun);
    if !begun { return; }

    // The edge of the work, and its light either side of it.
    painter.add(metal::vgrad(Rect::from_x_y_ranges(frame.x_range(), edge - 14.0..=edge), Color32::TRANSPARENT, NANO.gamma_multiply(0.26)));
    painter.add(metal::vgrad(Rect::from_x_y_ranges(frame.x_range(), edge..=edge + 9.0), NANO.gamma_multiply(0.22), Color32::TRANSPARENT));
    painter.hline(frame.x_range(), edge, Stroke::new(3.0, NANO.gamma_multiply(0.22)));
    painter.hline(frame.x_range(), edge, Stroke::new(1.25, NANO.gamma_multiply(0.95)));
    if !at_work || motion::still(ui.ctx()) { return; }

    // The beam, from a builder's arm past the top right corner, going to and fro along the edge. (A clock that
    // wraps slowly enough never to jump visibly.)
    let t = ui.input(|i| i.time).rem_euclid(3_600.0) as f32;
    let small = (frame.height() / 120.0).clamp(0.55, 1.4);
    let sweep = 0.5 - 0.5 * (t * std::f32::consts::TAU / 2.8).cos();
    let at = pos2(motion::lerp(frame.min.x + 6.0, frame.max.x - 6.0, sweep), edge);
    let arm = pos2(frame.max.x - frame.width() * 0.12, frame.min.y - 14.0 * small);
    let half = 10.0 * small;
    painter.add(Shape::convex_polygon(vec![arm, at + vec2(half, 0.0), at - vec2(half, 0.0)], NANO.gamma_multiply(0.10), Stroke::NONE));
    painter.line_segment([arm, at], Stroke::new(1.0, NANO.gamma_multiply(0.30)));
    for (size, light) in [(13.0, 0.07), (8.0, 0.12), (4.0, 0.30), (1.8, 0.95)] {
        painter.circle_filled(at, size * small, NANO.lerp_to_gamma(SPARK, if size < 3.0 { 0.7 } else { 0.0 }).gamma_multiply(light));
    }
    for i in 0..9u32 {
        let phase = (t / 0.7 + i as f32 / 9.0).fract();
        let across = vec2((hash(i * 7 + 3) - 0.5) * 2.0 * half, 0.0);
        painter.circle_filled(arm + (at + across - arm) * phase, 1.15 * small, NANO.gamma_multiply(0.25 + 0.75 * phase));
    }
    for i in 0..7u32 {
        let life = 0.45 + 0.3 * hash(i * 13 + 1);
        let phase = (t / life + hash(i * 5 + 9)).fract();
        let along = (hash(i * 11 + 4) - 0.5) * 46.0 * small;
        let rise = (9.0 + 13.0 * hash(i * 3 + 7)) * small;
        let place = |phase: f32| at + vec2(along * phase, -rise * 2.2 * phase + rise * 3.4 * phase * phase);
        let cool = 1.0 - phase;
        painter.line_segment([place(phase), place((phase - 0.09).max(0.0))], Stroke::new(1.2 * small, NANO.lerp_to_gamma(SPARK, cool).gamma_multiply(cool.sqrt())));
    }
    motion::next_frame(ui.ctx(), Duration::from_millis(33));
}

/// The light over a picture that came in whole `age` seconds ago, as it goes.
pub(super) fn whole(ui: &Ui, frame: Rect, age: f32) {
    if !(0.0..SHINES).contains(&age) || motion::still(ui.ctx()) || motion::reduced_flashes(ui.ctx()) || !ui.is_rect_visible(frame) { return; }
    let left = (1.0 - age / SHINES).powi(2);
    ui.painter().rect_filled(frame, 0.0, NANO.lerp_to_gamma(Color32::WHITE, 0.45).gamma_multiply(0.42 * left));
    ui.ctx().request_repaint();
}

/// The frame of what is still to come: chords and diagonals, as the nanolathe lays them out; brighter towards
/// its foot, where the work is (`begun`).
fn frame_of(painter: &egui::Painter, rest: Rect, begun: bool) {
    if rest.height() < 1.0 { return; }
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(rest));
    let cell = (rest.width() / 15.0).clamp(7.0, 22.0);
    let brace = Stroke::new(1.0, NANO.gamma_multiply(0.075));
    let mut x = rest.min.x - rest.height();
    while x < rest.max.x {
        painter.line_segment([pos2(x, rest.max.y), pos2(x + rest.height(), rest.min.y)], brace);
        painter.line_segment([pos2(x, rest.min.y), pos2(x + rest.height(), rest.max.y)], brace);
        x += cell * 2.0;
    }
    let mut up = 0.0;
    while up < rest.height() {
        let near = if begun { (1.0 - up / 70.0).max(0.0) } else { 0.0 };
        painter.hline(rest.x_range(), (rest.max.y - up).floor() + 0.5, Stroke::new(1.0, NANO.gamma_multiply(0.07 + 0.17 * near * near)));
        up += cell;
    }
}

/// A fixed fraction from `i` (the particles' places: the same in every frame).
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65_535.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture coming in moves while it is worked on, and only then: not one that waits, nor one that is all
    /// there, nor with motion reduced or out of sight. What is there of it stays clear of the frame.
    #[test]
    fn only_a_picture_being_built_moves() {
        let ctx = egui::Context::default();
        let run = |share: f32, at_work: bool, reduced: bool, away: bool| {
            motion::set_reduced(&ctx, reduced);
            let mut shapes = 0;
            let mut lowest = f32::NEG_INFINITY;
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))), time: Some(5.0), ..Default::default() }, |ui| {
                let frame = Rect::from_min_size(if away { pos2(-900.0, 0.0) } else { pos2(20.0, 20.0) }, vec2(200.0, 120.0));
                over(ui, frame, frame.max.y - 20.0, share, at_work);
            });
            for clipped in &output.shapes {
                if let Shape::Rect(rect) = &clipped.shape && rect.fill.a() > 190 { lowest = lowest.max(rect.rect.max.y); }
                shapes += 1;
            }
            let soon = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay < Duration::from_secs(1);
            output.textures_delta.clear();
            (soon, shapes, lowest)
        };
        // (egui asks for a frame of its own at first.)
        for _ in 0..3 { run(0.4, false, false, false); }
        let (moves, _, lowest) = run(0.4, true, false, false);
        assert!(moves);
        // (Seen from 20 to 120: four tenths of that are built.)
        assert!((lowest - 80.0).abs() < 0.01, "dark down to the edge, no farther: {lowest}");
        for (share, at_work, reduced, away) in [(0.4, false, false, false), (1.0, true, false, false), (0.4, true, true, false), (0.4, true, false, true), (0.0, false, false, false)] {
            assert!(!run(share, at_work, reduced, away).0, "{share} {at_work} {reduced} {away}");
        }
        assert_eq!(run(1.0, true, false, false).1, 0, "nothing over one that is all there");
        assert_eq!(run(0.4, true, false, true).1, 0, "nor over one out of sight");
    }
}
