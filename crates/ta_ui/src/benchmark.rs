//! The benchmark's scenes as the game's captions and the launcher's report name them: the world
//! (a name: not translated), the moment, and three things each shows off. The classes of computers,
//! the road through them and the scales a score is shown on, the game's and the launcher's alike. The
//! settings a run recommends, as the launcher's report and the settings' OPTIMISE FOR THIS PC show
//! them: each setting APPLY changes, before and after.

use egui::{Color32, Painter, Rect, RichText, Shape, Stroke, Ui, Vec2, pos2, vec2};
use ta_config::benchmark::{Battle, Recommendation, Stats, Tier, paces};
use ta_config::{Graphics, Preset, Quality, Reflections};

use crate::i18n::{grouped, n, t, tf};
use crate::steel::{self, Lamp, Works};
use crate::theme::*;
use crate::tooltip::TooltipExt as _;
use crate::widgets::{self, ActionButton, caption};

pub struct SceneInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub features: [&'static str; 3],
}

/// The scenes, in the order a full run plays them (`ta_config::benchmark::FULL_PARTS`, the tests
/// aside).
pub const SCENES: [SceneInfo; 8] = [
    SceneInfo { id: "sapphire", title: "SAPPHIRE REACH", subtitle: n("Dawn on the sea"), features: [n("Water reflections"), n("Battle fleets"), n("Air war")] },
    SceneInfo { id: "cockpit", title: "GREENMANTLE", subtitle: n("Riding in a Stumpy"), features: [n("Cockpit view"), n("3D forest"), n("River crossing")] },
    SceneInfo { id: "highland", title: "HIGHLAND RIFT", subtitle: n("A thunderstorm"), features: [n("Rain and lightning"), n("Burning woods"), n("Tower assault")] },
    SceneInfo { id: "space", title: "LAGRANGE STATION", subtitle: n("In the void"), features: [n("Space world"), n("Gantries"), n("Dogfights")] },
    SceneInfo { id: "build", title: "REDSTONE MESAS", subtitle: n("A base rising"), features: [n("Nano-lathes"), n("Desert sunset"), n("Construction")] },
    SceneInfo { id: "war", title: "REACTOR GRID", subtitle: n("A war that grows"), features: [n("Up to 20,000 units"), n("Metal world"), n("Strategic zoom")] },
    SceneInfo { id: "cinder", title: "CINDER BASIN", subtitle: n("Nightfall"), features: [n("Lava world"), n("Mass battle"), n("Nuclear strike")] },
    SceneInfo { id: "winter", title: "MIDNIGHT SQUARE", subtitle: n("Midnight"), features: [n("Fireworks"), n("Snowfall"), n("Night lights")] },
];

/// The first benchmark's storm, and the second's twenty thousand units at once, in the places of the
/// scenes there are of those now.
const FIRST_STORM: SceneInfo = SceneInfo { id: "highland", title: "HIGHLAND RIFT", subtitle: n("Rain on the river"), features: [n("Rain and lightning"), n("Burning woods"), n("Tower assault")] };
const SECOND_SWARM: SceneInfo = SceneInfo { id: "swarm", title: "REACTOR GRID", subtitle: n("Twenty thousand"), features: [n("20,000 units"), n("Metal world"), n("Strategic zoom")] };

/// The scene in the place `k` of [`SCENES`] as the benchmark of a report had it (`content`: the
/// report's, `ta_config::benchmark::CONTENT`).
pub fn scene_at(k: usize, content: u32) -> &'static SceneInfo {
    match (SCENES[k].id, content) {
        ("highland", 0 | 1) => &FIRST_STORM,
        ("war", 0..=2) => &SECOND_SWARM,
        _ => &SCENES[k],
    }
}

/// A scene by its id, as the benchmark of a report had it.
pub fn scene(id: &str, content: u32) -> Option<&'static SceneInfo> {
    (0..SCENES.len()).map(|k| scene_at(k, content)).find(|s| s.id == id)
}

/// What the effects test turns off, by name (to be translated).
pub fn effect_label(effect: ta_config::benchmark::Effect) -> &'static str {
    use ta_config::benchmark::Effect;
    match effect {
        Effect::High => n("High"),
        Effect::RayTracing => n("Ray tracing"),
        Effect::Reflections => n("Water reflections"),
        Effect::Shadows => n("Soft shadows"),
        Effect::AmbientOcclusion => n("Ambient occlusion"),
        Effect::Trees => n("3D trees and rocks"),
        Effect::HdSurfaces => n("HD surfaces"),
        Effect::Weather => n("Weather"),
        Effect::HeatHaze => n("Heat haze"),
        Effect::RenderScale => n("Full resolution"),
    }
}

/// A part's name as shown: a scene's world, or a test's name (translated).
pub fn part_title(id: &str) -> &'static str {
    match id {
        "settings" => crate::i18n::t("SETTINGS TEST"),
        "effects" => crate::i18n::t("EFFECTS TEST"),
        "steady" => crate::i18n::t("STRESS TEST"),
        id => SCENES.iter().chain([&SECOND_SWARM]).find(|s| s.id == id).map_or("", |s| s.title),
    }
}

// ---- The classes, and a score's scales ------------------------------------------------------

