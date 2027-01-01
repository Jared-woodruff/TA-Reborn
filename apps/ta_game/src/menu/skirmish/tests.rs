use super::*;
use crate::setup::Seated;
use egui::{Event, Modifiers, PointerButton, Pos2, Shape};
use ta_net::Start;

fn seat(kind: SlotKind, team: u8) -> Slot {
    Slot { kind, side: 0, color: team, team, persona: Default::default(), bonus: Default::default(), computer: None, start: None }
}

/// The page in a window, frame after frame.
struct Shown {
    ctx: egui::Context,
    menu: Menu,
    assets: Assets,
    window: Rect,
    time: f64,
    /// (No season, whatever day it is.)
    launcher: ta_config::Launcher,
}

/// What a frame wrote (its words, and where they are whole and in sight), what it said of itself to a screen reader (where
/// one listens and something changed) and what it asked of the menu.
struct Written {
    words: Vec<(String, Rect)>,
    /// Those that end in "…", for want of room.
    cut: Vec<String>,
    /// The letters they are set in.
    letters: Vec<(String, egui::FontId)>,
    said: Option<egui::accesskit::TreeUpdate>,
    action: MenuAction,
    /// How many things hang there for the season, and the words one of them lies over.
    hung: usize,
    hidden: Vec<String>,
}

impl Shown {
    fn new(window: egui::Vec2, slots: Vec<Slot>) -> Shown {
        let assets = super::super::tests::assets();
        let mut menu = Menu::new(&assets);
        (menu.slots, menu.selected_map, menu.page) = (slots, 0, Page::Skirmish);
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        Shown { ctx, menu, assets, window: Rect::from_min_size(Pos2::ZERO, window), time: 0.0, launcher: ta_config::Launcher { seasonal_effects: false, ..Default::default() } }
    }

    /// The battlefield with room for `starts` players, who start round it.
    fn with_starts(mut self, starts: usize) -> Shown {
        let info = crate::setup::tests::map_with_starts(&crate::setup::tests::circle(starts));
        for map in [&mut self.assets.maps[0], &mut self.assets.selectable_maps[0]] {
            (map.start_positions, map.info) = (starts, info.clone());
        }
        self
    }

    /// Where everyone starts.
    fn starts(&self) -> Vec<Option<u8>> {
        self.menu.slots.iter().map(|s| s.start.map(|start| start.at)).collect()
    }

    fn frame(&mut self, events: Vec<Event>) -> Written {
        self.time += 0.1;
        let input = egui::RawInput { screen_rect: Some(self.window), max_texture_side: Some(8192), time: Some(self.time), events, ..Default::default() };
        let mut action = MenuAction::None;
        let mut output = self.ctx.run_ui(input, |ui| {
            ta_ui::seasonal::begin(ui.ctx(), &self.launcher, false);
            action = self.menu.skirmish(ui, &self.assets);
        });
        output.textures_delta.clear();
        let (hung, hidden) = (ta_ui::seasonal::hangs(&self.ctx, &output.shapes).len(), ta_ui::seasonal::over(&self.ctx, &output.shapes));
        let said = output.platform_output.accesskit_update.take();
        let (mut words, mut cut, mut letters) = (Vec::new(), Vec::new(), Vec::new());
        for clipped in output.shapes {
            if let Shape::Text(text) = &clipped.shape {
                // (Metal letters are painted several times over, their shadow black.)
                if text.override_text_color.is_some_and(|c| c.r() == 0 && c.g() == 0 && c.b() == 0) {
                    continue;
                }
                let at = text.galley.rect.translate(text.pos.to_vec2()).intersect(clipped.clip_rect);
                if at.is_positive() {
                    words.push((text.galley.text().to_owned(), at));
                    if text.galley.elided { cut.push(text.galley.text().to_owned()); }
                    if let Some(section) = text.galley.job.sections.first() { letters.push((text.galley.text().to_owned(), section.format.font_id.clone())); }
                }
            }
        }
        Written { words, cut, letters, said, action, hung, hidden }
    }

