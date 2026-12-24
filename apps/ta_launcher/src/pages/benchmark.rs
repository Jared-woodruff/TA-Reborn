//! Benchmark page: the game's benchmark run from here (eight scenes on TA Reborn's own worlds
//! and two tests, about five minutes, or its quick run, at the player's settings) and its report.
//! Over it all stands the plate with the score (`pages/score.rs`); under that what there is to do with
//! it, the settings it recommends, applied with a press; and the rest a tab each: those settings and the
//! test they come from, the run in time and scene by scene, where the graphics card's time goes and what
//! each effect costs, this computer, and the runs before.

use std::path::PathBuf;

use ta_ui::tooltip::TooltipExt as _;
use egui::{Align, Align2, Color32, CornerRadius, Layout, Mesh, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};
use ta_config::Preset;
use ta_config::benchmark::{Effect, FRAME_BUCKETS, LEVELS, Mode, Note, Recommendation, Report, Sample, Stats, TARGET_FPS, Tier, pictures_dir};
use ta_ui::benchmark::{Change, SCENES};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::steel::{self, Lamp, Works};

use super::posters::Framed;
use super::score::{self, CPU, GPU, RAM, Scoreboard, Seen, Share, Tells, WORLDS, tier_color};
use super::{caption_width, field_with, page_head_about, wrapped};
use crate::app::{Action, LauncherApp};
use crate::library::screen::{self, Screen};
use crate::theme::*;
use crate::widgets::{self, ActionButton, Mark, caption};

/// The frame rate's colour, beside the parts' (`score.rs`).
const FPS: Color32 = CREAM;
/// Prose keeps its own measure in a wide page (about 75 letters a line, as a book's): a paragraph
/// wraps here rather than across a card 1600 points wide.
const PROSE: f32 = 760.0;
/// Between the page's parts; and how high its tabs are.
const APART: f32 = 10.0;
const TABS: f32 = 28.0;
/// How high the strip with the settings that suit this computer is at least; and how much of what comes under the tabs
/// is in sight at first.
const OFFER: f32 = 48.0;
const NEXT: f32 = 34.0;
/// From how wide a page two cards stand side by side.
const TWO: f32 = 1000.0;

/// What is told of a run under its plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Settings,
    Run,
    Card,
    Computer,
    Runs,
}

/// What the page keeps from one frame to the next.
#[derive(Default)]
pub(crate) struct Bench {
    board: Scoreboard,
    /// The tab chosen. (Until one is: the settings while there is something to be done with them, else the run.)
    tab: Option<Tab>,
    /// Every run is listed, not only the latest.
    all: bool,
    /// The run on the plate is to be shown around: once it is there; and its card.
    to_share: bool,
    pub(super) share: Option<Share>,
}

