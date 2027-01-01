//! Optional native controller regression: local original data and a graphics adapter.
//! Run with `cargo test --release -p ta_game native_queued_orders -- --ignored --nocapture`.

use super::*;
use std::sync::Arc;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use winit::keyboard::ModifiersState;
use winit::platform::windows::EventLoopBuilderExtWindows;

fn modifiers(input: &mut Input, state: ModifiersState) {
    input.on_event(&WindowEvent::ModifiersChanged(state.into()), false, false);
}

fn button(input: &mut Input, state: ElementState) {
    input.on_event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button: MouseButton::Left }, false, false);
}

fn patrol_command(game: &Game, unit: UnitId, point: Vec3, queue: bool) {
    assert!(matches!(game.commands.last(), Some(Command::Order { units, order: Order::Patrol(p), queue: queued, .. })
        if units == &[unit] && *p == fx_vec(point) && *queued == queue), "expected Patrol(queue={queue}), got {:?}", game.commands.last());
}

#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_multiplayer_drains_paused_ticks_and_resumed_history() {
    use std::time::{Duration, Instant};
    use ta_net::{Client, Host, Msg, Session};

    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut host = Host::bind(0, assets.data_hash).unwrap();
    let address = ([127, 0, 0, 1], host.port).into();
    let mut client = Client::connect(address, "Guest", assets.data_hash).unwrap();
    let wait = |done: &mut dyn FnMut() -> bool| {
        let deadline = Instant::now() + crate::PATIENCE;
        while !done() {
            assert!(Instant::now() < deadline, "network event did not arrive");
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    wait(&mut || { host.poll(); client.poll(); client.peer.is_some() });
    let token = client.reconnect_token();
    let slot = |peer, name: &str, color| ta_net::LobbySlot {
        kind: ta_net::SlotKind::Human { peer, name: name.into() }, side: "ARM".into(), color, team: color, ready: true,
        start: None,
    };
    let info = ta_net::StartInfo { map: "Painted Desert".into(), seed: 7,
        slots: vec![slot(0, "Host", 0), slot(client.peer.unwrap(), "Guest", 1)],
        spectators: Vec::new(), rules: Default::default() };
    let setup = |player| {
        let mut setup = GameSetup::duel(&info.map);
        setup.seed = info.seed;
        setup.local_player = Some(player);
        for slot in &mut setup.players { slot.side = "ARM".into(); slot.controller = Controller::Human; }
        setup
    };
    let mut host_game = Game::new(&assets, &mut renderer, &setup(0)).unwrap();
    let mut client_game = Game::new(&assets, &mut renderer, &setup(1)).unwrap();
    host_game.net = Some(Session::host(host, &info));
    client_game.net = Some(Session::client(client, 1).with_roster(&info));
    let commander = host_game.local_commander().unwrap();
    let origin = host_game.sim.unit(commander).unwrap().pos;
    host_game.issue(Command::Order { player: 0, units: vec![commander],
        order: Order::Move(origin + FxVec3::from_ints(128, 0, 128)), queue: false });
    // Pause with a few already-sealed ticks still in flight to the client.
    for _ in 0..15 { host_game.update(TICK_SECONDS); }
    host_game.set_pace(Some(true), None);
    wait(&mut || {
        let net = client_game.net.as_mut().unwrap();
        net.poll();
        net.paused && net.backlog() == 15
    });
    client_game.update(1.0);
    assert_eq!(client_game.sim.tick, host_game.sim.tick, "pause must drain every authoritative tick, including the last three");
    assert_eq!(client_game.sim.checksum(), host_game.sim.checksum());
    assert!(client_game.paused);

    // A rejoin replays the same battle to the paused boundary, without needing RESUME.
    let mut leaving = client_game.net.take().unwrap();
    leaving.leave();
    drop(leaving);
    wait(&mut || { let net = host_game.net.as_mut().unwrap(); net.poll(); !net.away.is_empty() });
    let mut back = Client::connect_with_token(address, "Guest", assets.data_hash, token, None).unwrap();
    let mut resumed = None;
    wait(&mut || {
        host_game.net.as_mut().unwrap().poll();
        for msg in back.poll() {
            if let Msg::Resume { player, upto, history, paused, speed, .. } = msg {
                resumed = Some((player, upto, history, paused, speed));
            }
        }
        resumed.is_some()
    });
    let (player, upto, history, paused, speed) = resumed.unwrap();
    let mut rejoined = Game::new(&assets, &mut renderer, &setup(1)).unwrap();
    rejoined.net = Some(Session::resumed(back, player, upto, history, paused, speed).with_roster(&info));
    rejoined.update(0.0);
    assert_eq!(rejoined.sim.tick, host_game.sim.tick, "paused reconnect must finish catching up");
    assert_eq!(rejoined.sim.checksum(), host_game.sim.checksum());
    assert!(rejoined.paused);
    let tick = rejoined.sim.tick;
    rejoined.update(1.0);
    assert_eq!(rejoined.sim.tick, tick, "catching up must not create ticks while paused");
}

/// The host's leaving ends a multiplayer battle for everyone (every machine takes its ticks
/// from the host's), so the host is asked first while anyone still fights it: beaten, or
/// watching, as well as playing. A player's leaving costs only them, and a battle over for
/// everyone asks nobody.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_a_host_is_asked_before_leaving_a_battle_others_fight() {
    use ta_net::{Client, Host, Session};
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut host = Host::bind(0, assets.data_hash).unwrap();
    let mut client = Client::connect(([127, 0, 0, 1], host.port).into(), "Guest", assets.data_hash).unwrap();
    let deadline = std::time::Instant::now() + crate::PATIENCE;
    while client.peer.is_none() {
        host.poll();
        client.poll();
        assert!(std::time::Instant::now() < deadline, "the guest is welcomed");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    // The host, a guest and a computer player, each on a team of their own.
    let slot = |kind, color| ta_net::LobbySlot { kind, side: "ARM".into(), color, team: color, ready: true, start: None };
    let info = ta_net::StartInfo { map: "Painted Desert".into(), seed: 7, spectators: Vec::new(), rules: Default::default(),
        slots: vec![slot(ta_net::SlotKind::Human { peer: 0, name: "Host".into() }, 0), slot(ta_net::SlotKind::Human { peer: client.peer.unwrap(), name: "Guest".into() }, 1),
            slot(ta_net::SlotKind::Ai { difficulty: 1, persona: 0, bonus: Default::default() }, 2)] };
    let mut setup = GameSetup::duel(&info.map);
    let mut third = setup.players[1].clone();
    (third.team, third.start, third.color) = (2, 2, 2);
    setup.players[1].controller = Controller::Human;
    setup.players.push(third);
    let mut host_game = Game::new(&assets, &mut renderer, &setup).unwrap();
    setup.local_player = Some(1);
    let mut guest_game = Game::new(&assets, &mut renderer, &setup).unwrap();
    host_game.net = Some(Session::host(host, &info));
    guest_game.net = Some(Session::client(client, 1).with_roster(&info));
    assert!(host_game.hosting_others() && host_game.leaving_asks(), "the host, playing");
    assert!(!guest_game.hosting_others() && guest_game.leaving_asks(), "a player in a live battle is asked as ever");
    // Beaten, its result on the screen, or watching on: the others still fight.
    host_game.sim_mut().players[0].defeated = true;
    host_game.outcome = Some(Outcome::Defeat);
    assert!(host_game.hosting_others() && host_game.leaving_asks(), "the beaten host");
    host_game.outcome = None;
    host_game.spectator = true;
    assert!(host_game.leaving_asks(), "the host watching on");
    guest_game.sim_mut().players[1].defeated = true;
    guest_game.outcome = Some(Outcome::Defeat);
    assert!(!guest_game.leaving_asks(), "a beaten player's leaving costs nobody anything");
    // One side standing: over for everyone.
    host_game.sim_mut().players[1].defeated = true;
    assert!(!host_game.hosting_others() && !host_game.leaving_asks(), "the battle is over");
}

#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_watching_a_skirmish_team_requires_a_survivor_for_victory() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut setup = GameSetup::duel("Painted Desert");
    setup.players[1].team = 0;
    let mut enemy = setup.players[1].clone();
    enemy.team = 1;
    enemy.start = 2;
    setup.players.push(enemy);
    let mut game = Game::new(&assets, &mut renderer, &setup).unwrap();
    // A minute in, beaten and watching on (KEEP WATCHING: a spectator now): the battle was
    // ours, and its replay is kept as we leave.
    for _ in 0..30 * 60 {
        game.sim_mut().step(&[]);
    }
    assert!(game.keeps_replay());
    // It can be saved, too: a scene staged for the benchmark or for a picture can not (the autosave is the player's, and the
    // game saves by itself where the memory runs out).
    assert!(game.can_save());
    game.staged = true;
    assert!(!game.can_save(), "a staged scene is nobody's battle to come back to");
    game.staged = false;
    game.spectator = true;
    assert!(!game.can_save());
    assert!(game.keeps_replay(), "a player watching on after a defeat keeps the battle's replay");
    for (ally_lost, enemy_lost, expected) in [
        (false, false, None), (false, true, Some(Outcome::Victory)),
        (true, false, Some(Outcome::Defeat)), (true, true, Some(Outcome::Defeat)),
    ] {
        game.sim_mut().players[0].defeated = true;
        game.sim_mut().players[1].defeated = ally_lost;
        game.sim_mut().players[2].defeated = enemy_lost;
        game.spectator = true;
        game.watching_team = true;
        game.team_won = false;
        game.outcome = None;
        game.view_as = None;
        game.after_update();
        assert_eq!(game.outcome, expected, "ally lost={ally_lost}, enemy lost={enemy_lost}");
        assert_eq!(game.team_won, expected == Some(Outcome::Victory));
        // While the team fights on, the beaten player sees what the team sees, and the team's
        // figures only (an ally's, theirs gone); once it is decided, everything.
        match expected {
            None => {
                assert_eq!(game.viewer(), Some(0), "the team's eyes");
                assert_eq!(game.hud_player(), 1, "the ally's figures");
                assert!(game.may_inspect(1) && !game.may_inspect(2), "the team's figures, not the enemy's");
                game.view_as = Some(2);
                assert_eq!((game.viewer(), game.hud_player()), (Some(0), 1), "never the enemy's eyes or figures");
            }
            Some(_) => {
                assert_eq!(game.viewer(), None, "everything once the battle is decided");
                assert!(game.may_inspect(2));
            }
        }
    }
}