    /// Whether allies start apart.
    fn apart(&self) -> bool {
        let seats: Vec<Seated> = self.menu.slots.iter().map(|s| (s.team, s.start)).collect();
        crate::setup::allies_apart(&seats, &crate::setup::start_spots(&self.assets, &self.assets.selectable_maps[self.menu.selected_map].name))
    }

    /// The page at rest.
    fn settled(&mut self) -> Written {
        for _ in 0..3 { self.frame(Vec::new()); }
        self.frame(Vec::new())
    }

    fn click(&mut self, at: Pos2) -> Written {
        let button = |pressed: bool| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)])
    }

    /// The control a screen reader knows as `name`, pressed by it; and the page a few frames later.
    fn press(&mut self, name: &str) {
        let there = self.settled().said.expect("a screen reader listens");
        let known = there.nodes.iter().filter(|(_, node)| node.label() == Some(name)).map(|(id, _)| *id).collect::<Vec<_>>();
        assert_eq!(known.len(), 1, "one {name:?} of {:?}", there.nodes.iter().filter_map(|(_, node)| node.label()).collect::<Vec<_>>());
        let press = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: known[0], data: None };
        self.frame(vec![Event::AccessKitActionRequest(press)]);
        self.frame(Vec::new());
    }
}

impl Written {
    fn at(&self, words: &str) -> Vec<Rect> {
        self.words.iter().filter(|(said, _)| said == words).map(|(_, at)| *at).collect()
    }

    fn all(&self) -> Vec<&str> {
        self.words.iter().map(|(said, _)| said.as_str()).collect()
    }
}

/// A match-up keeps the seats there in their order, adds computers or takes the last away,
/// and puts the player with the first others on one team.
#[test]
fn a_match_up_sets_the_seats_and_teams() {
    let mut slots = vec![seat(SlotKind::AiHard, 4), seat(SlotKind::Human, 0), seat(SlotKind::AiEasy, 7)];
    match_up(&mut slots, 2);
    assert_eq!(slots.len(), 4);
    assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [0, 0, 1, 1], "the player and the first other against the rest");
    assert_eq!((slots[0].kind, slots[2].kind), (SlotKind::AiHard, SlotKind::AiEasy), "the seats there kept in their order");
    match_up(&mut slots, 1);
    assert_eq!(slots.iter().map(|s| s.kind).collect::<Vec<_>>(), [SlotKind::AiHard, SlotKind::Human], "the last seats taken away, never the player's");
    assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [1, 0]);
    match_up(&mut slots, 3);
    assert_eq!(slots.len(), 6);
    assert_eq!(slots.iter().filter(|s| s.team == 0).count(), 3);
    let colours: std::collections::BTreeSet<u8> = slots.iter().map(|s| s.color).collect();
    assert_eq!(colours.len(), 6, "each seat added a colour of its own");
}

/// A seat placed on another's start swaps starts with it, both kept; placed on a free start it
/// goes there alone.
#[test]
fn a_seat_placed_on_anothers_start_swaps_with_it() {
    let assets = super::super::tests::assets();
    let mut menu = Menu::new(&assets);
    menu.slots = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiEasy, 1), seat(SlotKind::AiHard, 1)];
    let starts = |menu: &Menu| menu.slots.iter().map(|s| s.start.map(|start| (start.at, start.chosen))).collect::<Vec<_>>();
    let dealt = [3, 0, 5];
    menu.place(0, 5, &dealt);
    assert_eq!(starts(&menu), [Some((5, true)), None, Some((3, true))], "the seat there took the player's");
    let dealt = [5, 0, 3];
    menu.place(1, 7, &dealt);
    assert_eq!(starts(&menu), [Some((5, true)), Some((7, true)), Some((3, true))], "a free start: nobody else moves");
    menu.place(1, 7, &[5, 7, 3]);
    assert_eq!(starts(&menu)[1], Some((7, true)), "its own start: kept");
}