impl Bench {
    /// The run on the plate is to be made into a card.
    pub(crate) fn asks_to_share(&mut self) {
        self.to_share = true;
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

/// A scene's name (the worlds' are names: not translated) and its moment (translated), as the
/// report's benchmark had them (`first`: the first benchmark's).
fn part_name(id: &str, first: bool) -> (&'static str, &'static str) {
    match ta_ui::benchmark::scene(id, first) {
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

/// A round step for an axis about `raw` long.
fn nice_step(raw: f32) -> f32 {
    let power = 10f32.powf(raw.max(1e-3).log10().floor());
    let m = raw / power;
    let step = if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 2.5 {
        2.5
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    };
    step * power
}

/// An axis from 0 that holds `max`: its top and its step.
fn axis(max: f32) -> (f32, f32) {
    let step = nice_step(max.max(1e-3) / 4.0);
    ((max / step).ceil().max(1.0) * step, step)
}

/// Every visible work series must fit, including ticks longer than the average
/// frame's CPU work. Untimed GPU samples are not drawn and must not flatten it.
fn work_axis(samples: &[Sample], gpu_timed: bool) -> (f32, f32) {
    let most = samples.iter().map(|s| s.cpu_ms.max(s.tick_ms).max(if gpu_timed { s.gpu_ms } else { 0.0 }))
        .fold(1.0f32, f32::max);
    axis(most * 1.05)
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
        let open = offer.as_ref().is_some_and(Offer::open);
        self.benchmark_head(ui, report.as_ref(), why, !open);
        self.benchmark_stopped(ui);

        // The pictures: the run's own, and of the worlds of those scenes it has none of. (A run under way has
        // the last one's dimmed, until its own come.)
        let file = self.benchmarks.report_path().map(std::path::Path::to_path_buf);
        if let (Some(last), Some(file)) = (self.benchmarks.report(), &file) {
            let taken: Vec<_> = last.scenes().filter_map(|part| Some((part.id.clone(), pictures_dir(file).join(part.picture.as_deref()?)))).collect();
            self.benchmarks.pictures.want(&ctx, file, u32::MAX, taken);
        }
        if let Some(running) = &running {
            self.benchmarks.coming.look(&ctx, running);
        }
        let bare = |id: &str| self.benchmarks.report().and_then(|last| last.part(id)).is_none_or(|part| part.picture.is_none())
            || (!self.benchmarks.pictures.loading() && self.benchmarks.pictures.picture(id).is_none());
        let lands: Vec<String> = SCENES.iter().zip(WORLDS).filter(|(scene, _)| bare(scene.id)).map(|(_, world)| world.to_string()).collect();
        self.want_lands(&ctx, lands);
        self.take_in_pictures(&ctx);
        let worlds = std::array::from_fn(|k| {
            let last = self.benchmarks.pictures.picture(SCENES[k].id).filter(|_| running.is_some()).map(|(picture, since)| (picture, super::posters::come(&ctx, since)));
            last.or_else(|| super::land_of(&ctx, &self.stills, WORLDS[k])).map(|(picture, come)| (picture.clone(), come))
        });

        if let Some(scored) = self.benchmarks.scored.take() {
            self.bench.board.arrives(scored);
        }
        let tells = match (&running, &report, &file) {
            (Some(_), ..) => {
                let quick = self.benchmarks.running_mode == Mode::Quick;
                let what = if quick { t("QUICK RUN") } else { t("BENCHMARK RUNNING") };
                Tells::UnderWay {
                    what: tf("{what} · {time}", &[("what", &what), ("time", &crate::battles::length(self.game.running_for().map_or(0, |d| d.as_secs())))]),
                    how: if quick {
                        t("The quick run plays automatically in the game's window, about a minute and a half. Press Esc in the game to cancel.")
                    } else {
                        t("The scenes play automatically in the game's window, about five minutes. Press Esc in the game to cancel.")
                    },
                    stops: self.launching.is_none(),
                }
            }
            (None, Some(report), Some(file)) => {
                let shown = self.benchmarks.shown;
                Tells::Run(score::Run { report, file, before: self.benchmarks.before(shown), best: self.benchmarks.best(shown) })
            }
            _ => Tells::Nothing { what: t("Eight staged scenes on eight worlds, a test of each graphics level and of each effect, about five minutes at your settings. Close other programs first for a fair score."), why },
        };
        // (As tall as leaves what is to be done with it, and the tabs, in sight.)
        // (And the head of what is under those: that there is more.)
        let under = if open { OFFER + APART } else { 0.0 } + APART + TABS + APART + NEXT;
        let tall = view - (ui.cursor().min.y - top.y) - under;
        let seen = Seen { taken: if running.is_some() { &self.benchmarks.coming } else { &self.benchmarks.pictures }, worlds };
        let asked = self.bench.board.show(ui, &mut self.foundry, &tells, &seen, tall, self.capture.is_some());
        if std::mem::take(&mut self.bench.to_share) && let (Some(report), Some(file)) = (&report, &file) {
            // (With the scene that is looked at on it.)
            self.bench.share = Some(Share::new(&ctx, report.clone(), file.clone(), self.bench.board.looked_at().unwrap_or(0)));
        }
        match asked {
            Some(score::Asked::Full) => self.push(Action::Benchmark),
            Some(score::Asked::Quick) => self.push(Action::QuickBenchmark),
            Some(score::Asked::Stop) => self.push(Action::StopBenchmark),
            Some(score::Asked::Picture(path)) => self.push(Action::OpenPath(path)),
            None => {}
        }
        ui.add_space(APART - ui.spacing().item_spacing.y);
        let Some(report) = report else {
            about_cards(ui);
            return;
        };
        if let Some(offer) = offer.as_ref().filter(|offer| offer.open()) {
            self.benchmark_offer(ui, offer);
            ui.add_space(APART - ui.spacing().item_spacing.y);
        }
        let mut tab = self.bench.tab.unwrap_or(if open { Tab::Settings } else { Tab::Run });
        let tabs = [(Tab::Settings, n("SETTINGS")), (Tab::Run, n("THE RUN")), (Tab::Card, n("GRAPHICS CARD")), (Tab::Computer, n("THIS COMPUTER")), (Tab::Runs, n("EARLIER RUNS"))];
        if widgets::segmented_fill(ui, &mut tab, &tabs).changed() {
            self.bench.tab = Some(tab);
        }
        ui.add_space(APART - ui.spacing().item_spacing.y);
        // (Another tab's words from their top: each scrolls and folds as it was left.)
        ui.push_id(tab as usize, |ui| match tab {
            Tab::Settings => {
                let yours = self.config.graphics.preset;
                let limit = self.config.gameplay.unit_limit;
                pair(ui, offer.is_some(), |ui, first| {
                    if let (true, Some(offer)) = (first, &offer) {
                        recommended_card(ui, offer, limit);
                        return;
                    }
                    widgets::card(ui, |ui| {
                        widgets::card_title(ui, "SETTINGS TEST");
                        settings_test(ui, &report, offer.as_ref().map(|offer| &offer.rec), yours);
                    });
                });
            }
            Tab::Run => {
                widgets::card(ui, |ui| {
                    widgets::card_title(ui, "THE RUN IN TIME");
                    timeline(ui, &report);
                });
                ui.add_space(APART);
                widgets::card(ui, |ui| {
                    widgets::card_title(ui, if report.first() { "EACH BATTLE" } else { "EACH SCENE" });
                    battles_table(ui, &report);
                });
                if !report.first() {
                    ui.add_space(APART);
                    widgets::card(ui, |ui| {
                        widgets::card_title(ui, "FRAME TIMES");
                        frame_times(ui, &report);
                    });
                }
            }
            Tab::Card if report.first() => {
                widgets::card_accent(ui, Some(WARN), |ui| {
                    prose(ui, t("A report of the first benchmark (three battles): its scores stand as they were given. Run the benchmark again to see its eight scenes with their pictures, where the graphics card's time goes and what each effect costs."), TEXT);
                });
            }
            Tab::Card => pair(ui, true, |ui, first| {
                widgets::card(ui, |ui| {
                    if first {
                        widgets::card_title(ui, "WHERE THE GRAPHICS CARD'S TIME GOES");
                        passes_chart(ui, &report);
                    } else {
                        widgets::card_title(ui, "WHAT EACH EFFECT COSTS");
                        effects_chart(ui, &report);
                    }
                });
            }),
            Tab::Computer => pair(ui, true, |ui, first| if first { system_card(ui, &report) } else { scores_card(ui, &report) }),
            Tab::Runs => {
                // (A run picked comes up on the plate, at the top of the page.)
                if let Some(run) = self.runs_list(ui) {
                    self.benchmarks.shown = run;
                    ui.scroll_to_rect(Rect::from_min_size(top, vec2(1.0, 1.0)), Some(Align::Min));
                }
            }
        });
    }

    /// The page's name, and beside it what there is to do: a run made anew, either way, and shown around.
    /// (Before the first the plate has the runs; during one, STOP.) `lit`: a full run is what one comes for.
    fn benchmark_head(&mut self, ui: &mut Ui, report: Option<&Report>, why: Option<&'static str>, lit: bool) {
        const ABOUT: &str = n("Eight scenes on TA Reborn's own worlds and two tests, measured: scores for this computer, the settings that suit it, and what each effect costs.");
        const HIGH: f32 = 34.0;
        let mut asked = None;
        let ways = [(n("FULL RUN"), score::FULL, Action::Benchmark), (n("QUICK RUN"), score::QUICK, Action::QuickBenchmark)];
        let button = |k: usize, label: &'static str| if k == 0 && lit { ActionButton::primary(label) } else { ActionButton::secondary(label) }.height(HIGH);
        let share = ActionButton::secondary("SHARE SCORE").height(HIGH);
        let mut shares = false;
        let least = ways.iter().enumerate().map(|(k, way)| button(k, way.0).width_in(ui)).sum::<f32>() + share.width_in(ui) + 2.0 * space::S;
        page_head_about(ui, "BENCHMARK", Some(ABOUT), if report.is_some() { least } else { 0.0 }, |ui| {
            if report.is_none() {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                for (k, (label, tip, way)) in ways.into_iter().enumerate() {
                    let response = ui.add_enabled(why.is_none(), button(k, label));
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
                shares = ui.add(share).hover_tip(t("This run as a card, with the scene on show: a picture to paste or to keep")).clicked();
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
        let (button, tip) = if had {
            // (It comes up where APPLY THESE SETTINGS was: the second click of a double click takes nothing back.)
            let fresh = ta_ui::fresh::just_up(ui.ctx(), egui::Id::new("benchmark_undo"));
            (ActionButton::secondary("UNDO").answers(fresh), n("Your settings back as they were before APPLY"))
        } else {
            (ActionButton::primary("APPLY THESE SETTINGS"), n("The next game starts with them; they stay yours to change in Settings"))
        };
        const PAD: f32 = 16.0;
        const LAMP: f32 = 30.0;
        let done = had.then(|| widgets::galley(ui, RichText::new(t("✔ APPLIED")).font(strong(13.5)).color(GREEN)));
        let taken = button.width_in(ui) + done.as_ref().map_or(0.0, |done| done.size().x + 14.0);
        let room = (ui.available_width() - 2.0 * PAD - LAMP - taken - 16.0).max(120.0);
        let title = widgets::fitted_galley(ui, |size| RichText::new(tf("{level} graphics suit this computer", &[("level", &ta_ui::benchmark::level_name(offer.rec.level))])).font(strong(size)), 15.0, room, 0.8);
        let words = if had { t("The next game starts with them; they stay yours to change in Settings").to_string() } else { held_words(&offer.rec) };
        let mut job = egui::text::LayoutJob::simple(words.clone(), body(12.5), STEEL, room);
        job.wrap.max_rows = 2;
        let words_there = ui.fonts_mut(|fonts| fonts.layout_job(job));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), (title.size().y + words_there.size().y + 14.0).max(OFFER)), Sense::hover());
        let painter = ui.painter();
        let mut works = Works::new(ui.ctx(), 1.0);
        works.of(rect).glass(rect.shrink(4.0), PANEL);
        works.slim(rect);
        works.lamps(Rect::from_center_size(pos2(rect.min.x + PAD + 9.5, rect.center().y), vec2(19.0, 14.0)), 3, 3.0, Lamp::Green);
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
        let pressed = child.add(button).hover_tip(t(tip)).clicked();
        if let Some(done) = done {
            child.add(egui::Label::new(done));
        }
        if pressed && had {
            self.push(Action::UndoRecommendation);
        } else if pressed && let Some(path) = self.benchmarks.report_path() {
            self.push(Action::ApplyRecommendation(path.to_path_buf()));
        }
    }

    /// The runs there have been, the newest first, on a great screen: a row each with a scene of its own at its left,
    /// when it was, what it was, and what it came to; a press brings its report up. The latest ten, and the rest kept
    /// on asking. The one picked.
    fn runs_list(&mut self, ui: &mut Ui) -> Option<usize> {
        const FIRST: usize = 10;
        const HIGH: f32 = 66.0;
        /// The lamps of the one shown, and the room they take in every row.
        const LAMPS: egui::Vec2 = vec2(19.0, 13.0);
        /// No wider is a scene's picture read for it.
        const SMALL: u32 = 480;
        let (ctx, dir) = (ui.ctx().clone(), self.benchmarks.dir.clone());
        let count = self.benchmarks.runs.len();
        let listed = if self.bench.all { count } else { count.min(FIRST) };
        // (The scene is another from run to run; that of a run without pictures, the storm's land.)
        let scene = |report: &Report| -> Option<(String, String)> {
            let taken: Vec<_> = report.scenes().filter_map(|part| Some((part.id.clone(), part.picture.clone()?))).collect();
            taken.get(report.when as usize % taken.len().max(1)).cloned()
        };
        let pictures: Vec<(String, PathBuf)> = self.benchmarks.runs.iter().take(listed).filter_map(|(file, report)| Some((file.display().to_string(), pictures_dir(file).join(scene(report)?.1)))).collect();
        self.benchmarks.glimpses.want(&ctx, &dir, SMALL, pictures);
        if self.benchmarks.runs.iter().take(listed).any(|(_, report)| scene(report).is_none()) {
            self.want_lands(&ctx, [WORLDS[2].to_string()]);
        }
        let mut pick = None;
        let (weight, mut rings) = (screen::weight(&ctx), Vec::new());
        let tall = Screen::over(weight) + listed as f32 * HIGH + 2.0 * steel::half(weight);
        let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall.round()), Sense::hover());
        let list = screen::of(&ctx, room);
        list.glass(ui);
        {
            let ui = &mut ui.new_child(egui::UiBuilder::new().id_salt("benchmark_runs").max_rect(list.path));
            for (i, (file, report)) in self.benchmarks.runs.iter().enumerate().take(listed) {
                let rect = Rect::from_min_size(pos2(list.path.min.x, list.view().min.y + i as f32 * HIGH), vec2(list.path.width(), HIGH));
                let response = ui.interact(rect.shrink2(vec2(steel::half(weight), 0.0)), ui.id().with(file), Sense::click());
                widgets::reveal_focus(ui, &response);
                let shown = i == self.benchmarks.shown;
                let overall = report.scores().overall;
                let tier = Tier::of(overall);
                let age = crate::battles::age(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(report.when));
                let run = if report.first() { t("first benchmark") } else if report.mode == Mode::Quick { t("quick run") } else { t("full run") };
                let detail = format!("{run} · {} × {} · v{}", report.width, report.height, report.version);
                // (Named for a screen reader as it reads: when, the run, its score and class; the
                // one shown, chosen.)
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, shown, format!("{age}, {detail}: {overall}, {}", tier.name())));
                if response.clicked() {
                    ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
                    pick = Some(i);
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let framed = Framed { at: rect, inside: rect, hot: screen::heat(ui, &response), on: response.hovered() || response.has_focus() };
                let (inside, painter) = (framed.inside, ui.painter());
                painter.add(screen::wash(rect, if shown { 1.0 } else { framed.hot * 0.7 }));
                if i > 0 { painter.add(metal::seam(rect.x_range(), rect.min.y)); }
                let land = Rect::from_min_size(inside.min, vec2((inside.width() * 0.30).min(360.0).floor(), inside.height()));
                let picture = self.benchmarks.glimpses.picture(&file.display().to_string()).map(|(picture, since)| (picture, super::posters::come(ui.ctx(), since)))
                    .or_else(|| super::land_of(ui.ctx(), &self.stills, WORLDS[2]).filter(|_| scene(report).is_none()));
                if let Some((picture, come)) = picture {
                    framed.show_in(ui, &response, picture, land, 0.34, framed.light(come, 0.9));
                }
                let middle = inside.center().y;
                // From the right: its score, its class, and what had come of it since the one before.
                let right = inside.max.x - list.inset() - LAMPS.x - 14.0;
                if shown {
                    let lamps = Rect::from_center_size(pos2(inside.max.x - list.inset() - LAMPS.x / 2.0, middle), LAMPS);
                    let mut works = Works::new(&ctx, weight);
                    works.of(lamps).lamps(lamps, 3, 3.0, Lamp::Green);
                    painter.add(works.done());
                }
                let score = widgets::galley(ui, RichText::new(grouped(u64::from(overall))).font(display(26.0)));
                let (top, foot) = metal::cap_band(&score);
                let class = widgets::galley(ui, RichText::new(tier.name()).font(strong(10.5)).color(tier_color(tier)));
                let y = middle - (foot - top + 5.0 + class.size().y) / 2.0;
                metal::embossed(painter, pos2(right - score.size().x, y - top), score.clone(), TEXT_BRIGHT);
                metal::outlined(painter, pos2(right - class.size().x, y + foot - top + 4.0), class.clone(), tier_color(tier));
                let mut room = right - score.size().x.max(class.size().x) - 16.0;
                if let Some(before) = self.benchmarks.before(i) {
                    let change = (overall as f32 / before.scores().overall.max(1) as f32 - 1.0) * 100.0;
                    if change.abs() >= 1.0 && inside.width() >= 560.0 {
                        let (text, colour) = if change > 0.0 { (format!("▲ {change:.0}%"), GREEN) } else { (format!("▼ {:.0}%", -change), WARN) };
                        let change = widgets::galley(ui, RichText::new(text).font(strong(13.5)).color(colour));
                        painter.galley(pos2(room - change.size().x, middle - change.size().y / 2.0), change.clone(), colour);
                        room -= change.size().x + 16.0;
                    }
                }
                let left = land.min.x + land.width() * 0.90;
                let line = |words: &str, font: egui::FontId, y: f32, colour: Color32| {
                    let mut job = egui::text::LayoutJob::simple(words.to_string(), font, colour, (room - left).max(1.0));
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    metal::outlined(painter, pos2(left, y), painter.layout_job(job), colour);
                };
                line(&age, strong(16.0), middle - 20.0, CREAM.lerp_to_gamma(TEXT_BRIGHT, framed.hot));
                line(&detail, body(12.5), middle + 2.0, STEEL);
                rings.push((response.clone(), rect));
                response.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }
        list.steel(ui, |_| {});
        for (response, rect) in rings { widgets::focus_ring(ui, &response, rect.shrink2(vec2(steel::half(weight), 0.0))); }
        ui.add_space(space::S + steel::reach(weight));
        let link = |ui: &mut Ui, label: &str| ui.link(RichText::new(label).font(strong(11.5)));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            // (The runs past the first ten, a click away.)
            if count > FIRST {
                let label = if self.bench.all { t("SHOW THE LATEST TEN").to_string() } else { tf("SHOW {count} MORE", &[("count", &(count - FIRST))]) };
                if link(ui, &label).clicked() {
                    self.bench.all = !self.bench.all;
                }
            }
            if link(ui, t("OPEN THE REPORTS' FOLDER")).hover_tip(dir.display().to_string()).clicked() {
                self.push(Action::OpenFolder(dir));
            }
        });
        pick
    }
}

