//! The Scenarios page: battles set up in advance, each with a goal of its own (see
//! `scenario.rs`): the list with the ground each is fought on and the medals won on it, the
//! chosen one's ground on the sand table over its briefing, and its card: what it asks, its
//! difficulties by the medals they earn, and the way in.

use egui::{Color32, Rect, RichText, Sense, Stroke, pos2, vec2};
use ta_ui::i18n::{n, t, td, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::scroll::{self, Behind};
use ta_ui::widgets as w;

use super::{Menu, MenuAction, Page};
use crate::page_fit::PageFit;
use crate::palette::team_color;
use crate::scenario::{Entry, GoalSpec, Ground, Kind, Origin, Scenario, difficulty_key, words};
use crate::setup::Assets;
use crate::theme::*;

/// The page's columns: the list's width, the card's, the gap between two, and how tall they stand
/// at the least and at the most.
const LIST: f32 = 296.0;
const CARD: f32 = 306.0;
/// START SCENARIO across the card's foot. (A little lower than a mission's: long as it is in most languages, its letters are
/// as large as its width lets them be, and on a higher one Polish was cut short.)
pub(crate) const START: egui::Vec2 = vec2(CARD, 50.0);
const GAP: f32 = 24.0;
const BODY: (f32, f32) = (480.0, 760.0);
/// A row of the list, its ground's picture in it.
const ROW: f32 = 48.0;
/// The least the ground is given, a long briefing scrolling under it.
const GROUND: f32 = 250.0;
/// A side's marker on the map.
const MARKER: f32 = 11.0;

fn clock(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// What a difficulty's medal says in a scenario's records: its best time (the fastest win, or an
/// endless siege's longest stand: those are never won), that it was won for a win without one,
/// nothing for a difficulty not won or held out on (its medal's socket is empty).
fn difficulty_record(won: bool, best: Option<u32>) -> Option<String> {
    match (won, best) {
        (_, Some(best)) => Some(clock(best)),
        (true, None) => Some(t("WON").to_string()),
        (false, None) => None,
    }
}

/// What a scenario's time of day comes to, for its card: night if it reaches the dark hours,
/// else dusk or dawn (none by day).
fn time_tag(time: &crate::stage::Hours) -> Option<&'static str> {
    let hours: Vec<f32> = match time {
        crate::stage::Hours::At(h) => vec![*h],
        crate::stage::Hours::Keys(keys) => keys.iter().map(|k| k[1]).collect(),
    };
    let hours: Vec<f32> = hours.iter().map(|h| h.rem_euclid(24.0)).collect();
    if hours.iter().any(|&h| !(5.5..20.0).contains(&h)) {
        Some("NIGHT")
    } else if hours.iter().any(|&h| h >= 17.0) {
        Some("DUSK")
    } else if hours.iter().any(|&h| h < 8.0) {
        Some("DAWN")
    } else {
        None
    }
}

/// The heading of the scenarios from `origin` on the page, and its colour: TA Reborn's own, the
/// player's, a mod's (by the mod's name, in the player's language when the mod translates it).
fn origin_heading(origin: &Origin) -> (String, Color32) {
    match origin {
        Origin::BuiltIn => (ta_ui::i18n::upper(t(ta_data::map::Origin::Reborn.name())), crate::map_list::color(ta_data::map::Origin::Reborn)),
        Origin::Own => (t("YOUR OWN").to_string(), CREAM),
        Origin::Mod { name, .. } => (ta_ui::i18n::upper(ta_ui::i18n::td(name)), crate::map_list::color(ta_data::map::Origin::Mod)),
    }
}

/// What a goal asks, in words, before the battle (`several` enemies: their Commanders).
fn goal_text(g: &GoalSpec, assets: &Assets, endless: bool, several: bool) -> String {
    let unit = |name: &str| assets.types.id(name).map_or(name.to_string(), |t| {
        let def = &assets.types.get(t).def;
        if def.display_name.trim().is_empty() { name.to_string() } else { td(def.display_name.trim()).trim().to_string() }
    });
    match g {
        GoalSpec::Survive { survive } => tf("Survive for {time}", &[("time", &clock(*survive))]),
        GoalSpec::Hold { seconds, .. } => tf("Hold the marked ground for {time} in all", &[("time", &clock(*seconds))]),
        GoalSpec::EnemyHolds { seconds, .. } => tf("The enemy holds it for {time} in all", &[("time", &clock(*seconds))]),
        GoalSpec::Reach { unit: which, .. } => match which.as_deref() {
            Some(u) if u.eq_ignore_ascii_case("commander") => t("Get your Commander to the marked point").into(),
            Some(u) => tf("Get a {unit} to the marked point", &[("unit", &unit(u))]),
            None => t("Get a unit to the marked point").into(),
        },
        GoalSpec::Destroy { destroy } => match destroy.to_ascii_lowercase().as_str() {
            "commander" if several => t("Destroy the enemy Commanders").into(),
            "commander" => t("Destroy the enemy Commander").into(),
            "everything" => t("Destroy every enemy unit").into(),
            "army" => t("Destroy the enemy's army").into(),
            _ => tf("Destroy every {unit}", &[("unit", &unit(destroy))]),
        },
        GoalSpec::Metal { metal } => tf("Make {metal} metal first", &[("metal", metal)]),
        GoalSpec::EnemyMetal { enemy_metal } => tf("The enemy makes {metal} metal first", &[("metal", enemy_metal)]),
        GoalSpec::Time { time } => tf("{time} go by", &[("time", &clock(*time))]),
        GoalSpec::Lose { lose } => match lose.to_ascii_lowercase().as_str() {
            "commander" if endless => t("Your Commander is destroyed").into(),
            "commander" => t("Your Commander is destroyed").into(),
            "everything" => t("You lose everything").into(),
            _ => tf("You lose a {unit}", &[("unit", &unit(lose))]),
        },
    }
}

impl Menu {
    /// Opens the page (the scenarios are read again: new files in the folder show up).
    pub fn open_scenarios(&mut self, assets: &Assets) {
        (self.scenarios, self.scenarios_unread) = crate::scenario::catalogue_and_unread(assets);
        self.scenario_selected = self.scenario_selected.min(self.scenarios.len().saturating_sub(1));
        self.page = Page::Scenarios;
    }

    /// Chooses the scenario `id` on the page, its row brought into view, and the player's side in it
    /// where one is given.
    pub fn select_scenario(&mut self, id: &str, side: Option<&str>) {
        if let Some(i) = self.scenarios.iter().position(|e| e.scenario.id.eq_ignore_ascii_case(id)) {
            self.scenario_selected = i;
            self.reveal = true;
        }
        if let Some(side) = side {
            self.scenario_side = side.to_string();
        }
    }

    pub(super) fn scenarios_page(&mut self, ui: &mut egui::Ui, assets: &Assets, progress: &ta_config::CampaignProgress) -> MenuAction {
        let mut action = MenuAction::None;
        let ctx = ui.ctx().clone();
        // As tall as the screen leaves it: the ground is given what the words under it leave.
        let fit = PageFit::new(&ctx, "scenarios", BODY);
        let page = Panel::new("SCENARIOS").subtitle("BATTLES SET UP IN ADVANCE, EACH WITH A GOAL OF ITS OWN").width(fit.width).exit(Exit::Back);
        let reveal = std::mem::take(&mut self.reveal);
        let response = panel::page(&ctx, "scenarios", page, |ui| {
            let top = ui.cursor().top();
            let foot = top + fit.body;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(LIST);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    self.scenario_list(ui, assets, progress, &fit, foot, reveal);
                });
                let Some(entry) = self.scenarios.get(self.scenario_selected) else { return };
                // (As it is on the player's side: its words, its goals, its map.)
                let side = entry.side(&self.scenario_side).to_string();
                let entry = entry.played_as(&side, &assets.data);
                let middle = ui.available_width() - GAP - CARD;
                ui.vertical(|ui| {
                    ui.set_width(middle);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    scenario_ground(ui, assets, &entry, foot);
                });
                ui.vertical(|ui| {
                    ui.set_width(CARD);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if self.scenario_card(ui, assets, &entry, progress, &fit, foot) {
                        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        // (From the file as it is written, for the side on the card.)
                        let side = entry.side(&self.scenario_side);
                        match self.scenarios[self.scenario_selected].scenario.setup(&entry.source, side, self.scenario_difficulty, assets, self.seed ^ 0x5CE7) {
                            Ok(setup) => action = MenuAction::Start(setup),
                            Err(e) => {
                                log::warn!("scenario {}: {e:#}", entry.scenario.id);
                                self.failure = Some((ta_ui::i18n::n("SCENARIO NOT STARTED"), tf("The scenario could not start: {error}", &[("error", &format!("{e:#}"))])));
                            }
                        }
                    }
                });
            });
            ui.min_rect().bottom().max(foot) - top
        });
        fit.drawn(&ctx, response.rect.height(), response.inner);
        if response.exit {
            self.page = Page::Title;
        }
        action
    }

    /// The scenarios, down to `foot`: the ground each is fought on, what kind of battle it is and
    /// the medals won on it; and where the player's own go.
    fn scenario_list(&mut self, ui: &mut egui::Ui, assets: &Assets, progress: &ta_config::CampaignProgress, fit: &PageFit, foot: f32, reveal: bool) {
        panel::section(ui, &format!("{} · {}", t("SCENARIOS"), self.scenarios.len()));
        let under = fit.part(ui.ctx(), "under the list", 48.0);
        let height = scroll::whole_rows((foot - under - ui.cursor().top() - 18.0).max(200.0), ROW + 1.0, 1.0);
        let area = egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
        // Under headings by where they come from, where some are the player's or a mod's.
        let headed = self.scenarios.iter().any(|e| e.origin != Origin::BuiltIn);
        // Up and down the list, the arrow keys (brought into view next frame).
        let all: Vec<usize> = (0..self.scenarios.len()).collect();
        if let Some(next) = panel::step_through(&all, self.scenario_selected, panel::list_arrows(ui)) {
            self.scenario_selected = next;
            self.reveal = true;
        }
        scroll::well(ui, area, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (i, e) in self.scenarios.iter().enumerate() {
                if headed && (i == 0 || self.scenarios[i - 1].origin != e.origin) {
                    let (name, tint) = origin_heading(&e.origin);
                    crate::map_list::heading_row(ui, &name, tint, self.scenarios.iter().filter(|o| o.origin == e.origin).count());
                }
                let row = scenario_row(ui, assets, e, i == self.scenario_selected, records(progress, &e.scenario));
                let row = match &e.problem {
                    Some(problem) => row.on_hover_text(problem),
                    None => row,
                };
                if reveal && i == self.scenario_selected {
                    scroll::centre_row(ui, &row);
                }
                if row.clicked() {
                    self.scenario_selected = i;
                }
            }
        });
        // The player's own: where they go, and the folder.
        let top = ui.cursor().top();
        ui.add_space((foot - under - top).max(0.0));
        let from = ui.cursor().top();
        ui.horizontal(|ui| {
            if w::glyph_button(ui, w::Glyph::Folder, vec2(38.0, 34.0), w::Tone::Secondary, true).on_hover_text(t("The folder your own scenarios are read from")).clicked() {
                let dir = ta_config::config_dir().join("scenarios");
                let _ = std::fs::create_dir_all(&dir);
                crate::photo::open_folder(&dir);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                w::pretty_label(ui, RichText::new(t("Scenarios of your own go in the settings folder's scenarios folder.")).font(body(12.0)).color(STEEL_DIM));
                // Those of the folder that could not be read, why on the pointer (they were left
                // out without a word).
                if !self.scenarios_unread.is_empty() {
                    let why: Vec<String> = self.scenarios_unread.iter().map(|(file, error)| format!("{file}: {error}")).collect();
                    ui.label(RichText::new(tf("{n} of its files could not be read", &[("n", &self.scenarios_unread.len())])).font(body(12.0)).color(RED)).on_hover_text(why.join("\n"));
                }
            });
        });
        fit.measured(ui.ctx(), "under the list", 48.0, ui.min_rect().bottom() - from);
    }

    /// The scenario chosen, down to `foot`: what it is and what it asks, the difficulty by its
    /// medals, and the way in; true when it is to start.
    fn scenario_card(&mut self, ui: &mut egui::Ui, assets: &Assets, entry: &Entry, progress: &ta_config::CampaignProgress, fit: &PageFit, foot: f32) -> bool {
        let s = &entry.scenario;
        let below = fit.part(ui.ctx(), "the card's foot", 196.0);
        let top = ui.cursor().top();
        let room = (foot - below - top - 6.0).max(140.0);
        let area = egui::ScrollArea::vertical().id_salt(("scenario_card", &s.id)).max_height(room).min_scrolled_height(room).auto_shrink([false, true]);
        scroll::show(ui, area, Behind::Plate, |ui| {
            w::fitted_title(ui, words(&s.id, &s.title), 30.0, TEXT_BRIGHT);
            w::pretty_label(ui, RichText::new(words(&s.id, &s.tagline)).font(strong(13.5)).color(CREAM));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                w::tag(ui, s.kind.label(), CREAM);
                w::tag(ui, &ta_ui::i18n::upper(&map_of(assets, s).map_or(s.map.clone(), |m| m.title.clone())), STEEL);
                if s.minutes > 0 {
                    w::tag(ui, &tf("ABOUT {n} MIN", &[("n", &s.minutes)]), STEEL);
                }
                if !s.allies.is_empty() {
                    w::tag(ui, "WITH ALLIES", SKY);
                }
                if let Some(tag) = s.hours().as_ref().and_then(time_tag) {
                    w::tag(ui, tag, STEEL);
                }
                if s.rain == Some(true) {
                    w::tag(ui, "RAIN", STEEL);
                }
                // Where it comes from, when not TA Reborn's own.
                if entry.origin != Origin::BuiltIn {
                    let (name, tint) = origin_heading(&entry.origin);
                    w::tag(ui, &name, tint);
                }
                // What its mutators make of the battle.
                for tag in &crate::menu::mutator_tags(&s.sim_mutators()) {
                    w::tag(ui, tag, CREAM);
                }
            });
            panel::section(ui, "OBJECTIVES");
            let endless = s.kind == Kind::Endless;
            if endless {
                crate::campaign::goal_row(ui, t("Hold out as long as you can: your best time is kept"), true);
            }
            let several = s.enemies.len() > 1;
            for g in &s.victory {
                crate::campaign::goal_row(ui, &goal_text(g, assets, endless, several), true);
            }
            for g in &s.defeat {
                crate::campaign::goal_row(ui, &tf("Lost if: {goal}", &[("goal", &goal_text(g, assets, endless, several))]), false);
            }
        });
        let at = ui.cursor().top();
        ui.add_space((foot - below - at).max(0.0));
        let from = ui.cursor().top();
        // The player's side, where there is a choice of them.
        if entry.sides.len() > 1 {
            ui.label(w::caption("YOUR SIDE"));
            let names: Vec<String> = entry.sides.iter().map(|side| side_name(assets, side)).collect();
            let options: Vec<(usize, &str)> = names.iter().map(String::as_str).enumerate().collect();
            let now = entry.side(&self.scenario_side);
            let mut chosen = entry.sides.iter().position(|side| side == now).unwrap_or(0);
            if w::segmented_raw_fill(ui, &mut chosen, &options).changed() {
                self.scenario_side = entry.sides[chosen].clone();
            }
            ui.add_space(8.0);
        }
        ui.label(w::caption("DIFFICULTY"));
        super::medals::choice(ui, &mut self.scenario_difficulty, records(progress, s));
        ui.add_space(8.0);
        if let Some(problem) = &entry.problem {
            ui.add(egui::Label::new(RichText::new(problem).color(RED)).wrap());
            ui.add_space(4.0);
        }
        let start = panel::hero_button(ui, "START SCENARIO", START, entry.problem.is_none());
        ta_ui::seasonal::way_on(ui.painter(), start.rect);
        let start = start.clicked();
        fit.measured(ui.ctx(), "the card's foot", 196.0, ui.min_rect().bottom() - from);
        start
    }
}

