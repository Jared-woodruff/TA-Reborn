//! ALL RUNS: what they came to one after the other, the one on show set against another, and the list of them, each
//! brought up with a press.

use std::path::PathBuf;

use egui::{Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::benchmark::{LEVELS, Mode, Report, TARGET_FPS, Tier, pictures_dir};
use ta_ui::benchmark::{CLASSES, Change, SLOT, battle_words, starts};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::sheet::Sheet;
use super::{Figure, figures, gb, known, nice_step, part_name, prose, threads_of};
use crate::app::{Action, LauncherApp};
use crate::library::screen::{self, by};
use crate::pages::posters::Framed;
use crate::pages::score::{WORLDS, tier_color};
use crate::theme::*;
use crate::widgets;

/// How long a run it was.
fn length(report: &Report) -> &'static str {
    if report.first() { t("first benchmark") } else if report.mode == Mode::Quick { t("quick run") } else { t("full run") }
}

fn when(report: &Report) -> String {
    crate::battles::age(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(report.when))
}

impl LauncherApp {
    /// The tab: the run picked in it, to be brought up.
    pub(super) fn runs_tab(&mut self, ui: &mut Ui) -> Option<usize> {
        let mut pick = None;
        let mut sheet = Sheet::on(ui);
        if self.benchmarks.runs.len() > 1 {
            sheet.row(ui, &[1.0], 0.0, |ui, _| {
                widgets::card_title(ui, "THE SCORES OVER TIME");
                pick = over_time(ui, &self.benchmarks.runs, self.benchmarks.shown);
            });
            sheet.row(ui, &[1.0], 0.0, |ui, _| self.compared(ui));
        }
        let (picked, rings) = self.runs_list(ui, &mut sheet);
        let weight = screen::weight(ui.ctx());
        sheet.done(ui);
        for (response, rect) in rings {
            widgets::focus_ring(ui, &response, rect.shrink2(vec2(steel::half(weight), 0.0)));
        }
        const FIRST: usize = LauncherApp::RUNS_FIRST;
        let (count, dir) = (self.benchmarks.runs.len(), self.benchmarks.dir.clone());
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
        picked.or(pick)
    }

    // ---- One against another

