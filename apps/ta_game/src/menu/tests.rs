use super::*;
use egui::Shape;
use std::sync::Arc;

pub(crate) fn assets() -> Assets {
    let vfs = Arc::new(ta_vfs::Vfs::new());
    let data = Arc::new(ta_data::GameData::load(&vfs));
    let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
    let compatibility = ta_data::Compatibility::load(&vfs);
    let maps = ["First map", "Second map"].map(|name| crate::setup::MapEntry {
        name: name.into(), title: name.into(), description: String::new(), planet: String::new(), size: String::new(),
        start_positions: 2, origin: Default::default(), info: Default::default(), favourite: false,
    }).to_vec();
    Assets { vfs, data, types, maps: maps.clone(), selectable_maps: maps, campaigns: Vec::new(), data_hash: compatibility.global(), compatibility, mods: Default::default() }
}

/// [`assets`], with the mod `ta42ai` mounted from `root`: it brings the computer player `ta42`
/// (its module one of the mod's files: what is offered is not run here), its options `difficulty`
/// (easy, normal, hard; normal by default) and `zones` (off, on), and two the game may not offer:
/// one whose module is not among the mod's files, one without an id it may have.
fn assets_with_a_computer_player(root: &std::path::Path) -> Assets {
    let dir = root.join("ta42ai");
    std::fs::create_dir_all(dir.join("ai")).unwrap();
    std::fs::write(dir.join("ai/ta42.wasm"), b"\0asm").unwrap();
    let manifest = r#"
id = "ta42ai"
name = "TA42 AI"

[[computer_player]]
id = "ta42"
name = "TA42"
description = "Zones and a threat ledger."
module = "ai/ta42.wasm"

[[computer_player.option]]
id = "difficulty"
name = "Difficulty"
choices = ["easy", "normal", "hard"]
default = "normal"

[[computer_player.option]]
id = "zones"
name = "Zones"
choices = [{ id = "off", name = "Off" }, { id = "on", name = "On" }]

[[computer_player]]
id = "ghost"
name = "Ghost"
module = "ai/ghost.wasm"

[[computer_player]]
id = "no good"
name = "No Good"
module = "ai/ta42.wasm"
"#;
    let manifest: ta_vfs::mods::ModManifest = toml::from_str(manifest).unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "ta42ai").unwrap();
    let mods = vec![ta_vfs::mods::ModInfo { manifest, path: dir, kind: ta_vfs::mods::ModKind::Directory }];
    Assets { vfs: Arc::new(vfs), mods: crate::record_mods::InPlay::new(mods), ..assets() }
}

fn seat(kind: SlotKind, color: u8) -> Slot {
    Slot { kind, side: 0, color, team: color, persona: Default::default(), bonus: Default::default(), computer: None, start: None }
}

fn colours(seats: &[Slot]) -> Vec<u8> {
    seats.iter().map(|s| s.color).collect()
}

/// The player clicked seat 2's colour on to white (seat 3, closed, had it), then opened seat 3
/// from its drop-down: it kept white, and two players of one colour went into the battle.
#[test]
fn a_seat_opened_takes_a_colour_nobody_playing_has() {
    let mut seats = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 2), seat(SlotKind::AiNormal, 2), seat(SlotKind::Closed, 3)];
    settle_colours(&mut seats, Some(2));
    assert_eq!(colours(&seats)[..2], [0, 2], "the seats already playing keep their colours");
    assert!(![0, 2].contains(&seats[2].color), "the seat opened has a colour of its own: {:?}", colours(&seats));
    // Opened before the seat that took its colour: it is still the one that moves.
    let mut seats = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiEasy, 2), seat(SlotKind::AiHard, 2)];
    settle_colours(&mut seats, Some(1));
    assert_eq!((seats[0].color, seats[2].color), (0, 2));
    assert!(![0, 2].contains(&seats[1].color));
}

/// Seats sharing a colour otherwise (a map with more starts bringing a seat back into view, a
/// skirmish kept from before): the later one moves; closed seats are no players.
#[test]
fn players_in_view_never_share_a_colour() {
    let mut seats = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 2), seat(SlotKind::Closed, 2), seat(SlotKind::AiNormal, 2), seat(SlotKind::AiHard, 5)];
    settle_colours(&mut seats, None);
    assert_eq!((seats[0].color, seats[1].color, seats[2].color, seats[4].color), (0, 2, 2, 5), "the closed seat is no player: left alone");
    assert!(![0, 2, 5].contains(&seats[3].color), "{:?}", colours(&seats));
    // Ten players all of one colour: ten colours.
    let mut seats: Vec<Slot> = (0..10).map(|i| seat(if i == 0 { SlotKind::Human } else { SlotKind::AiNormal }, 7)).collect();
    settle_colours(&mut seats, None);
    let mut all = colours(&seats);
    all.sort_unstable();
    assert_eq!(all, (0..10).collect::<Vec<u8>>());
    // Already apart: nothing moves.
    let mut seats = vec![seat(SlotKind::Human, 4), seat(SlotKind::AiNormal, 1), seat(SlotKind::AiEasy, 9)];
    settle_colours(&mut seats, Some(2));
    assert_eq!(colours(&seats), [4, 1, 9]);
}

/// The settings changed as a skirmish is set up change it too, in what they give of its rules; what was chosen for it stays
/// while they do.
#[test]
fn a_skirmish_being_set_up_goes_with_the_settings() {
    let assets = assets();
    let mut menu = Menu::new(&assets);
    let mut gameplay = ta_config::Gameplay::default();
    menu.take_settings(&gameplay);
    (menu.rules.unit_limit, menu.rules.give_way, menu.rules.start_metal) = (3000, false, 5000);
    menu.take_settings(&gameplay);
    assert_eq!((menu.rules.unit_limit, menu.rules.give_way), (3000, false), "chosen for it: the settings are as they were");
    (gameplay.unit_limit, gameplay.movement) = (250, ta_config::Movement::Classic);
    menu.take_settings(&gameplay);
    assert_eq!((menu.rules.unit_limit, menu.rules.give_way, menu.rules.start_metal), (250, false, 5000));
    assert!(!menu.connect.rules.give_way && menu.connect.rules.unit_limit == 250, "a game hosted next has it too");
    gameplay.movement = ta_config::Movement::Modern;
    menu.take_settings(&gameplay);
    assert!(menu.rules.give_way);
}