/// Teams are set one after another, and nobody's start moves; a seat added starts beside its allies; another map deals
/// everyone's. The battle begins as the map showed it.
#[test]
fn setting_teams_moves_nobodys_start() {
    let kinds = [SlotKind::Human, SlotKind::AiHard, SlotKind::AiEasy, SlotKind::AiNormal];
    let mut page = Shown::new(vec2(1280.0, 720.0), (0..4).map(|k| seat(kinds[k], k as u8)).collect()).with_starts(8);
    page.settled();
    let first = page.starts();
    assert_eq!(first, [Some(0), Some(1), Some(2), Some(3)], "a battle for everyone alone: as the map numbers its starts");
    for (k, team) in [(2, 0), (3, 1), (1, 2), (0, 1), (3, 0), (1, 1), (2, 3)] {
        page.menu.slots[k].team = team;
        page.settled();
        assert_eq!(page.starts(), first, "seat {k} on team {team}");
        let setup = page.menu.build_setup(&page.assets, "First map", 8);
        assert_eq!(setup.players.iter().map(|p| Some(p.start as u8)).collect::<Vec<_>>(), first, "as the battle begins");
    }
    page.menu.slots.push(seat(SlotKind::AiEasy, 3));
    page.settled();
    assert_eq!(page.starts()[..4], first, "somebody comes: nobody makes way");
    assert!(matches!(page.starts()[4], Some(4)), "beside start 2, their ally's, where 1 and 3 are taken: {:?}", page.starts());
    // Random starts leave each their own, for when they are turned off again.
    page.menu.rules.random_starts = true;
    page.settled();
    page.menu.rules.random_starts = false;
    page.settled();
    assert_eq!(page.starts()[..4], first);
    // Another map's starts are its own.
    page.menu.place(0, 7, &[0, 1, 2, 3, 4]);
    page.menu.slots.iter_mut().zip([0, 1, 0, 1, 0]).for_each(|(slot, team)| slot.team = team);
    (page.assets.maps[1], page.assets.selectable_maps[1]) = (crate::setup::MapEntry { name: "Second map".into(), ..page.assets.maps[0].clone() }, crate::setup::MapEntry { name: "Second map".into(), ..page.assets.maps[0].clone() });
    page.menu.selected_map = 1;
    page.settled();
    assert!(page.menu.slots.iter().all(|s| s.start.is_some_and(|start| !start.chosen)), "dealt anew");
    assert!(!page.apart(), "{:?}", page.starts());
}

/// A match-up at a click puts allies side by side; teams set by hand that leave them apart are offered it in a word, and
/// so are starts the player chose.
#[test]
fn allies_are_brought_together_at_a_word() {
    let kinds = [SlotKind::Human, SlotKind::AiHard, SlotKind::AiEasy, SlotKind::AiNormal];
    let mut page = Shown::new(vec2(1280.0, 720.0), (0..4).map(|k| seat(kinds[k], k as u8)).collect()).with_starts(8);
    page.ctx.enable_accesskit();
    let there = page.settled();
    for word in ["ALLIES TOGETHER", "DEAL AGAIN"] {
        assert!(there.at(t(word)).is_empty(), "everyone alone: nothing to deal");
    }
    for (k, team) in [(2, 0), (3, 1)] {
        page.menu.slots[k].team = team;
    }
    let there = page.settled();
    assert!(page.apart());
    assert!(!there.at(t("ALLIES TOGETHER")).is_empty(), "{:?}", there.all());
    page.press(t("ALLIES TOGETHER"));
    let there = page.settled();
    assert!(!page.apart(), "{:?}", page.starts());
    assert!(there.at(t("ALLIES TOGETHER")).is_empty());
    // A match-up that leaves allies side by side moves nobody; one that would not, deals them so.
    let before = page.starts();
    page.press("2 V 2");
    page.settled();
    assert!(!page.apart(), "{:?}", page.starts());
    page.menu.slots.iter_mut().zip(&before).for_each(|(slot, at)| slot.start = at.map(|at| Start { at, chosen: false }));
    // The player's own choice of a start stays where it is, and can be taken back.
    let there = [0, 1, 2, 3].map(|k| usize::from(page.starts()[k].unwrap()));
    let free = (0..8).find(|at| !there.contains(at)).unwrap();
    page.menu.place(0, free, &there);
    page.press("2 V 2");
    page.settled();
    assert_eq!(page.starts()[0], Some(free as u8), "the start the player chose");
    page.press(if page.apart() { t("ALLIES TOGETHER") } else { t("DEAL AGAIN") });
    let there = page.settled();
    assert!(!page.apart() && page.menu.slots.iter().all(|s| s.start.is_some_and(|start| !start.chosen)), "{:?}", page.starts());
    assert!(there.at(t("DEAL AGAIN")).is_empty() && there.at(t("ALLIES TOGETHER")).is_empty());
}

