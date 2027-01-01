//! THE RUN: its frame rate and its work second by second, what every scene came to, and how long its frames took.

use egui::{Align2, Color32, CornerRadius, Mesh, Rect, RichText, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::benchmark::{FRAME_BUCKETS, LEAST_FPS, Pace, Report, Sample, Stats, TARGET_FPS};
use ta_ui::benchmark::{SLOT, battle_words, paced};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::steel::{Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::sheet::Sheet;
use super::{Doublings, FPS, Figure, clock, figures, legend, ms, part_name, part_title, prose};
use crate::library::screen::{self, by};
use crate::pages::score::{self, CPU, GPU, RAM};
use crate::theme::*;
use crate::widgets::{self, caption};

pub(super) fn show(ui: &mut Ui, report: &Report) {
    let mut sheet = Sheet::on(ui);
    sheet.row(ui, &[1.0], 0.0, |ui, _| {
        widgets::card_title(ui, "THE RUN IN TIME");
        timeline(ui, report);
    });
    sheet.row(ui, &[1.0], 0.0, |ui, _| scenes(ui, report));
    if !report.first() {
        sheet.row(ui, &[1.5, 1.0], 290.0, |ui, k| if k == 0 { frame_times(ui, report) } else { slow_frames(ui, report) });
    }
    sheet.done(ui);
}

/// The scale of the work on a frame, which holds all of it that is shown (a tick may take longer than all else on a frame;
/// and where the graphics card does not time its work, nothing of it is shown).
pub(super) fn work_scale(samples: &[Sample], gpu_timed: bool) -> Doublings {
    let most = samples.iter().map(|s| s.cpu_ms.max(s.tick_ms).max(if gpu_timed { s.gpu_ms } else { 0.0 })).fold(8.0f32, f32::max);
    Doublings { low: 0.25, high: most * 1.15 }
}

/// The run in time: the frame rate (its slowest frame's band below it, the target's line) over
/// the processor's and the graphics card's work on a frame, each part in its band; the values
/// under the pointer. Both scales go by doublings: a scene of six hundred frames a second would leave
/// those of sixty no room.
fn timeline(ui: &mut Ui, r: &Report) {
    let samples = &r.timeline;
    if samples.len() < 2 {
        prose(ui, t("No frames were measured."), STEEL);
        return;
    }
    legend(ui, vec2(14.0, 4.0), [(FPS, n("Frames a second")), (FPS.gamma_multiply(0.5), n("Slowest frame")), (CPU, n("Processor (ms)")), (GPU, n("Graphics card (ms)")), (CPU.gamma_multiply(0.5), n("Simulation tick (ms)"))]);
    ui.add_space(space::XS);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 360.0), Sense::hover());
    let painter = ui.painter_at(rect.expand(2.0));
    let left = 34.0;
    let fps_area = Rect::from_min_max(pos2(rect.min.x + left, rect.min.y + 36.0), pos2(rect.max.x - 6.0, rect.min.y + 212.0));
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
    let (least, most) = samples.iter().filter(|s| s.fps > 0.0).fold((TARGET_FPS / 2.0, TARGET_FPS * 2.0), |(least, most): (f32, f32), s| (least.min(s.low.min(s.fps)), most.max(s.fps)));
    let rate = Doublings { low: least.max(5.0) * 0.9, high: most * 1.12 };
    let y_fps = |v: f32| fps_area.max.y - rate.share(v) * fps_area.height();
    let scale = |area: Rect, lines: Vec<f32>, y: &dyn Fn(f32) -> f32| for v in lines {
        painter.hline(area.x_range(), y(v), Stroke::new(1.0, Color32::from_white_alpha(10)));
        let words = if v < 1.0 { format!("{v}") } else { format!("{v:.0}") };
        painter.text(pos2(area.min.x - 6.0, y(v).clamp(area.min.y + 5.0, area.max.y - 5.0)), Align2::RIGHT_CENTER, words, body(11.0), if v == TARGET_FPS && area == fps_area { GREEN } else { STEEL_DIM });
    };
    scale(fps_area, rate.lines(TARGET_FPS, fps_area.height(), 14.0), &y_fps);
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
    let work = work_scale(samples, r.gpu_timed);
    let y_ms = |v: f32| work_area.max.y - work.share(v) * work_area.height();
    scale(work_area, work.lines(1.0, work_area.height(), 14.0), &y_ms);
    let series = |f: fn(&Sample) -> f32| samples.iter().map(|s| pos2(x_of(s.t + 0.125), y_ms(f(s)))).collect::<Vec<_>>();
    painter.add(Shape::line(series(|s| s.tick_ms), Stroke::new(1.0, CPU.gamma_multiply(0.5))));
    painter.add(Shape::line(series(|s| s.cpu_ms), Stroke::new(1.4, CPU)));
    if r.gpu_timed {
        painter.add(Shape::line(series(|s| s.gpu_ms), Stroke::new(1.4, GPU)));
    }
    // The time under it all.
    let t_step = [2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|step| *step >= (t1 - t0) / 9.0).unwrap_or(600.0);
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
            painter.rect_filled(Rect::from_center_size(pos2(x, y_fps(s.fps)), vec2(6.0, 6.0)), 0.0, FPS);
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

// ---- Each scene ------------------------------------------------------------------------------

/// A column of figures: its head, how wide it is, and in how wide a table it is there.
struct Column {
    of: Of,
    head: &'static str,
    wide: f32,
    from: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Of {
    Fps,
    Low,
    Lowest,
    Stutters,
    Processor,
    Card,
    Simulation,
    Units,
}

const COLUMNS: [Column; 8] = [
    Column { of: Of::Fps, head: n("FPS"), wide: 48.0, from: 0.0 },
    Column { of: Of::Low, head: n("1% LOW"), wide: 58.0, from: 0.0 },
    Column { of: Of::Lowest, head: n("0.1% LOW"), wide: 68.0, from: 900.0 },
    Column { of: Of::Stutters, head: n("STUTTERS"), wide: 72.0, from: 700.0 },
    Column { of: Of::Processor, head: n("PROCESSOR"), wide: 84.0, from: 620.0 },
    Column { of: Of::Card, head: n("GRAPHICS CARD"), wide: 98.0, from: 620.0 },
    Column { of: Of::Simulation, head: n("SIMULATION"), wide: 84.0, from: 780.0 },
    Column { of: Of::Units, head: n("UNITS"), wide: 64.0, from: 400.0 },
];

/// A line of the table: a scene, a size of the war that grows, or all of them together.
struct Line {
    name: String,
    under: String,
    /// What it came to; of the war all its sizes say that, each on a line of its own.
    stats: Option<Stats>,
    instead: String,
    small: bool,
    last: bool,
}

/// What each scene came to, and all of them together: its rate in lights and figures, and its work on a frame, what
/// set its pace bright among them.
fn scenes(ui: &mut Ui, r: &Report) {
    widgets::card_title(ui, if r.first() { "EACH BATTLE" } else { "EACH SCENE" });
    let mut lines = Vec::new();
    for part in r.scenes() {
        let (name, under) = part_name(&part.id, r.content);
        let war = part.id == "war" && !r.war.is_empty();
        let instead = r.battle(TARGET_FPS).filter(|_| war).map_or(String::new(), |battle| tf("{units} units at {fps} frames a second", &[("units", &battle_words(Some(battle))), ("fps", &format!("{TARGET_FPS:.0}"))]));
        lines.push(Line { name: name.to_string(), under: under.to_string(), stats: (!war).then_some(part.stats), instead, small: false, last: false });
        if war {
            lines.extend(r.war.iter().map(|size| Line { name: format!("{} {}", grouped(u64::from(size.units)), t("UNITS")), under: String::new(), stats: Some(size.stats), instead: String::new(), small: true, last: false }));
        }
    }
    let all = if r.first() { t("ALL THREE") } else { t("ALL SCENES") };
    let without = if r.war.is_empty() { "" } else { t("Without the war that grows") };
    lines.push(Line { name: all.to_string(), under: without.to_string(), stats: Some(r.overall()), instead: String::new(), small: false, last: true });

    let weight = screen::weight(ui.ctx());
    let width = ui.available_width();
    let columns: Vec<&Column> = COLUMNS.iter().filter(|column| width >= column.from).collect();
    let figures = columns.iter().map(|column| column.wide).sum::<f32>();
    let named = (width - figures).min(by(weight, 146.0, 178.0)).max(60.0);
    let lights = (width - figures - named - 24.0).min(260.0);
    let heads = 20.0;
    let high = |line: &Line| if line.small { 24.0 } else { by(weight, 34.0, 38.0) };
    let tall = heads + lines.iter().map(high).sum::<f32>();
    let (rect, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
    let painter = ui.painter().clone();
    // The figures stand against the right, under their heads.
    let first = rect.max.x - figures;
    let mut right = first;
    let places: Vec<(&Column, f32)> = columns.into_iter().map(|column| { right += column.wide; (column, right) }).collect();
    for (column, right) in &places {
        let words = widgets::fitted_galley(ui, |size| caption(column.head).font(strong(size)), 11.0, column.wide - 8.0, 0.66);
        painter.galley(pos2(right - words.size().x, rect.min.y + 1.0), words, STEEL);
    }
    let words = widgets::fitted_galley(ui, |size| caption(if r.first() { n("BATTLE") } else { n("SCENE") }).font(strong(size)), 11.0, named, 0.7);
    painter.galley(pos2(rect.min.x, rect.min.y + 1.0), words, STEEL);
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(rect);
    let mut y = rect.min.y + heads;
    for (k, line) in lines.iter().enumerate() {
        let row = Rect::from_min_size(pos2(rect.min.x, y), vec2(width, high(line)));
        y = row.max.y;
        if !line.small {
            painter.add(metal::seam(row.x_range(), row.min.y));
        }
        if line.last {
            painter.add(screen::wash(row, 0.45));
        }
        let middle = row.center().y;
        let inset = if line.small { 14.0 } else { 0.0 };
        let name = widgets::fitted_galley(ui, |size| RichText::new(&line.name).font(strong(size)).color(Color32::PLACEHOLDER), if line.small { 12.0 } else { 13.5 }, named - inset, 0.72);
        let under = (!line.under.is_empty()).then(|| widgets::fitted_galley(ui, |size| RichText::new(&line.under).font(body(size)).color(Color32::PLACEHOLDER), 11.5, named, 0.75));
        let top = middle - (name.size().y + under.as_ref().map_or(0.0, |under| under.size().y - 2.0)) / 2.0;
        painter.galley_with_override_text_color(pos2(rect.min.x + inset, top), name.clone(), if line.small { CREAM } else { TEXT_BRIGHT });
        if let Some(under) = under {
            painter.galley_with_override_text_color(pos2(rect.min.x, top + name.size().y - 2.0), under, STEEL_DIM);
        }
        let response = ui.interact(row, ui.id().with(("a scene", k)), Sense::hover());
        let Some(s) = line.stats else {
            let words = widgets::fitted_galley(ui, |size| RichText::new(&line.instead).font(strong(size)).color(Color32::PLACEHOLDER), 13.5, rect.max.x - rect.min.x - named, 0.7);
            painter.galley_with_override_text_color(pos2(rect.min.x + named, middle - words.size().y / 2.0), words, CREAM_BRIGHT);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}, {}: {}", line.name, line.under, line.instead)));
            continue;
        };
        let slow = s.low1 < TARGET_FPS * 0.9;
        if lights >= 60.0 {
            let bar = Rect::from_min_size(pos2(rect.min.x + named, middle - 4.0), vec2(lights, 8.0));
            works.lights(bar, paced(s.fps), if slow { Lamp::Amber } else { Lamp::Green }, 0.0);
        }
        // (The brightest of the three is what the others waited for.)
        let pace = s.pace();
        let work = |of: Pace, colour: Color32| if pace == Some(of) { colour } else { colour.lerp_to_gamma(STEEL_DIM, 0.55) };
        for (column, right) in &places {
            let (text, colour) = match column.of {
                Of::Fps => (format!("{:.0}", s.fps), FPS),
                Of::Low => (format!("{:.0}", s.low1), if s.low1 < LEAST_FPS * 0.9 { RED } else if slow { WARN } else { TEXT_BRIGHT }),
                Of::Lowest => (format!("{:.0}", s.low01), TEXT),
                Of::Stutters => (s.hitches.to_string(), if s.hitches > 0 { WARN } else { STEEL }),
                Of::Processor => (ms(format!("{:.1}", s.cpu_ms)), work(Pace::Processor, CPU)),
                Of::Card if r.gpu_timed => (ms(format!("{:.1}", s.gpu_ms)), work(Pace::GraphicsCard, GPU)),
                Of::Card => ("—".to_string(), STEEL_DIM),
                Of::Simulation => (ms(format!("{:.2}", s.tick_ms)), work(Pace::Simulation, RAM)),
                Of::Units => (grouped(u64::from(s.units)), TEXT),
            };
            let words = widgets::fitted_galley(ui, |size| RichText::new(&text).font(strong(size)).color(Color32::PLACEHOLDER), if line.small { 13.0 } else { 14.0 }, column.wide - 8.0, 0.7);
            painter.galley_with_override_text_color(pos2(right - words.size().x, middle - words.size().y / 2.0), words, colour);
        }
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}: {}", line.name, tf("{fps} FPS · 1% low {low}", &[("fps", &format!("{:.0}", s.fps)), ("low", &format!("{:.0}", s.low1))]))));
        response.hover_tip_ui(|ui| {
            ui.label(RichText::new(&line.name).font(strong(13.0)).color(TEXT_BRIGHT));
            score::stats_told(ui, &s);
        });
    }
    painter.add(works.done());
    ui.add_space(space::S);
    prose(ui, t("The lows are the slowest 1% and 0.1% of the frames; stutters are frames of 50 ms or more that took three times the usual or longer. Of the processor's, the graphics card's and the simulation's times the bright one sets the pace."), STEEL_DIM);
}

// ---- The frames ------------------------------------------------------------------------------

/// The scenes' frames by their time: how many came at each rate, a column of lights for each.
fn frame_times(ui: &mut Ui, r: &Report) {
    widgets::card_title(ui, "FRAME TIMES");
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
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 142.0), Sense::hover());
    let painter = ui.painter().clone();
    let area = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 18.0), pos2(rect.max.x, rect.max.y - 20.0));
    let each = area.width() / labels.len() as f32;
    let most = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(rect);
    let mut said = Vec::new();
    for (i, (count, label)) in counts.iter().zip(&labels).enumerate() {
        let middle = area.min.x + (i as f32 + 0.5) * each;
        let column = Rect::from_center_size(pos2(middle, area.center().y), vec2((each - 8.0).clamp(6.0, 46.0), area.height()));
        // Colour by how smooth: from green (60 and more) to red (under 30).
        let lamp = match i {
            0..=2 => Lamp::Green,
            3 | 4 => Lamp::Amber,
            _ => Lamp::Red,
        };
        // (However few of them: a light to be seen.)
        let share = if *count > 0 { (*count as f32 / most).max(0.05) } else { 0.0 };
        works.fill(column.expand2(vec2(1.5, 1.5)), SLOT);
        works.lights(column, share, lamp, 0.0);
        let percent = *count as f32 / total as f32 * 100.0;
        let told = if *count > 0 && percent < 0.5 { "<1%".to_string() } else { format!("{percent:.0}%") };
        painter.text(pos2(middle, area.min.y - 4.0), Align2::CENTER_BOTTOM, &told, strong(11.5), if *count > 0 { TEXT_BRIGHT } else { STEEL_DIM });
        let words = widgets::fitted_galley(ui, |size| RichText::new(label).font(body(size)).color(Color32::PLACEHOLDER), 11.0, each - 3.0, 0.7);
        painter.galley_with_override_text_color(pos2(middle - words.size().x / 2.0, area.max.y + 5.0), words, STEEL);
        said.push(format!("{label}: {told}"));
    }
    painter.add(works.done());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, said.join(", ")));
}

/// How long the slow ones among its frames took, and how often it stuttered.
fn slow_frames(ui: &mut Ui, r: &Report) {
    widgets::card_title(ui, "SLOW FRAMES");
    let o = r.overall();
    let time = |time: f32| ms(format!("{time:.1}"));
    figures(ui, &[
        Figure::new(n("MIDDLE FRAME"), time(o.frame_p50), String::new(), TEXT_BRIGHT),
        Figure::new(n("1 IN 10 LONGER THAN"), time(o.frame_p90), String::new(), TEXT_BRIGHT),
        Figure::new(n("1 IN 100 LONGER THAN"), time(o.frame_p99), String::new(), TEXT_BRIGHT),
        Figure::new(n("STUTTERS"), o.hitches.to_string(), String::new(), if o.hitches > 0 { WARN } else { GREEN }),
    ]);
    prose(ui, t("All the scenes together; the war that grows by itself: every size of it has its own line."), STEEL_DIM);
}
