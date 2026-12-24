//! The campaigns of a career, the Profile page's CAMPAIGN: each a strip with the land of the mission to play
//! next at its left, its side's seal and its name, and the road of its missions, a plate each: brass as far as
//! the commander has come, starred where one was won on Hard. A press opens the briefing of the next mission. A
//! plate under the pointer says which mission it is and shows its land; one reached opens that one's.

use egui::{Color32, CornerRadius, Id, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::profiles::Allegiance;
use ta_ui::i18n::{t, tf};
use ta_ui::profiles::{CampaignSummary, CareerData, campaign_side};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::deck::Mode;
use super::plate::Asked;
use super::posters::Framed;
use super::reels::{self, Glyph};
use super::service::nothing_yet;
use crate::app::LauncherApp;
use crate::battles::NextMission;
use crate::theme::*;
use crate::widgets;

/// How tall a strip is, and the room between two.
const STRIP: (f32, f32) = (104.0, 148.0);
const APART: f32 = 9.0;
/// How much of a strip its picture has, and at most how wide it is.
const PICTURE: f32 = 0.34;
const WIDEST: f32 = 460.0;
/// A mission's plate: how wide at most, how tall, and from how wide its number is on it.
const PLATE: (f32, f32) = (30.0, 21.0);
const NUMBERED: f32 = 14.5;

/// A campaign, as far as the commander has come in it.
struct March {
    campaign: CampaignSummary,
    side: Option<Allegiance>,
    /// How many missions are done: the next to play is the one after them.
    done: usize,
    /// The missions won on Hard, and how many of those won count for achievements.
    hard: Vec<u32>,
    counted: usize,
}

impl March {
    /// The campaigns the game has, then those only the record knows (of a mod turned off since).
    fn all(data: &CareerData) -> Vec<March> {
        let mut campaigns = data.campaigns.clone();
        for id in data.progress.completed.keys().chain(data.career.campaign_completed.keys()) {
            if !campaigns.iter().any(|campaign| &campaign.id == id) {
                campaigns.push(CampaignSummary { id: id.clone(), title: id.clone(), ..Default::default() });
            }
        }
        campaigns.into_iter().map(|campaign| {
            let unlocked = data.progress.unlocked(&campaign.id);
            March {
                side: campaign_side(&campaign.id),
                done: if campaign.missions.is_empty() { unlocked } else { unlocked.min(campaign.missions.len()) },
                hard: data.career.hard_completed.get(&campaign.id).cloned().unwrap_or_default(),
                counted: data.career.campaign_completed.get(&campaign.id).map_or(0, Vec::len),
                campaign,
            }
        }).collect()
    }

    fn missions(&self) -> usize {
        self.campaign.missions.len()
    }

    fn complete(&self) -> bool {
        self.missions() > 0 && self.done == self.missions()
    }

    /// The mission its picture is of: the next to play, or its last.
    fn at(&self) -> usize {
        self.done.min(self.missions().saturating_sub(1))
    }

    fn map(&self, mission: usize) -> Option<&str> {
        self.campaign.maps.get(mission).map(String::as_str).filter(|map| !map.is_empty())
    }

    /// What the game is started with: the briefing of `mission`; or, with none, at this campaign.
    fn opens(&self, mission: Option<usize>) -> Vec<std::ffi::OsString> {
        match mission {
            Some(index) => NextMission { campaign: self.campaign.id.clone(), title: self.campaign.title.clone(), index, missions: self.missions() }.briefing(),
            None => vec!["--skip-intro".into(), "--open-campaign".into(), self.campaign.id.clone().into()],
        }
    }

    /// How far it has come, and what is next, in words.
    fn count(&self) -> String {
        if self.missions() == 0 {
            tf("Campaign progress: {count} missions", &[("count", &self.done)])
        } else {
            tf("{done} / {total} missions complete", &[("done", &self.done), ("total", &self.missions())])
        }
    }

    fn next(&self) -> String {
        match self.campaign.missions.get(self.done) {
            Some(next) => tf("Next mission: {name}", &[("name", next)]),
            None if self.missions() > 0 => t("Campaign complete").to_string(),
            None => String::new(),
        }
    }
}

/// Where the plates of `missions` stand on a road `at`.
fn plates(at: Rect, missions: usize) -> Vec<Rect> {
    let pitch = (at.width() / missions.max(1) as f32).min(PLATE.0 + 3.0);
    let gap = if pitch >= 10.0 { 3.0 } else { 1.0 };
    (0..missions).map(|k| Rect::from_min_size(pos2(at.min.x + k as f32 * pitch, at.min.y), vec2((pitch - gap).max(1.0), at.height()))).collect()
}

impl LauncherApp {
    /// The campaigns of `data`; `natural`: in a page that scrolls whole. What was asked for.
    pub(crate) fn campaigns(&mut self, ui: &mut Ui, data: &CareerData, natural: bool) -> Option<Asked> {
        if let Some(error) = &data.warning {
            ui.add(egui::Label::new(RichText::new(tf("Some campaign progress could not be loaded: {error}", &[("error", error)])).color(AMBER)).wrap());
        }
        let marches = March::all(data);
        if marches.is_empty() {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), if natural { 200.0 } else { ui.available_height().min(260.0) }), Sense::hover());
            nothing_yet(ui, area, self.posters.picture(ui.ctx(), Mode::Campaign), t("Your campaign story starts here."), t("Complete a campaign mission to add it to your service record."));
            return None;
        }
        // (As tall as shows all of them at once, where that is tall enough.)
        let count = marches.len() as f32;
        let tall = if natural { STRIP.0 + 8.0 } else { ((ui.available_height() - 6.0 - APART * (count - 1.0)) / count).clamp(STRIP.0, STRIP.1).floor() };
        let mut asked = None;
        let mut whole = |ui: &mut Ui, app: &mut Self| {
            // (Room over the first for it to rise into.)
            ui.add_space(5.0);
            ui.spacing_mut().item_spacing.y = APART;
            for march in &marches {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
                if let Some(args) = app.march(ui, rect, march) {
                    asked = Some(Asked::Play(args));
                }
            }
        };
        if natural {
            whole(ui, self);
        } else {
            let area = self.record_scroll(ui, "campaigns");
            ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| whole(ui, self));
        }
        asked
    }

    /// One campaign's strip at `rect`: what the game is to be started with, if it was pressed.
    fn march(&mut self, ui: &mut Ui, rect: Rect, march: &March) -> Option<Vec<std::ffi::OsString>> {
        let ready = !self.game_running();
        let known = march.missions() > 0;
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(("campaign", &march.campaign.id)));
        if !ready {
            ui.disable();
        }
        let ui = &mut ui;
        let next = (!march.complete()).then_some(march.done);
        let (does, glyph) = if next.is_some() { (t("BRIEFING"), Glyph::GoOn) } else { (t("OPEN"), Glyph::Look) };
        // (One of a mod that is off has nothing to open.)
        let response = ui.interact(rect, ui.id().with("strip"), if known { Sense::click() } else { Sense::focusable_noninteractive() | Sense::hover() });
        response.widget_info(|| {
            let said = [march.campaign.title.clone(), march.count(), march.next()].into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>().join(" · ");
            if known { WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), format!("{does} · {said}")) } else { WidgetInfo::labeled(WidgetType::Label, true, said) }
        });
        widgets::reveal_focus(ui, &response);
        if !ui.is_rect_visible(rect) {
            return (known && response.clicked()).then(|| march.opens(next));
        }
        // The road of its missions: which of them the pointer is on, and which it is pressed on.
        let inside = rect.shrink(3.0);
        let wide = (inside.width() * PICTURE).min(WIDEST).floor();
        let left = inside.min.x + (wide * 0.90).round();
        let right = inside.max.x - 18.0;
        let road = Rect::from_min_size(pos2(left, inside.center().y - 5.0), vec2(right - left, PLATE.1));
        let places = plates(road, march.missions());
        let mut over = None;
        let mut pressed = response.clicked().then(|| march.opens(next));
        for (k, place) in places.iter().enumerate() {
            // (By the mouse: the keys have the strip, and the game's own page for the rest.)
            let sense = if k <= march.done { Sense::CLICK } else { Sense::HOVER };
            let plate = ui.interact(place.expand2(vec2(1.5, 7.0)), ui.id().with(("mission", k)), sense);
            if plate.contains_pointer() && ui.is_enabled() {
                over = Some(k);
            }
            if plate.clicked() {
                pressed = Some(march.opens(Some(k)));
            }
            if k <= march.done {
                plate.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }
        if pressed.is_some() {
            ta_ui::sound::play(ui.ctx(), Mode::Campaign.sound());
        }
        self.paint_march(ui, rect, &response, march, &Road { places, over, left, right, wide }, (does, glyph));
        if known {
            response.on_hover_cursor(egui::CursorIcon::PointingHand).disabled_tip(t("The game is running. Close it to launch again."));
        }
        pressed
    }

    fn paint_march(&mut self, ui: &Ui, rect: Rect, response: &Response, march: &March, road: &Road, does: (&str, Glyph)) {
        let ctx = ui.ctx().clone();
        let quick = |id: Id, on: bool, takes: f32| ctx.animate_bool_with_time(id, on, if motion::reduced(&ctx) { 0.0 } else { takes });
        let framed = Framed::stand(ui, rect, response, road.over.is_some());
        let inside = framed.inside;
        let painter = ui.painter().clone();
        painter.add(metal::plate(&ctx, inside, PANEL.lerp_to_gamma(PANEL_HI, framed.hot * 0.7)));
        // The land of the mission to play next, and over it that of the one under the pointer, once that has
        // rested on it.
        let part = Rect::from_min_size(inside.min, vec2(road.wide, inside.height()));
        let looked: Vec<f32> = (0..road.places.len()).map(|k| quick(response.id.with(("look", k)), road.over == Some(k), 0.18)).collect();
        let wanted = std::iter::once(march.at()).chain(road.over.filter(|&k| k <= march.done && looked[k] >= 1.0)).filter_map(|k| march.map(k).map(str::to_string)).collect::<Vec<_>>();
        self.want_lands(&ctx, wanted);
        if let Some((picture, come)) = self.battlefield_of(&ctx, march.map(march.at()), Mode::Campaign) {
            framed.show_in(ui, response, picture, part, 0.36, framed.light(come, 0.90));
        }
        for (k, share) in looked.iter().enumerate().filter(|(k, share)| **share > 0.0 && *k != march.at() && *k <= march.done) {
            if let Some((picture, come)) = march.map(k).and_then(|map| self.stills.picture(map)) {
                framed.show_in(ui, response, picture, part, 0.36, framed.light(1.0, 0.90).gamma_multiply(share * super::posters::come(&ctx, come)));
            }
        }
        if march.missions() > 0 {
            let hot = quick(response.id.with("says"), framed.on && road.over.is_none(), 0.16);
            let stands = if march.complete() { (t("DONE"), Some(AMBER)) } else { (t("NEXT MISSION"), Some(GREEN)) };
            reels::sign(ui, inside, hot, stands, does.0, does.1);
        }
        // Over the road its seal and name, and how many of its missions are done.
        let foot = road.places.first().map_or(inside.center().y + 6.0, |place| place.min.y) - 9.0;
        let mut x = road.left;
        if let Some(side) = march.side {
            let seal = Rect::from_min_size(pos2(x, foot - 25.0), Vec2::splat(26.0));
            ta_ui::profiles::seal(&painter, seal, side);
            x = seal.max.x + 9.0;
        }
        let letters = |words: &str, size: f32, colour: Color32| widgets::galley(ui, RichText::new(words).font(display(size)).color(colour));
        let mut end = road.right;
        if march.missions() > 0 {
            let of = letters(&format!("/ {}", march.missions()), 15.0, AMBER);
            let done = letters(&march.done.to_string(), 25.0, TEXT_BRIGHT);
            end -= of.size().x;
            metal::outlined(&painter, pos2(end, foot - of.size().y + 1.0), of.clone(), AMBER);
            end -= done.size().x + 5.0;
            metal::outlined(&painter, pos2(end, foot - done.size().y + 3.0), done.clone(), if march.complete() { AMBER_BRIGHT } else { TEXT_BRIGHT });
        }
        let name = widgets::fitted_galley(ui, |size| RichText::new(&march.campaign.title).font(display(size)), 21.0, end - x - 14.0, 0.7);
        metal::outlined(&painter, pos2(x, foot - name.size().y / 2.0 - 12.0), name.clone(), CREAM.lerp_to_gamma(TEXT_BRIGHT, framed.hot));
        // The road itself.
        for (k, place) in road.places.iter().enumerate() {
            let stands = if k < march.done { Stands::Done } else if k == march.done { Stands::Next } else { Stands::Ahead };
            mission_plate(ui, *place, k, stands, march.hard.contains(&(k as u32)), motion::smooth(looked[k]));
        }
        // Under it the mission under the pointer, else what is next; and how many were won on Hard.
        let y = road.places.first().map_or(inside.center().y + 4.0, |place| place.max.y) + 8.0;
        let words = |text: &str, colour: Color32| widgets::galley(ui, RichText::new(text).font(body(13.0)).color(colour));
        let mut end = road.right;
        if march.counted > 0 || !march.hard.is_empty() {
            let won = words(&tf("{wins} verified victories · {hard} on Hard", &[("wins", &march.counted), ("hard", &march.hard.len())]), STEEL);
            if won.size().x < (road.right - road.left) * 0.5 {
                end -= won.size().x;
                painter.galley(pos2(end, y), won, STEEL);
                end -= 16.0;
            }
        }
        let (said, colour) = match road.over {
            Some(k) => {
                let stands = if k < march.done { t("DONE") } else if k == march.done { t("NEXT") } else { t("LOCKED") };
                (format!("{} · {stands}", march.campaign.missions[k]), if k <= march.done { AMBER_BRIGHT } else { STEEL })
            }
            None if march.missions() == 0 => (march.count(), TEXT),
            None => (march.next(), if march.complete() { AMBER } else { TEXT }),
        };
        let said = widgets::fitted_galley(ui, |size| RichText::new(&said).font(body(size)), 13.0, end - road.left, 0.8);
        painter.galley(pos2(road.left, y), said.clone(), colour);
        framed.frame(ui, response, false);
        widgets::focus_ring(ui, response, framed.at);
    }
}

