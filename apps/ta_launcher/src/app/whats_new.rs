//! WHAT'S NEW: a release's notes in a dialog, those of this version or of one that is out. At the left a picture of the
//! release's, what it is about, and the way to its parts (what was added, what changed, what was mended, and how many
//! entries each has); at the right the part chosen, in a column narrow enough to read, the first words of every entry
//! standing out. In a small window all of it stands one under the other. A small release has a small dialog.

use std::sync::Arc;

use egui::{Galley, Id, Rect, RichText, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::steel::{self, Works};
use ta_ui::{metal, scroll};

use super::LauncherApp;
use crate::library::screen::level_with;
use crate::news::{self, Block, Notes};
use crate::pages::{hang, release_picture, sentence};
use crate::theme::*;
use crate::widgets;

/// How wide the dialog is at most, and the room it needs for its two columns; how wide the one at the left is.
const WIDTH: f32 = 1060.0;
const COLUMNS: (f32, f32) = (820.0, 560.0);
const COVER: f32 = 344.0;
/// How wide the entries are set at most: some ninety letters a line.
const MEASURE: f32 = 620.0;
/// A part's row in the list of them.
const ROW: f32 = 38.0;
/// The first words of an entry are its heading where they are no longer than this (letters).
const HEADING: usize = 92;

impl LauncherApp {
    /// What is new in a version: the changelog's section for it, in a dialog that scrolls.
    pub(super) fn whats_new_dialog(&mut self, ctx: &egui::Context) {
        let Some((version, text)) = &self.whats_new else { return };
        let title = tf("WHAT'S NEW IN {version}", &[("version", version)]);
        let screen = ctx.content_rect();
        let height = (screen.height() - 24.0).clamp(1.0, 900.0);
        // (Taken apart once, as it opens; and which part of it was chosen, for as long as it is open.)
        let id = Id::new(("launcher_whats_new", version, text.len()));
        let notes = ctx.data(|data| data.get_temp::<Arc<Notes>>(id)).unwrap_or_else(|| {
            let notes = Arc::new(news::notes(text));
            ctx.data_mut(|data| data.insert_temp(id, notes.clone()));
            notes
        });
        let columns = screen.width() - 80.0 >= COLUMNS.0 && height >= COLUMNS.1 && !notes.parts.is_empty();
        let width = (screen.width() - 80.0).clamp(1.0, if columns { WIDTH } else { 720.0 });
        let picture = release_picture(&mut self.posters, ctx, version);
        let chosen = Id::new("launcher_whats_new_part");
        let mut part = ctx.data(|data| data.get_temp::<usize>(chosen)).unwrap_or(0).min(notes.parts.len().saturating_sub(1));
        let response = panel::modal(ctx, "launcher_whats_new", Panel::new(&title).exit(Exit::Close).width(width).max_height(height), true, |ui| {
            if !columns { return one_under_the_other(ui, &notes, picture.as_ref(), &mut part); }
            // (How tall it wants to be is worked out once: every part of its notes is set for that.)
            let (wide, key) = ((ui.available_width() - COVER).max(1.0), id.with("tall"));
            let known = ui.data(|data| data.get_temp::<(f32, f32)>(key)).filter(|(of, _)| *of == wide);
            let tall = known.map_or_else(|| wanted(ui, &notes, wide), |(_, tall)| tall);
            ui.data_mut(|data| data.insert_temp(key, (wide, tall)));
            side_by_side(ui, &notes, picture.as_ref(), tall, &mut part);
        });
        ctx.data_mut(|data| data.insert_temp(chosen, part));
        if response.exit {
            self.whats_new = None;
            ctx.data_mut(|data| { data.remove::<Arc<Notes>>(id); data.remove::<(f32, f32)>(id.with("tall")); data.remove::<usize>(chosen); });
        }
    }
}

/// A part's name, in the player's language where it is one every release has. (The notes themselves are in English.)
fn named(heading: &str) -> String {
    match heading {
        "Added" => t(n("ADDED")).to_string(),
        "Changed" => t(n("CHANGED")).to_string(),
        "Fixed" => t(n("FIXED")).to_string(),
        other => other.to_uppercase(),
    }
}

type Picture = (egui::TextureHandle, f32);

/// Over and under what a release is about.
const AROUND: f32 = 14.0;
/// How wide that is set: as its column is, but for what is free beside the bar.
const ABOUT: f32 = COVER - 20.0;
/// Its picture, by how wide it is.
const SHAPE: f32 = 9.0 / 16.0;

/// The rows of the parts of `notes`: none where there is nothing to choose.
fn rows(notes: &Notes) -> f32 {
    if notes.parts.len() > 1 { ROW * notes.parts.len() as f32 } else { 0.0 }
}

/// How tall the two columns want to be, from the bar over them to the frame under them: the release's with all of its picture,
/// or the longest part of its notes, the entries' column `wide`.
fn wanted(ui: &Ui, notes: &Notes, wide: f32) -> f32 {
    let about = tall(&set(ui, notes, 15.0, ABOUT)) + 2.0 * AROUND + (COVER + space::L) * SHAPE + rows(notes);
    let part = |part: &news::Part| lines(ui, part, space::XL, measure(wide, space::XL)).iter().map(Line::tall).sum::<f32>() + space::XL;
    notes.parts.iter().map(part).fold(about, f32::max) + 2.0 * steel::half(panel::weight())
}

/// The two columns, `wanted` tall where there is room for it: the release at the left, the part of its notes chosen at the
/// right, a bar between them.
fn side_by_side(ui: &mut Ui, notes: &Notes, picture: Option<&Picture>, wanted: f32, part: &mut usize) {
    let free = ui.available_rect_before_wrap();
    let wanted = (wanted + free.height() - panel::body_path(ui, free).height()).ceil();
    let (room, _) = ui.allocate_exact_size(vec2(free.width(), (free.height() - 1.0).min(wanted).max(1.0)), Sense::hover());
    let (mut bays, path) = panel::bays(ui, room);
    let ui = &mut bays;
    let split = room.left() + COVER;
    let half = steel::half(panel::weight());
    // From the foot up: the parts, a row each; what it is about; and the picture, as high as there is room for.
    let rows = Rect::from_min_max(pos2(path.left() + half, path.bottom() - half - rows(notes)), pos2(split - steel::rib_half(panel::weight()), path.bottom() - half));
    let (left, right) = (room.left(), room.left() + ABOUT);
    const LEAST: f32 = 96.0;
    let high = rows.top() - path.top();
    // (Larger than the entries, as far as it leaves the picture some room.)
    let mut about = set(ui, notes, 15.0, ABOUT);
    for size in [14.5, 14.0, 13.5, 13.0] {
        if tall(&about) + 2.0 * AROUND + LEAST <= high { break; }
        about = set(ui, notes, size, ABOUT);
    }
    let words = tall(&about) + 2.0 * AROUND;
    let cover = (high - words).min((split - path.left()) * SHAPE);
    let pictured = cover >= LEAST * 0.6;
    if pictured {
        let frame = Rect::from_min_max(pos2(path.left() + half, path.top() + half), pos2(split - half, path.top() + cover.floor()));
        show_picture(ui, picture, frame);
    }
    let from = path.top() + if pictured { cover } else { 0.0 };
    let words_room = Rect::from_min_max(pos2(left, from + AROUND), pos2(right, rows.top() - AROUND));
    let mut summary = ui.new_child(UiBuilder::new().id_salt("about").max_rect(words_room));
    summary.set_clip_rect(words_room.expand2(vec2(8.0, 4.0)).intersect(ui.clip_rect()));
    about_it(&mut summary, &about);
    for (at, one) in notes.parts.iter().enumerate().filter(|_| rows.height() > 0.0) {
        let row = Rect::from_min_size(rows.min + vec2(0.0, at as f32 * ROW), vec2(rows.width(), ROW));
        if part_row(ui, row, left, right, &named(&one.heading), one.count(), at == *part) { *part = at; }
        if at > 0 { ui.painter().add(metal::seam((row.left() + 6.0..=row.right() - 6.0).into(), row.top())); }
    }
    // The part chosen.
    let entries = Rect::from_min_max(pos2(split + half, path.top() + half), pos2(room.right() + 8.0, path.bottom() - half));
    let mut list = ui.new_child(UiBuilder::new().id_salt(("entries", *part)).max_rect(entries));
    list.set_clip_rect(entries);
    let area = egui::ScrollArea::vertical().id_salt(("entries", *part)).max_height(entries.height()).min_scrolled_height(entries.height()).auto_shrink([false, false]);
    scroll::show(&mut list, area, scroll::Behind::Sheet, |ui| {
        // (Its first line beside the first of what the release is about, where that has no picture over it.)
        ui.add_space(if pictured { space::L } else { AROUND - half });
        show_part(ui, &notes.parts[*part], space::XL);
        ui.add_space(space::S);
    });
    panel::bolted(ui, path, |works| {
        if rows.height() > 0.0 { works.divider_across(rows.top(), path.left(), split); }
        if pictured { works.divider_across(path.top() + cover.floor(), path.left(), split); }
        works.divider(split, path.top(), path.bottom());
    });
}

/// Between two sentences of what a release is about.
const APART: f32 = 7.0;

/// How tall those are together.
fn tall(about: &[Arc<Galley>]) -> f32 {
    about.iter().map(|line| line.size().y).sum::<f32>() + APART * about.len().saturating_sub(1) as f32
}

/// What it is about, its words `size` high and `wide` at most: a sentence under the other, the first over them all.
fn set(ui: &Ui, notes: &Notes, size: f32, wide: f32) -> Vec<Arc<Galley>> {
    let said = notes.summary.iter().flat_map(|words| news::sentences(words));
    said.enumerate().map(|(at, words)| {
        let words = if at == 0 { RichText::new(words).font(strong(size + 1.5)).color(CREAM_BRIGHT) } else { RichText::new(words).font(body(size)).color(TEXT) };
        widgets::wrapped_galley(ui, words, wide)
    }).collect()
}

/// All of it in one column that scrolls.
fn one_under_the_other(ui: &mut Ui, notes: &Notes, picture: Option<&Picture>, part: &mut usize) {
    let wide = ui.available_width();
    // (Its room is there before it is: the words stay where they are as it comes up.)
    if ui.available_height() >= 320.0 {
        let (frame, _) = ui.allocate_exact_size(vec2(wide, (wide * 0.24).clamp(70.0, 150.0).round()), Sense::hover());
        show_picture(ui, picture, frame);
        ui.add_space(space::M);
    }
    let about = set(ui, notes, 14.0, wide);
    about_it(ui, &about);
    if notes.parts.len() > 1 {
        ui.add_space(space::L);
        let names: Vec<String> = notes.parts.iter().map(|one| match one.count() { 0 => named(&one.heading), count => format!("{} · {count}", named(&one.heading)) }).collect();
        let options: Vec<(usize, &str)> = names.iter().enumerate().map(|(at, name)| (at, name.as_str())).collect();
        widgets::segmented_raw_fill(ui, part, &options);
    }
    ui.add_space(space::M);
    if let Some(shown) = notes.parts.get(*part) { show_part(ui, shown, 0.0); }
}

/// The picture in `frame`, come up as far as it has, its edges in the shade of the steel round it.
fn show_picture(ui: &Ui, picture: Option<&Picture>, frame: Rect) {
    let painter = ui.painter().with_clip_rect(frame);
    painter.rect_filled(frame, 0.0, INSET);
    if let Some(picture) = picture { hang(&painter, picture, frame); }
    let mut works = Works::new(ui.ctx(), 1.0);
    works.shade_inside(frame, 16.0, 0.8);
    painter.add(works.done());
}

/// What the release is about, as it is set.
fn about_it(ui: &mut Ui, about: &[Arc<Galley>]) {
    ui.spacing_mut().item_spacing.y = 0.0;
    for (at, words) in about.iter().enumerate() {
        if at > 0 { ui.add_space(APART); }
        let (rect, response) = ui.allocate_exact_size(words.size(), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words.text()));
        ui.painter().galley(rect.min, words.clone(), TEXT);
    }
}