#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_entire_unit_roster_has_its_contextual_commands() {
    use crate::radial::{Id, Menu, Radial};
    use crate::orders::Kind;
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Painted Desert")).unwrap();
    let commander = game.local_commander().unwrap();
    let origin = game.sim.unit(commander).unwrap().pos;
    let mut checked = 0;
    let mut silos = 0;
    for type_id in 0..game.sim.types.types.len() {
        let me = game.local_player;
        let id = game.sim_mut().spawn_unit(type_id, me, origin, 0, true).unwrap();
        game.selection = vec![id];
        let mut ring = Radial::open(id, glam::Vec2::ZERO, false);
        let mut shown = Vec::new();
        loop {
            let entries = crate::radial::entries(&game, &ring);
            shown.extend(entries.iter().map(|e| e.id));
            match entries.last().map(|e| e.id) {
                Some(Id::Open(Menu::More(page))) => ring.turn_to(Menu::More(page)),
                _ => break,
            }
        }
        let ty = game.sim.types.get(type_id);
        for order in crate::orders::available(&game).iter().filter(|d| matches!(d.kind, Kind::Mode(_))) {
            assert!(shown.contains(&Id::Order(order.kind)), "{} omitted {:?}", ty.name, order.kind);
        }
        if ty.stockpile && ty.weapons.iter().flatten().any(|&w| !game.sim.weapon_types.get(w).def.interceptor) {
            silos += 1;
            assert!(shown.contains(&Id::Order(Kind::Mode(CommandMode::Attack))), "{} needs Attack", ty.name);
            assert!(!shown.contains(&Id::Order(Kind::Mode(CommandMode::DGun))), "{} is not a D-gun", ty.name);
            let order = Order::Attack(ta_sim::Target::Ground(origin));
            assert_eq!(game.units_for(&order, None), [id], "{} dispatches Attack", ty.name);
        }
        checked += 1;
        game.sim_mut().remove_unit(id);
    }
    assert!(checked > 100 && silos > 0, "checked {checked} unit types, including {silos} silos");

    // A building's role must not hide the other selected units' commands.
    let solar = game.sim.types.id("ARMSOLAR").unwrap();
    let me = game.local_player;
    let solar = game.sim_mut().spawn_unit(solar, me, origin, 0, true).unwrap();
    game.selection = vec![solar, commander];
    let mut ring = Radial::open(solar, glam::Vec2::ZERO, false);
    let mut shown = Vec::new();
    loop {
        let entries = crate::radial::entries(&game, &ring);
        shown.extend(entries.iter().map(|e| e.id));
        match entries.last().map(|e| e.id) {
            Some(Id::Open(Menu::More(page))) => ring.turn_to(Menu::More(page)),
            _ => break,
        }
    }
    for mode in [CommandMode::Move, CommandMode::Repair, CommandMode::Reclaim, CommandMode::DGun] {
        assert!(shown.contains(&Id::Order(Kind::Mode(mode))), "mixed selection omitted {mode:?}");
    }
    assert_eq!(CommandMode::DGun.label_for(&game), "D-Gun");
    println!("checked {checked} unit types, {silos} nuclear launchers and a mixed selection");
}

#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_queued_orders_keep_patrol_targets_and_finish_repeat_modes() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    let unit = game.local_commander().unwrap();
    let origin = Vec3::from_array(game.sim.unit(unit).unwrap().pos.to_f32());
    let point = origin + Vec3::new(120.0, 0.0, 80.0);
    let mut camera = Camera::new(Vec2::new(1024.0, 768.0));
    camera.focus = origin;
    let mut input = Input::default();
    input.mouse = Vec2::new(800.0, 500.0);
    game.selection = vec![unit];
    game.cursor_override = Some(point);

    // A completed Ctrl+digit assigns the group even after Ctrl is released before
    // redraw. The next plain digit recalls it instead of inheriting that modifier.
    modifiers(&mut input, ModifiersState::CONTROL);
    input.press(winit::keyboard::KeyCode::Digit1);
    modifiers(&mut input, ModifiersState::empty());
    game.handle_input(&input, &camera, &renderer, false);
    assert_eq!(game.groups[1], [unit]);
    input.end_frame();
    game.selection.clear();
    input.press(winit::keyboard::KeyCode::Digit1);
    game.handle_input(&input, &camera, &renderer, false);
    assert_eq!(game.selection, [unit]);
    input.end_frame();
    game.set_command_mode(Some(CommandMode::Patrol));

    // Keep a queued move already waiting: a Shift click must not replace it even when
    // Shift is released in the event queue before the next redraw.
    game.issue(Command::Order { player: game.local_player, units: vec![unit], order: Order::Move(fx_vec(origin)), queue: false });
    modifiers(&mut input, ModifiersState::SHIFT);
    button(&mut input, ElementState::Pressed);
    game.handle_input(&input, &camera, &renderer, false);
    input.end_frame();
    input.mouse.x += 12.0; // more than the old selection-box threshold
    game.handle_input(&input, &camera, &renderer, false);
    assert!(game.drag_rect.is_none(), "dragging an armed Patrol must not select a box");
    input.end_frame();
    button(&mut input, ElementState::Released);
    modifiers(&mut input, ModifiersState::empty());
    game.handle_input(&input, &camera, &renderer, false);
    patrol_command(&game, unit, point, true);
    assert_eq!(game.commands.len(), 2, "the earlier move is preserved");
    assert_eq!(game.selection, [unit]);
    assert!(game.command_mode.is_none() && !game.repeat_order, "releasing Shift finishes repeat mode after dispatch");

    // The minimap uses the same target dispatch, including queue flags. UI-owned release
    // metadata keeps the mode until the HUD has processed the last queued click.
    input.end_frame();
    game.set_command_mode(Some(CommandMode::Patrol));
    game.order_selection_from_map(point, 0.0, true, true);
    patrol_command(&game, unit, point, true);
    assert_eq!(game.command_mode, Some(CommandMode::Patrol));
    modifiers(&mut input, ModifiersState::SHIFT);
    input.on_event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state: ElementState::Pressed, button: MouseButton::Left }, true, false);
    input.on_event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state: ElementState::Released, button: MouseButton::Left }, true, false);
    modifiers(&mut input, ModifiersState::empty());
    game.handle_input(&input, &camera, &renderer, true);
    assert_eq!(game.command_mode, Some(CommandMode::Patrol));
    let second = point + Vec3::new(80.0, 0.0, 0.0);
    game.order_selection_from_map(second, 0.0, true, false);
    patrol_command(&game, unit, second, true);
    assert!(game.command_mode.is_none() && !game.repeat_order);

    // A friendly unit under a ground target does not remove it from the selected group.
    game.hovered = Some(unit);
    game.cursor_ground = Some(origin);
    assert!(game.target_command(CommandMode::Patrol, true));
    patrol_command(&game, unit, origin, true);

    // Unit-target commands cannot become accidental minimap move orders.
    let count = game.commands.len();
    game.set_command_mode(Some(CommandMode::Guard));
    game.order_selection_from_map(point, 0.0, false, false);
    assert_eq!(game.commands.len(), count);
    assert_eq!(game.command_mode, Some(CommandMode::Guard));
    // Spectators may inspect a selected unit but armed commands must not take ownership
    // of the minimap; it remains available for camera navigation.
    game.spectator = true;
    game.set_command_mode(Some(CommandMode::Patrol));
    assert!(!game.can_order());
    game.order_selection_from_map(point, 0.0, false, false);
    assert_eq!(game.commands.len(), count);
    println!("native queued input: delayed Shift release, Patrol drag, minimap waypoints, repeat completion and friendly-ground targeting passed");
}

