//! Benchmark page: the game's benchmark run from here (eight scenes on TA Reborn's own worlds
//! and two tests, about five minutes, or its quick run, at the player's settings) and its report.
//! Under the page's name stand its tabs: the plate with the score (`pages/score.rs`) and the settings it recommends,
//! applied with a press; what the computer can do (`ability.rs`: how large a battle it keeps smooth, and what every
//! graphics level comes to); the run in time and scene by scene (`run.rs`); the computer, its stress test and where the
//! graphics card's time goes (`hardware.rs`); and the runs there have been (`runs.rs`).

mod ability;
mod hardware;
mod run;
mod runs;
mod sheet;

use std::path::PathBuf;

use ta_ui::tooltip::TooltipExt as _;
use egui::{Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Ui, pos2, vec2};
use ta_config::benchmark::{Mode, Note, Recommendation, Report, Stats, Tier, pictures_dir};
use ta_ui::benchmark::Change;
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::steel::{Lamp, Works};

use super::score::{self, Scoreboard, Seen, Share, Tells, WORLDS};
use super::{caption_width, field_with, page_head_about, wrapped};
use crate::app::{Action, LauncherApp};
use crate::theme::*;
use crate::widgets::{self, ActionButton, Mark, caption};

/// The frame rate's colour, beside the parts' (`score.rs`).
const FPS: Color32 = CREAM;
/// Prose keeps its own measure in a wide page (about 75 letters a line, as a book's): a paragraph
/// wraps here rather than across a card 1600 points wide.
const PROSE: f32 = 760.0;
/// Between the page's parts.
const APART: f32 = 10.0;
/// How high the strip with the settings that suit this computer is at least.
const OFFER: f32 = 48.0;

/// What the page tells of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Score,
    Ability,
    Run,
    Hardware,
    Runs,
}

/// What the page keeps from one frame to the next.
#[derive(Default)]
pub(crate) struct Bench {
    board: Scoreboard,
    tab: Tab,
    /// Every run is listed, not only the latest.
    all: bool,
    /// The run the one on show is set against, where one was picked (its report's file); and whether every scene of the
    /// two is.
    against: Option<PathBuf>,
    whole: bool,
    /// A stress test has just come in: it is to be in sight.
    to_stress: bool,
    /// The run on the plate is to be shown around: once it is there; and its card.
    to_share: bool,
    pub(super) share: Option<Share>,
}

impl Bench {
    /// The run on the plate is to be made into a card.
    pub(crate) fn asks_to_share(&mut self) {
        self.to_share = true;
    }

    /// Opens a tab by its name (for captures).
    pub(crate) fn open(&mut self, tab: &str) {
        self.tab = match tab {
            "ability" => Tab::Ability,
            "run" => Tab::Run,
            "hardware" => Tab::Hardware,
            "runs" => Tab::Runs,
            _ => Tab::Score,
        };
        // (`runs-whole`: with every scene of the two runs set against each other.)
        if tab == "runs-whole" {
            (self.tab, self.whole) = (Tab::Runs, true);
        }
    }

    /// Whether a score's card is on show; and whether something of it is still to come (for captures).
    pub(crate) fn sharing(&self) -> bool {
        self.share.is_some()
    }

    pub(crate) fn busy(&self) -> bool {
        self.to_share || self.share.as_ref().is_some_and(Share::busy)
    }
}

/// What a run recommends, against the player's settings.
struct Offer {
    rec: Recommendation,
    /// Of another computer or version: not for this one.
    stale: Option<crate::benchmarks::Stale>,
    /// What APPLY would change; with nothing left to, what it did, while that can be undone.
    pending: Vec<Change>,
    applied: Option<Vec<Change>>,
}

impl Offer {
    /// Whether there is something to be done with it.
    fn open(&self) -> bool {
        self.stale.is_none() && (!self.pending.is_empty() || self.applied.is_some())
    }
}

/// The button for what a run recommends, and what it says under the pointer: to have it, or to put back what was there
/// before; none where there is nothing to be done with it.
fn offer_button(ctx: &egui::Context, offer: &Offer) -> Option<(ActionButton<'static>, &'static str)> {
    if !offer.open() {
        return None;
    }
    if offer.pending.is_empty() {
        // (It comes up where APPLY THESE SETTINGS was: the second click of a double click takes nothing back.)
        let fresh = ta_ui::fresh::just_up(ctx, egui::Id::new("benchmark_undo"));
        return Some((ActionButton::secondary("UNDO").answers(fresh), n("Your settings back as they were before APPLY")));
    }
    Some((ActionButton::primary("APPLY THESE SETTINGS"), n("The next game starts with them; they stay yours to change in Settings")))
}

/// A row under the plate with one thing to say and one thing to do: its lamp, a line and another under it, `done`
/// where it has been done, and the button at its right (off, and why, where something keeps it from it).
#[allow(clippy::too_many_arguments)]
fn strip(ui: &mut Ui, lamp: Lamp, title: &str, words: String, done: Option<&'static str>, button: ActionButton<'static>, tip: &'static str, why: Option<&'static str>) -> egui::Response {
    const PAD: f32 = 16.0;
    const LAMP: f32 = 30.0;
    let done = done.map(|done| widgets::galley(ui, RichText::new(t(done)).font(strong(13.5)).color(GREEN)));
    let taken = button.width_in(ui) + done.as_ref().map_or(0.0, |done| done.size().x + 14.0);
    let room = (ui.available_width() - 2.0 * PAD - LAMP - taken - 16.0).max(120.0);
    let title = widgets::fitted_galley(ui, |size| RichText::new(title).font(strong(size)), 15.0, room, 0.8);
    let mut job = egui::text::LayoutJob::simple(words.clone(), body(12.5), STEEL, room);
    job.wrap.max_rows = 2;
    let words_there = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), (title.size().y + words_there.size().y + 14.0).max(OFFER)), Sense::hover());
    let painter = ui.painter();
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(rect).glass(rect.shrink(4.0), PANEL);
    works.slim(rect);
    works.lamps(Rect::from_center_size(pos2(rect.min.x + PAD + 9.5, rect.center().y), vec2(19.0, 14.0)), 3, 3.0, lamp);
    painter.add(works.done());
    let at = pos2(rect.min.x + PAD + LAMP, rect.center().y - (title.size().y + words_there.size().y) / 2.0);
    metal::outlined(painter, at, title.clone(), TEXT_BRIGHT);
    let elided = words_there.elided;
    let said = Rect::from_min_size(at + vec2(0.0, title.size().y), words_there.size());
    painter.galley(said.min, words_there, STEEL);
    let said = ui.interact(said, ui.id().with("held"), Sense::hover());
    if elided {
        said.hover_tip(words);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(PAD, 0.0))).layout(Layout::right_to_left(Align::Center)));
    child.spacing_mut().item_spacing.x = 14.0;
    let response = child.add_enabled(why.is_none(), button).hover_tip(t(tip)).disabled_tip(why.unwrap_or_default());
    if let Some(done) = done {
        child.add(egui::Label::new(done));
    }
    response
}

/// So many of a run's processor's threads, to a tenth.
pub(super) fn threads_of(report: &Report, others: f32) -> String {
    tf("{n} of {threads} threads", &[("n", &format!("{others:.1}")), ("threads", &report.system.threads)])
}

/// What other programs took of the processor during a run, in a sentence.
pub(super) fn disturbed_words(report: &Report, others: f32) -> String {
    tf("They kept {n} of the processor's {threads} threads at work: close them and run it again for a fair score", &[("n", &format!("{others:.0}")), ("threads", &report.system.threads)])
}

/// A figure of a run: what it is, large what it came to (`mark`: small beside it, what has come of it), and what there
/// is to say of it.
struct Figure {
    caption: &'static str,
    value: String,
    colour: Color32,
    note: String,
    mark: Option<(String, Color32)>,
}

impl Figure {
    fn new(caption: &'static str, value: String, note: String, colour: Color32) -> Figure {
        Figure { caption, value, colour, note, mark: None }
    }
}

/// Figures side by side, each with its share of the room, on as many lines as they take (none of them with one left
/// over).
fn figures(ui: &mut Ui, cells: &[Figure]) {
    const LEAST: f32 = 92.0;
    const GAP: f32 = 14.0;
    let room = ui.available_width();
    let most = (((room + GAP) / (LEAST + GAP)) as usize).clamp(1, cells.len().max(1));
    let across = cells.len().div_ceil(cells.len().div_ceil(most).max(1)).max(1);
    let each = (room + GAP) / across as f32 - GAP;
    for line in cells.chunks(across) {
        let laid: Vec<_> = line.iter().map(|cell| {
            let captioned = widgets::fitted_galley(ui, |size| caption(cell.caption).font(strong(size)).color(Color32::PLACEHOLDER), 11.0, each, 0.7);
            let mark = cell.mark.as_ref().map(|(words, colour)| (widgets::galley(ui, RichText::new(words).font(strong(12.5)).color(Color32::PLACEHOLDER)), *colour));
            let taken = mark.as_ref().map_or(0.0, |(words, _)| words.size().x + 7.0);
            let value = widgets::fitted_galley(ui, |size| RichText::new(&cell.value).font(display(size)).color(Color32::PLACEHOLDER), 25.0, (each - taken).max(30.0), 0.6);
            let note = (!cell.note.is_empty()).then(|| widgets::fitted_galley(ui, |size| RichText::new(&cell.note).font(body(size)).color(Color32::PLACEHOLDER), 12.0, each, 0.75));
            (captioned, value, mark, note)
        }).collect();
        // (By the largest of them, that they stand level.)
        let tall = |of: fn(&(std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>, Option<(std::sync::Arc<egui::Galley>, Color32)>, Option<std::sync::Arc<egui::Galley>>)) -> f32| laid.iter().map(of).fold(0.0, f32::max);
        let captions = tall(|laid| laid.0.size().y);
        let values = tall(|laid| { let (top, foot) = metal::cap_band(&laid.1); foot - top });
        let notes = tall(|laid| laid.3.as_ref().map_or(0.0, |note| note.size().y));
        let (rect, _) = ui.allocate_exact_size(vec2(room, (captions + 5.0 + values + if notes > 0.0 { 6.0 + notes } else { 3.0 }).ceil()), Sense::hover());
        for (k, ((captioned, value, mark, note), cell)) in laid.into_iter().zip(line).enumerate() {
            let at = pos2(rect.min.x + k as f32 * (each + GAP), rect.min.y);
            let painter = ui.painter();
            painter.galley_with_override_text_color(at, captioned, STEEL);
            let foot = at.y + captions + 5.0 + values;
            metal::embossed(painter, crate::library::screen::standing_on(&value, at.x, foot), value.clone(), cell.colour);
            if let Some((words, colour)) = mark {
                metal::outlined(painter, crate::library::screen::standing_on(&words, at.x + value.size().x + 7.0, foot), words, colour);
            }
            if let Some(note) = note {
                painter.galley_with_override_text_color(pos2(at.x, foot + 5.0), note, STEEL_DIM);
            }
            let said = [Some(format!("{}: {}", t(cell.caption), cell.value)), (!cell.note.is_empty()).then(|| cell.note.clone()), cell.mark.as_ref().map(|(words, _)| words.clone())];
            let response = ui.interact(Rect::from_min_size(at, vec2(each, rect.height())), ui.id().with(("a figure", cell.caption)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, said.iter().flatten().cloned().collect::<Vec<_>>().join(", ")));
        }
    }
}