/// The classes of computers, the least first: each with its medal (`mint::Piece::Class`).
pub const CLASSES: [Tier; 6] = [Tier::Peewee, Tier::Hammer, Tier::Bulldog, Tier::Goliath, Tier::Commander, Tier::Krogoth];

/// The parts of a score in light: the graphics card's, the processor's, the memory's.
pub const GPU: Color32 = SKY;
pub const CPU: Color32 = GREEN;
pub const RAM: Color32 = CREAM;

/// What lights that are out stand in.
pub const SLOT: Color32 = Color32::from_rgb(4, 7, 3);

/// A class's colour.
pub fn tier_color(tier: Tier) -> Color32 {
    match tier {
        Tier::Peewee => STEEL_DIM,
        Tier::Hammer => STEEL,
        Tier::Bulldog => GREEN,
        Tier::Goliath => SKY,
        Tier::Commander => CREAM,
        Tier::Krogoth => RED,
    }
}

/// The score a class starts at.
pub fn starts(class: usize) -> f32 {
    class.checked_sub(1).and_then(|before| CLASSES[before].next_at()).map_or(0.0, |at| at as f32)
}

/// The score it is left at; the last one leads on to three times the reference computer's.
fn ends(class: usize) -> f32 {
    CLASSES[class].next_at().map_or(30_000.0, |at| at as f32)
}

/// How far along the road `score` is: the classes passed, and the share of the next one's.
pub fn along(score: f32) -> f32 {
    let class = Tier::of(score.max(0.0) as u32) as usize;
    class as f32 + ((score - starts(class)) / (ends(class) - starts(class))).clamp(0.0, 0.9999)
}

/// The score that far along the road.
pub fn score_at(along: f32) -> f32 {
    let class = (along.max(0.0) as usize).min(CLASSES.len() - 1);
    starts(class) + (ends(class) - starts(class)) * (along - class as f32).clamp(0.0, 1.0)
}

/// How much of the medal of `class` is cast with a score `along` the road: the one of the class reached and
/// those before it all of it, the next as far as its class has come.
pub fn cast(class: usize, along: f32) -> f32 {
    if class == 0 { 1.0 } else { (along - (class - 1) as f32).clamp(0.0, 1.0) }
}

/// How far round an instrument `score` is, on a scale from 500 to 30,000 that doubles in equal steps.
pub fn dialled(score: f32) -> f32 {
    ((score.max(1.0) / 500.0).ln() / 60f32.ln()).clamp(0.0, 1.0)
}

/// How far along its lights a rate of `fps` frames a second is, a quarter of them for each doubling from 15 on: the 60
/// the game aims for at their middle, 240 at their end.
pub fn paced(fps: f32) -> f32 {
    ((fps.max(1.0) / 15.0).log2() / 4.0).clamp(0.0, 1.0)
}

/// How far along the scale of battles one of so many `units` is: a fifth of it for each size of the war that grows, the
/// twenty thousand at its end.
pub fn sized(units: f32) -> f32 {
    ((units.max(1.0) / 625.0).log2() / 5.0).clamp(0.0, 1.0)
}

/// The size of a battle in figures: about so many units, fewer than the least it was tried with, or more than the most.
pub fn battle_words(battle: Option<Battle>) -> String {
    match battle {
        Some(Battle::Under(units)) => tf("under {n}", &[("n", &grouped(u64::from(units)))]),
        Some(Battle::About(units)) => grouped(u64::from(units)),
        Some(Battle::Over(units)) => format!("{}+", grouped(u64::from(units))),
        None => "–".to_string(),
    }
}

/// How far along its lights a battle's size is; one that is smaller than any it was tried with, half as far as the least.
pub fn battle_share(battle: Option<Battle>) -> f32 {
    match battle {
        Some(Battle::Under(units)) => sized(units as f32) * 0.5,
        Some(battle) => sized(battle.units() as f32),
        None => 0.0,
    }
}

/// A row of lights in a slim frame, `share` of them on in this `colour`, and over it where the reference computer is.
pub fn gauge(painter: &Painter, rect: Rect, share: f32, colour: Color32) {
    let lamp = if colour == GREEN { Lamp::Green } else { Lamp::Own(colour) };
    marked_lights(painter, rect, dialled(10_000.0), false, |works, lights| { works.lights(lights, share, lamp, 0.0); });
}

/// The battles a computer keeps up with, in lights: green as far as they are `smooth` ([`battle_share`]), amber on to the
/// largest that can be `played`; under them, for the figure stands over that end of the scale, where the reference
/// computer's smooth ones end.
pub fn battle_gauge(painter: &Painter, rect: Rect, smooth: f32, played: f32) {
    marked_lights(painter, rect, sized(ta_config::benchmark::REFERENCE_BATTLE as f32), true, |works, lights| {
        works.lights_by(lights, |k, count| {
            let on = |share: f32| (share * count as f32 - k as f32).clamp(0.0, 1.0);
            if on(smooth) > 0.0 { (Lamp::Green, on(smooth), 0.0) } else { (Lamp::Amber, on(played), 0.0) }
        });
    });
}

/// A stress test is steady where the computer kept this share of its best pace all along.
pub const STEADY: f32 = 0.97;