/// A saved battle loaded (its orders played again behind the progress bar) has the history it had
/// when it was saved: the same notices at the same times, on the page and on the companion screen,
/// none of them put up on the screen again nor heard. A battle run through fast has it too. (But for
/// the orders refused, told as they are given: which of them were an officer's own, no news to the
/// player, a record does not say.)
/// Run with `cargo test --release -p ta_game native_a_saved_battle -- --ignored --nocapture`.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_a_saved_battle_loaded_has_its_history() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    // The player's side in the computer's hands, an ally beside it and two enemies.
    let mut setup = GameSetup::duel("Gods of War");
    let ai = Controller::ai(ta_ai::Difficulty::Hard);
    setup.players[0].controller = ai.clone();
    setup.players[1].controller = ai.clone();
    for (i, team) in [(2, 0), (3, 1)] {
        let mut slot = setup.players[i - 2].clone();
        (slot.start, slot.color, slot.team, slot.controller) = (i, i as u8, team, ai.clone());
        setup.players.push(slot);
    }
    let mut played = Game::new(&assets, &mut renderer, &setup).unwrap();
    let told = |game: &Game| game.event_history.entries().filter(|e| !e.text.starts_with("Cannot comply")).map(|e| (e.tick, e.text.clone(), e.repeats, e.topic)).collect::<Vec<_>>();
    // (Until there has been fighting, whenever the computer players come to it.)
    let fought = |game: &Game| !game.alerts.is_empty() && told(game).iter().any(|(_, _, _, topic)| *topic == crate::battle_history::Topic::Combat);
    let mut minutes = 0;
    while !fought(&played) && minutes < 30 {
        for _ in 0..60 * 30 {
            played.run_tick(Vec::new());
            played.after_update();
        }
        minutes += 1;
    }
    let history = told(&played);
    println!("{} notices in {minutes} minutes: {history:?}", history.len());
    assert!(fought(&played), "a battle with fighting in it");
    // (Two of its units in a control group, one of them in another too.)
    let ours: Vec<UnitId> = played.sim.units().filter(|u| u.owner == played.local_player && !u.dead).map(|u| u.id).take(2).collect();
    (played.groups[1], played.groups[3]) = (ours.clone(), ours[..1].to_vec());

    let mut loaded = Game::new(&assets, &mut renderer, &setup).unwrap();
    loaded.playback = Some(Playback { ticks: played.record.snapshot().expect("its orders").into(), end_tick: played.sim.tick, full_commands: true, resume: true, source: None, seek_to: None, duties: Vec::new(), groups: Some(played.groups_saved()) });
    while !loaded.catch_up(std::time::Duration::from_secs(1)) {}
    assert_eq!(loaded.sim.checksum(), played.sim.checksum(), "the same battle");
    assert_eq!((ours.len(), &loaded.groups), (2, &played.groups), "the same control groups");
    assert!(told(&loaded) == history, "the same history: {:?} against {history:?}", told(&loaded));
    assert!(loaded.messages.is_empty() && loaded.ui_sounds.is_empty() && loaded.attacks.is_empty(), "nothing of it is told again: {:?}", loaded.messages);
    assert!(loaded.event_history.latest().is_none());
    assert!(!loaded.alerts.is_empty(), "the alert key goes to the last place worth it");

    let mut fast = Game::new(&assets, &mut renderer, &setup).unwrap();
    fast.fast_forward(minutes as u32 * 60 * 30);
    assert!(told(&fast) == history && fast.messages.is_empty());
}

/// The red "Cannot comply" notice and the unit's voice are for the player's own orders: one of the
/// duty officer's that the simulation refuses (a site that has been taken, a wreck out of reach) is a job
/// it will find another for, and no news.
/// Run with `cargo test --release -p ta_game no_news_to_the_player -- --ignored --nocapture`.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn an_order_of_the_officers_that_is_refused_is_no_news_to_the_player() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    let commander = game.local_commander().unwrap();
    let solar = game.sim.types.id("ARMSOLAR").expect("a solar collector");
    let site = game.sim.unit(commander).unwrap().pos + ta_sim::FxVec3::from_ints(70, 0, 0);
    let me = game.local_player;
    game.sim_mut().spawn_unit(solar, me, site, 0, true).expect("a building on the site");
    let refused = Command::Order { player: game.local_player, units: vec![commander], order: Order::Build { type_id: solar, pos: site }, queue: false };
    let told = |game: &Game| game.messages.iter().any(|m| m.text.starts_with("Cannot comply"));

    // The player's own order for the Commander: refused, and the player is told.
    game.run_tick(vec![refused.clone()]);
    for _ in 0..3 {
        game.run_tick(Vec::new());
    }
    assert!(told(&game), "the player's own refused order is told: {:?}", game.messages.iter().map(|m| &m.text).collect::<Vec<_>>());
    assert!(game.events_out.iter().any(|e| matches!(e, SimEvent::OrderFailed { .. })), "and the unit's voice is sent on");
    game.messages.clear();
    game.events_out.clear();

    // The same refusal of an order of the officer's (the Commander on a duty, the order not through `issue`).
    game.selection = vec![commander];
    game.set_duty_of(&[commander], Some(ta_ai::Duty::Economy));
    assert!(game.on_duty(commander));
    game.run_tick(vec![refused]);
    for _ in 0..3 {
        game.run_tick(Vec::new());
    }
    assert!(!matches!(game.sim.unit(commander).unwrap().orders.front(), Some(Order::Build { pos, .. }) if *pos == site), "the order was refused");
    assert!(!told(&game), "the officer's refused order is no news: {:?}", game.messages.iter().map(|m| &m.text).collect::<Vec<_>>());
    assert!(!game.events_out.iter().any(|e| matches!(e, SimEvent::OrderFailed { .. })), "and the unit does not say it cannot");
}

