//! Medals for what was won: bronze for Easy, silver for Normal, gold for Hard, struck with one, two
//! or three bars (so that nobody has to tell them by their metal), an empty socket for one still to
//! be won. A scenario's row shows its three small; its page shows them large, as the choice of the
//! difficulty to play it on.

use egui::{Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_ai::Difficulty;
use ta_ui::i18n::{n, t};
use ta_ui::metal::{self, Slab};
use ta_ui::widgets as w;

use crate::theme::*;

/// The difficulties a medal is won on, from the easiest, and what they are called.
pub const DIFFICULTIES: [(Difficulty, &str); 3] = [(Difficulty::Easy, n("EASY")), (Difficulty::Normal, n("NORMAL")), (Difficulty::Hard, n("HARD"))];

/// The metal of the medal for the `k`th difficulty: in the light, as it is, in the shade.
fn metal_of(k: usize) -> [Color32; 3] {
    match k {
        0 => [Color32::from_rgb(238, 180, 124), Color32::from_rgb(178, 108, 58), Color32::from_rgb(92, 50, 24)],
        1 => [Color32::from_rgb(244, 247, 248), Color32::from_rgb(164, 171, 176), Color32::from_rgb(78, 84, 90)],
        _ => [Color32::from_rgb(255, 232, 150), Color32::from_rgb(222, 168, 58), Color32::from_rgb(118, 78, 16)],
    }
}

/// A disc shaded from `lit` at its upper left to `shade` at its lower right.
fn disc(c: Pos2, r: f32, lit: Color32, shade: Color32) -> Shape {
    const STEPS: u32 = 28;
    let mut mesh = Mesh::default();
    let tone = |x: f32, y: f32| lit.lerp_to_gamma(shade, ((x + y) * 0.38 + 0.5).clamp(0.0, 1.0));
    mesh.colored_vertex(c, tone(0.0, 0.0));
    for k in 0..STEPS {
        let a = k as f32 / STEPS as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(c + vec2(a.cos(), a.sin()) * r, tone(a.cos(), a.sin()));
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % STEPS);
    }
    Shape::mesh(mesh)
}

/// The medal for the `k`th difficulty, `r` its radius: struck, or an empty socket.
pub fn medal(painter: &Painter, c: Pos2, r: f32, k: usize, won: bool) {
    // (Its bars: one more for each difficulty.)
    let bars = |colour: Color32, by: egui::Vec2| {
        let (high, wide, apart) = (r * 0.44, (r * 0.17).max(1.0), r * 0.36);
        for b in 0..=k {
            let x = c.x + (b as f32 - k as f32 / 2.0) * apart;
            painter.rect_filled(Rect::from_center_size(pos2(x, c.y) + by, vec2(wide, high * 2.0)), CornerRadius::ZERO, colour);
        }
    };
    if !won {
        painter.circle(c, r, INSET, Stroke::new((r * 0.12).max(1.0), Color32::from_rgb(70, 68, 60)));
        painter.add(Shape::circle_stroke(c + vec2(0.0, 0.7), r + 0.4, Stroke::new(0.8, Color32::from_white_alpha(12))));
        if r > 9.0 {
            bars(Color32::from_rgb(52, 51, 44), egui::Vec2::ZERO);
        }
        return;
    }
    let [lit, body, shade] = metal_of(k);
    if r > 9.0 {
        // Its ribbon behind it, in two tails.
        for (side, dark) in [(-1.0, 0.0), (1.0, 0.25)] {
            let ribbon = [vec2(0.02, -0.5), vec2(0.62, -0.7), vec2(0.96, -1.62), vec2(0.36, -1.62)].map(|v| c + vec2(v.x * side, v.y) * r).to_vec();
            painter.add(Shape::convex_polygon(ribbon, body.lerp_to_gamma(shade, 0.25 + dark).lerp_to_gamma(Color32::BLACK, 0.25), Stroke::new(1.0, Color32::from_black_alpha(170))));
        }
    }
    painter.circle_filled(c + vec2(0.4, 1.0), r + 0.8, Color32::from_black_alpha(150));
    painter.circle_filled(c, r + 0.7, Color32::from_rgb(22, 18, 12));
    painter.add(disc(c, r, lit, shade));
    painter.add(disc(c, r * 0.78, body.lerp_to_gamma(shade, 0.45), lit.lerp_to_gamma(body, 0.55)));
    if r > 4.0 {
        bars(Color32::from_black_alpha(110), vec2(0.5, 0.8));
        bars(lit, egui::Vec2::ZERO);
    }
}

/// The three medals of a row of the list, `right` where they end: how much of the row they take.
pub fn small(painter: &Painter, right: Pos2, won: [bool; 3]) -> f32 {
    const APART: f32 = 14.0;
    for (k, &won) in won.iter().enumerate() {
        medal(painter, right - vec2(5.5 + (2 - k) as f32 * APART, 0.0), 5.0, k, won);
    }
    2.0 * APART + 11.0
}