    /// The run on show against another: the one before it that it can be compared with, or one picked. What has come of
    /// the scores and of the battles it keeps smooth; and on asking of every scene and level, and what was different.
    fn compared(&mut self, ui: &mut Ui) {
        let shown = self.benchmarks.shown;
        let Some(this) = self.benchmarks.report() else { return };
        let runs = &self.benchmarks.runs;
        let picked = self.bench.against.as_ref().and_then(|file| runs.iter().position(|(path, _)| path == file)).filter(|&k| k != shown);
        let mut with = picked.or_else(|| self.benchmarks.before_at(shown)).unwrap_or(if shown + 1 < runs.len() { shown + 1 } else { 0 });
        let choices: Vec<(usize, String)> = runs.iter().enumerate().filter(|(k, _)| *k != shown)
            .map(|(k, (_, run))| (k, format!("{} · {} · {}", when(run), length(run), grouped(u64::from(run.scores().overall))))).collect();
        const TITLE: &str = n("THIS RUN AGAINST ANOTHER");
        const APART: f32 = 14.0;
        let widest = choices.iter().map(|(_, name)| widgets::galley(ui, RichText::new(name).font(body(13.0))).size().x).fold(0.0, f32::max) + 48.0;
        let list = |ui: &mut Ui, with: &mut usize| {
            let list = crate::library::choice(ui, "benchmark_against", widest.min(ui.available_width()), "", with, &choices);
            widgets::name_field(&list, t(TITLE));
            list.changed()
        };
        // (After its title where there is room for both, else under it.)
        let titled = widgets::galley(ui, RichText::new(t(TITLE)).font(strong(14.0))).size().x + APART;
        let changed = if ui.available_width() - titled >= widest.min(260.0) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = APART;
                widgets::card_title(ui, TITLE);
                list(ui, &mut with)
            }).inner
        } else {
            widgets::card_title(ui, TITLE);
            list(ui, &mut with)
        };
        if changed {
            self.bench.against = Some(runs[with].0.clone());
        }
        let that = &runs[with].1;
        let (now, then) = (this.scores(), that.scores());
        let score = |caption: &'static str, was: u32, is: u32| told(caption, (was as f32, grouped(u64::from(was))), (is as f32, grouped(u64::from(is))));
        let mut cells = vec![
            score(n("OVERALL SCORE"), then.overall, now.overall),
            score(n("GRAPHICS CARD"), then.gpu, now.gpu),
            score(n("PROCESSOR"), then.cpu, now.cpu),
            score(n("MEMORY"), then.ram, now.ram),
        ];
        if let (Some(was), Some(is)) = (that.battle(TARGET_FPS), this.battle(TARGET_FPS)) {
            cells.push(told(n("SMOOTH BATTLES"), (was.units() as f32, battle_words(Some(was))), (is.units() as f32, battle_words(Some(is)))));
        }
        figures(ui, &cells);
        let alike = this.content == that.content;
        if folds(ui, if self.bench.whole { t("HIDE THE DETAILS") } else { t("EVERY SCENE, AND WHAT WAS DIFFERENT") }, self.bench.whole).clicked() {
            self.bench.whole = !self.bench.whole;
        }
        if !self.bench.whole {
            return;
        }
        ui.add_space(space::S);
        let differences = differences(that, this);
        let rates = |ui: &mut Ui, heading: &'static str, rows: Vec<(String, f32, f32)>| {
            let rows: Vec<_> = rows.into_iter().filter(|(_, was, is)| *was > 0.0 && *is > 0.0).collect();
            if !rows.is_empty() {
                ta_ui::benchmark::changes_heading(ui, heading);
                rows.iter().for_each(|(name, was, is)| rate(ui, name, *was, *is));
            }
        };
        let scenes = |ui: &mut Ui| {
            if !alike {
                prose(ui, t("One of the two is of an earlier benchmark with other scenes: only their scores are set against each other."), STEEL);
                return;
            }
            // (A quick run plays the storm's first seconds alone: they are not the whole of it.)
            let whole = this.mode == that.mode;
            let scene = this.scenes().filter(|part| part.id != "war" && whole).filter_map(|part| Some((part_name(&part.id, this.content).0.to_string(), that.part(&part.id)?.stats.fps, part.stats.fps)));
            let size = this.war.iter().filter_map(|size| Some((format!("{} {}", grouped(u64::from(size.units)), t("UNITS")), that.war.iter().find(|other| other.units == size.units)?.stats.fps, size.stats.fps)));
            rates(ui, n("FRAMES A SECOND"), scene.chain(size).collect());
        };
        let different = |ui: &mut Ui| {
            if alike {
                rates(ui, n("GRAPHICS LEVELS"), LEVELS.iter().filter_map(|&level| Some((t(level.label()).to_string(), that.level(level)?.stats.fps, this.level(level)?.stats.fps))).collect());
                ui.add_space(space::S);
            }
            ta_ui::benchmark::changes_heading(ui, n("WHAT WAS DIFFERENT"));
            if differences.is_empty() {
                prose(ui, t("Nothing: both had the same version, driver and settings. A few percent either way are chance."), STEEL);
            } else {
                ta_ui::benchmark::changes_list(ui, &differences);
            }
        };
        // (Side by side as the sections over and under them are; no word of theirs is spread to the column's width.)
        const BETWEEN: f32 = 28.0;
        if ui.available_width() >= 700.0 {
            let each = (ui.available_width() - BETWEEN) / 2.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = BETWEEN;
                for side in [&scenes as &dyn Fn(&mut Ui), &different] {
                    ui.allocate_ui_with_layout(vec2(each, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(each);
                        ui.spacing_mut().item_spacing.x = space::S;
                        side(ui);
                    });
                }
            });
        } else {
            scenes(ui);
            ui.add_space(space::S);
            different(ui);
        }
    }

    // ---- The list

    /// So many are listed at first.
    const RUNS_FIRST: usize = 10;

    /// The runs there have been, the newest first: a row each with a scene of its own at its left, when it was, what it
    /// was, and what it came to; a press brings its report up. The latest ten, and the rest kept on asking. The one
    /// picked; and the rows, whose light goes round them once the steel is there.
    fn runs_list(&mut self, ui: &mut Ui, sheet: &mut Sheet) -> (Option<usize>, Vec<(egui::Response, Rect)>) {
        const HIGH: f32 = 66.0;
        /// The lamps of the one shown, and the room they take in every row.
        const LAMPS: egui::Vec2 = vec2(19.0, 13.0);
        /// No wider is a scene's picture read for it.
        const SMALL: u32 = 480;
        let (ctx, dir) = (ui.ctx().clone(), self.benchmarks.dir.clone());
        let count = self.benchmarks.runs.len();
        let listed = if self.bench.all { count } else { count.min(LauncherApp::RUNS_FIRST) };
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
        let (mut pick, mut rings) = (None, Vec::new());
        let weight = screen::weight(&ctx);
        let inset = by(weight, 10.0, 16.0) + steel::half(weight);
        sheet.flush(ui, listed as f32 * HIGH, |ui, room| {
            for (i, (file, report)) in self.benchmarks.runs.iter().enumerate().take(listed) {
                let rect = Rect::from_min_size(pos2(room.min.x, room.min.y + i as f32 * HIGH), vec2(room.width(), HIGH));
                let response = ui.interact(rect.shrink2(vec2(steel::half(weight), 0.0)), ui.id().with(file), Sense::click());
                widgets::reveal_focus(ui, &response);
                let shown = i == self.benchmarks.shown;
                let overall = report.scores().overall;
                let tier = Tier::of(overall);
                let age = when(report);
                let detail = format!("{} · {} × {} · v{}", length(report), report.width, report.height, report.version);
                // (Named for a screen reader as it reads: when, the run, its score and class; the
                // one shown, chosen.)
                response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, shown, format!("{age}, {detail}: {overall}, {}", tier.name())));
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
                let picture = self.benchmarks.glimpses.picture(&file.display().to_string()).map(|(picture, since)| (picture, crate::pages::posters::come(ui.ctx(), since)))
                    .or_else(|| crate::pages::land_of(ui.ctx(), &self.stills, WORLDS[2]).filter(|_| scene(report).is_none()));
                if let Some((picture, come)) = picture {
                    framed.show_in(ui, picture, land, 0.34, framed.light(come, 0.9));
                }
                let middle = inside.center().y;
                // From the right: its score, its class, and what had come of it since the one before.
                let right = inside.max.x - inset - LAMPS.x - 14.0;
                if shown {
                    let lamps = Rect::from_center_size(pos2(inside.max.x - inset - LAMPS.x / 2.0, middle), LAMPS);
                    let mut works = Works::new(&ctx, weight);
                    works.of(lamps).lamps(lamps, 3, 3.0, Lamp::Green);
                    painter.add(works.done());
                }
                let score = widgets::galley(ui, RichText::new(grouped(u64::from(overall))).font(display(26.0)));
                let (top, foot) = metal::cap_band(&score);
                let class = widgets::galley(ui, RichText::new(tier.name()).font(strong(10.5)).color(tier_color(tier)));
                // (Its thousands' comma hangs under it.)
                let y = middle - (foot - top + 7.0 + class.size().y) / 2.0;
                metal::embossed(painter, pos2(right - score.size().x, y - top), score.clone(), TEXT_BRIGHT);
                metal::outlined(painter, pos2(right - class.size().x, y + foot - top + 6.0), class.clone(), tier_color(tier));
                let mut room = right - score.size().x.max(class.size().x) - 16.0;
                if let Some(before) = self.benchmarks.before(i) {
                    let change = overall as f32 / before.scores().overall.max(1) as f32 - 1.0;
                    if change.abs() >= 0.01 && inside.width() >= 560.0 {
                        let (text, colour) = changed(change);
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
        });
        (pick, rings)
    }
}

