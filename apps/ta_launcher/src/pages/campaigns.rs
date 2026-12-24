//! The campaigns of a career, the Profile page's CAMPAIGN: a bay each with the land of the mission to play next, its name,
//! and its missions, a numbered light each, lit as far as the commander has come and starred where one was won on Hard.
//! Beside them the chosen campaign's next mission: its land large, its name, and its briefing. The pointer on a mission's
//! light shows that one there, a press keeps it. In a page with no room beside the list a press opens the briefing.

use std::cell::RefCell;

use egui::{Color32, Id, Rect, Response, RichText, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::profiles::Allegiance;
use ta_ui::i18n::{n, t, tf};
use ta_ui::profiles::{CampaignSummary, CareerData, campaign_side};
use ta_ui::steel::{Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::metal;

use super::deck::{self, Mode};
use super::plate::Asked;
use super::service::{land_name, nothing_yet};
use crate::app::LauncherApp;
use crate::battles::NextMission;
use crate::foundry;
use crate::library::screen::{self, Screen, Stand, by, lettered};
use crate::library::{self, Fact};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How tall a campaign's bay is at least and at most, in a small window and in a large one.
const LEAST: (f32, f32) = (78.0, 94.0);
const MOST: (f32, f32) = (108.0, 136.0);
/// How wide the picture is by a bay's height, and how much of its width it may take.
const PICTURE: f32 = 1.55;
const PART: f32 = 0.30;
/// A mission's light: how wide at most, how tall, and from how wide its number is on it.
const LIGHT: (f32, f32) = (27.0, 19.0);
const NUMBERED: f32 = 14.5;

/// Which campaign is told of beside the list, by its id, and which of its missions (None: the next).
#[derive(Default)]
pub(crate) struct Marches {
    chosen: Option<(String, Option<usize>)>,
    /// The mission whose light was looked at last, as long as the pointer is over that campaign.
    over: Option<(String, usize)>,
}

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

    /// Where `mission` stands: won, to be played next, or not reached yet.
    fn stands(&self, mission: usize) -> &'static str {
        if mission < self.done { n("DONE") } else if mission == self.done { n("NEXT MISSION") } else { n("LOCKED") }
    }

    /// What a press on it in a narrow page is for.
    fn does(&self) -> &'static str {
        if self.complete() { n("OPEN") } else { n("BRIEFING") }
    }

    /// Its victories that count for the achievements, and those on Hard.
    fn won(&self) -> String {
        tf("{wins} verified victories · {hard} on Hard", &[("wins", &self.counted), ("hard", &self.hard.len())])
    }

    fn facts(&self) -> Vec<Fact<'static>> {
        let all = self.missions();
        if all == 0 {
            return vec![Fact::new(n("MISSIONS DONE"), self.done.to_string())];
        }
        let of = |count: usize| (format!("{count} / {all}"), count.min(all) as f32 / all as f32);
        [(n("MISSIONS DONE"), of(self.done)), (n("WON ON HARD"), of(self.hard.len())), (n("COUNTED VICTORIES"), of(self.counted))]
            .into_iter().map(|(caption, (value, share))| Fact::new(caption, value).scale(0.0, share)).collect()
    }
}

/// Where the lights of `missions` stand on a road `at`.
fn lights(at: Rect, missions: usize) -> Vec<Rect> {
    let pitch = (at.width() / missions.max(1) as f32).min(LIGHT.0 + 3.0);
    let gap = if pitch >= 10.0 { 3.0 } else { 1.0 };
    (0..missions).map(|k| Rect::from_min_size(pos2(at.min.x + k as f32 * pitch, at.min.y), vec2((pitch - gap).max(1.0), at.height()))).collect()
}

/// A mission's name without the number before it ("12: The Pass" is told as mission 12).
fn plain(name: &str) -> &str {
    name.split_once(':').filter(|(number, rest)| !rest.trim().is_empty() && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())).map_or(name, |(_, rest)| rest.trim())
}