/// A building put down again on the selection's own plan undoes it; another put down over it
/// takes its place (with Shift, the rest of the queue kept); and Shift with the right button
/// while placing ends the placing and queues the order there, as it does without one.
/// Run with `cargo test --release -p ta_game native_placing -- --ignored --nocapture`.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_placing_again_undoes_a_plan_and_another_building_takes_its_place() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    game.order_button = ta_config::OrderButton::Right;
    let commander = game.local_commander().unwrap();
    let (solar, wind) = (game.sim.types.id("ARMSOLAR").expect("a solar collector"), game.sim.types.id("ARMWIN").expect("a wind generator"));
    let origin = game.sim.unit(commander).unwrap().pos;
    // A site out of the Commander's reach (it walks there first: the plan is not started), where
    // both can stand.
    let site = (10..30)
        .flat_map(|r: i64| [(r * 32, 0), (0, r * 32), (-r * 32, 0), (0, -r * 32)])
        .map(|(dx, dz)| game.sim.snap_to_grid(solar, origin + FxVec3::from_ints(dx, 0, dz)))
        .find(|&p| game.sim.can_place(solar, p) && game.sim.can_place(wind, game.sim.snap_to_grid(wind, p)))
        .expect("a site for both");
    let mut camera = Camera::new(Vec2::new(1024.0, 768.0));
    camera.focus = Vec3::from_array(origin.to_f32());
    let mut input = Input::default();
    input.mouse = Vec2::new(500.0, 400.0);
    game.selection = vec![commander];
    game.cursor_override = Some(Vec3::from_array(site.to_f32()));
    // One placing of `kind` at the site, clicked with the left button, Shift held or not; the
    // orders then reach the simulation.
    let place = |game: &mut Game, input: &mut Input, kind: usize, shift: bool| {
        game.begin_placement(kind);
        modifiers(input, if shift { ModifiersState::SHIFT } else { ModifiersState::empty() });
        game.handle_input(input, &camera, &renderer, false);
        input.end_frame();
        button(input, ElementState::Pressed);
        game.handle_input(input, &camera, &renderer, false);
        input.end_frame();
        button(input, ElementState::Released);
        game.handle_input(input, &camera, &renderer, false);
        input.end_frame();
        let shifted = game.placement.is_some();
        modifiers(input, ModifiersState::empty());
        game.handle_input(input, &camera, &renderer, false);
        input.end_frame();
        let commands = std::mem::take(&mut game.commands);
        game.run_tick(commands);
        shifted
    };
    let plans = |game: &Game| -> Vec<usize> {
        game.sim.unit(commander).unwrap().orders.iter().filter_map(|o| if let Order::Build { type_id, .. } = o { Some(*type_id) } else { None }).collect()
    };

    // With Shift: put down, then put down again on it: undone.
    assert!(place(&mut game, &mut input, solar, true), "Shift keeps the placing");
    assert_eq!(plans(&game), [solar]);
    place(&mut game, &mut input, solar, true);
    assert_eq!(plans(&game), [] as [usize; 0], "the same building on its own plan undoes it");
    // Another building over it takes its place.
    place(&mut game, &mut input, solar, true);
    place(&mut game, &mut input, wind, true);
    assert_eq!(plans(&game), [wind], "a wind generator in the solar collector's place");
    // Without Shift as well: undone, and the placing over.
    assert!(!place(&mut game, &mut input, wind, false));
    assert_eq!(plans(&game), [] as [usize; 0]);
    place(&mut game, &mut input, solar, false);
    place(&mut game, &mut input, wind, false);
    assert_eq!(plans(&game), [wind]);
    assert!(game.sim.unit(commander).unwrap().build.is_none(), "(not started: still on its way)");

    // Shift and the right button while placing: the placing ends, and the Commander is sent
    // there after its plans, as a Shift right-click does without a placing.
    let there = Vec3::from_array(origin.to_f32()) + Vec3::new(-96.0, 0.0, 64.0);
    game.cursor_override = Some(there);
    game.begin_placement(solar);
    modifiers(&mut input, ModifiersState::SHIFT);
    game.handle_input(&input, &camera, &renderer, false);
    input.end_frame();
    let right = |input: &mut Input, state| input.on_event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button: MouseButton::Right }, false, false);
    right(&mut input, ElementState::Pressed);
    game.handle_input(&input, &camera, &renderer, false);
    input.end_frame();
    right(&mut input, ElementState::Released);
    game.handle_input(&input, &camera, &renderer, false);
    input.end_frame();
    assert!(game.placement.is_none(), "the right button ends the placing");
    assert!(
        matches!(game.commands.last(), Some(Command::Order { units, order: Order::Move(_), queue: true, .. }) if units == &[commander]),
        "and Shift queues the order there: {:?}",
        game.commands.last()
    );
    let commands = std::mem::take(&mut game.commands);
    game.run_tick(commands);
    let orders = &game.sim.unit(commander).unwrap().orders;
    assert!(matches!(orders.front(), Some(Order::Build { type_id, .. }) if *type_id == wind) && matches!(orders.back(), Some(Order::Move(_))), "{orders:?}");
    // Without Shift it only ends the placing.
    modifiers(&mut input, ModifiersState::empty());
    game.begin_placement(solar);
    game.handle_input(&input, &camera, &renderer, false);
    input.end_frame();
    let count = game.commands.len();
    right(&mut input, ElementState::Pressed);
    game.handle_input(&input, &camera, &renderer, false);
    input.end_frame();
    right(&mut input, ElementState::Released);
    game.handle_input(&input, &camera, &renderer, false);
    assert!(game.placement.is_none());
    assert_eq!(game.commands.len(), count, "no order");
    println!("native placing: undo, replace, and Shift with the right button passed");
}

/// A building goes down over trees (issue 240): the cells under its ghost say which of them go
/// first, the line over it what they are worth, and a click has the Commander reclaim them and put
/// it up. Where something stands that nobody can reclaim it does not, and the message says so; a
/// place nobody has explored gives nothing away.
/// Run with `cargo test --release -p ta_game native_a_building_goes -- --ignored --nocapture`.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_a_building_goes_down_over_trees() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    // (With fog of war, the map not explored: what the Commander has seen of it alone.)
    let mut setup = GameSetup::duel("Coast To Coast");
    (setup.rules.fog_of_war, setup.rules.mapped) = (true, false);
    let mut game = Game::new(&assets, &mut renderer, &setup).unwrap();
    for _ in 0..30 {
        game.run_tick(Vec::new());
    }
    let commander = game.local_commander().unwrap();
    let solar = game.sim.types.id("ARMSOLAR").expect("a solar collector");
    let origin = game.sim.unit(commander).unwrap().pos;
    // The places where two trees or more stand in a solar collector's way, the nearest first.
    let among_trees = |game: &Game| {
        let mut sites: Vec<FxVec3> = (0..game.sim.world.height as i64).flat_map(|z| (0..game.sim.world.width as i64).map(move |x| (x, z)))
            .map(|(x, z)| game.sim.snap_to_grid(solar, FxVec3::from_ints(x * 16, 0, z * 16)))
            .filter(|&p| game.sim.placement_error(solar, p) == Some(PlacementError::Feature) && game.sim.placement_error_cleared(solar, p).is_none() && game.sim.to_clear(solar, p).len() > 1)
            .collect();
        sites.sort_by_key(|p| (p.distance_xz(origin), p.x, p.z));
        sites
    };
    let sites = among_trees(&game);
    let site = sites[0];
    let seen = sites.iter().filter(|&&p| game.sim.explored(0, p)).count();
    assert!(game.sim.explored(0, site) && seen < sites.len(), "trees in sight and trees out of it: {seen} of {} sites, the nearest {:?} of {origin:?}", sites.len(), site);
    let mut camera = Camera::new(Vec2::new(1024.0, 768.0));
    camera.focus = Vec3::from_array(origin.to_f32());
    let mut input = Input::default();
    input.mouse = Vec2::new(500.0, 400.0);
    let frame = |game: &mut Game, input: &mut Input| {
        game.handle_input(input, &camera, &renderer, false);
        input.end_frame();
    };
    game.selection = vec![commander];
    let hold = |game: &mut Game, input: &mut Input, at: FxVec3| {
        game.cursor_override = Some(Vec3::from_array(at.to_f32()));
        game.begin_placement(solar);
        frame(game, input);
    };

    let trees = game.sim.to_clear(solar, site);
    let worth = trees.iter().map(|&i| game.sim.reclaim_value(game.sim.features[i].def)).fold((Fx::ZERO, Fx::ZERO), |a, b| (a.0 + b.0, a.1 + b.1));
    assert!(worth.1 > Fx::ZERO, "trees give energy");
    hold(&mut game, &mut input, site);
    let pl = game.placement.as_ref().unwrap();
    assert!(pl.valid && pl.clears == Some(worth), "{:?} of {worth:?}", pl.clears);
    assert!(pl.cells.contains(&SiteCell::Cleared) && pl.cells.contains(&SiteCell::Free) && !pl.cells.contains(&SiteCell::Barred), "{:?}", pl.cells);
    button(&mut input, ElementState::Pressed);
    frame(&mut game, &mut input);
    button(&mut input, ElementState::Released);
    frame(&mut game, &mut input);
    assert!(matches!(game.commands.last(), Some(Command::Order { units, order: Order::Build { type_id, .. }, .. }) if *type_id == solar && units == &[commander]), "{:?}", game.commands.last());
    let mut said = std::collections::BTreeSet::new();
    let stands = |game: &Game| game.sim.units().any(|u| u.type_id == solar && u.is_complete());
    for _ in 0..30 * 120 {
        let commands = std::mem::take(&mut game.commands);
        game.run_tick(commands);
        said.insert(crate::hud::activity(&game, game.sim.unit(commander).unwrap()).0);
        if stands(&game) {
            break;
        }
    }
    assert!(stands(&game), "{said:?}");
    assert!(trees.iter().all(|&i| !game.sim.features[i].alive), "reclaimed first");
    assert!(said.iter().any(|s| s.starts_with("Clearing the site for")), "{said:?}");

    // Out of sight: it may be planned there, and what stands there is not given away. Where some of
    // it is in sight, that is counted alone.
    let sites = among_trees(&game);
    let in_sight = |game: &Game, p: FxVec3| -> Vec<usize> { game.sim.to_clear(solar, p).into_iter().filter(|&i| game.sim.explored(0, game.sim.features[i].pos)).collect() };
    let unseen = *sites.iter().find(|&&p| in_sight(&game, p).is_empty()).expect("trees nobody has seen");
    hold(&mut game, &mut input, unseen);
    let pl = game.placement.as_ref().unwrap();
    assert!(pl.valid && pl.clears.is_none(), "{:?} for trees nobody has seen", pl.clears);
    let half = *sites.iter().find(|&&p| !in_sight(&game, p).is_empty() && in_sight(&game, p).len() < game.sim.to_clear(solar, p).len()).expect("trees half in sight");
    let seen_there = in_sight(&game, half).iter().map(|&i| game.sim.reclaim_value(game.sim.features[i].def)).fold((Fx::ZERO, Fx::ZERO), |a, b| (a.0 + b.0, a.1 + b.1));
    hold(&mut game, &mut input, half);
    let pl = game.placement.as_ref().unwrap();
    assert!(pl.valid && pl.clears == Some(seen_there), "{:?} of {seen_there:?}", pl.clears);
    // Something nobody can reclaim beside the trees, and dragon's teeth, taken by order alone.
    let other = *sites.iter().find(|&&p| game.sim.explored(0, p) && game.sim.placement_error_cleared(solar, p).is_none() && game.sim.to_clear(solar, p).len() > 1).unwrap();
    for (name, why) in [("CrystalSpire01", "what is in the way cannot be reclaimed"), ("DragonsTeeth", "reclaim what is in the way first")] {
        let mut blocked = game.sim.clone();
        std::mem::swap(&mut game.sim, &mut blocked);
        game.sim_mut().place_feature(name, other, 0).unwrap_or_else(|| panic!("{name} in TA's features"));
        hold(&mut game, &mut input, other);
        let pl = game.placement.as_ref().unwrap();
        assert!(!pl.valid && pl.cells.contains(&SiteCell::Barred), "{name}: {:?}", pl.cells);
        let words = game.cannot_build(solar, game.placement.as_ref().and_then(|pl| pl.pos));
        assert!(words.contains(why), "{name}: {words}");
        std::mem::swap(&mut game.sim, &mut blocked);
    }
    println!("native placing over trees: {} trees for {:.0} energy, then the solar collector", trees.len(), worth.1.to_f64());
}