/// A stress test's rounds across `area`: a column of lights each, no wider than `widest`, as high as its frames a second,
/// those over its slowest frames' dimmer; amber where the computer had lost some of its pace ([`paces`]). They come one
/// after the other, `come` of the way there (0 to 1).
pub fn round_lights(ui: &Ui, area: Rect, rounds: &[Stats], widest: f32, come: f32) {
    let most = rounds.iter().map(|round| round.fps).fold(0.0f32, f32::max);
    if most <= 0.0 {
        return;
    }
    let sharp = ui.ctx().pixels_per_point();
    let whole = |points: f32| (points * sharp).round() / sharp;
    let step = (area.width() / rounds.len() as f32).min(widest);
    let wide = whole((step - if widest > 30.0 { 3.0 } else { 2.0 }).max(1.0));
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(area.expand(4.0));
    for (k, (round, pace)) in rounds.iter().zip(paces(rounds)).enumerate() {
        let own = (come * 1.35 - 0.35 * k as f32 / rounds.len() as f32).clamp(0.0, 1.0) / most;
        let light = if pace < STEADY { Lamp::Amber } else { Lamp::Green };
        let column = Rect::from_min_size(pos2(whole(area.min.x + k as f32 * step), area.min.y), vec2(wide, area.height()));
        works.lights_by(column, |k, count| {
            let reached = |fps: f32| (fps * own * count as f32 - k as f32).clamp(0.0, 1.0);
            (light, reached(round.low1).max(0.38 * reached(round.fps)), 0.0)
        });
    }
    ui.painter().add(works.done());
}

/// Lights in a slim frame (`add`), and over them or `under` them, so far `along`, where the reference computer is.
fn marked_lights(painter: &Painter, rect: Rect, along: f32, under: bool, add: impl FnOnce(&mut Works, Rect)) {
    let mut works = Works::new(painter.ctx(), 0.62);
    works.of(rect).fill(rect.shrink(2.0), SLOT);
    let lights = rect.shrink(steel::SLIM_INSET - 0.5);
    add(&mut works, lights);
    works.slim(rect);
    painter.add(works.done());
    let (edge, out) = if under { (rect.max.y - 1.5, 5.5) } else { (rect.min.y + 1.5, -5.5) };
    let tip = pos2(egui::lerp(lights.x_range(), along), edge);
    for (off, colour) in [(Vec2::splat(1.0), Color32::from_black_alpha(200)), (Vec2::ZERO, CREAM_BRIGHT)] {
        painter.add(Shape::convex_polygon([vec2(0.0, 0.0), vec2(-3.6, out), vec2(3.6, out)].map(|corner| tip + corner + off).to_vec(), colour, Stroke::NONE));
    }
}

/// A processor's name as its maker gives it, less what says nothing (`(R)`, `(TM)`, `CPU`,
/// `Processor`, its count of cores and its clock): "AMD Ryzen 9 5950X 16-Core Processor" is an
/// "AMD Ryzen 9 5950X". (The whole name is in the computer's card.)
pub fn short_cpu(name: &str) -> String {
    let name = name.replace("(R)", "").replace("(r)", "").replace("(TM)", "").replace("(tm)", "");
    let name = name.split(" @ ").next().unwrap_or(&name).to_string();
    name.split_whitespace()
        .filter(|w| !w.eq_ignore_ascii_case("CPU") && !w.eq_ignore_ascii_case("Processor"))
        .filter(|w| !(w.to_ascii_lowercase().ends_with("-core") && w[..w.len() - 5].chars().all(|c| c.is_ascii_digit())))
        .collect::<Vec<_>>()
        .join(" ")
}

// ---- The settings a run recommends ---------------------------------------------------------

/// A setting APPLY changes: its name (marked for translation), and its value before and after,
/// in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub setting: &'static str,
    pub from: String,
    pub to: String,
}

/// A label's word as a sentence has it ("HIGH" is "High"; German's "MITTEL", "Mittel").
fn in_sentence(label: &str) -> String {
    t(label).chars().enumerate().map(|(i, c)| if i == 0 { c } else { c.to_lowercase().next().unwrap_or(c) }).collect()
}

/// A graphics level's name in a sentence ("High").
pub fn level_name(level: Preset) -> String {
    in_sentence(level.label())
}

/// The settings as APPLY would leave them: `rec` put into the graphics `g` and the unit limit
/// `limit`.
pub fn applied(rec: &Recommendation, g: &Graphics, limit: u32) -> (Graphics, u32) {
    let (mut g, mut limit) = (g.clone(), limit);
    rec.apply(&mut g, &mut limit);
    (g, limit)
}