/// A scene's name (the worlds' are names: not translated) and its moment (translated), as the
/// report's benchmark had them (`content`: the report's).
fn part_name(id: &str, content: u32) -> (&'static str, &'static str) {
    match ta_ui::benchmark::scene(id, content) {
        Some(scene) => (scene.title, t(scene.subtitle)),
        None => (ta_ui::benchmark::part_title(id), ""),
    }
}

/// A part's name as shown (the tests' translated).
fn part_title(id: &str) -> &'static str {
    ta_ui::benchmark::part_title(id)
}

/// A renderer's pass: its name as shown and its colour (any other: the time between them).
fn pass_style(pass: &str) -> (&'static str, Color32) {
    match pass {
        "shadow" => (n("Shadows"), Color32::from_rgb(120, 132, 150)),
        "ray tracing" => (n("Ray tracing"), Color32::from_rgb(176, 120, 226)),
        "reflection" => (n("Reflections"), Color32::from_rgb(86, 196, 214)),
        "scene" => (n("The scene"), CREAM),
        "particles" => (n("Particles"), Color32::from_rgb(232, 128, 64)),
        "water and effects" => (n("Water and effects"), SKY),
        "bloom" => (n("Bloom"), Color32::from_rgb(255, 212, 84)),
        "composite" => (n("Finishing"), Color32::from_rgb(140, 170, 120)),
        _ => (n("Between passes"), Color32::from_rgb(70, 68, 62)),
    }
}

/// What a chart's colours stand for: a swatch and its name each, side by side on as many lines as they take. (Each of a
/// piece: a row laid out inside a row never goes on to the next line.)
fn legend(ui: &mut Ui, swatch: egui::Vec2, entries: impl IntoIterator<Item = (Color32, &'static str)>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(16.0, 3.0);
        for (colour, name) in entries {
            let words = widgets::galley(ui, RichText::new(t(name)).font(body(12.0)).color(STEEL));
            let (rect, response) = ui.allocate_exact_size(vec2(swatch.x + 6.0 + words.size().x, words.size().y.max(swatch.y)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, t(name)));
            ui.painter().rect_filled(Rect::from_center_size(pos2(rect.min.x + swatch.x / 2.0, rect.center().y), swatch), CornerRadius::ZERO, colour);
            ui.painter().galley(pos2(rect.min.x + swatch.x + 6.0, rect.center().y - words.size().y / 2.0), words, STEEL);
        }
    });
}

/// The passes in the order the renderer draws them.
const PASS_ORDER: [&str; 8] = ["ray tracing", "shadow", "reflection", "scene", "particles", "water and effects", "bloom", "composite"];

/// Milliseconds (`text`: the figures) with their unit, as the language writes it.
fn ms(text: String) -> String {
    tf("{ms} ms", &[("ms", &text)])
}

/// Megabytes as gigabytes, as the language writes them.
pub(super) fn gb(mb: u64) -> String {
    tf("{gb} GB", &[("gb", &format!("{:.0}", mb as f32 / 1024.0))])
}

/// What the computer told, or a dash where it told nothing (outside Windows, some of it).
pub(super) fn known(text: &str) -> String {
    if text.is_empty() { "—".to_string() } else { text.to_string() }
}

/// Seconds as minutes and seconds ("1:05").
fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// How the recommended level held in the settings test, in a sentence (its slowest frames
/// against the frame rate aimed for).
fn held_words(rec: &Recommendation) -> String {
    let figures = [("fps", format!("{:.0}", rec.expected_fps)), ("target", format!("{:.0}", rec.target_fps))];
    let figures: Vec<(&str, &dyn std::fmt::Display)> = figures.iter().map(|(k, v)| (*k, v as &dyn std::fmt::Display)).collect();
    if rec.notes.contains(&Note::BelowTarget) {
        tf("Its slowest frames came at {fps} a second in the test, short of {target}: the picture is drawn at a lower resolution", &figures)
    } else if rec.expected_fps.round() >= rec.target_fps.round() {
        tf("Its slowest frames held {fps} a second in the test, above the {target} it aims for", &figures)
    } else {
        tf("Its slowest frames held {fps} a second in the test, near enough the {target} it aims for to stay smooth", &figures)
    }
}

/// What a run recommends, in its five headline settings (the level sets the rest), the unit
/// limit no higher than the player's `limit`.
fn recommended_rows(ui: &mut Ui, rec: &Recommendation, limit: u32) {
    let on_off = |on: bool| if on { t("On") } else { t("Off") };
    let samples = |m: u32| if m <= 1 { t("Off").to_string() } else { format!("{m}×") };
    let rows: [(&str, String); 5] = [
        (n("GRAPHICS LEVEL"), ta_ui::benchmark::level_name(rec.level)),
        (n("ANTIALIASING"), samples(rec.msaa)),
        (n("RENDER SCALE"), format!("{:.0}%", rec.render_scale * 100.0)),
        (n("VERTICAL SYNC"), on_off(rec.vsync).to_string()),
        (n("UNIT LIMIT"), tf("{n} a player", &[("n", &ta_ui::i18n::grouped(limit.min(rec.unit_limit) as u64))])),
    ];
    let width = caption_width(ui, &rows.iter().map(|r| r.0).collect::<Vec<_>>());
    for (label, value) in rows {
        field_with(ui, label, width, |ui| {
            ui.label(RichText::new(&value).font(strong(13.5)).color(TEXT_BRIGHT));
        });
    }
}

/// A scale by doublings, from one value to another: as far from 30 to 60 on it as from 240 to 480.
#[derive(Clone, Copy, Debug)]
struct Doublings {
    low: f32,
    high: f32,
}

impl Doublings {
    /// How far up it a value is, 0 to 1.
    fn share(self, value: f32) -> f32 {
        ((value.max(1e-6) / self.low).log2() / (self.high / self.low).log2()).clamp(0.0, 1.0)
    }

    /// Its lines: `unit`, doubled and halved as far as it goes; no nearer to each other than `least` where it is
    /// `high` tall (every second one then, or fewer).
    fn lines(self, unit: f32, high: f32, least: f32) -> Vec<f32> {
        let between = high / (self.high / self.low).log2();
        let step = (1..8).find(|step| *step as f32 * between >= least).unwrap_or(8);
        let (from, to) = ((self.low / unit).log2().ceil() as i32, (self.high / unit).log2().floor() as i32);
        (from..=to).filter(|k| k.rem_euclid(step) == 0).map(|k| unit * 2f32.powi(k)).collect()
    }
}

