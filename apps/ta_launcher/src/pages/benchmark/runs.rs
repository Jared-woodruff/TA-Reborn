//! ALL RUNS: the one on show, its medal and what has come of it since the one before; what all of them came to, a column
//! of lamps each; the one on show set against another; and the list of them, each brought up with a press.

use std::path::PathBuf;

use egui::emath::GuiRounding as _;
use egui::{Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::benchmark::{LEVELS, Mode, Report, TARGET_FPS, Tier, pictures_dir};
use ta_ui::badges;
use ta_ui::benchmark::{CLASSES, Change, along, battle_words, cast, starts};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::mint::Piece;
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::sheet::Sheet;
use super::{Figure, figures, gb, known, part_name, prose, threads_of};
use crate::app::{Action, LauncherApp};
use crate::library::screen::{self, by, level_with, standing_on};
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
    /// The tab, its screen `tall` in all where its parts can have that: the run picked in it, to be brought up.
    pub(super) fn runs_tab(&mut self, ui: &mut Ui, tall: f32) -> Option<usize> {
        /// The one on show beside what all of them came to, and how narrow it may be there.
        const SHARES: ([f32; 2], f32) = ([0.34, 0.66], 168.0);
        let (ctx, top) = (ui.ctx().clone(), ui.cursor().min.y);
        let weight = screen::weight(&ctx);
        let mut pick = None;
        let mut sheet = Sheet::on(ui);
        // (The scores have all the room the rest of the page leaves in sight: as much as it took the frame before.)
        let took = ui.id().with("the rest of the runs");
        let rest = ui.data(|data| data.get_temp::<f32>(took));
        let (least, most) = (by(weight, 150.0, 196.0), by(weight, 250.0, 660.0));
        let high = rest.map_or(least, |rest| (tall - rest).clamp(least, most)).round();
        let beside = sheet.beside(&SHARES.0, SHARES.1);
        sheet.row(ui, &SHARES.0, SHARES.1, |ui, part| if part == 0 {
            self.run_told(ui, if beside { high } else { by(weight, 118.0, 150.0) });
        } else {
            let under = ui.cursor().min.y;
            widgets::card_title(ui, "THE SCORES OVER TIME");
            pick = over_time(ui, &self.benchmarks.runs, self.benchmarks.shown, high - (ui.cursor().min.y - under));
        });
        if self.benchmarks.runs.len() > 1 {
            sheet.row(ui, &[1.0], 0.0, |ui, _| self.compared(ui));
        }
        let (picked, rings) = self.runs_list(ui, &mut sheet);
        const FIRST: usize = LauncherApp::RUNS_FIRST;
        let (count, dir) = (self.benchmarks.runs.len(), self.benchmarks.dir.clone());
        let (mut more, mut open) = (false, false);
        sheet.row(ui, &[1.0], 0.0, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 6.0);
                // (The runs past the first ten, a click away.)
                if count > FIRST {
                    let label = if self.bench.all { t("SHOW THE LATEST TEN").to_string() } else { tf("SHOW {count} MORE", &[("count", &(count - FIRST))]) };
                    more = ui.add(widgets::ActionButton::secondary(&label).height(28.0).within(ui.available_width())).clicked();
                }
                let folder = widgets::ActionButton::secondary("OPEN THE REPORTS' FOLDER").height(28.0).within(ui.available_width());
                open = ui.add(folder).hover_tip(dir.display().to_string()).clicked();
            });
        });
        sheet.done(ui);
        for (response, rect) in rings {
            widgets::focus_ring(ui, &response, rect.shrink2(vec2(steel::half(weight), 0.0)));
        }
        if more { self.bench.all = !self.bench.all; }
        if open { self.push(Action::OpenFolder(dir)); }
        let now = ui.min_rect().max.y - top - high;
        if rest.is_none_or(|rest| (rest - now).abs() > 0.5) {
            ui.data_mut(|data| data.insert_temp(took, now));
            ctx.request_discard("the scores have the room the rest of the runs leaves");
        }
        picked.or(pick)
    }

    // ---- The one on show

    /// The run on show, `high`: its medal, its class and its score, and in words what has come of it since the one before.
    fn run_told(&self, ui: &mut Ui, high: f32) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        let Some(report) = self.benchmarks.report() else { return };
        let (shown, painter) = (self.benchmarks.shown, ui.painter());
        let weight = screen::weight(ui.ctx());
        let score = report.scores().overall;
        let class = Tier::of(score);
        let caption = widgets::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::upper(&format!("{} · {}", length(report), when(report)))).font(strong(size)), 11.0, rect.width(), 0.75);
        painter.galley_with_override_text_color(rect.min, caption.clone(), STEEL);
        // What has come of it since the run before it: one like it, or else whichever that was.
        let runs = &self.benchmarks.runs;
        let before = self.benchmarks.before_at(shown).or_else(|| (shown + 1 < runs.len()).then_some(shown + 1)).map(|k| &runs[k].1);
        let since = before.map(|before| {
            let (was, share) = (before.scores().overall, score as f32 / before.scores().overall.max(1) as f32 - 1.0);
            let (change, colour) = changed(share);
            let change = if share.abs() * 100.0 < 1.0 { crate::pages::sentence(t("much the same")) } else { change };
            (change, colour, format!("{} ({})", tf("The run before scored {score}", &[("score", &grouped(u64::from(was)))]), when(before)))
        });
        let laid = since.as_ref().map(|(change, colour, words)| {
            let change = widgets::fitted_galley(ui, |size| RichText::new(change).font(strong(size)), by(weight, 15.0, 18.0), rect.width(), 0.7);
            let words = widgets::wrapped_galley(ui, RichText::new(words).font(body(by(weight, 12.2, 13.6))).color(Color32::PLACEHOLDER), rect.width());
            (change, *colour, words)
        });
        let best = self.benchmarks.best(shown);
        // All of it about the middle of what is under the caption: its words beside the medal, or in a high bay the medal
        // as large as there is room for and they under it.
        const PLATE: f32 = 18.0;
        let under = laid.as_ref().map_or(0.0, |(change, _, words)| 12.0 + change.size().y.max(PLATE) + 3.0 + words.size().y);
        let room = Rect::from_min_max(pos2(rect.min.x, rect.min.y + caption.size().y + 6.0), rect.max);
        let high = room.height() - under >= rect.width() * 0.8;
        let set = |words: String, size: f32, room: f32, least: f32| widgets::fitted_galley(ui, |size| RichText::new(&words).font(display(size)), size, room, least);
        let tall = |galley: &egui::Galley| { let (top, foot) = metal::cap_band(galley); foot - top };
        let about = |wide: f32| if high { rect.center().x - wide * 0.5 } else { rect.min.x };
        let (cell, foot) = if high {
            let (name, figure) = (set(class.name().to_string(), by(weight, 18.0, 24.0), rect.width(), 0.6), set(grouped(u64::from(score)), by(weight, 42.0, 62.0), rect.width(), 0.5));
            let (between, apart) = (by(weight, 12.0, 18.0), by(weight, 8.0, 12.0));
            let words = between + tall(&name) + apart + tall(&figure) + 6.0;
            let medal = (rect.width() * 0.72).min(room.height() - under - words).min(by(weight, 160.0, 230.0)).max(44.0).round();
            let top = (room.center().y - (medal + words + under) * 0.5).max(room.min.y);
            let cell = Rect::from_min_size(pos2(about(medal), top), vec2(medal, medal)).round_ui();
            let y = cell.max.y + between + tall(&name);
            metal::embossed(painter, standing_on(&name, about(name.size().x), y), name.clone(), tier_color(class));
            metal::embossed(painter, standing_on(&figure, about(figure.size().x), y + apart + tall(&figure)), figure.clone(), TEXT_BRIGHT);
            (cell, cell.max.y + words)
        } else {
            let medal = (rect.width() * 0.40).min(room.height() - under).min(by(weight, 92.0, 128.0)).max(44.0).round();
            let top = (room.center().y - (medal + under) * 0.5).max(room.min.y);
            // (A medal leaves a little room round itself in its cell.)
            let cell = Rect::from_min_size(pos2(rect.min.x - medal * 0.05, top), vec2(medal, medal)).round_ui();
            let (x, wide) = (cell.max.x + medal * 0.08, (rect.max.x - cell.max.x - medal * 0.08).max(20.0));
            let (name, figure) = (set(class.name().to_string(), by(weight, 15.0, 20.0), wide, 0.6), set(grouped(u64::from(score)), by(weight, 34.0, 50.0), wide, 0.5));
            let apart = medal * 0.10;
            let y = cell.center().y - (tall(&name) + apart + tall(&figure)) * 0.5;
            metal::embossed(painter, standing_on(&name, x, y + tall(&name)), name.clone(), tier_color(class));
            metal::embossed(painter, standing_on(&figure, x, y + tall(&name) + apart + tall(&figure)), figure.clone(), TEXT_BRIGHT);
            (cell, cell.max.y)
        };
        badges::paint_piece(ui.ctx(), painter, cell, Piece::Class(class as usize), 1.0, Color32::WHITE);
        let mut told = vec![class.name().to_string(), grouped(u64::from(score))];
        if let Some((change, colour, words)) = laid {
            let line = foot + 12.0 + change.size().y.max(PLATE) * 0.5;
            let plate = widgets::galley(ui, RichText::new(t("BEST YET")).font(strong(10.5)).color(Color32::PLACEHOLDER));
            let wide = change.size().x + 10.0 + plate.size().x + 14.0;
            let best = best && wide <= rect.width();
            let x = about(if best { wide } else { change.size().x });
            metal::outlined(painter, level_with(&change, x, line), change.clone(), colour);
            if best {
                let place = Rect::from_min_size(pos2(x + change.size().x + 10.0, line - PLATE * 0.5), vec2(plate.size().x + 14.0, PLATE));
                painter.add(metal::slab(ui.ctx(), place, metal::Slab::Plate, 0.0, false));
                painter.galley_with_override_text_color(level_with(&plate, place.min.x + 7.0, line), plate, CREAM_BRIGHT);
            }
            painter.galley_with_override_text_color(pos2(about(words.size().x), line + change.size().y.max(PLATE) * 0.5 + 3.0), words.clone(), STEEL);
            told.extend([change.text().to_string(), words.text().to_string()]);
        }
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, told.join(", ")));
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

    /// The runs there have been, the newest first: a row each with a scene of its own at its left and the medal of its
    /// class, when it was, what it was, and what it came to; a press brings its report up. The latest ten, and the rest
    /// kept on asking. The one picked; and the rows, whose light goes round them once the steel is there.
    fn runs_list(&mut self, ui: &mut Ui, sheet: &mut Sheet) -> (Option<usize>, Vec<(egui::Response, Rect)>) {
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
        // (Its pictures may be gone from beside a report.)
        let bare = |own: &crate::benchmarks::Pictures, file: &std::path::Path, report: &Report| scene(report).is_none() || !own.loading() && own.picture(&file.display().to_string()).is_none();
        if self.benchmarks.runs.iter().take(listed).any(|(file, report)| bare(&self.benchmarks.glimpses, file, report)) {
            self.want_lands(&ctx, [WORLDS[2].to_string()]);
            self.take_in_pictures(&ctx);
        }
        let (mut pick, mut rings) = (None, Vec::new());
        let weight = screen::weight(&ctx);
        let tall = by(weight, 50.0, 66.0).round();
        let inset = by(weight, 10.0, 16.0) + steel::half(weight);
        sheet.flush(ui, listed as f32 * tall, |ui, room| {
            for (i, (file, report)) in self.benchmarks.runs.iter().enumerate().take(listed) {
                let rect = Rect::from_min_size(pos2(room.min.x, room.min.y + i as f32 * tall), vec2(room.width(), tall));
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
                let land = Rect::from_min_size(inside.min, vec2((inside.width() * 0.24).min(320.0).floor(), inside.height()));
                let picture = self.benchmarks.glimpses.picture(&file.display().to_string()).map(|(picture, since)| (picture, crate::pages::posters::come(ui.ctx(), since)))
                    .or_else(|| crate::pages::land_of(ui.ctx(), &self.stills, WORLDS[2]).filter(|_| bare(&self.benchmarks.glimpses, file, report)));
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
                // Its class's medal between its picture and its words.
                let medal = Rect::from_min_size(pos2(land.min.x + land.width() * 0.90, rect.min.y + 4.0), egui::Vec2::splat(tall - 8.0)).round_ui();
                badges::paint_piece(&ctx, painter, medal, Piece::Class(tier as usize), 1.0, Color32::WHITE);
                let left = medal.max.x + by(weight, 8.0, 12.0);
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

/// What the runs scored, from the oldest to the newest, in a chart `high`: a column of lamps each, as many alight as its
/// score has of the scale, in the colour of its class; over it the score, under it the version, and at the left the
/// classes, each where it begins. (Columns that are dark are for the runs to come.) The one under a click.
fn over_time(ui: &mut Ui, runs: &[(PathBuf, Report)], shown: usize, high: f32) -> Option<usize> {
    let count = runs.len();
    let scores: Vec<u32> = runs.iter().map(|(_, run)| run.scores().overall).collect();
    let weight = screen::weight(ui.ctx());
    // (No key stops here: the list under it has the same runs.)
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), high.max(90.0)), Sense::CLICK);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, runs.iter().zip(&scores).rev().map(|((_, run), score)| format!("{}: {}", when(run), grouped(u64::from(*score)))).collect::<Vec<_>>().join(", ")));
    let painter = ui.painter();
    let small = |words: String, colour: Color32, size: f32| widgets::galley(ui, RichText::new(words).font(strong(size)).color(colour));
    // From nothing to a little over where the next class begins: there is always one to come.
    let most = scores.iter().copied().max().unwrap_or(0);
    let scale = Tier::of(most).next_at().map_or(0.0, |next| next as f32 * 1.13).max(most as f32 * 1.06);
    let classes: Vec<(usize, Tier)> = CLASSES.iter().copied().enumerate().filter(|(k, _)| starts(*k) < scale).collect();
    let medal = by(weight, 19.0, 26.0).round();
    let names: Vec<_> = classes.iter().map(|(_, class)| small(class.name().to_string(), tier_color(*class), 10.0)).collect();
    let named = rect.width() >= 380.0;
    let axis = medal + 4.0 + if named { names.iter().map(|name| name.size().x).fold(0.0, f32::max) + 13.0 } else { 4.0 };
    const OVER: f32 = 17.0;
    const UNDER: f32 = 31.0;
    let area = Rect::from_min_max(pos2(rect.min.x + axis, rect.min.y + OVER), pos2(rect.max.x, rect.max.y - UNDER)).round_ui();
    let up = |score: f32| area.max.y - (score / scale).clamp(0.0, 1.0) * area.height();
    // Where each class begins: its medal and its name on a line that goes on behind the columns. (Of two with no room for
    // both the higher; the next one to come cast as far as the best run has come.)
    let mut over = f32::NEG_INFINITY;
    for (&(k, class), name) in classes.iter().zip(&names).rev() {
        let y = up(starts(k)).round();
        let colour = tier_color(class);
        painter.hline(area.min.x - 4.0..=area.max.x, y, Stroke::new(1.0, colour.gamma_multiply(if k == 0 { 0.5 } else { 0.28 })));
        if y - medal < over { continue; }
        over = y + 1.0;
        let cell = Rect::from_min_size(pos2(rect.min.x, y - medal), vec2(medal, medal));
        badges::paint_piece(ui.ctx(), painter, cell, Piece::Class(k), cast(k, along(most as f32)), Color32::WHITE);
        if named { painter.galley(level_with(name, cell.max.x + 4.0, cell.center().y), name.clone(), colour); }
    }
    // The columns: the oldest at the left, and dark ones past the newest as far as there is room.
    let wide = by(weight, 40.0, 54.0);
    let slots = count.max((area.width() / wide) as usize).max(1);
    let pitch = area.width() / slots as f32;
    let middle = |k: usize| area.min.x + ((count - 1 - k) as f32 + 0.5) * pitch;
    let under = response.hover_pos().and_then(|pointer| (0..count).find(|&k| (middle(k) - pointer.x).abs() <= pitch * 0.5));
    let column = (pitch * 0.58).min(30.0).max(3.0);
    for (k, light) in [(Some(shown), 1.0), (under, 0.55)] {
        let Some(k) = k.filter(|&k| k < count) else { continue };
        // (Behind its words too, where they are no wider than it.)
        let tall = if pitch >= 44.0 { rect.y_range().expand(2.0) } else { area.y_range().expand(3.0) };
        let behind = Rect::from_x_y_ranges(middle(k) - pitch * 0.5..=middle(k) + pitch * 0.5, tall).round_ui();
        painter.add(metal::vgrad(behind, screen::WASH.gamma_multiply(0.06 * light), screen::WASH.gamma_multiply(0.5 * light)));
    }
    let mut works = Works::new(ui.ctx(), 1.0);
    for slot in 0..slots {
        let run = (slot < count).then(|| count - 1 - slot);
        // (A quick run measured less: its column is slimmer.)
        let quick = run.is_some_and(|k| runs[k].1.mode == Mode::Quick);
        let x = area.min.x + (slot as f32 + 0.5) * pitch;
        let lamps = Rect::from_center_size(pos2(x, area.center().y), vec2(if quick { column * 0.5 } else { column }, area.height())).round_ui();
        let light = run.map_or(Lamp::Green, |k| Lamp::Own(tier_color(Tier::of(scores[k]))));
        let share = run.map_or(0.0, |k| scores[k] as f32 / scale);
        let bright = if run.is_some() && (run == Some(shown) || run == under) { 0.35 } else { 0.0 };
        works.lights_by(lamps, |lamp, lamps| (light, (share * lamps as f32 - lamp as f32).clamp(0.0, 1.0), bright));
    }
    painter.add(works.done());
    // Over each its score, and under it its version and when it was: where there is no room for all of them, those of the
    // one on show and of the one pointed at, and the version where it is another than before.
    let mut taken: Vec<Rect> = Vec::new();
    let mut set = |k: usize, words: std::sync::Arc<egui::Galley>, y: f32, colour: Color32| {
        let x = (middle(k) - words.size().x * 0.5).clamp(area.min.x - 2.0, (area.max.x - words.size().x).max(area.min.x - 2.0));
        let at = level_with(&words, x, y);
        let room = Rect::from_min_size(at, words.size());
        if taken.iter().any(|taken| taken.expand2(vec2(5.0, -3.0)).intersects(room)) { return; }
        taken.push(room);
        painter.galley_with_override_text_color(at, words, colour);
    };
    let mut order: Vec<usize> = [Some(shown), under, Some(0), Some(count - 1)].into_iter().flatten().filter(|&k| k < count).collect();
    order.extend((0..count).rev());
    for k in order {
        let (run, told) = (&runs[k].1, k == shown || under == Some(k));
        set(k, small(grouped(u64::from(scores[k])), TEXT, by(weight, 11.0, 12.5)), rect.min.y + 5.0, if told { TEXT_BRIGHT } else { TEXT });
        set(k, small(run.version.clone(), STEEL, 10.5), area.max.y + 10.0, if told { TEXT_BRIGHT } else { STEEL });
        set(k, widgets::galley(ui, RichText::new(when(run)).font(body(10.5))), area.max.y + 24.0, if told { TEXT } else { STEEL_DIM });
    }
    let clicked = response.clicked();
    if let Some(k) = under {
        let run = &runs[k].1;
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