/// Each setting a recommendation sets ([`Recommendation::apply`]) whose value differs between
/// `from` and `to` (the graphics, and the unit limit): the graphics level and every option it
/// sets, in the order the settings list them, then vertical sync and the unit limit.
pub fn changes(from: (&Graphics, u32), to: (&Graphics, u32)) -> Vec<Change> {
    let ((a, a_limit), (b, b_limit)) = (from, to);
    let on = |on: bool| t(if on { "On" } else { "Off" }).to_string();
    let quality = |q: Quality| in_sentence(match q { Quality::Low => "LOW", Quality::Medium => "MEDIUM", Quality::High => "HIGH", Quality::Ultra => "ULTRA" });
    let reflections = |r: Reflections| in_sentence(match r { Reflections::Off => "OFF", Reflections::Half => "HALF", Reflections::Full => "FULL" });
    let samples = |m: u32| if m <= 1 { t("Off").to_string() } else { format!("{m}×") };
    let scale = |s: f32| format!("{:.0}%", s * 100.0);
    let units = |limit: u32| tf("{n} a player", &[("n", &crate::i18n::grouped(limit as u64))]);
    [
        (n("GRAPHICS LEVEL"), level_name(a.preset), level_name(b.preset)),
        (n("ANTIALIASING"), samples(a.msaa), samples(b.msaa)),
        (n("RENDER SCALE"), scale(a.render_scale), scale(b.render_scale)),
        (n("SHADOWS"), quality(a.shadows), quality(b.shadows)),
        (n("EFFECTS"), quality(a.effects), quality(b.effects)),
        (n("WATER REFLECTIONS"), reflections(a.water_reflections), reflections(b.water_reflections)),
        (n("HD SURFACES"), on(a.hd_surfaces), on(b.hd_surfaces)),
        (n("3D TREES AND ROCKS"), on(a.trees_3d), on(b.trees_3d)),
        (n("BLOOM"), on(a.bloom), on(b.bloom)),
        (n("AMBIENT OCCLUSION"), on(a.ambient_occlusion), on(b.ambient_occlusion)),
        (n("CLOUD SHADOWS"), on(a.cloud_shadows), on(b.cloud_shadows)),
        (n("HEAT HAZE"), on(a.heat_haze), on(b.heat_haze)),
        (n("WEATHER"), on(a.weather), on(b.weather)),
        (n("VERTICAL SYNC"), on(a.vsync), on(b.vsync)),
        (n("UNIT LIMIT"), units(a_limit), units(b_limit)),
    ]
    .into_iter()
    .filter(|(_, from, to)| from != to)
    .map(|(setting, from, to)| Change { setting, from, to })
    .collect()
}

/// A heading over a list of changes ("WHAT APPLY CHANGES"): brighter than the settings' names
/// under it.
pub fn changes_heading(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(t(title)).font(strong(12.0)).color(TEXT));
}

/// The changes in rows: each setting's name, then its value before and after; in two columns
/// where there is room for them, the names in a column of their own where there is room, else
/// above their values.
pub fn changes_list(ui: &mut Ui, changes: &[Change]) {
    /// A row's height (points): its name and its values each stand in the middle of it. (The values
    /// stood in the middle of a button's height, a few points below their names.)
    const ROW: f32 = 18.0;
    let width = ui.available_width();
    let widest = changes.iter().map(|c| widgets::galley(ui, caption(c.setting)).size().x + 14.0).fold(0.0, f32::max);
    let rows = |ui: &mut Ui, changes: &[Change]| {
        let width = ui.available_width();
        let column = widest.min(width * 0.5);
        let beside = width >= 300.0;
        let lead = ((ROW - ui.fonts_mut(|f| f.row_height(&strong(11.5)))) / 2.0).max(0.0);
        (ui.spacing_mut().item_spacing.y, ui.spacing_mut().interact_size.y) = (5.0, ROW);
        for change in changes {
            let value = |ui: &mut Ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new(&change.from).font(body(13.0)).color(STEEL));
                    ui.label(RichText::new("→").font(body(13.0)).color(STEEL_DIM));
                    ui.label(RichText::new(&change.to).font(strong(13.5)).color(TEXT_BRIGHT));
                });
            };
            if beside {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(column, ROW), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(column);
                        ui.add_space(lead);
                        ui.add(egui::Label::new(caption(change.setting)).wrap());
                    });
                    ui.vertical(value);
                });
            } else {
                ui.label(caption(change.setting));
                value(ui);
            }
        }
    };
    // (Two columns, down the first and then the second, where each has room for a name and its
    // values side by side.)
    if changes.len() > 3 && width >= 2.0 * (widest + 170.0) + 24.0 {
        let half = changes.len().div_ceil(2);
        ui.columns(2, |columns| {
            rows(&mut columns[0], &changes[..half]);
            rows(&mut columns[1], &changes[half..]);
        });
    } else {
        ui.scope(|ui| rows(ui, changes));
    }
}

/// OPTIMISE FOR THIS PC as its host gives it, at the top of the settings' GRAPHICS: the
/// launcher, which knows the benchmark's reports (the game, which runs none, shows no card).
pub struct Optimise<'a> {
    /// The latest run of this computer's graphics card and version: its recommendation, and a
    /// sentence on what it found (when it ran, how the level held). None: there is no such run.
    pub recommendation: Option<(&'a Recommendation, &'a str)>,
    /// Why there is no recommendation, in a sentence: no run yet, or the last on another graphics
    /// card or version.
    pub none: &'a str,
    /// The settings before the last APPLY (the graphics, the unit limit), while UNDO can still put
    /// them back: nothing changed since.
    pub undo: Option<(&'a Graphics, u32)>,
    /// Why QUICK RUN cannot be pressed now: a run under way, the game running, an install.
    pub held: Option<&'a str>,
    /// The latest runs of this computer that measured the levels, and what each effect costs: told beside the settings.
    pub report: Option<&'a ta_config::benchmark::Report>,
    pub effects: Option<&'a ta_config::benchmark::Report>,
}

