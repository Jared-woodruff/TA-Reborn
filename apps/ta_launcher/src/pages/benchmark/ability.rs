//! WHAT IT CAN DO: how large a battle this computer keeps up with, what every graphics level comes to in the usual
//! sizes of a picture, and the settings that suit it, to be had with a press.

use egui::{Align, Color32, CornerRadius, Layout, Mesh, Rect, RichText, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::Preset;
use ta_config::benchmark::{LEAST_FPS, LEVELS, Note, Recommendation, Report, TARGET_FPS, WAR};
use ta_ui::benchmark::{SLOT, battle_share, battle_words, level_name, paced};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::steel::{Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::sheet::Sheet;
use super::{Doublings, FPS, Figure, Offer, disturbed_words, figures, held_words, offer_button, prose, recommended_rows};
use crate::library::screen::{self, by};
use crate::pages::score;
use crate::theme::*;
use crate::widgets;

/// The tab, whose settings are the player's (`yours`: their graphics level; `limit`: their unit limit). Whether what is
/// to be done with the settings recommended was asked for.
pub(super) fn show(ui: &mut Ui, report: &Report, offer: Option<&Offer>, yours: Preset, limit: u32) -> bool {
    let mut pressed = false;
    let mut sheet = Sheet::on(ui);
    sheet.row(ui, &[1.0, 1.0], 330.0, |ui, k| if k == 0 { battles(ui, report) } else { levels(ui, report, offer.map(|offer| &offer.rec), yours) });
    if let Some(offer) = offer {
        sheet.row(ui, &[1.0, 1.0], 330.0, |ui, k| if k == 0 { pressed |= recommended(ui, offer, limit) } else { pace(ui, report, &offer.rec) });
    }
    sheet.done(ui);
    pressed
}

// ---- The battles -----------------------------------------------------------------------------

/// How large a battle stays smooth, and how large a one can be played: the frame rate at each size of the war that
/// grows, over the lights of those sizes. Both scales go by doublings.
fn battles(ui: &mut Ui, r: &Report) {
    widgets::card_title(ui, "BATTLE SIZE");
    let sizes: Vec<_> = r.war.iter().filter(|size| size.stats.frames > 0 && size.stats.fps > 0.0).collect();
    let (Some(smooth), Some(played), Some(last)) = (r.battle(TARGET_FPS), r.battle(LEAST_FPS), sizes.last()) else {
        prose(ui, t("Run the benchmark again to see how large a battle this computer keeps smooth: a war that doubles its armies until twenty thousand units fight is part of it now."), STEEL);
        return;
    };
    let note = |fps: f32| tf("units at {fps} frames a second", &[("fps", &format!("{fps:.0}"))]);
    figures(ui, &[
        Figure::new(n("SMOOTH BATTLES"), battle_words(Some(smooth)), note(TARGET_FPS), GREEN),
        Figure::new(n("LARGEST BATTLES"), battle_words(Some(played)), note(LEAST_FPS), WARN),
    ]);
    ui.add_space(space::S);

    let weight = screen::weight(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), by(weight, 176.0, 212.0).round()), Sense::hover());
    let said = sizes.iter().map(|size| format!("{} {}: {}", grouped(u64::from(size.units)), t("UNITS"), tf("{fps} FPS · 1% low {low}", &[("fps", &format!("{:.0}", size.stats.fps)), ("low", &format!("{:.0}", size.stats.low1))]))).collect::<Vec<_>>().join("; ");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &said));
    let painter = ui.painter_at(rect.expand(2.0));
    const LIGHTS: f32 = 9.0;
    let area = Rect::from_min_max(pos2(rect.min.x + 30.0, rect.min.y + 6.0), pos2(rect.max.x - 2.0, rect.max.y - 18.0 - LIGHTS - 7.0));
    painter.add(metal::well(area, SLOT));
    // Across it the sizes, from half the least; up it the frames a second, from ten or so on, as far as they went.
    let most = sizes.iter().map(|size| size.stats.fps).fold(2.0 * TARGET_FPS, f32::max);
    let (wide, high) = (Doublings { low: WAR[0] as f32 / 2.0, high: WAR[WAR.len() - 1] as f32 }, Doublings { low: 10.0, high: most * 1.2 });
    let across = |units: f32| area.min.x + wide.share(units) * (area.width() - 14.0);
    let up = |fps: f32| area.max.y - high.share(fps) * area.height();
    // What is smooth stands in green; what is beyond this computer, hatched.
    let end = across(last.units as f32);
    let inside = painter.with_clip_rect(area.intersect(painter.clip_rect()));
    let green = across(battle_share_units(smooth));
    inside.add(metal::hgrad(area.with_max_x(green), LIVE_DEEP.gamma_multiply(0.28), LIVE_DEEP.gamma_multiply(0.85)));
    if last.units < WAR[WAR.len() - 1] {
        let beyond = area.with_min_x((end + across(last.units as f32 * 2.0)) / 2.0);
        let mut x = beyond.min.x - beyond.height();
        let hatched = painter.with_clip_rect(beyond.intersect(painter.clip_rect()));
        while x < beyond.max.x {
            hatched.line_segment([pos2(x, beyond.max.y), pos2(x + beyond.height(), beyond.min.y)], Stroke::new(1.0, Color32::from_white_alpha(14)));
            x += 9.0;
        }
        let words = widgets::wrapped_galley(ui, RichText::new(t("Too much for this computer")).font(body(12.0)).color(STEEL), (beyond.width() - 12.0).max(40.0));
        hatched.galley(beyond.center() - words.size() / 2.0, words, STEEL);
    }
    // Its lines: each doubling, those of the 60 and the 30 brighter.
    for fps in high.lines(TARGET_FPS, area.height(), 14.0) {
        let y = up(fps);
        let aim = [(TARGET_FPS, GREEN), (LEAST_FPS, WARN)].into_iter().find(|(aim, _)| (aim - fps).abs() < 0.1).map(|(_, colour)| colour);
        match aim {
            Some(colour) => { painter.extend(Shape::dashed_line(&[pos2(area.min.x, y), pos2(area.max.x, y)], Stroke::new(1.0, colour.gamma_multiply(0.7)), 6.0, 4.0)); }
            None => { painter.hline(area.x_range(), y, Stroke::new(1.0, Color32::from_white_alpha(10))); }
        }
        painter.text(pos2(area.min.x - 6.0, y.clamp(area.min.y + 5.0, area.max.y - 5.0)), egui::Align2::RIGHT_CENTER, format!("{fps:.0}"), body(11.0), aim.unwrap_or(STEEL_DIM));
    }
    // Nine frames in ten were between the line and the foot of its band: where that comes down to the 60, battles are
    // smooth no longer.
    let mut band = Mesh::default();
    for size in &sizes {
        let (x, k) = (across(size.units as f32), band.vertices.len() as u32);
        let most_of_them = if size.stats.frame_p90 > 0.0 { 1000.0 / size.stats.frame_p90 } else { size.stats.low1 };
        band.colored_vertex(pos2(x, up(size.stats.fps)), FPS.gamma_multiply(0.42));
        band.colored_vertex(pos2(x, up(most_of_them.min(size.stats.fps))), FPS.gamma_multiply(0.16));
        if k >= 2 {
            band.add_triangle(k - 2, k - 1, k);
            band.add_triangle(k - 1, k, k + 1);
        }
    }
    inside.add(Shape::mesh(band));
    let line: Vec<_> = sizes.iter().map(|size| pos2(across(size.units as f32), up(size.stats.fps))).collect();
    if line.len() > 1 {
        inside.add(Shape::line(line.clone(), Stroke::new(1.8, FPS)));
    }
    for at in &line {
        painter.rect_filled(Rect::from_center_size(*at, vec2(6.0, 6.0)), CornerRadius::ZERO, CREAM_BRIGHT);
    }
    for (at, colour) in [(green, GREEN), (across(battle_share_units(played)), WARN)] {
        inside.vline(at, area.y_range(), Stroke::new(1.0, colour.gamma_multiply(0.8)));
    }
    // The sizes in lights along its foot, and in figures.
    let bar = Rect::from_min_size(pos2(area.min.x, area.max.y + 5.0), vec2(area.width() - 14.0, LIGHTS));
    let (smooth, played) = (battle_share(Some(smooth)), battle_share(Some(played)));
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(bar.expand(4.0)).fill(bar.expand2(vec2(1.5, 1.5)), SLOT);
    works.lights_by(bar, |k, count| {
        let on = |share: f32| (share * count as f32 - k as f32).clamp(0.0, 1.0);
        if on(smooth) > 0.0 { (Lamp::Green, on(smooth), 0.0) } else { (Lamp::Amber, on(played), 0.0) }
    });
    painter.add(works.done());
    let mut free = f32::NEG_INFINITY;
    for units in WAR {
        let words = widgets::galley(ui, RichText::new(grouped(u64::from(units))).font(body(11.0)).color(STEEL_DIM));
        let x = (across(units as f32) - words.size().x / 2.0).min(rect.max.x - words.size().x);
        if x >= free {
            free = x + words.size().x + 8.0;
            painter.galley(pos2(x, rect.max.y - words.size().y), words, STEEL_DIM);
        }
    }
    // The size under the pointer.
    if let Some(at) = response.hover_pos()
        && let Some(size) = sizes.iter().min_by(|a, b| (across(a.units as f32) - at.x).abs().total_cmp(&(across(b.units as f32) - at.x).abs()))
    {
        let (x, s) = (across(size.units as f32), size.stats);
        painter.vline(x, area.y_range(), Stroke::new(1.0, TEXT_BRIGHT.gamma_multiply(0.5)));
        response.hover_tip_ui(|ui| {
            ui.label(RichText::new(format!("{} {}", grouped(u64::from(size.units)), t("UNITS"))).font(strong(13.0)).color(TEXT_BRIGHT));
            score::stats_told(ui, &s);
        });
    }
}