/// The way to what is folded away under it (`open`: it is there): its words with an arrow after them.
fn folds(ui: &mut Ui, words: &str, open: bool) -> egui::Response {
    let galley = widgets::fitted_galley(ui, |size| RichText::new(words).font(strong(size)).color(Color32::PLACEHOLDER), 11.5, ui.available_width() - 16.0, 0.7);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::click());
    widgets::reveal_focus(ui, &response);
    let colour = CREAM.lerp_to_gamma(CREAM_BRIGHT, screen::heat(ui, &response));
    let painter = ui.painter();
    let middle = rect.center().y;
    widgets::paint_glyph(painter, if open { widgets::Glyph::Up } else { widgets::Glyph::Down }, pos2(rect.max.x - 5.0, middle), 0.7, colour);
    painter.galley_with_override_text_color(pos2(rect.min.x, middle - galley.size().y / 2.0), galley, colour);
    widgets::focus_ring(ui, &response, rect.expand2(vec2(3.0, 0.0)));
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::CollapsingHeader, true, open, words));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// What a change by this share (0.03: three percent more) is as words, and its colour: under a percent it is none.
fn changed(share: f32) -> (String, Color32) {
    let percent = (share.abs() * 100.0).round();
    if percent < 1.0 { ("±0%".to_string(), STEEL_DIM) } else if share > 0.0 { (format!("▲ {percent:.0}%"), GREEN) } else { (format!("▼ {percent:.0}%"), WARN) }
}