/// What a full run's effects test measured that the setting `key` costs, in a sentence; None where it measured nothing of
/// it.
pub fn cost(report: &ta_config::benchmark::Report, key: &str) -> Option<String> {
    use ta_config::benchmark::Effect;
    let effect = match key {
        "RAY TRACING" => Effect::RayTracing,
        "WATER REFLECTIONS" => Effect::Reflections,
        "SHADOWS" => Effect::Shadows,
        "AMBIENT OCCLUSION" => Effect::AmbientOcclusion,
        "3D TREES AND ROCKS" => Effect::Trees,
        "HD SURFACES" => Effect::HdSurfaces,
        "WEATHER" => Effect::Weather,
        "HEAT HAZE" => Effect::HeatHaze,
        "RENDER SCALE" => Effect::RenderScale,
        _ => return None,
    };
    let (_, ms, share) = report.effect_costs().into_iter().find(|(of, ..)| *of == effect)?;
    Some(tf("{effect} costs {ms} ms ({share}%) at High", &[("effect", &t(effect_label(effect))), ("ms", &format!("{:.1}", ms.max(0.0))), ("share", &format!("{:.0}", share.max(0.0) * 100.0))]))
}

/// The settings test of a run at the foot of `room`: each level, and how many frames a second it came to on this computer,
/// `current` the one that is set. How much of the room it took (none where there was no such test, or too little room).
pub fn levels_at_the_foot(ui: &mut Ui, room: egui::Rect, report: &ta_config::benchmark::Report, current: Preset) -> f32 {
    use crate::screen::{FACT, Fact};
    const CAPTION: f32 = 25.0;
    let tall = CAPTION + report.levels.len() as f32 * FACT;
    if report.levels.is_empty() || room.height() < tall + 130.0 {
        return 0.0;
    }
    let at = room.with_min_y(room.max.y - tall);
    ui.painter().add(crate::metal::seam(room.x_range(), at.min.y - 9.0));
    let mut own = ui.new_child(egui::UiBuilder::new().id_salt("ta_ui::benchmark::levels").max_rect(at).layout(egui::Layout::top_down(egui::Align::Min)));
    own.spacing_mut().item_spacing.y = 0.0;
    let words = widgets::fitted_galley(&own, |size| RichText::new(t("MEASURED ON THIS COMPUTER")).font(label(size)).color(STEEL), 12.2, room.width(), 0.7);
    let (caption, response) = own.allocate_exact_size(vec2(room.width(), CAPTION), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, t("MEASURED ON THIS COMPUTER")));
    own.painter().galley(caption.min, words, STEEL);
    let most = report.levels.iter().map(|run| run.stats.fps).fold(ta_config::benchmark::TARGET_FPS, f32::max);
    let facts: Vec<Fact> = report.levels.iter()
        .map(|run| Fact::new(run.level.label(), tf("{fps} FPS", &[("fps", &format!("{:.0}", run.stats.fps))])).scale(0.0, run.stats.fps / most).lit(run.level == current))
        .collect();
    crate::screen::facts(&mut own, &facts);
    tall + 18.0
}

/// What OPTIMISE FOR THIS PC asked its host for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Optimised {
    /// APPLY THESE SETTINGS: the recommendation put into the settings, those before kept for UNDO.
    Apply,
    /// UNDO: the settings before APPLY put back.
    Undo,
    /// QUICK RUN: the benchmark's quick run, for a recommendation.
    QuickRun,
    /// BENCHMARK REPORT: the run the recommendation comes of, on the Benchmark page.
    Report,
}