#[test]
fn skirmish_settings_are_saved_and_restored_for_the_pinned_profile() {
    const CHILD_ROOT: &str = "TA_SKIRMISH_PROFILE_TEST_ROOT";
    let Some(root) = std::env::var_os(CHILD_ROOT).map(std::path::PathBuf::from) else {
        // Profile pinning is process-global. Isolate it from parallel game tests.
        let root = std::env::temp_dir().join(format!("ta-skirmish-profiles-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "menu::tests::skirmish_settings_are_saved_and_restored_for_the_pinned_profile", "--nocapture"])
            .env(CHILD_ROOT, &root).output().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(result.status.success(), "{}\n{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
        return;
    };
    let store = ta_config::profiles::ProfileStore::open(root.clone()).unwrap();
    let first = store.create("First", ta_config::profiles::Allegiance::Arm, None, &Default::default()).unwrap();
    let second = store.create("Second", ta_config::profiles::Allegiance::Core, None, &Default::default()).unwrap();
    let assets = assets();
    ta_config::profiles::pin(root.clone(), &first.id).unwrap();
    let mut menu = Menu::new(&assets);
    menu.rules.start_metal = 5000;
    menu.slots[1].kind = SlotKind::AiHard;
    menu.slots[1].persona = ta_ai::Persona::Turtle;
    menu.slots[1].bonus = ta_sim::AiBonus::Plus50;
    menu.starts_map = "First map".into();
    menu.slots[1].start = Some(Start { at: 1, chosen: true });
    menu.keep_skirmish(&assets, "First map");
    assert!(store.data_dir(&first.id).unwrap().join(KEPT_SKIRMISH).is_file());
    assert!(!root.join(KEPT_SKIRMISH).exists(), "skirmish preferences must not be shared across profiles");

    ta_config::profiles::pin(root.clone(), &second.id).unwrap();
    let mut menu = Menu::new(&assets);
    menu.restore_skirmish(&assets);
    assert_eq!(menu.rules.start_metal, 1000, "a fresh profile must not inherit another player's setup");
    menu.rules.start_metal = 10000;
    menu.keep_skirmish(&assets, "Second map");

    ta_config::profiles::pin(root.clone(), &first.id).unwrap();
    let mut menu = Menu::new(&assets);
    menu.rules.unit_limit = 2500;
    menu.restore_skirmish(&assets);
    assert_eq!((menu.selected_map, menu.rules.start_metal, menu.rules.unit_limit), (0, 5000, 2500));
    assert_eq!(menu.slots[1].kind, SlotKind::AiHard);
    assert_eq!(menu.slots[1].persona, ta_ai::Persona::Turtle);
    assert_eq!(menu.slots[1].bonus, ta_sim::AiBonus::Plus50);
    assert_eq!((menu.slots[0].start, menu.slots[1].start), (None, Some(Start { at: 1, chosen: true })), "the start chosen on the map kept with it");
    assert_eq!(menu.starts_map, "First map");
    let setup = menu.build_setup(&assets, "First map", 2);
    assert_eq!((setup.players[0].start, setup.players[1].start), (0, 1), "the chosen start played");
    // (A skirmish kept before personas: its computers play Balanced.)
    let path = ta_config::player_data_dir().join(KEPT_SKIRMISH);
    let text = std::fs::read_to_string(&path).unwrap().replace("persona = \"turtle\"", "");
    std::fs::write(&path, text).unwrap();
    let mut menu = Menu::new(&assets);
    menu.restore_skirmish(&assets);
    assert_eq!((menu.slots[1].kind, menu.slots[1].persona), (SlotKind::AiHard, ta_ai::Persona::Balanced));
    // Its movement is the settings' of the day, unless it was chosen for this skirmish; so is one of TA's from before there
    // was the setting.
    let classic = ta_config::Gameplay { movement: ta_config::Movement::Classic, ..Default::default() };
    let there = |gameplay: &ta_config::Gameplay| {
        let mut menu = Menu::new(&assets);
        menu.take_settings(gameplay);
        menu.restore_skirmish(&assets);
        menu
    };
    let before = std::fs::read_to_string(&path).unwrap();
    let mut menu = there(&classic);
    assert!(!menu.rules.give_way, "TA's movement, as the settings have it");
    menu.keep_skirmish(&assets, "First map");
    assert_eq!((there(&Default::default()).rules.give_way, there(&classic).rules.give_way), (true, false), "the settings'");
    menu.rules.give_way = true;
    menu.keep_skirmish(&assets, "First map");
    assert_eq!((there(&Default::default()).rules.give_way, there(&classic).rules.give_way), (true, true), "its own");
    let old = |give_way: &str| before.replace("give_way = true", give_way).replace("own_movement = false\n", "");
    assert!(!old("give_way = true").contains("own_movement") && old("").len() < before.len(), "{before}");
    std::fs::write(&path, old("give_way = true")).unwrap();
    assert_eq!((there(&Default::default()).rules.give_way, there(&classic).rules.give_way), (true, false));
    std::fs::write(&path, old("give_way = false")).unwrap();
    assert_eq!((there(&Default::default()).rules.give_way, there(&classic).rules.give_way), (false, false), "chosen, before there was the setting");
    std::fs::write(&path, before).unwrap();
    // REMATCH (`--rematch`): the skirmish kept, set up again at once, on its map, as it was, its
    // computer's bonus too.
    let setup = menu.rematch(&assets).expect("the skirmish kept");
    assert_eq!((setup.map.as_str(), setup.players.len(), setup.local_player, setup.rules.start_metal), ("First map", 2, Some(0), 5000));
    assert_eq!(setup.players[1].controller, Controller::Ai(ta_ai::Difficulty::Hard, ta_ai::Persona::Balanced, ta_sim::AiBonus::Plus50));
    // (A skirmish kept before bonuses, or with a bonus there is not: its computers play without.)
    let kept = std::fs::read_to_string(&path).unwrap();
    for (from, to) in [("bonus = 50\n", ""), ("bonus = 50", "bonus = 30")] {
        assert!(kept.contains(from), "{kept}");
        std::fs::write(&path, kept.replace(from, to)).unwrap();
        let mut menu = Menu::new(&assets);
        menu.restore_skirmish(&assets);
        assert_eq!((menu.slots[1].kind, menu.slots[1].bonus), (SlotKind::AiHard, ta_sim::AiBonus::Off), "{to:?}");
        assert_eq!(menu.rematch(&assets).unwrap().players[1].controller, Controller::Ai(ta_ai::Difficulty::Hard, ta_ai::Persona::Balanced, ta_sim::AiBonus::Off));
    }
    std::fs::write(&path, &kept).unwrap();
    // None once its map is no longer on offer, nor for a commander who kept none.
    let mut without = self::assets();
    without.selectable_maps.retain(|m| m.name != "First map");
    let mut menu = Menu::new(&without);
    menu.restore_skirmish(&without);
    assert!(menu.rematch(&without).is_none(), "its map gone");
    std::fs::remove_file(&path).unwrap();
    assert!(Menu::new(&assets).rematch(&assets).is_none(), "none kept");
    // A mod's computer player is kept with the choices made for its options, and played again;
    // TA Reborn's own (normal) plays its seat once its mod is gone.
    let modded = assets_with_a_computer_player(&root.join("mods"));
    let mut menu = Menu::new(&modded);
    let offered = crate::mod_ai::on_offer(&modded)[0].clone();
    menu.slots[1].kind = SlotKind::ModAi;
    menu.slots[1].computer = Some(crate::setup::ModComputer { options: vec![("zones".into(), "on".into()), ("difficulty".into(), "hard".into())], ..offered.seat() });
    menu.slots[1].bonus = ta_sim::AiBonus::Plus25;
    menu.keep_skirmish(&modded, "First map");
    let kept = std::fs::read_to_string(&path).unwrap();
    assert!(kept.contains("kind = \"mod\"") && kept.contains("mod_id = \"ta42ai\"") && kept.contains("computer = \"ta42\""), "{kept}");
    let mut menu = Menu::new(&modded);
    menu.restore_skirmish(&modded);
    assert_eq!((menu.slots[1].kind, menu.slots[1].label()), (SlotKind::ModAi, "TA42".to_string()));
    let setup = menu.rematch(&modded).expect("the skirmish kept");
    let expected = crate::setup::ModComputer {
        mod_id: "ta42ai".into(), id: "ta42".into(), name: "TA42".into(),
        options: vec![("difficulty".into(), "hard".into()), ("zones".into(), "on".into())], bonus: ta_sim::AiBonus::Plus25,
    };
    assert_eq!(setup.players[1].controller, Controller::ModAi(expected), "its options in its order");
    let mut menu = Menu::new(&assets);
    menu.restore_skirmish(&assets);
    assert_eq!((menu.slots[1].kind, menu.slots[1].bonus), (SlotKind::AiNormal, ta_sim::AiBonus::Plus25), "its mod gone");
    std::fs::remove_file(&path).unwrap();
}

/// The mods' computer players the game offers for the computer seats: each complete, its module
/// among its mod's files (not one whose module is missing, nor one without an id it may have); a
/// seat of one goes into the battle with a choice for each of its options, its defaults until
/// chosen, in its order, choices it does not have left out.
#[test]
fn a_mods_computer_players_are_offered_for_the_skirmishs_seats() {
    let root = std::env::temp_dir().join(format!("ta-menu-computers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let assets = assets_with_a_computer_player(&root);
    let offered = crate::mod_ai::on_offer(&assets).to_vec();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(offered.iter().map(|o| (o.mod_id.as_str(), o.player.id.as_str())).collect::<Vec<_>>(), [("ta42ai", "ta42")]);
    assert_eq!((offered[0].name(), offered[0].mod_name.as_str()), ("TA42".to_string(), "TA42 AI"));
    assert!(offered[0].hint().starts_with("Zones and a threat ledger."), "{}", offered[0].hint());
    let seat = offered[0].seat();
    assert_eq!(seat.options, [("difficulty".to_string(), "normal".to_string()), ("zones".to_string(), "off".to_string())]);
    let mut menu = Menu::new(&assets);
    menu.slots[1].kind = SlotKind::ModAi;
    menu.slots[1].computer = Some(crate::setup::ModComputer { options: vec![("zones".into(), "on".into()), ("difficulty".into(), "impossible".into()), ("speed".into(), "fast".into())], ..seat });
    let setup = menu.build_setup(&assets, "First map", 2);
    let Controller::ModAi(m) = &setup.players[1].controller else { panic!("{:?}", setup.players[1].controller) };
    assert_eq!(m.options, [("difficulty".to_string(), "normal".to_string()), ("zones".to_string(), "on".to_string())]);
    assert!(setup.validate().is_ok());
    assert_eq!(crate::mod_ai::words(m, Some(&offered[0].player)), "NORMAL · ON");
}

/// The launcher's PLAY AGAINST IT (`--skirmish-ai <mod>/<id>`) seats the mod's computer player in
/// every computer's seat against the player, its options as a seat of it had them, else at their
/// defaults, the player's allies left as they were; with no such seat, in one opened for it on a
/// team of its own; with no room for one, in the last allied computer's, made an enemy. Only the
/// seats the map has room for (those the page shows). One the game does not offer changes nothing.
#[test]
fn play_against_it_seats_the_computer_player_against_the_player() {
    let root = std::env::temp_dir().join(format!("ta-menu-against-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut assets = assets_with_a_computer_player(&root);
    // (Maps of four.)
    for map in &mut assets.selectable_maps { map.start_positions = 4; }
    let offered = crate::mod_ai::on_offer(&assets)[0].clone();
    std::fs::remove_dir_all(&root).unwrap();
    let mut menu = Menu::new(&assets);
    // (The player, an ally, two enemies: one TA Reborn's hard, one the mod's already, its options chosen.)
    (menu.slots[1].kind, menu.slots[1].team) = (SlotKind::AiEasy, 0);
    menu.slots.extend([seat(SlotKind::AiHard, 2), seat(SlotKind::ModAi, 3)]);
    menu.slots[3].computer = Some(crate::setup::ModComputer { options: vec![("zones".into(), "on".into())], ..offered.seat() });
    assert!(!menu.choose_skirmish_computer(&assets, "ta42ai/ghost"), "its module missing: not on offer");
    assert!(!menu.choose_skirmish_computer(&assets, "ta42"), "not named as <mod>/<id>");
    assert_eq!(menu.slots[2].kind, SlotKind::AiHard, "nothing changed");
    assert!(menu.choose_skirmish_computer(&assets, "TA42AI/ta42"));
    let kinds: Vec<SlotKind> = menu.slots.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [SlotKind::Human, SlotKind::AiEasy, SlotKind::ModAi, SlotKind::ModAi], "the ally left as it was");
    let options = |at: usize| menu.slots[at].computer.as_ref().map(|m| m.options.clone()).unwrap();
    assert_eq!(options(2), [("difficulty".to_string(), "normal".to_string()), ("zones".to_string(), "off".to_string())], "at its defaults");
    assert_eq!(options(3), [("difficulty".to_string(), "normal".to_string()), ("zones".to_string(), "on".to_string())], "as the seat had them");
    // (No seat against the player: one opened, on a team of its own.)
    let mut menu = Menu::new(&assets);
    menu.slots[1].team = 0;
    assert!(menu.choose_skirmish_computer(&assets, "ta42ai/ta42"));
    assert_eq!((menu.slots[1].kind, menu.slots[2].kind), (SlotKind::AiNormal, SlotKind::ModAi));
    assert!(menu.slots[2].team != 0 && menu.slots[2].color != menu.slots[0].color && menu.slots[2].color != menu.slots[1].color, "a team and a colour of its own");
    let setup = menu.build_setup(&assets, "First map", 4);
    assert!(matches!(&setup.players[2].controller, Controller::ModAi(m) if m.id == "ta42"), "{:?}", setup.players[2].controller);
    // (A map of two: an enemy beyond its seats is not played; with no room for another seat, the
    // ally in the second plays against the player.)
    for map in &mut assets.selectable_maps { map.start_positions = 2; }
    let mut menu = Menu::new(&assets);
    menu.slots[1].team = 0;
    menu.slots.push(seat(SlotKind::AiHard, 1));
    assert!(menu.choose_skirmish_computer(&assets, "ta42ai/ta42"));
    let kinds: Vec<SlotKind> = menu.slots.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [SlotKind::Human, SlotKind::ModAi, SlotKind::AiHard], "within the map's seats");
    assert!(menu.slots[1].team != 0, "against the player");
}

/// A scenario of the settings folder that can't be played here (a map or unit the game lacks) is
/// listed greyed, and can still be chosen: its page says why, under it START SCENARIO stays dark.
/// (Its row took no clicks: the why was never to be seen.)
#[test]
fn a_scenario_that_cannot_be_played_can_be_chosen_to_see_why() {
    let assets = assets();
    let mut menu = Menu::new(&assets);
    let entry = |id: &str, problem: Option<&str>| {
        let source = format!("id = '{id}'\ntitle = '{id}'\ntagline = 'A line.'\nbriefing = 'Words.'\nmap = 'First map'\nkind = 'battle'\nvictory = [{{ destroy = 'commander' }}]\n[player]\nside = 'ARM'\nstart = 'centre'\n[[enemy]]\nside = 'CORE'\nstart = 'north'\n");
        crate::scenario::Entry { scenario: crate::scenario::Scenario::parse(&source).unwrap(), source, origin: crate::scenario::Origin::Own, sides: if problem.is_none() { vec!["ARM".into()] } else { Vec::new() }, problem: problem.map(str::to_string) }
    };
    menu.scenarios = vec![entry("playable", None), entry("unplayable", Some("Needs the map Elsewhere"))];
    menu.page = Page::Scenarios;
    let ctx = egui::Context::default();
    ta_ui::theme::install(&ctx);
    ctx.enable_accesskit();
    let progress = ta_config::CampaignProgress::default();
    let mut time = 0.0;
    let mut frame = |menu: &mut Menu, events: Vec<egui::Event>| {
        time += 1.0 / 30.0;
        let input = egui::RawInput { time: Some(time), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            menu.scenarios_page(ui, &assets, &progress);
        });
        let update = out.platform_output.accesskit_update.take();
        out.drop_without_applying_deltas();
        update
    };
    // (The page in place: its entrance over.)
    let mut tree = None;
    for _ in 0..45 {
        tree = frame(&mut menu, Vec::new()).or(tree);
    }
    let row = tree.unwrap().nodes.iter().find(|(_, node)| node.label().is_some_and(|label| label.starts_with("unplayable · "))).map(|(id, _)| *id).expect("the greyed scenario's row");
    let click = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: row, data: None };
    frame(&mut menu, vec![egui::Event::AccessKitActionRequest(click)]);
    frame(&mut menu, Vec::new());
    assert_eq!(menu.scenario_selected, 1, "the scenario that can't be played is chosen, its page shows why");
}

/// A scenario that offers a choice of sides has them on its card, the profile's chosen at first, and
/// starts on the one clicked; one without a choice has no such row.
#[test]
fn the_side_chosen_on_a_scenarios_card_is_the_side_it_starts_on() {
    let mut assets = assets();
    // (Both sides and their Commanders, in files: what the page offers is read from the data.)
    let root = std::env::temp_dir().join(format!("ta_scenario_sides_{}", std::process::id()));
    std::fs::create_dir_all(root.join("units")).unwrap();
    std::fs::create_dir_all(root.join("gamedata")).unwrap();
    for name in ["ARMCOM", "CORCOM"] {
        std::fs::write(root.join(format!("units/{name}.fbi")), format!("[UNITINFO]{{UnitName={name};Commander=1;}}")).unwrap();
    }
    std::fs::write(root.join("gamedata/sidedata.tdf"), "[SIDE0]{name=ARM;nameprefix=ARM;commander=ARMCOM;} [SIDE1]{name=CORE;nameprefix=COR;commander=CORCOM;}").unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&root, "sides").unwrap();
    assets.data = Arc::new(ta_data::GameData::load(&vfs));
    std::fs::remove_dir_all(&root).ok();
    let mut menu = Menu::new(&assets);
    let entry = |id: &str, sides: &[&str]| {
        let source = format!("id = '{id}'\ntitle = '{id}'\ntagline = 'A line.'\nbriefing = 'For the Arm.'\nmap = 'First map'\nkind = 'battle'\nvictory = [{{ destroy = 'commander' }}]\n[briefings]\n{} = 'For the other.'\n[player]\nside = 'ARM'\nsides = {sides:?}\nstart = 'centre'\n[[enemy]]\nside = 'CORE'\nswaps = true\nstart = 'north'\n", sides.last().unwrap_or(&"ARM"));
        crate::scenario::Entry { scenario: crate::scenario::Scenario::parse(&source).unwrap(), source, origin: crate::scenario::Origin::Own, sides: sides.iter().map(|s| s.to_string()).collect(), problem: None }
    };
    menu.scenarios = vec![entry("either", &["ARM", "CORE"]), entry("one", &["ARM"])];
    menu.page = Page::Scenarios;
    let ctx = egui::Context::default();
    ta_ui::theme::install(&ctx);
    ctx.enable_accesskit();
    let progress = ta_config::CampaignProgress::default();
    let mut time = 0.0;
    let mut frame = |menu: &mut Menu, events: Vec<egui::Event>| {
        time += 1.0 / 30.0;
        let input = egui::RawInput { time: Some(time), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0))), events, ..Default::default() };
        let mut action = MenuAction::None;
        let mut out = ctx.run_ui(input, |ui| {
            let asked = menu.scenarios_page(ui, &assets, &progress);
            if !matches!(asked, MenuAction::None) { action = asked; }
        });
        let update = out.platform_output.accesskit_update.take();
        out.drop_without_applying_deltas();
        (update, action)
    };
    let named = |tree: &egui::accesskit::TreeUpdate, name: &str| tree.nodes.iter().find(|(_, node)| node.label().is_some_and(|label| label == name) || node.value().is_some_and(|words| words == name)).map(|(id, _)| *id);
    let click = |node| egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: node, data: None });
    type Frame<'a> = &'a mut dyn FnMut(&mut Menu, Vec<egui::Event>) -> (Option<egui::accesskit::TreeUpdate>, MenuAction);
    fn settled(frame: Frame<'_>, menu: &mut Menu) -> egui::accesskit::TreeUpdate {
        let mut tree = None;
        for _ in 0..45 { tree = frame(menu, Vec::new()).0.or(tree); }
        tree.unwrap()
    }
    let tree = settled(&mut frame, &mut menu);
    let (core, start) = (named(&tree, "CORE").expect("the other side, to choose"), named(&tree, "START SCENARIO").unwrap());
    assert!(named(&tree, "ARM").is_some() && named(&tree, "For the Arm.").is_some(), "the file's side at first, its briefing");
    let started = |frame: Frame<'_>, menu: &mut Menu, node| {
        let mut action = frame(menu, vec![click(node)]).1;
        for _ in 0..30 { if matches!(action, MenuAction::None) { action = frame(menu, Vec::new()).1; } }
        let MenuAction::Start(setup) = action else { panic!("START SCENARIO starts it: {:?}", menu.failure) };
        setup.players.iter().map(|p| p.side.clone()).collect::<Vec<_>>()
    };
    assert_eq!(started(&mut frame, &mut menu, start), ["ARM", "CORE"]);
    frame(&mut menu, vec![click(core)]);
    let tree = settled(&mut frame, &mut menu);
    assert!(named(&tree, "For the other.").is_some(), "the briefing for the side chosen");
    assert_eq!(started(&mut frame, &mut menu, start), ["CORE", "ARM"], "the enemy changes sides with the player");
    // The next has no choice: no row of sides, and it starts on its own.
    menu.select_scenario("one", None);
    let tree = settled(&mut frame, &mut menu);
    assert!(named(&tree, "CORE").is_none());
    assert_eq!(started(&mut frame, &mut menu, named(&tree, "START SCENARIO").unwrap()), ["ARM", "CORE"]);
}