/// How many units a battle's size stands for on its scale: one smaller than any that was tried, fewer than the least.
fn battle_share_units(battle: ta_config::benchmark::Battle) -> f32 {
    match battle {
        ta_config::benchmark::Battle::Under(units) => units as f32 / 2f32.sqrt(),
        battle => battle.units() as f32,
    }
}

// ---- The graphics levels ---------------------------------------------------------------------

/// What a rate comes to, the slowest frames' (`held`): green where it holds the 60, amber where it can be played.
fn light(held: f32) -> Lamp {
    if held >= TARGET_FPS * 0.9 { Lamp::Green } else if held >= LEAST_FPS * 0.9 { Lamp::Amber } else { Lamp::Red }
}

/// Every graphics level in the usual sizes of a picture and the one of the run: there as it was measured, in the others
/// as that and the graphics card's time have it.
fn levels(ui: &mut Ui, r: &Report, rec: Option<&Recommendation>, yours: Preset) {
    widgets::card_title(ui, "GRAPHICS LEVELS");
    if r.levels.is_empty() {
        prose(ui, t("The settings test did not run."), STEEL);
        return;
    }
    let own = (r.width, r.height);
    let mut sizes = vec![(1920, 1080), (2560, 1440), (3840, 2160)];
    if !sizes.contains(&own) {
        sizes.push(own);
    }
    sizes.sort_by_key(|(width, height)| u64::from(*width) * u64::from(*height));
    sizes.retain(|&(width, height)| (width, height) == own || LEVELS.iter().any(|&level| r.expected(level, width, height).is_some()));
    // The levels' names, and what is to be said of them; the sizes have the rest, those furthest from the run's own left
    // out where there is no room for them all.
    let weight = screen::weight(ui.ctx());
    let width = ui.available_width();
    let tag = |level: Preset| if rec.is_some_and(|rec| rec.level == level) { Some((t("RECOMMENDED"), GREEN)) } else if level == yours { Some((t("YOUR LEVEL"), STEEL)) } else { None };
    let widest = (width * 0.30).min(132.0);
    let names: Vec<_> = LEVELS.iter().map(|&level| {
        let name = widgets::fitted_galley(ui, |size| RichText::new(t(level.label())).font(strong(size)).color(Color32::PLACEHOLDER), 14.5, widest, 0.7);
        (level, name, tag(level).map(|(words, colour)| (widgets::fitted_galley(ui, |size| RichText::new(words).font(strong(size)).color(Color32::PLACEHOLDER), 10.5, widest, 0.72), colour)))
    }).collect();
    let left = names.iter().map(|(_, name, tag)| name.size().x.max(tag.as_ref().map_or(0.0, |(words, _)| words.size().x))).fold(0.0, f32::max) + by(weight, 14.0, 22.0);
    const LEAST: f32 = 74.0;
    while sizes.len() > 1 && (width - left) / (sizes.len() as f32) < LEAST {
        let own = sizes.iter().position(|size| *size == own).unwrap_or(0);
        if own + 1 == sizes.len() { sizes.remove(0); } else { sizes.pop(); }
    }
    let each = (width - left) / sizes.len() as f32;
    let (high, top) = (by(weight, 40.0, 50.0).round(), 36.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, top + high * names.len() as f32), Sense::hover());
    let painter = ui.painter().clone();
    let gap = by(weight, 12.0, 20.0);
    let column = |k: usize| rect.min.x + left + k as f32 * each;
    // The run's own size stands in the light.
    if let Some(k) = sizes.iter().position(|size| *size == own).filter(|_| sizes.len() > 1) {
        let lit = Rect::from_min_max(pos2(column(k) - gap / 2.0, rect.min.y), pos2(column(k) + each - gap / 2.0, rect.max.y));
        painter.add(metal::vgrad(lit, WARM_LIGHT.gamma_multiply(0.16), WARM_LIGHT.gamma_multiply(0.05)));
    }
    for (k, &(across, down)) in sizes.iter().enumerate() {
        let name = widgets::fitted_galley(ui, |size| RichText::new(format!("{across} × {down}")).font(strong(size)).color(Color32::PLACEHOLDER), 12.0, each - gap, 0.7);
        metal::outlined(&painter, pos2(column(k), rect.min.y + 2.0), name, if (across, down) == own { TEXT_BRIGHT } else { STEEL });
        let (words, colour) = if (across, down) == own { (t("MEASURED"), CREAM) } else { (t("WORKED OUT"), STEEL_DIM) };
        let words = widgets::fitted_galley(ui, |size| RichText::new(words).font(strong(size)).color(Color32::PLACEHOLDER), 10.0, each - gap, 0.72);
        metal::outlined(&painter, pos2(column(k), rect.min.y + 17.0), words, colour);
    }
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(rect);
    for (row, (level, name, tag)) in names.into_iter().enumerate() {
        let line = Rect::from_min_size(pos2(rect.min.x, rect.min.y + top + row as f32 * high), vec2(width, high));
        painter.add(metal::seam(line.x_range(), line.min.y));
        let told = name.size().y + tag.as_ref().map_or(0.0, |(words, _)| words.size().y);
        let y = line.center().y - told / 2.0;
        let picked = rec.is_some_and(|rec| rec.level == level);
        metal::outlined(&painter, pos2(line.min.x, y), name.clone(), if picked { GREEN } else { TEXT_BRIGHT });
        if let Some((words, colour)) = tag {
            metal::outlined(&painter, pos2(line.min.x, y + name.size().y), words, colour);
        }
        for (k, &(across, down)) in sizes.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(column(k), line.min.y), vec2(each - gap, high));
            let Some(expected) = r.expected(level, across, down) else {
                painter.text(pos2(cell.min.x, cell.center().y), egui::Align2::LEFT_CENTER, "–", body(14.0), STEEL_DIM);
                continue;
            };
            let bar = Rect::from_min_size(pos2(cell.min.x, cell.max.y - by(weight, 13.0, 16.0)), vec2(cell.width(), by(weight, 6.0, 7.0)));
            let held = expected.low.min(expected.fps);
            let on = if expected.measured { 1.0 } else { 0.62 };
            let (share, lamp) = (paced(expected.fps), light(held));
            works.lights_by(bar, |k, count| (lamp, (share * count as f32 - k as f32).clamp(0.0, 1.0) * on, 0.0));
            let figure = widgets::galley(ui, RichText::new(if expected.measured { format!("{:.0}", expected.fps) } else { format!("~{:.0}", expected.fps) }).font(strong(by(weight, 16.0, 19.0))).color(Color32::PLACEHOLDER));
            let foot = bar.min.y - 5.0;
            metal::outlined(&painter, screen::standing_on(&figure, cell.min.x, foot), figure.clone(), if expected.measured { TEXT_BRIGHT } else { TEXT });
            let low = widgets::galley(ui, RichText::new(tf("1% low {low}", &[("low", &format!("{:.0}", expected.low))])).font(body(11.0)).color(Color32::PLACEHOLDER));
            if figure.size().x + 7.0 + low.size().x <= cell.width() {
                metal::outlined(&painter, screen::standing_on(&low, cell.max.x - low.size().x, foot), low, STEEL);
            }
            let response = ui.interact(cell, ui.id().with(("a level", row, k)), Sense::hover());
            let rate = tf("{fps} FPS · 1% low {low}", &[("fps", &format!("{:.0}", expected.fps)), ("low", &format!("{:.0}", expected.low))]);
            let place = tf("{level} at {width} × {height}", &[("level", &level_name(level)), ("width", &across), ("height", &down)]);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{place}: {rate}")));
            response.hover_tip_ui(|ui| {
                ui.label(RichText::new(&place).font(strong(13.0)).color(TEXT_BRIGHT));
                ui.label(RichText::new(&rate).color(FPS));
                let how = if expected.measured { t("Measured in the settings test").to_string() } else { tf("Worked out from the test at {width} × {height}", &[("width", &r.width), ("height", &r.height)]) };
                ui.label(RichText::new(how).color(STEEL));
            });
        }
    }
    painter.add(works.done());
    ui.add_space(space::S);
    let samples = if r.tested_msaa <= 1 { t("no antialiasing").to_string() } else { tf("{n}× antialiasing", &[("n", &r.tested_msaa)]) };
    prose(ui, &tf("The same seconds of the storm on Highland Rift at each level, with {samples}. Green holds 60 frames a second in its slowest frames, amber 30.", &[("samples", &samples)]), STEEL_DIM);
}

