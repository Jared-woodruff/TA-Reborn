//! Local validation and curated observations have different evidence and never share a
//! certification badge. The complete, copyable report keeps both sources explicit.
//!
//! At its head the mod: its picture, where its check stands and what that counted, each count a way into
//! its findings.
//!
//! OVERVIEW, what a player wants to know first: what the check found, in a word and a
//! sentence; what the mod holds; how TA Reborn plays what it uses of TA's later engines (the build lists of TA 3.1's computer players, the patched
//! engines' taller side panels...); the findings to fix first; what the project saw in play.
//!
//! FINDINGS, what its makers want: what counts at the top (errors, warnings, notes, each a
//! filter with its count), what is inherited from the original game, Reborn or a dependency
//! hidden until asked for, a search, and the findings grouped by what they concern, findings of
//! one kind and one fix told together, each with how to fix it a click away.

use std::collections::BTreeSet;

use ta_ui::tooltip::TooltipExt as _;
use egui::{Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use ta_data::validation::{EngineUse, Issue, Origin, Own, Severity, Status, Support};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal::{self, Slab};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::steel::{self, Lamp};

use super::mod_wall::Seen;
use crate::app::{Action, LauncherApp};
use crate::catalogue::{self, Entry, Fit};
use crate::library::screen::level_with;
use crate::mod_library::Item;
use crate::theme::*;
use crate::validation::{SavedReport, ValidationStatus};
use crate::widgets::{self, ActionButton};

/// Cards a group shows before SHOW ALL.
const GROUP_PREVIEW: usize = 25;
/// Findings of one kind and one fix told together from this many (`family_card`), and how many
/// of them such a card shows until opened.
const FAMILY: usize = 3;
const FAMILY_PREVIEW: usize = 3;
/// The findings OVERVIEW puts first.
const FIX_FIRST: usize = 3;

/// A finding's words in the player's language (a report an older version kept has none: its
/// English then, translated where it is one of the check's own fixed sentences).
fn issue_words(issue: &Issue) -> String {
    if issue.words.is_empty() { t(&issue.message).to_string() } else { issue.words.render(&|text| t(text).to_string()) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ReportTab { Overview, Findings, Review }

/// What the findings concern, in the order the report lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Group { Check, Packaging, Files, Units, Weapons, Features, Maps, Scripts, Models, Animations, Sounds, Menus, Battles, Presentation, Other }

impl Group {
    fn of(issue: &Issue) -> Group {
        let code = issue.code.as_str();
        if code.starts_with("validation.") || code.starts_with("DEPENDENCY") || matches!(code, "MANIFEST_CHANGED" | "BASE_MISSING" | "SOURCE_UNREADABLE" | "BASE_MOUNT" | "BUILTIN_MOUNT" | "MOD_MOUNT") {
            return Group::Check;
        }
        if code.starts_with("packaging.") || code.starts_with("manifest.") { return Group::Packaging; }
        if code.starts_with("presentation.") || code.starts_with("theme.") { return Group::Presentation; }
        if code == "ARCHIVE_UNREADABLE" { return Group::Files; }
        if code.starts_with("render.sprite") { return Group::Animations; }
        if code.starts_with("render.texture") { return Group::Models; }
        // (A mod's scenarios and mutator presets, the battles it sets up; its soundtracks.)
        if code.starts_with("scenario.") || code.starts_with("preset.") { return Group::Battles; }
        if code.starts_with("soundtrack.") { return Group::Sounds; }
        // (What its sides' computer players say, and how.)
        if code.starts_with("chatter.") || code == "side.transmission" { return Group::Menus; }
        match issue.path.split('/').next().unwrap_or("") {
            "units" | "unitpics" => Group::Units,
            "weapons" => Group::Weapons,
            "features" => Group::Features,
            "maps" => Group::Maps,
            "scripts" => Group::Scripts,
            "objects3d" | "textures" => Group::Models,
            "anims" => Group::Animations,
            "sounds" | "music" => Group::Sounds,
            "guis" | "download" => Group::Menus,
            "scenarios" | "mutators" => Group::Battles,
            "chatter" => Group::Menus,
            "gamedata" => match issue.path.as_str() {
                "gamedata/sound.tdf" => Group::Sounds,
                "gamedata/sidedata.tdf" => Group::Menus,
                _ => Group::Units,
            },
            _ if matches!(code, "file.read" | "format.invalid") => Group::Files,
            _ => Group::Other,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Group::Check => n("THE CHECK"),
            Group::Packaging => n("PACKAGING"),
            Group::Files => n("FILES"),
            Group::Units => n("UNITS"),
            Group::Weapons => n("WEAPONS"),
            Group::Features => n("FEATURES"),
            Group::Maps => n("MAPS"),
            Group::Scripts => n("SCRIPTS"),
            Group::Models => n("MODELS & TEXTURES"),
            Group::Animations => n("ANIMATIONS & EFFECTS"),
            Group::Sounds => n("SOUNDS"),
            Group::Menus => n("MENUS & SIDES"),
            Group::Battles => n("SCENARIOS & PRESETS"),
            Group::Presentation => n("PRESENTATION"),
            Group::Other => n("OTHER"),
        }
    }
}

/// Whether two findings are of one kind with one fix (`family_card`): the same check, as grave,
/// as much the mod's, with the same thing to do.
fn alike(a: &Issue, b: &Issue) -> bool {
    a.code == b.code && a.severity == b.severity && a.affects_status == b.affects_status && a.origin == b.origin && a.suggestion == b.suggestion
}

/// A group's findings, those of one kind and one fix together, in the order the first of each
/// kind comes in the report.
fn families<'a>(issues: &[(usize, &'a Issue)]) -> Vec<Vec<(usize, &'a Issue)>> {
    let mut families: Vec<Vec<(usize, &Issue)>> = Vec::new();
    for &(index, issue) in issues {
        match families.iter_mut().find(|family| alike(family[0].1, issue)) {
            Some(family) => family.push((index, issue)),
            None => families.push(vec![(index, issue)]),
        }
    }
    families
}

/// Which findings the report shows: errors, warnings and notes that count, and the inherited.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shown { errors: bool, warnings: bool, notes: bool, inherited: bool }

impl Shown {
    fn shows(&self, issue: &Issue) -> bool {
        if !issue.affects_status { return self.inherited; }
        match issue.severity { Severity::Error => self.errors, Severity::Warning => self.warnings, Severity::Info => self.notes }
    }

    /// Only the findings of one severity that count (a count of OVERVIEW's, pressed).
    fn only(severity: Severity) -> Shown {
        Shown { errors: severity == Severity::Error, warnings: severity == Severity::Warning, notes: severity == Severity::Info, inherited: false }
    }
}

#[derive(Clone)]
struct ReportView {
    tab: ReportTab,
    copied_until: f64,
    shown: Shown,
    search: String,
    /// Groups folded away, and groups shown whole (past GROUP_PREVIEW).
    folded: BTreeSet<Group>,
    whole: BTreeSet<Group>,
    /// Findings (by index) whose fix is open, and families of findings (by their first's index)
    /// opened whole, in the report checked at `checked` (a new report, RUN AGAIN's, closes them:
    /// its findings are others).
    fixes: BTreeSet<usize>,
    opened: BTreeSet<usize>,
    checked: u64,
    /// The findings' scroll back at the top when the tab or the filters change.
    scroll_top: bool,
}

impl ReportView {
    fn new(tab: ReportTab) -> Self {
        Self { tab, copied_until: 0.0, shown: Shown { errors: true, warnings: true, notes: true, inherited: false }, search: String::new(), folded: BTreeSet::new(), whole: BTreeSet::new(), fixes: BTreeSet::new(), opened: BTreeSet::new(), checked: 0, scroll_top: false }
    }

    /// FINDINGS, showing `shown`.
    fn go_to_findings(&mut self, shown: Shown) {
        self.tab = ReportTab::Findings;
        self.shown = shown;
        self.search.clear();
        self.scroll_top = true;
    }
}

pub(super) fn validation_badge(status: &ValidationStatus) -> (&'static str, Color32) {
    match status {
        ValidationStatus::Unknown => (n("NOT CHECKED"), STEEL),
        ValidationStatus::Queued => (n("CHECK QUEUED"), LIVE),
        ValidationStatus::Checking => (n("CHECKING MOD…"), LIVE),
        ValidationStatus::Stale => (n("RECHECK NEEDED"), WARN),
        // (The check could not run: not the mod's errors, which are ERRORS FOUND.)
        ValidationStatus::Failed(_) => (n("CHECK FAILED"), RED),
        ValidationStatus::Ready(Status::Errors) => (n("ERRORS FOUND"), RED),
        ValidationStatus::Ready(Status::Clean) => (n("DATA CHECKS PASSED"), GREEN),
        ValidationStatus::Ready(Status::Issues) => (n("ISSUES FOUND"), WARN),
        ValidationStatus::Ready(Status::Incomplete) => (n("CHECK INCOMPLETE"), WARN),
        ValidationStatus::Ready(Status::Empty) => (n("NOTHING TO CHECK"), STEEL),
    }
}

