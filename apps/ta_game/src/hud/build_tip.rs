//! The build menu's hints: a small card on glass in a steel frame, up as soon as the pointer is on a picture. The unit's
//! name and what it is, then what it costs and how long it takes in large figures, what it is good for, and what the
//! clicks do.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Label, RichText, Ui, vec2};
use ta_ui::i18n::{n, t, upper};
use ta_ui::metal;
use ta_ui::tooltip::TooltipExt;

use crate::hud_skin;
use crate::theme::*;

/// The widest a card gets: longer lines wrap.
const WIDEST: f32 = 340.0;

/// What a card says of a unit to build.
pub(super) struct BuildTip {
    pub name: String,
    /// What it is, in TA's words (nothing where they are its name).
    pub about: String,
    pub metal: String,
    pub energy: String,
    /// How long its builder takes, and the build time that comes of.
    pub takes: String,
    pub work: String,
    /// What it is good for, a line each.
    pub facts: Vec<String>,
    /// What the clicks do.
    pub clicks: Option<&'static str>,
}

impl BuildTip {
    /// The card of `response`, the picture.
    pub fn over(self, response: egui::Response) -> egui::Response {
        response.hover_card_at_once(|ui| self.show(ui))
    }

    fn show(self, ui: &mut Ui) {
        card(ui, |ui, rules| {
            metal::embossed_label(ui, RichText::new(upper(&self.name)).font(strong(17.0)), hud_skin::name_ink());
            if !self.about.is_empty() {
                ui.add(Label::new(RichText::new(&self.about).font(body(12.5)).color(pal().steel)).wrap());
            }
            rule(ui, rules);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 22.0;
                price(ui, n("METAL"), &self.metal, pal().metal_bar, "");
                price(ui, n("ENERGY"), &self.energy, pal().energy_bar, "");
                price(ui, n("BUILD TIME"), &self.takes, pal().text_bright, &self.work);
            });
            if !self.facts.is_empty() {
                rule(ui, rules);
                for fact in &self.facts {
                    ui.add(Label::new(figures_lit(fact, body(12.5))).wrap());
                }
            }
            if let Some(clicks) = self.clicks {
                rule(ui, rules);
                ui.add(Label::new(RichText::new(t(clicks)).font(body(11.0)).color(pal().steel)).wrap());
            }
        });
    }
}

/// A hint of several lines on such a card, over `response`: the first its heading (an upgrade's, an enhancement's).
/// `headed` false: the lines alone.
pub(crate) fn lines_over(response: egui::Response, words: &str, headed: bool) -> egui::Response {
    response.hover_card_at_once(|ui| {
        card(ui, |ui, rules| {
            for (i, line) in words.lines().enumerate() {
                if i == 0 && headed {
                    ui.add(Label::new(RichText::new(line).font(strong(14.0)).color(hud_skin::name_ink())).wrap());
                    if words.lines().nth(1).is_some() {
                        rule(ui, rules);
                    }
                } else {
                    ui.add(Label::new(figures_lit(line, body(12.5))).wrap());
                }
            }
        });
    })
}

/// Lays a card out, then draws its rules: from side to side, once it is known how wide it came out.
fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui, &mut Vec<f32>)) {
    ui.set_max_width(WIDEST.min(ui.available_width()));
    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
    let mut rules = Vec::new();
    content(ui, &mut rules);
    let across = ui.min_rect().x_range();
    for y in rules {
        ui.painter().hline(across, y, egui::Stroke::new(1.0, pal().line_hi));
    }
}

/// Room for a rule across the card.
fn rule(ui: &mut Ui, rules: &mut Vec<f32>) {
    ui.add_space(5.0);
    rules.push(ui.cursor().top().round() + 0.5);
    ui.add_space(6.0);
}

/// A figure under its caption, and a smaller one after it.
fn price(ui: &mut Ui, caption: &'static str, figure: &str, colour: Color32, after: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(Label::new(RichText::new(upper(t(caption))).font(label(10.5)).color(pal().steel)).extend());
        let format = |font: FontId, color: Color32| TextFormat { valign: egui::Align::Center, ..TextFormat::simple(font, color) };
        let mut job = LayoutJob::single_section(figure.to_owned(), format(value(17.0), colour));
        if !after.is_empty() {
            job.append(after, 6.0, format(value(11.5), pal().steel));
        }
        ui.add(Label::new(job).extend());
    });
}

/// `words` with the figures among them bright, so that they are found at a glance: in any language.
fn figures_lit(words: &str, font: FontId) -> LayoutJob {
    let mut job = LayoutJob::default();
    for word in words.split_inclusive(' ') {
        let color = if word.contains(|c: char| c.is_ascii_digit()) { pal().text_bright } else { pal().steel };
        job.append(word, 0.0, TextFormat::simple(font.clone(), color));
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line's figures stand out and its words are all there, as they were.
    #[test]
    fn the_figures_of_a_line_are_lit() {
        let words = "Damage 23/s  ·  Range 590";
        let job = figures_lit(words, body(12.5));
        assert_eq!(job.text, words);
        let lit: Vec<&str> = job.sections.iter().filter(|s| s.format.color == pal().text_bright).map(|s| job.text[s.byte_range.start.0..s.byte_range.end.0].trim()).collect();
        assert_eq!(lit, ["23/s", "590"]);
    }
}