/// 1 V 1 clicked with four seats on a map with four starts takes the two computers it leaves out
/// away, and the page goes on with the two seats left (it showed the four it had counted before
/// the click, and crashed on the first of those gone).
#[test]
fn a_smaller_match_up_takes_seats_away_as_the_page_shows_them() {
    let mut assets = assets();
    for map in assets.maps.iter_mut().chain(assets.selectable_maps.iter_mut()) {
        map.start_positions = 4;
    }
    let mut menu = Menu::new(&assets);
    menu.page = Page::Skirmish;
    menu.slots = vec![seat(SlotKind::Human, 0), seat(SlotKind::AiNormal, 1), seat(SlotKind::AiNormal, 2), seat(SlotKind::AiNormal, 3)];
    let ctx = egui::Context::default();
    ta_ui::theme::install(&ctx);
    ctx.enable_accesskit();
    let mut time = 0.0;
    let mut frame = |menu: &mut Menu, events: Vec<egui::Event>| {
        time += 1.0 / 30.0;
        let input = egui::RawInput { time: Some(time), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            menu.skirmish(ui, &assets);
        });
        let update = out.platform_output.accesskit_update.take();
        out.drop_without_applying_deltas();
        update
    };
    let mut tree = None;
    for _ in 0..45 {
        tree = frame(&mut menu, Vec::new()).or(tree);
    }
    let tree = tree.expect("the page's accessibility tree");
    let one = tree.nodes.iter().filter(|(_, node)| node.label() == Some("1 V 1")).map(|(id, _)| *id).collect::<Vec<_>>();
    assert_eq!(one.len(), 1, "the match-ups offered for four starts");
    let click = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: one[0], data: None };
    frame(&mut menu, vec![egui::Event::AccessKitActionRequest(click)]);
    for _ in 0..3 {
        frame(&mut menu, Vec::new());
    }
    assert_eq!(menu.slots.iter().map(|s| s.kind).collect::<Vec<_>>(), [SlotKind::Human, SlotKind::AiNormal], "the player and the first computer kept");
    assert_ne!(menu.slots[0].team, menu.slots[1].team, "one against one");
}