/// A mod's check in brief, for the library's details: its counts that count, each a lamp and a
/// number, and what it uses of TA's later engines, played and not; a click opens the report.
/// Nothing for a mod not checked yet (its badge says so).
pub(super) fn report_brief(ui: &mut Ui, saved: &SavedReport) -> bool {
    let report = &saved.report;
    let mut open = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 4.0);
        for (label, severity, colour) in [(n("ERRORS"), Severity::Error, RED), (n("WARNINGS"), Severity::Warning, WARN), (n("NOTES"), Severity::Info, SKY)] {
            let count = report.counted(severity);
            if count_lamp(ui, label, count, colour).clicked() { open = true; }
        }
    });
    if report.schema_version >= ENGINE_SCHEMA && !report.engine.is_empty() {
        let played = report.engine.iter().filter(|e| e.support == Support::Played).count();
        let unused = report.engine.len() - played;
        let words = tf("How TA Reborn plays what it uses: as made {played}, not used {unused}", &[("played", &played), ("unused", &unused)]);
        if ui.add(egui::Label::new(RichText::new(words).font(body(12.5)).color(STEEL)).wrap().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { open = true; }
    }
    open
}

/// The validator's schema from which reports tell what a mod uses of TA's later engines
/// (`Report::engine`): an older one's knows nothing of them.
const ENGINE_SCHEMA: u32 = 13;

impl LauncherApp {
    pub(crate) fn mod_report_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.mod_validation.selected.clone() else { return };
        let entry = self.mods.get(&id);
        let reviewed = catalogue::get(&id);
        let name = entry.map(|e| crate::supcom::mod_name(&e.info.manifest))
            .or_else(|| reviewed.map(|e| e.name)).unwrap_or(&id);
        let installed = entry.is_some();
        let status = self.mod_validation.status(&id);
        let report = self.mod_validation.report(&id);
        let progress = self.mod_validation.progress(&id);
        // Why RUN AGAIN cannot be pressed now, if it cannot.
        let blocked = if self.game_running() { Some(t("Wait for the game to close.")) }
            else if self.installer.busy() { Some(t("Wait for the installs to finish.")) }
            else if self.maps.busy() { Some(t("Wait for the map library to finish.")) }
            else if matches!(status, ValidationStatus::Queued | ValidationStatus::Checking) { Some(t("A check is under way.")) }
            else { None };
        // (A capture's: the tab to open, and how far down.)
        let start = self.report_start.take().and_then(|tab| match tab.as_str() {
            "overview" => Some(ReportTab::Overview), "findings" => Some(ReportTab::Findings), "review" => Some(ReportTab::Review), _ => None,
        });
        let shown = Opening { start, scroll: self.capture_scroll };
        let item = Item::of(&self.mods, &id);
        let picture = |ui: &Ui, frame: Rect| if let Some(item) = &item { self.mod_picture(ui, frame, item, &Seen { lit: Some(1.0), ..Seen::small(frame, 0) }); };
        let action = report_dialog(ctx, &id, name, installed, &status, report, reviewed, blocked, progress.as_ref(), shown, item.is_some().then_some(&picture as Picture));
        // A report can contain thousands of diagnostics. Format it only when requested,
        // never during ordinary frames or cursor animation.
        if action.copy {
            ctx.copy_text(copied_report(name, &id, self.mod_validation.text(&id), &status, reviewed));
        }
        if action.close { self.mod_validation.selected = None; }
        if action.validate { self.push(Action::ValidateMod(id)); }
    }
}

fn copied_report(name: &str, id: &str, automatic: Option<String>, status: &ValidationStatus, reviewed: Option<&Entry>) -> String {
    let mut text = automatic.unwrap_or_else(|| {
        format!("TA Reborn mod compatibility report\nMod: {name} ({id})\nAutomated check: not available\n")
    });
    if let ValidationStatus::Failed(error) = status {
        text.push_str(&format!("\nValidation could not complete: {error}\n"));
    }
    if let Some(review) = reviewed { text.push('\n'); text.push_str(&review.review_text()); }
    text
}

#[derive(Default)]
struct ReportAction {
    close: bool, validate: bool, copy: bool,
    #[cfg(test)] rect: Option<Rect>,
}

/// What paints the mod in a frame.
type Picture<'a> = &'a dyn Fn(&Ui, Rect);

/// A capture's way into the report: the tab it opens (`--show mod-report:<id>:findings`), and
/// how far down its body is scrolled (`--scroll`).
#[derive(Clone, Copy, Default)]
struct Opening { start: Option<ReportTab>, scroll: Option<f32> }

#[allow(clippy::too_many_arguments)]
fn report_dialog(ctx: &egui::Context, id: &str, name: &str, installed: bool, status: &ValidationStatus,
    report: Option<&SavedReport>, reviewed: Option<&Entry>, blocked: Option<&str>, progress: Option<&(String, Option<f32>)>, capture: Opening, picture: Option<Picture>) -> ReportAction
{
    let state_id = egui::Id::new(("mod_report_view", id));
    let mut view = ctx.data(|data| data.get_temp::<ReportView>(state_id)).unwrap_or_else(|| ReportView::new(if installed || reviewed.is_none() { ReportTab::Overview } else { ReportTab::Review }));
    if let Some(tab) = capture.start { view.tab = tab; }
    if reviewed.is_none() && view.tab == ReportTab::Review { view.tab = ReportTab::Overview; }
    let mut action = ReportAction::default();
    let title = ta_ui::i18n::upper(name);
    let panel = Panel::new(&title).subtitle("MOD COMPATIBILITY").width((ctx.content_rect().width() - 76.0).clamp(180.0, 800.0))
        .max_height((ctx.content_rect().height() - 30.0).clamp(120.0, 760.0)).exit(Exit::Close);
    let response = ta_ui::panel::modal(ctx, ("mod_compatibility", id), panel, true, |ui| {
        ui.set_min_height(ui.available_height());
        let copied = ctx.input(|i| i.time) < view.copied_until;
        head(ui, picture, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(18.0, 4.0);
                if installed {
                    let (label, colour) = validation_badge(status);
                    stands(ui, label, colour);
                } else {
                    stands(ui, "NOT INSTALLED", STEEL);
                }
                if reviewed.is_some_and(|e| e.fit == Fit::Partly) { stands(ui, "KNOWN GAPS", WARN); }
            });
            if let Some(saved) = report {
                ui.add_space(space::M);
                let kinds = [
                    (Severity::Error, n("ERRORS"), RED, n("Errors in the mod, or caused by it: content the game cannot use")),
                    (Severity::Warning, n("WARNINGS"), WARN, n("Things the game works round, or that show: worth putting right")),
                    (Severity::Info, n("NOTES"), SKY, n("Worth knowing; they do not count against the mod")),
                ];
                let counts = kinds.map(|(severity, label, colour, tip)| Figure { label, count: saved.report.counted(severity) as u64, lamp: Some(colour), tip: Some(tip) });
                if let Some(at) = figures(ui, 26.0, &counts) { view.go_to_findings(Shown::only(kinds[at].0)); }
            }
            ui.add_space(space::M);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
                if copy_report_button(ui, copied).clicked() {
                    action.copy = true;
                    view.copied_until = ctx.input(|i| i.time) + 3.0;
                    ctx.request_repaint_after(std::time::Duration::from_secs(3));
                }
                if installed {
                    let label = if report.is_some() { n("CHECK AGAIN") } else { n("VALIDATE MOD") };
                    let button = ui.add_enabled(blocked.is_none(), ActionButton::primary(label).height(30.0));
                    let button = match blocked { Some(why) => button.on_disabled_hover_text(why), None => button };
                    if button.clicked() { action.validate = true; }
                }
            });
        });
        let before = view.tab;
        let mut tabs = vec![(ReportTab::Overview, n("OVERVIEW")), (ReportTab::Findings, n("FINDINGS"))];
        if reviewed.is_some() { tabs.push((ReportTab::Review, n("PROJECT REVIEW"))); }
        widgets::segmented(ui, &mut view.tab, &tabs);
        if view.tab != before { view.scroll_top = true; }
        ui.add_space(7.0);
        // The filters and the search stay above the findings as they scroll.
        if view.tab == ReportTab::Findings && let Some(saved) = report && !saved.report.issues.is_empty() {
            let shown = (view.shown, view.search.clone());
            filters(ui, id, &saved.report.issues, &mut view);
            if shown != (view.shown, view.search.clone()) { view.scroll_top = true; }
        }
        let room = ui.available_height().max(32.0);
        let mut area = egui::ScrollArea::vertical().id_salt(("mod_report_body", id, view.tab))
            .max_height(room).min_scrolled_height(0.0).auto_shrink([false, false]);
        if std::mem::take(&mut view.scroll_top) { area = area.vertical_scroll_offset(0.0); }
        if let Some(offset) = capture.scroll { area = area.vertical_scroll_offset(offset); }
        ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
            ui.set_min_width(ui.available_width());
            match view.tab {
                ReportTab::Overview => overview(ui, installed, status, report, progress, reviewed, &mut view),
                ReportTab::Findings => findings(ui, installed, status, report, progress, &mut view),
                ReportTab::Review => if let Some(entry) = reviewed { project_review(ui, entry); },
            }
        });
    });
    action.close = response.exit;
    #[cfg(test)] { action.rect = Some(response.rect); }
    ctx.data_mut(|data| data.insert_temp(state_id, view));
    action
}