/// A free-for-all gives each seat a team of its own; YOU VS ALL puts every computer on one.
#[test]
fn free_for_all_and_you_against_all() {
    let mut slots = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiEasy, 0), seat(SlotKind::AiHard, 1)];
    everyone_alone(&mut slots);
    assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [0, 1, 2]);
    you_against_all(&mut slots);
    assert_eq!(slots.iter().map(|s| s.team).collect::<Vec<_>>(), [0, 1, 1]);
}

/// Allies' starts are joined the shortest way: never a line across the map past a nearer one.
#[test]
fn allies_starts_are_joined_the_shortest_way() {
    let points = [pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(10.0, 0.0), pos2(110.0, 0.0)];
    let mut edges: Vec<(usize, usize)> = spanning_tree(&points).into_iter().map(|(a, b)| (a.min(b), a.max(b))).collect();
    edges.sort_unstable();
    assert_eq!(edges, [(0, 2), (1, 2), (1, 3)]);
    assert!(spanning_tree(&points[..1]).is_empty());
}

/// Every seat's level opens the list of its own row, under it.
#[test]
fn every_seats_level_list_opens() {
    let mut page = Shown::new(vec2(1280.0, 720.0), vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1), seat(SlotKind::AiNormal, 2)]).with_starts(3);
    let there = page.settled();
    let levels = there.at("Normal");
    assert_eq!(levels.len(), 2, "a level a computer: {:?}", there.all());
    page.click(levels[1].center());
    page.frame(Vec::new());
    let open = page.frame(Vec::new());
    let hard = open.at("Hard");
    let hard = hard.first().unwrap_or_else(|| panic!("the second row's list is not open: {:?}", open.all()));
    assert!((hard.center().y - levels[1].center().y).abs() < 220.0, "it opens by its own row: {hard:?} for {:?}", levels[1]);
    page.click(hard.center());
    assert_eq!(page.menu.slots.iter().map(|s| s.kind).collect::<Vec<_>>(), [SlotKind::Human, SlotKind::AiNormal, SlotKind::AiHard], "that row's level is set, no other's");
}