/// Two cards side by side where the page is wide enough, else one under the other; or one alone. (`add` is
/// told whether it is the first.)
fn pair(ui: &mut Ui, two: bool, mut add: impl FnMut(&mut Ui, bool)) {
    if two && ui.available_width() >= TWO {
        widgets::columns(ui, 2, |columns| {
            add(&mut columns[0], true);
            add(&mut columns[1], false);
        });
        return;
    }
    if two {
        add(ui, true);
        ui.add_space(APART);
    }
    add(ui, false);
}

/// The settings the run recommends, against the player's: each setting APPLY changes, before and after, or
/// changed; for a run of another graphics card or version what it recommends, and why it is not to be applied.
fn recommended_card(ui: &mut Ui, offer: &Offer, limit: u32) {
    let rec = &offer.rec;
    widgets::card_accent(ui, Some(if offer.stale.is_some() { WARN } else { GREEN }), |ui| {
        ui.horizontal(|ui| {
            widgets::status_mark(ui, Mark::Ok);
            ui.label(RichText::new(t("RECOMMENDED SETTINGS")).font(strong(13.0)).color(GREEN));
        });
        // (On offer, the strip over the tabs has said which.)
        if !offer.open() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                metal::embossed_label(ui, RichText::new(t(rec.level.label())).font(display(30.0)), TEXT_BRIGHT);
                ui.label(RichText::new(held_words(rec)).color(TEXT));
            });
        }
        ui.add_space(space::S);
        match (&offer.stale, offer.pending.is_empty(), &offer.applied) {
            // (Another computer's, or another version's: what it recommends, not to apply.)
            (Some(stale), ..) => {
                recommended_rows(ui, rec, limit);
                let why = match stale {
                    crate::benchmarks::Stale::Card(gpu) => tf("This run was on another graphics card, the {gpu}: run the benchmark on this one for its settings.", &[("gpu", gpu)]),
                    crate::benchmarks::Stale::Version(version) => tf("This run was in TA Reborn {version}: run the benchmark again for this version's settings.", &[("version", version)]),
                };
                prose(ui, &why, WARN);
            }
            (None, false, _) => {
                ta_ui::benchmark::changes_heading(ui, n("WHAT APPLY CHANGES"));
                ta_ui::benchmark::changes_list(ui, &offer.pending);
            }
            (None, true, Some(applied)) => {
                ta_ui::benchmark::changes_heading(ui, n("WHAT APPLY CHANGED"));
                ta_ui::benchmark::changes_list(ui, applied);
            }
            (None, true, None) => recommended_rows(ui, rec, limit),
        }
        ui.add_space(space::XS);
        prose(ui, &tf("The processor keeps up with battles of {n} units a player (two players at it).", &[("n", &grouped(rec.unit_limit as u64))]), STEEL);
        for note in &rec.notes {
            let text = match note {
                Note::GpuBound => n("The graphics card sets the pace: a lower level gains the most frames."),
                Note::CpuBound => n("The processor sets the pace in the largest battles: a lower unit limit keeps them smooth."),
                Note::Balanced => n("The graphics card and the processor keep pace with each other."),
                Note::BelowTarget => n("Even Low falls short of 60 frames a second here: the picture is drawn at a lower resolution."),
                Note::Memory => n("Memory is short: close other programs while you play."),
                Note::Vsync => n("The game runs faster than the screen refreshes: vertical sync keeps the picture steady at no cost."),
                Note::Untimed => n("This graphics card does not time its own work: its score is read from the frames' times."),
                Note::LeftOut => n("Units of an expansion not installed were left out of the battles: the scores do not compare with other computers'."),
            };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 18.0), Sense::hover());
                ui.painter().add(metal::lamp(dot.center(), 2.6, if matches!(note, Note::BelowTarget | Note::Memory | Note::LeftOut) { WARN } else { GREEN }, 1.0));
                prose(ui, t(text), TEXT);
            });
        }
    });
}

