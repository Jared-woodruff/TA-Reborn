//! The shared widgets live in `ta_ui`; this module keeps `crate::widgets::*` working.

pub use ta_ui::widgets::*;

/// How something stands, in words by a mark for it: a check, a cross, an exclamation mark; else a lamp.
pub fn status_label(ui: &mut egui::Ui, text: &str, color: egui::Color32, mark: char) -> egui::Response {
    use egui::{RichText, Sense, Stroke, vec2};
    let galley = wrapped_galley(ui, RichText::new(text).font(crate::theme::strong(10.0)).color(color), (ui.available_width() - 17.0).max(1.0));
    let height = galley.size().y.max(20.0);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 17.0, height), Sense::hover());
    let origin = rect.min + vec2(17.0, (height - galley.size().y) * 0.5);
    let first_line = galley.rows.first().map_or(galley.size().y * 0.5, |row| row.rect().center().y);
    let center = egui::pos2(rect.left() + 5.0, origin.y + first_line);
    let painter = ui.painter();
    match mark {
        '✓' => { painter.line_segment([center + vec2(-4., 0.), center + vec2(-1., 3.)], Stroke::new(1.5, color)); painter.line_segment([center + vec2(-1., 3.), center + vec2(5., -3.)], Stroke::new(1.5, color)); }
        '×' => { for direction in [-1.0, 1.0] { painter.line_segment([center + vec2(-3., -3. * direction), center + vec2(3., 3. * direction)], Stroke::new(1.5, color)); } }
        '!' => { painter.line_segment([center + vec2(0., -4.), center], Stroke::new(1.5, color)); painter.circle_filled(center + vec2(0., 3.), 1., color); }
        _ => ta_ui::steel::lamp(painter, center, 10.0, ta_ui::steel::Lamp::told(color), 1.0),
    }
    painter.galley(origin, galley, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    response
}

/// Work under way for no time anyone knows (a scan, an import): a construction rail at work
/// beside what is going on (`text`, translated).
pub fn busy_line(ui: &mut egui::Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (rail, _) = ui.allocate_exact_size(egui::vec2(84.0, 8.0), egui::Sense::hover());
        ta_ui::progress::paint(ui, rail, None, true);
        ui.add(egui::Label::new(egui::RichText::new(text).color(crate::theme::STEEL)).wrap());
    });
}

/// What comes and goes over the rest of a page: a line on the work under way, what came of it. `add` shows it,
/// or nothing. (The controls under it are told apart by their place on the page, and each of them lost the
/// keyboard's focus as it came and as it went: it counts for one either way.)
pub fn passing(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let mut part = ui.new_child(egui::UiBuilder::new());
    add(&mut part);
    if part.min_rect().height() > 0.0 {
        ui.advance_cursor_after_rect(part.min_rect());
        // (With the space it ends with.)
        ui.add_space(part.cursor().top() - ui.cursor().top());
    } else {
        ui.skip_ahead_auto_ids(1);
    }
}

/// A quiet link in cream capitals, a fine line under it (a folder to open, a search to clear), as the Play page's
/// links are; `label` is translated.
pub fn text_link(ui: &mut egui::Ui, label: &str) -> egui::Response {
    // (At the end of a sentence with no room for it, on the next line whole: its words ran on over both.)
    let mode = ui.style().wrap_mode;
    let wraps = ui.layout().main_wrap();
    if wraps { ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend); }
    let line = ui.painter().add(egui::Shape::Noop);
    let link = ui.link(egui::RichText::new(ta_ui::i18n::t(label)).font(crate::theme::strong(11.5)));
    // (Lit as it is pointed at, by a line of its own colour.)
    ui.painter().set(line, egui::Shape::hline(link.rect.x_range(), link.rect.max.y - 0.5, egui::Stroke::new(1.0, crate::theme::LINE_HI)));
    if wraps { ui.style_mut().wrap_mode = mode; }
    link
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link after a sentence stands on one line, wherever the sentence ends.
    #[test]
    fn a_link_after_a_sentence_stands_on_one_line() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let words = "CHOOSE THEM ONE BY ONE";
        for width in (220..520).step_by(12) {
            let (mut sentence, mut link) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_max_width(width as f32);
                ui.horizontal_wrapped(|ui| {
                    sentence = ui.add(egui::Label::new("Each part ticked is made in turn, into a mod of its own.").wrap()).rect;
                    link = text_link(ui, words).rect;
                    assert_eq!(ui.style().wrap_mode, None, "what comes after it wraps as before");
                });
            });
            output.textures_delta.clear();
            assert!(link.height() < 20.0, "{width} wide: over two lines: {link:?}");
            assert!(link.max.x <= sentence.min.x + width as f32 + 0.5, "{width} wide: out of the row: {link:?}");
        }
    }
}