/// With "You" on the third seat of a four player map, a map for two was chosen: the player's seat
/// went out of view with the rest, and START BATTLE started two computers' battle for them to
/// watch. They change places with the last seat in view, or one that leaves two teams to fight.
#[test]
fn a_smaller_map_keeps_the_player_in_the_battle() {
    let mut assets = assets();
    for (i, map) in assets.maps.iter_mut().chain(assets.selectable_maps.iter_mut()).enumerate() {
        map.start_positions = if i % 2 == 0 { 4 } else { 2 };
    }
    let ctx = egui::Context::default();
    ta_ui::theme::install(&ctx);
    let page = |menu: &mut Menu| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            menu.skirmish(ui, &assets);
        }).drop_without_applying_deltas();
    };
    let me = |menu: &Menu| menu.slots.iter().position(|s| s.kind == SlotKind::Human);
    let teams = |team: [u8; 4], menu: &mut Menu| {
        menu.slots = team.iter().enumerate().map(|(i, &team)| Slot { team, side: i % 2, ..seat(if i == 2 { SlotKind::Human } else { SlotKind::AiHard }, i as u8) }).collect();
    };
    let mut menu = Menu::new(&assets);
    (menu.page, menu.selected_map) = (Page::Skirmish, 0);
    teams([0, 1, 2, 3], &mut menu);
    page(&mut menu);
    assert_eq!(me(&menu), Some(2), "room for all four: where they sat");
    menu.selected_map = 1;
    page(&mut menu);
    assert_eq!(me(&menu), Some(1), "the last seat in view");
    assert_eq!((menu.slots.len(), menu.slots[1].color, menu.slots[1].team), (4, 2, 2), "their colour and team with them, nobody lost");
    let setup = menu.build_setup(&assets, "Second map", 2);
    assert_eq!((setup.players.len(), setup.local_player), (2, Some(1)), "in the battle it starts");
    // An ally on the first seat: the enemy's place would leave one team, the ally's does not.
    menu.selected_map = 0;
    teams([5, 6, 5, 6], &mut menu);
    menu.selected_map = 1;
    page(&mut menu);
    assert_eq!((me(&menu), menu.slots[1].team), (Some(0), 6));
    // With nobody's seat the player's, it is a battle to watch, whatever its size.
    menu.slots.iter_mut().for_each(|s| s.kind = SlotKind::AiHard);
    page(&mut menu);
    assert_eq!(menu.build_setup(&assets, "Second map", 2).local_player, None);
}