/// The campaign told of before any is chosen: the first the commander is on, else the first there is to begin.
fn first(marches: &[March]) -> usize {
    let on = |begun: bool| marches.iter().position(|march| march.missions() > 0 && !march.complete() && (march.done > 0 || !begun));
    on(true).or_else(|| on(false)).unwrap_or(0)
}

/// What was done with the campaigns' bays in a frame: the one pressed, and which of its missions; the light looked at.
#[derive(Default)]
struct Touched {
    pressed: Option<(usize, Option<usize>)>,
    over: Option<(usize, usize)>,
    /// The campaign the pointer is on.
    on: Option<usize>,
}

impl LauncherApp {
    /// The campaigns of `data` on the `list`'s screen, the chosen one where that `stand`s. What was asked for.
    pub(crate) fn campaigns(&mut self, ui: &mut Ui, data: &CareerData, list: &Screen, stand: Option<&Stand>) -> Option<Asked> {
        let mut list = *list;
        if let Some(error) = &data.warning {
            screen::noted(ui, &mut list, &tf("Some campaign progress could not be loaded: {error}", &[("error", error)]), WARN);
        }
        let marches = March::all(data);
        if marches.is_empty() {
            list.glass(ui);
            nothing_yet(ui, list.path, self.posters.picture(ui.ctx(), Mode::Campaign), t("Your campaign story starts here."), t("Complete a campaign mission to add it to your service record."));
            list.steel(ui, |_| {});
            if let Some(stand) = stand { stand.unlit(ui); }
            return None;
        }
        let place = |id: &str| marches.iter().position(|march| march.campaign.id == id);
        let chosen = self.marches.chosen.as_ref().and_then(|(id, mission)| place(id).map(|at| (at, *mission))).unwrap_or_else(|| (first(&marches), None));
        let touched = self.march_bays(ui, &marches, stand.map(|_| chosen.0), &list);
        if let Some((at, mission)) = touched.pressed {
            let march = &marches[at];
            if stand.is_none() {
                ta_ui::sound::play(ui.ctx(), Mode::Campaign.sound());
                return Some(Asked::Play(march.opens(mission.or((!march.complete()).then_some(march.done)))));
            }
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            self.marches.chosen = Some((march.campaign.id.clone(), mission));
        }
        // (From one light to the next there is told of the last one looked at, not of the chosen one in between.)
        let kept = self.marches.over.take().and_then(|(id, mission)| place(&id).map(|at| (at, mission))).filter(|(at, _)| touched.on == Some(*at));
        let over = touched.over.or(kept);
        self.marches.over = over.map(|(at, mission)| (marches[at].campaign.id.clone(), mission));
        let stand = stand?;
        let chosen = self.marches.chosen.as_ref().and_then(|(id, mission)| place(id).map(|at| (at, *mission))).unwrap_or(chosen);
        let (at, mission) = over.map_or(chosen, |(at, mission)| (at, Some(mission)));
        self.told_march(ui, &marches[at], mission, stand)
    }