#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_minimap_orders_aim_at_the_units_marked_there() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    let (me, commander) = (game.local_player, game.local_commander().unwrap());
    let foe = (0..game.sim.players.len() as u8).find(|&p| game.sim.is_enemy(me, p)).expect("an enemy");
    let origin = game.sim.unit(commander).unwrap().pos;
    let (raider, builder) = (game.sim.types.id("CORAK").expect("an A.K."), game.sim.types.id("ARMCK").expect("a construction kbot"));
    let site = |game: &Game, kind, dx, dz| game.sim.find_build_site(kind, origin + FxVec3::from_ints(dx, 0, dz), 10).unwrap();
    let enemy_at = site(&game, raider, 160, 0);
    let enemy = game.sim_mut().spawn_unit(raider, foe, enemy_at, 0, true).unwrap();
    let friend_at = site(&game, builder, -120, 60);
    let friend = game.sim_mut().spawn_unit(builder, me, friend_at, 0, true).unwrap();
    game.run_tick(Vec::new());
    assert_eq!(game.seen(game.sim.unit(enemy).unwrap()), Seen::Visible, "the enemy in the Commander's sight");
    game.selection = vec![commander];
    let ground = |p: FxVec3| Vec3::from_array(p.to_f32());
    let last = |game: &Game| game.commands.last().cloned();

    // (What the pointer over the minimap says, from the same account as the click: the unit
    // aimed at and the order's cursor.)
    let aim = |game: &Game, p: Vec3| game.minimap_target(Vec2::new(p.x, p.z), 40.0);
    use crate::cursor::CursorKind;

    // A click on the enemy's mark: it is attacked. Beside it, on nothing: a move there.
    assert_eq!(aim(&game, ground(enemy_at) + Vec3::new(8.0, 0.0, 0.0)), Some((enemy, CursorKind::Attack)), "the attack sight over the enemy's mark");
    game.order_selection_from_map(ground(enemy_at) + Vec3::new(8.0, 0.0, 0.0), 40.0, false, false);
    assert!(matches!(last(&game), Some(Command::Order { order: Order::Attack(ta_sim::Target::Unit(t)), .. }) if t == enemy), "{:?}", last(&game));
    assert_eq!(aim(&game, ground(enemy_at) + Vec3::new(0.0, 0.0, 200.0)), None, "nothing aimed at beside it");
    game.order_selection_from_map(ground(enemy_at) + Vec3::new(0.0, 0.0, 200.0), 40.0, false, false);
    assert!(matches!(last(&game), Some(Command::Order { order: Order::Move(_), .. })), "{:?}", last(&game));
    // Our own unit's mark: still a move, not a guard.
    assert_eq!(aim(&game, ground(friend_at)), None);
    game.order_selection_from_map(ground(friend_at), 40.0, false, false);
    assert!(matches!(last(&game), Some(Command::Order { order: Order::Move(_), .. })), "{:?}", last(&game));
    // Armed, a command takes its own kind of unit: Guard ours, Attack the enemy.
    game.set_command_mode(Some(CommandMode::Guard));
    assert_eq!(aim(&game, ground(friend_at)), Some((friend, CursorKind::Defend)));
    assert_eq!(aim(&game, ground(enemy_at)), None, "guarding takes no enemy");
    game.order_selection_from_map(ground(friend_at), 40.0, false, false);
    assert!(matches!(last(&game), Some(Command::Order { order: Order::Guard(t), .. }) if t == friend), "{:?}", last(&game));
    game.set_command_mode(Some(CommandMode::Attack));
    assert_eq!(aim(&game, ground(enemy_at)), Some((enemy, CursorKind::Attack)));
    game.order_selection_from_map(ground(enemy_at), 40.0, false, false);
    assert!(matches!(last(&game), Some(Command::Order { order: Order::Attack(ta_sim::Target::Unit(t)), .. }) if t == enemy), "{:?}", last(&game));
    // Nothing of ours selected: no order, nothing aimed at.
    game.set_command_mode(None);
    game.selection.clear();
    assert_eq!(aim(&game, ground(enemy_at)), None);
    println!("native minimap orders: attack, move, guard and armed attack passed, the pointer saying each");
}