/// What the scores were made of, and what they compare with.
fn scores_card(ui: &mut Ui, report: &Report) {
    let scores = report.scores();
    widgets::card(ui, |ui| {
        widgets::card_title(ui, "THE SCORES");
        let parts = [("gpu", n("GRAPHICS CARD"), scores.gpu, GPU), ("cpu", n("PROCESSOR"), scores.cpu, CPU), ("ram", n("MEMORY"), scores.ram, RAM)];
        let width = caption_width(ui, &parts.map(|part| part.1));
        for (part, title, score, colour) in parts {
            field_with(ui, title, width, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(grouped(u64::from(score))).font(strong(17.0)).color(colour));
                    // (Its name is in the computer's card.)
                    for line in score::lines_of(report, part).iter().skip(1) {
                        ui.add(egui::Label::new(RichText::new(line).color(TEXT)).wrap());
                    }
                });
            });
        }
        ui.add_space(space::XS);
        prose(ui, t("The graphics card, the processor and the memory against the reference computer (an RTX 4080 with a Ryzen 9 5950X), which scores 10,000 in each. A quick run measures them alone, in a minute and a half."), STEEL);
        prose(ui, &skin_summary(report), STEEL);
        if report.reduced_motion || report.reduced_flashes {
            prose(ui, &accessibility_summary(report), WARN);
        }
    });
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
    for part in report.scenes() {
        lines.push(format!("{}: {}", part_name(&part.id, report.first()).0, frame_rates(part.stats)));
    }
    for (effect, ms, share) in report.effect_costs() {
        lines.push(tf("{effect} costs {ms} ms ({share}%) at High", &[("effect", &t(ta_ui::benchmark::effect_label(effect))), ("ms", &format!("{:.1}", ms.max(0.0))), ("share", &format!("{:.0}", share.max(0.0) * 100.0))]));
    }
    if !report.gpu_timed {
        lines.push(t("This graphics card does not time its own work: its score is read from the frames' times.").to_string());
    }
    if !report.left_out.is_empty() {
        lines.push(tf("Units left out: {units}. Scores do not compare with complete runs.", &[("units", &report.left_out.join(", "))]));
    }
    lines.join("\n")
}

fn skin_summary(report: &Report) -> String {
    let name = |id: &str| super::skins::builtin_name(id).unwrap_or_else(|| id.to_string());
    let friendly = name(report.unit_skin());
    let enemy = name(report.enemy_unit_skin());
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

/// A paragraph: [`wrapped`] at most [`PROSE`] wide.
fn prose(ui: &mut Ui, text: &str, color: Color32) -> egui::Response {
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width().min(PROSE));
        wrapped(ui, text, color)
    })
    .inner
}

/// Before the first run: what the benchmark does.
fn about_cards(ui: &mut Ui) {
    let cards = [
        (n("EIGHT SCENES"), n("A sea battle at dawn, a ride in a tank's cockpit through a forest, a thunderstorm, a station in the void, a base rising under the nano-lathes, twenty thousand units on a metal world, a lava world's nightfall and a town's fireworks at midnight.")),
        (n("TWO TESTS"), n("The same seconds of the storm at Low, Medium, High and Ultra, for the best level that holds 60 frames a second; then at High with each effect off in turn, for what each one costs.")),
        (n("THE SCORES"), n("The graphics card, the processor and the memory against the reference computer (an RTX 4080 with a Ryzen 9 5950X), which scores 10,000 in each. A quick run measures them alone, in a minute and a half.")),
    ];
    let card = |ui: &mut Ui, (title, text): (&str, &str)| {
        widgets::card(ui, |ui| {
            ui.set_min_height(120.0);
            ui.add(egui::Label::new(RichText::new(t(title)).font(strong(14.0)).color(TEXT_BRIGHT)).wrap());
            ui.add(egui::Label::new(RichText::new(t(text)).color(STEEL)).wrap());
        });
    };
    if ui.available_width() >= 760.0 {
        widgets::columns(ui, 3, |columns| {
            for (ui, content) in columns.iter_mut().zip(cards) { card(ui, content); }
        });
    } else {
        for content in cards { card(ui, content); ui.add_space(space::S); }
    }
}

