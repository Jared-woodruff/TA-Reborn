//! The launcher's pages. Each is an `impl LauncherApp` block that draws into the central
//! column and requests work through [`crate::app::Action`]s.

mod about;
mod about_art;
mod benchmark;
mod deck;
mod getmods;
mod mods;
mod mod_computers;
pub(crate) use mod_computers::player_name;
mod mod_order;
mod mod_report;
mod maps;
mod play;
mod settings;
mod skins;
mod skin_editor;
mod supcom;
mod supcom_wizard;

/// A built-in skin's name in the interface's language.
pub(crate) fn builtin_skin_name(id: &str) -> Option<String> { skins::builtin_name(id) }
mod update;

use egui::{Align, Color32, Layout, Response, RichText, Ui, vec2};

use crate::theme::*;
use ta_ui::i18n::t;
use crate::widgets::{self, caption};

/// Width of the caption column in [`field`] rows.
const FIELD_LABEL_WIDTH: f32 = 112.0;

/// Names (of mods, of people) listed as the interface's language lists them: "A", "A and B",
/// "A, B and C".
pub(crate) fn listed<S: AsRef<str>>(names: &[S]) -> String {
    use ta_data::words::{Fill, Words};
    let names = Fill::List(names.iter().map(|name| Fill::name(name.as_ref())).collect());
    Words { text: "{names}".into(), fills: vec![("names".into(), names)], raw: true }.render(&|text| t(text).to_string())
}

/// A mod's version as it is told: "Unknown" where its manifest gives none (a package that was not
/// checked against the catalogue says so there).
pub(crate) fn version_shown(version: &str) -> String {
    if version.trim().is_empty() || version == "unverified" { t("Unknown").to_string() } else { version.to_string() }
}

/// Large page title, lettered as TA's are, with a one-line description underneath.
fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ta_ui::metal::embossed_label(ui, RichText::new(t(title)).font(display(32.0)).extra_letter_spacing(ta_ui::i18n::tracking(1.8)), TEXT_BRIGHT);
    ui.label(RichText::new(t(subtitle)).color(STEEL));
    ui.add_space(space::L);
}

/// A page's large title, lettered as TA's are.
fn page_title(ui: &mut Ui, title: &str) {
    ta_ui::metal::embossed_label(ui, RichText::new(t(title)).font(display(32.0)).extra_letter_spacing(ta_ui::i18n::tracking(1.8)), TEXT_BRIGHT);
}

/// A library page's description in one line the page's width, cut short where it is longer (its
/// words whole under the pointer): the library under it keeps the room.
fn subtitle_line(ui: &mut Ui, subtitle: &str) {
    ui.add(egui::Label::new(RichText::new(t(subtitle)).color(STEEL)).truncate());
    ui.add_space(space::M);
}

/// A library page's heading: `title` (and `subtitle` where the page is tall enough, `short`
/// otherwise) with its buttons at its right, or under it where they do not fit; in the order
/// `buttons` adds them at every size (the first, the page's main action, first). `labels` are the
/// buttons' words, to measure them (as [`ActionButton`](widgets::ActionButton) sizes itself);
/// `buttons` adds them, as tall as it is told. The subtitle takes one line under them.
pub(crate) fn library_header(ui: &mut Ui, title: &str, subtitle: &str, short: bool, labels: &[&str], buttons: impl FnOnce(&mut Ui, f32)) {
    let height = if short { 28.0 } else { 32.0 };
    let width = ui.available_width();
    let room: f32 = labels.iter().map(|label| (widgets::galley(ui, RichText::new(t(label)).font(strong(13.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.8))).size().x + 30.0).max(72.0)).sum::<f32>()
        + labels.len().saturating_sub(1) as f32 * ui.spacing().item_spacing.x;
    if short {
        let heading = RichText::new(t(title)).font(display(22.0)).extra_letter_spacing(ta_ui::i18n::tracking(1.4));
        let heading_width = widgets::galley(ui, heading.clone()).size().x;
        if width >= room + heading_width + space::M + 2.0 * ui.spacing().item_spacing.x {
            ui.horizontal(|ui| {
                ta_ui::metal::embossed_label(ui, heading, TEXT_BRIGHT);
                ui.add_space(space::M);
                buttons(ui, height);
            });
        } else {
            // Keep every action's label and click target inside a narrow page.
            ta_ui::metal::embossed_label(ui, heading, TEXT_BRIGHT);
            ui.horizontal_wrapped(|ui| buttons(ui, height));
        }
        ui.add_space(space::XS);
    } else if width >= room + 360.0 {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(width - room - space::L, 0.0), Layout::top_down(Align::Min), |ui| page_title(ui, title));
            // (At the right edge, laid out from the left: a right-to-left layout would add them
            // the other way round, the main action last, and the narrow page's row first.)
            ui.add_space((ui.available_width() - room).max(0.0));
            ui.horizontal(|ui| buttons(ui, height));
        });
        subtitle_line(ui, subtitle);
    } else {
        page_title(ui, title);
        ui.horizontal_wrapped(|ui| buttons(ui, height));
        ui.add_space(space::XS);
        subtitle_line(ui, subtitle);
    }
}