/// A map saved in the map editor joins the maps on offer in title order: the skirmish's choice
/// stays on its map (kept by its place in the list, it went to the map that came to that place).
#[test]
fn a_map_joining_the_list_leaves_the_skirmish_on_its_map() {
    let mut assets = assets();
    let mut menu = Menu::new(&assets);
    menu.choose_skirmish_map(&assets, "Second map");
    let chosen = menu.skirmish_map(&assets).expect("a map chosen");
    let mut saved = assets.selectable_maps[0].clone();
    (saved.name, saved.title) = ("A new map".into(), "A new map".into());
    assets.selectable_maps.insert(0, saved);
    assert_eq!(menu.skirmish_map(&assets).as_deref(), Some("First map"), "by its place alone, another map");
    menu.keep_skirmish_map(&assets, &chosen);
    assert_eq!(menu.skirmish_map(&assets).as_deref(), Some("Second map"));
}

/// A tall window shows the menus larger, as one of 1080 points does (so its title, film and pages
/// stand in the same places); a scale of the player's own counts over 100% as it is, once it is the
/// larger, and under it by as much; and a narrow window keeps the room its pages need.
#[test]
fn the_menus_are_composed_for_a_window_1080_tall() {
    let scale = |w: f32, h: f32, player: f32| menus_scale(vec2(w, h), player);
    for (w, h) in [(853.0, 480.0), (1280.0, 720.0), (1920.0, 1080.0), (1080.0, 1920.0), (1440.0, 2560.0)] {
        assert_eq!(scale(w, h, 1.0), 1.0, "{w}x{h}");
        assert_eq!(scale(w, h, 1.6), 1.6, "{w}x{h}");
        assert_eq!(scale(w, h, 0.75), 0.75, "{w}x{h}");
    }
    for (w, h) in [(2560.0, 1440.0), (3440.0, 1440.0), (3840.0, 2160.0), (2880.0, 1620.0)] {
        let tall = scale(w, h, 1.0);
        assert!((h / tall - 1080.0).abs() < 0.1, "{w}x{h}: {tall}");
        assert_eq!(scale(w, h, 1.1), tall, "{w}x{h}");
        assert_eq!(scale(w, h, 2.0), 2.0, "{w}x{h}");
        assert_eq!(scale(w, h, 0.75), 0.75 * tall, "{w}x{h}");
    }
    assert_eq!(scale(7680.0, 4320.0, 1.0), 2.0, "twice at most");
}