/// How a campaign's strip is laid out, and which mission's plate the pointer is on.
struct Road {
    places: Vec<Rect>,
    over: Option<usize>,
    left: f32,
    right: f32,
    /// How wide the picture is.
    wide: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    Done,
    Next,
    Ahead,
}

/// A mission's plate on the road, `hot` as far as the pointer is on it.
fn mission_plate(ui: &Ui, rect: Rect, mission: usize, stands: Stands, hard: bool, hot: f32) {
    let painter = ui.painter();
    let rect = rect.translate(vec2(0.0, -2.0 * hot));
    let ink = match stands {
        Stands::Done => {
            painter.add(metal::slab(ui.ctx(), rect, metal::Slab::Brass, hot, false));
            metal::Slab::Brass.text(hot)
        }
        Stands::Next => {
            painter.add(metal::well(rect, AMBER_DEEP));
            painter.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.5, AMBER.lerp_to_gamma(AMBER_BRIGHT, hot)), StrokeKind::Inside);
            AMBER_BRIGHT
        }
        Stands::Ahead => {
            painter.add(metal::well(rect, INSET));
            painter.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0, LINE.lerp_to_gamma(STEEL, hot)), StrokeKind::Inside);
            STEEL_DIM.lerp_to_gamma(STEEL, hot)
        }
    };
    if rect.width() >= NUMBERED {
        let number = widgets::galley(ui, RichText::new((mission + 1).to_string()).font(strong(if rect.width() >= 19.0 { 11.0 } else { 9.5 })).color(ink));
        painter.galley(rect.center() - number.size() / 2.0, number, ink);
    }
    if hard {
        let star = pos2(rect.center().x, rect.min.y);
        let points = |reach: f32| (0..10).map(|k| {
            let (sin, cos) = (std::f32::consts::PI * k as f32 / 5.0).sin_cos();
            star + vec2(sin, -cos) * reach * if k % 2 == 0 { 1.0 } else { 0.42 }
        }).collect::<Vec<_>>();
        // (Not convex: drawn as its five points round its middle.)
        for (reach, colour) in [(6.4, INSET), (4.9, TEXT_BRIGHT)] {
            let ring = points(reach);
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(star, colour);
            for point in &ring {
                mesh.colored_vertex(*point, colour);
            }
            for k in 0..10u32 {
                mesh.add_triangle(0, 1 + k, 1 + (k + 1) % 10);
            }
            painter.add(Shape::mesh(mesh));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> CareerData {
        let mut data = CareerData::default();
        data.campaigns = vec![
            CampaignSummary { id: "arm campaign".into(), title: "Arm Campaign".into(), missions: (1..=25).map(|k| format!("{k}: Mission")).collect(), maps: (1..=25).map(|k| format!("AC{k:02}")).collect() },
            CampaignSummary { id: "core campaign".into(), title: "Core Campaign".into(), missions: (1..=3).map(|k| format!("{k}: Mission")).collect(), maps: (1..=3).map(|k| format!("CC{k:02}")).collect() },
        ];
        data.progress.completed.insert("arm campaign".into(), 11);
        data.progress.completed.insert("core campaign".into(), 9);
        data.progress.completed.insert("a mod's".into(), 4);
        data.career.hard_completed.insert("arm campaign".into(), vec![0, 3]);
        data.career.campaign_completed.insert("arm campaign".into(), vec![0, 1, 3]);
        data
    }

    /// Each campaign stands where its record has it: the next mission's land and briefing, or, done, its last
    /// one's and its page; what only the record knows of is said, and opens nothing.
    #[test]
    fn a_campaign_goes_on_where_it_stands() {
        let marches = March::all(&record());
        assert_eq!(marches.iter().map(|march| march.campaign.id.as_str()).collect::<Vec<_>>(), ["arm campaign", "core campaign", "a mod's"]);
        let words = |args: Vec<std::ffi::OsString>| args.iter().map(|word| word.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        let arm = &marches[0];
        assert_eq!((arm.side, arm.done, arm.complete(), arm.map(arm.at())), (Some(Allegiance::Arm), 11, false, Some("AC12")));
        assert_eq!(arm.next(), "Next mission: 12: Mission");
        assert_eq!(words(arm.opens(Some(arm.done))), "--skip-intro --open-campaign --mission arm campaign:11");
        let core = &marches[1];
        assert_eq!((core.done, core.complete(), core.map(core.at())), (3, true, Some("CC03")), "no more than it has");
        assert_eq!(words(core.opens(None)), "--skip-intro --open-campaign core campaign");
        let gone = &marches[2];
        assert_eq!((gone.side, gone.missions(), gone.complete(), gone.map(gone.at())), (None, 0, false, None));
        assert_eq!((gone.count().as_str(), gone.next().as_str()), ("Campaign progress: 4 missions", ""));
    }

    /// The plates of a campaign stand side by side on its road, however many they are.
    #[test]
    fn the_road_holds_every_mission() {
        for (width, missions) in [(560.0, 25), (420.0, 25), (560.0, 3), (420.0, 120)] {
            let road = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, PLATE.1));
            let places = plates(road, missions);
            assert_eq!(places.len(), missions);
            assert!(places.iter().all(|place| road.expand(0.1).contains_rect(*place) && place.width() >= 1.0), "{width} {missions}");
            assert!(places.windows(2).all(|pair| pair[0].max.x < pair[1].min.x));
            assert!(places.iter().all(|place| place.width() <= PLATE.0));
        }
        assert!(plates(Rect::from_min_size(pos2(0.0, 0.0), vec2(420.0, 21.0)), 25)[0].width() >= NUMBERED - 1.0);
        assert!(plates(Rect::NOTHING, 0).is_empty());
    }
}