/// Everything in a computer player's row is chosen in it, by name: its difficulty keeps its character, its bonus both, and
/// the battle set up carries them all.
#[test]
fn a_computer_players_row_sets_how_it_plays() {
    use crate::setup::Controller;
    let mut slots = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1)];
    slots[1].persona = ta_ai::Persona::Turtle;
    let mut page = Shown::new(vec2(1280.0, 720.0), slots);
    page.ctx.enable_accesskit();
    page.press("DIFFICULTY 2: Normal");
    page.press("Hard: Builds up fast, attacks in force and climbs the tech tree.");
    let now = |page: &Shown| (page.menu.slots[1].kind, page.menu.slots[1].persona, page.menu.slots[1].bonus);
    assert_eq!(now(&page), (SlotKind::AiHard, ta_ai::Persona::Turtle, ta_sim::AiBonus::Off));
    page.press("BONUS 2: No bonus");
    page.press("+50%: 50% more metal and energy, and it builds that much faster.");
    assert_eq!(now(&page), (SlotKind::AiHard, ta_ai::Persona::Turtle, ta_sim::AiBonus::Plus50));
    page.press("CHARACTER 2: Turtle");
    page.press(&format!("Air: {}", crate::setup::persona_hint(ta_ai::Persona::Air)));
    assert_eq!(now(&page), (SlotKind::AiHard, ta_ai::Persona::Air, ta_sim::AiBonus::Plus50));
    let setup = page.menu.build_setup(&page.assets, "First map", 2);
    assert_eq!(setup.players[1].controller, Controller::Ai(ta_ai::Difficulty::Hard, ta_ai::Persona::Air, ta_sim::AiBonus::Plus50));
    assert_eq!(setup.players[0].controller, Controller::Human, "the player's row has none of it");
}

/// A colour someone else has is swapped with them, a seat is made the player's and the player's a computer's, an open one
/// is taken at a click, and the cross takes a player away.
#[test]
fn seats_change_hands() {
    let mut page = Shown::new(vec2(1280.0, 720.0), vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1)]).with_starts(4);
    page.ctx.enable_accesskit();
    page.press("COLOUR 1: 1");
    page.press("Colour 2, player 2's");
    assert_eq!(page.menu.slots.iter().map(|s| s.color).collect::<Vec<_>>(), [1, 0]);
    let there = page.settled().said.expect("a screen reader listens");
    assert_eq!(there.nodes.iter().filter(|(_, node)| node.label() == Some("Open: add a computer player")).count(), 2, "two seats are open");
    let open = page.settled().at("Open: add a computer player")[0].center();
    page.click(open);
    assert_eq!(page.menu.slots.iter().map(|s| s.kind).collect::<Vec<_>>(), [SlotKind::Human, SlotKind::AiNormal, SlotKind::AiNormal]);
    page.press("PLAYER 3: REBORN AI");
    page.press("You: You play it yourself. With every seat a computer's, you watch.");
    assert_eq!(page.menu.slots.iter().map(|s| s.kind).collect::<Vec<_>>(), [SlotKind::AiNormal, SlotKind::AiNormal, SlotKind::Human], "one player at most");
    // (Never the player's own seat.)
    let crosses = page.settled().said.expect("a screen reader listens").nodes.iter().filter(|(_, node)| node.label().is_some_and(|said| said.starts_with("Take this player away"))).map(|(id, _)| *id).collect::<Vec<_>>();
    assert_eq!(crosses.len(), 2);
    let press = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: crosses[0], data: None };
    page.frame(vec![Event::AccessKitActionRequest(press)]);
    page.frame(Vec::new());
    assert_eq!(page.menu.slots.iter().map(|s| (s.kind, s.color)).collect::<Vec<_>>(), [(SlotKind::AiNormal, 0), (SlotKind::Human, 2)]);
}

