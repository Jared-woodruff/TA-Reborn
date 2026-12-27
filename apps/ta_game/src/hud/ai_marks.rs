//! What `TA_AI_DEBUG=1` shows of the computer players made as mods (docs/MODDING.md, "Computer
//! players of a mod's own"), for their makers: the marks each drew on its last think (the
//! contract's `debug`: dots, lines and circles laid on the ground, words), over the battlefield
//! and the minimap, and in the view's corner how each is doing: its last think's share of its
//! allowances of fuel and of the game's work, its memory, its marks, or why it stopped. Developer
//! figures, in English as the developer panel's are. Which computer players: [`Game::debugged`].

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, vec2};
use glam::Vec3;
use ta_ai_api::{Mark, MarkShape};
use ta_sim::FxVec3;

use super::ground_line::{self, Lens};
use crate::game::Game;

/// How far over the ground marks are laid (pixels).
const LIFT: f32 = 2.0;

fn colour(mark: &Mark) -> Color32 {
    let c = mark.colour;
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn shadow() -> Color32 {
    Color32::from_black_alpha(150)
}

/// A mark's place, on the ground where it is lower.
fn place(at: FxVec3, ground: &dyn Fn(f32, f32) -> f32) -> Vec3 {
    let (x, z) = (at.x.to_f32(), at.z.to_f32());
    Vec3::new(x, at.y.to_f32().max(ground(x, z) + LIFT), z)
}

/// The marks over the battlefield.
pub(super) fn draw(painter: &Painter, game: &Game, lens: &Lens, ground: &dyn Fn(f32, f32) -> f32) {
    for computer in game.debugged() {
        for mark in computer.marks() {
            let colour = colour(mark);
            match &mark.shape {
                MarkShape::Point(at) => {
                    if let Some(p) = lens.project(place(*at, ground)) {
                        painter.circle_filled(p, 4.5, shadow());
                        painter.circle_filled(p, 3.0, colour);
                    }
                }
                MarkShape::Line(from, to) => {
                    let runs = ground_line::segment(lens, ground, place(*from, ground), place(*to, ground), LIFT);
                    ground_line::stroke(painter, &runs, Stroke::new(3.5, shadow()));
                    ground_line::stroke(painter, &runs, Stroke::new(1.5, colour));
                }
                MarkShape::Circle(at, radius) => {
                    let runs = ground_line::circle(lens, ground, place(*at, ground), radius.to_f32().max(0.0), LIFT);
                    ground_line::stroke(painter, &runs, Stroke::new(3.5, shadow()));
                    ground_line::stroke(painter, &runs, Stroke::new(1.5, colour));
                }
                MarkShape::Label(at, words) => {
                    if let Some(p) = lens.project(place(*at, ground)) {
                        let font = FontId::proportional(13.0);
                        painter.text(p + vec2(1.0, 1.0), Align2::CENTER_BOTTOM, words, font.clone(), Color32::BLACK);
                        painter.text(p, Align2::CENTER_BOTTOM, words, font, colour);
                    }
                }
            }
        }
    }
}

/// The marks on the minimap (`to_screen` its place for a place on the battlefield, `unit` the
/// points a pixel of the battlefield is across): words left out.
pub(crate) fn draw_on_minimap(painter: &Painter, game: &Game, to_screen: &dyn Fn(f32, f32) -> Pos2, unit: f32) {
    for computer in game.debugged() {
        for mark in computer.marks() {
            let colour = colour(mark);
            match &mark.shape {
                MarkShape::Point(at) => {
                    let s = to_screen(at.x.to_f32(), at.z.to_f32());
                    painter.circle_filled(s, 2.5, shadow());
                    painter.circle_filled(s, 1.6, colour);
                }
                MarkShape::Line(from, to) => {
                    let line = [to_screen(from.x.to_f32(), from.z.to_f32()), to_screen(to.x.to_f32(), to.z.to_f32())];
                    painter.line_segment(line, Stroke::new(2.6, shadow()));
                    painter.line_segment(line, Stroke::new(1.2, colour));
                }
                MarkShape::Circle(at, radius) => {
                    let (s, r) = (to_screen(at.x.to_f32(), at.z.to_f32()), (radius.to_f32() * unit).max(1.0));
                    painter.circle_stroke(s, r, Stroke::new(2.6, shadow()));
                    painter.circle_stroke(s, r, Stroke::new(1.2, colour));
                }
                MarkShape::Label(..) => {}
            }
        }
    }
}

/// The share of an allowance used, in per cent: to a tenth from 1%, to a thousandth below it (a
/// light computer player's think uses a few hundredths of one), rounded down.
fn share(left: u64, all: u64) -> String {
    let thousandths = if all == 0 { 0 } else { u128::from(all.saturating_sub(left)) * 100_000 / u128::from(all) };
    if thousandths >= 1000 { format!("{}.{}", thousandths / 1000, thousandths % 1000 / 100) } else { format!("0.{thousandths:03}") }
}

/// How each is doing, a line a computer player, in the view's top left corner (`free`: the part of
/// the view the panels leave free).
pub(super) fn figures(painter: &Painter, game: &Game, free: Rect) {
    // (Two lines each: who, in their colour, and how it is doing: narrow enough to stay clear of
    // the alerts across the top.)
    let mut lines: Vec<(String, Color32)> = Vec::new();
    for (c, ai) in game.debugged().filter_map(|c| c.module_ai().map(|ai| (c, ai))) {
        let player = ai.player();
        let colour = game.sim.players.get(player as usize).map_or(Color32::WHITE, |p| crate::palette::team_color(p.color));
        lines.push((format!("P{} {}", player + 1, game.player_label(player)), colour.lerp_to_gamma(Color32::WHITE, 0.38)));
        lines.push(match ai.failure() {
            Some(f) => (format!("  stopped: {f}; TA Reborn's own plays on"), Color32::from_rgb(240, 120, 100)),
            None => {
                let a = ai.allowance();
                let figures = format!(
                    "  think {} · fuel {}% · work {}% · {} MB · {} marks",
                    ai.thinks(),
                    share(a.fuel_left, a.fuel),
                    share(a.work_left, a.work),
                    ai.memory().div_ceil(1 << 20),
                    c.marks().len(),
                );
                (figures, Color32::from_rgb(225, 230, 235))
            }
        });
    }
    if lines.is_empty() {
        return;
    }
    let font = FontId::monospace(12.0);
    let mut at = free.left_top() + vec2(12.0, 12.0);
    let width = lines.iter().map(|(l, _)| painter.layout_no_wrap(l.clone(), font.clone(), Color32::WHITE).size().x).fold(0.0, f32::max);
    let height = lines.len() as f32 * 16.0;
    painter.rect_filled(Rect::from_min_size(at - vec2(6.0, 4.0), vec2(width + 12.0, height + 8.0)), 0.0, Color32::from_black_alpha(160));
    for (line, colour) in lines {
        painter.text(at, Align2::LEFT_TOP, line, font.clone(), colour);
        at.y += 16.0;
    }
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn an_allowances_share_is_told_to_a_tenth_or_below_one_per_cent_a_thousandth() {
        assert_eq!(share(1_000, 1_000), "0.000");
        assert_eq!(share(0, 1_000), "100.0");
        assert_eq!(share(1_000_000_000 - 412_345, 1_000_000_000), "0.041");
        assert_eq!(share(1_000_000_000 - 9_999_999, 1_000_000_000), "0.999");
        assert_eq!(share(1_000_000_000 - 10_000_000, 1_000_000_000), "1.0");
        assert_eq!(share(1_000_000_000 - 227_957_610, 1_000_000_000), "22.7");
        // (More left than given, as an allowance cannot be, or nothing given: none used.)
        assert_eq!(share(5, 3), "0.000");
        assert_eq!(share(0, 0), "0.000");
        assert_eq!(share(0, u64::MAX), "100.0");
    }
}