/// The light behind what was measured itself.
const WARM_LIGHT: Color32 = Color32::from_rgb(176, 168, 120);

// ---- The settings ----------------------------------------------------------------------------

/// The settings the run recommends against the player's: what APPLY changes, or changed, with the button for it; for a
/// run of another graphics card or version what it recommends, and why that is not to be had. Whether its button was
/// pressed.
fn recommended(ui: &mut Ui, offer: &Offer, limit: u32) -> bool {
    let rec = &offer.rec;
    widgets::card_title(ui, "RECOMMENDED SETTINGS");
    let mut pressed = false;
    let mut button = offer_button(ui.ctx(), offer);
    let taken = button.as_ref().map_or(0.0, |(button, _)| button.width_in(ui) + 14.0);
    let beside = ui.available_width() - taken >= 180.0;
    // The level and what applies it; under them how that did in the test.
    ui.horizontal(|ui| {
        let words = if beside { ui.available_width() - taken } else { ui.available_width() };
        let level = widgets::fitted_galley(ui, |size| RichText::new(t(rec.level.label())).font(display(size)), 30.0, words, 0.6);
        metal::embossed_galley(ui, level, TEXT_BRIGHT);
        if beside && let Some((button, tip)) = button.take() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| pressed = ui.add(button).hover_tip(t(tip)).clicked());
        }
    });
    prose(ui, &held_words(rec), TEXT);
    if let Some((button, tip)) = button {
        pressed = ui.add(button).hover_tip(t(tip)).clicked();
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
        (None, true, None) => {
            recommended_rows(ui, rec, limit);
            prose(ui, t("Your settings are these already."), GREEN);
        }
    }
    pressed
}