/// The head of a report: the mod's picture in a bay from bar to bar, where there is room for one, and beside it what `add`
/// says of it.
fn head(ui: &mut Ui, picture: Option<Picture>, add: impl FnOnce(&mut Ui)) {
    let body = ui.available_rect_before_wrap();
    let (mut bays, path) = panel::bays(ui, body);
    let wide = (body.width() * 0.34).min(260.0).round();
    let picture = picture.filter(|_| wide >= 140.0);
    let left = if picture.is_some() { path.left() + wide + space::XL } else { body.left() };
    let mut words = bays.new_child(UiBuilder::new().id_salt("said").max_rect(Rect::from_min_max(pos2(left, body.top() + 2.0), body.max)));
    add(&mut words);
    let foot = (words.min_rect().bottom() + space::L).round();
    let bay = Rect::from_min_max(path.min, pos2(path.left() + wide, foot));
    if let Some(paint) = picture { paint(&bays, panel::seen_of(bay)); }
    panel::bolted(&bays, path, |works| {
        if picture.is_some() {
            works.shade_inside(panel::seen_of(bay), 14.0, 0.8);
            works.divider(bay.right(), bay.top(), foot);
        }
        works.divider_across(foot, path.left(), path.right());
    });
    ui.allocate_rect(Rect::from_min_max(body.min, pos2(body.right(), foot + space::S)), Sense::hover());
}

/// How something of the mod's stands, by its lamp (dark where that is neither good nor bad).
fn stands(ui: &mut Ui, label: &str, colour: Color32) {
    let words = widgets::galley(ui, RichText::new(t(label)).font(strong(13.5)).color(colour));
    let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 15.0, words.size().y.max(18.0)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, t(label)));
    let middle = rect.center().y;
    steel::lamp(ui.painter(), pos2(rect.left() + 4.0, middle), 14.0, Lamp::told(colour), if colour == STEEL { 0.0 } else { 1.0 });
    ui.painter().galley(level_with(&words, rect.left() + 15.0, middle), words, colour);
}

/// A figure and what it counts: with a lamp, alight where there is any of it; with a `tip`, a way to what it counted.
struct Figure<'a> { label: &'a str, count: u64, lamp: Option<Color32>, tip: Option<&'a str> }

/// Figures `size` high side by side, each over its word, an upright between two; on as many lines as they take. Which of
/// them was pressed.
fn figures(ui: &mut Ui, size: f32, them: &[Figure<'_>]) -> Option<usize> {
    const APART: f32 = 32.0;
    const LAMP: f32 = 15.0;
    const UNDER: f32 = 6.0;
    let set: Vec<_> = them.iter().map(|one| {
        let some = one.count > 0 || one.lamp.is_none();
        let figure = widgets::galley(ui, RichText::new(grouped(one.count)).font(display(size)).color(if some { CREAM_BRIGHT } else { STEEL }));
        let word = widgets::galley(ui, RichText::new(t(one.label)).font(strong(11.0)).color(STEEL));
        (figure, word, if one.lamp.is_some() { LAMP } else { 0.0 })
    }).collect();
    // (As high as their capitals: what is over and under those is no part of them.)
    let band = |galley: &egui::Galley| { let (top, foot) = metal::cap_band(galley); foot - top };
    let high = set.iter().map(|(figure, ..)| band(figure)).fold(0.0, f32::max);
    let line = high + UNDER + set.iter().map(|(_, word, _)| band(word)).fold(0.0, f32::max);
    let room = ui.available_width();
    let (mut x, mut y, mut at) = (0.0, 0.0, Vec::new());
    for (figure, word, lamp) in &set {
        let wide = lamp + figure.size().x.max(word.size().x);
        if x > 0.0 && x + wide > room { (x, y) = (0.0, y + line + 18.0); }
        at.push(Rect::from_min_size(pos2(x, y), vec2(wide, line)));
        x += wide + APART;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(room, y + line), Sense::hover());
    let mut pressed = None;
    for (at, ((one, cell), (figure, word, lamp))) in them.iter().zip(&at).zip(set).enumerate() {
        let cell = cell.translate(rect.min.to_vec2());
        ta_ui::scroll::keep_together(ui, cell.expand(4.0));
        let response = ui.interact(cell.expand2(vec2(10.0, 7.0)), ui.id().with(("figure", one.label)), if one.tip.is_some() { Sense::click() } else { Sense::hover() });
        let words = format!("{} {}", t(one.label), grouped(one.count));
        response.widget_info(|| egui::WidgetInfo::labeled(if one.tip.is_some() { egui::WidgetType::Button } else { egui::WidgetType::Label }, true, &words));
        let painter = ui.painter();
        if one.tip.is_some() && (response.hovered() || response.has_focus()) { panel::row_state(painter, response.rect, false, true); }
        if cell.left() > rect.left() + 1.0 { painter.add(metal::seam_down(cell.left() - APART / 2.0, (cell.top() - 2.0..=cell.bottom() + 2.0).into())); }
        if let Some(colour) = one.lamp { steel::lamp(painter, pos2(cell.left() + 4.0, cell.top() + high / 2.0), (high + 2.0).round(), Lamp::told(colour), if one.count > 0 { 1.0 } else { 0.0 }); }
        let x = cell.left() + lamp;
        painter.galley(pos2(x, cell.top() - metal::cap_band(&figure).0), figure, CREAM_BRIGHT);
        painter.galley(pos2(x, cell.top() + high + UNDER - metal::cap_band(&word).0), word, STEEL);
        if let Some(tip) = one.tip {
            widgets::focus_ring(ui, &response, response.rect);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t(tip)).clicked() { pressed = Some(at); }
        }
    }
    pressed
}

/// A line of one of the report's lists: a lamp, and beside it what `add` says, in lines of `high` at first; a seam over it
/// unless it is the list's `first`.
fn told(ui: &mut Ui, first: bool, (lamp, lit): (Lamp, bool), high: f32, add: impl FnOnce(&mut Ui)) {
    if !first {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().add(metal::seam(rect.x_range(), rect.top()));
    }
    ui.add_space(5.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 9.0;
        let (rect, _) = ui.allocate_exact_size(vec2(8.0, high), Sense::hover());
        steel::lamp(ui.painter(), rect.center(), 13.0, lamp, if lit { 1.0 } else { 0.0 });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 3.0);
            // (Words in a row are as high as they are: level with the lamp, and their second line no farther than any other's.)
            ui.spacing_mut().interact_size.y = high;
            add(ui);
        });
    });
    ui.add_space(5.0);
}

/// A word before what it is said of, in small capitals.
fn word(ui: &mut Ui, label: &str, colour: Color32) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(t(label)).font(strong(11.5)).color(colour)))
}

fn copy_report_button(ui: &mut Ui, copied: bool) -> egui::Response {
    // Feedback must not move RUN AGAIN onto a different row in compact translations.
    let width = [t("COPY FULL REPORT"), t("COPIED")].into_iter().map(|label| {
        widgets::galley(ui, RichText::new(label).font(strong(13.5))).size().x + 30.0
    }).fold(72.0, f32::max);
    ui.add(ActionButton::secondary(if copied { "COPIED" } else { "COPY FULL REPORT" }).height(30.0).min_width(width))
}