impl LauncherApp {
    /// What keeps a benchmark from starting now, in words: as PLAY is told it.
    fn benchmark_waits_for(&self) -> Option<&'static str> {
        if self.detection.install().is_none() {
            Some(t("The original game is needed: see the Play page."))
        } else if self.game_running() {
            Some(t("The game is running. Close it to run the benchmark."))
        } else {
            self.start_waits_for().map(t)
        }
    }

    pub(crate) fn benchmark_page(&mut self, ui: &mut Ui) {
        let (ctx, top) = (ui.ctx().clone(), ui.cursor().min);
        // (What there is of the page in sight at first, down to where it fades at its foot.)
        let view = ui.clip_rect().height() - crate::app::page_margin(crate::app::compact_layout(ctx.content_rect().size())) - super::play::PAGE_FADES;
        // (A run under way: the game the launcher started for it, or one shown so for a capture.)
        let running = self.benchmarks.running.clone().filter(|_| self.game_running());
        let why = if running.is_some() { None } else { self.benchmark_waits_for() };
        let report = self.benchmarks.report().filter(|_| running.is_none()).cloned();
        let offer = report.as_ref().and_then(|report| self.offer_of(report));
        // (Other programs were at work while it was made: that is what there is to say of it first.)
        let disturbed = report.as_ref().and_then(Report::disturbed);
        self.benchmark_head(ui, report.as_ref(), why, disturbed.is_none() && !offer.as_ref().is_some_and(Offer::open));
        self.benchmark_stopped(ui);
        // (What has just come in is shown where it is told of.)
        if let Some(scored) = self.benchmarks.scored.take() {
            self.bench.board.arrives(scored);
            self.bench.tab = Tab::Score;
        }
        if std::mem::take(&mut self.benchmarks.tested) {
            (self.bench.tab, self.bench.to_stress) = (Tab::Hardware, true);
        }
        let Some(report) = report else {
            self.benchmark_plate(ui, running.as_ref(), None, view - (ui.cursor().min.y - top.y), why);
            ui.add_space(APART - ui.spacing().item_spacing.y);
            about(ui);
            return;
        };
        let tabs = [(Tab::Score, n("SCORE")), (Tab::Ability, n("WHAT IT CAN DO")), (Tab::Run, n("THE RUN")), (Tab::Hardware, n("HARDWARE")), (Tab::Runs, n("ALL RUNS"))];
        widgets::segmented_fill(ui, &mut self.bench.tab, &tabs);
        ui.add_space(APART - ui.spacing().item_spacing.y);
        if std::mem::take(&mut self.bench.to_share) && let Some(file) = self.benchmarks.report_path() {
            // (With the scene that is looked at on it.)
            self.bench.share = Some(Share::new(&ctx, report.clone(), file.to_path_buf(), self.bench.board.looked_at().unwrap_or(0)));
        }
        let tab = self.bench.tab;
        // (Another tab's words from their top: each scrolls and folds as it was left.)
        ui.push_id(tab as usize, |ui| match tab {
            Tab::Score => {
                // (As tall as leaves what is to be done with it in sight.)
                let open = offer.as_ref().filter(|offer| offer.open());
                let under = if open.is_some() || disturbed.is_some() { OFFER + APART } else { 0.0 };
                self.benchmark_plate(ui, None, Some(&report), view - (ui.cursor().min.y - top.y) - under, why);
                if under > 0.0 {
                    ui.add_space(APART - ui.spacing().item_spacing.y);
                }
                match (disturbed, open) {
                    (Some(others), _) => self.benchmark_disturbed(ui, &report, others, why),
                    (None, Some(offer)) => self.benchmark_offer(ui, offer),
                    (None, None) => {}
                }
            }
            Tab::Ability => {
                let (yours, limit) = (self.config.graphics.preset, self.config.gameplay.unit_limit);
                if ability::show(ui, &report, offer.as_ref(), yours, limit) && let Some(offer) = &offer {
                    self.take_offer(offer);
                }
            }
            Tab::Run => run::show(ui, &report),
            Tab::Hardware => {
                let stress = self.benchmarks.stress_of(&self.config.graphics.gpu);
                if hardware::show(ui, &report, stress, why, std::mem::take(&mut self.bench.to_stress)) {
                    self.push(Action::StressTest);
                }
            }
            Tab::Runs => {
                // (A run picked comes up on the plate, at the top of the page.)
                if let Some(run) = self.runs_tab(ui, view - (ui.cursor().min.y - top.y)) {
                    self.benchmarks.shown = run;
                    self.bench.tab = Tab::Score;
                    ui.scroll_to_rect(Rect::from_min_size(top, vec2(1.0, 1.0)), Some(Align::Min));
                }
            }
        });
    }

    /// The plate, `tall` where that leaves its parts what they need: with the run of `report`, the one under way
    /// (`running`), or, before the first, the ways to have one.
    fn benchmark_plate(&mut self, ui: &mut Ui, running: Option<&PathBuf>, report: Option<&Report>, tall: f32, why: Option<&'static str>) {
        let ctx = ui.ctx().clone();
        // The pictures: the run's own, and of the worlds of those scenes it has none of. (A run under way has
        // the last one's dimmed, until its own come.)
        let file = self.benchmarks.report_path().map(std::path::Path::to_path_buf);
        if let (Some(last), Some(file)) = (self.benchmarks.report(), &file) {
            let taken: Vec<_> = last.scenes().filter_map(|part| Some((part.id.clone(), pictures_dir(file).join(part.picture.as_deref()?)))).collect();
            self.benchmarks.pictures.want(&ctx, file, u32::MAX, taken);
        }
        if let Some(running) = running {
            self.benchmarks.coming.look(&ctx, running);
        }
        let bare = |k: usize| self.benchmarks.report().and_then(|last| score::part_at(last, k)).is_none_or(|part| part.picture.is_none())
            || (!self.benchmarks.pictures.loading() && score::taken_at(&self.benchmarks.pictures, k).is_none());
        let lands: Vec<String> = WORLDS.iter().enumerate().filter(|(k, _)| bare(*k)).map(|(_, world)| world.to_string()).collect();
        self.want_lands(&ctx, lands);
        self.take_in_pictures(&ctx);
        let worlds = std::array::from_fn(|k| {
            let last = score::taken_at(&self.benchmarks.pictures, k).filter(|_| running.is_some()).map(|(picture, since)| (picture, super::posters::come(&ctx, since)));
            last.or_else(|| super::land_of(&ctx, &self.stills, WORLDS[k])).map(|(picture, come)| (picture.clone(), come))
        });
        let tells = match (running, report, &file) {
            (Some(_), ..) => {
                let (what, how) = match self.benchmarks.running_mode {
                    Mode::Quick => (t("QUICK RUN"), t("The quick run plays automatically in the game's window, about a minute and a half. Press Esc in the game to cancel.")),
                    Mode::Stress => (t("STRESS TEST"), t("The storm's heaviest seconds play over and over in the game's window for ten minutes. Press Esc in the game to cancel.")),
                    Mode::Full => (t("BENCHMARK RUNNING"), t("The scenes play automatically in the game's window, about five minutes. Press Esc in the game to cancel.")),
                };
                Tells::UnderWay {
                    what: tf("{what} · {time}", &[("what", &what), ("time", &crate::battles::length(self.game.running_for().map_or(0, |d| d.as_secs())))]),
                    how,
                    stops: self.launching.is_none(),
                    // (A quick run and a stress test begin with the storm.)
                    from: if self.benchmarks.running_mode == Mode::Full { 0 } else { 2 },
                }
            }
            (None, Some(report), Some(file)) => {
                let shown = self.benchmarks.shown;
                Tells::Run(score::Run { report, file, before: self.benchmarks.before(shown), best: self.benchmarks.best(shown) })
            }
            _ => Tells::Nothing { what: t("Eight staged scenes on eight worlds, a test of each graphics level and of each effect, about five minutes at your settings. Close other programs first for a fair score."), why },
        };
        let seen = Seen { taken: if running.is_some() { &self.benchmarks.coming } else { &self.benchmarks.pictures }, worlds };
        match self.bench.board.show(ui, &mut self.foundry, &tells, &seen, tall, self.capture.is_some()) {
            Some(score::Asked::Full) => self.push(Action::Benchmark),
            Some(score::Asked::Quick) => self.push(Action::QuickBenchmark),
            Some(score::Asked::Stop) => self.push(Action::StopBenchmark),
            Some(score::Asked::Picture(path)) => self.push(Action::OpenPath(path)),
            None => {}
        }
    }

    /// The page's name, and beside it what there is to do: a run made anew, either way, and shown around.
    /// (Before the first the plate has the runs; during one, STOP.) `lit`: a full run is what one comes for.
    fn benchmark_head(&mut self, ui: &mut Ui, report: Option<&Report>, why: Option<&'static str>, lit: bool) {
        const ABOUT: &str = n("Eight scenes on TA Reborn's own worlds and two tests, measured: scores for this computer, how large a battle it keeps smooth, the settings that suit it, and what each effect costs.");
        const HIGH: f32 = 34.0;
        let mut asked = None;
        let ways = [(n("FULL RUN"), score::FULL, Action::Benchmark), (n("QUICK RUN"), score::QUICK, Action::QuickBenchmark)];
        let button = |k: usize, label: &'static str| if k == 0 && lit { ActionButton::primary(label) } else { ActionButton::secondary(label) }.height(HIGH);
        let share = ActionButton::secondary("SHARE SCORE").height(HIGH);
        let mut shares = false;
        let widths: Vec<f32> = ways.iter().enumerate().map(|(k, way)| button(k, way.0).width_in(ui)).chain([share.width_in(ui)]).collect();
        let (all, apart) = (widths.iter().sum::<f32>(), 2.0 * space::S);
        let least = all + apart;
        // (Where the page is narrower than the three of them, each gives up its share.)
        let shrunk = (ui.available_width() - apart) / all;
        let within = |k: usize| if shrunk < 1.0 { widths[k] * shrunk } else { f32::INFINITY };
        page_head_about(ui, "BENCHMARK", Some(ABOUT), if report.is_some() { least } else { 0.0 }, |ui| {
            if report.is_none() {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                for (k, (label, tip, way)) in ways.into_iter().enumerate() {
                    let response = ui.add_enabled(why.is_none(), button(k, label).within(within(k)));
                    let response = match why {
                        Some(why) => response.disabled_tip(why),
                        None => response.hover_tip(t(tip)),
                    };
                    score::keeps_the_keys(&response, false);
                    if response.clicked() {
                        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::BigButton);
                        asked = Some(way);
                    }
                }
                shares = ui.add(share.within(within(2))).hover_tip(t("This run as a card, with the scene on show: a picture to paste or to keep")).clicked();
            });
        });
        if shares {
            self.bench.asks_to_share();
        }
        // (Why they cannot be pressed, in words: a greyed button takes no keys to say it.)
        if let Some(why) = why.filter(|_| report.is_some()) {
            ui.add(egui::Label::new(RichText::new(why).font(body(12.5)).color(WARN)).wrap());
            ui.add_space(space::XS);
        }
        if let Some(asked) = asked {
            self.push(asked);
        }
    }

    /// The last run ended without a report, or did not start at all: why.
    fn benchmark_stopped(&mut self, ui: &mut Ui) {
        let Some(why) = self.benchmarks.stopped.clone() else { return };
        let title = if self.benchmarks.not_started { t("THE BENCHMARK DID NOT START") } else { t("NO REPORT") };
        let mut dismiss = false;
        widgets::card_accent(ui, Some(WARN), |ui| {
            ui.horizontal(|ui| {
                widgets::status_mark(ui, Mark::Absent);
                ui.label(RichText::new(title).font(strong(13.0)).color(WARN));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(18.0);
                    dismiss = widgets::icon_button(ui, widgets::Glyph::Close, true).hover_tip(t("Dismiss")).clicked();
                });
            });
            prose(ui, &why, TEXT);
        });
        ui.add_space(APART);
        if dismiss {
            self.benchmarks.stopped = None;
            self.benchmarks.not_started = false;
        }
    }

    /// What the run recommends (if it does), against the player's settings: only a run of this graphics card
    /// and version of TA Reborn is for this computer.
    fn offer_of(&mut self, report: &Report) -> Option<Offer> {
        let rec = crate::benchmarks::recommendation(report)?;
        let (g, limit) = (&self.config.graphics, self.config.gameplay.unit_limit);
        let (after, after_limit) = ta_ui::benchmark::applied(&rec, g, limit);
        let pending = ta_ui::benchmark::changes((g, limit), (&after, after_limit));
        let applied = if pending.is_empty() { self.benchmarks.undo_offered(g, limit).map(|(before, before_limit)| ta_ui::benchmark::changes((&before, before_limit), (g, limit))) } else { None };
        Some(Offer { stale: crate::benchmarks::stale(report, &g.gpu), rec, pending, applied })
    }

    /// The settings that suit this computer, in a row under the plate: to be had with a press, or had, with the
    /// way back until anything changes.
    fn benchmark_offer(&mut self, ui: &mut Ui, offer: &Offer) {
        let had = offer.pending.is_empty();
        let Some((button, tip)) = offer_button(ui.ctx(), offer) else { return };
        let title = tf("{level} graphics suit this computer", &[("level", &ta_ui::benchmark::level_name(offer.rec.level))]);
        let words = if had { t("The next game starts with them; they stay yours to change in Settings").to_string() } else { held_words(&offer.rec) };
        if strip(ui, Lamp::Green, &title, words, had.then_some("✔ APPLIED"), button, tip, None).clicked() {
            self.take_offer(offer);
        }
    }

    /// In its place where other programs had the processor busy while the run was made: that its scores are low for it,
    /// and the way to a fair one. (What the run recommends is on WHAT IT CAN DO.)
    fn benchmark_disturbed(&mut self, ui: &mut Ui, report: &Report, others: f32, why: Option<&'static str>) {
        let again = if report.mode == Mode::Quick { Action::QuickBenchmark } else { Action::Benchmark };
        let button = ActionButton::primary("RUN AGAIN");
        if strip(ui, Lamp::Amber, t("Other programs were busy during this run"), disturbed_words(report, others), None, button, n("The same run once more"), why).clicked() {
            self.push(again);
        }
    }
    /// The button of what a run recommends was pressed: its settings had, or put back.
    fn take_offer(&mut self, offer: &Offer) {
        if offer.pending.is_empty() {
            self.push(Action::UndoRecommendation);
        } else if let Some(path) = self.benchmarks.report_path() {
            self.push(Action::ApplyRecommendation(path.to_path_buf()));
        }
    }
}

