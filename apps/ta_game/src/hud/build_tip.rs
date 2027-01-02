//! The build menu's hints: a small card on glass in a steel frame, at the pointer as soon as that is on a picture
//! (or once it has rested there, as other hints, or never: BUILD TOOLTIPS in the settings). The unit's
//! name and what it is, then what it costs and how long it takes in large figures, what it is good for, and what the
//! clicks do. Its words are made for the picture pointed at alone.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Label, RichText, Ui, vec2};
use ta_ui::i18n::{n, t, td, tf, upper};
use ta_ui::metal;
use ta_ui::tooltip::TooltipExt;

use crate::hud_skin;
use crate::theme::*;

/// The widest a card gets: longer lines wrap.
const WIDEST: f32 = 340.0;

/// What a card says of a unit to build.
pub(super) struct BuildTip {
    pub name: String,
    /// What it is, in TA's words (not said where they are its name).
    pub about: String,
    pub metal: String,
    pub energy: String,
    /// How long its builder takes.
    pub takes: String,
    /// What it is good for, a line each.
    pub facts: Vec<String>,
    /// What the clicks do.
    pub clicks: Option<&'static str>,
}

impl BuildTip {
    /// What is said of the type `kind`, which `builder` makes.
    pub fn of(sim: &ta_sim::Sim, kind: usize, builder: &ta_sim::UnitType) -> BuildTip {
        let ty = sim.types.get(kind);
        // (What a click asks for: of a unit that comes by the squad, the squad.)
        let squad = ty.made_at_once(builder);
        let whole = |v: ta_sim::Fx| v.to_f32() * squad as f32;
        // How long this builder takes on its own, resources allowing.
        let secs = if builder.worker_rate > ta_sim::Fx::ZERO { whole(ty.build_time / builder.worker_rate) / 30.0 } else { 0.0 };
        BuildTip {
            name: crate::chat::unit_label(sim, kind),
            about: td(ty.def.description.trim()).to_string(),
            metal: super::info::figure(whole(ty.cost_metal)),
            energy: super::info::figure(whole(ty.cost_energy)),
            takes: super::duration(secs),
            facts: super::squads::made_line(squad).into_iter().chain(facts(sim, ty)).collect(),
            clicks: builder.is_factory.then_some(n("Click: one more  ·  Shift+click: five  ·  Right-click: fewer")),
        }
    }

    /// The card of `response`, the picture: `made` when it shows.
    pub fn over(response: egui::Response, made: impl FnOnce() -> BuildTip) -> egui::Response {
        response.hover_card(|ui| made().show(ui))
    }

    fn show(self, ui: &mut Ui) {
        card(ui, |ui, rules| {
            let name = ta_ui::widgets::wrapped_galley(ui, RichText::new(upper(&self.name)).font(strong(17.0)), ui.available_width() - 2.0);
            metal::embossed_galley(ui, name, hud_skin::name_ink());
            if !self.about.is_empty() && self.about.to_lowercase() != self.name.to_lowercase() {
                ui.add(Label::new(RichText::new(&self.about).font(body(12.5)).color(pal().steel)).wrap());
            }
            rule(ui, rules);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 22.0;
                price(ui, n("METAL"), &self.metal, pal().metal_bar);
                price(ui, n("ENERGY"), &self.energy, pal().energy_bar);
                price(ui, n("BUILD TIME"), &self.takes, pal().text_bright);
            });
            if !self.facts.is_empty() {
                rule(ui, rules);
                for fact in &self.facts {
                    ui.add(Label::new(figures_lit(fact, body(12.5))).wrap());
                }
            }
            if let Some(clicks) = self.clicks {
                rule(ui, rules);
                ui.add(Label::new(RichText::new(t(clicks)).font(body(11.0)).color(pal().steel)).wrap());
            }
        });
    }
}