/// How high [`choice`] stands.
pub const CHOICE: f32 = 88.0;

/// The difficulties side by side, each under the medal it earns: a click chooses one, the chosen
/// pressed in with a brass bar as on every row of choices. `won`: each one's record in words (its
/// best time), if it has one. True when the choice changed.
pub fn choice(ui: &mut Ui, value: &mut Difficulty, won: [Option<String>; 3]) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(ui.available_width(), CHOICE), Sense::hover());
    let across = rect.width() / 3.0;
    let plate = |k: usize| Rect::from_min_size(pos2(rect.min.x + across * k as f32, rect.min.y), vec2(across, CHOICE));
    let hits: Vec<Response> = DIFFICULTIES
        .iter()
        .enumerate()
        .map(|(k, &(difficulty, name))| {
            let hit = ui.interact(plate(k), response.id.with(k), Sense::click());
            let said = match &won[k] {
                Some(record) => format!("{} · {record}", t(name)),
                None => t(name).to_string(),
            };
            hit.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), *value == difficulty, &said));
            w::reveal_focus(ui, &hit);
            if hit.clicked() && *value != difficulty {
                *value = difficulty;
                response.mark_changed();
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            }
            hit
        })
        .collect();
    let ctx = ui.ctx();
    let painter = ui.painter();
    painter.add(metal::slab(ctx, rect, Slab::Slot, 0.0, false));
    let chosen = DIFFICULTIES.iter().position(|(d, _)| d == value).unwrap_or(1);
    let along = ta_ui::motion::glide(ctx, response.id.with("chip"), chosen as f32, ta_ui::motion::Pace::of(ctx).glide);
    let chip = Rect::from_min_size(pos2(rect.min.x + across * along, rect.min.y), vec2(across, CHOICE)).shrink(2.5);
    painter.add(metal::slab(ctx, chip, Slab::Steel, 0.0, true));
    painter.add(metal::vgrad(Rect::from_min_max(pos2(chip.min.x + 8.0, chip.max.y - 5.0), pos2(chip.max.x - 8.0, chip.max.y - 3.0)), AMBER_BRIGHT, AMBER_DIM));
    for (k, hit) in hits.iter().enumerate() {
        let (plate, lit) = (plate(k), k == chosen);
        if !lit && hit.hovered() {
            painter.rect_filled(plate.shrink(2.5), CornerRadius::same(1), Color32::from_white_alpha(10));
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        medal(painter, pos2(plate.center().x, plate.min.y + 30.0), 14.0, k, won[k].is_some());
        let line = |words: &str, size: f32, y: f32, colour: Color32| {
            let text = w::fitted_galley(ui, |size| RichText::new(words).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.9)), size, plate.width() - 12.0, 0.7);
            let at = (pos2(plate.center().x, y) - text.size() / 2.0).round();
            painter.galley_with_override_text_color(at + vec2(1.0, 1.0), text.clone(), Color32::from_black_alpha(if lit { 170 } else { 90 }));
            painter.galley_with_override_text_color(at, text, colour);
        };
        line(t(DIFFICULTIES[k].1), 12.5, plate.min.y + 56.0, if lit { Color32::from_rgb(255, 250, 214) } else if hit.hovered() { TEXT_BRIGHT } else { STEEL });
        match &won[k] {
            Some(record) => line(record, 11.5, plate.min.y + 71.0, if lit { CREAM } else { GREEN }),
            None => line("–", 11.5, plate.min.y + 71.0, if lit { STEEL } else { STEEL_DIM }),
        }
        w::focus_ring(ui, hit, plate.shrink(7.0));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each difficulty is chosen by its medal, by the pointer or an assistive technology's click,
    /// and says what was won on it.
    #[test]
    fn a_difficulty_is_chosen_by_its_medal() {
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        ctx.enable_accesskit();
        let mut difficulty = Difficulty::Normal;
        let frame = |events: Vec<egui::Event>, difficulty: &mut Difficulty| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                choice(ui, difficulty, [Some("4:20".into()), None, None]);
            });
            let tree = out.platform_output.accesskit_update.take();
            out.drop_without_applying_deltas();
            tree
        };
        let mut tree = None;
        for _ in 0..3 {
            tree = frame(Vec::new(), &mut difficulty).or(tree);
        }
        let labels: Vec<String> = tree.expect("a tree").nodes.iter().filter_map(|(_, node)| node.label().map(str::to_owned)).collect();
        for wanted in ["EASY · 4:20", "NORMAL", "HARD"] {
            assert!(labels.iter().any(|l| l == wanted), "{wanted} among {labels:?}");
        }
        let at = pos2(340.0, 40.0);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }], &mut difficulty);
        }
        assert_eq!(difficulty, Difficulty::Hard);
    }
}