/// OPTIMISE FOR THIS PC as the settings' card shows it (`ta_ui::benchmark::optimise_card`):
/// the latest run of this computer that recommends settings, else why there is none; UNDO's
/// settings; why QUICK RUN cannot be pressed now.
pub(crate) struct OptimiseState {
    /// The run's report file, its recommendation, and what it found in a sentence.
    run: Option<(PathBuf, Recommendation, String)>,
    none: String,
    undo: Option<(ta_config::Graphics, u32)>,
    held: Option<String>,
    /// The latest run of this computer that tried its effects one by one (a full one).
    effects: Option<PathBuf>,
}

impl OptimiseState {
    /// The card's view of it, and what the runs of `benchmarks` it goes by measured.
    pub(crate) fn card<'a>(&'a self, benchmarks: &'a crate::benchmarks::Benchmarks) -> ta_ui::benchmark::Optimise<'a> {
        ta_ui::benchmark::Optimise {
            report: self.run.as_ref().and_then(|(path, ..)| benchmarks.run(path)),
            effects: self.effects.as_ref().and_then(|path| benchmarks.run(path)),
            recommendation: self.run.as_ref().map(|(_, rec, words)| (rec, words.as_str())),
            none: &self.none,
            undo: self.undo.as_ref().map(|(g, limit)| (g, *limit)),
            held: self.held.as_deref(),
        }
    }
}

impl LauncherApp {
    /// APPLY: the settings the run of the report `file` recommends put into the player's, those
    /// before kept for UNDO. Not for a run of another graphics card or version of TA Reborn.
    pub(crate) fn apply_recommendation(&mut self, file: &std::path::Path) {
        let rec = match self.benchmarks.run(file) {
            Some(report) if crate::benchmarks::stale(report, &self.config.graphics.gpu).is_none() => crate::benchmarks::recommendation(report),
            _ => None,
        };
        let Some(rec) = rec else { return };
        if self.benchmarks.apply(&rec, &mut self.config.graphics, &mut self.config.gameplay.unit_limit) {
            self.notify(tf("Recommended settings applied ({level} graphics): the next game starts with them", &[("level", &t(rec.level.label()))]), GREEN);
        }
    }

    /// UNDO: the settings as they were before APPLY, while nothing changed since.
    pub(crate) fn undo_recommendation(&mut self) {
        if self.benchmarks.undo(&mut self.config.graphics, &mut self.config.gameplay.unit_limit) {
            self.notify("Your settings are back as they were before APPLY", WARN);
        }
    }

    /// Settings, GRAPHICS: OPTIMISE FOR THIS PC at its top (the first start's card leads there).
    pub(crate) fn open_optimise(&mut self) {
        self.settings_view.open(ta_ui::settings::Category::Graphics);
        self.page = crate::app::Page::Settings;
    }

    /// OPTIMISE FOR THIS PC's state for the settings' card.
    pub(crate) fn optimise_state(&mut self) -> OptimiseState {
        let gpu = self.config.graphics.gpu.clone();
        let run = self.benchmarks.latest_for(&gpu).map(|(path, report, rec)| {
            let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(report.when);
            let words = tf("The benchmark run {when} recommends {level} graphics for this computer: its slowest frames held {fps} a second in the test.",
                &[("when", &crate::battles::age(when)), ("level", &ta_ui::benchmark::level_name(rec.level)), ("fps", &format!("{:.0}", rec.expected_fps))]);
            (path.to_path_buf(), rec, words)
        });
        let none = match self.benchmarks.runs.first() {
            None => t("No benchmark of this computer yet. A quick run, about a minute and a half, measures it and recommends its settings.").to_string(),
            Some((_, latest)) => match crate::benchmarks::stale(latest, &gpu) {
                Some(crate::benchmarks::Stale::Card(card)) => tf("The last benchmark ran on another graphics card, the {gpu}. A quick run on this one recommends its settings.", &[("gpu", &card)]),
                Some(crate::benchmarks::Stale::Version(version)) => tf("The last benchmark ran in TA Reborn {version}. A quick run in this version recommends its settings.", &[("version", &version)]),
                None => t("The last benchmark has no settings test to go by. A quick run measures one and recommends its settings.").to_string(),
            },
        };
        let undo = self.benchmarks.undo_offered(&self.config.graphics, self.config.gameplay.unit_limit);
        let held = if self.benchmarks.running.is_some() && self.game_running() {
            Some(t("The benchmark is running: its settings come when it ends.").to_string())
        } else if self.detection.install().is_none() {
            Some(t("The original game is needed: see the Play page.").to_string())
        } else if self.game_running() {
            Some(t("The game is running. Close it to run the benchmark.").to_string())
        } else {
            self.start_waits_for().map(|why| t(why).to_string())
        };
        let effects = self.benchmarks.runs.iter().find(|(_, report)| crate::benchmarks::stale(report, &gpu).is_none() && !report.effect_costs().is_empty()).map(|(path, _)| path.clone());
        OptimiseState { run, none, undo, held, effects }
    }

    /// What OPTIMISE FOR THIS PC asked for (`state`: as it showed it), done.
    pub(crate) fn take_optimised(&mut self, asked: Option<ta_ui::benchmark::Optimised>, state: &OptimiseState) {
        use ta_ui::benchmark::Optimised;
        let run = state.run.as_ref().map(|(path, ..)| path.clone());
        match (asked, run) {
            (Some(Optimised::Apply), Some(path)) => self.push(Action::ApplyRecommendation(path)),
            (Some(Optimised::Undo), _) => self.push(Action::UndoRecommendation),
            (Some(Optimised::QuickRun), _) => self.push(Action::QuickBenchmark),
            // (The run it comes of, shown from the top of the Benchmark page.)
            (Some(Optimised::Report), Some(path)) => {
                if let Some(i) = self.benchmarks.runs.iter().position(|(file, _)| *file == path) {
                    self.benchmarks.shown = i;
                    self.bench.tab = Tab::Score;
                }
                self.page = crate::app::Page::Benchmark;
            }
            _ => {}
        }
    }
}

/// The first start's strip's buttons, and what they do: SETTINGS, and OPTIMISE FOR THIS PC beside it
/// (Settings, GRAPHICS, where the benchmark's settings for this computer are).
pub(super) const FIRST_RUN: [(&str, &str); 2] = [
    (n("SETTINGS"), n("What the game starts with: press to change it in Settings")),
    (n("OPTIMISE FOR THIS PC"), n("The settings the benchmark recommends for this computer, each change shown, applied with a click (Settings, Graphics)")),
];

/// A compact, readable report for pasting into a message. Use the selected report's settings
/// and hardware, never today's launcher configuration, so earlier runs remain comparable.
pub(super) fn report_summary(report: &Report) -> String {
    let scores = report.scores();
    let overall = report.overall();
    let antialiasing = if report.tested_msaa <= 1 { t("Off").to_string() } else { format!("{}×", report.tested_msaa) };
    let frame_rates = |stats: Stats| tf("{fps} FPS average · 1% low {low1} · 0.1% low {low01}", &[("fps", &format!("{:.1}", stats.fps)), ("low1", &format!("{:.1}", stats.low1)), ("low01", &format!("{:.1}", stats.low01))]);
    let run = if report.mode == Mode::Quick { t("quick run") } else { t("full run") };
    let mut lines = vec![
        tf("TA Reborn benchmark · {run} · v{version}", &[("run", &run), ("version", &report.version)]),
        tf("{width} × {height} · {level} · render scale {scale}% · antialiasing {samples}", &[("width", &report.width), ("height", &report.height), ("level", &t(report.graphics.preset.label())), ("scale", &format!("{:.0}", report.graphics.render_scale * 100.0)), ("samples", &antialiasing)]),
        skin_summary(report),
        tf("Overall score: {score} ({class})", &[("score", &scores.overall), ("class", &Tier::of(scores.overall).name())]),
        tf("Scores — graphics card: {gpu} · processor: {cpu} · memory: {ram}", &[("gpu", &scores.gpu), ("cpu", &scores.cpu), ("ram", &scores.ram)]),
        tf("Graphics card: {gpu}", &[("gpu", &known(&report.system.gpu))]),
        tf("Processor: {cpu} · memory: {ram}", &[("cpu", &known(&report.system.cpu)), ("ram", &if report.system.ram_mb > 0 { gb(report.system.ram_mb) } else { known("") })]),
        format!("{}: {}", if report.first() { t("ALL THREE") } else { t("ALL SCENES") }, frame_rates(overall)),
    ];
    if report.reduced_motion || report.reduced_flashes {
        lines.push(accessibility_summary(report));
    }
    let battles = score::battle_lines(report);
    if !battles.is_empty() {
        lines.push(format!("{}: {}", t("BATTLE SIZE"), battles.join(" · ")));
    }
    // (The war that grows by its sizes: the whole of it has no pace of its own.)
    for part in report.scenes() {
        let name = part_name(&part.id, report.content).0;
        if part.id == "war" {
            lines.extend(report.war.iter().map(|size| format!("{name}, {} {}: {}", grouped(u64::from(size.units)), t("UNITS"), frame_rates(size.stats))));
        } else {
            lines.push(format!("{name}: {}", frame_rates(part.stats)));
        }
    }
    for (effect, ms, share) in report.effect_costs() {
        lines.push(tf("{effect} costs {ms} ms ({share}%) at High", &[("effect", &t(ta_ui::benchmark::effect_label(effect))), ("ms", &format!("{:.1}", ms.max(0.0))), ("share", &format!("{:.0}", share.max(0.0) * 100.0))]));
    }
    if !report.gpu_timed {
        lines.push(t("This graphics card does not time its own work: its score is read from the frames' times.").to_string());
    }
    if let Some(others) = report.disturbed() {
        lines.push(format!("{}: {}", t("Other programs were busy during this run"), threads_of(report, others)));
    }
    if !report.left_out.is_empty() {
        lines.push(tf("Units left out: {units}. Scores do not compare with complete runs.", &[("units", &report.left_out.join(", "))]));
    }
    lines.join("\n")
}

/// The skins the armies of a run wore, by their names: the player's own, and the enemies'.
fn skins(report: &Report) -> (String, String) {
    let name = |id: &str| super::skins::builtin_name(id).unwrap_or_else(|| id.to_string());
    (name(report.unit_skin()), name(report.enemy_unit_skin()))
}