#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_shift_giving_a_queued_reclaim_or_move_again_takes_it_back() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    let commander = game.local_commander().unwrap();
    let origin = Vec3::from_array(game.sim.unit(commander).unwrap().pos.to_f32());
    game.selection = vec![commander];
    let orders = |game: &Game| game.sim.unit(commander).unwrap().orders.iter().cloned().collect::<Vec<_>>();
    // A Shift right-click there, and the orders on to the simulation.
    let click = |game: &mut Game, at: Vec3| {
        game.hovered = None;
        game.cursor_ground = Some(at);
        game.context_order(true);
        let commands = std::mem::take(&mut game.commands);
        game.run_tick(commands);
    };

    // A wreck to reclaim, given again with Shift: taken back.
    let wreck = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)]
        .into_iter()
        .find_map(|(dx, dz)| game.sim_mut().place_feature("ARMSOLAR_DEAD", fx_vec(origin + Vec3::new(dx, 0.0, dz)), 0))
        .expect("a solar collector's wreck put down");
    let at = Vec3::from_array(game.sim.features[wreck].pos.to_f32());
    click(&mut game, at);
    assert!(orders(&game).contains(&Order::Reclaim(wreck)), "{:?}", orders(&game));
    click(&mut game, at);
    assert!(!orders(&game).contains(&Order::Reclaim(wreck)), "taken back: {:?}", orders(&game));

    // Two waypoints set with Shift, on open ground; a Shift-click beside the first takes it back.
    let open = |game: &Game, p: Vec3| game.reclaimable_feature_at(p).is_none();
    let spots: Vec<Vec3> = (3..20)
        .flat_map(|r| [Vec3::new(r as f32 * 40.0, 0.0, 0.0), Vec3::new(-(r as f32) * 40.0, 0.0, 0.0), Vec3::new(0.0, 0.0, r as f32 * 40.0)])
        .map(|d| origin + d)
        .filter(|&p| open(&game, p) && open(&game, p + Vec3::new(20.0, 0.0, 10.0)))
        .collect();
    let (a, b) = (spots[0], *spots.iter().find(|p| p.distance(spots[0]) > 200.0).expect("a second waypoint"));
    click(&mut game, a);
    click(&mut game, b);
    let moves = |game: &Game| orders(game).into_iter().filter(|o| matches!(o, Order::Move(_))).collect::<Vec<_>>();
    assert_eq!(moves(&game).len(), 2, "{:?}", orders(&game));
    click(&mut game, a + Vec3::new(20.0, 0.0, 10.0));
    // (A move order keeps the point on the ground plane: x and z.)
    assert!(matches!(moves(&game).as_slice(), [Order::Move(p)] if p.x == fx_vec(b).x && p.z == fx_vec(b).z), "the first taken back, the second kept: {:?}", orders(&game));

    // Two units sent apart, each on its own: a Shift-click on one's waypoint takes back that one
    // alone. Sent together: a Shift-click on one's place takes back the group's.
    let kbot = game.sim.types.id("ARMCK").expect("a construction kbot");
    let site = game.sim.find_build_site(kbot, fx_vec(origin + Vec3::new(-80.0, 0.0, 80.0)), 10).unwrap();
    let me = game.local_player;
    let builder = game.sim_mut().spawn_unit(kbot, me, site, 0, true).unwrap();
    let stop = |game: &mut Game| {
        let units = vec![commander, builder];
        game.issue(Command::Order { player: game.local_player, units, order: Order::Stop, queue: false });
        let commands = std::mem::take(&mut game.commands);
        game.run_tick(commands);
    };
    stop(&mut game);
    let moves_of = |game: &Game, id: UnitId| -> Vec<Vec2> {
        game.sim.unit(id).unwrap().orders.iter().filter_map(|o| if let Order::Move(p) = o { Some(Vec2::new(p.x.to_f32(), p.z.to_f32())) } else { None }).collect()
    };
    let near = |list: &[Vec2], p: Vec3, r: f32| list.iter().any(|q| q.distance(Vec2::new(p.x, p.z)) <= r);
    let p1 = spots[0];
    let p2 = *spots.iter().find(|q| (150.0..300.0).contains(&q.distance(p1))).expect("a place 150 to 300 px off");
    game.selection = vec![commander];
    click(&mut game, p1);
    game.selection = vec![builder];
    click(&mut game, p2);
    game.selection = vec![commander, builder];
    click(&mut game, p1 + Vec3::new(10.0, 0.0, 10.0));
    assert!(!near(&moves_of(&game, commander), p1, 48.0), "the Commander's own waypoint taken back: {:?}", orders(&game));
    assert!(near(&moves_of(&game, builder), p2, 2.0), "the other unit's, given apart, kept: {:?}", moves_of(&game, builder));
    stop(&mut game);
    let p3 = *spots.iter().find(|q| q.distance(origin) > 300.0).expect("a place for the group");
    click(&mut game, p3);
    let place = *moves_of(&game, commander).last().expect("the Commander sent with the group");
    assert!(!moves_of(&game, builder).is_empty(), "the kbot sent with the group");
    click(&mut game, Vec3::new(place.x + 5.0, 0.0, place.y));
    assert!(moves_of(&game, commander).is_empty() && moves_of(&game, builder).is_empty(), "the group's move taken back together: {:?} {:?}", moves_of(&game, commander), moves_of(&game, builder));
    println!("native take-back: reclaim and move passed");
}

#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_a_right_click_gives_its_order_and_only_a_drag_turns_the_view() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    game.order_button = ta_config::OrderButton::Right;
    let commander = game.local_commander().unwrap();
    let origin = Vec3::from_array(game.sim.unit(commander).unwrap().pos.to_f32());
    let mut camera = Camera::new(Vec2::new(1024.0, 768.0));
    camera.focus = origin;
    let mut input = Input::default();
    input.mouse = Vec2::new(500.0, 400.0);
    game.selection = vec![commander];
    game.cursor_override = Some(origin + Vec3::new(-160.0, 0.0, 96.0));
    let right = |input: &mut Input, state| input.on_event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button: MouseButton::Right }, false, false);
    let frame = |game: &mut Game, input: &mut Input| {
        game.handle_input(input, &camera, &renderer, false);
        input.end_frame();
    };
    // A click whose pointer shakes by 4 px: its order, the view never turning.
    let count = game.commands.len();
    right(&mut input, ElementState::Pressed);
    frame(&mut game, &mut input);
    input.mouse.x += 4.0;
    assert!(!game.keys.drags(&input, "turn_view"), "a click's few pixels do not turn the view");
    frame(&mut game, &mut input);
    right(&mut input, ElementState::Released);
    frame(&mut game, &mut input);
    assert!(game.commands.len() > count && matches!(game.commands.last(), Some(Command::Order { order: Order::Move(_), .. })), "the click's order: {:?}", game.commands.last());
    // A drag of 40 px: the view turns, and even let go where it began, it gives no order.
    let count = game.commands.len();
    right(&mut input, ElementState::Pressed);
    frame(&mut game, &mut input);
    input.mouse.x += 40.0;
    assert!(game.keys.drags(&input, "turn_view"), "a drag turns the view");
    frame(&mut game, &mut input);
    input.mouse.x -= 40.0;
    assert!(game.keys.drags(&input, "turn_view"), "still a drag, back where it began");
    frame(&mut game, &mut input);
    right(&mut input, ElementState::Released);
    assert!(!game.keys.drags(&input, "turn_view"));
    frame(&mut game, &mut input);
    assert_eq!(game.commands.len(), count, "a drag gives no order");
    // With Ctrl it draws a formation, the view still from the first: in the frame of the press
    // nothing is a drag yet, however slow the frame, and by the next the formation is there.
    input.script_modifiers(winit::keyboard::ModifiersState::CONTROL);
    right(&mut input, ElementState::Pressed);
    input.mouse.x += 40.0;
    assert!(!game.keys.drags(&input, "turn_view"), "no drag in the frame of its press");
    frame(&mut game, &mut input);
    assert!(game.formation.is_some(), "drawn while the button is held");
    right(&mut input, ElementState::Released);
    frame(&mut game, &mut input);
    assert!(game.formation.is_none());
    // Not where the player has the view turned by the two together.
    let mut keys = ta_config::Keys::default();
    keys.set("turn_view", "Ctrl+MouseRight");
    game.keys.sync(&keys);
    right(&mut input, ElementState::Pressed);
    frame(&mut game, &mut input);
    input.mouse.x += 40.0;
    assert!(game.formation.is_none() && game.keys.drags(&input, "turn_view"));
    // The button goes by the modifiers it went down with: Ctrl let go of while it is held, the view
    // goes on turning, and its release gives no order...
    input.script_modifiers(ModifiersState::empty());
    assert!(game.keys.drags(&input, "turn_view"), "Ctrl let go of during the drag");
    frame(&mut game, &mut input);
    let count = game.commands.len();
    right(&mut input, ElementState::Released);
    frame(&mut game, &mut input);
    assert_eq!(game.commands.len(), count, "the drag's release gives no order: {:?}", game.commands.last());
    // ...and down without Ctrl, Ctrl then held turns nothing: it gives its order where it is let go
    // of (with Ctrl, TA's force fire).
    right(&mut input, ElementState::Pressed);
    frame(&mut game, &mut input);
    input.script_modifiers(ModifiersState::CONTROL);
    input.mouse.x -= 40.0;
    assert!(!game.keys.drags(&input, "turn_view"), "Ctrl pressed once the button was down");
    frame(&mut game, &mut input);
    assert!(game.formation.is_none());
    right(&mut input, ElementState::Released);
    frame(&mut game, &mut input);
    assert!(game.commands.len() > count && matches!(game.commands.last(), Some(Command::Order { order: Order::Attack(_), .. })), "its order: {:?}", game.commands.last());
    println!("native right button: a click orders, a drag turns the view, Ctrl and a drag draw a formation");
}