/// A processor's name as its maker gives it, less what says nothing (`(R)`, `(TM)`, `CPU`,
/// `Processor`, its count of cores and its clock): "AMD Ryzen 9 5950X 16-Core Processor" is an
/// "AMD Ryzen 9 5950X". (The whole name is in the computer's card.)
pub(super) fn short_cpu(name: &str) -> String {
    let name = name.replace("(R)", "").replace("(r)", "").replace("(TM)", "").replace("(tm)", "");
    let name = name.split(" @ ").next().unwrap_or(&name).to_string();
    name.split_whitespace()
        .filter(|w| !w.eq_ignore_ascii_case("CPU") && !w.eq_ignore_ascii_case("Processor"))
        .filter(|w| !(w.to_ascii_lowercase().ends_with("-core") && w[..w.len() - 5].chars().all(|c| c.is_ascii_digit())))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The run in time: the frame rate (its slowest frame's band below it, the target's line) over
/// the processor's and the graphics card's work on a frame, each part in its band; the values
/// under the pointer.
fn timeline(ui: &mut Ui, r: &Report) {
    let samples = &r.timeline;
    if samples.len() < 2 {
        prose(ui, t("No frames were measured."), STEEL);
        return;
    }
    legend(ui, vec2(14.0, 4.0), [(FPS, n("Frames a second")), (FPS.gamma_multiply(0.5), n("Slowest frame")), (CPU, n("Processor (ms)")), (GPU, n("Graphics card (ms)")), (CPU.gamma_multiply(0.5), n("Simulation tick (ms)"))]);
    ui.add_space(space::XS);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 344.0), Sense::hover());
    let painter = ui.painter_at(rect.expand(2.0));
    let left = 40.0;
    let fps_area = Rect::from_min_max(pos2(rect.min.x + left, rect.min.y + 36.0), pos2(rect.max.x - 6.0, rect.min.y + 210.0));
    let work_area = Rect::from_min_max(pos2(fps_area.min.x, fps_area.max.y + 22.0), pos2(fps_area.max.x, rect.max.y - 22.0));
    painter.add(metal::well(fps_area.expand(2.0), INSET));
    painter.add(metal::well(work_area.expand(2.0), INSET));
    let t0 = samples[0].t;
    let t1 = samples.last().map_or(t0 + 1.0, |s| s.t + 0.25).max(t0 + 1.0);
    let x_of = |time: f32| fps_area.min.x + (time - t0) / (t1 - t0) * fps_area.width();
    // Each part's band; named at the top, on two rows by turns (each name with room as far as the
    // next band named on its row).
    let mut bands: Vec<(u8, f32, f32)> = Vec::new();
    let mut start = 0;
    while start < samples.len() {
        let part = samples[start].part;
        let end = samples[start..].iter().position(|s| s.part != part).map_or(samples.len(), |k| start + k);
        bands.push((part, x_of(samples[start].t), x_of(samples[end - 1].t + 0.25)));
        start = end;
    }
    // (Where each row's last name ends.)
    let mut row_end = [f32::NEG_INFINITY; 2];
    for (i, &(part, x0, x1)) in bands.iter().enumerate() {
        if part % 2 == 1 {
            for area in [fps_area, work_area] {
                painter.rect_filled(Rect::from_x_y_ranges(x0..=x1, area.y_range()), CornerRadius::ZERO, Color32::from_white_alpha(6));
            }
        }
        let id = r.parts.get(part as usize).map_or("", |p| p.id.as_str());
        let name = widgets::galley(ui, RichText::new(part_title(id)).font(strong(10.5)).color(STEEL));
        let row = i % 2;
        let end = bands.get(i + 2).map_or(fps_area.max.x, |b| b.1) - 4.0;
        // From the band's start; else (the last bands: narrow) ending where its room ends, clear
        // of the name before it on the row.
        let x = if x0 + 4.0 + name.size().x <= end { Some(x0 + 4.0) } else { Some(end - name.size().x).filter(|&x| x >= row_end[row] + 8.0) };
        if let Some(x) = x {
            let y = rect.min.y + 3.0 + row as f32 * 15.0;
            row_end[row] = x + name.size().x;
            painter.galley(pos2(x, y), name, STEEL);
            painter.line_segment([pos2(x0, y), pos2(x0, fps_area.min.y)], Stroke::new(1.0, LINE.gamma_multiply(0.6)));
        }
        painter.line_segment([pos2(x0, fps_area.min.y), pos2(x0, work_area.max.y)], Stroke::new(1.0, LINE));
    }
    // The frame rate's scale, and the target's line.
    let (top, step) = axis(samples.iter().map(|s| s.fps).fold(TARGET_FPS, f32::max) * 1.05);
    let y_fps = |v: f32| fps_area.max.y - (v / top).clamp(0.0, 1.0) * fps_area.height();
    let mut v = 0.0;
    while v <= top + 0.1 {
        let y = y_fps(v);
        painter.hline(fps_area.x_range(), y, Stroke::new(1.0, Color32::from_white_alpha(10)));
        painter.text(pos2(fps_area.min.x - 6.0, y), Align2::RIGHT_CENTER, format!("{v:.0}"), body(11.0), STEEL_DIM);
        v += step;
    }
    let target = y_fps(TARGET_FPS);
    painter.extend(Shape::dashed_line(&[pos2(fps_area.min.x, target), pos2(fps_area.max.x, target)], Stroke::new(1.0, GREEN.gamma_multiply(0.6)), 6.0, 4.0));
    // The slowest frames' band under the rate, then the rate.
    let mut band = Mesh::default();
    for s in samples {
        let x = x_of(s.t + 0.125);
        let i = band.vertices.len() as u32;
        band.colored_vertex(pos2(x, y_fps(s.fps)), FPS.gamma_multiply(0.3));
        band.colored_vertex(pos2(x, y_fps(s.low.min(s.fps))), FPS.gamma_multiply(0.3));
        if i >= 2 {
            band.add_triangle(i - 2, i - 1, i);
            band.add_triangle(i - 1, i, i + 1);
        }
    }
    painter.add(Shape::mesh(band));
    painter.add(Shape::line(samples.iter().map(|s| pos2(x_of(s.t + 0.125), y_fps(s.low.min(s.fps)))).collect(), Stroke::new(1.0, FPS.gamma_multiply(0.5))));
    painter.add(Shape::line(samples.iter().map(|s| pos2(x_of(s.t + 0.125), y_fps(s.fps))).collect(), Stroke::new(1.6, FPS)));
    // The work on a frame.
    let (ms_top, ms_step) = work_axis(samples, r.gpu_timed);
    let y_ms = |v: f32| work_area.max.y - (v / ms_top).clamp(0.0, 1.0) * work_area.height();
    let mut v = 0.0;
    while v <= ms_top + 0.01 {
        let y = y_ms(v);
        painter.hline(work_area.x_range(), y, Stroke::new(1.0, Color32::from_white_alpha(10)));
        painter.text(pos2(work_area.min.x - 6.0, y), Align2::RIGHT_CENTER, format!("{v:.0}"), body(11.0), STEEL_DIM);
        v += ms_step;
    }
    let series = |f: fn(&Sample) -> f32| samples.iter().map(|s| pos2(x_of(s.t + 0.125), y_ms(f(s)))).collect::<Vec<_>>();
    painter.add(Shape::line(series(|s| s.tick_ms), Stroke::new(1.0, CPU.gamma_multiply(0.5))));
    painter.add(Shape::line(series(|s| s.cpu_ms), Stroke::new(1.4, CPU)));
    if r.gpu_timed {
        painter.add(Shape::line(series(|s| s.gpu_ms), Stroke::new(1.4, GPU)));
    }
    // The time under it all.
    let (_, t_step) = axis((t1 - t0) / 1.6);
    let mut time = 0.0;
    while time <= t1 - t0 + 0.1 {
        let x = x_of(t0 + time);
        painter.text(pos2(x, work_area.max.y + 6.0), Align2::CENTER_TOP, clock(time), body(11.0), STEEL_DIM);
        time += t_step.max(5.0);
    }
    // The values under the pointer.
    if let Some(p) = response.hover_pos().filter(|p| fps_area.x_range().contains(p.x)) {
        let at = t0 + (p.x - fps_area.min.x) / fps_area.width() * (t1 - t0);
        if let Some(s) = samples.iter().min_by(|a, b| (a.t + 0.125 - at).abs().total_cmp(&(b.t + 0.125 - at).abs())) {
            let x = x_of(s.t + 0.125);
            painter.vline(x, fps_area.min.y..=work_area.max.y, Stroke::new(1.0, TEXT_BRIGHT.gamma_multiply(0.5)));
            painter.circle_filled(pos2(x, y_fps(s.fps)), 3.5, FPS);
            let id = r.parts.get(s.part as usize).map_or("", |p| p.id.as_str());
            let s = *s;
            response.hover_tip_ui(|ui| {
                ui.label(RichText::new(format!("{} · {}", part_title(id), clock(s.t))).font(strong(12.0)).color(TEXT_BRIGHT));
                ui.label(RichText::new(tf("{fps} frames a second (the slowest at {low})", &[("fps", &format!("{:.0}", s.fps)), ("low", &format!("{:.0}", s.low))])).color(FPS));
                ui.label(RichText::new(tf("Processor {cpu} ms · graphics card {gpu} ms", &[("cpu", &format!("{:.1}", s.cpu_ms)), ("gpu", &format!("{:.1}", s.gpu_ms))])).color(TEXT));
                ui.label(RichText::new(tf("Simulation {ms} ms a tick · {units} units", &[("ms", &format!("{:.2}", s.tick_ms)), ("units", &ta_ui::i18n::grouped(s.units as u64))])).color(STEEL));
            });
        }
    }
}