/// OPTIMISE FOR THIS PC: what the latest run of this computer recommends and each setting APPLY
/// would change in the graphics `g` and the unit limit `limit`; once applied, what UNDO puts
/// back; without such a run, why, and QUICK RUN. What was pressed. `column`: it is a part of a great screen's list, whose
/// rows' controls take this much at their end (else a card of its own).
pub fn optimise_card(ui: &mut Ui, optimise: &Optimise, g: &Graphics, limit: u32, column: Option<f32>) -> Option<Optimised> {
    let mut asked = None;
    let accent = if optimise.recommendation.is_some() { CREAM_BRIGHT } else { CREAM_DIM };
    let report = |ui: &mut Ui, asked: &mut Option<Optimised>| {
        let link = ui.link(RichText::new(t("BENCHMARK REPORT")).font(strong(11.5)));
        if link.hover_tip(t("The run these settings come of, on the Benchmark page")).clicked() {
            *asked = Some(Optimised::Report);
        }
    };
    let frame = if column.is_some() { egui::Frame::new() } else {
        egui::Frame::new().fill(PANEL_HI.gamma_multiply(0.45)).stroke(Stroke::new(1.0, LINE)).inner_margin(egui::Margin { left: 16, right: 12, top: 10, bottom: 12 })
    };
    let quick = |ui: &mut Ui, asked: &mut Option<Optimised>| {
        let quick = ui.add_enabled(optimise.held.is_none(), ActionButton::primary("QUICK RUN"));
        let quick = match optimise.held {
            Some(why) => quick.disabled_tip(why),
            None => quick.hover_tip(t("The benchmark's quick run, about a minute and a half in the game's window: it measures this computer and recommends its settings")),
        };
        if quick.clicked() {
            *asked = Some(Optimised::QuickRun);
        }
    };
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        let heading = |ui: &mut Ui| {
            ui.label(RichText::new(t("OPTIMISE FOR THIS PC")).font(strong(14.5)).color(accent));
        };
        let Some((rec, words)) = optimise.recommendation else {
            let said = |ui: &mut Ui| {
                ui.add(egui::Label::new(RichText::new(optimise.none).color(TEXT)).wrap());
                // (Why it cannot run now, in words: a greyed button takes no keys to say it.)
                if let Some(why) = optimise.held {
                    ui.add(egui::Label::new(RichText::new(why).color(STEEL)).wrap());
                }
            };
            if column.is_some() {
                // (Its name and its button on a line, as a row's; all it says across the list under them.)
                ui.horizontal(|ui| {
                    heading(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| quick(ui, &mut asked));
                });
                said(ui);
            } else {
                beside(ui, |ui| { heading(ui); said(ui); }, |ui| quick(ui, &mut asked));
            }
            return;
        };
        let (after, after_limit) = applied(rec, g, limit);
        let pending = changes((g, limit), (&after, after_limit));
        if pending.is_empty() && optimise.undo.is_none() && column.is_some() {
            heading(ui);
            ui.add(egui::Label::new(RichText::new(words).color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(t("Your settings are the ones it recommends.")).color(STEEL)).wrap());
            report(ui, &mut asked);
            return;
        }
        if pending.is_empty() && optimise.undo.is_none() {
            beside(ui, |ui| {
                heading(ui);
                ui.add(egui::Label::new(RichText::new(words).color(TEXT)).wrap());
            }, |ui| {
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(t("Your settings are the ones it recommends.")).color(STEEL)).wrap());
                    report(ui, &mut asked);
                });
            });
            return;
        }
        heading(ui);
        ui.add(egui::Label::new(RichText::new(words).color(TEXT)).wrap());
        if !pending.is_empty() {
            changes_heading(ui, n("WHAT APPLY CHANGES"));
            changes_list(ui, &pending);
            ui.add_space(2.0);
            let apply = || ActionButton::primary("APPLY THESE SETTINGS");
            let wide = apply().width_in(ui);
            actions(ui, column.map(|_| wide), &mut asked, report, |ui, asked| {
                if ui.add(apply()).hover_tip(t("The next game starts with them; they stay yours to change in Settings")).clicked() {
                    *asked = Some(Optimised::Apply);
                }
            });
        } else if let Some((before, before_limit)) = optimise.undo {
            changes_heading(ui, n("WHAT APPLY CHANGED"));
            changes_list(ui, &changes((before, before_limit), (g, limit)));
            ui.add_space(2.0);
            let (applied, undo) = (|| ActionButton::primary("✔ APPLIED"), || ActionButton::secondary("UNDO"));
            let wide = applied().width_in(ui) + APART + undo().width_in(ui);
            actions(ui, column.map(|_| wide), &mut asked, report, |ui, asked| {
                ui.add_enabled(false, applied());
                if ui.add(undo()).hover_tip(t("Your settings back as they were before APPLY")).clicked() {
                    *asked = Some(Optimised::Undo);
                }
            });
        }
    });
    // (Three lamps in its corner where there is something to put on.)
    let rect = shown.response.rect;
    if optimise.recommendation.is_some() {
        let mut works = crate::steel::Works::new(ui.ctx(), 1.0);
        works.lamps(egui::Rect::from_min_size(rect.right_top() + if column.is_some() { vec2(-20.0, 3.0) } else { vec2(-31.0, 11.0) }, vec2(19.0, 14.0)), 3, 3.0, crate::steel::Lamp::Green);
        ui.painter().add(works.done());
    }
    asked
}

/// The card's `words` with its action at their right, where the settings' own controls begin ([`actions`]), or
/// under them where the rows are not side by side.
fn beside(ui: &mut Ui, words: impl FnOnce(&mut Ui), add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    if width + 4.0 < crate::settings::SIDE_BY_SIDE {
        words(ui);
        actions(ui, None, &mut (), |_, _| (), |ui, _| add(ui));
        return;
    }
    let controls = crate::settings::control_width(width + 4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(vec2(width - controls - 16.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(width - controls - 16.0);
            words(ui);
        });
        ui.add_space(16.0);
        ui.spacing_mut().item_spacing.x = 12.0;
        add(ui);
    });
}

/// Between two buttons of the card.
const APART: f32 = 12.0;