/// A part's row: its name from `left` on and how many entries it has up to `right`, lit from behind where it is the one
/// shown. Whether it was pressed.
fn part_row(ui: &mut Ui, rect: Rect, left: f32, right: f32, name: &str, count: usize, on: bool) -> bool {
    let response = ui.interact(rect, ui.id().with(("part", name)), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, on, format!("{name}, {count}")));
    if response.clicked() { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab); }
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter().with_clip_rect(rect);
    panel::row_state(&painter, rect, on, hot);
    let figure = (count > 0).then(|| widgets::galley(ui, RichText::new(count.to_string()).font(value(15.0)).color(if on { CREAM_BRIGHT } else { STEEL })));
    let room = right - left - figure.as_ref().map_or(0.0, |figure| figure.size().x + 12.0);
    let words = widgets::fitted_galley(ui, |size| RichText::new(name).font(strong(size)), 15.0, room, 0.7);
    metal::embossed(&painter, level_with(&words, left, rect.center().y), words, if on { CREAM_BRIGHT } else if hot { TEXT_BRIGHT } else { TEXT });
    if let Some(figure) = figure { painter.galley(level_with(&figure, right - figure.size().x, rect.center().y), figure, STEEL); }
    widgets::focus_ring(ui, &response, rect.shrink2(vec2(8.0, 3.0)));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A part of the notes, `indent` in from the left, no wider than is good to read.