/// Every rule stands on the page as it is set, a click on it lists what else it may be, and one that is not as in a new
/// game says so by its light; DEFAULTS puts them all back but the player's own unit limit.
#[test]
fn the_rules_are_set_on_the_page() {
    let mut page = Shown::new(vec2(1280.0, 720.0), vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1)]);
    page.menu.rules.unit_limit = 750;
    let there = page.settled();
    for said in ["LOSING THE COMMANDER", "Ends the battle", "STARTING PLACES", "As shown on the map", "THE MAP", "Known from the start", "SIGHT", "A circle round each unit", "HOW UNITS MOVE", "In formation, giving way", "UNITS A PLAYER", "750", "MUTATORS", "None in play"] {
        assert_eq!(there.at(said).len(), 1, "{said:?} on the page: {:?}", there.all());
    }
    assert!(there.at("DEFAULTS").is_empty(), "nothing to put back");
    let commander = there.at("Ends the battle")[0].center();
    page.click(commander);
    page.frame(Vec::new());
    let goes_on = page.frame(Vec::new()).at("The battle goes on")[0].center();
    page.click(goes_on);
    assert!(!page.menu.rules.commander_ends_game);
    let mutators = there.at("MUTATORS")[0].center();
    page.settled();
    page.click(mutators);
    assert!(page.menu.rules_open, "the mutators have a dialog of their own");
    page.menu.rules_open = false;
    let defaults = page.settled().at("DEFAULTS");
    assert_eq!(defaults.len(), 1);
    page.click(defaults[0].center());
    assert!(page.menu.rules.commander_ends_game);
    assert_eq!(page.menu.rules.unit_limit, 750, "the player's own, from the options");
}

/// The rules are held against a new battle's as the player's settings have it: with TA's movement chosen there, it is no
/// change here, and DEFAULTS comes back to it.
#[test]
fn the_usual_rules_are_the_settings() {
    let mut page = Shown::new(vec2(1280.0, 720.0), vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1)]);
    page.menu.take_settings(&ta_config::Gameplay { movement: ta_config::Movement::Classic, unit_limit: 250, ..Default::default() });
    let there = page.settled();
    assert_eq!((there.at("As in Total Annihilation").len(), there.at("250").len()), (1, 1), "{:?}", there.all());
    assert!(there.at("DEFAULTS").is_empty(), "nothing to put back");
    page.menu.rules.give_way = true;
    let defaults = page.settled().at("DEFAULTS");
    assert_eq!(defaults.len(), 1);
    page.click(defaults[0].center());
    assert!(!page.menu.rules.give_way);
}

/// START BATTLE's button and the keys: START begins the battle the page shows, Escape goes back to the title, LOAD to the
/// saved games and from there back here.
#[test]
fn the_ways_on_lead_where_they_say() {
    let mut page = Shown::new(vec2(1280.0, 720.0), vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1)]);
    let there = page.settled();
    let load = there.at("LOAD")[0].center();
    page.click(load);
    assert_eq!((page.menu.page, page.menu.records_back), (Page::Records, Page::Skirmish));
    page.menu.page = Page::Skirmish;
    page.settled();
    page.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert_eq!(page.menu.page, Page::Title);
    page.menu.open_records(crate::replay::RecordKind::Save);
    assert_eq!(page.menu.records_back, Page::Title, "from the title, back to the title");
}

/// A battle nobody would fight cannot be started: START is dark, and says why.
#[test]
fn start_waits_for_a_battle_to_fight() {
    let mut page = Shown::new(vec2(1280.0, 720.0), vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 0)]);
    let there = page.settled();
    assert!(page.menu.hindrance(&page.assets).is_some(), "all on one team");
    let start = there.at("START")[0].center();
    assert!(matches!(page.click(start).action, MenuAction::None));
    page.menu.slots[1].team = 1;
    assert!(page.menu.hindrance(&page.assets).is_none());
}