/// Each scene's numbers, and all of them together.
fn battles_table(ui: &mut Ui, r: &Report) {
    let all = if r.first() { t("ALL THREE") } else { t("ALL SCENES") };
    let rows: Vec<(String, String, Stats)> = r
        .scenes()
        .map(|p| {
            let (name, what) = part_name(&p.id, r.first());
            (name.to_string(), what.to_string(), p.stats)
        })
        .chain(std::iter::once((all.to_string(), String::new(), r.overall())))
        .collect();
    let width = ui.available_width();
    // (Narrow: the work on a frame left out; less narrow, closer together.)
    let wide = width >= 760.0;
    let (apart, named) = if width >= 920.0 { (18.0, 150.0) } else { (9.0, 126.0) };
    egui::ScrollArea::horizontal().id_salt("bench_battles").show(ui, |ui| {
        egui::Grid::new("bench_battles").striped(true).spacing(vec2(apart, 8.0)).min_col_width(30.0).show(ui, |ui| {
            let first = if r.first() { n("BATTLE") } else { n("SCENE") };
            let heads: Vec<&str> = if wide {
                vec![first, n("FPS"), n("1% LOW"), n("0.1% LOW"), n("FRAME"), n("STUTTERS"), n("PROCESSOR"), n("GRAPHICS CARD"), n("SIMULATION"), n("UNITS")]
            } else {
                vec![first, n("FPS"), n("1% LOW"), n("0.1% LOW"), n("FRAME"), n("UNITS")]
            };
            for head in &heads {
                ui.label(caption(head));
            }
            ui.end_row();
            for (name, what, s) in &rows {
                ui.vertical(|ui| {
                    ui.set_min_width(named);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(egui::Label::new(RichText::new(name).font(strong(13.0)).color(TEXT_BRIGHT)).extend());
                    if !what.is_empty() {
                        ui.add(egui::Label::new(RichText::new(what).font(body(11.5)).color(STEEL_DIM)).extend());
                    }
                });
                let figure = |ui: &mut Ui, text: String, color: Color32| {
                    ui.label(RichText::new(text).font(strong(14.0)).color(color));
                };
                figure(ui, format!("{:.0}", s.fps), FPS);
                figure(ui, format!("{:.0}", s.low1), if s.low1 < TARGET_FPS * 0.9 { RED } else { TEXT_BRIGHT });
                figure(ui, format!("{:.0}", s.low01), TEXT);
                figure(ui, ms(format!("{:.1} / {:.1}", s.frame_ms, s.frame_p99)), TEXT);
                if wide {
                    figure(ui, s.hitches.to_string(), if s.hitches > 0 { WARN } else { TEXT });
                    figure(ui, ms(format!("{:.1}", s.cpu_ms)), CPU);
                    figure(ui, if r.gpu_timed { ms(format!("{:.1}", s.gpu_ms)) } else { "—".into() }, GPU);
                    figure(ui, ms(format!("{:.2}", s.tick_ms)), CPU.gamma_multiply(0.7));
                }
                figure(ui, ta_ui::i18n::grouped(s.units as u64), TEXT);
                ui.end_row();
            }
        });
    });
    ui.add_space(space::XS);
    prose(ui, t("FPS: frames a second on average; the lows: the slowest 1% and 0.1% of frames; frame: its time on average and for 99 frames in 100; stutters: frames of 50 ms or more, three times the usual or longer."), STEEL_DIM);
}

/// The levels side by side: their frame rates against the target, the one recommended and the
/// player's marked.
fn settings_test(ui: &mut Ui, r: &Report, rec: Option<&Recommendation>, yours: Preset) {
    if r.levels.is_empty() {
        prose(ui, t("The settings test did not run."), STEEL);
        return;
    }
    let most = r.levels.iter().map(|l| l.stats.fps).fold(TARGET_FPS, f32::max) * 1.08;
    // Each level's figures, and the column they need (the bars take the rest).
    let rows: Vec<(Preset, Stats, std::sync::Arc<egui::Galley>)> = LEVELS
        .iter()
        .filter_map(|&level| r.level(level).map(|run| (level, run.stats)))
        .map(|(level, stats)| {
            let mut text = tf("{fps} FPS · 1% low {low}", &[("fps", &format!("{:.0}", stats.fps)), ("low", &format!("{:.0}", stats.low1))]);
            if rec.is_some_and(|rec| level == rec.level) {
                text = format!("{text} · {}", t("RECOMMENDED"));
            } else if level == yours {
                text = format!("{text} · {}", t("YOUR LEVEL"));
            }
            let color = if rec.is_some_and(|rec| level == rec.level) { GREEN } else { TEXT };
            (level, stats, widgets::galley(ui, RichText::new(text).font(body(12.5)).color(color)))
        })
        .collect();
    let label_width = LEVELS.iter().map(|l| widgets::galley(ui, RichText::new(t(l.label())).font(strong(14.0))).size().x).fold(90.0, f32::max) + 20.0;
    let value_width = rows.iter().map(|(_, _, g)| g.size().x).fold(0.0, f32::max) + 16.0;
    if ui.available_width() < label_width + value_width + 100.0 {
        // At narrow widths (including enlarged text), keep the figures above their bar.
        // Reserving an 80px bar beside long values used to paint outside the viewport.
        for (level, stats, text) in &rows {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(t(level.label())).font(strong(14.0)).color(if rec.is_some_and(|rec| *level == rec.level) { GREEN } else { TEXT_BRIGHT }));
                ui.add(egui::Label::new(RichText::new(&text.job.text).font(body(12.5)).color(TEXT)).wrap());
            });
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            let painter = ui.painter_at(row);
            painter.add(metal::well(row, INSET));
            let x_of = |fps: f32| row.min.x + (fps / most).clamp(0.0, 1.0) * row.width();
            let picked = rec.is_some_and(|rec| *level == rec.level);
            let fill = Rect::from_min_max(row.min, pos2(x_of(stats.fps), row.max.y)).shrink(2.0);
            if fill.is_positive() {
                painter.add(metal::hgrad(fill, if picked { GREEN.gamma_multiply(0.55) } else { CREAM_DIM.gamma_multiply(0.7) }, if picked { GREEN } else { CREAM }));
            }
            painter.vline(x_of(stats.low1), row.y_range(), Stroke::new(2.0, TEXT_BRIGHT));
            painter.vline(x_of(TARGET_FPS), row.y_range(), Stroke::new(1.0, GREEN));
            ui.add_space(space::S);
        }
    } else {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows.len() as f32 * 38.0 + 22.0), Sense::hover());
        let painter = ui.painter();
        let bars = Rect::from_min_max(pos2(rect.min.x + label_width, rect.min.y + 18.0), pos2((rect.max.x - value_width).max(rect.min.x + label_width + 80.0), rect.max.y));
        let x_of = |fps: f32| bars.min.x + (fps / most).clamp(0.0, 1.0) * bars.width();
        for (i, (level, stats, text)) in rows.into_iter().enumerate() {
            let y = bars.min.y + i as f32 * 38.0;
            let row = Rect::from_min_max(pos2(bars.min.x, y + 6.0), pos2(bars.max.x, y + 28.0));
            let picked = rec.is_some_and(|rec| level == rec.level);
            painter.text(pos2(rect.min.x, row.center().y), Align2::LEFT_CENTER, t(level.label()), strong(14.0), if picked { GREEN } else { TEXT_BRIGHT });
            painter.add(metal::well(row, INSET));
            let fill = Rect::from_min_max(row.min, pos2(x_of(stats.fps), row.max.y)).shrink(2.0);
            if fill.is_positive() {
                painter.add(metal::hgrad(fill, if picked { GREEN.gamma_multiply(0.55) } else { CREAM_DIM.gamma_multiply(0.7) }, if picked { GREEN } else { CREAM }));
            }
            // The slowest 1%'s mark.
            let low = x_of(stats.low1);
            painter.vline(low, row.y_range(), Stroke::new(2.0, TEXT_BRIGHT));
            let height = text.size().y;
            painter.galley(pos2(bars.max.x + 12.0, row.center().y - height / 2.0), text, TEXT);
        }
        let x = x_of(TARGET_FPS);
        painter.extend(Shape::dashed_line(&[pos2(x, bars.min.y), pos2(x, bars.max.y)], Stroke::new(1.0, GREEN), 5.0, 4.0));
        painter.text(pos2(x, rect.min.y + 2.0), Align2::CENTER_TOP, tf("{fps} FPS", &[("fps", &format!("{TARGET_FPS:.0}"))]), strong(10.5), GREEN);
    }
    ui.add_space(space::S);
    let samples = if r.tested_msaa <= 1 { t("no antialiasing").to_string() } else { tf("{n}× antialiasing", &[("n", &r.tested_msaa)]) };
    let what = if r.first() { t("The same seconds of Highland Rift at each level") } else { t("The same seconds of the storm on Highland Rift at each level") };
    prose(ui, &tf("{what}, with {samples} throughout (it changes only as the game starts). The white mark is the slowest 1% of frames.", &[("what", &what), ("samples", &samples)]), STEEL_DIM);
}

/// A scene's row of the passes' chart: its id, its passes' times (the time between them
/// unnamed), its frame.
type PassRow<'a> = (&'a str, Vec<(String, f32)>, f32);