/// A side's name as the player reads it (one of several of its name with its Commander's: see
/// [`crate::setup::side_choices`]).
fn side_name(assets: &Assets, side: &str) -> String {
    let choices = crate::setup::side_choices(&assets.data);
    choices.into_iter().find(|c| c.key.eq_ignore_ascii_case(side)).map_or_else(|| td(side).to_string(), |c| c.label)
}

/// The map a scenario is set on, where it is installed.
fn map_of<'a>(assets: &'a Assets, s: &Scenario) -> Option<&'a crate::setup::MapEntry> {
    assets.maps.iter().find(|m| m.name.eq_ignore_ascii_case(&s.map) || m.title.eq_ignore_ascii_case(&s.map))
}

/// What a scenario was won with on each difficulty, the easiest first ([`difficulty_record`]).
fn records(progress: &ta_config::CampaignProgress, s: &Scenario) -> [Option<String>; 3] {
    let record = progress.scenarios.get(&s.id);
    super::medals::DIFFICULTIES.map(|(d, _)| {
        let (key, record) = (difficulty_key(d), record?);
        difficulty_record(record.won.iter().any(|x| x == key), record.best.get(key).copied())
    })
}

/// A scenario in the list: the ground it is fought on, its title, what kind of battle it is, and
/// its medals.
fn scenario_row(ui: &mut egui::Ui, assets: &Assets, e: &Entry, selected: bool, won: [Option<String>; 3]) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let (title, kind) = (words(&e.scenario.id, &e.scenario.title), t(e.scenario.kind.label()));
    response.widget_info(|| {
        let medals: Vec<String> = super::medals::DIFFICULTIES.iter().zip(&won).filter_map(|((_, name), won)| Some(format!("{} {}", t(name), won.as_ref()?))).collect();
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, [title.to_string(), kind.to_string()].into_iter().chain(medals).collect::<Vec<_>>().join(" · "))
    });
    w::reveal_focus(ui, &response);
    if response.clicked() && !selected {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (painter, hot) = (ui.painter(), response.hovered());
    panel::row_state(painter, rect, selected, hot);
    // Its ground, cut to the frame (drawn on a worker: a dark well for the moment it takes).
    let frame = Rect::from_min_size(rect.min + vec2(9.0, 5.0), vec2(58.0, ROW - 10.0));
    painter.rect_filled(frame, 0.0, INSET);
    if let Some(picture) = map_of(assets, &e.scenario).and_then(|m| crate::map_preview::picture_soon(ui.ctx(), assets, &m.name, 84.0)) {
        let (mut across, mut along) = (1.0, 1.0);
        let wide = frame.width() / frame.height();
        if picture.aspect() > wide { across = wide / picture.aspect() } else { along = picture.aspect() / wide }
        let cut = Rect::from_center_size(pos2(0.5, 0.5), vec2(across, along));
        painter.image(picture.texture.id(), frame, cut, if e.problem.is_some() { Color32::from_gray(90) } else if selected || hot { Color32::WHITE } else { Color32::from_gray(205) });
    }
    painter.rect_stroke(frame, 0.0, Stroke::new(1.0, if selected { LIVE } else { LINE }), egui::StrokeKind::Outside);
    let medals = super::medals::small(painter, pos2(rect.max.x - 10.0, rect.center().y), won.map(|r| r.is_some()));
    // (One that can't be played here is greyed, but can still be chosen: its page says why, and
    // START SCENARIO stays dark.)
    let (colour, under) = if e.problem.is_some() { (STEEL_DIM, STEEL_DIM) } else if selected { (CREAM_BRIGHT, CREAM) } else if hot { (TEXT_BRIGHT, STEEL) } else { (TEXT, STEEL_DIM) };
    let left = frame.max.x + 11.0;
    let room = rect.max.x - 10.0 - medals - 8.0 - left;
    // (A long title a little smaller before it is cut short.)
    let title = w::fitted_galley(ui, |size| RichText::new(title).size(size), egui::TextStyle::Body.resolve(ui.style()).size, room, 0.8);
    painter.galley(pos2(left, rect.center().y - 8.5 - title.size().y / 2.0), title, colour);
    let kind = w::fitted_galley(ui, |size| RichText::new(kind).font(strong(size)), 10.5, room, 0.9);
    painter.galley(pos2(left, rect.center().y + 9.5 - kind.size().y / 2.0), kind, under);
    w::focus_ring(ui, &response, rect.shrink(4.0));
    response
}