fn skin_summary(report: &Report) -> String {
    let (friendly, enemy) = skins(report);
    let skin = if report.unit_skin() == report.enemy_unit_skin() {
        tf("Unit skin: {skin}", &[("skin", &friendly)])
    } else {
        tf("Unit skins: yours and allies {friendly} · enemies {enemy}", &[("friendly", &friendly), ("enemy", &enemy)])
    };
    if report.unit_skin() == "reborn" && report.enemy_unit_skin() == "reborn" {
        skin
    } else {
        format!("{skin}. {}", t("Compare scores with the same unit skin."))
    }
}

fn accessibility_summary(report: &Report) -> String {
    let settings = [(n("REDUCED MOTION"), report.reduced_motion), (n("REDUCED FLASHES"), report.reduced_flashes)]
        .into_iter().filter(|(_, enabled)| *enabled).map(|(label, _)| t(label).to_string()).collect::<Vec<_>>().join(" · ");
    format!("{settings}. {}", t("Accessibility effects change rendering work. Compare scores with the same accessibility settings."))
}

/// A paragraph: [`wrapped`] at most [`PROSE`] wide, no word of it alone on its last line.
fn prose(ui: &mut Ui, text: &str, color: Color32) -> egui::Response {
    ui.scope(|ui| {
        let width = widgets::pretty_width(ui, &RichText::new(text), ui.available_width().min(PROSE));
        ui.set_max_width(width);
        wrapped(ui, text, color)
    })
    .inner
}