/// A sentence of the report, with no word alone on its last line ("sounds." was, in the
/// overview of a mod with nothing to check, at the smallest window).
fn wrapped(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    widgets::pretty_label(ui, RichText::new(text.into()).color(color));
}

/// The filters (each a lamp, its name and how many) and the search.
fn filters(ui: &mut Ui, id: &str, issues: &[Issue], view: &mut ReportView) {
    let count = |severity: Severity| issues.iter().filter(|i| i.affects_status && i.severity == severity).count();
    let inherited = issues.iter().filter(|i| !i.affects_status).count();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let shown = &mut view.shown;
        filter_chip(ui, n("ERRORS"), count(Severity::Error), RED, &mut shown.errors).hover_tip(t("Errors in the mod, or caused by it: content the game cannot use"));
        filter_chip(ui, n("WARNINGS"), count(Severity::Warning), WARN, &mut shown.warnings).hover_tip(t("Things the game works round, or that show: worth putting right"));
        filter_chip(ui, n("NOTES"), count(Severity::Info), SKY, &mut shown.notes).hover_tip(t("Worth knowing; they do not count against the mod"));
        if inherited > 0 {
            filter_chip(ui, n("INHERITED"), inherited, STEEL, &mut shown.inherited).hover_tip(t("Findings in the original game, Reborn or a dependency that are there without this mod: not its doing"));
        }
        let width = ui.available_width().clamp(140.0, 260.0);
        crate::library::search(ui, &mut view.search, egui::Id::new(("mod_report_search", id)), t("Search findings…"), width, false);
    });
    ui.add_space(4.0);
}

/// A filter: a slot with a lamp lit while its findings show, its name and how many.
fn filter_chip(ui: &mut Ui, label: &str, count: usize, color: Color32, on: &mut bool) -> egui::Response {
    let words = format!("{}  {}", t(label), grouped(count as u64));
    let text = widgets::galley(ui, RichText::new(&words).font(strong(12.0)));
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 36.0, 26.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, &words));
    if response.clicked() {
        *on = !*on;
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    let hot = if response.hovered() { 1.0 } else { 0.0 };
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), rect, Slab::Plate, hot, false));
    steel::lamp(painter, pos2(rect.min.x + 14.0, rect.center().y), 13.0, Lamp::told(color), if *on { 1.0 } else { 0.0 });
    let ink = if *on { Slab::Plate.text(hot) } else { widgets::RESTING.lerp_to_gamma(Slab::Plate.text(0.0), hot) };
    metal::slab_text(painter, pos2(rect.min.x + 25.0 + text.size().x / 2.0, rect.center().y), text, ink, false);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A count of the findings that count, in the library's details: a lamp, lit where there are any, its name
/// and the number after it (as FINDINGS' filters have them: "ERRORS 1", never "1 ERRORS"), a way into them.
fn count_lamp(ui: &mut Ui, label: &str, count: usize, color: Color32) -> egui::Response {
    const LAMP: f32 = 13.0;
    let number = widgets::galley(ui, RichText::new(grouped(count as u64)).font(strong(14.0)).color(if count > 0 { TEXT_BRIGHT } else { STEEL }));
    let word = widgets::galley(ui, RichText::new(t(label)).font(strong(10.5)).color(STEEL));
    let size = vec2(LAMP + word.size().x + 6.0 + number.size().x + 4.0, number.size().y.max(word.size().y) + 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let words = format!("{} {}", t(label), grouped(count as u64));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &words));
    // (Whole at a list's edge or not at all, the plate it has under the pointer counted in.)
    ta_ui::scroll::keep_together(ui, rect.expand(2.0));
    let (painter, middle) = (ui.painter(), rect.center().y);
    if response.hovered() { painter.rect_filled(rect.expand(2.0), CornerRadius::ZERO, Color32::from_white_alpha(8)); }
    steel::lamp(painter, pos2(rect.min.x + 3.5, middle), 12.0, Lamp::told(color), if count > 0 { 1.0 } else { 0.0 });
    let after = rect.min.x + LAMP + word.size().x + 6.0;
    painter.galley(level_with(&word, rect.min.x + LAMP, middle), word, STEEL);
    painter.galley(level_with(&number, after, middle), number, TEXT_BRIGHT);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Where the check stands, above OVERVIEW and FINDINGS alike: under way (with how far), waiting,
/// out of date, failed, or not run.
fn status_note(ui: &mut Ui, installed: bool, status: &ValidationStatus, progress: Option<&(String, Option<f32>)>) {
    match status {
        ValidationStatus::Checking => {
            wrapped(ui, t("Checking mod files in the background. You can close this report and keep using the launcher."), TEXT);
            match progress {
                Some((text, Some(fraction))) => {
                    wrapped(ui, text, STEEL);
                    let width = ui.available_width();
                    ta_ui::panel::progress_bar(ui, *fraction, width);
                }
                Some((text, None)) => { wrapped(ui, text, STEEL); ta_ui::panel::busy_bar(ui); }
                None => { ta_ui::panel::busy_bar(ui); }
            }
            ui.add_space(8.0);
        }
        ValidationStatus::Queued => wrapped(ui, t("Waiting for background validation."), TEXT),
        ValidationStatus::Stale => wrapped(ui, t("This saved report is out of date. Run validation again for the current files and Reborn version."), WARN),
        ValidationStatus::Failed(error) => wrapped(ui, tf("Validation could not complete: {error}", &[("error", &t(error))]), RED),
        ValidationStatus::Unknown => wrapped(ui, if installed { t("No local check yet. Choose VALIDATE MOD to check this installation.") }
            else { t("Install this mod to validate its files. The project review is available before installation.") }, TEXT),
        ValidationStatus::Ready(_) => {}
    }
}

/// OVERVIEW: what the check found, what the mod holds, how TA Reborn plays what it uses of TA's
/// later engines, the findings to fix first, what the project saw in play, and what was checked.
#[allow(clippy::too_many_arguments)]
fn overview(ui: &mut Ui, installed: bool, status: &ValidationStatus, saved: Option<&SavedReport>, progress: Option<&(String, Option<f32>)>, reviewed: Option<&Entry>, view: &mut ReportView) {
    status_note(ui, installed, status, progress);
    match saved {
        Some(saved) => {
            verdict(ui, saved);
            if let Some(own) = &saved.report.counts.own { holds(ui, own); }
            how_it_plays(ui, saved);
            fix_first(ui, saved, view);
        }
        None => {
            ui.add_space(6.0);
            wrapped(ui, t("Checks installed data, references and asset limits. It does not certify gameplay, balance, multiplayer or visual quality."), STEEL);
        }
    }
    if let Some(entry) = reviewed { review_summary(ui, entry, view); }
    if let Some(saved) = saved { checked(ui, saved); }
}

/// A heading of OVERVIEW's.
fn section(ui: &mut Ui, title: &str) {
    ui.add_space(14.0);
    ui.label(widgets::caption(title));
    ui.add_space(2.0);
}

/// What the check found, in a word and a sentence.
fn verdict(ui: &mut Ui, saved: &SavedReport) {
    let (title, words) = match saved.report.status() {
        Status::Errors => (n("Errors to put right"), n("Errors are things the game cannot use as the mod means them, such as a unit's missing weapon or a model that does not read: it does without them. FINDINGS lists each, with how to fix it.")),
        Status::Issues => (n("Warnings to look at"), n("Warnings are things the game works round, or that show in play: worth putting right, though nothing is left out for them. FINDINGS lists each, with how to fix it.")),
        Status::Clean => (n("No problems found"), n("Nothing the checks read in the mod's files is missing, broken or out of reach.")),
        Status::Empty => (n("Nothing for the data checks"), n("The mod holds nothing the data checks read: no units, weapons, features, maps, models, scripts, animations or sounds.")),
        Status::Incomplete => (n("The check did not finish"), n("It stopped before it covered every file: FINDINGS says why. What it found so far is listed.")),
    };
    ui.add(egui::Label::new(RichText::new(t(title)).font(strong(17.0)).color(CREAM_BRIGHT)).wrap());
    wrapped(ui, t(words), TEXT);
}

/// What the project saw of a reviewed release in play, in a sentence, and its colour.
fn seen_in_play(entry: &Entry) -> (&'static str, Color32) {
    match entry.fit {
        Fit::Plays => (n("Seen in play: it installs and loads, and the computer players build and fight with it."), GREEN),
        Fit::Partly => (n("Seen in play: it plays, with the gaps the review lists."), WARN),
        Fit::Unverified | Fit::NoFile => (n("Gameplay compatibility has not been verified for this release."), STEEL),
    }
}