/// Wrapped paragraph in body text.
fn paragraph(ui: &mut Ui, text: &str) {
    wrapped(ui, t(text), TEXT);
}

/// Body text that wraps at the available width.
fn wrapped(ui: &mut Ui, text: &str, color: Color32) -> Response {
    ui.add(egui::Label::new(RichText::new(text).color(color)).wrap())
}

/// A path in monospace that wraps and can be selected and copied.
fn path_label(ui: &mut Ui, path: &std::path::Path, color: Color32) -> Response {
    ui.add(egui::Label::new(RichText::new(path.display().to_string()).font(mono(12.5)).color(color)).wrap())
}

/// A caption/value row: a fixed-width caption column and a value that wraps in the
/// remaining width (unlike a `Grid`, whose cells grow instead of wrapping).
fn field(ui: &mut Ui, label: &str, add_value: impl FnOnce(&mut Ui)) {
    field_with(ui, label, FIELD_LABEL_WIDTH, add_value);
}

/// [`field`] with a caption column this wide (rows alike: see [`caption_width`]).
fn field_with(ui: &mut Ui, label: &str, label_width: f32, add_value: impl FnOnce(&mut Ui)) {
    if ui.available_width() < 420.0 {
        ui.add(egui::Label::new(caption(label)).wrap());
        add_value(ui);
        ui.add_space(space::S);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(label_width, 18.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(label_width);
            ui.add_space(2.0);
            ui.label(caption(label));
        });
        ui.vertical(|ui| add_value(ui));
    });
    ui.add_space(space::XS);
}

/// A caption column wide enough for each of `labels` as translated (a long one widens the
/// column rather than breaking mid-word), at least [`FIELD_LABEL_WIDTH`] and at most 40% of
/// the room.
fn caption_width(ui: &Ui, labels: &[&str]) -> f32 {
    let widest = labels.iter().map(|l| widgets::galley(ui, caption(l)).size().x + 14.0).fold(FIELD_LABEL_WIDTH, f32::max);
    widest.min((ui.available_width() * 0.4).max(FIELD_LABEL_WIDTH))
}

/// Upper-cases the first letter of an error message from a library.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A library page's heading keeps its buttons in the order they are added at every size: the
    /// main action first, whether they stand at the title's right (their last at the page's edge)
    /// or under it.
    #[test]
    fn heading_buttons_keep_one_order_at_every_size() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let labels = ["IMPORT MAPS…", "SUPREME COMMANDER…", "NEW MAP", "RESCAN"];
        for (width, short) in [(1600.0, false), (1000.0, false), (700.0, false), (1600.0, true), (520.0, true)] {
            let mut placed = Vec::new();
            for _ in 0..2 {
                placed.clear();
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 700.0));
                ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                    library_header(ui, "MAPS", "Explore your installed worlds, manage battle maps and create your own.", short, &labels, |ui, height| {
                        for label in labels {
                            placed.push(ui.add(widgets::ActionButton::secondary(label).height(height)).rect);
                        }
                    });
                })
                .drop_without_applying_deltas();
            }
            let order: Vec<f32> = placed.iter().map(|rect| rect.left() + rect.top() * 10_000.0).collect();
            assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{width} (short: {short}): in the order added, {placed:?}");
            assert!(placed.iter().all(|rect| rect.right() <= width + 0.5), "{width} (short: {short}): inside the page, {placed:?}");
        }
    }
}