/// The game's autosave is tagged AUTOSAVE in the list of saved games, its title the battle's
/// alone (as the game writes it now; an older autosave's English "Autosave · " is left out).
#[test]
fn the_autosave_is_tagged_and_titled_by_its_battle() {
    use std::path::Path;
    let saves = Path::new("profiles").join("p").join("saves");
    assert_eq!(super::record_heading(&saves.join("autosave.tasav"), true, "Coast To Coast — 2 players"), (true, "Coast To Coast — 2 players"));
    assert_eq!(super::record_heading(&saves.join("autosave.tasav"), true, "Autosave · Coast To Coast — 2 players"), (true, "Coast To Coast — 2 players"));
    // (A save the player named is as they named it, whatever it says.)
    assert_eq!(super::record_heading(&saves.join("1795988990-Coast_To_Coast-a1b2.tasav"), true, "Autosave · before the push"), (false, "Autosave · before the push"));
    assert_eq!(super::record_heading(&Path::new("replays").join("autosave.tarep"), false, "Autosave · x"), (false, "Autosave · x"));
}

/// The mods' mutator presets, after TA Reborn's own: each mod's in its load order, each with the
/// mod's name and its words as the mod gives them, its mutators as the game reads them (those it
/// cannot read as TA has them); two mods' files of one name are two presets, a file that does
/// not read is left out. Read once for the mods in play.
#[test]
fn the_mods_presets_are_read_with_their_mods() {
    let root = std::env::temp_dir().join(format!("ta-menu-presets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut vfs = ta_vfs::Vfs::new();
    let mut mods = Vec::new();
    for (id, name, preset) in [("alpha", "Alpha Mod", "name = \"Long Siege\"\ndescription = \"Dig in.\"\n[mutators]\nresources = 8\nno_rush = 10\nno_air = true\ntoughness = 300\n"), ("beta", "Beta Mod", "name = \"Skies Only\"\n[mutators]\nno_naval = true\n")] {
        let dir = root.join(id);
        std::fs::create_dir_all(dir.join("mutators")).unwrap();
        std::fs::write(dir.join("mutators/siege.toml"), preset).unwrap();
        std::fs::write(dir.join("mutators/broken.toml"), "description = \"no name\"\n").unwrap();
        vfs.mount_mod_dir(&dir, id).unwrap();
        mods.push(ta_vfs::mods::ModInfo { manifest: ta_vfs::mods::ModManifest { id: id.into(), name: name.into(), ..Default::default() }, path: dir, kind: ta_vfs::mods::ModKind::Directory });
    }
    let in_play = crate::record_mods::InPlay::new(mods);
    let presets = in_play.presets(&vfs).to_vec();
    std::fs::remove_dir_all(&root).unwrap();
    let names: Vec<(&str, &str)> = presets.iter().map(|p| (p.mod_name.as_str(), p.name.as_str())).collect();
    assert_eq!(names, [("Alpha Mod", "Long Siege"), ("Beta Mod", "Skies Only")]);
    assert_eq!(presets[0].mutators, ta_sim::Mutators { resources: 8, no_rush_minutes: 10, no_air: true, ..Default::default() }, "a toughness it cannot read: as TA has it");
    assert_eq!(presets[0].words(&presets[0].description), "Dig in.");
    assert_eq!(presets[1].mutators, ta_sim::Mutators { no_naval: true, ..Default::default() });
    assert_eq!(in_play.presets(&ta_vfs::Vfs::new()).len(), 2, "read once");
    assert!(rules::mutator_presets().iter().all(|(name, _, _)| presets.iter().all(|p| p.name != *name)), "TA Reborn's own come first, by their own names");
}

/// However many mods are on, the title's foot keeps to its room: the names that fit and how many
/// more there are, never one cut short.
#[test]
fn the_foot_names_the_mods_it_has_room_for() {
    let names = ["Forged Alliance units", "Forged Alliance maps", "Forged Alliance music", "Forged Alliance menus", "TA42 AI"];
    let mut told = Vec::new();
    let ctx = egui::Context::default();
    ta_ui::theme::install(&ctx);
    let mut output = ctx.run_ui(Default::default(), |ui| {
        told.clear();
        // (By the width of them all, which goes by the font.)
        let wide = |words: &str| w::galley(ui, RichText::new(words).font(body(14.0))).size().x;
        let whole = wide(&mods_line(&names, |_| true));
        for share in [1.0, 0.95, 0.75, 0.6, 0.45, 0.1] {
            let room = whole * share;
            let words = mods_line(&names, |words| wide(words) <= room);
            assert!(share == 0.1 || wide(&words) <= room, "{words:?} in {room} of {whole}");
            told.push(words);
        }
        assert_eq!(mods_line(&names[4..], |_| true), "1 mod on: TA42 AI");
        assert_eq!(mods_line(&names[4..], |_| false), "1 mod on");
    });
    output.textures_delta.clear();
    assert_eq!(told[0], "5 mods on: Forged Alliance units, Forged Alliance maps, Forged Alliance music, Forged Alliance menus, TA42 AI");
    assert!(told[1..5].iter().all(|words| words.starts_with("5 mods on: Forged Alliance units") && words.ends_with(" more")), "{told:?}");
    assert!(told[1..5].windows(2).all(|two| two[1].len() <= two[0].len()), "{told:?}");
    assert_eq!(told[5], "5 mods on");
}

/// The line at the title's foot stands in the window's middle where it can, keeps to its room, and gives up the build
/// first, then the mods' names, then itself.
#[test]
fn the_foots_line_keeps_to_its_room() {
    let ctx = egui::Context::default();
    ta_ui::theme::install(&ctx);
    let words = |room: Rect, middle: f32| {
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 900.0))), ..Default::default() }, |ui| foot_line(ui, room, middle, 1.0, 1.0));
        output.textures_delta.clear();
        // (Each is drawn over its own rim: once more in its colour than in black.)
        output.shapes.into_iter().filter_map(|c| match c.shape {
            Shape::Text(text) if text.override_text_color.is_none_or(|colour| colour.r() > 60) => Some((text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()))),
            _ => None,
        }).collect::<Vec<_>>()
    };
    let room = |from: f32, to: f32| Rect::from_x_y_ranges(from..=to, 840.0..=880.0);
    let whole = words(room(200.0, 1400.0), 800.0);
    assert!(whole[0].0.starts_with("Version "), "{whole:?}");
    let all = whole.iter().fold(Rect::NOTHING, |all, (_, at)| all.union(*at));
    assert!((all.center().x - 800.0).abs() <= 1.5, "in the middle: {all:?}");
    // As the room closes in on it from the right it gives way to the left, and less and less is said.
    let mut last = whole.len();
    for to in [900.0, 820.0, 760.0, 700.0, 640.0, 610.0] {
        let room = room(600.0, to);
        let said = words(room, 800.0);
        assert!(said.iter().all(|(words, at)| at.min.x >= room.min.x - 1.0 && at.max.x <= room.max.x + 1.0 || words.is_empty()), "{said:?} in {room:?}");
        assert!(said.len() <= last, "{said:?} in {room:?}");
        last = said.len();
    }
    assert_eq!(last, 0, "no room for a word of it");
}

