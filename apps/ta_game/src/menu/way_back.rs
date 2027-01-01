//! The way back into the war: the plate in the middle of the title menu, its lamps alight, and what is said over
//! it. The newest saved game where it was left; else the next mission of a campaign under way; else Conquest's next
//! battle; else the last skirmish again; else, for a player with none of these, the next lesson of the tutorial. One
//! click goes there.

use super::*;

/// Where it leads.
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

/// What its plate does, the name of what it leads to in capitals, and a line about that.
pub(super) struct WayBack {
    pub label: &'static str,
    pub name: String,
    pub line: String,
    pub way: Way,
}

impl Menu {
    /// Where the way back leads now; none when there is nothing to go back to (every lesson done,
    /// nothing under way), or when it is not known yet whether there is a saved game.
    pub(super) fn way_back(&mut self, assets: &Assets, progress: &ta_config::CampaignProgress) -> Option<WayBack> {
        if let Some((path, time, card)) = &self.latest_save {
            let (autosave, title) = record_heading(path, true, &card.title);
            let age = format_age(time.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
            let into = card.ticks / 30;
            let into = if into >= 3600 { format!("{}:{:02}:{:02}", into / 3600, into / 60 % 60, into % 60) } else { format!("{}:{:02}", into / 60, into % 60) };
            let words = if autosave { n("{time} into the battle · autosaved {age}") } else { n("{time} into the battle · saved {age}") };
            return Some(WayBack {
                label: n("CONTINUE"),
                name: ta_ui::i18n::upper_name(&title),
                line: tf(words, &[("time", &into), ("age", &age)]),
                way: Way::Save(path.clone()),
            });
        }
        if !self.saves_known {
            return None;
        }
        // (Of the campaigns under way, the one the campaign page stands on, else the furthest.)
        let next = |c: usize| assets.campaigns.get(c).filter(|c| progress.won(&c.id) > 0).and_then(|c| progress.next(&c.id, c.missions.len()));
        let under_way = |c: &usize| next(*c).is_some();
        let campaign = Some(self.campaign.campaign).filter(under_way).or_else(|| (0..assets.campaigns.len()).filter(under_way).max_by_key(|&c| progress.won(&assets.campaigns[c].id)));
        if let Some((c, next)) = campaign.and_then(|c| Some((c, next(c)?))) {
            let campaign = &assets.campaigns[c];
            let mission = &campaign.missions[next];
            let name = if mission.name.is_empty() { self.campaign.ground(assets, &mission.file) } else { mission.name.clone() };
            return Some(WayBack {
                label: n("NEXT MISSION"),
                name: ta_ui::i18n::upper_name(&crate::campaign::mission_title(&name)),
                line: tf("{campaign} · mission {n} of {total}", &[("campaign", &crate::campaign::campaign_title(&campaign.title)), ("n", &(next + 1)), ("total", &campaign.missions.len())]),
                way: Way::Mission(c, next),
            });
        }
        if let Some(c) = self.conquest.state.as_ref().filter(|c| !c.won)
            && let Some((system, defend)) = c.next_battle()
        {
            return Some(WayBack {
                label: if defend { n("DEFEND A SYSTEM") } else { n("NEXT BATTLE") },
                name: c.systems[system].name.to_uppercase(),
                line: format!("{} · {}", t("Conquest"), crate::conquest_ui::menu_detail(Some(c))),
                way: Way::Conquest,
            });
        }
        if let Some(m) = self.fought.as_ref().and_then(|map| assets.selectable_maps.iter().find(|m| m.name.eq_ignore_ascii_case(map))) {
            return Some(WayBack {
                label: n("REMATCH"),
                name: ta_ui::i18n::upper_name(&m.title),
                line: t("Your last skirmish again").to_string(),
                way: Way::Rematch,
            });
        }
        let lesson = (0..crate::tutorial::LESSONS.len()).find(|&n| !progress.tutorials.contains(&(n as u8)))?;
        let (title, minutes) = crate::tutorial::heading(lesson);
        Some(WayBack {
            label: n("TUTORIAL"),
            name: ta_ui::i18n::upper(&format!("{}. {}", lesson + 1, t(title))),
            line: if lesson == 0 { tf("New to Total Annihilation? Start here: about {n} min", &[("n", &minutes)]) } else { tf("Your next lesson · about {n} min", &[("n", &minutes)]) },
            way: Way::Lesson(lesson),
        })
    }

    /// Goes where it leads.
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
        // (One won out of order: on from it.)
        progress.complete("arm", 2);
        assert_eq!(way(&mut menu, &progress), Some(Way::Mission(0, 3)));
        progress.complete("arm", 3);
        assert_eq!(way(&mut menu, &progress), Some(Way::Mission(0, 1)), "and back to the one left out");
        progress.complete("arm", 1);
        assert_eq!(way(&mut menu, &progress), Some(Way::Mission(1, 3)));
        let card = crate::replay::SaveCard { title: "First map".into(), map: assets.selectable_maps[0].name.clone(), start: Some(0), ticks: 30 * 754 };
        menu.latest_save = Some(("autosave.tasav".into(), std::time::SystemTime::now(), card));
        let back = menu.way_back(&assets, &progress).unwrap();
        assert_eq!(back.way, Way::Save("autosave.tasav".into()));
        assert!(back.line.contains("12:34") && back.line.contains("autosaved"), "{}", back.line);
    }
}