/// What the mod holds of its own: a figure for each kind it has.
fn holds(ui: &mut Ui, own: &Own) {
    section(ui, "IN THIS MOD");
    ui.add_space(4.0);
    // (Its files the checks read: a mod's music and pictures are not.)
    let kinds = [(n("UNITS"), own.units), (n("WEAPONS"), own.weapons), (n("FEATURES"), own.features), (n("MAPS"), own.maps), (n("SOUNDS"), own.sounds), (n("LANGUAGES"), own.translations.len() as u64), (n("COMPUTER PLAYERS"), own.computer_players), (n("FILES CHECKED"), own.files)];
    let holds: Vec<Figure> = kinds.into_iter().filter(|&(label, count)| count > 0 || label == "FILES CHECKED").map(|(label, count)| Figure { label, count, lamp: None, tip: None }).collect();
    figures(ui, 22.0, &holds);
    // (Its translations of the game's text: how many strings each language has.)
    if !own.translations.is_empty() {
        let languages: Vec<String> = own.translations.iter().map(|each| format!("{} ({})", each.language, grouped(each.strings))).collect();
        ui.add_space(6.0);
        wrapped(ui, tf("Its translations of the game's text, strings by language: {languages}", &[("languages", &languages.join(", "))]), STEEL);
    }
}

/// How TA Reborn plays what the mod uses of TA's later engines: each thing a lamp, PLAYED or
/// NOT USED, what the mod has, and how the game plays it.
fn how_it_plays(ui: &mut Ui, saved: &SavedReport) {
    section(ui, "HOW TA REBORN PLAYS IT");
    if saved.report.schema_version < ENGINE_SCHEMA {
        wrapped(ui, t("CHECK AGAIN to see how TA Reborn plays what the mod uses."), STEEL);
        return;
    }
    if saved.report.engine.is_empty() {
        wrapped(ui, t("The check found nothing in it made for TA's later engines, or that TA Reborn plays its own way."), STEEL);
        return;
    }
    for (at, used) in saved.report.engine.iter().enumerate() { engine_row(ui, at == 0, used); }
}

/// One thing the mod uses: a lamp, what it has, and how the game plays it.
fn engine_row(ui: &mut Ui, first: bool, used: &EngineUse) {
    let (label, colour) = match used.support { Support::Played => (n("PLAYED"), GREEN), Support::Unused => (n("NOT USED"), STEEL) };
    let words = if used.words.is_empty() { t(&used.message).to_string() } else { used.words.render(&|text| t(text).to_string()) };
    told(ui, first, (Lamp::Green, used.support == Support::Played), 18.0, |ui| {
        ui.horizontal_wrapped(|ui| {
            word(ui, label, colour);
            ui.add(egui::Label::new(RichText::new(words).color(TEXT)).wrap());
        });
        ui.add(egui::Label::new(RichText::new(t(&used.how)).font(body(12.5)).color(STEEL)).wrap());
    });
}

/// The findings to fix first (the gravest that count), and a way to all of them.
fn fix_first(ui: &mut Ui, saved: &SavedReport, view: &mut ReportView) {
    let first: Vec<&Issue> = saved.report.issues.iter().filter(|i| i.affects_status && i.severity != Severity::Info).take(FIX_FIRST).collect();
    if first.is_empty() { return; }
    section(ui, "FIX FIRST");
    for (at, issue) in first.into_iter().enumerate() {
        told(ui, at == 0, (Lamp::told(colour_of(issue)), true), 18.0, |ui| {
            ui.add(egui::Label::new(RichText::new(issue_words(issue)).color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(place(issue)).font(mono(11.5)).color(STEEL_DIM)).wrap());
        });
    }
    let counted = saved.report.issues.iter().filter(|i| i.affects_status).count();
    ui.add_space(6.0);
    let label = if counted == 1 { t("SEE IT IN FINDINGS").to_string() } else { tf("SEE ALL {n} FINDINGS", &[("n", &grouped(counted as u64))]) };
    if ui.add(ActionButton::secondary(&label).height(28.0)).clicked() {
        view.go_to_findings(Shown { errors: true, warnings: true, notes: true, inherited: false });
    }
}

/// What the project saw of the mod in play, in a sentence, and a way to the review.
fn review_summary(ui: &mut Ui, entry: &Entry, view: &mut ReportView) {
    section(ui, "PROJECT REVIEW");
    let version = entry.release().version;
    let version = if version.is_empty() { t("Unknown").to_string() } else { version.to_string() };
    let (words, colour) = seen_in_play(entry);
    told(ui, true, (Lamp::told(colour), colour != STEEL), 18.0, |ui| wrapped(ui, t(words), colour));
    let gaps = entry.review_issues().len();
    let line = if gaps > 0 { tf("Reviewed release: {version} · known gaps: {n}", &[("version", &version), ("n", &gaps)]) } else { tf("Reviewed release: {version}", &[("version", &version)]) };
    wrapped(ui, line, STEEL);
    ui.add_space(4.0);
    if widgets::text_link(ui, "READ THE REVIEW").clicked() {
        view.tab = ReportTab::Review;
        view.scroll_top = true;
    }
}

/// Which version was checked, when, with which Reborn, over what, and what the check claims.
fn checked(ui: &mut Ui, saved: &SavedReport) {
    ui.add_space(14.0);
    ta_ui::panel::rule(ui);
    let version = if saved.version.is_empty() { t("Unknown").to_string() } else { saved.version.clone() };
    let when = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(saved.checked_unix)).map_or(String::new(), crate::battles::age);
    wrapped(ui, tf("Version {version} · checked {when} · Reborn {reborn}", &[("version", &version), ("when", &when), ("reborn", &saved.reborn_version)]), STEEL_DIM);
    scope(ui, saved);
    wrapped(ui, t("Checks installed data, references and asset limits. It does not certify gameplay, balance, multiplayer or visual quality."), STEEL_DIM);
}

/// FINDINGS: each finding that counts (and the inherited, asked for), grouped by what it
/// concerns, those of one kind and one fix told together.
fn findings(ui: &mut Ui, installed: bool, status: &ValidationStatus, saved: Option<&SavedReport>, progress: Option<&(String, Option<f32>)>, view: &mut ReportView) {
    status_note(ui, installed, status, progress);
    let Some(saved) = saved else {
        ui.add_space(6.0);
        wrapped(ui, t("Checks installed data, references and asset limits. It does not certify gameplay, balance, multiplayer or visual quality."), STEEL);
        return;
    };
    if view.checked != saved.checked_unix {
        view.checked = saved.checked_unix;
        view.fixes.clear();
        view.opened.clear();
    }
    if !saved.report.complete { wrapped(ui, t("The check did not cover every file. See the findings below before relying on this result."), WARN); }
    // (Clean: nothing that counts, the original game's findings hidden. Every report holds
    // some of those, so "no findings match" would greet every clean mod.)
    if saved.report.complete && !saved.report.issues.iter().any(|i| i.affects_status) && !view.shown.inherited {
        ui.add_space(12.0);
        wrapped(ui, t("No issues found by these data checks. Review known gameplay and rendering observations separately."), GREEN);
        hidden(ui, saved, view);
        return;
    }
    // The findings shown, by group, in the report's order within each.
    let search = view.search.trim().to_lowercase();
    let mut groups: std::collections::BTreeMap<Group, Vec<(usize, &Issue)>> = std::collections::BTreeMap::new();
    for (index, issue) in saved.report.issues.iter().enumerate() {
        if !view.shown.shows(issue) { continue; }
        if !search.is_empty() && ![&issue_words(issue), &issue.message, &issue.path, &issue.code, &issue.source].iter().any(|s| s.to_lowercase().contains(&search)) { continue; }
        groups.entry(Group::of(issue)).or_default().push((index, issue));
    }
    if groups.is_empty() {
        ui.add_space(10.0);
        wrapped(ui, t("No findings match the filters or the search."), STEEL);
        hidden(ui, saved, view);
        return;
    }
    for (group, issues) in groups {
        ui.add_space(8.0);
        let folded = view.folded.contains(&group);
        if group_header(ui, group, issues.len(), folded).clicked() {
            if folded { view.folded.remove(&group); } else { view.folded.insert(group); }
        }
        if folded { continue; }
        // (Each card one finding, or several of one kind and one fix.)
        let mut cards: Vec<Vec<(usize, &Issue)>> = Vec::new();
        for family in families(&issues) {
            if family.len() >= FAMILY { cards.push(family); } else { cards.extend(family.into_iter().map(|finding| vec![finding])); }
        }
        let whole = view.whole.contains(&group) || cards.len() <= GROUP_PREVIEW + 5;
        let shown = if whole { cards.len() } else { GROUP_PREVIEW };
        for (at, card) in cards.iter().take(shown).enumerate() {
            let first = card[0].0;
            let open = view.fixes.contains(&first);
            let (fix, all) = match card.as_slice() {
                [(_, issue)] => (issue_card(ui, at == 0, issue, open), false),
                family => family_card(ui, at == 0, family, open, view.opened.contains(&first)),
            };
            if fix { if open { view.fixes.remove(&first); } else { view.fixes.insert(first); } }
            if all { if view.opened.contains(&first) { view.opened.remove(&first); } else { view.opened.insert(first); } }
        }
        if !whole {
            ui.add_space(4.0);
            let label = tf("SHOW ALL {n}", &[("n", &grouped(cards.len() as u64))]);
            if ui.add(ActionButton::secondary(&label).height(26.0)).clicked() { view.whole.insert(group); }
        }
    }
    hidden(ui, saved, view);
}