/// A hint of several lines on such a card, over `response`: the first its heading (an upgrade's, an enhancement's).
/// `headed` false: the lines alone. `words` gives them when it shows.
pub(crate) fn lines_over(response: egui::Response, words: impl FnOnce() -> String, headed: bool) -> egui::Response {
    response.hover_card(|ui| {
        let words = words();
        card(ui, |ui, rules| {
            for (i, line) in words.lines().enumerate() {
                if i == 0 && headed {
                    ui.add(Label::new(RichText::new(line).font(strong(14.0)).color(hud_skin::name_ink())).wrap());
                    if words.lines().nth(1).is_some() {
                        rule(ui, rules);
                    }
                } else {
                    ui.add(Label::new(figures_lit(line, body(12.5))).wrap());
                }
            }
        });
    })
}

/// Lays a card out, then draws its rules: from side to side, once it is known how wide it came out.
fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui, &mut Vec<f32>)) {
    ui.set_max_width(WIDEST.min(ui.available_width()));
    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
    let mut rules = Vec::new();
    content(ui, &mut rules);
    let across = ui.min_rect().x_range();
    for y in rules {
        ui.painter().hline(across, y, egui::Stroke::new(1.0, pal().line_hi));
    }
}

/// Room for a rule across the card.
fn rule(ui: &mut Ui, rules: &mut Vec<f32>) {
    ui.add_space(5.0);
    rules.push(ui.cursor().top().round() + 0.5);
    ui.add_space(6.0);
}

/// A figure under its caption.
fn price(ui: &mut Ui, caption: &'static str, figure: &str, colour: Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(Label::new(RichText::new(upper(t(caption))).font(label(10.5)).color(pal().steel)).extend());
        ui.add(Label::new(RichText::new(figure).font(value(17.0)).color(colour)).extend());
    });
}

/// What a unit to build is good for, a line each: what it fights and sees with, what it makes and uses a second, and
/// what it stores.
pub(crate) fn facts(sim: &ta_sim::Sim, ty: &ta_sim::UnitType) -> Vec<String> {
    let d = &ty.def;
    // (TA's own words for it, before they are translated: a Metal Extractor "Extracts Metal" there already.)
    let told = format!("{} {}", d.display_name, d.description).to_lowercase();
    let mut flows = Vec::new();
    let rate = |v: f64| super::per_second(v as f32);
    let energy = super::info::net_energy(ty);
    if energy >= 0.05 {
        flows.push(tf("+{rate} energy", &[("rate", &rate(energy))]));
    }
    let metal = d.metal_make + d.makes_metal;
    if metal >= 0.05 {
        flows.push(tf("+{rate} metal", &[("rate", &rate(metal))]));
    }
    for (does, stem, words) in [(d.wind_generator > 0.0, "wind", n("Energy from the wind")), (d.tidal_generator > 0.0, "tid", n("Energy from the tide")), (d.extracts_metal > 0.0, "extract", n("Extracts metal"))] {
        if does && !told.contains(stem) {
            flows.push(t(words).to_string());
        }
    }
    if energy <= -0.05 {
        flows.push(tf("Uses {rate} energy", &[("rate", &rate(-energy))]));
    }
    let whole = |v: f64| super::info::figure(v as f32);
    let stores = match (d.metal_storage > 0.0, d.energy_storage > 0.0) {
        (true, true) => Some(tf("Stores {metal} metal, {energy} energy", &[("metal", &whole(d.metal_storage)), ("energy", &whole(d.energy_storage))])),
        (true, false) => Some(tf("Stores {n} metal", &[("n", &whole(d.metal_storage))])),
        (false, true) => Some(tf("Stores {n} energy", &[("n", &whole(d.energy_storage))])),
        (false, false) => None,
    };
    let flows = (!flows.is_empty()).then(|| flows.join("  ·  "));
    super::combat_line(sim, ty).into_iter().chain(flows).chain(stores).collect()
}