/// A figure now (its value, and in words), what it was, and what has come of it.
fn told(caption: &'static str, was: (f32, String), is: (f32, String)) -> Figure {
    let (change, colour) = if was.0 > 0.0 { changed(is.0 / was.0 - 1.0) } else { (String::new(), STEEL_DIM) };
    Figure { caption, value: is.1, colour: TEXT_BRIGHT, note: tf("before {value}", &[("value", &was.1)]), mark: Some((change, colour)) }
}

/// A line of the comparison: a scene or a level, its frames a second in the one and in the other, and the change.
fn rate(ui: &mut Ui, name: &str, was: f32, is: f32) {
    const HIGH: f32 = 21.0;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::hover());
    let painter = ui.painter();
    let (change, colour) = changed(is / was - 1.0);
    let middle = rect.center().y;
    painter.add(metal::seam(rect.x_range(), rect.max.y - 1.0));
    painter.text(pos2(rect.max.x, middle), Align2::RIGHT_CENTER, &change, strong(12.5), colour);
    let words = widgets::galley(ui, RichText::new(format!("{was:.0} → {is:.0}")).font(strong(13.0)).color(TEXT_BRIGHT));
    let left = rect.max.x - 58.0 - words.size().x;
    let name_there = widgets::fitted_galley(ui, |size| RichText::new(name).font(strong(size)).color(CREAM), 12.0, (left - rect.min.x - 10.0).max(40.0), 0.75);
    painter.galley(pos2(rect.min.x, middle - name_there.size().y / 2.0), name_there, CREAM);
    painter.galley(pos2(left, middle - words.size().y / 2.0), words, TEXT_BRIGHT);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{name}: {was:.0} → {is:.0}, {change}")));
}

/// What the second run had otherwise than the first: the game, the computer, and the settings.
fn differences(from: &Report, to: &Report) -> Vec<Change> {
    let driver = |r: &Report| format!("{} · {}", known(&r.system.backend), known(&r.system.driver));
    let memory = |r: &Report| if r.system.ram_mb > 0 { gb(r.system.ram_mb) } else { known("") };
    let skin = |r: &Report| crate::pages::skins::builtin_name(r.unit_skin()).unwrap_or_else(|| r.unit_skin().to_string());
    let own = [
        (n("VERSION"), from.version.clone(), to.version.clone()),
        (n("GRAPHICS CARD"), known(&from.system.gpu), known(&to.system.gpu)),
        (n("DRIVER"), driver(from), driver(to)),
        (n("PROCESSOR"), ta_ui::benchmark::short_cpu(&known(&from.system.cpu)), ta_ui::benchmark::short_cpu(&known(&to.system.cpu))),
        (n("MEMORY"), memory(from), memory(to)),
        (n("PICTURE SIZE"), format!("{} × {}", from.width, from.height), format!("{} × {}", to.width, to.height)),
        (n("UNIT SKIN"), skin(from), skin(to)),
    ];
    // (What other programs took of the processor, where either was made beside busy ones.)
    let others = |r: &Report| r.others.map_or_else(|| known(""), |others| threads_of(r, others));
    let beside = (from.disturbed().is_some() || to.disturbed().is_some()).then(|| (n("OTHER PROGRAMS"), others(from), others(to)));
    own.into_iter().chain(beside).filter(|(_, from, to)| from != to).map(|(setting, from, to)| Change { setting, from, to })
        .chain(ta_ui::benchmark::changes((&from.graphics, 0), (&to.graphics, 0))).collect()
}

// ---- Over time -------------------------------------------------------------------------------

