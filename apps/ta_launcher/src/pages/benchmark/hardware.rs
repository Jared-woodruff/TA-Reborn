//! HARDWARE: the computer a run was on and what its scores were made of, the stress test, where the graphics card's time
//! goes and what each effect costs.

use egui::{Align2, CornerRadius, Rect, RichText, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::benchmark::{Effect, Report};
use ta_ui::benchmark::{SLOT, STEADY, level_name, round_lights};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::steel::{Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::sheet::Sheet;
use super::{Figure, PASS_ORDER, accessibility_summary, figures, gb, known, legend, ms, part_title, pass_style, prose, skins};
use crate::pages::score::{self, CPU, GPU, RAM};
use crate::pages::{caption_width, field_with};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// The tab: of the run `report`, with the latest stress test (`came`: it has just come in, and is to be in sight).
/// Whether another is asked for (`why`: what keeps one from starting now).
pub(super) fn show(ui: &mut Ui, report: &Report, stress: Option<&Report>, why: Option<&'static str>, came: bool) -> bool {
    let mut asked = false;
    let mut sheet = Sheet::on(ui);
    sheet.row(ui, &[1.0, 1.0], 330.0, |ui, k| if k == 0 { system(ui, report) } else { scores(ui, report) });
    sheet.row(ui, &[1.0, 1.0], 330.0, |ui, k| {
        if k == 0 {
            asked |= stress_test(ui, why);
        } else {
            stressed(ui, stress);
            if came {
                ui.scroll_to_rect(ui.min_rect(), Some(egui::Align::Center));
            }
        }
    });
    if report.first() {
        sheet.row(ui, &[1.0], 0.0, |ui, _| {
            prose(ui, t("A report of the first benchmark (three battles): its scores stand as they were given. Run the benchmark again to see its eight scenes with their pictures, where the graphics card's time goes and what each effect costs."), TEXT);
        });
    } else {
        sheet.row(ui, &[1.0, 1.0], 330.0, |ui, k| {
            if k == 0 {
                widgets::card_title(ui, "WHERE THE GRAPHICS CARD'S TIME GOES");
                passes_chart(ui, report);
            } else {
                widgets::card_title(ui, "WHAT EACH EFFECT COSTS");
                effects_chart(ui, report);
            }
        });
    }
    sheet.done(ui);
    asked
}

/// The computer the run was on.
fn system(ui: &mut Ui, r: &Report) {
    let s = &r.system;
    widgets::card_title(ui, "THIS COMPUTER");
    let (own, enemies) = skins(r);
    let mut captions = vec![n("GRAPHICS CARD"), n("DRIVER"), n("PROCESSOR"), n("MEMORY"), n("SCREEN"), n("THE GAME USED"), n("GRAPHICS LEVEL"), n("UNIT SKIN")];
    captions.extend((own != enemies).then_some(n("ENEMY UNITS")));
    captions.extend((!r.left_out.is_empty()).then_some(n("LEFT OUT")));
    let width = caption_width(ui, &captions);
    field_with(ui, n("GRAPHICS CARD"), width, |ui| {
        prose(ui, &if s.vram_mb > 0 { format!("{} · {}", s.gpu, gb(s.vram_mb)) } else { s.gpu.clone() }, TEXT_BRIGHT);
    });
    field_with(ui, n("DRIVER"), width, |ui| {
        prose(ui, &format!("{} · {}", s.backend, s.driver), TEXT);
    });
    field_with(ui, n("PROCESSOR"), width, |ui| {
        prose(ui, &tf("{cpu} · {threads} threads", &[("cpu", &known(&ta_ui::benchmark::short_cpu(&s.cpu))), ("threads", &s.threads)]), TEXT_BRIGHT);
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
    // What it was drawn with.
    let samples = if r.graphics.msaa <= 1 { t("no antialiasing").to_string() } else { tf("{n}× antialiasing", &[("n", &r.graphics.msaa)]) };
    field_with(ui, n("GRAPHICS LEVEL"), width, |ui| {
        prose(ui, &format!("{} · {samples}", level_name(r.graphics.preset)), TEXT);
    });
    let alike = own == enemies;
    field_with(ui, n("UNIT SKIN"), width, |ui| {
        prose(ui, &own, TEXT);
    });
    if !alike {
        field_with(ui, n("ENEMY UNITS"), width, |ui| {
            prose(ui, &enemies, TEXT);
        });
    }
    if !r.left_out.is_empty() {
        field_with(ui, n("LEFT OUT"), width, |ui| {
            prose(ui, &r.left_out.join(", "), WARN);
        });
    }
}

/// What the scores were made of, and what they compare with.
fn scores(ui: &mut Ui, report: &Report) {
    let scores = report.scores();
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
    if report.unit_skin() != "reborn" || report.enemy_unit_skin() != "reborn" {
        prose(ui, t("Compare scores with the same unit skin."), STEEL);
    }
    if report.reduced_motion || report.reduced_flashes {
        prose(ui, &accessibility_summary(report), WARN);
    }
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
    let value_width = 104.0;
    let mut cheap = Vec::new();
    for (effect, cost, share) in &costs {
        if *cost < NOISE {
            cheap.push(t(ta_ui::benchmark::effect_label(*effect)));
            continue;
        }
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let painter = ui.painter();
        painter.text(pos2(row.min.x, row.center().y), Align2::LEFT_CENTER, t(ta_ui::benchmark::effect_label(*effect)), strong(12.5), TEXT_BRIGHT);
        let bar = Rect::from_min_max(pos2(row.min.x + label_width, row.center().y - 5.0), pos2((row.max.x - value_width).max(row.min.x + label_width + 40.0), row.center().y + 5.0));
        let mut works = Works::new(ui.ctx(), 1.0);
        works.of(row).fill(bar.expand2(vec2(1.5, 1.5)), SLOT);
        works.lights(bar, cost / most, Lamp::Own(GPU), 0.0);
        painter.add(works.done());
        painter.text(pos2(bar.max.x + 10.0, row.center().y), Align2::LEFT_CENTER, tf("{ms} ms · {share}%", &[("ms", &format!("{cost:.1}")), ("share", &format!("{:.0}", share * 100.0))]), strong(12.0), TEXT);
    }
    if !cheap.is_empty() {
        ui.add_space(space::XS);
        prose(ui, &tf("Too little to measure here: {effects}.", &[("effects", &cheap.join(", "))]), STEEL);
    }
    ui.add_space(space::XS);
    prose(ui, t("Each from the same seconds at High, the rest as they were; full resolution against three quarters of it. What an effect costs depends on what is in view: water, trees and fire are, here."), STEEL_DIM);
}

// ---- The stress test -------------------------------------------------------------------------

/// What it is, and the way to have one: whether it was asked for.
fn stress_test(ui: &mut Ui, why: Option<&'static str>) -> bool {
    widgets::card_title(ui, "STRESS TEST");
    prose(ui, t("A computer that is fast for a minute may slow down as it gets warm. The stress test plays the storm's heaviest seconds over and over for ten minutes and shows whether it keeps its pace."), TEXT);
    ui.add_space(space::XS);
    let response = ui.add_enabled(why.is_none(), ActionButton::secondary("RUN STRESS TEST").height(34.0));
    let response = match why {
        Some(why) => response.disabled_tip(why),
        None => response.hover_tip(t("The storm for ten minutes in the game's window; Esc in the game stops it")),
    };
    score::keeps_the_keys(&response, false);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::BigButton);
    }
    response.clicked()
}

/// What the latest one came to: how much of its pace the computer kept, round by round.
fn stressed(ui: &mut Ui, report: Option<&Report>) {
    let Some((report, kept)) = report.and_then(|report| Some((report, report.steadiness()?))) else {
        widgets::card_title(ui, "THE LATEST STRESS TEST");
        prose(ui, t("There has been none on this computer yet."), STEEL);
        return;
    };
    widgets::card_title(ui, "THE LATEST STRESS TEST");
    let steady = kept >= STEADY;
    let when = crate::battles::age(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(report.when));
    let (word, colour) = if steady { (t("STEADY"), GREEN) } else { (t("SLOWED DOWN"), WARN) };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        metal::embossed_label(ui, RichText::new(word).font(display(26.0)), colour);
        ui.label(RichText::new(format!("{when} · {} × {}", report.width, report.height)).font(body(12.0)).color(STEEL));
    });
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
    round_lights(ui, rect.shrink2(vec2(0.0, 3.0)), &report.rounds, 26.0, 1.0);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, report.rounds.iter().map(|round| format!("{:.0}", round.fps)).collect::<Vec<_>>().join(", ")));
    let rounds = &report.rounds;
    let slowest = rounds.iter().map(|round| round.fps).fold(f32::INFINITY, f32::min);
    let fastest = rounds.iter().map(|round| round.fps).fold(0.0, f32::max);
    let fps = |fps: f32| tf("{fps} FPS", &[("fps", &format!("{fps:.0}"))]);
    figures(ui, &[
        Figure::new(n("KEPT OF ITS PACE"), format!("{:.0}%", kept * 100.0), String::new(), if steady { TEXT_BRIGHT } else { WARN }),
        Figure::new(n("FASTEST ROUND"), fps(fastest), String::new(), TEXT_BRIGHT),
        Figure::new(n("SLOWEST ROUND"), fps(slowest), String::new(), TEXT_BRIGHT),
        Figure::new(n("LAST ROUND"), fps(rounds.last().map_or(0.0, |round| round.fps)), String::new(), TEXT_BRIGHT),
    ]);
    if !steady {
        prose(ui, t("Check the computer's cooling and its power settings."), WARN);
    }
}