fn show_part(ui: &mut Ui, part: &news::Part, indent: f32) {
    ui.spacing_mut().item_spacing.y = 0.0;
    for line in lines(ui, part, indent, measure(ui.available_width(), indent)) { line.show(ui); }
}

/// How wide the entries are set in a column `wide`, `indent` in from its left.
fn measure(wide: f32, indent: f32) -> f32 {
    (wide - indent - 6.0).clamp(1.0, MEASURE)
}

/// A heading, a paragraph or an entry as it is set: how far in, its words one under the other and as they are heard, whether
/// a stroke stands before them, and what is free over and under them.
struct Line<'a> { indent: f32, words: Vec<Arc<Galley>>, said: &'a str, mark: bool, over: f32, under: f32 }

/// The lines of a part, `indent` in and `wide` at most.
fn lines<'a>(ui: &Ui, part: &'a news::Part, indent: f32, wide: f32) -> Vec<Line<'a>> {
    let plain = |words: &str, wide: f32| vec![widgets::wrapped_galley(ui, RichText::new(words).font(body(13.5)).color(TEXT), wide)];
    part.blocks.iter().enumerate().map(|(at, block)| match block {
        Block::Heading(words) => {
            let set = widgets::wrapped_galley(ui, RichText::new(words.to_uppercase()).font(strong(12.0)).color(STEEL), wide);
            Line { indent, words: vec![set], said: words, mark: false, over: if at == 0 { 0.0 } else { space::S }, under: space::S }
        }
        Block::Words(words) => Line { indent, words: plain(words, wide), said: words, mark: false, over: 0.0, under: space::M },
        // (Inside another: after a stroke, as it stands.)
        Block::Entry(depth @ 1.., words) => {
            let deep = 18.0 * *depth as f32;
            Line { indent: indent + deep, words: plain(words, (wide - deep).max(1.0)), said: words, mark: true, over: 0.0, under: space::S }
        }
        // (Those inside it close under it.)
        Block::Entry(0, words) => {
            let close = matches!(part.blocks.get(at + 1), Some(Block::Entry(1.., _)));
            Line { indent, words: entry(ui, words, wide), said: words, mark: false, over: 0.0, under: if close { space::S } else { space::L } }
        }
    }).collect()
}