/// Under the findings: what the filters hide, and what the check claims.
fn hidden(ui: &mut Ui, saved: &SavedReport, view: &ReportView) {
    ui.add_space(14.0);
    ta_ui::panel::rule(ui);
    let hidden = saved.report.issues.iter().filter(|i| !i.affects_status).count();
    if !view.shown.inherited && hidden > 0 {
        wrapped(ui, tf("{n} findings in the original game, Reborn or a dependency are there without this mod too, and hidden: INHERITED shows them.", &[("n", &grouped(hidden as u64))]), STEEL_DIM);
    }
    wrapped(ui, t("Checks installed data, references and asset limits. It does not certify gameplay, balance, multiplayer or visual quality."), STEEL_DIM);
}

/// What the check covered: the layers, and the mod's own files and what it was checked with.
fn scope(ui: &mut Ui, saved: &SavedReport) {
    let counts = &saved.report.counts;
    let layers: Vec<String> = saved.scope.iter().map(|layer| scope_label(layer)).collect();
    wrapped(ui, tf("Scope: {layers}", &[("layers", &layers.join(" → "))]), STEEL_DIM);
    // (The mod's own, and what it was checked with: the original game's files are most of them.)
    match &counts.own {
        Some(own) => {
            wrapped(ui, tf("This mod: {files} files checked · {units} units · {maps} maps · {sounds} sounds", &[("files", &grouped(own.files)), ("units", &grouped(own.units)), ("maps", &grouped(own.maps)), ("sounds", &grouped(own.sounds))]), STEEL_DIM);
            wrapped(ui, tf("Checked with what it plays over: {files} files", &[("files", &grouped(counts.files_checked))]), STEEL_DIM);
        }
        None => wrapped(ui, tf("{files} files · {units} units · {maps} maps · {sounds} sounds", &[("files", &grouped(counts.files_checked)), ("units", &grouped(counts.units)), ("maps", &grouped(counts.maps)), ("sounds", &grouped(counts.sounds))]), STEEL_DIM),
    }
}

/// A layer of a report's scope as the reader reads it: the original game's and TA Reborn's own
/// (kept in English in the report, which is shared), the mods' by their names.
fn scope_label(layer: &str) -> String {
    match layer {
        "Original game" => t("Base game").to_string(),
        "Reborn built-in content" => "TA Reborn".to_string(),
        other => other.to_string(),
    }
}

/// A group's heading: folded or open, its title and how many findings it shows.
fn group_header(ui: &mut Ui, group: Group, count: usize, folded: bool) -> egui::Response {
    let title = format!("{}  ·  {}", t(group.title()), grouped(count as u64));
    let text = widgets::galley(ui, RichText::new(&title).font(strong(12.5)).color(TEXT_BRIGHT));
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, !folded, &title));
    // (As one at the list's edge, the plate it has under the pointer or not.)
    ta_ui::scroll::keep_together(ui, rect);
    let painter = ui.painter();
    if response.hovered() { painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_white_alpha(6)); }
    // A chevron, down while open.
    let c = pos2(rect.min.x + 8.0, rect.center().y);
    let points = if folded { vec![c + vec2(-2.5, -4.5), c + vec2(2.5, 0.0), c + vec2(-2.5, 4.5)] } else { vec![c + vec2(-4.5, -2.5), c + vec2(0.0, 2.5), c + vec2(4.5, -2.5)] };
    painter.add(egui::Shape::line(points, Stroke::new(1.8, CREAM)));
    // A rule from the title to the edge.
    let rule = rect.min.x + 28.0 + text.size().x;
    painter.galley(pos2(rect.min.x + 20.0, rect.center().y - text.size().y / 2.0), text, TEXT_BRIGHT);
    if rule < rect.max.x { painter.hline(rule..=rect.max.x, rect.center().y, Stroke::new(1.0, LINE)); }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A finding's colour: its severity's where it counts, steel where it is inherited.
fn colour_of(issue: &Issue) -> Color32 {
    if !issue.affects_status { STEEL } else { match issue.severity { Severity::Error => RED, Severity::Warning => WARN, Severity::Info => SKY } }
}

/// Where a finding is: its file, its line, the archive it came from; its code for searching.
fn place(issue: &Issue) -> String {
    let mut place = Vec::new();
    if !issue.path.is_empty() { place.push(issue.path.clone()); }
    if let Some(line) = issue.line { place.push(tf("line {n}", &[("n", &line)])); }
    if !issue.source.is_empty() { place.push(tf("in {archive}", &[("archive", &issue.source)])); }
    place.push(issue.code.clone());
    place.join("  ·  ")
}

/// A finding's severity in a word, and whose doing it is where it is not the mod's own.
fn severity_words(ui: &mut Ui, issue: &Issue) {
    word(ui, match issue.severity { Severity::Error => n("ERROR"), Severity::Warning => n("WARNING"), Severity::Info => n("NOTE") }, colour_of(issue));
    match issue.origin {
        Origin::Caused => { word(ui, n("CAUSED BY THIS MOD"), RED).hover_tip(t("In a file this mod does not provide, and only there with the mod: it changes something this file relies on.")); }
        Origin::Inherited => { word(ui, "INHERITED", STEEL).hover_tip(t("There without this mod too: the original game's, Reborn's or a dependency's, and not counted against this mod.")); }
        Origin::Mod => {}
    }
}

