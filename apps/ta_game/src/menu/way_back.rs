//! The way back into the war: the card at the head of the title menu, a window onto the ground it
//! leads to. The newest saved game where it was left; else the next mission of a campaign under
//! way; else Conquest's next battle; else the last skirmish again; else, for a player with none of
//! these, the next lesson of the tutorial. One click goes there.

use super::*;

/// Where the card leads.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Way {
    /// A saved game's file.
    Save(std::path::PathBuf),
    /// A mission (its campaign's place among the campaigns, its own among the missions).
    Mission(usize, usize),
    /// The next battle of the conquest under way: its briefing.
    Conquest,
    /// The skirmish last fought, as it was set up.
    Rematch,
    /// A lesson.
    Lesson(usize),
}

/// The card: what it does, what it leads to and a line about it, and the ground it shows (its map,
/// round this place on it).
pub(super) struct WayBack {
    pub label: &'static str,
    pub title: String,
    pub line: String,
    pub map: String,
    pub at: Option<(f32, f32)>,
    pub way: Way,
}

/// How much of the map's longer side the card shows across it (closer as it is pointed at), and how
/// much of the card its words cover from the foot up.
const ACROSS: f32 = 0.46;
const CLOSER: f32 = 0.10;
const WORDS: f32 = 0.36;