/// Before the first run: what the benchmark does.
fn about(ui: &mut Ui) {
    let parts = [
        (n("EIGHT SCENES"), n("A sea battle at dawn, a ride in a tank's cockpit through a forest, a thunderstorm, a station in the void, a base rising under the nano-lathes, a war on a metal world that grows until twenty thousand units fight, a lava world's nightfall and a town's fireworks at midnight.")),
        (n("WHAT IT CAN DO"), n("How large a battle this computer keeps smooth, and the same seconds of the storm at Low, Medium, High and Ultra, for the best level that holds 60 frames a second. Then each effect turned off by itself, for what it costs.")),
        (n("THE SCORES"), n("The graphics card, the processor and the memory against the reference computer (an RTX 4080 with a Ryzen 9 5950X), which scores 10,000 in each. A quick run measures them alone, in a minute and a half.")),
    ];
    let mut sheet = sheet::Sheet::on(ui);
    sheet.row(ui, &[1.0; 3], 200.0, |ui, k| {
        widgets::card_title(ui, parts[k].0);
        prose(ui, t(parts[k].1), TEXT);
    });
    sheet.done(ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Shape;
    use ta_config::Preset;
    use ta_config::benchmark::LEVELS;

    #[test]
    fn timeline_scale_includes_simulation_work_without_hidden_gpu_outliers() {
        use ta_config::benchmark::Sample;
        let samples = [Sample { cpu_ms: 4.0, gpu_ms: 7.0, tick_ms: 85.0, ..Default::default() },
            Sample { cpu_ms: 5.0, gpu_ms: 900.0, tick_ms: 120.0, ..Default::default() }];
        let top = run::work_scale(&samples, false).high;
        assert!((120.0..900.0).contains(&top), "all shown tick timings fit without an unmeasured GPU value flattening the chart");
        assert!(run::work_scale(&samples, true).high >= 900.0, "a measured GPU series fits too");
    }

    /// HARDWARE says what the run was drawn with: its skins, and the player's own effects switched off, that
    /// a score is compared with others by.
    #[test]
    fn the_computers_tab_says_what_the_run_was_drawn_with() {
        let (root, ctx, mut app) = launcher("drawn_with");
        app.benchmarks.runs.push((root.join("run.json"), run(Mode::Full, "Test GPU")));
        app.bench.tab = Tab::Hardware;
        for reduced in [false, true] {
            app.benchmarks.runs[0].1.reduced_motion = reduced;
            page(&ctx, &mut app, Vec::new());
            let texts = page(&ctx, &mut app, Vec::new());
            assert!(has(&texts, "UNIT SKIN") && has(&texts, "Reborn") && has(&texts, "GRAPHICS LEVEL"), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
            assert!(!has(&texts, "ENEMY UNITS"), "both armies wore the same");
            assert_eq!(texts.iter().any(|(text, _)| text.contains("REDUCED MOTION")), reduced);
            assert!(texts.iter().any(|(text, _)| text.contains("Test GPU")));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn scales_go_by_doublings() {
        let fps = Doublings { low: 11.0, high: 990.0 };
        assert_eq!(fps.lines(60.0, 200.0, 10.0), [15.0, 30.0, 60.0, 120.0, 240.0, 480.0, 960.0]);
        // (Where they would stand too near each other every second one, the unit always among them.)
        assert_eq!(fps.lines(60.0, 90.0, 20.0), [15.0, 60.0, 240.0, 960.0]);
        assert!((fps.share(60.0) - fps.share(30.0) - (fps.share(480.0) - fps.share(240.0))).abs() < 1e-5);
        assert_eq!((fps.share(5.0), fps.share(11.0), fps.share(2000.0), fps.share(0.0)), (0.0, 0.0, 1.0, 0.0));
        assert_eq!(clock(65.4), "1:05");
    }

    /// Before a first run, with an install: the eight worlds in a row (or two rows) inside the
    /// page however narrow, each tile laid out whether or not its picture could be drawn.
    #[test]
    fn the_worlds_before_a_first_run_keep_inside_the_page() {
        use clap::Parser;
        let root = std::env::temp_dir().join(format!("ta_launcher_bench_worlds_{}", std::process::id()));
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(game.join(file), b"").unwrap();
        }
        let config = root.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.detection = crate::detect::detect(Some(&game), true);
        assert!(app.detection.install().is_some());
        for width in [320.0, 470.0, 880.0, 1400.0] {
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 5000.0))), ..Default::default() };
                let mut bounds = Rect::NOTHING;
                ctx.run_ui(input, |ui| { app.benchmark_page(ui); bounds = ui.min_rect(); }).drop_without_applying_deltas();
                assert!(bounds.max.x <= width + 1.0, "the worlds exceeded {width}: {bounds:?}");
            }
        }
        // (Their pictures were asked for, from that install.)
        let until = std::time::Instant::now() + crate::PATIENCE;
        while app.stills.loading() && std::time::Instant::now() < until {
            ctx.run_ui(egui::RawInput::default(), |ui| app.benchmark_page(ui)).drop_without_applying_deltas();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!app.stills.loading(), "an install whose archives are empty draws nothing, at once");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn benchmark_page_stacks_cards_inside_a_narrow_viewport() {
        use clap::Parser;
        use ta_config::benchmark::{LevelRun, Part};
        let root = std::env::temp_dir().join(format!("ta_launcher_bench_layout_{}", std::process::id()));
        let config = root.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        let stats = Stats { frames: 1000, fps: 100.0, low1: 80.0, frame_ms: 10.0, ..Default::default() };
        for measured in 0..3 {
            match measured {
                0 => {}
                1 => app.benchmarks.runs.push((root.join("sample.json"), Report {
                    format: 1, when: 1_790_000_000, parts: vec![Part { id: "sapphire".into(), stats, ..Default::default() }],
                    levels: LEVELS.iter().map(|&level| LevelRun { level, stats }).collect(), ..Default::default()
                })),
                // (And one of today with everything there is to tell, set against it; and a stress test.)
                _ => {
                    app.benchmarks.runs.insert(0, (root.join("today.json"), run(Mode::Full, "A graphics card with a long name of its own")));
                    app.benchmarks.tests.push((root.join("stress.json"), stressed(&[140.0, 139.0, 130.0, 121.0, 120.0])));
                    app.bench.whole = true;
                }
            }
            for (tab, width) in [Tab::Score, Tab::Ability, Tab::Run, Tab::Hardware, Tab::Runs].into_iter().flat_map(|tab| [320.0, 400.0, 470.0, 680.0, 1120.0].map(|width| (tab, width))) {
                app.bench.tab = tab;
                for _ in 0..3 {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 5000.0))), ..Default::default() };
                    let mut bounds = Rect::NOTHING;
                    ctx.run_ui(input, |ui| { app.benchmark_page(ui); bounds = ui.min_rect(); }).drop_without_applying_deltas();
                    assert!(bounds.min.x >= -1.0 && bounds.max.x <= width + 1.0, "benchmark {measured}, {tab:?} exceeded width {width}: {bounds:?}");
                }
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The earlier runs: each named for a screen reader (when, the run, its score and class; the
    /// one shown, chosen) and reached by the keys; past the latest ten, the rest a click away; a
    /// run picked brings its report up from the top of the page.
    #[test]
    fn earlier_runs_are_named_all_within_reach_and_bring_their_report_up() {
        use clap::Parser;
        use egui::accesskit::{Action as Act, Role, Toggled};
        use ta_config::benchmark::{LevelRun, Part};
        let root = std::env::temp_dir().join(format!("ta_launcher_bench_runs_{}", std::process::id()));
        let config = root.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.config.gameplay.reduced_motion = true;
        let stats = Stats { frames: 1000, fps: 100.0, low1: 80.0, frame_ms: 10.0, ..Default::default() };
        for n in 0..15u64 {
            app.benchmarks.runs.push((root.join(format!("run{n}.json")), Report {
                format: 1, when: 1_790_000_000 - n * 86_400, parts: vec![Part { id: "sapphire".into(), stats, ..Default::default() }],
                levels: LEVELS.iter().map(|&level| LevelRun { level, stats }).collect(), ..Default::default()
            }));
        }
        app.bench.tab = Tab::Runs;
        ctx.enable_accesskit();
        let mut time = 0.0;
        // A frame of the page in a scroll of its own, as the launcher's: the runs named, and how
        // far down the page is.
        let mut frame = |app: &mut LauncherApp, events: Vec<egui::Event>, offset: Option<f32>| {
            time += 0.1;
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1120.0, 700.0))), events, time: Some(time), ..Default::default() };
            let mut down = 0.0;
            let mut output = ctx.run_ui(raw, |ui| {
                let mut area = egui::ScrollArea::vertical().id_salt("benchmark_runs_test").auto_shrink([false, false]);
                if let Some(offset) = offset { area = area.vertical_scroll_offset(offset); }
                down = area.show(ui, |ui| app.benchmark_page(ui)).state.offset.y;
            });
            output.textures_delta.clear();
            let nodes = output.platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default();
            let named: Vec<(String, egui::accesskit::Rect, bool, bool, Role)> = nodes.into_iter().filter_map(|(_, node)| Some((node.label()?.to_string(), node.bounds()?,
                node.supports_action(Act::Focus), node.toggled() == Some(Toggled::True), node.role()))).collect();
            (named, down)
        };
        let click = |at: egui::Pos2| [vec![egui::Event::PointerMoved(at)],
            vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
            vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]];
        // (The runs' rows, from the top of the page down.)
        let runs = |named: &[(String, egui::accesskit::Rect, bool, bool, Role)]| {
            let mut rows = named.iter().filter(|n| n.0.contains("first benchmark")).cloned().collect::<Vec<_>>();
            rows.sort_by(|a, b| a.1.y0.total_cmp(&b.1.y0));
            rows
        };
        // (Down to the foot of the page, where the runs are.)
        let mut named = frame(&mut app, Vec::new(), Some(100_000.0)).0;
        for _ in 0..3 { named = frame(&mut app, Vec::new(), None).0; }
        let listed = runs(&named);
        assert_eq!(listed.len(), 10, "the latest ten");
        assert!(listed.iter().all(|n| n.2), "each reached by the keys");
        let overall = app.benchmarks.runs[0].1.scores().overall;
        assert!(listed[0].0.ends_with(&format!(": {overall}, {}", Tier::of(overall).name())), "named with its score and class: {:?}", listed[0].0);
        assert!(listed.iter().all(|n| n.4 == Role::Button));
        assert!(listed[0].3 && listed[1..].iter().all(|n| !n.3), "the one shown is the chosen one");
        let more = named.iter().find(|n| n.0 == "SHOW 5 MORE").expect("the rest a click away").1;
        for events in click(egui::pos2(((more.x0 + more.x1) / 2.0) as f32, ((more.y0 + more.y1) / 2.0) as f32)) { frame(&mut app, events, None); }
        frame(&mut app, Vec::new(), Some(100_000.0));
        for _ in 0..3 { named = frame(&mut app, Vec::new(), None).0; }
        assert_eq!(runs(&named).len(), 15, "all of them, on asking");
        // (The twelfth picked: its report comes up from the top of the page.)
        let row = runs(&named)[11].1;
        let mut down = f32::MAX;
        for events in click(egui::pos2(((row.x0 + row.x1) / 2.0) as f32, ((row.y0 + row.y1) / 2.0) as f32)) { down = frame(&mut app, events, None).1; }
        for _ in 0..20 { down = frame(&mut app, Vec::new(), None).1; }
        assert_eq!(app.benchmarks.shown, 11);
        assert!(down < 1.0, "the page is back at its top: {down}");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn what_a_computer_can_do_fits_narrow_viewports() {
        use ta_config::benchmark::{LevelRun, WAR, WarStep};
        let stats = |fps: f32| Stats { frames: 300, fps, low1: fps * 0.97, frame_ms: 1000.0 / fps, frame_p90: 1030.0 / fps, gpu_ms: 0.7, cpu_ms: 0.4, ..Default::default() };
        let report = Report { width: 5120, height: 2160, gpu_timed: true, levels: LEVELS.iter().map(|&level| LevelRun { level, stats: stats(1234.0) }).collect(),
            war: WAR.iter().map(|&units| WarStep { units, stats: stats(1_250_000.0 / units as f32) }).collect(), ..Default::default() };
        let offer = Offer { rec: report.recommend(), stale: None, pending: Vec::new(), applied: None };
        for width in [240.0, 320.0, 470.0, 720.0] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut bounds = Rect::NOTHING;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { ability::show(ui, &report, Some(&offer), Preset::High, 1_500); bounds = ui.min_rect(); });
            output.textures_delta.clear();
            assert!(bounds.max.x <= width + 1.0, "chart layout exceeded {width}: {bounds:?}");
            for clipped in output.shapes {
                if let Shape::Text(text) = clipped.shape {
                    assert!(text.pos.x + text.galley.size().x <= width + 1.0, "chart text overflow at {width}: {}", text.galley.job.text);
                }
            }
        }
    }

    #[test]
    fn shared_results_use_report_settings_and_exclude_the_settings_test() {
        use ta_config::benchmark::{Part, System};
        let report = Report {
            version: "2.1.0".into(), width: 2560, height: 1440, tested_msaa: 4,
            graphics: ta_config::Graphics { preset: Preset::High, render_scale: 0.75, ..Default::default() },
            system: System { gpu: "Test GPU".into(), cpu: "Test CPU".into(), ram_mb: 32768, ..Default::default() },
            parts: vec![
                Part { id: "sapphire".into(), stats: Stats { frames: 600, frame_ms: 10.0, fps: 100.0, low1: 80.0, low01: 60.0, ..Default::default() }, ..Default::default() },
                Part { id: "settings".into(), stats: Stats { frames: 6000, fps: 999.0, ..Default::default() }, ..Default::default() },
                Part { id: "highland".into(), stats: Stats { frames: 300, frame_ms: 20.0, fps: 50.0, low1: 40.0, low01: 30.0, ..Default::default() }, ..Default::default() },
            ],
            left_out: vec!["CORKROG".into()],
            ..Default::default()
        };
        let summary = report_summary(&report);
        assert!(summary.contains("v2.1.0"));
        assert!(summary.contains("2560 × 1440 · HIGH · render scale 75% · antialiasing 4×"));
        assert!(summary.contains("Unit skin: Reborn"));
        assert!(!summary.contains("Compare scores with the same unit skin"));
        assert!(summary.contains("Test GPU") && summary.contains("Test CPU") && summary.contains("32 GB"));
        assert!(summary.contains("ALL THREE: 75.0 FPS average · 1% low 40.0 · 0.1% low 30.0"));
        assert!(summary.contains("SAPPHIRE REACH: 100.0 FPS") && summary.contains("HIGHLAND RIFT: 50.0 FPS"));
        assert!(!summary.contains("999.0 FPS") && !summary.contains("SETTINGS TEST"));
        assert!(summary.contains("does not time its own work") && summary.contains("Units left out: CORKROG"));
        assert!(!summary.contains("Accessibility effects"));
        let reduced = Report { reduced_motion: true, reduced_flashes: true, ..report };
        let summary = report_summary(&reduced);
        assert!(summary.contains("REDUCED MOTION · REDUCED FLASHES"));
        assert!(summary.contains("Compare scores with the same accessibility settings"));
    }

    /// How large its battles are is among what is copied of a run, and the war that grows by its sizes: the whole of it
    /// has no pace of its own.
    #[test]
    fn shared_results_tell_the_battles_by_their_sizes() {
        let summary = report_summary(&run(Mode::Full, "Test GPU"));
        let sizes: Vec<&str> = summary.lines().filter(|line| line.starts_with("REACTOR GRID")).collect();
        assert!(sizes.len() == ta_config::benchmark::WAR.len() && sizes[0].starts_with("REACTOR GRID, 1,250 UNITS: "), "{summary}");
        assert!(summary.lines().any(|line| line.starts_with("BATTLE SIZE: ") && line.contains(" units at 60 frames a second · ")), "{summary}");
    }

    #[test]
    fn shared_results_identify_the_recorded_skin_and_comparison_requirement() {
        for (id, name) in [("christmas", "Christmas"), ("builtin:tiger", "Tiger"), ("my-custom-armour", "my-custom-armour")] {
            let report = Report { rendered_unit_skin: Some(id.into()), ..Default::default() };
            let summary = report_summary(&report);
            assert!(summary.contains(&format!("Unit skin: {name}")), "{summary}");
            assert!(summary.contains("Compare scores with the same unit skin."));
        }
        let split = Report { rendered_unit_skin: Some("winter".into()), rendered_enemy_unit_skin: Some("desert".into()), ..Default::default() };
        let summary = report_summary(&split);
        assert!(summary.contains("yours and allies winter · enemies desert"));
        assert!(summary.contains("Compare scores with the same unit skin."));
        let camo = Report { rendered_unit_skin: Some("builtin:winter".into()), rendered_enemy_unit_skin: Some("builtin:desert".into()), ..Default::default() };
        let summary = report_summary(&camo);
        assert!(summary.contains("yours and allies Winter · enemies Desert"));
        assert!(!summary.contains("builtin:"));
        let heritage = Report { rendered_unit_skin: Some("builtin:heritage".into()), ..Default::default() };
        let summary = report_summary(&heritage);
        assert!(summary.contains("Unit skin: Heritage"));
        assert!(!summary.contains("builtin:"));
        // Older reports saved the selected pack even though the benchmark rendered Reborn.
        let legacy = Report { graphics: ta_config::Graphics { unit_skin: "christmas".into(), ..Default::default() }, ..Default::default() };
        let summary = report_summary(&legacy);
        assert!(summary.contains("Unit skin: Reborn"));
        assert!(!summary.contains("Compare scores with the same unit skin."));
    }

    /// A launcher of its own (offline, no game found by itself), and its folder.
    fn launcher(name: &str) -> (std::path::PathBuf, egui::Context, LauncherApp) {
        use clap::Parser;
        let root = std::env::temp_dir().join(format!("ta_launcher_bench_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        ta_ui::motion::set_reduced(&ctx, true);
        (root, ctx, app)
    }

    /// TA's own install, as the launcher finds it (empty files: enough to start nothing).
    fn fake_ta(app: &mut LauncherApp, root: &std::path::Path) {
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(game.join(file), b"").unwrap();
        }
        app.detection = crate::detect::detect(Some(&game), true);
        assert!(app.detection.install().is_some());
    }

    /// A run of this version that recommends settings: every level measured, Medium the highest
    /// holding 60 frames a second (`mode`: how long a run), on the graphics card `gpu`.
    fn run(mode: Mode, gpu: &str) -> Report {
        use ta_config::benchmark::{CONTENT, FORMAT, LevelRun, Part, SCORED_BY, System, WAR, WarStep};
        let stats = |fps: f32| Stats { frames: 1000, fps, low1: fps * 0.8, frame_ms: 1000.0 / fps, frame_p90: 1100.0 / fps, cpu_ms: 4.0, gpu_ms: 900.0 / fps, ..Default::default() };
        let part = |id: &str, stats: Stats| Part { id: id.into(), stats, ..Default::default() };
        Report {
            format: FORMAT, content: CONTENT, scored_by: SCORED_BY, mode, version: env!("CARGO_PKG_VERSION").into(), when: 1_790_000_000, tested_msaa: 4, width: 1920, height: 1080, gpu_timed: true,
            system: System { gpu: gpu.into(), ..Default::default() },
            parts: vec![part("highland", stats(160.0)), part("war", Stats { units: 20_000, tick_ms: 9.0, ..stats(90.0) })],
            levels: LEVELS.iter().zip([200.0, 90.0, 60.0, 50.0]).map(|(&level, fps)| LevelRun { level, stats: stats(fps) }).collect(),
            war: WAR.iter().zip([300.0, 200.0, 130.0, 70.0, 20.0]).map(|(&units, fps)| WarStep { units, stats: Stats { units, tick_ms: units as f32 / 1_000.0, ..stats(fps) } }).collect(),
            ..Default::default()
        }
    }

    /// A stress test of this version, its rounds at these rates.
    fn stressed(rounds: &[f32]) -> Report {
        let round = |fps: f32| Stats { frames: 1200, fps, low1: fps * 0.8, frame_ms: 1000.0 / fps, ..Default::default() };
        Report { rounds: rounds.iter().copied().map(round).collect(), ..run(Mode::Stress, "") }
    }

    /// A frame of the page in a window `width` points wide (`events` given it): every word drawn,
    /// and where.
    fn page(ctx: &egui::Context, app: &mut LauncherApp, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        fn walk(shape: &Shape, into: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Text(text) => into.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()))),
                Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, into)),
                _ => {}
            }
        }
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 5000.0))), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| app.benchmark_page(ui));
        output.textures_delta.clear();
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut texts);
        }
        texts
    }

    fn has(texts: &[(String, Rect)], words: &str) -> bool {
        texts.iter().any(|(text, _)| text == words)
    }

    /// A click on `words` (pressed, then let go a frame later): the actions it asked for.
    fn click(ctx: &egui::Context, app: &mut LauncherApp, words: &str) -> Vec<Action> {
        let texts = page(ctx, app, Vec::new());
        let at = texts.iter().find(|(text, _)| text == words).unwrap_or_else(|| panic!("{words}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>())).1.center();
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        app.actions.clear();
        page(ctx, app, vec![egui::Event::PointerMoved(at), press(true)]);
        page(ctx, app, vec![press(false)]);
        std::mem::take(&mut app.actions)
    }

    /// APPLY lists every setting it changes, before and after, and keeps the player's settings for
    /// UNDO, which puts them back while nothing changed since; a change after APPLY forgets them.
    /// A run of another graphics card or version recommends, and says why it is not applied.
    #[test]
    fn apply_lists_every_change_undo_puts_them_back_and_only_this_computers_runs_apply() {
        let (root, ctx, mut app) = launcher("apply");
        // (The graphics card the game last started on: the run's.)
        app.config.graphics.gpu = "Test GPU".into();
        let file = root.join("run.json");
        app.benchmarks.runs.push((file.clone(), run(Mode::Full, "Test GPU")));
        // The player's own settings: High's, the trees and the weather off.
        Preset::High.apply(&mut app.config.graphics);
        (app.config.graphics.trees_3d, app.config.graphics.weather) = (false, false);
        app.config.graphics.preset = app.config.graphics.matching_preset();
        app.config.gameplay.unit_limit = 20_000;
        let mine = (app.config.graphics.clone(), app.config.gameplay.unit_limit);
        app.bench.tab = Tab::Ability;
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        let texts = page(&ctx, &mut app, Vec::new());
        for words in ["WHAT APPLY CHANGES", "GRAPHICS LEVEL", "SHADOWS", "3D TREES AND ROCKS", "WEATHER", "AMBIENT OCCLUSION", "UNIT LIMIT", "APPLY THESE SETTINGS"] {
            assert!(has(&texts, words), "{words}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        }
        assert!(has(&texts, "20,000 a player") && has(&texts, "Custom"), "before, as the player has them");
        assert!(matches!(click(&ctx, &mut app, "APPLY THESE SETTINGS").as_slice(), [Action::ApplyRecommendation(asked)] if *asked == file));
        app.apply_recommendation(&file);
        assert!(app.config.graphics.trees_3d && app.config.gameplay.unit_limit < 20_000, "applied");
        let texts = page(&ctx, &mut app, Vec::new());
        for words in ["WHAT APPLY CHANGED", "UNDO"] {
            assert!(has(&texts, words), "{words}");
        }
        // (So does the strip under the plate.)
        app.bench.tab = Tab::Score;
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, "✔ APPLIED") && has(&texts, "UNDO") && !has(&texts, "WHAT APPLY CHANGED"));
        app.bench.tab = Tab::Ability;
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        // (It stands where APPLY was: the second click of a double click on that is not for it.)
        assert!(click(&ctx, &mut app, "UNDO").is_empty(), "taken a moment later");
        for _ in 0..36 {
            page(&ctx, &mut app, Vec::new());
        }
        assert!(matches!(click(&ctx, &mut app, "UNDO").as_slice(), [Action::UndoRecommendation]));
        app.undo_recommendation();
        assert_eq!((app.config.graphics.clone(), app.config.gameplay.unit_limit), mine, "put back as they were");
        // Applied again, then a setting changed: UNDO is no more.
        app.apply_recommendation(&file);
        app.config.graphics.bloom = !app.config.graphics.bloom;
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(!has(&texts, "UNDO"));
        let changed = app.config.graphics.clone();
        app.undo_recommendation();
        assert_eq!(app.config.graphics, changed, "nothing put back over the change");
        // Another graphics card's run: what it recommends, why it is not applied, no APPLY.
        app.config.graphics = mine.0.clone();
        app.config.graphics.gpu = "Another GPU".into();
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, "This run was on another graphics card, the Test GPU: run the benchmark on this one for its settings."));
        assert!(!has(&texts, "APPLY THESE SETTINGS"));
        app.apply_recommendation(&file);
        assert!(!app.config.graphics.trees_3d, "not applied");
        // Another version's.
        app.config.graphics.gpu = "Test GPU".into();
        app.benchmarks.runs[0].1.version = "0.9.0".into();
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, "This run was in TA Reborn 0.9.0: run the benchmark again for this version's settings."));
        assert!(!has(&texts, "APPLY THESE SETTINGS"));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A full run and a quick one are a press each; what keeps a run from starting is said under them, and a run
    /// asked for anyway stays on the page saying why it did not start; a run under way has STOP.
    #[test]
    fn a_run_is_a_press_away_a_refused_run_says_why_and_a_run_stops() {
        let (root, ctx, mut app) = launcher("runs");
        fake_ta(&mut app, &root);
        app.benchmarks.runs.push((root.join("quick.json"), run(Mode::Quick, "")));
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, "SHARE SCORE"), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        assert!(matches!(click(&ctx, &mut app, "FULL RUN").as_slice(), [Action::Benchmark]));
        assert!(matches!(click(&ctx, &mut app, "QUICK RUN").as_slice(), [Action::QuickBenchmark]));
        // The Supreme Commander import's next part about to start: why, in words; no run starts.
        app.supcom.wizard.open(crate::supcom_wizard::Kind::First, &[crate::supcom::Tab::Music]);
        app.supcom.wizard.begin(vec![crate::supcom::Tab::Music]);
        let why = "Wait for the Supreme Commander imports being made, then start the game.";
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, why), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        assert!(click(&ctx, &mut app, "FULL RUN").is_empty() && click(&ctx, &mut app, "QUICK RUN").is_empty(), "held");
        app.page = crate::app::Page::Benchmark;
        app.apply(Action::Benchmark, &eframe::Frame::_new_kittest());
        assert_eq!(app.page, crate::app::Page::Benchmark, "a run refused stays on its page");
        assert!(app.benchmarks.not_started && app.benchmarks.stopped.as_deref() == Some(why) && app.benchmarks.running.is_none());
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, "THE BENCHMARK DID NOT START"));
        // A run under way: STOP, which ends it.
        app.supcom.wizard = Default::default();
        app.show("benchmark-running");
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, "STOP") && !has(&texts, "FULL RUN") && !has(&texts, "SHARE SCORE"), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        assert!(matches!(click(&ctx, &mut app, "STOP").as_slice(), [Action::StopBenchmark]));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// How large a battle stays smooth is told on the plate and in WHAT IT CAN DO, with what each level comes to: at the
    /// run's own size as measured, at the others worked out; a report from before that was measured says how to have it.
    #[test]
    fn what_a_computer_can_do_is_told_in_battles_and_in_levels() {
        let (root, ctx, mut app) = launcher("ability");
        app.benchmarks.runs.push((root.join("run.json"), run(Mode::Full, "")));
        let battle = ta_ui::benchmark::battle_words(app.benchmarks.report().unwrap().battle(60.0));
        assert!(battle.contains(','), "{battle}");
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(has(&texts, "SMOOTH BATTLES") && has(&texts, &battle), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        app.bench.tab = Tab::Ability;
        let texts = page(&ctx, &mut app, Vec::new());
        for words in ["BATTLE SIZE", "SMOOTH BATTLES", "LARGEST BATTLES", "GRAPHICS LEVELS", "1920 × 1080", "2560 × 1440", "3840 × 2160", "MEASURED", "WORKED OUT", "RECOMMENDED", &battle] {
            assert!(has(&texts, words), "{words}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        }
        assert!(has(&texts, "90") && texts.iter().any(|(text, _)| text.starts_with('~')), "Medium as it was measured, and what is worked out marked so");
        // Of the benchmark before: no battle sizes, and how to have them.
        app.benchmarks.runs[0].1.war.clear();
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(!has(&texts, "LARGEST BATTLES") && texts.iter().any(|(text, _)| text.starts_with("Run the benchmark again to see how large a battle")));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Two runs are set against each other: what has come of the scores, and on asking of each scene, and what the one
    /// had otherwise than the other; those of different benchmarks by their scores alone.
    #[test]
    fn a_run_is_set_against_another() {
        let (root, ctx, mut app) = launcher("against");
        let mut before = run(Mode::Full, "");
        before.when -= 86_400 * 3;
        before.system.driver = "NVIDIA 617.42".into();
        before.parts[0].stats.fps = 128.0;
        let mut now = run(Mode::Full, "");
        now.system.driver = "NVIDIA 620.01".into();
        app.benchmarks.runs.extend([(root.join("now.json"), now), (root.join("before.json"), before)]);
        app.bench.tab = Tab::Runs;
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        let texts = page(&ctx, &mut app, Vec::new());
        for words in ["THE SCORES OVER TIME", "THIS RUN AGAINST ANOTHER", "OVERALL SCORE", "SMOOTH BATTLES"] {
            assert!(has(&texts, words), "{words}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        }
        assert!(!has(&texts, "WHAT WAS DIFFERENT"));
        let at = texts.iter().find(|(text, _)| text == "EVERY SCENE, AND WHAT WAS DIFFERENT").expect("the way to them").1.center();
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        page(&ctx, &mut app, vec![egui::Event::PointerMoved(at), press(true)]);
        page(&ctx, &mut app, vec![press(false)]);
        let texts = page(&ctx, &mut app, Vec::new());
        for words in ["WHAT WAS DIFFERENT", "DRIVER", "128 → 160", "▲ 25%"] {
            assert!(has(&texts, words), "{words}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        }
        assert!(!has(&texts, "VERSION") && !has(&texts, "GRAPHICS LEVEL"), "what was the same is not told");
        app.benchmarks.runs[1].1.content = 2;
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(!has(&texts, "128 → 160") && texts.iter().any(|(text, _)| text.starts_with("One of the two is of an earlier benchmark")));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A run's score, and a few runs told over time, fill the window to where the page fades at its foot: with
    /// nothing under them there is no bar beside them.
    #[test]
    fn what_fits_the_window_has_no_bar() {
        use crate::app::driven::Driven;
        for pixels in [vec2(1120.0, 720.0), vec2(1283.0, 801.0), vec2(1920.0, 1080.0)] {
            let (mut driven, _store, _) = Driven::new(&format!("no_bar_{}", pixels.x), &["Kestrel"], pixels);
            let mut before = run(Mode::Full, "");
            before.when -= 86_400 * 3;
            driven.app.benchmarks.runs = vec![(driven.root.join("now.json"), run(Mode::Full, "")), (driven.root.join("before.json"), before)];
            driven.app.open_page(crate::app::Page::Benchmark);
            for (tab, runs) in [(Tab::Score, 2), (Tab::Runs, 1)] {
                driven.app.benchmarks.runs.truncate(runs);
                driven.app.bench.tab = tab;
                driven.settle();
                let bars: Vec<Rect> = driven.spoken.iter().filter(|one| one.name.starts_with("Scroll content")).map(|one| one.rect).collect();
                assert!(bars.is_empty(), "{tab:?} at {pixels:?}: {bars:?}");
            }
            driven.done();
        }
    }

    /// A run made while other programs had the processor busy says so where its settings would be offered, with the way
    /// to a fair one; what the desktop takes of it at all times is no word's worth.
    #[test]
    fn a_run_beside_busy_programs_says_so() {
        let (root, ctx, mut app) = launcher("disturbed");
        fake_ta(&mut app, &root);
        let mut busy = run(Mode::Quick, "");
        (busy.system.threads, busy.others) = (32, Some(5.2));
        let mut before = run(Mode::Quick, "");
        (before.system.threads, before.others) = (32, Some(0.4));
        before.when -= 7_200;
        app.benchmarks.runs.extend([(root.join("busy.json"), busy), (root.join("before.json"), before)]);
        let shown = |app: &mut LauncherApp| {
            for _ in 0..3 {
                page(&ctx, app, Vec::new());
            }
            page(&ctx, app, Vec::new())
        };
        let texts = shown(&mut app);
        assert!(has(&texts, "Other programs were busy during this run") && has(&texts, "RUN AGAIN"), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        assert!(texts.iter().any(|(text, _)| text.starts_with("They kept 5 of the processor's 32 threads at work")));
        assert!(!has(&texts, "APPLY THESE SETTINGS"), "one thing at a time");
        let at = texts.iter().find(|(text, _)| text == "RUN AGAIN").unwrap().1.center();
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        page(&ctx, &mut app, vec![egui::Event::PointerMoved(at), press(true)]);
        page(&ctx, &mut app, vec![press(false)]);
        assert!(matches!(app.actions.pop(), Some(Action::QuickBenchmark)), "the same run once more");
        // What it can do has it too, who was busy first, and there the settings are still to be had.
        app.bench.tab = Tab::Ability;
        let texts = shown(&mut app);
        assert!(texts.iter().any(|(text, _)| text.starts_with("Other programs were busy during this run\nThey kept 5 of the processor's 32 threads at work")));
        // And beside another run it is one of the differences.
        (app.bench.tab, app.bench.whole) = (Tab::Runs, true);
        assert!(has(&shown(&mut app), "OTHER PROGRAMS"));
        // The run before it was left alone.
        (app.bench.tab, app.benchmarks.shown) = (Tab::Score, 1);
        assert!(!has(&shown(&mut app), "Other programs were busy during this run"));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The stress test is a press away under HARDWARE, and what the latest came to stands beside it: that the computer
    /// kept its pace, or that it slowed down and what to look at. One that has just come in is shown there.
    #[test]
    fn a_stress_test_is_told_beside_the_computer() {
        let (root, ctx, mut app) = launcher("stress");
        fake_ta(&mut app, &root);
        app.benchmarks.runs.push((root.join("run.json"), run(Mode::Full, "")));
        app.bench.tab = Tab::Hardware;
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(texts.iter().any(|(text, _)| text == "There has been none on this computer yet."), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        assert!(matches!(click(&ctx, &mut app, "RUN STRESS TEST").as_slice(), [Action::StressTest]));
        app.bench.tab = Tab::Score;
        for (rounds, word, advice) in [(&[122.0, 139.0, 140.0, 138.5, 139.0][..], "STEADY", false), (&[140.0, 139.0, 128.0, 121.0, 119.0], "SLOWED DOWN", true)] {
            app.benchmarks.tests.insert(0, (root.join("stress.json"), stressed(rounds)));
            app.benchmarks.tested = true;
            page(&ctx, &mut app, Vec::new());
            assert_eq!(app.bench.tab, Tab::Hardware, "it is shown where it is told");
            let texts = page(&ctx, &mut app, Vec::new());
            assert!(has(&texts, word), "{word}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
            assert_eq!(texts.iter().any(|(text, _)| text.starts_with("Check the computer's cooling")), advice);
        }
        app.show("benchmark-running:stress");
        let texts = page(&ctx, &mut app, Vec::new());
        assert!(texts.iter().any(|(text, _)| text.starts_with("STRESS TEST")) && has(&texts, "STOP"), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// FULL RUN double clicked starts a run and leaves it running: STOP comes up in its place, and takes no
    /// click while the start is on show; nor does a key held down since press it. With the keys the focus is
    /// on it from the start.
    #[test]
    fn the_second_click_on_run_does_not_stop_it() {
        let (root, ctx, mut app) = launcher("double_run");
        fake_ta(&mut app, &root);
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        assert!(matches!(click(&ctx, &mut app, "FULL RUN").as_slice(), [Action::Benchmark]));
        app.show("benchmark-running");
        app.launching = Some(0.0);
        assert!(click(&ctx, &mut app, "STOP").is_empty(), "the second click");
        app.launching = None;
        assert!(matches!(click(&ctx, &mut app, "STOP").as_slice(), [Action::StopBenchmark]));
        drop(app);
        let _ = std::fs::remove_dir_all(root);

        let (root, ctx, mut app) = launcher("keys_run");
        ta_ui::tooltip::follow_focus(&ctx, true);
        fake_ta(&mut app, &root);
        for _ in 0..3 {
            page(&ctx, &mut app, Vec::new());
        }
        let at = page(&ctx, &mut app, Vec::new()).iter().find(|(text, _)| text == "FULL RUN").unwrap().1.center();
        let run = ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, widgets)| widgets.iter()).filter(|w| w.sense.senses_click() && w.rect.contains(at)).last().map(|w| w.id)).unwrap();
        ctx.memory_mut(|m| m.request_focus(run));
        let enter = |pressed| vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() }];
        page(&ctx, &mut app, enter(true));
        assert!(matches!(app.actions.as_slice(), [Action::Benchmark]));
        app.actions.clear();
        app.show("benchmark-running");
        for launching in [Some(0.0), None] {
            app.launching = launching;
            for _ in 0..20 {
                page(&ctx, &mut app, enter(true));
                assert!(app.actions.is_empty(), "Enter held down since");
            }
            assert!(ctx.memory(|m| m.focused()).is_some());
        }
        page(&ctx, &mut app, enter(false));
        page(&ctx, &mut app, enter(true));
        assert!(matches!(app.actions.as_slice(), [Action::StopBenchmark]), "pressed anew");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What was run, when and at what size is said on the plate however narrow that is, as much of it as there is
    /// room for, clear of every other word there (at 200% it ran over its card's frame, in German off the page).
    #[test]
    fn the_runs_line_keeps_to_the_plate() {
        let (root, ctx, mut app) = launcher("runs_line");
        fake_ta(&mut app, &root);
        app.benchmarks.runs.push((root.join("run.json"), Report { width: 3840, height: 2160, ..run(Mode::Quick, "") }));
        let inset = metal::pipe_inset(4.0);
        for width in [320.0, 400.0, 470.0, 560.0, 700.0, 940.0, 1280.0] {
            let mut shown = Vec::new();
            let mut card = Rect::NOTHING;
            for _ in 0..4 {
                fn walk(shape: &Shape, into: &mut Vec<(String, Rect)>) {
                    match shape {
                        Shape::Text(text) => into.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()))),
                        Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, into)),
                        _ => {}
                    }
                }
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 5000.0))), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    card = ui.max_rect();
                    app.benchmark_page(ui);
                });
                output.textures_delta.clear();
                shown.clear();
                output.shapes.iter().for_each(|clipped| walk(&clipped.shape, &mut shown));
            }
            let scored = shown.iter().find(|(text, _)| text.starts_with("QUICK RUN  ·  ") || (width < 400.0 && text.starts_with("QUICK RUN"))).unwrap_or_else(|| panic!("{width}: {shown:?}")).1;
            assert!(scored.min.x >= card.min.x + inset && scored.max.x <= card.max.x - inset, "{width}: {scored:?} in {card:?}");
            let words: Vec<_> = shown.iter().filter(|(text, rect)| !text.starts_with("QUICK RUN") && rect.intersects(scored.shrink(1.0))).collect();
            assert!(words.is_empty(), "{width}: over {words:?}");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// OPTIMISE FOR THIS PC in Settings, GRAPHICS: the latest run of this computer, with its
    /// report a click away; none of this graphics card or version: why, and QUICK RUN. The first
    /// start's card leads there.
    #[test]
    fn optimise_for_this_pc_takes_the_latest_run_of_this_computer() {
        use ta_ui::benchmark::Optimised;
        let (root, _ctx, mut app) = launcher("optimise");
        fake_ta(&mut app, &root);
        let state = app.optimise_state();
        assert!(state.run.is_none() && state.none.starts_with("No benchmark of this computer yet."));
        app.config.graphics.gpu = "This GPU".into();
        app.benchmarks.runs.push((root.join("theirs.json"), run(Mode::Full, "Another GPU")));
        app.benchmarks.runs.push((root.join("ours.json"), run(Mode::Quick, "This GPU")));
        let state = app.optimise_state();
        assert_eq!(state.run.as_ref().map(|(path, ..)| path.clone()), Some(root.join("ours.json")), "this computer's, though not the newest");
        app.take_optimised(Some(Optimised::Report), &state);
        assert_eq!((app.page, app.benchmarks.shown), (crate::app::Page::Benchmark, 1), "its report shown");
        app.take_optimised(Some(Optimised::Apply), &state);
        assert!(matches!(app.actions.pop(), Some(Action::ApplyRecommendation(asked)) if asked == root.join("ours.json")));
        app.benchmarks.runs.pop();
        let state = app.optimise_state();
        assert!(state.run.is_none() && state.none.starts_with("The last benchmark ran on another graphics card, the Another GPU."), "{}", state.none);
        app.take_optimised(Some(Optimised::QuickRun), &state);
        assert!(matches!(app.actions.pop(), Some(Action::QuickBenchmark)));
        app.open_optimise();
        assert_eq!((app.page, app.settings_view.category()), (crate::app::Page::Settings, ta_ui::settings::Category::Graphics));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