/// Orders given while a single-player battle is paused show at once: the game shows a copy of
/// itself with them given (the Commander's plan, its next move, its fire orders), while the game
/// itself is untouched; it takes them at its next tick and plays on exactly as a game given them
/// without the pause.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_orders_given_while_paused_show_at_once_and_play_on_the_same() {
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut setup = GameSetup::duel("Coast To Coast");
    for slot in &mut setup.players { slot.controller = Controller::Human; }
    let mut paused = Game::new(&assets, &mut renderer, &setup).unwrap();
    let mut straight = Game::new(&assets, &mut renderer, &setup).unwrap();
    for _ in 0..10 {
        paused.update(TICK_SECONDS);
        straight.update(TICK_SECONDS);
    }
    assert_eq!(paused.sim.checksum(), straight.sim.checksum());
    let (me, commander) = (paused.local_player, paused.local_commander().unwrap());
    let origin = paused.sim.unit(commander).unwrap().pos;
    let solar = paused.sim.types.id("ARMSOLAR").expect("a solar collector");
    let site = paused.sim.find_build_site(solar, origin + FxVec3::from_ints(120, 0, 80), 20).unwrap();
    let orders = [
        Command::Order { player: me, units: vec![commander], order: Order::Build { type_id: solar, pos: site }, queue: false },
        Command::Order { player: me, units: vec![commander], order: Order::Move(origin + FxVec3::from_ints(-200, 0, 150)), queue: true },
        Command::SetStates { player: me, units: vec![commander], fire: Some(0), movement: None },
    ];
    paused.set_pace(Some(true), None);
    paused.update(TICK_SECONDS);
    let (tick, before) = (paused.sim.tick, paused.sim.checksum());
    for c in &orders {
        paused.issue(c.clone());
    }
    // Shown at once, and while the battle stays paused.
    for _ in 0..30 {
        paused.update(TICK_SECONDS);
    }
    assert_eq!(paused.sim.tick, tick, "paused");
    assert!(paused.held.is_some());
    let u = paused.sim.unit(commander).unwrap();
    assert!(matches!(u.orders.front(), Some(Order::Build { .. })) && matches!(u.orders.back(), Some(Order::Move(_))), "the plan and the move after it: {:?}", u.orders);
    assert_eq!(u.fire_state, 0, "hold fire at once");
    assert!(paused.idle_builders().is_empty(), "the Commander is no longer idle");
    assert_eq!(paused.held.as_ref().unwrap().checksum(), before, "the game itself is untouched");
    // Going on: given at the next tick, as to the game given them without a pause.
    paused.set_pace(Some(false), None);
    for c in &orders {
        straight.issue(c.clone());
    }
    for _ in 0..60 {
        paused.update(TICK_SECONDS);
    }
    assert!(paused.held.is_none());
    while straight.sim.tick < paused.sim.tick {
        straight.update(TICK_SECONDS);
    }
    assert_eq!(straight.sim.tick, paused.sim.tick);
    assert_eq!(paused.sim.checksum(), straight.sim.checksum(), "the paused battle plays on as the other");
    assert_eq!(paused.record.snapshot(), straight.record.snapshot(), "and its record has the orders at the same tick");
    println!("native paused orders: shown at once, the game untouched, played on the same");
}

/// Multiplayer: a player's orders given while the battle is paused show on their screen at once
/// (they wait at the host for the next tick), the others' games untouched; once it goes on every
/// machine has them at the same tick and stays identical.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_multiplayer_orders_given_while_paused_show_at_once() {
    use std::time::{Duration, Instant};
    use ta_net::{Client, Host, Session};

    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut host = Host::bind(0, assets.data_hash).unwrap();
    let mut client = Client::connect(([127, 0, 0, 1], host.port).into(), "Guest", assets.data_hash).unwrap();
    let wait = |done: &mut dyn FnMut() -> bool| {
        let deadline = Instant::now() + crate::PATIENCE;
        while !done() {
            assert!(Instant::now() < deadline, "network event did not arrive");
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    wait(&mut || { host.poll(); client.poll(); client.peer.is_some() });
    let slot = |peer, name: &str, color| ta_net::LobbySlot {
        kind: ta_net::SlotKind::Human { peer, name: name.into() }, side: "ARM".into(), color, team: color, ready: true,
        start: None,
    };
    let info = ta_net::StartInfo { map: "Painted Desert".into(), seed: 7,
        slots: vec![slot(0, "Host", 0), slot(client.peer.unwrap(), "Guest", 1)],
        spectators: Vec::new(), rules: Default::default() };
    let setup = |player| {
        let mut setup = GameSetup::duel(&info.map);
        setup.seed = info.seed;
        setup.local_player = Some(player);
        for slot in &mut setup.players { slot.side = "ARM".into(); slot.controller = Controller::Human; }
        setup
    };
    let mut host_game = Game::new(&assets, &mut renderer, &setup(0)).unwrap();
    let mut guest = Game::new(&assets, &mut renderer, &setup(1)).unwrap();
    host_game.net = Some(Session::host(host, &info));
    guest.net = Some(Session::client(client, 1).with_roster(&info));
    // A few ticks in, then paused, every sealed tick through.
    for _ in 0..15 {
        host_game.update(TICK_SECONDS);
    }
    host_game.set_pace(Some(true), None);
    wait(&mut || {
        guest.update(TICK_SECONDS);
        guest.paused && guest.sim.tick == host_game.sim.tick
    });
    let commander = guest.local_commander().unwrap();
    let before = guest.sim.checksum();
    let there = guest.sim.unit(commander).unwrap().pos + FxVec3::from_ints(160, 0, 96);
    guest.issue(Command::Order { player: 1, units: vec![commander], order: Order::Move(there), queue: false });
    guest.issue(Command::SetStates { player: 1, units: vec![commander], fire: Some(0), movement: None });
    // Shown on the guest's screen at once, and as long as the pause lasts; nobody's game touched.
    for _ in 0..20 {
        guest.update(TICK_SECONDS);
        host_game.update(TICK_SECONDS);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(guest.paused && guest.held.is_some());
    let u = guest.sim.unit(commander).unwrap();
    assert!(matches!(u.orders.front(), Some(Order::Move(p)) if *p == there) && u.fire_state == 0, "{:?}", u.orders);
    assert_eq!(guest.held.as_ref().unwrap().checksum(), before, "the guest's game itself is untouched");
    assert_eq!(host_game.sim.checksum(), before, "the host's has not had them");
    assert!(host_game.sim.unit(commander).unwrap().orders.is_empty());
    // Going on: the orders come back in the next tick's bundle, and every machine has them.
    host_game.set_pace(Some(false), None);
    let resumed = host_game.sim.tick;
    wait(&mut || {
        host_game.update(TICK_SECONDS);
        guest.update(TICK_SECONDS);
        guest.sim.tick >= resumed + 30 && host_game.sim.tick >= resumed + 30
    });
    assert!(guest.held.is_none() && guest.in_flight.is_empty(), "back from the host");
    while guest.sim.tick < host_game.sim.tick {
        guest.update(TICK_SECONDS);
    }
    while host_game.sim.tick < guest.sim.tick {
        host_game.update(TICK_SECONDS);
    }
    assert_eq!(guest.sim.tick, host_game.sim.tick);
    assert_eq!(guest.sim.checksum(), host_game.sim.checksum(), "identical machines");
    assert_eq!(host_game.sim.unit(commander).unwrap().fire_state, 0, "the host has the guest's orders");
    println!("native multiplayer paused orders: shown at once, the same on every machine");
}

/// A frame of the battle's minimap drawn by `minimap` with these pointer events (egui's, as the
/// window gives them); where it stands on the screen.
fn minimap_frame(ctx: &egui::Context, minimap: &mut crate::minimap::Minimap, game: &mut Game, camera: &mut Camera, events: Vec<egui::Event>) -> egui::Rect {
    let mut drawn = egui::Rect::NOTHING;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 768.0));
    ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
        drawn = minimap.draw(ui, game, camera, 300.0, 300.0, crate::minimap::MapStyle::Battle);
    })
    .drop_without_applying_deltas();
    drawn
}

/// A click with `button` at `at` on the minimap: the pointer over it a frame first (a press finds
/// what the frame before laid out), pressed, let go of.
fn minimap_click(ctx: &egui::Context, minimap: &mut crate::minimap::Minimap, game: &mut Game, camera: &mut Camera, at: egui::Pos2, button: egui::PointerButton) {
    let none = egui::Modifiers::NONE;
    minimap_frame(ctx, minimap, game, camera, vec![egui::Event::PointerMoved(at)]);
    minimap_frame(ctx, minimap, game, camera, vec![egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: none }]);
    minimap_frame(ctx, minimap, game, camera, vec![egui::Event::PointerButton { pos: at, button, pressed: false, modifiers: none }]);
    // (Where it looks, the app's camera goes as it next holds the view to the map.)
    if let Some(w) = game.look_request.take() {
        (camera.focus.x, camera.focus.z) = (w.x, w.y);
    }
}