    /// The bays of the campaigns, the `chosen` one told of beside them (None: nothing stands there, and a press opens a
    /// briefing).
    fn march_bays(&mut self, ui: &mut Ui, marches: &[March], chosen: Option<usize>, screen: &Screen) -> Touched {
        let weight = screen.weight;
        let high = (screen.view().height() / marches.len() as f32).clamp(by(weight, LEAST.0, LEAST.1), by(weight, MOST.0, MOST.1)).floor();
        let layout = library::bays(screen, &[marches.len()], |width| library::rows(width, high));
        let reveal = self.capture_scroll.map(|offset| ((offset / high) as usize).min(marches.len() - 1));
        let ready = !self.game_running();
        let touched = RefCell::new(Touched::default());
        let wanted = RefCell::new(Vec::new());
        let this = &*self;
        library::grid(ui, Id::new("campaign_list"), screen, marches.len(), layout, reveal, |ui, at, rect| {
            let march = &marches[at];
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(("campaign", &march.campaign.id)));
            let known = march.missions() > 0;
            // (Pressed to be told of beside the list; with nothing there, for its briefing: one of a mod that is off has none.)
            let opens = chosen.is_none();
            if opens && !ready { ui.disable(); }
            let ui = &mut ui;
            let sense = if known || !opens { Sense::click() } else { Sense::focusable_noninteractive() | Sense::hover() };
            let response = ui.interact(rect, Id::new(("campaign_bay", &march.campaign.id)), sense);
            response.widget_info(|| {
                let said = [march.campaign.title.clone(), march.count(), march.next()].into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>().join(" · ");
                match (opens, known) {
                    (true, true) => WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), format!("{} · {said}", t(march.does()))),
                    (true, false) => WidgetInfo::labeled(WidgetType::Label, true, said),
                    (false, _) => WidgetInfo::selected(WidgetType::SelectableLabel, true, chosen == Some(at), said),
                }
            });
            widgets::reveal_focus(ui, &response);
            let seen = ui.is_rect_visible(rect);
            if seen { wanted.borrow_mut().extend(march.map(march.at()).map(str::to_string)); }
            let bay = MarchBay::of(rect, march, weight);
            let mut touched = touched.borrow_mut();
            if response.clicked() { touched.pressed = Some((at, None)); }
            if response.contains_pointer() { touched.on = Some(at); }
            for (k, light) in bay.lights.iter().enumerate().filter(|_| seen) {
                // (By the mouse: the keys have the bay, and the game's own page for the rest.)
                let presses = k <= march.done || !opens;
                let light = ui.interact(light.expand2(vec2(1.5, 6.0)), response.id.with(("mission", k)), if presses { Sense::CLICK } else { Sense::HOVER });
                if light.contains_pointer() && ui.is_enabled() { (touched.over, touched.on) = (Some((at, k)), Some(at)); }
                if light.clicked() { touched.pressed = Some((at, Some(k))); }
                if presses { light.on_hover_cursor(egui::CursorIcon::PointingHand); }
            }
            let over = touched.over.filter(|(over, _)| *over == at).map(|(_, k)| k);
            drop(touched);
            if seen { this.paint_march(ui, &response, march, &bay, over, chosen == Some(at), weight); }
            let response = response.on_hover_cursor(if known || !opens { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default });
            if opens { response.disabled_tip(t("The game is running. Close it to launch again.")) } else { response }
        });
        self.want_lands(ui.ctx(), wanted.into_inner());
        touched.into_inner()
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_march(&self, ui: &Ui, response: &Response, march: &March, bay: &MarchBay, over: Option<usize>, chosen: bool, weight: f32) {
        let (ctx, painter) = (ui.ctx(), ui.painter());
        let hot = screen::heat(ui, response).max(if over.is_some() { 1.0 } else { 0.0 });
        let on = if chosen { 1.0 } else { 0.35 * hot };
        painter.add(screen::wash(response.rect.with_min_x(bay.picture.max.x), on));
        // The land of the mission to play next.
        painter.rect_filled(bay.picture, 0.0, INSET);
        if let Some((picture, come)) = self.battlefield_of(ctx, march.map(march.at()), Mode::Campaign) {
            let lit = egui::lerp(0.82..=1.0, hot.max(if chosen { 1.0 } else { 0.0 }));
            painter.image(picture.id(), bay.picture, deck::window(picture.size_vec2(), bay.picture, 0.94 - 0.03 * hot, Vec2::ZERO), Color32::from_gray((255.0 * come * lit) as u8));
        }
        painter.add(metal::shade_inside(bay.picture, 12.0 * weight, 0.75));
        // Its seal and its name, and how many of its missions are done.
        let mut left = bay.left;
        if let Some(side) = march.side {
            let seal = Rect::from_center_size(pos2(left + bay.name.span() / 2.0, bay.name.center()), Vec2::splat(bay.name.span()));
            ta_ui::profiles::seal(painter, seal, side);
            left = seal.max.x + by(weight, 8.0, 11.0);
        }
        let ink = CREAM.lerp_to_gamma(TEXT_BRIGHT, hot.max(if chosen { 1.0 } else { 0.0 }));
        let mut right = bay.right;
        if march.missions() > 0 {
            let all = widgets::galley(ui, RichText::new(format!("/ {}", march.missions())).font(value(by(weight, 14.0, 16.5))));
            let done = widgets::galley(ui, RichText::new(march.done.to_string()).font(display(by(weight, 21.0, 27.0))));
            right -= all.size().x;
            let foot = bay.name.max - 1.0;
            painter.galley_with_override_text_color(screen::standing_on(&all, right, foot), all, STEEL);
            right -= done.size().x + 5.0;
            metal::embossed(painter, screen::standing_on(&done, right, foot), done, if march.complete() { LIVE_BRIGHT } else { TEXT_BRIGHT });
        }
        let name = widgets::fitted_galley(ui, |size| RichText::new(march.campaign.title.to_uppercase()).font(display(size)), by(weight, 17.0, 21.0), (right - left - 14.0).max(1.0), 0.62);
        lettered(ui, screen::level_with(&name, left, bay.name.center()), name, ink);
        // Its missions.
        let mut works = Works::new(ctx, 1.0);
        for (k, light) in bay.lights.iter().enumerate() {
            // (The next to play is half alight.)
            works.one_lamp(*light, if k < march.done { 1.0 } else if k == march.done { 0.42 } else { 0.0 }, Lamp::Green);
            if over == Some(k) { works.border(light.expand(1.5), *light, CREAM_BRIGHT, CREAM_BRIGHT); }
        }
        painter.add(works.done());
        for (k, light) in bay.lights.iter().enumerate() {
            if light.width() >= NUMBERED {
                let ink = if k < march.done { ON_LIVE } else if k == march.done { CREAM_BRIGHT } else { STEEL_DIM };
                let number = widgets::galley(ui, RichText::new((k + 1).to_string()).font(strong(if light.width() >= 19.0 { 11.5 } else { 9.5 })));
                painter.galley_with_override_text_color(light.center() - number.size() / 2.0, number, ink);
            }
            // (Won on Hard.)
            if march.hard.contains(&(k as u32)) { library::star(painter, pos2(light.center().x, light.min.y - 2.0), 4.2, TEXT_BRIGHT); }
        }
        // Under them the mission under the pointer, else what is next; and how many were won on Hard.
        let size = by(weight, 12.4, 13.6);
        let mut end = bay.right;
        if march.counted > 0 || !march.hard.is_empty() {
            let won = widgets::galley(ui, RichText::new(march.won()).font(body(size)));
            if won.size().x < (bay.right - bay.left) * 0.5 {
                end -= won.size().x;
                painter.galley_with_override_text_color(screen::level_with(&won, end, bay.says), won, STEEL);
                end -= 16.0;
            }
        }
        let (said, ink) = match over {
            Some(k) => (format!("{} · {}", march.campaign.missions[k], t(march.stands(k))), if k <= march.done { CREAM_BRIGHT } else { STEEL }),
            None if march.missions() == 0 => (march.count(), TEXT),
            None => (march.next(), if march.complete() { CREAM } else { TEXT }),
        };
        let said = widgets::fitted_galley(ui, |size| RichText::new(&said).font(body(size)), size, (end - bay.left).max(1.0), 0.8);
        painter.galley_with_override_text_color(screen::level_with(&said, bay.left, bay.says), said, ink);
        widgets::focus_ring(ui, response, response.rect.shrink(4.0));
    }

    /// A `mission` of the campaign where it `stand`s (None: its next, or its last): its land, what there is to say of it, its
    /// briefing.
    fn told_march(&mut self, ui: &mut Ui, march: &March, mission: Option<usize>, stand: &Stand) -> Option<Asked> {
        let (weight, known) = (stand.screen.weight, march.missions() > 0);
        let at = mission.unwrap_or(march.at());
        let open = known && at <= march.done;
        let map = march.map(at).filter(|_| open).map(str::to_string);
        self.want_lands(ui.ctx(), map.clone());
        let named = march.campaign.missions.get(at).map_or(march.campaign.title.as_str(), |name| plain(name)).to_string();
        let asked = RefCell::new(None);
        let this = RefCell::new(&mut *self);
        let land = |ui: &mut Ui, rect: Rect| {
            let this = this.borrow();
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, INSET);
            let stance = foundry::follows(ui, Id::new("mission_land"), rect, rect);
            if let Some((picture, come)) = map.as_deref().and_then(|map| this.battlefield_of(ui.ctx(), Some(map), Mode::Campaign)) {
                let lean = vec2(-stance.right / 0.44, -stance.down / 0.30) * 0.7;
                painter.image(picture.id(), rect, deck::window(picture.size_vec2(), rect, 0.92, lean), Color32::from_gray((255.0 * come) as u8));
            }
            land_name(ui, rect, weight, &named, Id::new("mission_land_name"));
            if known { library::ribbon(ui, rect, t(march.stands(at))); }
        };
        let words = |ui: &mut Ui| {
            if let Some((main, _)) = stand.among(ui) && let Some(play) = this.borrow().briefing_button(ui, main, march, mission) {
                *asked.borrow_mut() = Some(play);
            }
            ui.add(egui::Label::new(RichText::new(march.campaign.title.to_uppercase()).font(strong(by(weight, 14.0, 16.0))).color(CREAM)).wrap());
            if known {
                let number = tf("MISSION {n} OF {total}", &[("n", &(at + 1)), ("total", &march.missions())]);
                ui.label(RichText::new(number).font(label(by(weight, 11.4, 12.4))).color(STEEL));
            }
            ui.add_space(by(weight, 1.0, 4.0));
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                library::facts(ui, &march.facts());
            });
            if march.hard.contains(&(at as u32)) {
                ui.label(RichText::new(t("You have won this mission on Hard.")).font(body(by(weight, 12.6, 14.0))).color(TEXT));
            }
        };
        stand.show(ui, Id::new(("campaign_told", &march.campaign.id, at)), None, land, words);
        let mut asked = asked.into_inner();
        if let Some((main, _)) = stand.hung {
            asked = asked.or(self.briefing_button(ui, main, march, mission));
        }
        asked
    }

    /// The briefing of the campaign's `mission` (None: the next; of one won to its end, the campaign's own page) at `rect`.
    fn briefing_button(&self, ui: &mut Ui, rect: Rect, march: &March, mission: Option<usize>) -> Option<Asked> {
        let mission = mission.or((!march.complete()).then_some(march.done));
        let why_not = if march.missions() == 0 {
            Some(t("The mod this campaign is from is turned off."))
        } else if mission.is_some_and(|k| k > march.done) {
            Some(t("Win the missions before this one first."))
        } else {
            self.game_running().then(|| t("The game is running. Close it to launch again."))
        };
        let words = if mission.is_some() { n("BRIEFING") } else { n("OPEN") };
        screen::placed(ui, Id::new("campaign_briefing"), rect, |ui| {
            let button = ui.add_enabled(why_not.is_none(), ActionButton::primary(words).great(false).size(rect.width(), rect.height()));
            let button = match (why_not, mission) {
                (Some(why), _) => button.disabled_tip(why),
                (None, Some(_)) => button.hover_tip(t("Open this mission's briefing in the game")),
                (None, None) => button.hover_tip(t("Open this campaign in the game, to play any of its missions again")),
            };
            button.clicked().then(|| {
                ta_ui::sound::play(ui.ctx(), Mode::Campaign.sound());
                Asked::Play(march.opens(mission))
            })
        })
    }
}