/// A plate of the title menu on its way in takes no click and no key until it is half there, nor makes a
/// sound; then it does. (A click on what was still bare sky, to be rid of the loading screen, quit the
/// game.) And the second click of a double one is not for the plate that came in the place of the one
/// clicked, though Enter is.
#[test]
fn a_plate_answers_once_it_is_seen() {
    use egui::{Event, Key, Modifiers, PointerButton};
    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0));
    let place = title::Layout::new(screen, title::Ground::Wall).entries[0].center();
    // Taken `at` seconds after the plates began to come in, by a click or by Enter.
    let taken = |at: f64, by_key: bool, turned: bool| {
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        sound::enable(&ctx, true);
        let mut taken = 0;
        let mut frame = |time: f64, events: Vec<Event>| {
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(100.0 + time), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                let mut items = MenuItems::new(title::Layout::new(screen, title::Ground::Wall), 100.0, turned);
                let entry = items.menu_item(ui, "QUIT", None, true);
                assert!(entry.rect.contains(place), "{entry:?}");
                taken += usize::from(entry.clicked());
                if by_key && ui.ctx().memory(|m| m.focused().is_none()) {
                    entry.request_focus();
                }
            });
            output.textures_delta.clear();
        };
        frame(at, Vec::new());
        let button = |pressed: bool| Event::PointerButton { pos: place, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let key = |pressed: bool| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        frame(at + 0.004, vec![Event::PointerMoved(if by_key { egui::Pos2::ZERO } else { place })]);
        frame(at + 0.008, vec![if by_key { key(true) } else { button(true) }]);
        frame(at + 0.012, vec![if by_key { key(false) } else { button(false) }]);
        (taken, sound::take(&ctx).is_some())
    };
    for by_key in [false, true] {
        assert_eq!(taken(-0.3, by_key, false), (0, false), "nothing of it is there: {by_key}");
        assert_eq!(taken(0.01, by_key, false), (0, false), "it has only begun to come: {by_key}");
        assert_eq!(taken(0.1, by_key, false), (1, true), "it is there: {by_key}");
    }
    assert_eq!(taken(0.2, false, true), (0, false), "the click was for the plate before it");
    assert_eq!(taken(0.2, true, true), (1, true), "the key is for this one");
}