/// The ground a scenario is fought on, on the sand table, and its briefing under it as tall as its
/// words, down to `foot`.
fn scenario_ground(ui: &mut egui::Ui, assets: &Assets, entry: &Entry, foot: f32) {
    let s = &entry.scenario;
    let top = ui.cursor().top();
    panel::section(ui, "BATTLEFIELD");
    let heading = ui.cursor().top() - top;
    // The briefing's words, as wide as its well has them (its margins, and the text's).
    let text = RichText::new(words(&s.id, s.briefing.trim())).font(body(13.5)).color(TEXT);
    let laid = egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Wrap), ui.available_width() - 12.0 - 16.0, egui::TextStyle::Body);
    let line = laid.rows.first().map_or(16.0, |r| r.height());
    // (Between the two: a gap, the briefing's heading and its well's margins.)
    let free = foot - ui.cursor().top() - ui.spacing().item_spacing.y - 16.0 - heading - 12.0;
    let whole = laid.size().y + 8.0;
    let room = (free - GROUND).max(4.0 * line);
    let briefing = if whole <= room { whole } else { scroll::whole_lines(room, line, 4.0) };
    let (frame, _) = ui.allocate_exact_size(vec2(ui.available_width(), (free - briefing).max(180.0).floor()), Sense::hover());
    scenario_map(ui, assets, entry, frame);
    panel::section(ui, "BRIEFING");
    let area = egui::ScrollArea::vertical().id_salt(("scenario_briefing", &s.id)).max_height(briefing).min_scrolled_height(briefing).auto_shrink([false, true]);
    scroll::text_well(ui, area, egui::Margin::symmetric(8, 4), |ui| {
        ui.add(egui::Label::new(text).wrap());
    });
}