/// Nothing written on the page lies over anything else written there, no button's words are cut and two side by side are set
/// alike, in any language, in the smallest window the page is laid out for and in the ones most players have, with as few
/// players as there are and as many.
#[test]
fn no_words_lie_over_others() {
    crate::hud::languages::each("menu::skirmish::tests::no_words_lie_over_others", &crate::hud::languages::ALL, |code| {
        for window in [vec2(1000.0, 580.0), vec2(1067.0, 600.0), vec2(1138.0, 640.0), vec2(1280.0, 720.0), vec2(1707.0, 960.0)] {
            for starts in [2, 4, 10] {
                let kinds = [SlotKind::Human, SlotKind::AiHard, SlotKind::AiEasy, SlotKind::AiNormal];
                let slots = (0..starts.min(8)).map(|k| Slot { persona: ta_ai::Persona::ALL[k % 7], bonus: ta_sim::AiBonus::ALL[k % ta_sim::AiBonus::ALL.len()], side: k % 2, ..seat(kinds[k % 4], k as u8) }).collect();
                let mut page = Shown::new(window, slots).with_starts(starts);
                (page.assets.selectable_maps[0].planet, page.assets.selectable_maps[0].size) = ("Archipelago".into(), "16 × 16".into());
                page.assets.selectable_maps[0].description = "A long gorge between two high plains, metal along its floor and little of it on the heights above. ".repeat(4);
                let there = page.settled();
                assert!(there.words.len() > 30, "{code}: {:?}", there.all());
                for button in ["CHANGE MAP", "ANY MAP", "BACK", "LOAD", "START"] {
                    assert!(!there.cut.iter().any(|cut| cut == t(button)), "{code}, {window:?}, {starts} starts: {button} is cut");
                }
                for pair in [["CHANGE MAP", "ANY MAP"], ["BACK", "LOAD"]] {
                    let [one, other] = pair.map(|button| there.letters.iter().find(|(words, _)| words == t(button)).map(|(_, font)| font.clone()).unwrap_or_else(|| panic!("{code}: no {button}")));
                    assert_eq!(one, other, "{code}, {window:?}, {starts} starts: {pair:?} set unlike");
                }
                for (k, (a, at)) in there.words.iter().enumerate() {
                    assert!(page.window.expand(0.5).contains_rect(*at), "{code}, {window:?}, {starts} starts: {a:?} runs out of the window at {at:?}");
                    for (b, over) in &there.words[k + 1..] {
                        // (The same letters again are a shadow's or a rim's.)
                        let shared = at.intersect(*over);
                        assert!(a == b || !shared.is_positive() || shared.width() < 1.5 || shared.height() < 3.0, "{code}, {window:?}, {starts} starts: {a:?} at {at:?} and {b:?} at {over:?}");
                    }
                }
            }
        }
    });
}

/// In season START and its frames are dressed, all but the table's, whose columns have their names right over it: nothing
/// lies over a word, with as few players as there are and as many.
#[test]
fn in_season_the_words_are_clear() {
    let mut wrong = Vec::new();
    for seasonal_theme in [ta_config::SeasonalTheme::Christmas, ta_config::SeasonalTheme::NewYear, ta_config::SeasonalTheme::Halloween] {
        for window in [vec2(1000.0, 580.0), vec2(1067.0, 600.0), vec2(1280.0, 720.0), vec2(1707.0, 960.0), vec2(2560.0, 1440.0)] {
            for starts in [2, 10] {
                let kinds = [SlotKind::Human, SlotKind::AiHard, SlotKind::AiEasy, SlotKind::AiNormal];
                let mut page = Shown::new(window, (0..starts.min(8)).map(|k| seat(kinds[k % 4], k as u8)).collect()).with_starts(starts);
                let bare = page.settled();
                assert_eq!((bare.hung, bare.hidden.len()), (0, 0), "out of season");
                page.launcher = ta_config::Launcher { seasonal_theme, ..Default::default() };
                let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                while { page.frame(Vec::new()); !ta_ui::seasonal::idle(&page.ctx) } {
                    assert!(std::time::Instant::now() < until, "the season never comes");
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let there = page.settled();
                let what = format!("{seasonal_theme:?}, {window:?}, {starts} starts");
                wrong.extend(there.hidden.iter().map(|over| format!("{what}: {over}")));
                if there.hung < 3 { wrong.push(format!("{what}: only {} hung", there.hung)); }
                assert_eq!(there.words, bare.words, "{what}: a season moves nothing");
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