/// The title speaks of the plate under the pointer, and knows of the one with the keyboard's focus beside it.
#[test]
fn the_title_knows_which_plate_is_looked_at() {
    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 720.0));
    let layout = title::Layout::new(screen, title::Ground::Wall);
    let ctx = egui::Context::default();
    ta_ui::theme::install(&ctx);
    let mut seen = (None, None, None);
    for (time, events) in [(101.0, Vec::new()), (101.1, vec![egui::Event::PointerMoved(layout.entries[1].center())]), (101.2, Vec::new())] {
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            let mut items = MenuItems::new(layout, 100.0, false);
            let back = way_back::WayBack { label: "REMATCH", name: "FIRST MAP".into(), line: "Your last skirmish again".into(), way: way_back::Way::Rematch };
            let campaign = items.menu_item(ui, "CAMPAIGN", Some("Arm · mission 3 of 25"), true);
            if ui.ctx().memory(|m| m.focused().is_none()) { campaign.request_focus(); }
            let way = items.way_back(ui, Some(&back));
            items.menu_item(ui, "", None, false);
            seen = (items.pointed.take(), items.focused.take(), Some((items.first.as_ref().map(|first| first.id), way.id)));
        });
        output.textures_delta.clear();
    }
    assert_eq!(seen.0, Some(("FIRST MAP".into(), "Your last skirmish again".into())));
    assert_eq!(seen.1, Some((0, ("CAMPAIGN".into(), "Arm · mission 3 of 25".into()))));
    let (first, way) = seen.2.unwrap();
    assert_eq!(first, Some(way), "the arrow keys start on the way back into the war");
}