/// Each scene's frame on the graphics card, pass by pass: a bar each, as long as its frame, its
/// passes in the renderer's order (and the time between them).
fn passes_chart(ui: &mut Ui, r: &Report) {
    let rows: Vec<PassRow> = r
        .scenes()
        .filter(|p| !p.passes.is_empty())
        .map(|p| {
            let mut passes: Vec<(String, f32)> = PASS_ORDER.iter().filter_map(|&name| p.passes.iter().find(|q| q.pass == name).map(|q| (q.pass.clone(), q.ms))).collect();
            let named: f32 = passes.iter().map(|(_, ms)| ms).sum();
            let frame = p.stats.gpu_ms.max(named);
            if frame - named > 0.05 {
                passes.push((String::new(), frame - named));
            }
            (p.id.as_str(), passes, frame)
        })
        .collect();
    if rows.is_empty() || !r.gpu_timed {
        prose(ui, t("This graphics card does not time its own work: its passes were not measured."), STEEL);
        return;
    }
    // (Of the passes there are.)
    let mut shown: Vec<&str> = PASS_ORDER.iter().copied().filter(|name| rows.iter().any(|(_, passes, _)| passes.iter().any(|(p, _)| p == name))).collect();
    if rows.iter().any(|(_, passes, _)| passes.iter().any(|(p, _)| p.is_empty())) {
        shown.push("");
    }
    legend(ui, vec2(10.0, 10.0), shown.into_iter().map(|name| { let (label, colour) = pass_style(name); (colour, label) }));
    ui.add_space(space::S);
    let most = rows.iter().map(|(_, _, frame)| *frame).fold(1.0f32, f32::max);
    let label_width = 150.0f32.min(ui.available_width() * 0.35);
    let value_width = 70.0;
    for (id, passes, frame) in &rows {
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let painter = ui.painter();
        painter.text(pos2(row.min.x, row.center().y), Align2::LEFT_CENTER, part_title(id), strong(11.5), TEXT_BRIGHT);
        let bar = Rect::from_min_max(pos2(row.min.x + label_width, row.min.y + 4.0), pos2(row.max.x - value_width, row.max.y - 4.0));
        painter.add(metal::well(bar, INSET));
        let mut x = bar.min.x + 1.0;
        for (name, ms) in passes {
            let w = (bar.width() - 2.0) * ms / most;
            if w > 0.5 {
                painter.rect_filled(Rect::from_min_max(pos2(x, bar.min.y + 1.0), pos2(x + w, bar.max.y - 1.0)), CornerRadius::ZERO, pass_style(name).1);
            }
            x += w;
        }
        painter.text(pos2(row.max.x, row.center().y), Align2::RIGHT_CENTER, ms(format!("{frame:.1}")), strong(12.5), TEXT_BRIGHT);
        response.hover_tip_ui(|ui| {
            ui.label(RichText::new(part_title(id)).font(strong(12.0)).color(TEXT_BRIGHT));
            for (name, ms) in passes {
                let (label, color) = pass_style(name);
                ui.label(RichText::new(format!("{} · {}", t(label), self::ms(format!("{ms:.2}")))).color(color));
            }
        });
    }
    ui.add_space(space::XS);
    prose(ui, t("The graphics card's time on a frame of each scene, as the renderer's passes took it at your settings."), STEEL_DIM);
}

/// The effects test: what each effect costs the graphics card at High, from the dearest; the
/// ones too cheap to measure together at the foot.
fn effects_chart(ui: &mut Ui, r: &Report) {
    let mut costs = r.effect_costs();
    if costs.is_empty() {
        prose(ui, t("A full run measures what each effect costs: the storm's same seconds at High, with one effect turned off at a time."), STEEL);
        return;
    }
    costs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let high = r.effects.iter().find(|e| e.effect == Effect::High).map_or(0.0, |e| if r.gpu_timed && e.stats.gpu_ms > 0.0 { e.stats.gpu_ms } else { e.stats.frame_ms });
    prose(ui, &tf("At High the graphics card took {ms} ms a frame of the storm. Turning each of these off saved:", &[("ms", &format!("{high:.1}"))]), TEXT);
    ui.add_space(space::S);
    // (Under a fifth of a millisecond is within the measurement's own noise.)
    const NOISE: f32 = 0.2;
    let most = costs.iter().map(|c| c.1).fold(NOISE, f32::max);
    let label_width = costs.iter().map(|(e, _, _)| widgets::galley(ui, RichText::new(t(ta_ui::benchmark::effect_label(*e))).font(strong(12.5))).size().x).fold(120.0, f32::max) + 16.0;
    let value_width = 150.0;
    let mut cheap = Vec::new();
    for (effect, cost, share) in &costs {
        if *cost < NOISE {
            cheap.push(t(ta_ui::benchmark::effect_label(*effect)));
            continue;
        }
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let painter = ui.painter();
        painter.text(pos2(row.min.x, row.center().y), Align2::LEFT_CENTER, t(ta_ui::benchmark::effect_label(*effect)), strong(12.5), TEXT_BRIGHT);
        let bar = Rect::from_min_max(pos2(row.min.x + label_width, row.min.y + 5.0), pos2((row.max.x - value_width).max(row.min.x + label_width + 40.0), row.max.y - 5.0));
        painter.add(metal::well(bar, INSET));
        let fill = Rect::from_min_size(bar.min + vec2(1.0, 1.0), vec2((bar.width() - 2.0) * cost / most, bar.height() - 2.0));
        if fill.is_positive() {
            painter.add(metal::hgrad(fill, GPU.gamma_multiply(0.5), GPU));
        }
        painter.text(pos2(bar.max.x + 10.0, row.center().y), Align2::LEFT_CENTER, tf("{ms} ms · {share}%", &[("ms", &format!("{cost:.1}")), ("share", &format!("{:.0}", share * 100.0))]), strong(12.0), TEXT);
    }
    if !cheap.is_empty() {
        ui.add_space(space::XS);
        prose(ui, &tf("Too little to measure here: {effects}.", &[("effects", &cheap.join(", "))]), STEEL);
    }
    ui.add_space(space::XS);
    prose(ui, t("Each from the same seconds at High, the rest as they were; full resolution against three quarters of it. What an effect costs depends on what is in view: water, trees and fire are, here."), STEEL_DIM);
}

/// The scenes' frames by their time: how many came at each rate, the middle one's time and the
/// slowest, and the stutters.
fn frame_times(ui: &mut Ui, r: &Report) {
    let counts = &r.histogram;
    let total: u32 = counts.iter().sum();
    if total == 0 {
        prose(ui, t("No frames were measured."), STEEL);
        return;
    }
    let labels: Vec<String> = (0..=FRAME_BUCKETS.len())
        .map(|i| {
            let fps = |ms: f32| (1000.0 / ms).round();
            match i {
                0 => tf("{fps}+", &[("fps", &fps(FRAME_BUCKETS[0]))]),
                i if i == FRAME_BUCKETS.len() => tf("under {fps}", &[("fps", &fps(FRAME_BUCKETS[i - 1]))]),
                i => format!("{}–{}", fps(FRAME_BUCKETS[i]), fps(FRAME_BUCKETS[i - 1])),
            }
        })
        .collect();
    ui.label(RichText::new(t("Frames a second, frame by frame")).font(body(11.5)).color(STEEL_DIM));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let painter = ui.painter();
    let area = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 18.0), pos2(rect.max.x, rect.max.y - 22.0));
    let each = area.width() / labels.len() as f32;
    let most = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
    for (i, (count, label)) in counts.iter().zip(&labels).enumerate() {
        let x0 = area.min.x + i as f32 * each;
        let column = Rect::from_min_max(pos2(x0 + 6.0, area.min.y), pos2(x0 + each - 6.0, area.max.y));
        painter.add(metal::well(column, INSET));
        let h = (column.height() - 2.0) * *count as f32 / most;
        // Colour by how smooth: from green (60 and more) to red (under 30).
        let color = match i {
            0..=2 => GREEN,
            3 => WARN,
            4 => WARN.gamma_multiply(0.62),
            _ => RED,
        };
        if h > 0.5 {
            painter.rect_filled(Rect::from_min_max(pos2(column.min.x + 1.0, column.max.y - 1.0 - h), pos2(column.max.x - 1.0, column.max.y - 1.0)), CornerRadius::ZERO, color.gamma_multiply(0.85));
        }
        let share = *count as f32 / total as f32 * 100.0;
        painter.text(pos2(column.center().x, column.max.y - 1.0 - h - 3.0), Align2::CENTER_BOTTOM, format!("{share:.0}%"), strong(11.0), TEXT);
        painter.text(pos2(column.center().x, area.max.y + 5.0), Align2::CENTER_TOP, label, body(11.0), STEEL);
    }
    ui.add_space(space::S);
    let o = r.overall();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        for (label, value, color) in [
            (n("MIDDLE FRAME"), ms(format!("{:.1}", o.frame_p50)), TEXT_BRIGHT),
            (n("1 IN 10 LONGER THAN"), ms(format!("{:.1}", o.frame_p90)), TEXT_BRIGHT),
            (n("1 IN 100 LONGER THAN"), ms(format!("{:.1}", o.frame_p99)), TEXT_BRIGHT),
            (n("STUTTERS"), o.hitches.to_string(), if o.hitches > 0 { WARN } else { GREEN }),
        ] {
            ui.vertical(|ui| {
                ui.label(caption(label));
                ui.label(RichText::new(value).font(display(20.0)).color(color));
            });
        }
    });
}