/// HOW TO FIX, or HIDE THE FIX once open: whether it was pressed.
fn fix_link(ui: &mut Ui, open: bool) -> bool {
    let label = if open { t("HIDE THE FIX") } else { t("HOW TO FIX") };
    ui.add(egui::Label::new(RichText::new(label).font(strong(11.0)).color(CREAM)).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The lamp a finding has: in its severity's colour, dark where it is inherited.
fn lamp_of(issue: &Issue) -> (Lamp, bool) {
    (Lamp::told(colour_of(issue)), issue.affects_status)
}

/// One finding: its severity's lamp and word with the message, where it is (file, line,
/// archive) and HOW TO FIX, opened on a click. Returns whether the fix was toggled.
fn issue_card(ui: &mut Ui, first: bool, issue: &Issue, open: bool) -> bool {
    let mut toggled = false;
    told(ui, first, lamp_of(issue), 18.0, |ui| {
        ui.horizontal_wrapped(|ui| {
            severity_words(ui, issue);
            ui.add(egui::Label::new(RichText::new(issue_words(issue)).color(if issue.affects_status { TEXT } else { STEEL })).wrap());
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.add(egui::Label::new(RichText::new(place(issue)).font(mono(11.5)).color(STEEL_DIM)).wrap());
            if !issue.suggestion.is_empty() && fix_link(ui, open) { toggled = true; }
        });
        if open && !issue.suggestion.is_empty() { wrapped(ui, t(&issue.suggestion), CREAM); }
    });
    toggled
}

/// Findings of one kind and one fix, told together: the severity's lamp and word, how many, each
/// finding's words and where it is (the first few, or all once opened), and the fix they share.
/// Returns whether the fix, and whether the whole list, was toggled.
fn family_card(ui: &mut Ui, top: bool, family: &[(usize, &Issue)], open: bool, all: bool) -> (bool, bool) {
    let first = family[0].1;
    let (mut fix, mut whole) = (false, false);
    told(ui, top, lamp_of(first), 18.0, |ui| {
        ui.horizontal_wrapped(|ui| {
            severity_words(ui, first);
            word(ui, &tf("{n} OF ONE KIND", &[("n", &grouped(family.len() as u64))]), STEEL).hover_tip(t("Findings of one check with one fix, told together"));
        });
        let shown = if all { family.len() } else { FAMILY_PREVIEW.min(family.len()) };
        for (n, (_, issue)) in family[..shown].iter().enumerate() {
            if n > 0 { ui.add_space(3.0); }
            ui.add(egui::Label::new(RichText::new(issue_words(issue)).color(if issue.affects_status { TEXT } else { STEEL })).wrap());
            ui.add(egui::Label::new(RichText::new(place(issue)).font(mono(11.0)).color(STEEL_DIM)).wrap());
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            if family.len() > FAMILY_PREVIEW {
                let label = if all { t("SHOW FEWER").to_string() } else { tf("SHOW ALL {n}", &[("n", &grouped(family.len() as u64))]) };
                if ui.add(egui::Label::new(RichText::new(label).font(strong(11.0)).color(CREAM)).sense(Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { whole = true; }
            }
            if !first.suggestion.is_empty() && fix_link(ui, open) { fix = true; }
        });
        if open && !first.suggestion.is_empty() { wrapped(ui, t(&first.suggestion), CREAM); }
    });
    (fix, whole)
}

fn project_review(ui: &mut Ui, entry: &Entry) {
    let version = entry.release().version;
    let version = if version.is_empty() { t("Unknown").to_string() } else { version.to_string() };
    let (words, colour) = seen_in_play(entry);
    let verified = !matches!(entry.fit, Fit::Unverified | Fit::NoFile);
    ui.add(egui::Label::new(RichText::new(tf("Reviewed release: {version}", &[("version", &version)])).font(strong(17.0)).color(CREAM_BRIGHT)).wrap());
    let colour = if verified { colour } else { WARN };
    told(ui, true, (Lamp::told(colour), true), 18.0, |ui| wrapped(ui, t(words), colour));
    if !entry.note.is_empty() {
        wrapped(ui, t(entry.note), TEXT);
    } else if verified && entry.review_issues().is_empty() {
        wrapped(ui, t("No compatibility gaps are recorded in this project review. This is not a guarantee that every feature has been tested."), TEXT);
    }
    ui.add_space(6.0);
    wrapped(ui, t("These observations come from project testing of the listed release. They are separate from checks of your installed files and may differ for other versions."), STEEL);
    if !entry.review_issues().is_empty() { section(ui, "KNOWN GAPS"); }
    for (at, issue) in entry.review_issues().iter().enumerate() {
        told(ui, at == 0, (Lamp::Amber, !issue.inherited), 18.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                if issue.inherited { word(ui, "INHERITED", STEEL); }
                ui.add(egui::Label::new(RichText::new(t(issue.title)).font(strong(14.0)).color(if issue.inherited { STEEL } else { TEXT_BRIGHT })).wrap());
            });
            wrapped(ui, t(issue.detail), TEXT);
            wrapped(ui, tf("Suggested action: {action}", &[("action", &t(issue.suggestion))]), CREAM);
            ui.add(egui::Label::new(RichText::new(format!("{}  ·  {}", issue.path, issue.code)).font(mono(11.5)).color(STEEL_DIM)).wrap());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn automatic_badges_never_claim_playability_and_keep_all_states_distinct() {
        let states = [ValidationStatus::Unknown, ValidationStatus::Queued, ValidationStatus::Checking, ValidationStatus::Stale,
            ValidationStatus::Failed("worker error".into()), ValidationStatus::Ready(Status::Clean), ValidationStatus::Ready(Status::Issues),
            ValidationStatus::Ready(Status::Errors), ValidationStatus::Ready(Status::Incomplete), ValidationStatus::Ready(Status::Empty)];
        let labels: std::collections::HashSet<_> = states.iter().map(|state| validation_badge(state).0).collect();
        assert_eq!(labels.len(), states.len(), "a mod's errors and a check that could not run read differently");
        assert!(labels.iter().all(|label| !label.contains("PLAY")));
    }

    #[test]
    fn findings_are_grouped_by_what_they_concern_and_inherited_ones_wait_to_be_asked_for() {
        let issue = |code: &str, path: &str| Issue { code: code.into(), path: path.into(), ..Issue::default() };
        for (code, path, group) in [
            ("reference.missing", "units/armck.fbi", Group::Units), ("reference.missing", "weapons/w.tdf", Group::Weapons),
            ("format.invalid", "objects3d/x.3do", Group::Models), ("sound.format", "sounds/bang.wav", Group::Sounds),
            ("reference.missing", "gamedata/sound.tdf", Group::Sounds), ("reference.missing", "gamedata/sidedata.tdf", Group::Menus),
            ("packaging.wrapped", "ta content", Group::Packaging), ("ARCHIVE_UNREADABLE", "Broken.ufo", Group::Files),
            ("DEPENDENCY", "", Group::Check), ("render.sprite_capacity", "", Group::Animations), ("format.invalid", "readme.pcx", Group::Files),
            ("scenario.unit", "scenarios/siege.toml", Group::Battles), ("preset.mutator", "mutators/siege.toml", Group::Battles), ("chatter.line", "chatter/raiders.toml", Group::Menus), ("side.transmission", "gamedata/sidedata_x.tdf", Group::Menus),
            ("file.read", "scenarios/siege.toml", Group::Battles), ("soundtrack.file", "music/ashes/soundtrack.toml", Group::Sounds),
        ] {
            assert_eq!(Group::of(&issue(code, path)), group, "{code} {path}");
        }
        let shown = ReportView::new(ReportTab::Findings).shown;
        let counted = Issue { severity: Severity::Warning, ..issue("reference.missing", "units/a.fbi") };
        let inherited = Issue { affects_status: false, origin: Origin::Inherited, ..counted.clone() };
        assert!(shown.shows(&counted) && !shown.shows(&inherited), "what counts shows; what was there before waits for INHERITED");
        assert!(Shown { inherited: true, ..shown }.shows(&inherited));
        assert!(!Shown { warnings: false, ..shown }.shows(&counted));
    }

    /// Findings of one check with one fix are told together, in the order the first of each kind
    /// comes; a finding of another fix, gravity or origin is not one of them.
    #[test]
    fn findings_of_one_kind_and_one_fix_are_told_together() {
        let issue = |code: &str, path: &str, suggestion: &str| Issue { code: code.into(), path: path.into(), suggestion: suggestion.into(), ..Issue::default() };
        let issues = [
            issue("reference.missing", "units/a.fbi", "Include it."), issue("script.builder", "units/a.fbi", "Add it."),
            issue("reference.missing", "units/b.fbi", "Include it."), issue("reference.missing", "units/c.fbi", "Other."),
            Issue { severity: Severity::Error, ..issue("reference.missing", "units/d.fbi", "Include it.") },
            Issue { affects_status: false, origin: Origin::Inherited, ..issue("reference.missing", "units/e.fbi", "Include it.") },
            issue("reference.missing", "units/f.fbi", "Include it."),
        ];
        let indexed: Vec<(usize, &Issue)> = issues.iter().enumerate().collect();
        let told: Vec<Vec<usize>> = families(&indexed).into_iter().map(|family| family.into_iter().map(|(i, _)| i).collect()).collect();
        assert_eq!(told, vec![vec![0, 2, 6], vec![1], vec![3], vec![4], vec![5]]);
    }

    /// OVERVIEW tells what the check found, what the mod holds and how TA Reborn plays what it uses
    /// of TA's later engines (or, in a report an older version kept, that RUN AGAIN tells it), the
    /// findings to fix first; a count pressed shows FINDINGS of that severity alone.
    #[test]
    fn the_overview_tells_how_it_plays_and_its_counts_lead_to_their_findings() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let issue = |severity: Severity, code: &str, message: &str| Issue { severity, code: code.into(), path: "units/a.fbi".into(), message: message.into(), ..Issue::default() };
        let used = |code: &str, support: Support, message: &str| EngineUse { code: code.into(), support, message: message.into(), words: ta_data::words::Words::default(), how: "How it plays.".into() };
        let mut report = ta_data::validation::Report {
            complete: true,
            issues: vec![issue(Severity::Error, "reference.missing", "ARMMLV Weapon1: weapon NANO_DISRUPT is missing."), issue(Severity::Warning, "script.value", "A warning."), issue(Severity::Info, "script.builder", "A note.")],
            engine: vec![used("engine.ai_lists", Support::Played, "Build lists for the computer players."), used("engine.ai_profiles", Support::Unused, "Files for TA's own computer players.")],
            ..Default::default()
        };
        let translated = |language: &str, strings| ta_data::validation::Translated { language: language.into(), strings };
        report.counts.own = Some(Own { files: 120, units: 40, maps: 3, translations: vec![translated("de", 1200), translated("pt-BR", 64)], ..Own::default() });
        let saved = |report: &ta_data::validation::Report| -> SavedReport { serde_json::from_value(serde_json::json!({
            "mod_id": "overview", "name": "Overview", "version": "1.0", "reborn_version": "2.1.0", "checked_unix": 1792790000u64,
            "scope": ["Original game", "overview"], "fingerprint": "test", "cache_version": 1, "report": report,
        })).unwrap() };
        let frame = |saved: &SavedReport, events: Vec<egui::Event>| {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1120.0, 850.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| { report_dialog(ui.ctx(), "overview", "Overview", true, &ValidationStatus::Ready(Status::Errors), Some(saved), None, None, None, Opening::default(), None); });
            output.textures_delta.clear();
            let mut texts = Vec::new();
            for shape in output.shapes {
                if let egui::Shape::Text(text) = &shape.shape { texts.push((text.galley.job.text.clone(), egui::Rect::from_min_size(text.pos, text.galley.size()))); }
            }
            texts
        };
        let current = saved(&report);
        let mut texts = Vec::new();
        // (Until the dialog has come up to its place.)
        for _ in 0..20 { texts = frame(&current, Vec::new()); }
        let has = |texts: &[(String, egui::Rect)], words: &str| texts.iter().any(|(text, _)| text.contains(words));
        for words in ["Errors to put right", "IN THIS MOD", "UNITS", "LANGUAGES", "de (1,200), pt-BR (64)", "HOW TA REBORN PLAYS IT", "Build lists for the computer players.", "PLAYED", "NOT USED", "FIX FIRST", "ARMMLV Weapon1"] {
            assert!(has(&texts, words), "{words} is shown: {:?}", texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>());
        }
        assert!(!has(&texts, "A note."), "notes are not first to fix");
        // A count pressed: FINDINGS, with only that severity's.
        let (_, rect) = texts.iter().find(|(text, _)| text == "WARNINGS").cloned().unwrap();
        for pressed in [true, false] {
            frame(&current, vec![egui::Event::PointerMoved(rect.center()), egui::Event::PointerButton { pos: rect.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
        }
        let view = ctx.data(|data| data.get_temp::<ReportView>(egui::Id::new(("mod_report_view", "overview")))).unwrap();
        assert!(view.tab == ReportTab::Findings && view.shown == Shown::only(Severity::Warning));
        let texts = frame(&current, Vec::new());
        assert!(has(&texts, "A warning.") && !has(&texts, "ARMMLV Weapon1"), "only the warnings show");
        // A report kept by an older version knows nothing of the engines: RUN AGAIN tells.
        ctx.data_mut(|data| data.remove::<ReportView>(egui::Id::new(("mod_report_view", "overview"))));
        report.schema_version = ENGINE_SCHEMA - 1;
        report.engine.clear();
        let old = saved(&report);
        let mut texts = Vec::new();
        for _ in 0..2 { texts = frame(&old, Vec::new()); }
        assert!(has(&texts, "CHECK AGAIN to see how TA Reborn plays what the mod uses.") && !has(&texts, "The check found nothing in it made for"), "{:?}", texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>());
    }

    #[test]
    fn every_partial_project_review_has_copyable_actionable_findings_for_its_release() {
        for entry in catalogue::MODS.iter().filter(|entry| entry.fit == Fit::Partly) {
            assert!(!entry.review_issues().is_empty(), "{} needs its known gaps listed", entry.id);
            let text = entry.review_text();
            assert!(text.contains(entry.release().version) && text.contains(entry.note));
            for issue in entry.review_issues() {
                assert!(!issue.code.is_empty() && !issue.detail.is_empty() && !issue.suggestion.is_empty());
                assert!(text.contains(issue.code) && text.contains(issue.suggestion));
            }
        }
    }

    #[test]
    fn copy_uses_the_complete_report_with_every_issue_and_preserves_paths() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let automatic = ta_data::validation::Report {
            complete: true,
            issues: (0..137).map(|i| Issue {
                code: format!("reference.missing.{i}"), path: format!("units/ship{i}.fbi"), message: format!("Missing weapon {i}"),
                suggestion: "Provide this weapon or correct its reference.".into(), ..Issue::default()
            }).collect(),
            ..Default::default()
        };
        let report = copied_report("TA: Escalation", "escalation", Some(automatic.to_text()), &ValidationStatus::Ready(Status::Issues), catalogue::get("escalation"));
        let input = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(440.0, 120.0))), ..Default::default() };
        let mut rect = egui::Rect::NOTHING;
        ctx.run_ui(input(), |ui| { rect = copy_report_button(ui, false).rect; }).drop_without_applying_deltas();
        let mut copied = None;
        for pressed in [true, false] {
            let mut raw = input();
            raw.events = vec![egui::Event::PointerMoved(rect.center()), egui::Event::PointerButton { pos: rect.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
            let mut output = ctx.run_ui(raw, |ui| { if copy_report_button(ui, false).clicked() { ui.ctx().copy_text(report.clone()); } });
            output.textures_delta.clear();
            for command in output.platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = command { copied = Some(text); }
            }
        }
        assert_eq!(copied.as_deref(), Some(report.as_str()));
        for i in 0..137 { assert!(report.contains(&format!("units/ship{i}.fbi")), "copy must include findings beyond the first page"); }
        for issue in catalogue::get("escalation").unwrap().review_issues() {
            assert!(report.contains(issue.code) && report.contains(issue.path) && report.contains(issue.suggestion));
        }
        let inherited = catalogue::get("escalation").unwrap().review_issues().iter().find(|issue| issue.path.contains("terrain.gaf")).unwrap();
        assert!(inherited.inherited && report.contains("(inherited base-game context)"), "stock placeholders must not be blamed on Escalation");
    }

    #[test]
    fn reviewed_and_unknown_mod_reports_fit_compact_and_large_windows_without_resizing() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let saved: SavedReport = serde_json::from_value(serde_json::json!({
            "mod_id": "layout", "name": "TA: Escalation", "version": "Gold 10.2.0", "reborn_version": "2.1.0",
            "checked_unix": 1792790000u64, "scope": ["Original game", "Reborn built-in content", "escalation"],
            "fingerprint": "test", "cache_version": 1,
            "report": ta_data::validation::Report { complete: true, issues: vec![Issue {
                code: "model.missing".into(), path: "objects3d/ship.3do".into(), message: "Missing model".into(), ..Issue::default()
            }], ..Default::default() }
        })).unwrap();
        for (width, height) in [(671.0, 514.0), (1120.0, 850.0)] {
            let mut first: Option<f32> = None;
            for tab in [ReportTab::Overview, ReportTab::Findings, ReportTab::Review] {
            for status in [ValidationStatus::Unknown, ValidationStatus::Checking, ValidationStatus::Ready(Status::Issues), ValidationStatus::Failed("Worker could not finish".into())] {
                ctx.data_mut(|data| data.insert_temp(egui::Id::new(("mod_report_view", "layout")), ReportView::new(tab)));
                let mut output = None;
                let mut bounds = None;
                for time in [20.0, 21.0, 22.0] {
                    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, height))), time: Some(time), ..Default::default() };
                    let mut frame = ctx.run_ui(raw, |ui| {
                        bounds = report_dialog(ui.ctx(), "layout", "TA: Escalation", true, &status, Some(&saved), catalogue::get("escalation"), None, Some(&("12 of 40 files".to_string(), Some(0.3))), Opening::default(), Some(&|_, frame| assert!(frame.is_positive()))).rect;
                    });
                    frame.textures_delta.clear();
                    output = Some(frame);
                }
                let bounds = bounds.unwrap();
                assert!(bounds.min.x >= 0.0 && bounds.max.x <= width + 1.0 && bounds.min.y >= 0.0 && bounds.max.y <= height + 1.0, "dialog must fit: {bounds:?}");
                if let Some(first) = first { assert!((bounds.height() - first).abs() <= 1.0, "tab/state changes must not resize the dialog"); }
                else { first = Some(bounds.height()); }
                let mut copy_visible = false;
                for shape in output.unwrap().shapes {
                    if let egui::Shape::Text(text) = &shape.shape {
                        if text.galley.job.text == "COPY FULL REPORT" {
                            let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                            assert!(rect.min.x >= 0.0 && rect.max.x <= width && rect.min.y >= 0.0 && rect.max.y <= height, "copy must be reachable: {rect:?}");
                            copy_visible = true;
                        }
                    }
                }
                assert!(copy_visible);
            }
            }
        }
    }
}