/// The scenario's map in `frame`: where each side starts, the ground its goals mark, and where its
/// waves come from.
fn scenario_map(ui: &mut egui::Ui, assets: &Assets, entry: &Entry, frame: Rect) {
    let s = &entry.scenario;
    let Some((m, placed)) = map_of(assets, s).and_then(|m| Some((m, crate::sand_table::show(ui, assets, "scenarios", &m.name, frame)?))) else {
        ui.painter().add(ta_ui::metal::well(frame.shrink(5.0), INSET));
        return;
    };
    let painter = ui.painter_at(placed.rect);
    let starts: Vec<(f32, f32)> = m.info.schemas.first().map(|sc| sc.start_positions.iter().map(|&(_, x, z)| (x, z)).collect()).unwrap_or_default();
    let ground = Ground { size: placed.area(), starts };
    let time = (!ta_ui::motion::still(ui.ctx())).then(|| ui.input(|i| i.time));
    // (What each mark is, under the pointer.)
    let said = |ui: &egui::Ui, id: (&str, usize), at: egui::Pos2, radius: f32, words: &'static str| {
        ui.interact(Rect::from_center_size(at, vec2(2.0 * radius, 2.0 * radius)).intersect(placed.rect), egui::Id::new(("scenario_mark", id)), Sense::hover()).on_hover_text(t(words)).hovered()
    };
    let mut pointed = false;
    // The goals' ground: a hill, a pick-up point.
    for (i, g) in s.victory.iter().chain(&s.defeat).enumerate() {
        let (place, radius, words) = match g {
            GoalSpec::Hold { hold, radius, .. } => (hold, radius, n("The ground to hold")),
            GoalSpec::Reach { reach, radius, .. } => (reach, radius, n("The point to reach")),
            _ => continue,
        };
        if let Ok((x, z)) = ground.place(place) {
            placed.mark_ground(&painter, (x, z), *radius, CREAM_BRIGHT, time.map(|t| (t * 0.45).fract() as f32));
            pointed |= said(ui, ("goal", i), placed.at(x, z), (*radius * placed.scale_at(x, z)).max(12.0), words);
        }
    }
    // Where the waves come from, and which way they go (reinforcements in green).
    let home = ground.place(&s.player.start).unwrap_or((ground.size.0 / 2.0, ground.size.1 / 2.0));
    for (i, wave) in s.waves.iter().enumerate() {
        let friends = wave.player || wave.ally.is_some();
        for (k, from) in s.wave_places(wave).into_iter().enumerate() {
            if let Ok(from) = ground.place(from) {
                placed.advance(&painter, from, home, if friends { GREEN } else { Color32::from_rgb(255, 92, 70) }, time);
                pointed |= said(ui, ("wave", i * 16 + k), placed.at(from.0, from.1), 16.0, if friends { n("Reinforcements arrive here") } else { n("Attacks come from here") });
            }
        }
    }
    // The sides (kept on the picture), in the colours the battle gives them: you, the enemies
    // (!), the allies (+); each on its pin, those further off first.
    let mut sides: Vec<(f32, f32, u8, &str, &'static str)> = std::iter::once((&s.player, t("YOU"), n("You start here")))
        .chain(s.enemies.iter().map(|f| (f, "!", n("An enemy starts here"))))
        .chain(s.allies.iter().map(|f| (f, "+", n("An ally starts here"))))
        .zip(s.colors())
        .filter_map(|((f, mark, words), colour)| ground.place(&f.start).ok().map(|(x, z)| (x, z, colour, mark, words)))
        .collect();
    sides.sort_by(|a, b| placed.at(a.0, a.1).y.total_cmp(&placed.at(b.0, b.1).y));
    for (i, &(x, z, colour, mark, words)) in sides.iter().enumerate() {
        let c = placed.marker_at(x, z, MARKER);
        let colour = team_color(colour);
        placed.pin(&painter, x, z, MARKER, colour);
        crate::map_preview::plate(&painter, c, MARKER - 1.5, colour);
        let size = if mark.chars().count() > 1 { 8.5 } else { 12.0 };
        let text = w::fitted_galley(ui, |size| RichText::new(mark).font(strong(size)), size, 2.0 * MARKER - 6.0, 0.7);
        painter.galley_with_override_text_color((c - text.size() / 2.0).round(), text, Color32::WHITE);
        pointed |= said(ui, ("side", i), c, MARKER + 2.0, words);
    }
    if !pointed {
        placed.hint(ui, "scenario_map_picture", "");
    }
}

#[cfg(test)]
mod tests {
    use super::difficulty_record;

    /// A scenario's records by difficulty: an endless siege held out on Normal only is no record
    /// on Easy or Hard (each showed a tick, as though held out on them too).
    #[test]
    fn only_difficulties_won_or_held_out_on_show_a_record() {
        // An endless siege: never won, its longest stand kept.
        assert_eq!(difficulty_record(false, Some(125)).as_deref(), Some("2:05"));
        assert_eq!(difficulty_record(false, None), None, "an endless siege not played on this difficulty");
        // The others: the fastest win, or a tick for a win without a time.
        assert_eq!(difficulty_record(true, Some(600)).as_deref(), Some("10:00"));
        assert_eq!(difficulty_record(true, None).as_deref(), Some("WON"));
    }
}