/// The minimap takes each button as the order button has it (issue 188): with TA's left-click
/// interface the left button orders the selection there (a move, the enemy's mark attacked, an
/// armed command) and the right one looks; with nothing selected the left one looks too; with
/// right-button orders, as before, the left looks and the right orders. Clicked through egui on
/// the minimap as drawn, as the player clicks it.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_the_minimaps_buttons_follow_the_order_button() {
    use egui::PointerButton::{Primary, Secondary};
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    let (me, commander) = (game.local_player, game.local_commander().unwrap());
    let foe = (0..game.sim.players.len() as u8).find(|&p| game.sim.is_enemy(me, p)).expect("an enemy");
    let origin = game.sim.unit(commander).unwrap().pos;
    let raider = game.sim.types.id("CORAK").expect("an A.K.");
    let enemy_at = game.sim.find_build_site(raider, origin + FxVec3::from_ints(160, 0, 0), 10).unwrap();
    let enemy = game.sim_mut().spawn_unit(raider, foe, enemy_at, 0, true).unwrap();
    game.run_tick(Vec::new());
    assert_eq!(game.seen(game.sim.unit(enemy).unwrap()), Seen::Visible, "the enemy in the Commander's sight");
    game.selection = vec![commander];
    let mut camera = Camera::new(Vec2::new(1024.0, 768.0));
    let mut minimap = crate::minimap::Minimap::default();
    let ctx = egui::Context::default();
    let rect = minimap_frame(&ctx, &mut minimap, &mut game, &mut camera, Vec::new());
    let map = Vec2::new(game.map.width_px() as f32, game.map.height_px() as f32);
    let to_screen = |p: Vec3| egui::pos2(rect.min.x + p.x / map.x * rect.width(), rect.min.y + p.z / map.y * rect.height());
    let ground = |p: FxVec3| Vec3::from_array(p.to_f32());
    // Two places on nothing, and where the enemy is.
    let (away, there) = (Vec3::new(map.x * 0.5, 0.0, map.y * 0.5), Vec3::new(map.x * 0.3, 0.0, map.y * 0.7));
    for p in [away, there] {
        assert_eq!(game.minimap_target(Vec2::new(p.x, p.z), 80.0), None, "nothing marked at {p}");
    }
    let foe_at = ground(enemy_at);
    let near = |camera: &Camera, p: Vec3| (camera.focus.x - p.x).abs() < 40.0 && (camera.focus.z - p.z).abs() < 40.0;
    let last = |game: &Game| game.commands.last().cloned();

    // TA's left-click interface: the left button orders...
    game.order_button = ta_config::OrderButton::Left;
    camera.focus = Vec3::new(map.x * 0.1, 0.0, map.y * 0.1);
    let (focus, count) = (camera.focus, game.commands.len());
    minimap_click(&ctx, &mut minimap, &mut game, &mut camera, to_screen(away), Primary);
    assert!(game.commands.len() > count && matches!(last(&game), Some(Command::Order { order: Order::Move(_), .. })), "a left click moves the selection there: {:?}", last(&game));
    assert_eq!(camera.focus, focus, "and does not look");
    minimap_click(&ctx, &mut minimap, &mut game, &mut camera, to_screen(foe_at), Primary);
    assert!(matches!(last(&game), Some(Command::Order { order: Order::Attack(ta_sim::Target::Unit(t)), .. }) if t == enemy), "a left click on the enemy's mark attacks it: {:?}", last(&game));
    // ...and the right one looks.
    let count = game.commands.len();
    minimap_click(&ctx, &mut minimap, &mut game, &mut camera, to_screen(there), Secondary);
    assert_eq!(game.commands.len(), count, "the right click orders nothing");
    assert!(near(&camera, there), "the right click looks there: {} for {there}", camera.focus);
    // With nothing selected the left button looks.
    game.selection.clear();
    minimap_click(&ctx, &mut minimap, &mut game, &mut camera, to_screen(away), Primary);
    assert!(near(&camera, away), "nothing selected, the left click looks: {} for {away}", camera.focus);
    assert_eq!(game.commands.len(), count);
    // An armed Attack takes the left click on the enemy's mark, and is done.
    game.selection = vec![commander];
    game.set_command_mode(Some(CommandMode::Attack));
    minimap_click(&ctx, &mut minimap, &mut game, &mut camera, to_screen(foe_at), Primary);
    assert!(game.commands.len() > count && matches!(last(&game), Some(Command::Order { order: Order::Attack(ta_sim::Target::Unit(t)), .. }) if t == enemy), "the armed attack: {:?}", last(&game));
    assert!(game.command_mode.is_none());

    // Right-button orders, as they always were: the left looks, the right orders.
    game.order_button = ta_config::OrderButton::Right;
    let count = game.commands.len();
    minimap_click(&ctx, &mut minimap, &mut game, &mut camera, to_screen(there), Primary);
    assert_eq!(game.commands.len(), count, "the left click orders nothing");
    assert!(near(&camera, there), "the left click looks there: {} for {there}", camera.focus);
    let focus = camera.focus;
    minimap_click(&ctx, &mut minimap, &mut game, &mut camera, to_screen(away), Secondary);
    assert!(game.commands.len() > count && matches!(last(&game), Some(Command::Order { order: Order::Move(_), .. })), "the right click moves the selection there: {:?}", last(&game));
    assert_eq!(camera.focus, focus);
    println!("native minimap buttons: left-button orders order with the left and look with the right; right-button orders as before");
}

/// TA's +showranges (issue 187): typed in the chat it is answered there and turned on; then,
/// with Shift held, the selection (the Commander, which shows nothing selected otherwise) and the
/// unit pointed at, at once, show every range: its weapons', its build reach, its sight. Shift
/// let go of, nothing; typed again, it is off.
#[test]
#[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
#[allow(deprecated)]
fn native_showranges_shows_every_range_with_shift_held() {
    use crate::hud::ranges::{Reach, collect};
    let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes()
        .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
    let mut renderer = Renderer::new(window, 1024, 768).unwrap();
    let assets = Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
    let mut game = Game::new(&assets, &mut renderer, &GameSetup::duel("Coast To Coast")).unwrap();
    let (me, commander) = (game.local_player, game.local_commander().unwrap());
    let foe = (0..game.sim.players.len() as u8).find(|&p| game.sim.is_enemy(me, p)).expect("an enemy");
    let origin = game.sim.unit(commander).unwrap().pos;
    let raider = game.sim.types.id("CORAK").expect("an A.K.");
    let enemy_at = game.sim.find_build_site(raider, origin + FxVec3::from_ints(160, 0, 0), 10).unwrap();
    let enemy = game.sim_mut().spawn_unit(raider, foe, enemy_at, 0, true).unwrap();
    game.run_tick(Vec::new());
    game.selection = vec![commander];
    game.shift_down = true;
    assert!(collect(&game, 0.0, None).is_empty(), "the Commander shows nothing selected, Shift or not");
    game.say("+showranges", false);
    assert!(game.show_ranges);
    let answer = game.chat_log.last().map(|l| l.text.clone()).unwrap_or_default();
    assert!(answer.contains("Shift"), "answered in the chat: {answer}");
    let shown = collect(&game, 0.0, None);
    assert_eq!(shown.iter().map(|r| (r.unit, r.full)).collect::<Vec<_>>(), [(Some(commander), true)]);
    let reaches: Vec<Reach> = shown[0].ranges(&game).into_iter().map(|r| r.reach).collect();
    assert!(reaches.iter().any(|r| matches!(r, Reach::Weapon(_))) && reaches.contains(&Reach::Build) && reaches.contains(&Reach::Sight), "the Commander's: {reaches:?}");
    // The unit pointed at, an enemy's, at once.
    game.hovered = Some(enemy);
    let shown = collect(&game, 0.0, None);
    assert_eq!(shown.iter().map(|r| (r.unit, r.full)).collect::<Vec<_>>(), [(Some(commander), true), (Some(enemy), true)]);
    // Shift let go of: nothing.
    game.shift_down = false;
    assert!(collect(&game, 0.0, None).is_empty());
    // Typed again: off, Shift or not.
    game.say("+showranges", false);
    game.shift_down = true;
    assert!(!game.show_ranges && collect(&game, 0.0, None).is_empty());
    println!("native +showranges: answered, every range of the selection and the unit pointed at with Shift held");
}