/// What the runs scored, from the oldest to the newest: a point each, those that can be compared joined, over the
/// classes there; where the game was another version a line says which. The one under a click.
fn over_time(ui: &mut Ui, runs: &[(PathBuf, Report)], shown: usize) -> Option<usize> {
    let count = runs.len();
    let scores: Vec<u32> = runs.iter().map(|(_, run)| run.scores().overall).collect();
    let weight = screen::weight(ui.ctx());
    // (No key stops here: the list under it has the same runs.)
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), by(weight, 124.0, 156.0).round()), Sense::CLICK);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, runs.iter().zip(&scores).rev().map(|((_, run), score)| format!("{}: {}", when(run), grouped(u64::from(*score)))).collect::<Vec<_>>().join(", ")));
    let painter = ui.painter_at(rect.expand(2.0));
    let area = Rect::from_min_max(pos2(rect.min.x + 46.0, rect.min.y + 4.0), pos2(rect.max.x - 2.0, rect.max.y - 18.0));
    painter.add(metal::well(area, SLOT));
    // From a little under the least to a little over the most: no change of a percent or two looks like much.
    let (least, most) = scores.iter().fold((u32::MAX, 0), |(least, most), &score| (least.min(score), most.max(score)));
    let (middle, half) = ((least + most) as f32 / 2.0, ((most - least) as f32 * 0.62).max(most as f32 * 0.07).max(50.0));
    let (foot, top) = ((middle - half).max(0.0), middle + half);
    let up = |score: f32| area.max.y - ((score - foot) / (top - foot)).clamp(0.0, 1.0) * area.height();
    let step = nice_step((top - foot) / 3.0);
    let mut line = (foot / step).ceil() * step;
    while line <= top {
        let y = up(line);
        painter.hline(area.x_range(), y, Stroke::new(1.0, Color32::from_white_alpha(10)));
        painter.text(pos2(area.min.x - 6.0, y.clamp(area.min.y + 5.0, area.max.y - 5.0)), Align2::RIGHT_CENTER, grouped(line.round() as u64), body(11.0), STEEL_DIM);
        line += step;
    }
    // Where a class begins among them.
    for (k, class) in CLASSES.iter().enumerate().skip(1) {
        let at = starts(k) as f32;
        if at > foot && at < top {
            let (y, colour) = (up(at), tier_color(*class));
            painter.extend(Shape::dashed_line(&[pos2(area.min.x, y), pos2(area.max.x, y)], Stroke::new(1.0, colour.gamma_multiply(0.6)), 6.0, 4.0));
            painter.text(pos2(area.min.x + 6.0, y - 2.0), Align2::LEFT_BOTTOM, class.name(), strong(10.0), colour.gamma_multiply(0.85));
        }
    }
    // (The oldest at the left.)
    let across = |k: usize| area.min.x + ((count - 1 - k) as f32 + 0.5) / count as f32 * area.width();
    let at = |k: usize| pos2(across(k), up(scores[k] as f32));
    for k in 0..count.saturating_sub(1) {
        let (later, earlier) = (&runs[k].1, &runs[k + 1].1);
        if later.content == earlier.content {
            painter.line_segment([at(k + 1), at(k)], Stroke::new(1.6, CREAM.gamma_multiply(0.8)));
        }
        if later.version != earlier.version {
            let x = ((across(k) + across(k + 1)) / 2.0).round() + 0.5;
            painter.vline(x, area.y_range(), Stroke::new(1.0, LINE_HI));
            painter.text(pos2(x + 5.0, area.min.y + 4.0), Align2::LEFT_TOP, format!("v{}", later.version), strong(10.0), STEEL);
        }
    }
    let under = response.hover_pos().map(|pointer| (0..count).min_by(|&a, &b| (across(a) - pointer.x).abs().total_cmp(&(across(b) - pointer.x).abs())).unwrap_or(0));
    for k in 0..count {
        let quick = runs[k].1.mode == Mode::Quick;
        let (side, colour) = if k == shown { (9.0, LIVE_BRIGHT) } else if under == Some(k) { (8.0, TEXT_BRIGHT) } else { (6.0, CREAM_BRIGHT) };
        let point = Rect::from_center_size(at(k), vec2(side, side));
        // (A quick run is an outline: it measured less.)
        if quick {
            painter.rect_filled(point, CornerRadius::ZERO, SLOT);
            painter.rect_stroke(point, CornerRadius::ZERO, Stroke::new(1.5, colour), StrokeKind::Inside);
        } else {
            painter.rect_filled(point, CornerRadius::ZERO, colour);
        }
    }
    // When the first and the last of them were.
    let ends = [(count - 1, Align2::LEFT_BOTTOM, area.min.x), (0, Align2::RIGHT_BOTTOM, area.max.x)];
    for (k, align, x) in ends {
        painter.text(pos2(x, rect.max.y), align, when(&runs[k].1), body(11.0), STEEL_DIM);
    }
    let clicked = response.clicked();
    if let Some(k) = under {
        let run = &runs[k].1;
        painter.vline(across(k), area.y_range(), Stroke::new(1.0, TEXT_BRIGHT.gamma_multiply(0.35)));
        response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip_ui(|ui| {
            ui.label(RichText::new(grouped(u64::from(scores[k]))).font(strong(15.0)).color(TEXT_BRIGHT));
            ui.label(RichText::new(format!("{} · {}", when(run), length(run))).color(TEXT));
            ui.label(RichText::new(format!("{} × {} · v{}", run.width, run.height, run.version)).color(STEEL));
        });
        if clicked {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
            return Some(k);
        }
    }
    None
}