/// An entry as it is set, its first words in letters of steel: a line of their own over the rest, where they are short
/// enough for one; else the rest goes on from them.
fn entry(ui: &Ui, words: &str, wide: f32) -> Vec<Arc<Galley>> {
    let (first, rest) = news::lead(words);
    if !rest.is_empty() && first.chars().count() <= HEADING {
        // (After a colon the rest begins small: here it is a sentence of its own.)
        return vec![
            widgets::wrapped_galley(ui, RichText::new(first).font(strong(14.5)).color(CREAM_BRIGHT), wide),
            widgets::wrapped_galley(ui, RichText::new(sentence(rest)).font(body(13.5)).color(TEXT), wide),
        ];
    }
    let mut job = egui::text::LayoutJob { wrap: egui::text::TextWrapping { max_width: wide, ..Default::default() }, ..Default::default() };
    let split = words.len() - rest.len();
    job.append(&words[..split], 0.0, egui::TextFormat::simple(strong(13.5), CREAM_BRIGHT));
    job.append(&words[split..], 0.0, egui::TextFormat::simple(body(13.5), TEXT));
    vec![ui.painter().layout_job(job)]
}

impl Line<'_> {
    /// Between an entry's first words and the rest of it.
    const APART: f32 = 3.0;

    fn high(&self) -> f32 {
        self.words.iter().map(|words| words.size().y).sum::<f32>() + Self::APART * self.words.len().saturating_sub(1) as f32
    }

    fn tall(&self) -> f32 {
        self.over + self.high() + self.under
    }

    fn show(&self, ui: &mut Ui) {
        ui.add_space(self.over);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), self.high()), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, self.said));
        ui.add_space(self.under);
        if !ui.is_rect_visible(rect) { return; }
        let mut at = rect.min + vec2(self.indent, 0.0);
        if let Some(first) = self.words.first().and_then(|words| words.rows.first()).filter(|_| self.mark) {
            let y = at.y + first.rect().height() * 0.5;
            ui.painter().hline(at.x - 13.0..=at.x - 6.0, y, egui::Stroke::new(1.5, STEEL));
        }
        for words in &self.words {
            ui.painter().galley(at, words.clone(), TEXT);
            at.y += words.size().y + Self::APART;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::driven::Driven;

    const NOTES: &str = "What it is about.\n\n### Added\n- A gate: units walk through it.\n- A bridge.\n\n### Fixed\n- The river runs. It stood still.\n  - At its mouth too.\n";

    fn launcher(name: &str, notes: &str, pixels: egui::Vec2) -> Driven {
        let (mut launcher, ..) = Driven::new(name, &["Kestrel"], pixels);
        launcher.app.whats_new = Some(("9.9.9".into(), notes.into()));
        launcher.settle();
        launcher
    }

    /// Its parts are chosen beside what it is about, each with how many entries it has: the one chosen is shown, and no
    /// other, in a large window as in a small one; left and opened again it begins with the first.
    #[test]
    fn a_releases_notes_are_read_a_part_at_a_time() {
        for (pixels, fixed) in [(vec2(1280.0, 800.0), "FIXED, 1"), (vec2(700.0, 520.0), "FIXED · 1")] {
            let mut launcher = launcher("whats_new_parts", NOTES, pixels);
            let words = |launcher: &Driven| launcher.words.iter().map(|word| word.text.clone()).collect::<Vec<_>>();
            assert!(["What it is about.", "A gate", "Units walk through it.", "A bridge."].iter().all(|words| launcher.says(words)), "{pixels}: {:?}", words(&launcher));
            assert!(!launcher.says("The river runs"), "{pixels}: another part's");
            launcher.click(fixed);
            launcher.settle();
            assert!(["What it is about.", "The river runs", "It stood still.", "At its mouth too."].iter().all(|words| launcher.says(words)), "{pixels}: {:?}", words(&launcher));
            assert!(!launcher.says("A gate"), "{pixels}");
            assert!(launcher.collisions().is_empty(), "{pixels}: {:?}", launcher.collisions());
            launcher.tap(egui::Key::Escape);
            assert!(launcher.app.whats_new.is_none());
            launcher.app.whats_new = Some(("9.9.9".into(), NOTES.into()));
            launcher.settle();
            assert!(launcher.says("A gate") && !launcher.says("The river runs"), "{pixels}: from the first again");
            launcher.done();
        }
    }

    /// Those of a version that is out open in the same dialog, from the update's card.
    #[test]
    fn a_new_versions_notes_open_from_its_card() {
        let (mut launcher, ..) = Driven::new("whats_new_update", &["Kestrel"], vec2(1280.0, 800.0));
        launcher.app.show("update");
        launcher.settle();
        launcher.click("WHAT'S NEW");
        launcher.settle();
        assert!(launcher.says("WHAT'S NEW IN v2.2.0") && launcher.says("THE LAUNCHER"), "{:?}", launcher.words.iter().map(|word| &word.text).collect::<Vec<_>>());
        assert!(!launcher.says("HIGHLIGHTS"), "one part is no choice");
        assert!(launcher.collisions().is_empty(), "{:?}", launcher.collisions());
        launcher.done();
    }

    /// A release of a few entries has a dialog no taller than they are, with all of them in sight; one with more to say has
    /// the window.
    #[test]
    fn a_small_release_has_a_small_dialog() {
        let tall = |launcher: &Driven| launcher.ctx.memory(|memory| memory.area_rect(Id::new("launcher_whats_new"))).map(|area| area.height());
        let small = launcher("whats_new_small", NOTES, vec2(1280.0, 800.0));
        let many: String = (0..60).map(|at| format!("- Entry {at}: a few words on it.\n")).collect();
        let large = launcher("whats_new_large", &format!("What it is about.\n\n### Added\n{many}"), vec2(1280.0, 800.0));
        let (Some(small_one), Some(large_one)) = (tall(&small), tall(&large)) else { panic!("no dialog") };
        assert!(small_one < 560.0 && large_one > 700.0, "{small_one} and {large_one}");
        assert!(small.says("A bridge."), "nothing of it out of sight");
        small.done();
        large.done();
    }

    /// Notes with no parts to them, as an old release's: what they say, and no switch.
    #[test]
    fn notes_of_one_paragraph_are_shown() {
        let launcher = launcher("whats_new_plain", "Notes.", vec2(1280.0, 800.0));
        assert!(launcher.says("Notes."));
        launcher.done();
    }

    /// The notes that ship with this version, in the smallest window and in a large one: nothing lies over anything, and
    /// all of it can be reached.
    #[test]
    fn this_versions_notes_fit_every_window() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../CHANGELOG.md")).expect("the changelog");
        let release = news::newest(&text).expect("a release");
        let notes = news::section(&text, &release.version).expect("its notes");
        for pixels in [vec2(760.0, 480.0), vec2(960.0, 600.0), vec2(1280.0, 800.0), vec2(1920.0, 1080.0)] {
            let launcher = launcher("whats_new_shipped", &notes, pixels);
            assert!(launcher.collisions().is_empty(), "{pixels}: {:?}", launcher.collisions());
            let summary = news::notes(&notes).summary[0].clone();
            assert!(news::sentences(&summary).iter().all(|said| launcher.words.iter().any(|word| word.text == *said)), "{pixels}: what it is about");
            launcher.done();
        }
    }
}