/// `words` with the figures among them bright, so that they are found at a glance: in any language.
fn figures_lit(words: &str, font: FontId) -> LayoutJob {
    let mut job = LayoutJob::default();
    for word in words.split_inclusive(' ') {
        let color = if word.contains(|c: char| c.is_ascii_digit()) { pal().text_bright } else { pal().steel };
        job.append(word, 0.0, TextFormat::simple(font.clone(), color));
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bare field for a battle to be on.
    fn field() -> ta_formats::tnt::TntMap {
        ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; 4096], features: vec![ta_formats::tnt::FEATURE_NONE; 4096], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() }
    }

    /// Storage of one kind names no other, what is used is used a second, and what TA's own words for a unit say already
    /// is not said again (a unit whose words do not say it, does).
    #[test]
    fn the_facts_are_short_and_say_nothing_twice() {
        let dir = std::env::temp_dir().join(format!("ta-build-tip-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("units")).unwrap();
        for (name, properties) in [
            ("ESTOR", "Name=Energy Storage; EnergyStorage=3000;"),
            ("MSTOR", "Name=Metal Storage; MetalStorage=1000;"),
            ("BOTH", "Name=Gantry; MetalStorage=800; EnergyStorage=1400;"),
            ("MAKER", "Name=Metal Maker; MakesMetal=1; EnergyUse=60; OnOffable=1;"),
            ("MEX", "Name=Metal Extractor; Description=Extracts Metal; ExtractsMetal=0.001; EnergyUse=3; OnOffable=1;"),
            ("PIT", "Name=Pit; ExtractsMetal=0.001;"),
            ("TIDE", "Name=Tidal Generator; Description=Produces Energy; TidalGenerator=1;"),
        ] {
            std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; MaxDamage=100; {properties} }}")).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let sim = ta_sim::Sim::new(types.clone(), data, &field(), &Default::default(), 0, &[], 7);
        let says = |name: &str| facts(&sim, types.by_name(name).unwrap());
        assert_eq!(says("ESTOR"), ["Stores 3000 energy"]);
        assert_eq!(says("MSTOR"), ["Stores 1000 metal"]);
        assert_eq!(says("BOTH"), ["Stores 800 metal, 1400 energy"]);
        assert_eq!(says("MAKER"), ["+1.0/s metal  ·  Uses 60/s energy"]);
        assert_eq!(says("MEX"), ["Uses 3.0/s energy"]);
        assert_eq!(says("PIT"), ["Extracts metal"]);
        assert!(says("TIDE").is_empty());
    }

    /// What a card says, drawn on a window's page, and how wide it comes out.
    fn drawn(ctx: &egui::Context, tip: BuildTip) -> (Vec<(String, egui::Rect)>, egui::Rect) {
        let (mut at, mut tip) = (egui::Rect::NOTHING, Some(tip));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1067.0, 600.0))), ..Default::default() }, |ui| {
            if let Some(tip) = tip.take() {
                at = ui.scope(|ui| tip.show(ui)).response.rect;
            }
        });
        let said = std::mem::take(&mut out.shapes).iter().filter_map(|s| if let egui::Shape::Text(text) = &s.shape { Some((text.galley.text().to_string(), text.visual_bounding_rect())) } else { None }).collect();
        out.drop_without_applying_deltas();
        (said, at)
    }

    /// The menu has a card made for the picture pointed at alone, none while the pointer is elsewhere, and none at all
    /// once the player has turned them off.
    #[test]
    fn a_card_is_made_for_the_picture_pointed_at_alone() {
        for off in [false, true] {
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            if off {
                ta_ui::tooltip::set_cards(&ctx, ta_config::BuildTooltips::Off);
            }
            let mut made = Vec::new();
            for (frame, x) in [90.0, 91.0, 92.0, 93.0, 700.0, 701.0].into_iter().enumerate() {
                let before = made.len();
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1067.0, 600.0))), time: Some(frame as f64 / 60.0), events: vec![egui::Event::PointerMoved(egui::pos2(x, 30.0))], ..Default::default() };
                ctx.run_ui(input, |ui| {
                    for i in 0..3 {
                        let picture = egui::Rect::from_min_size(egui::pos2(10.0 + 60.0 * i as f32, 10.0), vec2(56.0, 56.0));
                        let picture = ui.put(picture, egui::Button::new("A picture"));
                        BuildTip::over(picture, || {
                            made.push(i);
                            BuildTip { name: "Peewee".into(), about: "Infantry Kbot".into(), metal: "53".into(), energy: "697".into(), takes: "9 s".into(), facts: Vec::new(), clicks: None }
                        });
                    }
                })
                .drop_without_applying_deltas();
                assert_eq!(made.len() > before, !off && (1..4).contains(&frame), "off {off}, frame {frame}: {made:?}");
            }
            assert!(made.iter().all(|&i| i == 1), "{made:?}");
        }
    }

    /// What a unit is, is left out where it is its name again, whatever its letters and their case.
    #[test]
    fn a_name_is_not_said_twice() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let says = |name: &str, about: &str| {
            let tip = BuildTip { name: name.into(), about: about.into(), metal: "305".into(), energy: "535".into(), takes: "9 s".into(), facts: Vec::new(), clicks: None };
            drawn(&ctx, tip).0.iter().any(|(words, _)| words == about)
        };
        assert!(says("Peewee", "Infantry Kbot"));
        assert!(!says("Metal Storage", "Metal storage"));
        assert!(!says("Хранилище Энергии", "Хранилище энергии"));
    }

    /// A name longer than a card is wide (a mod's) runs on to another line, whole.
    #[test]
    fn a_long_name_runs_on_to_another_line() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let name = "Experimental Heavy Amphibious Assault Transport and Mobile Repair Platform";
        let tip = BuildTip { name: name.into(), about: String::new(), metal: "305".into(), energy: "535".into(), takes: "9 s".into(), facts: Vec::new(), clicks: None };
        let (said, card) = drawn(&ctx, tip);
        assert!(card.width() <= WIDEST + 1.0, "{card:?}");
        let (_, at) = said.iter().find(|(words, _)| *words == upper(name)).expect("the whole name");
        assert!(at.right() <= card.right() + 2.0 && at.height() > 30.0, "on two lines or more: {at:?} on {card:?}");
    }

    /// Every unit's card is whole in every language: no wider than a card gets, its three figures side by side and clear
    /// of one another, and no word of it past its edge.
    #[test]
    fn every_units_card_is_whole_in_every_language() {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        crate::hud::languages::each("hud::build_tip::tests::every_units_card_is_whole_in_every_language", &crate::hud::languages::ALL, |code| {
            let mut vfs = ta_vfs::Vfs::new();
            vfs.mount_game_dir(&install.root, "base").unwrap();
            let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
            let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
            let sim = ta_sim::Sim::new(types.clone(), data, &field(), &Default::default(), 0, &[], 7);
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            let builder = types.by_name("ARMLAB").unwrap();
            for kind in 0..types.types.len() {
                let tip = BuildTip::of(&sim, kind, builder);
                let (name, figures) = (upper(&tip.name), [tip.metal.clone(), tip.energy.clone(), tip.takes.clone()]);
                let (said, card) = drawn(&ctx, tip);
                assert!(card.width() <= WIDEST + 1.0, "{code} {name}: {card:?}");
                assert!(said.iter().any(|(words, _)| *words == name), "{code} {name}: {said:?}");
                for (words, at) in &said {
                    assert!(at.left() >= card.left() - 2.0 && at.right() <= card.right() + 2.0, "{code} {name}: {words:?} at {at:?} on {card:?}");
                }
                let row: Vec<_> = figures.iter().map(|figure| said.iter().rfind(|(words, _)| words == figure).unwrap().1).collect();
                assert!(figures[0] == figures[1] || row[0].right() < row[1].left(), "{code} {name}: {row:?}");
                assert!(row[1].right() < row[2].left(), "{code} {name}: {row:?}");
            }
        });
    }

    /// A line's figures stand out and its words are all there, as they were.
    #[test]
    fn the_figures_of_a_line_are_lit() {
        let words = "Damage 23/s  ·  Range 590";
        let job = figures_lit(words, body(12.5));
        assert_eq!(job.text, words);
        let lit: Vec<&str> = job.sections.iter().filter(|s| s.format.color == pal().text_bright).map(|s| job.text[s.byte_range.start.0..s.byte_range.end.0].trim()).collect();
        assert_eq!(lit, ["23/s", "590"]);
    }
}