impl Menu {
    /// Where the way back leads now; none when there is nothing to go back to (every lesson done,
    /// nothing under way), or when it is not known yet whether there is a saved game.
    pub(super) fn way_back(&mut self, assets: &Assets, progress: &ta_config::CampaignProgress) -> Option<WayBack> {
        let start = |map: &str, n: usize| crate::setup::start_spots(assets, map).get(n).copied();
        if let Some((path, time, card)) = &self.latest_save {
            let (autosave, title) = record_heading(path, true, &card.title);
            let age = format_age(time.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
            let into = card.ticks / 30;
            let into = if into >= 3600 { format!("{}:{:02}:{:02}", into / 3600, into / 60 % 60, into % 60) } else { format!("{}:{:02}", into / 60, into % 60) };
            let words = if autosave { n("{time} into the battle · autosaved {age}") } else { n("{time} into the battle · saved {age}") };
            return Some(WayBack {
                label: n("CONTINUE"),
                title: title.to_string(),
                line: tf(words, &[("time", &into), ("age", &age)]),
                map: card.map.clone(),
                at: card.start.and_then(|s| start(&card.map, s)),
                way: Way::Save(path.clone()),
            });
        }
        if !self.saves_known {
            return None;
        }
        // (Of the campaigns under way, the one the campaign page stands on, else the furthest.)
        let under_way = |c: &usize| assets.campaigns.get(*c).is_some_and(|c| (1..c.missions.len()).contains(&progress.unlocked(&c.id)));
        let campaign = Some(self.campaign.campaign).filter(under_way).or_else(|| (0..assets.campaigns.len()).filter(under_way).max_by_key(|&c| progress.unlocked(&assets.campaigns[c].id)));
        if let Some(c) = campaign {
            let campaign = &assets.campaigns[c];
            let next = progress.unlocked(&campaign.id);
            let mission = &campaign.missions[next];
            let (map, at) = self.campaign.ground(assets, &mission.file);
            return Some(WayBack {
                label: n("NEXT MISSION"),
                title: crate::campaign::mission_title(if mission.name.is_empty() { &map } else { &mission.name }),
                line: tf("{campaign} · mission {n} of {total}", &[("campaign", &crate::campaign::campaign_title(&campaign.title)), ("n", &(next + 1)), ("total", &campaign.missions.len())]),
                map,
                at,
                way: Way::Mission(c, next),
            });
        }
        if let Some(c) = self.conquest.state.as_ref().filter(|c| !c.won)
            && let Some((system, defend)) = c.next_battle()
        {
            let at = &c.systems[system];
            return Some(WayBack {
                label: if defend { n("DEFEND A SYSTEM") } else { n("NEXT BATTLE") },
                title: at.name.clone(),
                line: format!("{} · {}", t("Conquest"), crate::conquest_ui::menu_detail(Some(c))),
                map: at.map.clone(),
                at: start(&at.map, 0),
                way: Way::Conquest,
            });
        }
        if let Some(m) = self.fought.as_ref().and_then(|map| assets.selectable_maps.iter().find(|m| m.name.eq_ignore_ascii_case(map))) {
            // (The start the player had chosen on it, if they had.)
            let chosen = self.slots.iter().find(|s| s.kind == SlotKind::Human).and_then(|s| s.start).filter(|_| self.starts_map.eq_ignore_ascii_case(&m.name));
            return Some(WayBack {
                label: n("REMATCH"),
                title: m.title.clone(),
                line: t("Your last skirmish again").to_string(),
                map: m.name.clone(),
                at: chosen.and_then(|s| start(&m.name, s)),
                way: Way::Rematch,
            });
        }
        let lesson = (0..crate::tutorial::LESSONS.len()).find(|&n| !progress.tutorials.contains(&(n as u8)))?;
        let (title, minutes) = crate::tutorial::heading(lesson);
        Some(WayBack {
            label: n("TUTORIAL"),
            title: format!("{}. {}", lesson + 1, t(title)),
            line: if lesson == 0 { tf("New to Total Annihilation? Start here: about {n} min", &[("n", &minutes)]) } else { tf("Your next lesson · about {n} min", &[("n", &minutes)]) },
            map: crate::tutorial::MAP.to_string(),
            at: start(crate::tutorial::MAP, 0),
            way: Way::Lesson(lesson),
        })
    }

    /// Goes where the card leads.
    pub(super) fn go_back(&mut self, way: Way, assets: &Assets, progress: &ta_config::CampaignProgress) -> MenuAction {
        match way {
            Way::Save(path) => {
                self.load_record(path);
                MenuAction::None
            }
            Way::Mission(campaign, mission) => {
                let id = assets.campaigns[campaign].id.clone();
                self.campaign.select(assets, &id, mission);
                self.campaign.set_difficulty(&progress.difficulty);
                self.campaign.auto_brief = true;
                self.page = Page::Campaign;
                MenuAction::None
            }
            Way::Conquest => {
                self.open_conquest();
                self.conquest.brief_next();
                MenuAction::None
            }
            // (The skirmish page as it was kept, when it can't be fought again as it is.)
            Way::Rematch => match self.rematch(assets) {
                Some(setup) => MenuAction::Start(setup),
                None => {
                    self.page = Page::Skirmish;
                    MenuAction::None
                }
            },
            Way::Lesson(n) => MenuAction::StartTutorial(n),
        }
    }
}

/// How high the card stands in the title menu, at `s` times its size.
fn height(compact: bool, dense: bool, s: f32) -> f32 {
    s * match (compact, dense) {
        (true, false) => 122.0,
        (false, false) => 150.0,
        (_, true) => 62.0,
    }
}

/// The card, as wide as the menu's column: the ground it leads to in a steel rim edged in brass,
/// what it does over what it leads to, and a brass key to press at its corner. Lit when it is
/// pointed at or has the keyboard's focus, its ground coming closer. Without a `card` its dark
/// well, while it is not known yet what it leads to.
pub(super) fn card(ui: &mut Ui, assets: &Assets, card: Option<&WayBack>, compact: bool, dense: bool, s: f32) -> Response {
    let sense = if card.is_some() { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height(compact, dense, s).round()), sense);
    let slot = rect.shrink((3.0 * s).round());
    let Some(card) = card else {
        ui.painter().add(ta_ui::metal::slab(ui.ctx(), rect, ta_ui::metal::Slab::Steel, 0.0, false));
        ui.painter().add(ta_ui::metal::well(slot, INSET));
        return response;
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}: {} · {}", t(card.label), card.title, card.line)));
    w::reveal_focus(ui, &response);
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::BigButton);
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered() || response.has_focus(), 0.22);
    let down = response.is_pointer_button_down_on();
    let still = ta_ui::motion::still(ui.ctx());
    let painter = ui.painter();
    painter.add(ta_ui::metal::slab(ui.ctx(), rect, ta_ui::metal::Slab::Steel, hover * 0.6, false));
    painter.add(ta_ui::metal::well(slot, INSET));
    let closer = if still { 0.0 } else { hover };
    crate::sand_table::window(ui, assets, "way_back", &card.map, slot.shrink(1.0), crate::sand_table::Part { at: card.at, across: ACROSS - CLOSER * closer, foot: if dense { 0.0 } else { WORDS }, over: 0.0 });
    // (Dark under the words, on the left and along the foot, falling off to the open ground.)
    let dim = 1.0 - 0.18 * hover;
    painter.add(panel::shade(slot.shrink(1.0), 20, 10, |u, v| {
        let left = 0.80 * panel::shade_fall(u / 0.92);
        let foot = 0.62 * panel::shade_fall((1.0 - v) / 0.75);
        (1.0 - (1.0 - left) * (1.0 - foot)) * dim
    }));
    painter.rect_stroke(slot, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_black_alpha(190)), StrokeKind::Inside);
    // Its rim edged in brass, breathing: the place to start.
    let pulse = if still { 1.0 } else { 0.55 + 0.45 * (ui.input(|i| i.time) * 2.2).sin() as f32 };
    painter.rect_stroke(rect.shrink(1.0), CornerRadius::same(2), Stroke::new(1.5 * s, AMBER.lerp_to_gamma(AMBER_BRIGHT, hover).gamma_multiply(0.55 + 0.45 * pulse.max(hover))), StrokeKind::Inside);

    // The key: a brass plate with a play mark, pressed with the card.
    let sink = if down { 1.0 } else { 0.0 };
    let side = s * if dense { 30.0 } else { 34.0 };
    let key = Rect::from_center_size(if dense { pos2(slot.max.x - 12.0 * s - side / 2.0, slot.center().y) } else { slot.max - vec2(12.0 * s + side / 2.0, 12.0 * s + side / 2.0) }, vec2(side, side));
    painter.add(ta_ui::metal::slab(ui.ctx(), key, ta_ui::metal::Slab::Brass, hover, down));
    let c = key.center() + vec2(1.0 * s, sink);
    painter.add(Shape::convex_polygon(vec![c + vec2(-5.5, -7.5) * s, c + vec2(7.0, 0.0) * s, c + vec2(-5.5, 7.5) * s], ta_ui::metal::Slab::Brass.text(hover), Stroke::NONE));

    // What it does, as the entries under it are lettered; what it leads to; a line about it.
    let x = slot.min.x + 32.0 * s;
    let label = w::fitted_galley(ui, |size| RichText::new(t(card.label)).font(display(size)).extra_letter_spacing(ta_ui::i18n::tracking(2.0 * s)), s * if compact { 21.0 } else { 25.0 }, key.min.x - 14.0 * s - x, 0.7);
    let line = w::fitted_galley(ui, |size| RichText::new(&card.line).font(body(size)), s * if compact { 11.5 } else { 12.5 }, key.min.x - 12.0 * s - slot.min.x - 14.0 * s, 0.8);
    let lamp = |y: f32| painter.add(ta_ui::metal::lamp(pos2(slot.min.x + 15.0 * s, y), s * if compact { 3.5 } else { 4.0 }, AMBER, pulse.max(hover)));
    let light = TEXT_BRIGHT.lerp_to_gamma(Color32::from_rgb(255, 246, 206), hover);
    if dense {
        let top = slot.center().y - (label.size().y + line.size().y) / 2.0;
        lamp(top + label.size().y / 2.0);
        ta_ui::metal::outlined(painter, pos2(x, top + label.size().y + sink).round(), line, AMBER_BRIGHT);
        ta_ui::metal::embossed(painter, pos2(x, top + sink).round(), label, light);
    } else {
        let left = slot.min.x + 14.0 * s;
        let title = w::fitted_galley(ui, |size| RichText::new(&card.title).font(strong(size)), s * if compact { 15.5 } else { 18.0 }, key.min.x - 12.0 * s - left, 0.75);
        let foot = slot.max.y - 11.0 * s;
        let line_at = foot - line.size().y;
        lamp(slot.min.y + 9.0 * s + label.size().y / 2.0);
        ta_ui::metal::embossed(painter, pos2(x, slot.min.y + 9.0 * s + sink).round(), label, light);
        ta_ui::metal::outlined(painter, pos2(left, line_at - title.size().y - 1.0 * s + sink).round(), title, TEXT_BRIGHT);
        ta_ui::metal::outlined(painter, pos2(left, line_at + sink).round(), line, AMBER_BRIGHT);
    }
    if !still {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    w::focus_ring(ui, &response, rect);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::super::tests::assets;
    use super::*;

    fn campaign(id: &str, missions: usize) -> ta_data::mission::Campaign {
        let entry = |k: usize| ta_data::mission::CampaignEntry { file: format!("{id}{k}.ota"), name: format!("Mission {k}") };
        ta_data::mission::Campaign { id: id.into(), title: id.into(), side: "ARM".into(), missions: (0..missions).map(entry).collect() }
    }

    /// The newest save first, then a campaign under way, then the last skirmish, then the lessons
    /// not done yet; nothing when there is nothing, or not before the saves have been looked at.
    #[test]
    fn the_way_back_is_the_nearest_battle() {
        let mut assets = assets();
        assets.campaigns = vec![campaign("arm", 4), campaign("core", 6)];
        let mut progress = ta_config::CampaignProgress::default();
        let mut menu = Menu::new(&assets);
        menu.conquest.state = None;
        menu.fought = None;
        assert!(menu.way_back(&assets, &progress).is_none(), "not before the saved games have been looked at");
        menu.saves_known = true;
        let way = |menu: &mut Menu, progress: &ta_config::CampaignProgress| menu.way_back(&assets, progress).map(|w| w.way);
        assert_eq!(way(&mut menu, &progress), Some(Way::Lesson(0)), "a newcomer's first lesson");
        progress.tutorials = vec![0, 1];
        assert_eq!(way(&mut menu, &progress), Some(Way::Lesson(2)));
        progress.tutorials = (0..crate::tutorial::LESSONS.len() as u8).collect();
        assert_eq!(way(&mut menu, &progress), None, "nothing left to go back to");
        menu.fought = Some(assets.selectable_maps[0].name.clone());
        assert_eq!(way(&mut menu, &progress), Some(Way::Rematch));
        // The campaign further on, unless the campaign page stands on another under way; one won or
        // not begun is none.
        progress.completed.insert("core".into(), 3);
        assert_eq!(way(&mut menu, &progress), Some(Way::Mission(1, 3)));
        progress.completed.insert("arm".into(), 1);
        assert_eq!(way(&mut menu, &progress), Some(Way::Mission(0, 1)));
        progress.completed.insert("arm".into(), 4);
        assert_eq!(way(&mut menu, &progress), Some(Way::Mission(1, 3)));
        let card = crate::replay::SaveCard { title: "First map".into(), map: assets.selectable_maps[0].name.clone(), start: Some(0), ticks: 30 * 754 };
        menu.latest_save = Some(("autosave.tasav".into(), std::time::SystemTime::now(), card));
        let back = menu.way_back(&assets, &progress).unwrap();
        assert_eq!(back.way, Way::Save("autosave.tasav".into()));
        assert!(back.line.contains("12:34") && back.line.contains("autosaved"), "{}", back.line);
    }

    /// The card does what it says at a click, and says it to a screen reader; without one it is no
    /// button.
    #[test]
    fn the_card_answers_to_a_click() {
        let assets = assets();
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        let back = WayBack { label: "REMATCH", title: "First map".into(), line: "Your last skirmish again".into(), map: "no such map".into(), at: None, way: Way::Rematch };
        let frame = |back: Option<&WayBack>, dense: bool, events: Vec<egui::Event>| {
            let mut out = (false, Rect::NOTHING);
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0))), events, focused: true, ..Default::default() };
            ctx.run_ui(raw, |ui| {
                ui.set_width(320.0);
                let r = card(ui, &assets, back, true, dense, 1.0);
                out = (r.clicked(), r.rect);
            })
            .drop_without_applying_deltas();
            out
        };
        for dense in [false, true] {
            let at = frame(Some(&back), dense, Vec::new()).1.center();
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(Some(&back), dense, vec![egui::Event::PointerMoved(at), button(true)]);
            assert!(frame(Some(&back), dense, vec![button(false)]).0);
            frame(None, dense, vec![button(true)]);
            assert!(!frame(None, dense, vec![button(false)]).0);
        }
    }
}