/// A row of the card's actions, its `buttons` from where the settings' own controls begin (their column,
/// [`crate::settings::control_width`], where the rows are side by side), its link after them: a pad's d-pad goes down
/// from them to those controls. (From the card's left edge it went across to the foot of the
/// categories instead, the nearest thing below it.) On a great screen, where they take `wide`, they stand at its rows'
/// end, and the link under the names.
fn actions<A>(ui: &mut Ui, wide: Option<f32>, asked: &mut A, link: impl FnOnce(&mut Ui, &mut A), buttons: impl FnOnce(&mut Ui, &mut A)) {
    if let Some(wide) = wide {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = APART;
            link(ui, asked);
            ui.add_space((ui.available_width() - wide - APART).max(0.0));
            buttons(ui, asked);
        });
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let width = ui.available_width();
        // (The card's margins: its content 4 pt narrower than a row's, 16 pt in where a row's is 12.)
        if width + 4.0 >= crate::settings::SIDE_BY_SIDE {
            ui.add_space((width - crate::settings::control_width(width + 4.0)).max(0.0));
        }
        ui.spacing_mut().item_spacing.x = APART;
        buttons(ui, asked);
        link(ui, asked);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::benchmark::Note;

    #[test]
    fn processors_names_lose_what_says_nothing() {
        assert_eq!(short_cpu("AMD Ryzen 9 5950X 16-Core Processor"), "AMD Ryzen 9 5950X");
        assert_eq!(short_cpu("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz"), "Intel Core i7-9700K");
        assert_eq!(short_cpu("12th Gen Intel(R) Core(TM) i5-12400F"), "12th Gen Intel Core i5-12400F");
        assert_eq!(short_cpu("Apple M2"), "Apple M2");
    }

    /// A rate's lights: half of them at the 60 the game aims for, a quarter more or less for twice or half that.
    /// Each size of the war that grows is a fifth of the scale further on; a battle smaller than any that was tried is told
    /// so, and has fewer lights than the least of them.
    #[test]
    fn a_battle_has_its_lights() {
        for (k, units) in ta_config::benchmark::WAR.into_iter().enumerate() {
            assert!((sized(units as f32) - (k + 1) as f32 / 5.0).abs() < 1e-4, "{units}");
        }
        assert_eq!((sized(0.0), sized(60_000.0)), (0.0, 1.0));
        assert_eq!([Some(Battle::Under(1_250)), Some(Battle::About(7_400)), Some(Battle::Over(20_000)), None].map(battle_words), ["under 1,250", "7,400", "20,000+", "–"]);
        assert!(battle_share(None) == 0.0 && battle_share(Some(Battle::Under(1_250))) < battle_share(Some(Battle::About(1_250))) && battle_share(Some(Battle::Over(20_000))) == 1.0);
    }

    /// Where the reference computer is stands clear of the figures over the lights: over them on a score's scale, where
    /// it lies well short of the figure; under them on the scale of battles, where it comes to lie beneath it.
    #[test]
    fn the_references_mark_stays_out_of_the_figure() {
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(320.0, 14.0));
        let marks = |draw: &dyn Fn(&Painter)| {
            let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| draw(ui.painter()));
            output.textures_delta.clear();
            let marks: Vec<Rect> = output.shapes.iter().filter_map(|shape| match &shape.shape { Shape::Path(path) if path.points.len() == 3 => Some(Rect::from_points(&path.points)), _ => None }).collect();
            assert_eq!(marks.len(), 2, "the mark and its shadow");
            marks
        };
        for mark in marks(&|painter| gauge(painter, rect, 0.5, GREEN)) {
            assert!(mark.min.y < rect.min.y && mark.max.y < rect.center().y && mark.max.x < rect.min.x + 0.8 * rect.width(), "{mark:?}");
        }
        for mark in marks(&|painter| battle_gauge(painter, rect, 0.5, 0.7)) {
            assert!(mark.max.y > rect.max.y && mark.min.y > rect.center().y, "{mark:?}");
        }
    }

    #[test]
    fn a_rate_has_its_lights() {
        for (fps, share) in [(0.0, 0.0), (15.0, 0.0), (30.0, 0.25), (60.0, 0.5), (120.0, 0.75), (240.0, 1.0), (900.0, 1.0)] {
            assert!((paced(fps) - share).abs() < 1e-4, "{fps}: {}", paced(fps));
        }
    }

    /// The road goes from class to class with the score and back again, each medal cast as its class begins.
    #[test]
    fn the_road_follows_the_score() {
        for score in [1.0, 700.0, 1_499.0, 1_500.0, 4_200.0, 7_499.0, 8_623.0, 9_999.0, 10_000.0, 13_623.0, 29_000.0] {
            let at = along(score);
            assert_eq!(at as usize, Tier::of(score as u32) as usize, "{score}");
            assert!((score_at(at) - score).abs() < 3.0, "{score}: {}", score_at(at));
        }
        assert!(along(99_999.0) < 6.0);
        let commander = along(8_750.0);
        assert_eq!((0..6).map(|class| cast(class, commander)).collect::<Vec<_>>(), [1.0, 1.0, 1.0, 1.0, 1.0, commander - 4.0]);
        assert!((cast(5, commander) - 0.5).abs() < 1e-3);
        assert_eq!((0..6).map(|class| cast(class, along(0.0))).collect::<Vec<_>>(), [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }

    /// A run's recommendation: Medium, 2x antialiasing, vertical sync, a limit of 5,000 units.
    fn medium() -> Recommendation {
        Recommendation { level: Preset::Medium, msaa: 2, render_scale: 1.0, vsync: true, unit_limit: 5_000, target_fps: 60.0, expected_fps: 68.0, notes: vec![Note::GpuBound] }
    }

    /// Every setting APPLY changes is listed, before and after (the review's "five shown, twelve
    /// changed": the level's options with it), in the settings' order; none it leaves as it is.
    #[test]
    fn every_setting_apply_changes_is_listed_before_and_after() {
        // A player's own settings: High's, the trees and the weather off, vertical sync off.
        let mut g = Graphics::default();
        Preset::High.apply(&mut g);
        (g.trees_3d, g.weather, g.vsync) = (false, false, false);
        g.preset = g.matching_preset();
        assert_eq!(g.preset, Preset::Custom);
        let (after, limit) = applied(&medium(), &g, 1_500);
        let listed = changes((&g, 1_500), (&after, limit));
        let names: Vec<&str> = listed.iter().map(|c| c.setting).collect();
        assert_eq!(names, ["GRAPHICS LEVEL", "ANTIALIASING", "SHADOWS", "EFFECTS", "WATER REFLECTIONS", "3D TREES AND ROCKS", "AMBIENT OCCLUSION", "HEAT HAZE", "WEATHER", "VERTICAL SYNC"]);
        let words = |setting: &str| listed.iter().find(|c| c.setting == setting).map(|c| (c.from.clone(), c.to.clone())).unwrap();
        assert_eq!(words("GRAPHICS LEVEL"), ("Custom".to_string(), "Medium".to_string()));
        assert_eq!(words("ANTIALIASING"), ("4×".to_string(), "2×".to_string()));
        assert_eq!(words("WATER REFLECTIONS"), ("Half".to_string(), "Off".to_string()));
        assert_eq!(words("3D TREES AND ROCKS"), ("Off".to_string(), "On".to_string()));
        // (A unit limit under the recommendation's stays; one over it comes down, its figures
        // grouped.)
        let (after, limit) = applied(&medium(), &g, 20_000);
        let listed = changes((&g, 20_000), (&after, limit));
        assert!(listed.iter().any(|c| c.setting == "UNIT LIMIT" && c.from == "20,000 a player" && c.to == "5,000 a player"), "{listed:?}");
        // Once applied, nothing is left to change.
        assert!(changes((&after, limit), (&after, limit)).is_empty());
    }

    /// What a setting costs is told where the effects test measured it: one that costs nothing says so, not less.
    #[test]
    fn a_settings_cost_is_told_where_it_was_measured() {
        use ta_config::benchmark::{Effect, EffectRun, Report, Stats};
        let run = |effect, gpu_ms| EffectRun { effect, stats: Stats { gpu_ms, frame_ms: 20.0, ..Stats::default() } };
        let report = Report { gpu_timed: true, effects: vec![run(Effect::High, 10.0), run(Effect::RayTracing, 7.5), run(Effect::Weather, 10.4)], ..Report::default() };
        assert_eq!(cost(&report, "RAY TRACING").as_deref(), Some("Ray tracing costs 2.5 ms (25%) at High"));
        assert_eq!(cost(&report, "WEATHER").as_deref(), Some("Weather costs 0.0 ms (0%) at High"));
        for (report, key) in [(&report, "SHADOWS"), (&report, "CAMERA"), (&Report::default(), "RAY TRACING")] {
            assert_eq!(cost(report, key), None, "{key}");
        }
    }

    /// The levels a run measured stand at the foot of the words' screen where those keep their room; a run without them,
    /// or a low window, has none.
    #[test]
    fn the_levels_stand_at_the_foot_where_there_is_room() {
        use ta_config::benchmark::{LEVELS, LevelRun, Report, Stats};
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let measured = Report { levels: LEVELS.iter().zip([240.0, 180.0, 120.0, 70.0]).map(|(level, fps)| LevelRun { level: *level, stats: Stats { fps, ..Stats::default() } }).collect(), ..Report::default() };
        let took = |report: &Report, height: f32| {
            let mut took = 0.0;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| took = levels_at_the_foot(ui, egui::Rect::from_min_size(egui::pos2(40.0, 40.0), vec2(300.0, height)), report, Preset::High));
            output.textures_delta.clear();
            let words: Vec<String> = output.shapes.iter().filter_map(|clipped| match &clipped.shape { egui::Shape::Text(text) => Some(text.galley.text().to_string()), _ => None }).collect();
            (took, words)
        };
        let (tall, words) = took(&measured, 420.0);
        assert!(tall > 80.0 && tall < 200.0, "{tall}");
        for said in ["MEASURED ON THIS COMPUTER", "240 FPS", "70 FPS"] { assert!(words.iter().any(|word| word == said), "{said}: {words:?}"); }
        assert_eq!(took(&measured, 180.0), (0.0, Vec::new()), "no room for them");
        assert_eq!(took(&Report::default(), 420.0), (0.0, Vec::new()), "nothing measured");
    }

    /// Each setting's name stands level with its values, in one column of the list and in two.
    #[test]
    fn the_names_stand_level_with_their_values() {
        let mut g = Graphics::default();
        Preset::High.apply(&mut g);
        let (after, limit) = applied(&medium(), &g, 20_000);
        let listed = changes((&g, 20_000), (&after, limit));
        assert!(listed.len() > 3, "{listed:?}");
        let ctx = egui::Context::default();
        install(&ctx);
        for width in [1_000.0, 420.0] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.0));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| changes_list(ui, &listed));
            output.textures_delta.clear();
            let words: Vec<(&str, egui::Rect)> = output.shapes.iter().filter_map(|s| if let egui::Shape::Text(text) = &s.shape { Some((text.galley.text(), text.galley.rect.translate(text.pos.to_vec2()))) } else { None }).collect();
            for change in &listed {
                let at = words.iter().position(|word| word.0 == change.setting).unwrap_or_else(|| panic!("{} is listed: {words:?}", change.setting));
                assert_eq!((words[at + 1].0, words[at + 3].0), (change.from.as_str(), change.to.as_str()));
                let (name, value) = (words[at].1, words[at + 3].1);
                assert!((name.center().y - value.center().y).abs() < 1.0, "{} at {name:?}, {} at {value:?}, {width} wide", change.setting, change.to);
            }
        }
    }
}
