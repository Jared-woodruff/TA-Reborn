//! The launcher's pages. Each is an `impl LauncherApp` block that draws into the central
//! column and requests work through [`crate::app::Action`]s.

mod about;
pub(crate) use about::About;
mod about_art;
mod battle_pictures;
mod bay;
pub(crate) use bay::Hangar;
mod benchmark;
pub(crate) use benchmark::Bench;
mod score;
mod deck;
mod experience;
pub(crate) mod getmods;
mod lathe;
mod loadouts;
mod mods;
mod mod_computers;
pub(crate) use mod_computers::player_name;
mod mod_order;
mod mod_rack;
mod mod_report;
mod mod_wall;
mod maps;
mod table;
pub(crate) use table::MapTable;
pub(crate) mod plate;
pub(crate) use plate::{Asked, Plate, Who};
mod play;
mod ready;
mod ready_plan;
mod posters;
pub(crate) use posters::{Posters, hang, release_picture};
mod tray;
pub(crate) use tray::Tray;
mod reels;
mod finder;
pub(crate) use finder::Finder;
mod strip;
mod start;
pub(crate) use start::Start;
mod land;
pub(crate) use land::Land;
mod debrief;
pub(crate) use debrief::Debriefs;
mod annals;
pub(crate) use annals::Annals;
pub(crate) use campaigns::Marches;
mod campaigns;
pub(crate) mod roster;
pub(crate) mod medals;
pub(crate) use medals::Case;
mod service;
mod shifts;
pub(crate) use service::land_of;
mod settings;
pub(crate) use settings::{Place, Resetting};
mod skins;
mod skin_editor;
mod supcom;
mod supcom_made;
pub(crate) mod supcom_stage;
mod supcom_wizard;
mod yard;

/// A built-in skin's name in the interface's language.
pub(crate) fn builtin_skin_name(id: &str) -> Option<String> { skins::builtin_name(id) }
mod update;

use egui::{Align, Color32, Layout, Response, RichText, Ui, vec2};

use crate::theme::*;
use ta_ui::i18n::{t, tf};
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

/// "9 mods".
pub(crate) fn mods_counted(count: usize) -> String {
    match count { 0 => t("No mods").to_string(), 1 => t("1 mod").to_string(), many => tf("{n} mods", &[("n", &many)]) }
}

/// A mod's version as it is told: "Unknown" where its manifest gives none (a package that was not
/// checked against the catalogue says so there).
pub(crate) fn version_shown(version: &str) -> String {
    if version.trim().is_empty() || version == "unverified" { t("Unknown").to_string() } else { version.to_string() }
}

/// A page's heading and what it is worked with, in one row: `title`, with something to say `about` it under the
/// pointer, and beside it the `tools` (a page's tabs, a search field), which have all the rest of the row. Where that
/// is less than `least` they have the row to themselves: the rail says which page it is.
pub(crate) fn page_head_about(ui: &mut Ui, title: &str, about: Option<&str>, least: f32, tools: impl FnOnce(&mut Ui)) {
    let heading = crate::library::head::title_words(ui, t(title));
    let beside = ui.available_width() - heading.size().x - space::XL >= least;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if beside {
            let heading = ta_ui::metal::embossed_galley(ui, heading, TEXT_BRIGHT);
            if let Some(about) = about {
                ta_ui::tooltip::TooltipExt::hover_tip(heading, t(about));
            }
            ui.add_space(space::XL);
        }
        tools(ui);
    });
    ui.add_space(space::XS);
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

/// A word of the page's own over its library: a lamp, what it is about (`lead`, bold), its words ([`note_words`];
/// whole under the pointer where they are cut), and at the end what can be done about it (`buttons`: small, in
/// steel, with a cross that puts the line away; what they asked for).
pub(super) fn note_bar<T>(ui: &mut Ui, lamp: egui::Color32, lead: Option<&str>, words: &str, buttons: impl Fn(&mut Ui) -> Option<T>) -> Option<T> {
    use ta_ui::tooltip::TooltipExt as _;
    const TALL: f32 = 32.0;
    // (The buttons measured first, unseen, to leave the words what they do not take.)
    let taken = getmods::row_width(ui, "note_bar_measure", |ui| { buttons(ui); });
    let width = ui.available_width();
    let (mut at, end) = (40.0, (width - 8.0 - taken - 12.0).max(66.0));
    // (What it is about, left out where it would take half the line from what is said.)
    let name = lead.map(|lead| widgets::galley(ui, RichText::new(lead).font(strong(12.0)).color(TEXT_BRIGHT)))
        .filter(|name| name.size().x < (end - at) * 0.5);
    let told = note_words(ui, words, end - at - name.as_ref().map_or(0.0, |name| name.size().x + 12.0));
    let (rect, _) = ui.allocate_exact_size(vec2(width, TALL.max((told.size().y + 10.0).ceil())), egui::Sense::hover());
    let mut works = ta_ui::steel::Works::new(ui.ctx(), 0.86);
    works.of(rect).glass(rect.shrink(4.0), INSET);
    works.slim(rect);
    let lamps = egui::Rect::from_center_size(egui::pos2(rect.left() + 23.0, rect.center().y), vec2(15.0, 13.0));
    works.lamps(lamps, 3, 3.0, ta_ui::steel::Lamp::of(lamp));
    ui.painter().add(works.done());
    if let Some(name) = name {
        let width = name.size().x;
        ui.painter().galley(egui::pos2(rect.left() + at, rect.center().y - name.size().y / 2.0).round(), name, TEXT_BRIGHT);
        at += width + 12.0;
    }
    let (at, end) = (rect.left() + at, rect.left() + end);
    let said = egui::Rect::from_min_max(egui::pos2(at, rect.top() + 2.0), egui::pos2(end, rect.bottom() - 2.0));
    let response = ui.interact(said, ui.id().with(("note_bar", lead, words)), egui::Sense::hover());
    let spoken = lead.map_or_else(|| words.to_string(), |lead| format!("{lead}: {words}"));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &spoken));
    let cut = told.elided;
    ui.painter().galley(egui::pos2(at, rect.center().y - told.size().y / 2.0).round(), told, TEXT);
    if cut { response.hover_tip(words); }
    let place = egui::Rect::from_min_max(egui::pos2(rect.right() - 8.0 - taken, rect.top()), egui::pos2(rect.right() - 8.0, rect.bottom()));
    let mut own = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::left_to_right(egui::Align::Center)));
    buttons(&mut own)
}

/// A note's words within `room`: on one line, a little smaller where that is what they need; else on two, as even
/// as they come, cut only where they are too long for those as well.
fn note_words(ui: &Ui, words: &str, room: f32) -> std::sync::Arc<egui::Galley> {
    let set = |size: f32| RichText::new(words).font(body(size)).color(TEXT);
    let line = widgets::fitted_galley(ui, set, 14.5, room, 0.9);
    if !line.elided { return line; }
    let small = set(12.5);
    if widgets::wrapped_galley(ui, small.clone(), room).rows.len() <= 2 {
        let width = widgets::balanced_width(ui, &small, room);
        return widgets::wrapped_galley(ui, small, width);
    }
    let mut job = egui::text::LayoutJob::single_section(words.to_string(), egui::TextFormat { font_id: body(12.5), color: TEXT, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 2, ..Default::default() };
    ui.painter().layout_job(job)
}

/// Words that stand by themselves, from elsewhere in a sentence (or an error message from a library): their first letter
/// a capital.
pub(crate) fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