/// The computer the run was on.
fn system_card(ui: &mut Ui, r: &Report) {
    let s = &r.system;
    widgets::card(ui, |ui| {
        widgets::card_title(ui, "THIS COMPUTER");
        let width = caption_width(ui, &[n("GRAPHICS CARD"), n("DRIVER"), n("PROCESSOR"), n("MEMORY"), n("SCREEN"), n("THE GAME USED"), n("LEFT OUT")]);
        field_with(ui, n("GRAPHICS CARD"), width, |ui| {
            prose(ui, &if s.vram_mb > 0 { format!("{} · {}", s.gpu, gb(s.vram_mb)) } else { s.gpu.clone() }, TEXT_BRIGHT);
        });
        field_with(ui, n("DRIVER"), width, |ui| {
            prose(ui, &format!("{} · {}", s.backend, s.driver), TEXT);
        });
        field_with(ui, n("PROCESSOR"), width, |ui| {
            prose(ui, &tf("{cpu} · {threads} threads", &[("cpu", &known(&s.cpu)), ("threads", &s.threads)]), TEXT_BRIGHT);
        });
        field_with(ui, n("MEMORY"), width, |ui| {
            prose(ui, &if s.ram_mb > 0 { gb(s.ram_mb) } else { known("") }, TEXT_BRIGHT);
        });
        field_with(ui, n("SCREEN"), width, |ui| {
            let text = if r.refresh_hz > 0.0 { tf("{width} × {height} at {hz} Hz", &[("width", &r.width), ("height", &r.height), ("hz", &format!("{:.0}", r.refresh_hz))]) } else { format!("{} × {}", r.width, r.height) };
            prose(ui, &text, TEXT);
        });
        // (Measured on Windows only.)
        if r.memory.peak_mb > 0 {
            field_with(ui, n("THE GAME USED"), width, |ui| {
                prose(ui, &tf("{mb} MB of memory at most", &[("mb", &ta_ui::i18n::grouped(r.memory.peak_mb))]), TEXT);
            });
        }
        if !r.left_out.is_empty() {
            field_with(ui, n("LEFT OUT"), width, |ui| {
                prose(ui, &r.left_out.join(", "), WARN);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_scale_includes_simulation_work_without_hidden_gpu_outliers() {
        let samples = [Sample { cpu_ms: 4.0, gpu_ms: 7.0, tick_ms: 85.0, ..Default::default() },
            Sample { cpu_ms: 5.0, gpu_ms: 900.0, tick_ms: 120.0, ..Default::default() }];
        let (top, step) = work_axis(&samples, false);
        assert!((120.0..900.0).contains(&top), "all shown tick timings fit without an unmeasured GPU value flattening the chart");
        assert!(step > 0.0);
        assert!(work_axis(&samples, true).0 >= 900.0, "a measured GPU series fits too");
    }

    #[test]
    fn processors_names_lose_what_says_nothing() {
        assert_eq!(short_cpu("AMD Ryzen 9 5950X 16-Core Processor"), "AMD Ryzen 9 5950X");
        assert_eq!(short_cpu("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz"), "Intel Core i7-9700K");
        assert_eq!(short_cpu("12th Gen Intel(R) Core(TM) i5-12400F"), "12th Gen Intel Core i5-12400F");
        assert_eq!(short_cpu("Apple M2"), "Apple M2");
    }

    /// THIS COMPUTER says what the run was drawn with: its skins, and the player's own effects switched off, that
    /// a score is compared with others by.
    #[test]
    fn the_computers_tab_says_what_the_run_was_drawn_with() {
        let (root, ctx, mut app) = launcher("drawn_with");
        app.benchmarks.runs.push((root.join("run.json"), run(Mode::Full, "Test GPU")));
        app.bench.tab = Some(Tab::Computer);
        for reduced in [false, true] {
            app.benchmarks.runs[0].1.reduced_motion = reduced;
            page(&ctx, &mut app, Vec::new());
            let texts = page(&ctx, &mut app, Vec::new());
            assert!(texts.iter().any(|(text, _)| text.starts_with("Unit skin")), "{:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>());
            assert_eq!(texts.iter().any(|(text, _)| text.contains("REDUCED MOTION")), reduced);
            assert!(texts.iter().any(|(text, _)| text.contains("Test GPU")));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn axes_take_round_steps() {
        assert_eq!(axis(100.0), (100.0, 25.0));
        assert_eq!(axis(212.0), (300.0, 100.0));
        assert_eq!(axis(9.0), (10.0, 2.5));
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
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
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
        for measured in [false, true] {
            if measured { app.benchmarks.runs.push((root.join("sample.json"), Report {
                format: 1, when: 1_790_000_000, parts: vec![Part { id: "sapphire".into(), stats, ..Default::default() }],
                levels: LEVELS.iter().map(|&level| LevelRun { level, stats }).collect(), ..Default::default()
            })); }
            for (tab, width) in [Tab::Settings, Tab::Run, Tab::Card, Tab::Computer, Tab::Runs].into_iter().flat_map(|tab| [320.0, 400.0, 470.0, 680.0, 1120.0].map(|width| (tab, width))) {
                app.bench.tab = Some(tab);
                for _ in 0..3 {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 5000.0))), ..Default::default() };
                    let mut bounds = Rect::NOTHING;
                    ctx.run_ui(input, |ui| { app.benchmark_page(ui); bounds = ui.min_rect(); }).drop_without_applying_deltas();
                    assert!(bounds.max.x <= width + 1.0, "benchmark measured={measured}, {tab:?} exceeded width {width}: {bounds:?}");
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
        app.bench.tab = Some(Tab::Runs);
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
    fn settings_chart_fits_narrow_viewports_with_wrapped_figures() {
        use ta_config::benchmark::LevelRun;
        let report = Report { levels: LEVELS.iter().map(|&level| LevelRun { level,
            stats: Stats { frames: 300, fps: 1234.0, low1: 1200.0, ..Default::default() } }).collect(), ..Default::default() };
        let rec = report.recommend();
        for width in [240.0, 320.0, 470.0, 720.0] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut bounds = Rect::NOTHING;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { settings_test(ui, &report, Some(&rec), Preset::High); bounds = ui.min_rect(); });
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
        use ta_config::benchmark::{CONTENT, LevelRun, Part, System};
        let stats = |fps: f32| Stats { frames: 1000, fps, low1: fps * 0.8, frame_ms: 1000.0 / fps, ..Default::default() };
        Report {
            format: 2, content: CONTENT, mode, version: env!("CARGO_PKG_VERSION").into(), when: 1_790_000_000, tested_msaa: 4,
            system: System { gpu: gpu.into(), ..Default::default() },
            parts: vec![Part { id: "swarm".into(), stats: Stats { units: 20_000, tick_ms: 14.8, ..stats(90.0) }, ..Default::default() }],
            levels: LEVELS.iter().zip([200.0, 90.0, 60.0, 50.0]).map(|(&level, fps)| LevelRun { level, stats: stats(fps) }).collect(),
            ..Default::default()
        }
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
        app.bench.tab = Some(Tab::Settings);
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
        for words in ["WHAT APPLY CHANGED", "✔ APPLIED", "UNDO"] {
            assert!(has(&texts, words), "{words}");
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