/// What the run found of the computer's pace, a line each with its lamp.
fn pace(ui: &mut Ui, report: &Report, rec: &Recommendation) {
    widgets::card_title(ui, "WHAT SETS THE PACE");
    let keeps_up = tf("The processor keeps up with two players of {n} units each.", &[("n", &grouped(u64::from(rec.unit_limit)))]);
    let notes = rec.notes.iter().map(|note| {
        let words = match note {
            Note::GpuBound => n("The graphics card sets the pace: a lower level gains the most frames."),
            Note::CpuBound => n("The processor sets the pace in the largest battles: a lower unit limit keeps them smooth."),
            Note::Balanced => n("The graphics card and the processor keep pace with each other."),
            Note::BelowTarget => n("Even Low falls short of 60 frames a second here: the picture is drawn at a lower resolution."),
            Note::Memory => n("Memory is short: close other programs while you play."),
            Note::Vsync => n("The game runs faster than the screen refreshes: vertical sync keeps the picture steady at no cost."),
            Note::Untimed => n("This graphics card does not time its own work: its score is read from the frames' times."),
            Note::LeftOut => n("Units of an expansion not installed were left out of the battles: the scores do not compare with other computers'."),
        };
        (t(words).to_string(), if matches!(note, Note::BelowTarget | Note::Memory | Note::LeftOut) { WARN } else { GREEN })
    });
    let disturbed = report.disturbed().map(|others| (format!("{}\n{}", t("Other programs were busy during this run"), disturbed_words(report, others)), WARN));
    for (words, colour) in disturbed.into_iter().chain(notes).chain(std::iter::once((keeps_up, GREEN))) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            let (dot, _) = ui.allocate_exact_size(vec2(6.0, 18.0), Sense::hover());
            let lamp = Rect::from_center_size(dot.center(), vec2(5.0, 11.0));
            let mut works = Works::new(ui.ctx(), 1.0);
            works.of(lamp.expand(4.0)).one_lamp(lamp, 1.0, Lamp::of(colour));
            ui.painter().add(works.done());
            prose(ui, &words, TEXT);
        });
    }
}
