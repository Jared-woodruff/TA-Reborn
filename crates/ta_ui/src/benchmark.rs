//! The benchmark's scenes as the game's captions and the launcher's report name them: the world
//! (a name: not translated), the moment, and three things each shows off. The settings a run
//! recommends, as the launcher's report and the settings' OPTIMISE FOR THIS PC show them: each
//! setting APPLY changes, before and after.

use egui::{Color32, CornerRadius, RichText, Stroke, Ui, vec2};
use ta_config::benchmark::Recommendation;
use ta_config::{Graphics, Preset, Quality, Reflections};

use crate::i18n::{n, t, tf};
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
    SceneInfo { id: "swarm", title: "REACTOR GRID", subtitle: n("Twenty thousand"), features: [n("20,000 units"), n("Metal world"), n("Strategic zoom")] },
    SceneInfo { id: "cinder", title: "CINDER BASIN", subtitle: n("Nightfall"), features: [n("Lava world"), n("Mass battle"), n("Nuclear strike")] },
    SceneInfo { id: "winter", title: "MIDNIGHT SQUARE", subtitle: n("Midnight"), features: [n("Fireworks"), n("Snowfall"), n("Night lights")] },
];

/// The first benchmark's battles (its reports' parts) where they differ.
const FIRST: [SceneInfo; 2] = [
    SceneInfo { id: "sapphire", title: "SAPPHIRE REACH", subtitle: n("Dawn on the sea"), features: [n("Water reflections"), n("Battle fleets"), n("Air war")] },
    SceneInfo { id: "highland", title: "HIGHLAND RIFT", subtitle: n("Rain on the river"), features: [n("Rain and lightning"), n("Burning woods"), n("Tower assault")] },
];

/// A scene by its id (`first`: as the first benchmark had it).
pub fn scene(id: &str, first: bool) -> Option<&'static SceneInfo> {
    let older = if first { FIRST.iter().find(|s| s.id == id) } else { None };
    older.or_else(|| SCENES.iter().find(|s| s.id == id))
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
        id => scene(id, false).map_or("", |s| s.title),
    }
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
    ui.label(RichText::new(t(title)).font(strong(12.0)).color(TEXT).extra_letter_spacing(crate::i18n::tracking(1.4)));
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
/// back; without such a run, why, and QUICK RUN. What was pressed.
pub fn optimise_card(ui: &mut Ui, optimise: &Optimise, g: &Graphics, limit: u32) -> Option<Optimised> {
    let mut asked = None;
    let accent = if optimise.recommendation.is_some() { GREEN } else { STEEL };
    let report = |ui: &mut Ui, asked: &mut Option<Optimised>| {
        let link = ui.link(RichText::new(t("BENCHMARK REPORT")).font(strong(11.5)).extra_letter_spacing(crate::i18n::tracking(1.0)));
        if link.hover_tip(t("The run these settings come of, on the Benchmark page")).clicked() {
            *asked = Some(Optimised::Report);
        }
    };
    let frame = egui::Frame::new().fill(Color32::from_black_alpha(60)).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(3)).inner_margin(egui::Margin { left: 16, right: 12, top: 10, bottom: 12 });
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        let heading = |ui: &mut Ui| {
            ui.label(RichText::new(t("OPTIMISE FOR THIS PC")).font(strong(13.0)).color(accent).extra_letter_spacing(crate::i18n::tracking(1.4)));
        };
        let Some((rec, words)) = optimise.recommendation else {
            beside(ui, |ui| {
                heading(ui);
                ui.add(egui::Label::new(RichText::new(optimise.none).color(TEXT)).wrap());
                // (Why it cannot run now, in words: a greyed button takes no keys to say it.)
                if let Some(why) = optimise.held {
                    ui.add(egui::Label::new(RichText::new(why).color(STEEL)).wrap());
                }
            }, |ui| {
                let quick = ui.add_enabled(optimise.held.is_none(), ActionButton::primary("QUICK RUN"));
                let quick = match optimise.held {
                    Some(why) => quick.disabled_tip(why),
                    None => quick.hover_tip(t("The benchmark's quick run, about a minute and a half in the game's window: it measures this computer and recommends its settings")),
                };
                if quick.clicked() {
                    asked = Some(Optimised::QuickRun);
                }
            });
            return;
        };
        let (after, after_limit) = applied(rec, g, limit);
        let pending = changes((g, limit), (&after, after_limit));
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
            actions(ui, |ui| {
                if ui.add(ActionButton::primary("APPLY THESE SETTINGS")).hover_tip(t("The next game starts with them; they stay yours to change in Settings")).clicked() {
                    asked = Some(Optimised::Apply);
                }
                report(ui, &mut asked);
            });
        } else if let Some((before, before_limit)) = optimise.undo {
            changes_heading(ui, n("WHAT APPLY CHANGED"));
            changes_list(ui, &changes((before, before_limit), (g, limit)));
            ui.add_space(2.0);
            actions(ui, |ui| {
                ui.add_enabled(false, ActionButton::primary("✔ APPLIED"));
                if ui.add(ActionButton::secondary("UNDO")).hover_tip(t("Your settings back as they were before APPLY")).clicked() {
                    asked = Some(Optimised::Undo);
                }
                report(ui, &mut asked);
            });
        }
    });
    // (Its colour down its left edge, as the cards' accents are.)
    let rect = shown.response.rect;
    ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height())), CornerRadius::ZERO, accent);
    asked
}

/// The card's `words` with its action at their right, where the settings' own controls begin ([`actions`]), or
/// under them where the rows are not side by side.
fn beside(ui: &mut Ui, words: impl FnOnce(&mut Ui), add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    if width + 4.0 < crate::settings::SIDE_BY_SIDE {
        words(ui);
        actions(ui, add);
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

/// A row of the card's actions from where the settings' own controls begin (their column,
/// [`crate::settings::control_width`], where the rows are side by side): a pad's d-pad goes down
/// from them to those controls. (From the card's left edge it went across to the foot of the
/// categories instead, the nearest thing below it.)
fn actions(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        let width = ui.available_width();
        // (The card's margins: its content 4 pt narrower than a row's, 16 pt in where a row's is 12.)
        if width + 4.0 >= crate::settings::SIDE_BY_SIDE {
            ui.add_space((width - crate::settings::control_width(width + 4.0)).max(0.0));
        }
        ui.spacing_mut().item_spacing.x = 12.0;
        add(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::benchmark::Note;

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