/// Where the parts of a campaign's bay stand.
struct MarchBay {
    picture: Rect,
    left: f32,
    right: f32,
    /// The heights its name stands between, and the middle of the line under its missions.
    name: egui::Rangef,
    lights: Vec<Rect>,
    says: f32,
}

impl MarchBay {
    fn of(rect: Rect, march: &March, weight: f32) -> Self {
        let picture = rect.with_max_x(rect.min.x + (rect.height() * PICTURE).min(rect.width() * PART).round());
        let (left, right) = (picture.max.x + by(weight, 12.0, 18.0), rect.max.x - by(weight, 12.0, 18.0));
        let (name, says) = (by(weight, 22.0, 27.0), by(weight, 16.0, 18.0));
        // (As much air between them as there is, not more than keeps them together.)
        let air = ((rect.height() - name - LIGHT.1 - says) / 4.0).clamp(3.0, 13.0);
        let top = rect.center().y - (name + LIGHT.1 + says + 2.0 * air) / 2.0;
        let road = Rect::from_min_size(pos2(left, (top + name + air).round()), vec2(right - left, LIGHT.1));
        Self { picture, left, right, name: egui::Rangef::new(top, top + name), lights: lights(road, march.missions()), says: road.max.y + air + says / 2.0 }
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

    /// The lights of a campaign's missions stand side by side on its road, however many they are.
    #[test]
    fn the_road_holds_every_mission() {
        for (width, missions) in [(560.0, 25), (420.0, 25), (560.0, 3), (420.0, 120)] {
            let road = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, LIGHT.1));
            let places = lights(road, missions);
            assert_eq!(places.len(), missions);
            assert!(places.iter().all(|place| road.expand(0.1).contains_rect(*place) && place.width() >= 1.0), "{width} {missions}");
            assert!(places.windows(2).all(|pair| pair[0].max.x < pair[1].min.x));
            assert!(places.iter().all(|place| place.width() <= LIGHT.0));
        }
        assert!(lights(Rect::from_min_size(pos2(0.0, 0.0), vec2(440.0, 21.0)), 25)[0].width() >= NUMBERED, "numbered beside the picture of a small window");
        assert!(lights(Rect::NOTHING, 0).is_empty());
    }

    /// A bay's parts stand under each other, all within it, at the least it is tall and at the most.
    #[test]
    fn a_campaigns_bay_holds_its_parts() {
        let marches = March::all(&record());
        for (weight, width) in [(0.62, 420.0), (0.62, 640.0), (1.0, 752.0), (1.0, 1200.0)] {
            for high in [by(weight, LEAST.0, LEAST.1), by(weight, MOST.0, MOST.1)] {
                let rect = Rect::from_min_size(pos2(30.0, 40.0), vec2(width, high));
                let bay = MarchBay::of(rect, &marches[0], weight);
                let light = bay.lights[0];
                assert!(rect.contains_rect(bay.picture) && rect.contains_rect(light) && bay.picture.width() <= PART * width + 1.0);
                assert!(rect.min.y <= bay.name.min + 0.5 && bay.name.max < light.min.y && light.max.y < bay.says && bay.says + 7.0 <= rect.max.y, "{weight} {width}x{high}: {:?} {light:?} {}", bay.name, bay.says);
                assert!(bay.lights.last().unwrap().max.x <= bay.right + 0.5);
            }
        }
    }

    /// Before any is chosen there is told of the campaign the commander is on; a mission's number is told apart from its name.
    #[test]
    fn the_campaign_under_way_is_told_of_first() {
        let mut data = record();
        assert_eq!(first(&March::all(&data)), 0);
        data.progress.completed.insert("arm campaign".into(), 25);
        data.progress.completed.insert("core campaign".into(), 1);
        assert_eq!(first(&March::all(&data)), 1);
        assert_eq!((plain("12: The Pass"), plain("The Pass"), plain("Two: The Pass"), plain("7:")), ("The Pass", "The Pass", "Two: The Pass", "7:"));
    }
}
