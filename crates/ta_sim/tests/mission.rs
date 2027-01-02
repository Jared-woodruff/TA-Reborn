//! Campaign missions against the real game data (skipped without a TA install), and the
//! mission editor's unit keys on made-up missions (no install needed).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::mission::{self, Mission};
use ta_data::{GameData, MapInfo};
use ta_formats::tdf;
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::mission::{MissionSetup, Objective};
use ta_sim::{Cheat, Command, Fx, FxVec3, Order, PlayerSetup, Seen, Sim, SimEvent, Target, UnitId, UnitTypes};

struct Loaded {
    sim: Sim,
    mission: Mission,
    /// The placed units' script names (upper case).
    idents: rustc_hash::FxHashMap<String, UnitId>,
    /// All the placing found out (groups, control groups).
    setup: MissionSetup,
}

/// The game's content mounted as the game mounts it (`ta_vfs::mods::mount`: the install, less
/// what a mod replaces), and over it the mod `TA_TEST_MOD` names (a folder with its mod.toml), if
/// any. `None` without a TA install.
fn game_vfs() -> Option<ta_vfs::Vfs> {
    let install = ta_vfs::install::discover(None).ok()?;
    let module = std::env::var("TA_TEST_MOD").ok().map(|dir| {
        ta_vfs::mods::read_mod(std::path::Path::new(&dir)).expect("TA_TEST_MOD: a mod's folder").expect("TA_TEST_MOD: a mod's folder")
    });
    if let Some(m) = &module {
        println!("mod: {} {}", m.manifest.name, m.manifest.version);
    }
    let mounted = ta_vfs::mods::mount(Some(&install.root), None, &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone());
    mounted.install.ok()?;
    mounted.mods.expect("TA_TEST_MOD mounts");
    Some(mounted.vfs)
}

fn load(file: &str, difficulty: &str) -> Option<Loaded> {
    let vfs = game_vfs()?;
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    load_from(&vfs, data, types, file, difficulty)
}

fn load_from(vfs: &ta_vfs::Vfs, data: Arc<GameData>, types: Arc<UnitTypes>, file: &str, difficulty: &str) -> Option<Loaded> {
    let own = mission::campaigns(vfs).into_iter().find(|c| c.missions.iter().any(|m| m.file.eq_ignore_ascii_case(file))).map(|c| c.side).unwrap_or_else(|| "ARM".into());
    let other = if own.eq_ignore_ascii_case("CORE") { "ARM" } else { "CORE" };
    let mission = Mission::load(vfs, file)?;
    let map = TntMap::parse(&vfs.read(&mission.map_path()).ok()?).ok()?;
    let info = MapInfo::from_ota(&tdf::parse_bytes(&vfs.read(&format!("maps/{file}")).ok()?));
    let schema = mission.schema(difficulty)?.clone();
    let players_needed = schema.units.iter().map(|u| u.player).max().unwrap_or(2).max(2) as usize;
    let players: Vec<PlayerSetup> = (0..players_needed)
        .map(|i| PlayerSetup {
            side: if i == 0 { own.clone() } else { other.into() },
            color: i as u8,
            start: FxVec3::ZERO,
            metal: Fx::from_f64(if i == 0 { schema.human_metal } else { schema.computer_metal }),
            energy: Fx::from_f64(if i == 0 { schema.human_energy } else { schema.computer_energy }),
            ai: i != 0,
        })
        .collect();
    let schema_index = mission.schemas.iter().position(|s| s.kind.eq_ignore_ascii_case(difficulty)).unwrap_or(0);
    let mut sim = Sim::new(types, data, &map, &info, schema_index, &players, 7);
    for player in 0..players_needed { sim.set_team(player as u8, (player > 0) as u8); }
    let allowed = mission::use_only_units(vfs, &mission.use_only);
    let setup = ta_sim::mission::setup_mission(&mut sim, &mission, &schema, allowed.as_deref());
    println!("{}: {} units placed ({} skipped), {} idents", mission.name, sim.unit_count(), setup.skipped.len(), setup.idents.len());
    Some(Loaded { sim, mission, idents: setup.idents.clone(), setup })
}

/// The computer players of a mission, as the game runs them.
fn computer_players(sim: &Sim) -> Vec<ta_ai::SkirmishAi> {
    (1..sim.players.len() as u8).map(|p| ta_ai::SkirmishAi::new(p, sim, ta_ai::Difficulty::Normal)).collect()
}

/// One tick with the computer players' commands (and any of ours); the events it made.
fn tick(sim: &mut Sim, ais: &mut [ta_ai::SkirmishAi], ours: &[Command]) -> Vec<SimEvent> {
    let mut cmds = ours.to_vec();
    for ai in ais.iter_mut() {
        cmds.extend(ai.think(sim));
    }
    sim.step(&cmds);
    sim.take_events()
}

fn ended(events: &[SimEvent]) -> Option<bool> {
    events.iter().find_map(|e| match e {
        SimEvent::MissionEnded { victory } => Some(*victory),
        _ => None,
    })
}

/// The first of the player's units of a type.
fn find(sim: &Sim, owner: u8, name: &str) -> UnitId {
    sim.units().find(|u| u.owner == owner && sim.unit_type(u).name.eq_ignore_ascii_case(name)).map(|u| u.id).unwrap_or_else(|| panic!("no {name} of player {owner}"))
}

#[test]
fn a_hero_returns_is_winnable() {
    let Some(Loaded { mut sim, mission, .. }) = load("AC01.ota", "Easy") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let _ = mission;
    let human: Vec<_> = sim.units().filter(|u| u.owner == 0).map(|u| u.id).collect();
    let scripted = sim.units().filter(|u| u.owner == 1 && !u.orders.is_empty()).count();
    assert!(!human.is_empty(), "the human gets units");
    assert!(scripted > 0, "enemy units carry their InitialMission scripts");
    assert!(sim.allowed.is_some(), "AC01 restricts the buildable units");
    // Enemy patrols should start moving.
    let start: Vec<(ta_sim::UnitId, FxVec3)> = sim.units().filter(|u| u.owner == 1).map(|u| (u.id, u.pos)).collect();
    for tick in 0..30 * 10 {
        sim.step(&[]);
        for e in sim.take_events() {
            if let SimEvent::MissionEnded { victory } = e {
                let humans: Vec<String> = sim.units().filter(|u| u.owner == 0).map(|u| format!("{}@({:.0},{:.0})", sim.unit_type(u).name, u.pos.x.to_f32(), u.pos.z.to_f32())).collect();
                println!("tick {tick}: mission ended victory={victory}; rules {:?}; human units {humans:?}", sim.mission);
            }
        }
    }
    let moved = start.iter().filter(|(id, p)| sim.unit(*id).is_some_and(|u| !u.pos.within_xz(*p, Fx::from_int(40)))).count();
    println!("{moved} of {} enemy units moved in 10 s", start.len());
    assert!(moved > 0, "scripted patrols move");
    assert!(sim.mission.as_ref().unwrap().outcome.is_none(), "nothing decided yet");

    // Attack-move the task force to the objective (992, 656), fighting through the patrols.
    let goal = FxVec3::from_ints(992, 0, 656);
    let army: Vec<_> = human.iter().copied().filter(|&id| sim.unit(id).is_some_and(|u| sim.unit_type(u).locomotion != ta_sim::Locomotion::Static)).collect();
    let runner = army[0];
    sim.step(&[Command::Order { player: 0, units: army.clone(), order: Order::Fight(goal), queue: false }]);
    let mut result = None;
    for tick in 0..30 * 180 {
        sim.step(&[]);
        for e in sim.take_events() {
            if let SimEvent::MissionEnded { victory } = e {
                result = Some((victory, tick));
            }
        }
        if result.is_some() {
            break;
        }
    }
    let survivors = army.iter().filter(|&&id| sim.unit(id).is_some()).count();
    println!("mission result {result:?}; {survivors} of {} survived", army.len());
    let _ = runner;
    assert_eq!(result.map(|r| r.0), Some(true), "the task force should reach the Gate");
}

#[test]
fn commander_captures_enemy_unit() {
    let Some(Loaded { mut sim, .. }) = load("AC02.ota", "Easy") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let com = sim.units().find(|u| u.owner == 0 && sim.unit_type(u).def.is_commander).map(|u| (u.id, u.pos)).expect("commander");
    // Spawn an enemy Flash right next to the commander and capture it.
    let flash = sim.types.id("ARMFLASH").unwrap();
    let site = sim.find_build_site(flash, com.1 + FxVec3::from_ints(60, 0, 0), 10).unwrap();
    let victim = sim.spawn_unit(flash, 1, site, 0, true).unwrap();
    // Hold fire across our forces (as a player capturing something would), then capture.
    let ours: Vec<ta_sim::UnitId> = sim.units().filter(|u| u.owner == 0).map(|u| u.id).collect();
    sim.step(&[
        Command::Order { player: 0, units: ours, order: Order::SetStates { fire: 0, movement: 0 }, queue: false },
        Command::Order { player: 0, units: vec![com.0], order: Order::Capture(victim), queue: true },
    ]);
    let mut captured = None;
    for tick in 0..30 * 20 {
        sim.step(&[]);
        for e in sim.take_events() {
            if let SimEvent::UnitCaptured { id, to, .. } = e && id == victim && to == 0 {
                captured = Some(tick);
            }
        }
        if captured.is_some() {
            break;
        }
    }
    println!("captured after {captured:?} ticks");
    assert!(captured.is_some(), "the commander should capture the Flash");
    assert_eq!(sim.unit(victim).map(|u| u.owner), Some(0));
    let _ = Target::Unit(victim);
}

/// Mesa Run opens with the Commander aboard a Valkyrie (`i air7`), whose script flies it in,
/// sets it down (`u 606 2116`) and flies on into the missile towers (`m 1600 600`). Without
/// the `u` the Commander rode along and the mission was lost in 19 seconds. (Set down, the
/// Commander is in a Guardian's reach: the player has to run, as the mission's name says.)
#[test]
fn mesa_run_valkyrie_sets_the_commander_down() {
    let Some(Loaded { mut sim, idents, .. }) = load("Mesa Run.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let com = find(&sim, 0, "CORCOM");
    let valkyrie = idents["AIR7"];
    assert_eq!(sim.unit(com).unwrap().carried_by, Some(valkyrie), "the Commander starts aboard its Valkyrie");
    let mut ais = computer_players(&sim);
    let mut down = None;
    for t in 0..30 * 30 {
        let events = tick(&mut sim, &mut ais, &[]);
        assert_eq!(ended(&events), None, "Mesa Run decided at tick {t}");
        let u = sim.unit(com).expect("the Commander lives");
        if u.carried_by.is_none() {
            down = Some((t, u.pos, u.health));
            break;
        }
    }
    let (t, pos, health) = down.expect("the Valkyrie sets the Commander down");
    println!("the Commander is set down at tick {t}, at ({}, {}), health {}", pos.x.to_int(), pos.z.to_int(), health.to_int());
    assert!(pos.within_xz(FxVec3::from_ints(606, 0, 2116), Fx::from_int(96)), "where the script says");
    assert_eq!(health, sim.unit_type(sim.unit(com).unwrap()).max_health, "unharmed");
    // The empty Valkyrie flies on, as scripted.
    for _ in 0..30 * 2 {
        tick(&mut sim, &mut ais, &[]);
    }
    let v = sim.unit(valkyrie).expect("the Valkyrie");
    assert!(v.cargo.is_empty());
    assert_eq!(v.orders.front(), Some(&Order::Move(FxVec3::from_ints(1600, 0, 600))));
}

/// Force the Strait is won by getting the transport ship east past x = 6000 (TA's
/// `UnitTypePassesX`), which the mission didn't read: it could only be lost.
#[test]
fn force_the_strait_can_be_won() {
    let Some(Loaded { mut sim, mission, .. }) = load("Force the Strait.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let goal = ta_sim::mission::Objective::UnitTypePasses {
        unit: sim.types.id("ARMTSHIP").unwrap(),
        line: ta_sim::mission::Crossing { at: Fx::from_int(6000), toward: ta_data::mission::Toward::East },
    };
    assert_eq!(sim.mission.as_ref().unwrap().victory, vec![goal], "{:?}", mission.victory);
    // Through the strait (the enemy's guns can't hurt us: this is about the goal), to the
    // deepest water a little past the line.
    sim.cheats_allowed = true;
    let ship = find(&sim, 0, "ARMTSHIP");
    let x = Fx::from_int(6400);
    let z = (1..sim.world.size_px().1.to_int() / 64).map(|k| Fx::from_int(k * 64)).min_by_key(|&z| sim.world.height_at(x, z)).unwrap();
    let mut ais = computer_players(&sim);
    let go = [Command::Cheat { player: 0, cheat: Cheat::Invulnerable(true) }, Command::Order { player: 0, units: vec![ship], order: Order::Move(FxVec3::new(x, Fx::ZERO, z)), queue: false }];
    let mut result = None;
    for t in 0..30 * 600 {
        let events = tick(&mut sim, &mut ais, if t == 0 { &go } else { &[] });
        if let Some(v) = ended(&events) {
            result = Some((v, t));
            break;
        }
    }
    let at = sim.unit(ship).map(|u| (u.pos.x.to_int(), u.pos.z.to_int()));
    println!("result {result:?}; the ship at {at:?}");
    assert_eq!(result.map(|r| r.0), Some(true), "the ship gets through and the mission is won");
}

/// Lightning Recon is lost when an enemy unit gets west of x = 4500, the line before the
/// player's base; Surprise at Labrodorite when one gets west of x = 25 (off the map's west
/// edge: "do not let any Arm units escape to the west"). Neither was read.
#[test]
fn enemies_passing_x_lose_the_mission() {
    for (file, line) in [("Lightning Recon.ota", 4500), ("Surprise at Labrodorite.ota", 25)] {
        let Some(Loaded { mut sim, .. }) = load(file, "Medium") else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let lose = ta_sim::mission::Objective::AnyUnitPasses(ta_sim::mission::Crossing { at: Fx::from_int(line), toward: ta_data::mission::Toward::West });
        assert!(sim.mission.as_ref().unwrap().defeat.contains(&lose), "{file}: {:?}", sim.mission.as_ref().unwrap().defeat);
        // Our units hold their fire; an enemy scout of the east runs west, past the line.
        let ours: Vec<UnitId> = sim.units().filter(|u| u.owner == 0).map(|u| u.id).collect();
        let scout = sim.units().filter(|u| u.owner == 1 && sim.unit_type(u).locomotion == ta_sim::Locomotion::Ground).max_by_key(|u| (u.pos.x, u.id)).map(|u| u.id).unwrap();
        let (sx, sz) = sim.unit(scout).map(|u| (u.pos.x, u.pos.z)).unwrap();
        let to = FxVec3::new(Fx::from_int(line - 400).max(Fx::from_int(8)), Fx::ZERO, sz);
        println!("{file}: {} at ({}, {}) runs to x {}", sim.unit_type(sim.unit(scout).unwrap()).name, sx.to_int(), sz.to_int(), to.x.to_int());
        let orders = [
            Command::Order { player: 0, units: ours, order: Order::SetStates { fire: 0, movement: 0 }, queue: false },
            Command::Order { player: 1, units: vec![scout], order: Order::Move(to), queue: false },
        ];
        let mut result = None;
        for t in 0..30 * 300 {
            sim.step(if t == 0 { &orders } else { &[] });
            if let Some(v) = ended(&sim.take_events()) {
                result = Some((v, t));
                break;
            }
        }
        let past = sim.unit(scout).map(|u| u.pos.x.to_int());
        println!("{file}: {result:?}, the scout at x {past:?}");
        assert_eq!(result.map(|r| r.0), Some(false), "{file}: the enemy got past x = {line}");
        assert!(past.is_some_and(|x| x < line), "{file}: lost when the scout crossed");
    }
}

/// Factories build what their scripts say, one order after another: Jungle Journey's Kbot
/// Lab three Crashers and then three Thuds, its advanced lab three Cans (`b corcrash 3, b
/// corthud 3`), and nothing more.
#[test]
fn factories_build_what_their_scripts_ask() {
    let Some(Loaded { mut sim, .. }) = load("Jungle Journey.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    sim.cheats_allowed = true;
    let (lab, adv) = (find(&sim, 0, "CORLAB"), find(&sim, 0, "CORALAB"));
    assert!(sim.runs_mission_script(lab) && sim.runs_mission_script(adv));
    let mut built: Vec<(UnitId, String)> = Vec::new();
    let mut ais = computer_players(&sim);
    let fast = [Command::Cheat { player: 0, cheat: Cheat::Unlimited(true) }];
    for t in 0..30 * 600 {
        for e in tick(&mut sim, &mut ais, if t == 0 { &fast } else { &[] }) {
            if let SimEvent::UnitCompleted { id, type_id, .. } = e
                && let Some(f) = sim.unit(id).and_then(|u| u.factory)
            {
                built.push((f, sim.types.get(type_id).name.clone()));
            }
        }
        if !sim.runs_mission_script(lab) && !sim.runs_mission_script(adv) {
            break;
        }
    }
    let of = |f: UnitId| built.iter().filter(|b| b.0 == f).map(|b| b.1.to_ascii_uppercase()).collect::<Vec<_>>();
    println!("lab {:?}; advanced lab {:?}", of(lab), of(adv));
    assert_eq!(of(lab), ["CORCRASH", "CORCRASH", "CORCRASH", "CORTHUD", "CORTHUD", "CORTHUD"]);
    assert_eq!(of(adv), ["CORCAN", "CORCAN", "CORCAN"]);
    assert!(sim.unit(lab).unwrap().factory_queue.is_empty(), "and nothing more");
}

/// Hovercraft transports set their units down one at a time, a `u` and a point each: the
/// Core Contingency's last Arm mission lands its army so (`u 3077 3758, u 3077 3868, u 3077
/// 3978, u 3177 3788, u 3277 3798, u 3377 3818`). (Our side can't be hurt here: the landing
/// is under fire.)
#[test]
fn transports_set_down_one_unit_a_point() {
    let Some(Loaded { mut sim, idents, .. }) = load("EXP1AC12.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    sim.cheats_allowed = true;
    let hover = idents["JOHNB"];
    let aboard: Vec<UnitId> = sim.unit(hover).unwrap().cargo.clone();
    assert_eq!(aboard.len(), 6);
    let mut ais = computer_players(&sim);
    let mut drops = Vec::new();
    let safe = [Command::Cheat { player: 0, cheat: Cheat::Invulnerable(true) }];
    for t in 0..30 * 240 {
        for e in tick(&mut sim, &mut ais, if t == 0 { &safe } else { &[] }) {
            if let SimEvent::UnitUnloaded { transport, unit } = e
                && transport == hover
                && let Some(u) = sim.unit(unit)
            {
                drops.push((u.pos.x.to_int(), u.pos.z.to_int(), sim.unit(hover).map_or(0, |h| h.cargo.len())));
            }
        }
        if !sim.runs_mission_script(hover) {
            break;
        }
    }
    println!("set down at {drops:?}");
    assert_eq!(drops.len(), 6, "all six are set down");
    // Each at its own point: they spread over the 300 pixels the points span, east to west,
    // where a single unloading would have put them all down round the first.
    let (lo, hi) = (drops.iter().map(|p| p.0).min().unwrap(), drops.iter().map(|p| p.0).max().unwrap());
    assert!(hi - lo > 200, "spread from x {lo} to {hi}");
    assert_eq!(drops.iter().map(|d| d.2).collect::<Vec<_>>(), [5, 4, 3, 2, 1, 0], "one a point");
}

/// A shipyard set to blow itself up (`wa target1, w 20, d`) waits for its guard to be
/// attacked, then 20 seconds (TA's waits are seconds), then goes up at once.
#[test]
fn scripts_wait_seconds_and_self_destruct() {
    let Some(Loaded { mut sim, idents, .. }) = load("Crossing the Long Lakes.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    sim.cheats_allowed = true;
    let (yard, guard) = (idents["SYTWO"], idents["TARGET1"]);
    let mut ais = computer_players(&sim);
    for _ in 0..30 * 5 {
        tick(&mut sim, &mut ais, &[]);
    }
    assert!(sim.unit(yard).is_some(), "the shipyard waits for its guard to be attacked");
    let attack = [Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![guard]) }];
    let mut gone = None;
    for t in 0..30 * 40 {
        tick(&mut sim, &mut ais, if t == 0 { &attack } else { &[] });
        if gone.is_none() && sim.unit(yard).is_none_or(|u| u.dead) {
            gone = Some(t);
        }
    }
    println!("the shipyard blew up {gone:?} ticks after its guard fell");
    let t = gone.expect("the shipyard blows itself up");
    assert!((20 * 30..20 * 30 + 15).contains(&t), "20 seconds after");
}

/// Units placed with `Immunity=1` take no harm: the Core campaign's first mission has its
/// Commander "deactivated" (holding its fire for an hour) and immune, while the player's
/// strike force cleans the Arm out. It was lost in a minute.
#[test]
fn immune_units_take_no_harm() {
    let Some(Loaded { mut sim, .. }) = load("CC01.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let com = find(&sim, 0, "CORCOM");
    assert!(sim.is_immune(com));
    let max = sim.unit_type(sim.unit(com).unwrap()).max_health;
    let mut ais = computer_players(&sim);
    let mut hit = false;
    for t in 0..30 * 120 {
        let events = tick(&mut sim, &mut ais, &[]);
        assert_eq!(ended(&events), None, "decided at tick {t}");
        let u = sim.unit(com).expect("the Commander");
        hit |= u.last_attacker.is_some();
        assert_eq!(u.health, max, "unharmed at tick {t}");
    }
    println!("the Commander was {}attacked", if hit { "" } else { "never " });
}

/// Scripts keep a game deterministic: a mission set up twice plays the same, tick for tick,
/// and so does a copy taken while the scripts run (saved games and replays, multiplayer).
#[test]
fn missions_with_scripts_play_the_same_twice() {
    for file in ["Mesa Run.ota", "Crossing the Long Lakes.ota", "EXP1AC12.ota"] {
        let (Some(a), Some(b)) = (load(file, "Medium"), load(file, "Medium")) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let (mut a, mut b) = (a.sim, b.sim);
        let (mut ais_a, mut ais_b) = (computer_players(&a), computer_players(&b));
        let mut copy = None;
        for t in 0..30 * 100 {
            tick(&mut a, &mut ais_a, &[]);
            tick(&mut b, &mut ais_b, &[]);
            if t % 300 == 0 {
                assert_eq!(a.checksum(), b.checksum(), "{file}: set up twice, apart at tick {t}");
            }
            if t == 30 * 20 {
                copy = Some((a.clone(), ais_a.clone()));
            }
        }
        let (mut c, mut ais_c) = copy.unwrap();
        for _ in 30 * 20 + 1..30 * 100 {
            tick(&mut c, &mut ais_c, &[]);
        }
        assert_eq!(c.checksum(), a.checksum(), "{file}: the copy went its own way");
    }
}

/// Loads every campaign mission and runs 30 s with the AI, as the game mounts its content, with
/// the mod `TA_TEST_MOD` names over it, if any (`TA_TEST_MOD=<mod folder> cargo test --release -p
/// ta_sim --test mission every_mission -- --ignored --nocapture`). A mission decided before the
/// player does anything points at a misread objective, or at data the mission is not played with:
/// it says which goals decided it, and what the data lacks of what it places.
#[test]
#[ignore]
fn every_mission_loads_and_runs() {
    let Some(vfs) = game_vfs() else { return };
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let (mut early, mut unplayable) = (Vec::new(), Vec::new());
    let mut total = 0;
    for c in mission::campaigns(&vfs) {
        for entry in &c.missions {
            // (What the game does not start, said so instead: see `every_campaign_mission_can_be_played`.)
            if let Some(m) = Mission::load(&vfs, &entry.file)
                && let Some(why) = m.schema("Medium").and_then(|s| ta_sim::mission::unplayable(&m, s, &types))
            {
                println!("  {:10} not playable: {why:?}", entry.file);
                unplayable.push(entry.file.clone());
                continue;
            }
            let Some(Loaded { mut sim, setup, .. }) = load_from(&vfs, data.clone(), types.clone(), &entry.file, "Medium") else {
                println!("  !! {} failed to load", entry.file);
                continue;
            };
            total += 1;
            let ours = sim.units().filter(|u| u.owner == 0).count();
            let mut ais: Vec<ta_ai::SkirmishAi> =
                (1..sim.players.len() as u8).map(|p| ta_ai::SkirmishAi::new(p, &sim, ta_ai::Difficulty::Normal)).collect();
            let t0 = std::time::Instant::now();
            let mut ended = None;
            for tick in 0..30 * 30 {
                let mut cmds = Vec::new();
                for ai in &mut ais {
                    cmds.extend(ai.think(&sim));
                }
                sim.step(&cmds);
                for e in sim.take_events() {
                    if let SimEvent::MissionEnded { victory } = e {
                        ended = Some((victory, tick));
                    }
                }
                if ended.is_some() {
                    break;
                }
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let why = match ended {
                Some(_) => {
                    let (won, lost) = sim.mission_goals_met();
                    let goals: Vec<String> = won.iter().chain(&lost).map(|o| o.describe(&sim.types)).collect();
                    format!(" ({})", goals.join(", "))
                }
                None => String::new(),
            };
            let skipped = if setup.skipped.is_empty() { String::new() } else { format!(", unknown {:?}", setup.skipped) };
            println!(
                "  {:10} {:>4} units ({ours} ours{skipped}), 30 s in {ms:6.0} ms{}{why}",
                entry.file,
                sim.unit_count(),
                ended.map_or(String::new(), |e| format!("  ENDED {e:?}"))
            );
            if ended.is_some() {
                early.push(entry.file.clone());
            }
        }
    }
    println!("{total} missions played; decided early: {early:?}; not playable: {unplayable:?}");
}

#[test]
#[ignore = "checks every campaign difficulty against the locally installed original game"]
fn every_campaign_difficulty_has_playable_objectives_at_the_start() {
    let install = ta_vfs::install::discover(None).expect("the campaign audit needs an installed game");
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let campaigns = mission::campaigns(&vfs);
    assert!(!campaigns.is_empty());
    let mut total = 0;
    for campaign in campaigns {
        for entry in &campaign.missions {
            for difficulty in ["Easy", "Medium", "Hard"] {
                let Loaded { mut sim, mission, .. } = load_from(&vfs, data.clone(), types.clone(), &entry.file, difficulty)
                    .unwrap_or_else(|| panic!("{} {difficulty} must load", entry.file));
                assert!(mission.schema(difficulty).is_some(), "{} has no schema or fallback for {difficulty}", entry.file);
                let rules = sim.mission.as_ref().unwrap();
                assert!(!rules.victory.is_empty(), "{} has no winning condition", entry.file);
                assert_eq!(rules.victory.len(), mission.victory.len(), "{} {difficulty} has an unresolved victory unit type", entry.file);
                assert!(mission.defeat.iter().all(|goal| Objective::from_goal(goal, &types).is_some()), "{} {difficulty} has an unresolved defeat unit type", entry.file);
                assert!(sim.units().any(|u| u.owner == 0));
                for unit in sim.units() {
                    assert!(unit.cargo.len() <= sim.unit_type(unit).transport_capacity as usize, "{} {difficulty} overloaded a transport", entry.file);
                    if let Some(carrier) = unit.carried_by {
                        let carrier = sim.unit(carrier).unwrap();
                        assert!(carrier.owner == unit.owner && sim.unit_type(carrier).can_carry(sim.unit_type(unit)), "{} {difficulty} placed invalid cargo", entry.file);
                    }
                }
                for _ in 0..15 { sim.step(&[]); }
                assert_eq!(sim.mission.as_ref().unwrap().outcome, None, "{} {difficulty} must not end immediately after loading", entry.file);
                total += 1;
            }
        }
    }
    println!("{total} campaign/difficulty combinations have playable initial objectives");
}

/// Plays a mission (`TA_MISSION`, default every one) for `TA_MINUTES` with nobody at the
/// player's controls, and prints what the scripted factories built, how many scripts still
/// run and how it ended.
#[test]
#[ignore]
fn missions_play_their_scripts() {
    let Some(install) = ta_vfs::install::discover(None).ok() else { return };
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let files: Vec<String> = match std::env::var("TA_MISSION") {
        Ok(f) => vec![f],
        Err(_) => mission::campaigns(&vfs).iter().flat_map(|c| c.missions.iter().map(|m| m.file.clone())).collect(),
    };
    let minutes: u64 = std::env::var("TA_MINUTES").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    for file in files {
        let Some(Loaded { mut sim, .. }) = load(&file, "Medium") else { continue };
        let factories: Vec<UnitId> = sim.units().filter(|u| sim.unit_type(u).is_factory && sim.runs_mission_script(u.id)).map(|u| u.id).collect();
        let scripts = sim.mission.as_ref().map_or(0, |m| m.scripts.len());
        let mut ais = computer_players(&sim);
        let mut built: std::collections::BTreeMap<String, u32> = Default::default();
        let mut result = None;
        for t in 0..30 * 60 * minutes {
            for e in tick(&mut sim, &mut ais, &[]) {
                match e {
                    SimEvent::UnitCompleted { id, type_id, .. } if sim.unit(id).and_then(|u| u.factory).is_some_and(|f| factories.contains(&f)) => {
                        *built.entry(sim.types.get(type_id).name.clone()).or_default() += 1;
                    }
                    SimEvent::MissionEnded { victory } => result = Some((victory, t / 30)),
                    _ => {}
                }
            }
            if result.is_some() {
                break;
            }
        }
        let left = sim.mission.as_ref().map_or(0, |m| m.scripts.len());
        println!("{file}: {scripts} scripts, {left} still running; {} scripted factories built {built:?}; ended {result:?}", factories.len());
    }
}

/// Prints, each second, where the units named in `TA_TRACE_UNITS` (idents, unit types for their
/// first one, or `#37`: the number `what_the_scripted_raids_come_to` gives a raider) are and what
/// they do (`TA_MISSION`, `TA_SECONDS`).
#[test]
#[ignore]
fn trace_mission_units() {
    let file = std::env::var("TA_MISSION").unwrap_or_else(|_| "Mesa Run.ota".into());
    let Some(Loaded { mut sim, idents, .. }) = load(&file, "Medium") else { return };
    let names = std::env::var("TA_TRACE_UNITS").unwrap_or_else(|_| "AIR7,CORCOM".into());
    let watched: Vec<(String, UnitId)> = names
        .split(',')
        .filter_map(|n| {
            let n = n.trim().to_ascii_uppercase();
            let id = idents.get(&n).copied().or_else(|| sim.units().find(|u| sim.unit_type(u).name.eq_ignore_ascii_case(&n) || n == format!("#{}", u.id.slot)).map(|u| u.id))?;
            Some((n, id))
        })
        .collect();
    let seconds: u64 = std::env::var("TA_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let mut ais = computer_players(&sim);
    for t in 0..30 * seconds {
        let owners: std::collections::HashMap<UnitId, (u8, String)> = sim.units().map(|u| (u.id, (u.owner, sim.unit_type(u).name.clone()))).collect();
        for e in tick(&mut sim, &mut ais, &[]) {
            match e {
                SimEvent::UnitDestroyed { id, .. } if watched.iter().any(|w| w.1 == id) => println!("tick {t}: {:?} destroyed", owners.get(&id)),
                SimEvent::UnitUnloaded { transport, unit } => println!("tick {t}: {:?} sets {:?} down", owners.get(&transport), owners.get(&unit)),
                SimEvent::OrderFailed { unit, reason } => println!("tick {t}: {:?}: {reason}", owners.get(&unit)),
                SimEvent::MissionEnded { victory } => println!("tick {t}: mission ended, victory {victory}"),
                _ => {}
            }
        }
        if t % 30 == 0 {
            for (n, id) in &watched {
                if let Some(u) = sim.unit(*id) {
                    let name = |id: UnitId| sim.unit(id).map(|a| format!("{}@({}, {})", sim.unit_type(a).name, a.pos.x.to_int(), a.pos.z.to_int()));
                    let attacker = u.last_attacker.and_then(name);
                    let aim = u.weapons[0].target.and_then(|t| match t {
                        Target::Unit(id) => name(id),
                        other => Some(format!("{other:?}")),
                    });
                    println!(
                        "{t:5} {n}: ({}, {}, y {}) hp {} carried {:?} cargo {} scripted {} orders {:?} hit by {attacker:?} aiming at {aim:?}",
                        u.pos.x.to_int(),
                        u.pos.z.to_int(),
                        u.pos.y.to_int(),
                        u.health.to_int(),
                        u.carried_by.map(|c| c.slot),
                        u.cargo.len(),
                        sim.runs_mission_script(*id),
                        u.orders.iter().take(3).collect::<Vec<_>>()
                    );
                }
            }
        }
    }
}

#[test]
#[ignore]
fn trace_mission_deaths() {
    let file = std::env::var("TA_MISSION").unwrap_or_else(|_| "AC09.ota".into());
    let Some(Loaded { mut sim, .. }) = load(&file, "Medium") else { return };
    let mut ais: Vec<ta_ai::SkirmishAi> = (1..sim.players.len() as u8).map(|p| ta_ai::SkirmishAi::new(p, &sim, ta_ai::Difficulty::Normal)).collect();
    if let Some(m) = &sim.mission {
        println!("win {:?}; lose {:?}; {} scripts", m.victory, m.defeat, m.scripts.len());
    }
    for tick in 0..30 * 30 {
        let mut cmds = Vec::new();
        for ai in &mut ais {
            cmds.extend(ai.think(&sim));
        }
        let owners: std::collections::HashMap<ta_sim::UnitId, (u8, String, Option<ta_sim::UnitId>)> =
            sim.units().map(|u| (u.id, (u.owner, sim.unit_type(u).name.clone(), u.last_attacker))).collect();
        sim.step(&cmds);
        for e in sim.take_events() {
            match e {
                SimEvent::UnitDestroyed { id, .. } => {
                    let (o, n, by) = owners.get(&id).cloned().unwrap_or_default();
                    let killer = by.and_then(|k| owners.get(&k)).map(|(ko, kn, _)| format!("{kn}/p{ko}"));
                    println!("tick {tick}: {n} (player {o}) destroyed by {killer:?}");
                }
                SimEvent::MissionEnded { victory } => {
                    println!("tick {tick}: mission ended, victory {victory}");
                    return;
                }
                _ => {}
            }
        }
    }
}

/// What the computer players' scripted raids come to (`a NAME` in their scripts), mission by
/// mission, with nobody at the player's controls: how many attack steps on the player's units there
/// were, how many were given up with their target alive (at once, or on the way), got to within
/// reach of it, ended with it destroyed or with the raider dead; when the player lost a unit first,
/// what they had at the end, and how it was decided. `TA_MISSION=AC07.ota,CC22.ota` for some (every
/// campaign mission with a raid by default), `TA_TEST_MINUTES` (8), `TA_TEST_DIFFICULTY` (Medium),
/// `TA_TEST_BATTLES=2` at once, `TA_TEST_DETAILS=1` each raider's raids.
#[test]
#[ignore]
fn what_the_scripted_raids_come_to() {
    let Some(vfs) = game_vfs() else { return };
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let number = |name: &str, usual: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let (minutes, battles) = (number("TA_TEST_MINUTES", 8), number("TA_TEST_BATTLES", 1));
    let details = std::env::var("TA_TEST_DETAILS").is_ok();
    let difficulty = std::env::var("TA_TEST_DIFFICULTY").unwrap_or_else(|_| "Medium".into());
    let files: Vec<String> = match std::env::var("TA_MISSION") {
        Ok(names) => names.split(',').map(|n| n.trim().to_string()).collect(),
        Err(_) => {
            let raids = |file: &str| {
                let Some(m) = Mission::load(&vfs, file) else { return false };
                let Some(s) = m.schema(&difficulty) else { return false };
                s.units.iter().any(|u| u.player != 1 && u.script.iter().any(|c| matches!(c, ta_data::mission::MissionCommand::Attack(_)))) && ta_sim::mission::unplayable(&m, s, &types).is_none()
            };
            mission::campaigns(&vfs).iter().flat_map(|c| c.missions.iter().map(|m| m.file.clone())).filter(|f| raids(f)).collect()
        }
    };
    let next = AtomicU32::new(0);
    let lines = std::sync::Mutex::new(vec![String::new(); files.len()]);
    std::thread::scope(|scope| {
        for _ in 0..battles {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed) as usize;
                    let Some(file) = files.get(i) else { break };
                    let Some(loaded) = load_from(&vfs, data.clone(), types.clone(), file, &difficulty) else { continue };
                    let line = raids_of(loaded, file, minutes, details);
                    println!("{line}");
                    lines.lock().unwrap()[i] = line;
                }
            });
        }
    });
    println!("---- {} missions, {minutes} minutes each, {difficulty}", files.len());
    for line in lines.into_inner().unwrap() {
        println!("{line}");
    }
}

/// A scripted attack step on one of the player's units.
struct Raid {
    unit: UnitId,
    what: String,
    target: UnitId,
    began: u64,
    /// How far the target was when it began, and the nearest the raider came to it (px); whether it
    /// came within its guns' reach.
    far: i32,
    near: i32,
    reached: bool,
    /// Whether its attack became an attack-move on the way (to where its side last saw its target).
    searched: bool,
    end: Option<(u64, &'static str)>,
}

/// Plays a mission for `minutes` with nobody at the player's controls: a line on what the raids came
/// to (see `what_the_scripted_raids_come_to`).
fn raids_of(loaded: Loaded, file: &str, minutes: u64, details: bool) -> String {
    let Loaded { mut sim, mission, .. } = loaded;
    let mut ais = computer_players(&sim);
    let ours = |sim: &Sim| sim.units().filter(|u| u.owner == 0 && !u.dead).count();
    let at_start = ours(&sim);
    let commander = sim.units().find(|u| u.owner == 0 && sim.unit_type(u).def.is_commander).map(|u| u.id);
    let mut raids: Vec<Raid> = Vec::new();
    let (mut first_loss, mut losses, mut commander_lost, mut ended) = (None, Vec::new(), None, None);
    for t in 1..=30 * 60 * minutes {
        for e in tick(&mut sim, &mut ais, &[]) {
            match e {
                SimEvent::UnitDestroyed { id, owner: 0, removed: false, killer, .. } => {
                    first_loss.get_or_insert(t / 30);
                    losses.push(t / 30);
                    if Some(id) == commander {
                        let by = killer.and_then(|k| sim.unit(k)).map_or_else(|| "?".into(), |k| sim.unit_type(k).name.clone());
                        commander_lost = Some((t / 30, by));
                    }
                }
                SimEvent::MissionEnded { victory } => ended = Some((victory, t / 30)),
                _ => {}
            }
        }
        for raid in raids.iter_mut().filter(|r| r.end.is_none()) {
            let Some(u) = sim.unit(raid.unit).filter(|u| !u.dead) else {
                raid.end = Some((t, "died"));
                continue;
            };
            let Some(target) = sim.unit(raid.target).filter(|x| !x.dead) else {
                raid.end = Some((t, "destroyed"));
                continue;
            };
            let gap = (target.pos - u.pos).length_xz().to_int() as i32;
            raid.near = raid.near.min(gap);
            let reach = sim.unit_type(u).weapons.iter().flatten().map(|&w| sim.weapon_types.get(w).range.to_int() as i32).max().unwrap_or(0);
            raid.reached |= gap <= reach + sim.unit_type(target).radius.to_int() as i32;
            match u.orders.front() {
                Some(Order::Attack(Target::Unit(x))) if *x == raid.target => {}
                Some(Order::Fight(_)) => raid.searched = true,
                _ => raid.end = Some((t, "given up")),
            }
        }
        for u in sim.units().filter(|u| !u.dead && u.owner != 0 && sim.runs_mission_script(u.id)) {
            let Some(Order::Attack(Target::Unit(target))) = u.orders.front() else { continue };
            let Some(x) = sim.unit(*target).filter(|x| x.owner == 0) else { continue };
            if raids.iter().any(|r| r.end.is_none() && r.unit == u.id) {
                continue;
            }
            let far = (x.pos - u.pos).length_xz().to_int() as i32;
            raids.push(Raid { unit: u.id, what: sim.unit_type(u).name.clone(), target: *target, began: t, far, near: far, reached: false, searched: false, end: None });
        }
        if ended.is_some() {
            break;
        }
    }
    if details {
        for r in &raids {
            let end = r.end.map_or("still at it".into(), |(t, how)| format!("{how} after {} s", (t - r.began) / 30));
            println!("    {} {:?} at {} s: from {} px to {} px{}{}, {end}", r.what, r.unit.slot, r.began / 30, r.far, r.near, if r.reached { ", in reach" } else { "" }, if r.searched { ", searched" } else { "" });
        }
    }
    let count = |f: &dyn Fn(&Raid) -> bool| raids.iter().filter(|r| f(r)).count();
    let ended_as = |how: &str| count(&|r| r.end.is_some_and(|e| e.1 == how));
    let mut raiders: Vec<UnitId> = raids.iter().map(|r| r.unit).collect();
    raiders.sort();
    raiders.dedup();
    let by = |s: u64| losses.iter().filter(|&&l| l <= s).count();
    let outcome = match ended {
        Some((victory, s)) => {
            let (won, lost) = sim.mission_goals_met();
            let goals: Vec<String> = won.iter().chain(&lost).map(|o| o.describe(&sim.types)).collect();
            format!("{} at {s} s ({})", if victory { "WON" } else { "LOST" }, goals.join(", "))
        }
        None => "undecided".into(),
    };
    format!(
        "{file}\t{}\traiders {}\tsteps {}\tat once {}\tgiven up {}\tin reach {}\tdestroyed {}\tdied {}\tat it {}\tsearched {}\tfirst loss {}\tlost {}/{}/{}\tours {at_start} to {}\tcommander {}\t{outcome}",
        mission.name,
        raiders.len(),
        raids.len(),
        count(&|r| r.end.is_some_and(|(t, how)| how == "given up" && t - r.began <= 30)),
        ended_as("given up"),
        count(&|r| r.reached),
        ended_as("destroyed"),
        ended_as("died"),
        count(&|r| r.end.is_none()),
        count(&|r| r.searched),
        first_loss.map_or("none".into(), |s| format!("{s} s")),
        by(120),
        by(300),
        losses.len(),
        ours(&sim),
        commander_lost.map_or_else(|| if commander.is_some() { "alive".into() } else { "none".to_string() }, |(s, by)| format!("lost at {s} s to {by}")),
    )
}

// ---- The mission editor's unit keys in TA's missions -------------------------------------------

/// Core mission 1's Commander, "deactivated" and immune, is marked `AiIgnore`: the Arm's
/// units never aim at it, and its computer player never sends anything after it.
#[test]
fn the_deactivated_commander_is_ignored() {
    let Some(Loaded { mut sim, .. }) = load("CC01.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let com = find(&sim, 0, "CORCOM");
    assert!(sim.ai_ignores(com) && sim.is_immune(com));
    let mut ais = computer_players(&sim);
    for t in 0..30 * 120 {
        tick(&mut sim, &mut ais, &[]);
        for u in sim.units().filter(|u| u.owner != 0) {
            assert!(!u.weapons.iter().any(|w| w.target == Some(Target::Unit(com))), "tick {t}: {} aims at the Commander", sim.unit_type(u).name);
            assert!(!u.orders.iter().any(|o| matches!(o, Order::Attack(Target::Unit(c)) if *c == com)), "tick {t}: {} is sent at the Commander", sim.unit_type(u).name);
        }
    }
}

/// Miniement Landing: "your Shipyard is a high priority target" (`AiPriorityTarget` on it
/// and a Guardian); the Core's escorts guard the transports by type (`g CORTSHIP`), where
/// they used to leave for the map's corner at once.
#[test]
fn miniement_landing_marks_the_shipyard_and_escorts_the_transports() {
    let Some(Loaded { mut sim, .. }) = load("Miniement Landing.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let yard = find(&sim, 0, "ARMSY");
    assert!(sim.is_priority_target(yard));
    let marked: Vec<String> = sim.priority_targets().iter().filter_map(|&id| sim.unit(id)).map(|u| format!("{}@{},{}", sim.unit_type(u).name, u.pos.x.to_int(), u.pos.z.to_int())).collect();
    assert_eq!(marked.len(), 2, "{marked:?}");
    sim.step(&[]);
    let transports: Vec<UnitId> = sim.units().filter(|u| sim.unit_type(u).name.eq_ignore_ascii_case("CORTSHIP")).map(|u| u.id).collect();
    let escorts: Vec<UnitId> = sim.units().filter(|u| u.owner == 1 && sim.unit_type(u).name.eq_ignore_ascii_case("CORROY") && u.pos.x < Fx::from_int(700)).map(|u| u.id).collect();
    assert_eq!(escorts.len(), 5);
    let name = |id: UnitId| sim.unit(id).map(|u| format!("{}@{},{}", sim.unit_type(u).name, u.pos.x.to_int(), u.pos.z.to_int()));
    for e in escorts {
        let front = sim.unit(e).unwrap().orders.front().cloned();
        let guarded = match front {
            Some(Order::Guard(t)) => Some(t),
            _ => None,
        };
        assert!(guarded.is_some_and(|t| transports.contains(&t)), "{:?} guards {:?} ({front:?})", name(e), guarded.and_then(name));
    }
}

/// `MoveUnitToRadius` naming a building is "build one there": Guardian Hill's "build a
/// Punisher on top of Guardian Hill" (a finished one; a nanoframe isn't one).
#[test]
fn a_building_raised_in_the_area_meets_its_goal() {
    let Some(Loaded { mut sim, .. }) = load("Guardian Hill.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let pun = sim.types.id("CORPUN").unwrap();
    let site = sim.find_build_site(pun, FxVec3::from_ints(1570, 0, 3480), 12).expect("room on the hill");
    // (The hill's Arm guns can't hurt it: this is about the goal.)
    sim.cheats_allowed = true;
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Invulnerable(true) }]);
    let frame = sim.spawn_unit(pun, 0, site, 0, false).unwrap();
    for _ in 0..30 * 2 {
        sim.step(&[]);
        assert_eq!(ended(&sim.take_events()), None, "a nanoframe is no Punisher");
    }
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![frame]) }]);
    sim.spawn_unit(pun, 0, site, 0, true).unwrap();
    let result = (0..30 * 2).find_map(|_| {
        sim.step(&[]);
        ended(&sim.take_events())
    });
    assert_eq!(result, Some(true), "the Punisher on the hill wins");
}

/// Attack on Barrack: "destroy the Advanced Kbot Lab and all the Dominators", both goals
/// (`KillUnitType=CORALAB, 1`, `KillAllOfType=CORHRK`); the Core builds its Dominators first
/// (`BuildPriority=CORHRK`).
#[test]
fn attack_on_barrack_takes_both_goals() {
    let Some(Loaded { mut sim, idents, .. }) = load("Attack on Barrack.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let hrk = sim.types.id("CORHRK").unwrap();
    assert_eq!(sim.build_priority(1).collect::<Vec<_>>(), vec![hrk]);
    sim.cheats_allowed = true;
    let run = |sim: &mut Sim, kill: Vec<UnitId>, ticks: u32| {
        sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(kill) }]);
        (0..ticks).find_map(|_| {
            sim.step(&[]);
            ended(&sim.take_events())
        })
    };
    assert_eq!(run(&mut sim, vec![idents["LAB"]], 60), None, "the lab alone");
    let dominators: Vec<UnitId> = sim.units().filter(|u| u.type_id == hrk).map(|u| u.id).collect();
    assert_eq!(run(&mut sim, dominators, 60), Some(true), "and every Dominator");
}

/// Sink the Battleship: the Titans start in control group 1 (`InitialGroup=1`; "keep your
/// Titans concentrated"), the limit is 250 units each, and sinking the battleship, which the
/// mission marks critical (the enemy's), wins.
#[test]
fn sink_the_battleship_groups_the_titans_and_is_won_by_sinking_it() {
    let Some(Loaded { mut sim, idents, setup, .. }) = load("Sink the Battleship.ota", "Easy") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    assert_eq!(sim.unit_limit, 250);
    let titans: Vec<String> = setup.control_groups.iter().map(|&(g, id)| format!("{g}:{}", sim.unit_type(sim.unit(id).unwrap()).name)).collect();
    assert_eq!(titans, ["1:CORTITAN"; 4]);
    sim.cheats_allowed = true;
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![idents["HARRY"]]) }]);
    let result = (0..60).find_map(|_| {
        sim.step(&[]);
        ended(&sim.take_events())
    });
    assert_eq!(result, Some(true));
}

/// Mesa Run's Roach starts aboard "the specified transport" by type (`i CORVALK`: the
/// nearest of the player's Valkyries), as TA's editor allows ("i ARMSHIP").
#[test]
fn passengers_board_a_transport_named_by_type() {
    let Some(Loaded { sim, idents, .. }) = load("Mesa Run.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let named: Vec<UnitId> = idents.values().copied().collect();
    let roaches: Vec<&ta_sim::Unit> = sim.units().filter(|u| u.owner == 0 && sim.unit_type(u).name.eq_ignore_ascii_case("CORROACH")).collect();
    // Two ride Valkyries called T2 and T3; the third rides the one with no name, beside it.
    let unnamed = roaches.iter().filter_map(|r| r.carried_by).filter(|t| !named.contains(t)).count();
    assert!(roaches.iter().all(|r| r.carried_by.is_some()), "every Roach aboard");
    assert_eq!(unnamed, 1);
}

/// Skirmish on the Sand's reserve waits `wa patrol`: on the patrol's three Peewees (the group
/// `patrol`), not only the one called so.
#[test]
fn skirmish_on_the_sand_reserve_waits_on_the_whole_patrol() {
    let Some(Loaded { mut sim, idents, setup, .. }) = load("Skirmish on the Sand.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let patrol = setup.groups["PATROL"].clone();
    assert_eq!(patrol.len(), 3);
    let other = patrol.iter().copied().find(|&p| p != idents["PATROL"]).unwrap();
    // (Rocketeers, Jethros and Hammers in a block west of the patrol.)
    let reserve: Vec<UnitId> =
        sim.units().filter(|u| u.owner == 1 && u.pos.x < Fx::from_int(600) && u.pos.z > Fx::from_int(780) && u.pos.z < Fx::from_int(860) && sim.runs_mission_script(u.id)).map(|u| u.id).collect();
    assert_eq!(reserve.len(), 9);
    sim.cheats_allowed = true;
    for _ in 0..30 {
        sim.step(&[]);
    }
    let waiting = |sim: &Sim| reserve.iter().filter(|&&r| sim.runs_mission_script(r)).count();
    assert_eq!(waiting(&sim), reserve.len(), "all wait");
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![other]) }]);
    for _ in 0..10 {
        sim.step(&[]);
    }
    assert_eq!(waiting(&sim), 0, "a Peewee of the patrol falls: the reserve moves");
}

// ---- The mission editor's unit keys on made-up missions (no install needed) -----------------

/// Game data from TDF files, loaded as a mod's folder is: a gun tower, a target, tanks and a
/// plant that makes them.
fn made_up_data() -> GameData {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let unit = |name: &str, keys: &str| {
        (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nSightDistance=600;\n{keys}\n}}\n"))
    };
    let files = [
        unit("GUN", "Weapon1=GUN;"),
        // (A long-range gun as TA builds them: on hold fire.)
        unit("BERTHA", "Weapon1=GUN;\nNoAutoFire=1;\nStandingFireOrder=0;"),
        unit("TARGET", ""),
        unit("TANK", "Weapon1=GUN;\nMaxVelocity=1;\nCanMove=1;"),
        unit("TANK2", "Weapon1=GUN;\nMaxVelocity=1;\nCanMove=1;"),
        unit("LIFT", "CanFly=1;\nCanMove=1;\nMaxVelocity=1;\nCruiseAlt=60;\nTransportCapacity=1;\nTransportSize=1;"),
        unit("BIG", "MaxVelocity=1;\nCanMove=1;\nFootprintX=6;\nFootprintZ=6;"),
        // (A vehicle that steers: the others above only creep the way they face.)
        unit("ROVER", "MaxVelocity=2;\nAcceleration=1;\nBrakeRate=1;\nTurnRate=2048;\nCanMove=1;\nFootprintX=2;\nFootprintZ=2;"),
        // (The same with a gun.)
        unit("RAIDER", "Weapon1=GUN;\nMaxVelocity=2;\nAcceleration=1;\nBrakeRate=1;\nTurnRate=2048;\nCanMove=1;\nFootprintX=2;\nFootprintZ=2;"),
        unit("PLANT", "Builder=1;\nWorkerTime=100;\nFootprintX=4;\nFootprintZ=4;"),
        // (A gun TA builds on hold fire, though its file says fire at will: the Annihilator.)
        unit("ANNI", "Weapon1=GUN;\nNoAutoFire=1;\nStandingFireOrder=2;\nBuildTime=300;\nFootprintX=2;\nFootprintZ=2;"),
        unit("NANO", "Builder=1;\nWorkerTime=300;\nBuildDistance=300;\nMaxVelocity=1;\nCanMove=1;"),
        ("weapons/gun.tdf".into(), "[GUN]\n{\nrange=400;\nreloadtime=3;\nweaponvelocity=400;\ntolerance=65535;\n[DAMAGE]\n{\ndefault=1;\n}\n}\n".into()),
        (
            "download/plant.tdf".into(),
            "[MENUENTRY1]\n{\nUNITMENU=PLANT;\nMENU=1;\nBUTTON=0;\nUNITNAME=TANK;\n}\n[MENUENTRY2]\n{\nUNITMENU=PLANT;\nMENU=1;\nBUTTON=1;\nUNITNAME=TANK2;\n}\n".into(),
        ),
        ("download/nano.tdf".into(), "[MENUENTRY1]\n{\nUNITMENU=NANO;\nMENU=1;\nBUTTON=0;\nUNITNAME=ANNI;\n}\n".into()),
    ];
    let dir = std::env::temp_dir().join(format!("ta-mission-keys-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    for (path, text) in &files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let data = GameData::load(&vfs);
    std::fs::remove_dir_all(&dir).ok();
    data
}

/// A made-up mission on a flat 1024 × 1024 map: the player (TA player 1) against one computer
/// player (2). `units` are (type, player, x, z, more keys); `header` holds the goals.
fn made_up_mission(header: &str, units: &[(&str, u32, i32, i32, &str)]) -> (Sim, MissionSetup) {
    made_up_mission_in("Made Up.ota", header, units)
}

/// [`made_up_mission`] under a file name of its own (one of TA's missions').
fn made_up_mission_in(file: &str, header: &str, units: &[(&str, u32, i32, i32, &str)]) -> (Sim, MissionSetup) {
    let data = Arc::new(made_up_data());
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let cells = 64 * 64;
    let map = TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let players: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: i == 1 }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &players, 7);
    let placed: String = units.iter().enumerate().map(|(i, (name, player, x, z, more))| format!("[unit{i}]{{Unitname={name};XPos={x};ZPos={z};Player={player};{more}}}")).collect();
    let mission = Mission::from_ota(file, &tdf::parse(&format!("[GlobalHeader]{{{header}[Schema 0]{{Type=Easy;[units]{{{placed}}}}}}}")));
    let setup = ta_sim::mission::setup_mission(&mut sim, &mission, &mission.schemas[0], None);
    sim.cheats_allowed = true;
    (sim, setup)
}

#[test]
fn mission_attack_scripts_resolve_complete_idents_before_unit_types() {
    for ident in ["Power Mike", "TANK2"] {
        let script = format!("InitialMission=a {ident};");
        let (mut sim, _) = made_up_mission("", &[
            ("TANK", 1, 100, 100, &script),
            ("TANK2", 2, 200, 100, "Ident=decoy;"),
            ("TARGET", 2, 300, 100, &format!("Ident={ident};")),
        ]);
        let units = placed_units(&sim);
        sim.step(&[]);
        assert!(matches!(sim.unit(units[0]).unwrap().orders.front(), Some(Order::Attack(Target::Unit(target))) if *target == units[2]), "a {ident} must attack that named unit");
    }
}

/// Ambush!'s convoy (the player's scripted units, on patrol with no `s`) is the mission's for good:
/// the player's orders pass it by, and it keeps to its script. The player's other units take
/// orders as ever.
#[test]
fn ambushs_convoy_keeps_to_its_script_whatever_the_player_says() {
    let units = [
        ("LIFT", 1, 100, 100, "InitialMission=p 900 100;"),
        ("TANK", 1, 100, 300, ""),
        ("TARGET", 2, 900, 900, ""),
        // (An `s` after a patrol never comes.)
        ("LIFT", 1, 100, 500, "InitialMission=p 900 500,s;"),
    ];
    let (mut sim, _) = made_up_mission_in("CC03.ota", "", &units);
    let placed = placed_units(&sim);
    let (convoy, tank, late) = (placed[0], placed[1], placed[3]);
    assert!(sim.held_by_mission(convoy) && !sim.held_by_mission(tank));
    let away = FxVec3::from_ints(100, 0, 900);
    sim.step(&[Command::Order { player: 0, units: vec![convoy, tank], order: Order::Move(away), queue: false }]);
    assert!(matches!(sim.unit(convoy).unwrap().orders.front(), Some(Order::Patrol(_))), "the convoy patrols on: {:?}", sim.unit(convoy).unwrap().orders);
    assert_eq!(sim.unit(tank).unwrap().orders.front(), Some(&Order::Move(away)), "the player's own unit moves");
    sim.step(&[Command::SelfDestruct { player: 0, units: vec![convoy] }]);
    assert!(sim.unit(convoy).unwrap().self_destruct_at.is_none(), "nor is it the player's to blow up");
    // (A patrol never ends: two minutes on, round it more than once, the convoy is still the
    // mission's.)
    for _ in 0..30 * 120 {
        sim.step(&[]);
    }
    assert!(sim.held_by_mission(convoy) && sim.held_by_mission(late));
    assert!(matches!(sim.unit(convoy).unwrap().orders.front(), Some(Order::Patrol(_))), "on patrol: {:?}", sim.unit(convoy).unwrap().orders);
}

/// TA's rule for a player's unit given a script (its editor's notes, `TAEread.txt`, 4.3.2.1): the
/// player can't take it over until the script is done, unless an `s` in it hands the unit over
/// sooner, where it comes. The script goes on after the `s` until the player gives the unit
/// orders of their own. A computer player's scripted units are left as they were.
#[test]
fn a_players_scripted_unit_is_the_missions_until_its_s_or_its_end() {
    let (mut sim, _) = made_up_mission("", &[
        // No `s`: the mission's until it gets there.
        ("ROVER", 1, 100, 100, "InitialMission=m 300 100;"),
        // `s` first, as most of TA's are: the player's from the start.
        ("ROVER", 1, 100, 300, "InitialMission=s,m 300 300;"),
        // `s` after a wait (Cutoff in Sector 6895's Atlas): two seconds on.
        ("ROVER", 1, 100, 500, "InitialMission=w 2,s,m 300 500;"),
        ("ROVER", 2, 100, 700, "InitialMission=m 300 700;"),
        ("TARGET", 2, 900, 900, ""),
    ]);
    let placed = placed_units(&sim);
    let (on_its_way, free, waiting, theirs) = (placed[0], placed[1], placed[2], placed[3]);
    assert!(sim.held_by_mission(on_its_way), "held while its move goes on");
    assert!(!sim.held_by_mission(free), "an `s` first: the player's from the start");
    assert!(sim.held_by_mission(waiting), "held until its `s`");
    assert!(!sim.held_by_mission(theirs), "a computer player's units are not held");
    // The `s` is no stop: the unit sets off as its script says.
    sim.step(&[]);
    assert!(matches!(sim.unit(free).unwrap().orders.front(), Some(Order::Move(_))), "it moves on: {:?}", sim.unit(free).unwrap().orders);
    for _ in 0..30 {
        sim.step(&[]);
    }
    assert!(sim.held_by_mission(waiting), "a second in, its wait goes on");
    for _ in 0..40 {
        sim.step(&[]);
    }
    assert!(!sim.held_by_mission(waiting), "its `s` came");
    assert!(sim.unit(waiting).unwrap().orders.iter().any(|o| matches!(o, Order::Move(_))), "its script goes on: {:?}", sim.unit(waiting).unwrap().orders);
    // Orders of the player's: the one let go takes them, the one still on its way does not.
    let away = FxVec3::from_ints(100, 0, 900);
    sim.step(&[Command::Order { player: 0, units: vec![waiting, on_its_way], order: Order::Move(away), queue: false }]);
    assert_eq!(sim.unit(waiting).unwrap().orders.front(), Some(&Order::Move(away)), "the player's to command");
    assert!(!sim.unit(on_its_way).unwrap().orders.contains(&Order::Move(away)), "not the player's yet");
    // There, its script done: the player's.
    for _ in 0..30 * 60 {
        if !sim.held_by_mission(on_its_way) {
            break;
        }
        sim.step(&[]);
    }
    assert!(!sim.held_by_mission(on_its_way), "its script over, it is the player's: at {:?}, {:?}", sim.unit(on_its_way).unwrap().pos, sim.unit(on_its_way).unwrap().orders);
    assert!(sim.unit(on_its_way).unwrap().pos.within_xz(FxVec3::from_ints(300, 0, 100), Fx::from_int(32)), "where its script took it");
}

/// A computer player's unit told to attack in its script (`a ARMCOM`, `a <group>`) sets out for its
/// target wherever that is, as TA's raids do across the map: it gave the order up at once, what
/// stands across the map being neither in its side's sight nor on its radar. A unit of the player's
/// that the mission still holds does so too, but not one it has let go of (`s`) after a unit that
/// can move: that one would show the player where what they cannot see has got to.
#[test]
fn a_scripted_attack_goes_for_what_is_out_of_sight() {
    for (raider, script, goes) in [(2, "a prey,m 100 900", true), (1, "a prey,m 100 900", true), (1, "s,a prey,m 100 900", false)] {
        let (mut sim, _) = made_up_mission("", &[
            ("RAIDER", raider, 100, 100, &format!("InitialMission={script};")),
            ("ROVER", 3 - raider, 900, 900, "Ident=prey;"),
        ]);
        let placed = placed_units(&sim);
        let (unit, prey) = (placed[0], placed[1]);
        for _ in 0..12 {
            sim.step(&[]);
        }
        assert_eq!(sim.seen_by(sim.unit(prey).unwrap(), raider as u8 - 1), Seen::Hidden, "out of sight");
        let front = |sim: &Sim| sim.unit(unit).unwrap().orders.front().cloned();
        let after = Order::Move(FxVec3::from_ints(100, 0, 900));
        if !goes {
            assert_eq!(front(&sim), Some(after), "player {raider}, {script}: on with its script");
            continue;
        }
        assert_eq!(front(&sim), Some(Order::Attack(Target::Unit(prey))), "player {raider}, {script}");
        let fires = (0..30 * 40).any(|_| {
            sim.step(&[]);
            sim.take_events().iter().any(|e| matches!(e, SimEvent::WeaponFired { unit: u, .. } if *u == unit))
        });
        assert!(fires, "player {raider}: it gets there and fires, from {:?}", sim.unit(unit).unwrap().pos);
        // Its target destroyed, on with its script.
        sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![prey]) }]);
        for _ in 0..5 {
            sim.step(&[]);
        }
        assert_eq!(front(&sim), Some(after), "player {raider}");
    }
}

#[test]
fn invalid_mission_player_numbers_cannot_wrap_into_another_players_army() {
    let (sim, _) = made_up_mission("", &[
        ("TANK", 1, 100, 100, ""),
        ("TARGET", 2, 300, 100, ""),
        ("TANK2", 257, 500, 100, ""),
    ]);
    assert_eq!(sim.unit_count(), 2, "player 257 is outside the mission, not player 1");
    assert_eq!(sim.players[0].unit_count, 1);
}

#[test]
fn fractional_campaign_timers_do_not_end_a_mission_ahead_of_time() {
    for (header, victory) in [("VictoryTimerRunsOut=1.5;", true), ("DeathTimerRunsOut=1.5;", false)] {
        let (mut sim, _) = made_up_mission(header, &[("TANK", 1, 100, 100, "")]);
        for _ in 0..44 { sim.step(&[]); }
        assert_eq!(sim.mission.as_ref().unwrap().outcome, None, "a 1.5-second timer must last 45 ticks");
        sim.step(&[]);
        assert_eq!(sim.mission.as_ref().unwrap().outcome, Some(victory));
    }
}

#[test]
fn mission_passengers_share_available_transports_without_exceeding_capacity() {
    for name in ["LIFT", "shuttles"] {
        let aboard = format!("InitialMission=i {name},w 2,m 800 800;");
        let (sim, _) = made_up_mission("", &[
            ("LIFT", 1, 100, 100, "InitialGroup=shuttles;"),
            ("LIFT", 1, 500, 100, "InitialGroup=shuttles;"),
            ("TANK", 1, 150, 100, &aboard),
            ("TANK", 1, 175, 100, &aboard),
            ("TANK", 1, 200, 100, &aboard),
        ]);
        assert!(sim.units().all(|u| u.cargo.len() <= sim.unit_type(u).transport_capacity as usize), "i {name} must respect each transport's capacity");
        assert_eq!(sim.units().filter(|u| u.carried_by.is_some()).count(), 2, "both transports take one passenger");
        let waiting = sim.units().find(|u| sim.unit_type(u).name == "TANK" && u.carried_by.is_none()).unwrap();
        assert!(!waiting.orders.is_empty(), "a passenger without a free transport still runs its own script");
        // (Their scripts have no `s`: aboard or not, they are the mission's until done.)
        assert!(sim.units().filter(|u| sim.unit_type(u).name == "TANK").all(|u| sim.held_by_mission(u.id)));
        assert!(sim.units().filter(|u| sim.unit_type(u).name == "LIFT").all(|u| !sim.held_by_mission(u.id)), "a transport with no script is the player's");
    }
    // An `s` first: the player's from the start, aboard too (Kaki Island Assault's Bulldogs).
    for script in ["InitialMission=s,i LIFT,w 2,m 800 800;", "InitialMission=i LIFT,s,w 2,m 800 800;"] {
        let (sim, _) = made_up_mission("", &[("LIFT", 1, 100, 100, ""), ("TANK", 1, 150, 100, script)]);
        let tank = placed_units(&sim)[1];
        assert!(sim.unit(tank).unwrap().carried_by.is_some(), "{script}: aboard");
        assert!(!sim.held_by_mission(tank), "{script}: the player's from the start");
    }
}

#[test]
fn named_mission_transports_must_be_friendly_and_able_to_carry_the_passenger() {
    for (carrier, player, passenger) in [("TARGET", 1, "TANK"), ("LIFT", 2, "TANK"), ("LIFT", 1, "BIG")] {
        let (sim, _) = made_up_mission("", &[
            (carrier, player, 100, 100, "Ident=bus;"),
            (passenger, 1, 200, 100, "InitialMission=i bus,w 2,m 800 800;"),
        ]);
        assert!(sim.units().all(|u| u.carried_by.is_none()), "a {passenger} cannot board player {player}'s {carrier}");
    }
}

/// Which of the player's units each campaign mission keeps in hand (`Sim::held_by_mission`: TA's
/// rule, scripts without an `s` not the player's until they end), and for how long: at the start,
/// half a minute, one, five and fifteen minutes in, the computer players playing and the player's
/// units left to their scripts (a report: `cargo test --release -p ta_sim --test mission
/// the_players_held_units -- --ignored --nocapture`; `TA_TEST_MINUTES` for a shorter run,
/// `TA_TEST_DIFFICULTY=Easy|Medium|Hard`).
#[test]
#[ignore]
fn the_players_held_units_in_every_mission() {
    let Some(vfs) = game_vfs() else { return };
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let minutes: u64 = std::env::var("TA_TEST_MINUTES").ok().and_then(|m| m.parse().ok()).unwrap_or(15);
    let difficulty = std::env::var("TA_TEST_DIFFICULTY").unwrap_or_else(|_| "Medium".into());
    let marks: Vec<u64> = [30, 60, 300, 900].into_iter().filter(|&s| s <= minutes * 60).collect();
    // "3 CORCOM, 2 ARMCK": the held units by type, most first.
    let kinds = |sim: &Sim| {
        let mut count: std::collections::BTreeMap<String, usize> = Default::default();
        for u in sim.units().filter(|u| sim.held_by_mission(u.id)) {
            *count.entry(sim.unit_type(u).name.clone()).or_default() += 1;
        }
        let mut list: Vec<(String, usize)> = count.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        list.iter().map(|(name, n)| format!("{n} {name}")).collect::<Vec<_>>().join(", ")
    };
    // What the held units are doing: their first orders, by kind.
    let doing = |sim: &Sim| {
        let mut count: std::collections::BTreeMap<&'static str, usize> = Default::default();
        for u in sim.units().filter(|u| sim.held_by_mission(u.id)) {
            let what = match u.orders.front() {
                None => "idle",
                Some(Order::Patrol(_)) => "patrol",
                Some(Order::Wait(n)) if *n > u32::MAX / 2 => "between steps",
                Some(Order::Wait(_)) => "wait",
                Some(Order::WaitAttacked(_)) => "wait attacked",
                Some(Order::Move(_)) => "move",
                Some(Order::Guard(_)) => "guard",
                Some(Order::Attack(_) | Order::AttackType(_)) => "attack",
                Some(Order::Build { .. }) => "build",
                Some(_) => "other",
            };
            *count.entry(if u.carried_by.is_some() { "aboard" } else { what }).or_default() += 1;
        }
        count.iter().map(|(what, n)| format!("{n} {what}")).collect::<Vec<_>>().join(", ")
    };
    let (mut none, mut some) = (0, 0);
    for c in mission::campaigns(&vfs) {
        for entry in &c.missions {
            let Some(Loaded { mut sim, mission, .. }) = load_from(&vfs, data.clone(), types.clone(), &entry.file, &difficulty) else {
                continue;
            };
            let held = |sim: &Sim| sim.units().filter(|u| sim.held_by_mission(u.id)).count();
            let at_start: Vec<UnitId> = sim.units().filter(|u| sim.held_by_mission(u.id)).map(|u| u.id).collect();
            if at_start.is_empty() {
                none += 1;
                continue;
            }
            some += 1;
            let ours = sim.units().filter(|u| u.owner == 0).count();
            let start_kinds = kinds(&sim);
            // Each held unit's script, as the schema has it (the placed unit of its type nearest it).
            let schema = mission.schema(&difficulty).expect("the schema played");
            let mut scripts: std::collections::BTreeMap<String, usize> = Default::default();
            for &id in &at_start {
                let u = sim.unit(id).unwrap();
                let name = sim.unit_type(u).name.clone();
                let placed = schema
                    .units
                    .iter()
                    .filter(|pu| pu.player == 1 && pu.name.eq_ignore_ascii_case(&name))
                    .min_by_key(|pu| ((pu.x - u.pos.x.to_f32()).powi(2) + (pu.z - u.pos.z.to_f32()).powi(2)) as i64);
                *scripts.entry(format!("{name}: {:?}", placed.map(|pu| &pu.script))).or_default() += 1;
            }
            let mut ais: Vec<ta_ai::SkirmishAi> =
                (1..sim.players.len() as u8).map(|p| ta_ai::SkirmishAi::new(p, &sim, ta_ai::Difficulty::Normal)).collect();
            let mut seen = Vec::new();
            let mut ended = None;
            // When each was let go (alive, no longer held), or died.
            let mut fate: Vec<Option<String>> = vec![None; at_start.len()];
            for tick in 1..=minutes * 60 * 30 {
                let mut cmds = Vec::new();
                for ai in &mut ais {
                    cmds.extend(ai.think(&sim));
                }
                sim.step(&cmds);
                for e in sim.take_events() {
                    if let SimEvent::MissionEnded { victory } = e {
                        ended = Some((if victory { "won" } else { "lost" }, tick / 30));
                    }
                }
                for (i, &id) in at_start.iter().enumerate() {
                    if fate[i].is_none() {
                        match sim.unit(id) {
                            None => fate[i] = Some(format!("died {}", tick / 30)),
                            Some(_) if !sim.held_by_mission(id) => fate[i] = Some(format!("let go {}", tick / 30)),
                            _ => {}
                        }
                    }
                }
                if tick % 30 == 0 && marks.contains(&(tick / 30)) {
                    seen.push(format!("{}: {}", tick / 30, held(&sim)));
                }
                if ended.is_some() || fate.iter().all(Option::is_some) {
                    break;
                }
            }
            let left = held(&sim);
            let end = match ended {
                Some((how, s)) => format!(", {how} at {s} s"),
                None => String::new(),
            };
            let title = if mission.name.is_empty() { entry.name.as_str() } else { mission.name.as_str() };
            println!("{} ({title}, {} campaign): {ours} of the player's units, {} held ({start_kinds})", entry.file, c.side, at_start.len());
            for (script, n) in &scripts {
                println!("    {n} x {script}");
            }
            let mut fates: std::collections::BTreeMap<String, usize> = Default::default();
            for f in &fate {
                *fates.entry(f.clone().unwrap_or_else(|| "held still".into())).or_default() += 1;
            }
            let fates: Vec<String> = fates.iter().map(|(f, n)| format!("{n} {f}")).collect();
            println!("    held at seconds {}{end}; {}", seen.join(", "), fates.join(", "));
            if left > 0 {
                println!("    still held: {} ({})", kinds(&sim), doing(&sim));
            }
        }
    }
    println!("{some} missions keep some of the player's units in hand at the start; {none} none ({difficulty})");
}

/// The placed units, in the order they were placed.
fn placed_units(sim: &Sim) -> Vec<UnitId> {
    let mut ids: Vec<UnitId> = sim.units().map(|u| u.id).collect();
    ids.sort();
    ids
}

fn aim(sim: &Sim, id: UnitId) -> Option<Target> {
    sim.unit(id).and_then(|u| u.weapons[0].target)
}

/// "AI Should Ignore Unit ... the AI will act as though the unit does not exist" and
/// "Priority Target Of AI will make free units looking for something to attack head for
/// that unit first" (TA's editor): a computer player's gun passes over the nearest of the
/// player's units, ignored, for the farthest, a priority target, then takes the next; the
/// player's own gun still shoots a computer player's unit marked to be ignored.
#[test]
fn computer_guns_ignore_and_put_first_what_the_mission_says() {
    let (mut sim, _) = made_up_mission(
        "DestroyAllUnits=1;",
        &[
            ("GUN", 2, 300, 300, ""),
            ("TARGET", 1, 350, 300, "AiIgnore=1;"),
            ("TARGET", 1, 420, 300, ""),
            ("TARGET", 1, 520, 300, "AiPriorityTarget=1;"),
            ("GUN", 1, 300, 900, ""),
            ("TARGET", 2, 350, 900, "AiIgnore=1;"),
        ],
    );
    let [gun, ignored, plain, priority, ours, theirs] = placed_units(&sim)[..] else { panic!("six units") };
    assert!(sim.ai_ignores(ignored) && sim.ai_ignores(theirs) && !sim.ai_ignores(plain));
    assert!(sim.is_priority_target(priority) && !sim.is_priority_target(plain));
    for _ in 0..20 {
        sim.step(&[]);
    }
    assert_eq!(aim(&sim, gun), Some(Target::Unit(priority)), "the priority target first, though the farthest");
    assert_eq!(aim(&sim, ours), Some(Target::Unit(theirs)), "the player's guns are no computer player's");
    // The priority target gone: the next nearest, never the one to ignore.
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![priority]) }]);
    for _ in 0..20 {
        sim.step(&[]);
    }
    assert_eq!(aim(&sim, gun), Some(Target::Unit(plain)));
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![plain]) }]);
    for _ in 0..40 {
        sim.step(&[]);
        assert_eq!(aim(&sim, gun), None, "only the ignored unit is left in reach");
    }
}

/// "If a unit designated a mission critical unit is destroyed the mission is lost" (TA's
/// editor): the player's. A computer player's critical unit has no part in the goals.
#[test]
fn losing_a_critical_unit_loses_the_mission() {
    let (mut sim, _) = made_up_mission(
        "DestroyAllUnits=1;",
        &[("TARGET", 1, 300, 300, "MissionCriticalUnit=1;"), ("TARGET", 1, 400, 300, ""), ("TARGET", 2, 800, 800, "MissionCriticalUnit=1;"), ("GUN", 2, 900, 900, "")],
    );
    let [ours, _, theirs, _] = placed_units(&sim)[..] else { panic!("four units") };
    assert!(sim.mission.as_ref().unwrap().defeat.contains(&Objective::UnitLost(ours)));
    let run = |sim: &mut Sim, kill: UnitId| {
        sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![kill]) }]);
        (0..60).find_map(|_| {
            sim.step(&[]);
            ended(&sim.take_events())
        })
    };
    assert_eq!(run(&mut sim, theirs), None, "the computer player's critical unit");
    assert_eq!(run(&mut sim, ours), Some(false), "the player's");
}

/// "All the victory conditions must be met for a victory to occur" (TA's editor): Brawler
/// Buildup's "destroy all enemy Brawlers while ensuring your metal production continues for
/// at least twenty minutes", here two seconds. (Scenarios keep any one goal winning.)
#[test]
fn every_victory_goal_must_be_met() {
    let units = [("TARGET", 1, 300, 300, ""), ("TARGET", 2, 600, 600, "")];
    let goals = "KillAllOfType=TARGET;VictoryTimerRunsOut=2;";
    let outcome = |sim: &mut Sim, ticks: u32, cmds: &[Command]| {
        sim.step(cmds);
        (0..ticks).find_map(|_| {
            sim.step(&[]);
            ended(&sim.take_events()).map(|v| (v, sim.tick))
        })
    };
    let (mut sim, _) = made_up_mission(goals, &units);
    let enemy = placed_units(&sim)[1];
    assert_eq!(outcome(&mut sim, 30, &[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![enemy]) }]), None, "the enemy destroyed: not yet two seconds");
    let won = outcome(&mut sim, 60, &[]).expect("decided");
    assert!(won.0 && (60..=75).contains(&won.1), "won at two seconds: {won:?}");
    // The time alone isn't enough.
    let (mut sim, _) = made_up_mission(goals, &units);
    assert_eq!(outcome(&mut sim, 30 * 5, &[]), None);
    // Any one goal (the scenarios' rule): the time alone wins.
    let (mut sim, _) = made_up_mission(goals, &units);
    sim.mission.as_mut().unwrap().all_victory = false;
    assert_eq!(outcome(&mut sim, 30 * 5, &[]).map(|w| w.0), Some(true));
}

/// `MoveUnitToRadius` naming a building: one finished there (a nanoframe is none); `ANYTYPE`:
/// a unit that went there (a building standing on the spot doesn't count).
#[test]
fn a_building_goal_takes_a_finished_building() {
    let decided = |sim: &mut Sim| {
        (0..30).find_map(|_| {
            sim.step(&[]);
            ended(&sim.take_events())
        })
    };
    let (mut sim, _) = made_up_mission("MoveUnitToRadius=GUN, 500, 500, 100;", &[("TARGET", 1, 100, 100, ""), ("TARGET", 2, 900, 900, "")]);
    let gun = sim.types.id("GUN").unwrap();
    let frame = sim.spawn_unit(gun, 0, FxVec3::from_ints(500, 0, 500), 0, false).unwrap();
    assert_eq!(decided(&mut sim), None, "a nanoframe");
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![frame]) }]);
    sim.spawn_unit(gun, 0, FxVec3::from_ints(520, 0, 480), 0, true).unwrap();
    assert_eq!(decided(&mut sim), Some(true), "the gun raised there");
    let (mut sim, _) = made_up_mission("MoveUnitToRadius=ANYTYPE, 500, 500, 100;", &[("GUN", 1, 500, 500, ""), ("TARGET", 2, 900, 900, "")]);
    assert_eq!(decided(&mut sim), None, "standing there from the start");
    let tank = sim.types.id("TANK").unwrap();
    sim.spawn_unit(tank, 0, FxVec3::from_ints(450, 0, 500), 0, true).unwrap();
    assert_eq!(decided(&mut sim), Some(true), "a tank there");
}

/// `maxunits`: every player's limit ("these options work just like the options in
/// multiplayer play"). Placed units count, and may go past it.
#[test]
fn the_unit_limit_holds_every_player() {
    let (sim, _) = made_up_mission("maxunits=2;DestroyAllUnits=1;", &[("TARGET", 1, 300, 300, ""), ("TARGET", 1, 400, 300, ""), ("TARGET", 1, 500, 300, ""), ("TARGET", 2, 800, 800, "")]);
    assert_eq!(sim.unit_limit, 2);
    let target = sim.types.id("TARGET").unwrap();
    assert!(sim.no_room_for(0, target) && !sim.no_room_for(1, target));
    let (sim, _) = made_up_mission("DestroyAllUnits=1;", &[("TARGET", 1, 300, 300, "")]);
    assert_eq!(sim.unit_limit, u32::MAX, "no limit given, none set");
}

/// "Initial Group works much like setting a unique name, except that it allows a group of
/// units to be referenced rather than just one" (TA's editor): `wa patrol` waits on every
/// unit of the group of that name (and the one called so); `g TYPE` guards the nearest of
/// the type, its own side's first; the player's digits are control groups.
#[test]
fn groups_and_types_name_units_in_scripts() {
    let (mut sim, setup) = made_up_mission(
        "DestroyAllUnits=1;",
        &[
            ("TANK", 1, 300, 300, "InitialGroup=1;"),
            ("TANK", 1, 340, 300, "InitialGroup=1;"),
            ("TARGET", 2, 700, 300, "Ident=patrol;InitialGroup=patrol;"),
            ("TARGET", 2, 800, 300, "InitialGroup=patrol;"),
            ("TANK", 2, 900, 900, "InitialMission=wa patrol, m 900 600;"),
            ("TARGET", 1, 950, 950, ""),
            ("TARGET", 2, 600, 900, ""),
            ("TANK", 2, 1000, 900, "InitialMission=g TARGET, m 100 100;"),
        ],
    );
    let ids = placed_units(&sim);
    assert_eq!(setup.control_groups, vec![(1, ids[0]), (1, ids[1])]);
    assert_eq!(setup.groups["PATROL"], vec![ids[2], ids[3]]);
    let (waiter, guard, their_target) = (ids[4], ids[7], ids[6]);
    for _ in 0..30 {
        sim.step(&[]);
    }
    assert!(matches!(sim.unit(waiter).unwrap().orders.front(), Some(Order::Wait(_))), "waiting on the patrol");
    // The guard: the computer player's TARGET, though the player's is nearer.
    assert_eq!(sim.unit(guard).unwrap().orders.front(), Some(&Order::Guard(their_target)));
    // The group's other unit falls: the wait is over.
    sim.step(&[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![ids[3]]) }]);
    for _ in 0..5 {
        sim.step(&[]);
    }
    assert_eq!(sim.unit(waiter).unwrap().orders.front(), Some(&Order::Move(FxVec3::from_ints(900, 0, 600))));
}

/// "Tell AI to Build this Unit with Priority means of all the units specified this
/// particular unit should be built first" (TA's editor): a computer player's plant turns
/// out the type its units are marked with.
#[test]
fn computer_players_build_the_priority_type_first() {
    for mark in ["TANK2", "TANK"] {
        let more = format!("BuildPriority={mark};");
        let (mut sim, _) = made_up_mission("DestroyAllUnits=1;", &[("PLANT", 2, 300, 300, ""), ("TANK", 2, 600, 300, &more), ("TARGET", 1, 900, 900, "")]);
        assert_eq!(sim.build_priority(1).collect::<Vec<_>>(), vec![sim.types.id(mark).unwrap()]);
        let plant = placed_units(&sim)[0];
        let mut ai = ta_ai::SkirmishAi::new(1, &sim, ta_ai::Difficulty::Normal);
        let mut first = None;
        for _ in 0..30 * 30 {
            let cmds = ai.think(&sim);
            first = first.or(cmds.iter().find_map(|c| match c {
                Command::Produce { factory, type_id, .. } if *factory == plant => Some(sim.types.get(*type_id).name.clone()),
                _ => None,
            }));
            sim.step(&cmds);
            if first.is_some() {
                break;
            }
        }
        assert_eq!(first.as_deref(), Some(mark), "marked {mark}");
    }
}

/// Killing the enemy Commander where the enemy has none (the Core Contingency's last mission
/// sets that goal against an Arm with only decoys): there is none to kill, so the goal is met
/// once the rest are; under the scenarios' any-goal rule it never wins on its own.
#[test]
fn no_enemy_commander_is_none_to_kill() {
    let units = [("TARGET", 1, 300, 300, ""), ("TARGET", 2, 600, 600, "")];
    let outcome = |sim: &mut Sim, ticks: u32, cmds: &[Command]| {
        sim.step(cmds);
        (0..ticks).find_map(|_| {
            sim.step(&[]);
            ended(&sim.take_events())
        })
    };
    let (mut sim, _) = made_up_mission("KillEnemyCommander=1;DestroyAllUnits=1;", &units);
    assert_eq!(outcome(&mut sim, 60, &[]), None, "the enemy still has a unit");
    let enemy = placed_units(&sim)[1];
    assert_eq!(outcome(&mut sim, 60, &[Command::Cheat { player: 0, cheat: Cheat::Destroy(vec![enemy]) }]), Some(true), "nothing of the enemy left");
    let (mut sim, _) = made_up_mission("KillEnemyCommander=1;", &units);
    sim.mission.as_mut().unwrap().all_victory = false;
    assert_eq!(outcome(&mut sim, 60, &[]), None, "any one goal: no Commander has fallen");
}

/// TA builds its long-range guns on hold fire (`NoAutoFire=1`) for a player to set going. Every
/// computer player of a mission has a `SkirmishAi`, which sets its own going: at once where no
/// script runs them, else once the script is over ("if a Unit is given no initial commands, or
/// runs out of commands, the AI will take over", TA's editor), a script's `o` (move order, then
/// fire order) holding or freeing them meanwhile (CC15's Berthas wait, unfiring, to be
/// captured). The player's own keep their file's fire orders (a Bertha's: hold fire) for the
/// player to change.
#[test]
fn a_computer_player_sets_its_mission_guns_going_once_their_scripts_end() {
    let (mut sim, _) = made_up_mission(
        "DestroyAllUnits=1;",
        &[
            ("BERTHA", 2, 300, 300, ""),
            ("BERTHA", 2, 500, 300, "InitialMission=w 2;"),
            ("BERTHA", 2, 700, 300, "InitialMission=o 0 0, w 2, o 0 1;"),
            ("BERTHA", 1, 300, 900, ""),
            ("TARGET", 1, 500, 900, ""),
        ],
    );
    let [free, waiting, ordered, ours, _] = placed_units(&sim)[..] else { panic!("five units") };
    let fire = |sim: &Sim, id: UnitId| sim.unit(id).unwrap().fire_state;
    let mut ai = ta_ai::SkirmishAi::new(1, &sim, ta_ai::Difficulty::Normal);
    let mut run = |sim: &mut Sim, ticks: u32| {
        for _ in 0..ticks {
            let cmds = ai.think(sim);
            sim.step(&cmds);
        }
    };
    run(&mut sim, 30);
    assert_eq!(fire(&sim, free), 2, "the computer player sets its unscripted gun going");
    assert_eq!(fire(&sim, waiting), 0, "a gun its script runs holds its fire");
    assert_eq!(fire(&sim, ordered), 0, "`o 0 0`: hold position, hold fire");
    run(&mut sim, 45);
    assert_eq!(fire(&sim, waiting), 2, "its script over, the computer player sets it going");
    assert_eq!(fire(&sim, ordered), 1, "`o 0 1`: hold position, return fire");
    run(&mut sim, 60);
    assert_eq!(fire(&sim, ordered), 1, "as its script left it: the computer player sets going only guns holding their fire");
    assert_eq!(fire(&sim, ours), 0, "the player's waits for the player");
}

/// TA sets its `NoAutoFire` guns to hold fire as they are built. The units a mission places for
/// the player were never built: they keep their file's fire orders (the Annihilator's file says
/// fire at will, the Big Bertha's hold fire). A computer player's placed gun waits for its
/// computer player to set it going, and one the player builds comes out on hold fire.
#[test]
fn the_players_placed_guns_keep_their_files_fire_orders() {
    let (mut sim, _) = made_up_mission(
        "DestroyAllUnits=1;",
        &[("ANNI", 1, 300, 900, ""), ("BERTHA", 1, 500, 900, ""), ("ANNI", 2, 300, 300, ""), ("NANO", 1, 800, 900, "")],
    );
    let [ours, bertha, theirs, nano] = placed_units(&sim)[..] else { panic!("four units") };
    let fire = |sim: &Sim, id: UnitId| sim.unit(id).unwrap().fire_state;
    assert_eq!(fire(&sim, ours), 2, "the player's placed Annihilator fires at will, as its file says");
    assert_eq!(fire(&sim, bertha), 0, "the player's placed Bertha holds its fire, as its file says");
    assert_eq!(fire(&sim, theirs), 0, "the computer player's waits for its computer player");
    let mut ai = ta_ai::SkirmishAi::new(1, &sim, ta_ai::Difficulty::Normal);
    for _ in 0..30 {
        let cmds = ai.think(&sim);
        sim.step(&cmds);
    }
    assert_eq!(fire(&sim, theirs), 2, "its computer player sets it going");
    let anni = sim.types.id("ANNI").unwrap();
    let site = FxVec3::from_ints(800, 0, 700);
    sim.step(&[Command::Order { player: 0, units: vec![nano], order: Order::Build { type_id: anni, pos: site }, queue: false }]);
    let built = (0..900)
        .find_map(|_| {
            sim.step(&[]);
            sim.units().find(|u| u.owner == 0 && u.type_id == anni && u.id != ours && u.is_complete()).map(|u| u.id)
        })
        .expect("the player's constructor finishes an Annihilator");
    assert_eq!(fire(&sim, built), 0, "one the player builds holds its fire");
    assert_eq!(fire(&sim, ours), 2, "the placed one still fires at will");
}

/// Since TA builds its `NoAutoFire` guns on hold fire, the Annihilators placed for the player in
/// Com Pattern Five ("established Annihilator energy cannons ... lure the enemy units into our
/// attack zone") and A Shortage of Water were silent until the player set them going; their
/// file says fire at will, and placed, never built, they keep it. The Big Berthas of Go With the
/// Floe and Fighting Under Fire, and Air Assault's Intimidator, hold their fire as their files
/// say.
#[test]
fn the_campaigns_placed_guns_keep_their_files_fire_orders() {
    if load("AC01.ota", "Easy").is_none() {
        eprintln!("TA install not found; skipping");
        return;
    }
    for (file, unit, fire) in [
        ("Com Pattern Five.ota", "ARMANNI", 2),
        ("A Shortage of Water.ota", "ARMANNI", 2),
        ("EXP1AC11.ota", "ARMBRTHA", 0),
        ("Fighting Under Fire.ota", "ARMBRTHA", 0),
        ("Air Assault.ota", "CORINT", 0),
    ] {
        for difficulty in ["Easy", "Medium", "Hard"] {
            let Loaded { mut sim, .. } = load(file, difficulty).unwrap_or_else(|| panic!("{file} {difficulty}"));
            let mut ais = computer_players(&sim);
            for _ in 0..30 {
                tick(&mut sim, &mut ais, &[]);
            }
            let guns: Vec<u8> = sim.units().filter(|u| u.owner == 0 && sim.unit_type(u).name.eq_ignore_ascii_case(unit)).map(|u| u.fire_state).collect();
            assert!(!guns.is_empty(), "{file} {difficulty}: the player's {unit}");
            assert!(guns.iter().all(|&f| f == fire), "{file} {difficulty}: the player's {unit} on {guns:?}, its file says {fire}");
        }
    }
}

/// A mission script's `o` gives the move order first, then the fire order, as TA's missions
/// write it: `o 1 2` (maneuver, fire at will: the units' own defaults) on the Avengers patrolling
/// the Bromid Maze; `o 0 1` (hold position, return fire) on Spider Technology's A.K.s; the
/// Motien Ramp's Intimidator returns fire, then opens fire on the player's Big Bertha. A placed
/// enemy Doomsday Machine no script runs is set firing by its computer player at once
/// (Breakthrough to Central Consciousness).
#[test]
fn mission_scripts_give_the_move_order_then_the_fire_order() {
    let state = |file: &str, unit: &str, script: &dyn Fn(&[mission::MissionCommand]) -> bool, ticks: u32| {
        let Some(Loaded { mut sim, mission, .. }) = load(file, "Medium") else { return None };
        let mut ais = computer_players(&sim);
        for _ in 0..ticks {
            tick(&mut sim, &mut ais, &[]);
        }
        // The first of the computer players' units of the type whose script matches: the one of
        // its type standing nearest where it was placed.
        let pu = mission.schema("Medium")?.units.iter().find(|pu| pu.player > 1 && pu.name.eq_ignore_ascii_case(unit) && script(&pu.script))?;
        let at = FxVec3::new(Fx::from_f32(pu.x), Fx::ZERO, Fx::from_f32(pu.z));
        let u = sim.units().filter(|u| u.owner as u32 == pu.player - 1 && sim.unit_type(u).name.eq_ignore_ascii_case(unit)).min_by_key(|u| (u.pos - at).xz().length_sq_raw())?;
        Some((u.move_state, u.fire_state))
    };
    use mission::MissionCommand::{Patrol, States, Wait};
    if load("AC10.ota", "Medium").is_none() {
        eprintln!("TA install not found; skipping");
        return;
    }
    // (`o 1 2, p 536 1708`)
    let avenger = state("AC10.ota", "CORVENG", &|s| matches!(s, [States { .. }, Patrol(..), ..]), 2).expect("AC10's Avengers");
    assert_eq!(avenger, (1, 2), "AC10's patrolling Avengers: maneuver, fire at will");
    // (`o 0 1, w 60, p 1848 987`)
    let ak = state("AC03.ota", "CORAK", &|s| matches!(s, [States { .. }, Wait(60), Patrol(1848.0, 987.0), ..]), 2).expect("AC03's A.K.s");
    assert_eq!(ak, (0, 1), "AC03's A.K.s: hold position, return fire");
    // (`o 0 1, w 3000, o 0 2, a ARMBRTHA`)
    let intimidator = state("AC19.ota", "CORINT", &|s| matches!(s, [States { .. }, Wait(3000), States { .. }, ..]), 2).expect("AC19's Intimidator");
    assert_eq!(intimidator.1, 1, "AC19's Intimidator returns fire before it opens up");
    let doomsday = state("AC24.ota", "CORDOOM", &|s| s.is_empty(), 30).expect("AC24's Doomsday Machine");
    assert_eq!(doomsday.1, 2, "AC24's Doomsday Machine is set firing by its computer player");
}

// ---- Missions with mods on ------------------------------------------------------------------

/// Writes `files` (path, text) under `dir`.
fn write_files(dir: &std::path::Path, files: &[(&str, String)]) {
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

/// A fresh folder of the temp dir for a test's made-up game and mods.
fn scratch_folder(name: &str) -> std::path::PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-mission-mods-{name}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::remove_dir_all(&dir).ok();
    dir
}

/// A made-up unit's file: `name`, with `keys`.
fn unit_file(name: &str, keys: &str) -> String {
    format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nSightDistance=300;\n{keys}\n}}\n")
}

/// A made-up mission's OTA: `goals`, and its units in a section called `section` (TA's `units`).
fn mission_ota(goals: &str, section: &str, units: &[(&str, u32, i32, i32)]) -> String {
    let placed: String = units.iter().enumerate().map(|(i, (name, player, x, z))| format!("[unit{i}]{{Unitname={name};XPos={x};ZPos={z};Player={player};}}")).collect();
    format!("[GlobalHeader]{{missionname=Made Up;{goals}[Schema 0]{{Type=Easy;[{section}]{{{placed}}}[specials]{{[special0]{{specialwhat=StartPos1;XPos=100;ZPos=100;}}}}}}}}")
}

/// A flat 1024 × 1024 map, the player and one computer player, on `types`.
fn flat_sim(types: Arc<UnitTypes>, data: Arc<GameData>) -> Sim {
    let cells = 64 * 64;
    let map = TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let players: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: i == 1 }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &players, 7);
    sim.set_team(1, 1);
    sim
}

/// A made-up game (`game`: its units and its mission, `Made Up.ota`), with the mod in `module`
/// (a folder with its mod.toml) mounted over it as the game mounts mods: the game's data, unit
/// types and mission.
fn made_up_game_with(game: &std::path::Path, module: &std::path::Path) -> (ta_vfs::Vfs, Arc<GameData>, Arc<UnitTypes>, Mission) {
    let info = ta_vfs::mods::read_mod(module).expect("its mod.toml reads").expect("a mod's folder");
    let mounted = ta_vfs::mods::mount(Some(game), None, &[&info], &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    assert_eq!(mounted.mods.unwrap(), [info.manifest.id.clone()]);
    let vfs = mounted.vfs;
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let mission = Mission::load(&vfs, "Made Up.ota").expect("the mission");
    (vfs, data, types, mission)
}

/// A mod's own copy of a mission, made for its own engine: TA: Escalation's engine read the folder
/// `unitse` for TA's `units`, and its copies of TA's missions have their units in `[unitsE]`.
/// Mounted over the game as the game mounts mods, its units are placed and it plays. Read only from
/// `[units]`, nothing was placed, and with TA: Escalation on, every campaign mission was lost at
/// its first look at its goals (`AllUnitsKilled`, half a second in).
#[test]
fn a_mods_own_copy_of_a_mission_places_its_units() {
    let root = scratch_folder("own-copy");
    let units = [("TANK", 1, 300, 300), ("TANK", 1, 340, 300), ("TARGET", 2, 800, 800)];
    write_files(&root.join("game"), &[
        ("units/tank.fbi", unit_file("TANK", "MaxVelocity=1;\nCanMove=1;")),
        ("units/target.fbi", unit_file("TARGET", "")),
        ("maps/Made Up.ota", mission_ota("DestroyAllUnits=1;AllUnitsKilled=1;", "units", &units)),
    ]);
    write_files(&root.join("mod"), &[
        ("mod.toml", "id = \"own-copy\"\nname = \"Own Copy\"\n\n[rename]\nunitse = \"units\"\n".into()),
        ("unitse/tank.fbi", unit_file("TANK", "MaxVelocity=2;\nCanMove=1;")),
        ("unitse/target.fbi", unit_file("TARGET", "")),
        ("maps/Made Up.ota", mission_ota("DestroyAllUnits=1;AllUnitsKilled=1;", "unitsE", &units)),
    ]);
    let (vfs, data, types, mission) = made_up_game_with(&root.join("game"), &root.join("mod"));
    assert!(vfs.origin("maps/Made Up.ota").is_some_and(|o| o.layer == "own-copy"), "the mod's copy of the mission");
    let schema = mission.schema("Medium").unwrap().clone();
    assert_eq!(schema.units.len(), 3, "its units, from [unitsE]");
    assert_eq!(ta_sim::mission::unplayable(&mission, &schema, &types), None);
    let mut sim = flat_sim(types, data);
    let setup = ta_sim::mission::setup_mission(&mut sim, &mission, &schema, None);
    assert!(setup.skipped.is_empty());
    assert_eq!((sim.players[0].unit_count, sim.players[1].unit_count), (2, 1), "the player's two tanks and the enemy's target");
    for t in 0..60 {
        sim.step(&[]);
        assert_eq!(ended(&sim.take_events()), None, "decided at tick {t}");
    }
    std::fs::remove_dir_all(&root).ok();
}

/// A mission's aircraft stand parked where they are placed, as TA's did, and one its script tells
/// to wait (TA's `w`) waits there, taking off on its orders once the wait is up. Placed on the
/// ground with a wait, each climbed away and hung over the spot for the length of it (The Defense
/// of Larab Harbor's Core raiders, along the south edge, for up to 28 minutes).
#[test]
fn a_missions_aircraft_wait_parked_and_take_off_after() {
    let root = scratch_folder("parked-wait");
    let plane = "CanFly=1;\nCanMove=1;\nMaxVelocity=5;\nAcceleration=1;\nBrakeRate=1;\nTurnRate=2048;\nCruiseAlt=80;\nFootprintX=1;\nFootprintZ=1;";
    let ota = "[GlobalHeader]{missionname=Made Up;DestroyAllUnits=1;[Schema 0]{Type=Easy;[units]{\
        [unit0]{Unitname=PLANE;XPos=400;ZPos=400;Player=2;InitialMission=w 10, m 800 400;}\
        [unit1]{Unitname=PLANE;XPos=400;ZPos=600;Player=2;InitialMission=m 800 600;}\
        [unit2]{Unitname=PLANE;XPos=400;ZPos=800;Player=2;}\
        [unit3]{Unitname=TANK;XPos=100;ZPos=100;Player=1;}}\
        [specials]{[special0]{specialwhat=StartPos1;XPos=100;ZPos=100;}}}}";
    write_files(&root.join("game"), &[
        ("units/plane.fbi", unit_file("PLANE", plane)),
        ("units/tank.fbi", unit_file("TANK", "MaxVelocity=1;\nCanMove=1;")),
        ("maps/Made Up.ota", ota.into()),
    ]);
    let mounted = ta_vfs::mods::mount(Some(&root.join("game")), None, &[], &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    let vfs = mounted.vfs;
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let mission = Mission::load(&vfs, "Made Up.ota").expect("the mission");
    let schema = mission.schemas[0].clone();
    let mut sim = flat_sim(types, data);
    let setup = ta_sim::mission::setup_mission(&mut sim, &mission, &schema, None);
    assert!(setup.skipped.is_empty());
    let planes: Vec<_> = sim.units().filter(|u| sim.unit_type(u).locomotion == ta_sim::Locomotion::Air).map(|u| (u.id, u.pos.z.to_int())).collect();
    let at = |z: i64| planes.iter().find(|p| p.1 == z).map(|p| p.0).expect("a plane placed there");
    let (waits, goes, idle) = (at(400), at(600), at(800));
    let ground = Fx::from_int(60);
    for id in [waits, goes, idle] {
        let u = sim.unit(id).unwrap();
        assert!(u.landed && u.pos.y == ground, "placed parked on the ground");
    }
    // Ten seconds of waiting: parked where it stood; the other on its way at once; the third,
    // with nothing to do, still parked.
    for tick in 0..280 {
        sim.step(&[]);
        let u = sim.unit(waits).unwrap();
        assert!(u.landed && u.pos.x == Fx::from_int(400) && u.pos.y == ground, "waiting, parked (tick {tick}: {:?}, landed {})", u.pos.to_f32(), u.landed);
        assert!(sim.unit(idle).unwrap().landed, "with nothing to do, parked (tick {tick})");
        if tick == 30 {
            let off = sim.unit(goes).unwrap();
            assert!(!off.landed && off.pos.y > ground, "with orders and no wait, it took off at once: {:?}", off.pos.to_f32());
        }
    }
    assert_eq!(sim.unit(goes).unwrap().pos.x, Fx::from_int(800), "and went where it was sent");
    // The wait up, it takes off on its move (and lands there: it has nothing more to do).
    let mut took_off = false;
    for _ in 0..200 {
        sim.step(&[]);
        took_off |= !sim.unit(waits).unwrap().landed;
    }
    let u = sim.unit(waits).unwrap();
    assert!(took_off && u.pos.x > Fx::from_int(500), "on its way once the wait was up: {:?}", u.pos.to_f32());
    std::fs::remove_dir_all(&root).ok();
}

/// What a mod's data lacks of a mission is said before it starts (`unplayable`), rather than
/// played into a mission decided at once: a total conversion's units in place of TA's (none of
/// those the mission gives the player), the Commander it is lost with, every way to win it; and
/// a map made for skirmishes listed as a mission (Total Mayhem's), which places no unit at all.
#[test]
fn what_a_mods_data_lacks_of_a_mission_is_said() {
    use ta_sim::mission::Unplayable;
    let root = scratch_folder("lacks");
    write_files(&root.join("game"), &[
        ("units/armcom.fbi", unit_file("ARMCOM", "Commander=1;\nMaxVelocity=1;\nCanMove=1;")),
        ("units/tank.fbi", unit_file("TANK", "MaxVelocity=1;\nCanMove=1;")),
        ("units/gate.fbi", unit_file("GATE", "")),
        (
            "maps/Made Up.ota",
            mission_ota("CaptureUnitType=GATE;CommanderKilled=1;AllUnitsKilled=1;", "units", &[("ARMCOM", 1, 300, 300), ("TANK", 1, 340, 300), ("GATE", 2, 800, 800)]),
        ),
    ]);
    // Total conversions: TA's units folder replaced by one of their own...
    write_files(&root.join("conversion"), &[
        ("mod.toml", "id = \"conversion\"\nname = \"Conversion\"\n\n[rename]\nunitsx = \"units\"\n".into()),
        ("unitsx/mech.fbi", unit_file("MECH", "Commander=1;\nMaxVelocity=1;\nCanMove=1;")),
    ]);
    let (_, _, types, mission) = made_up_game_with(&root.join("game"), &root.join("conversion"));
    let schema = mission.schema("Easy").unwrap();
    assert_eq!(ta_sim::mission::unplayable(&mission, schema, &types), Some(Unplayable::UnitsMissing(vec!["ARMCOM".into(), "TANK".into()])));
    // ...or keeping TA's units but the Commander, which its own replaces.
    write_files(&root.join("commander"), &[
        ("mod.toml", "id = \"commander\"\nname = \"Commander\"\n\n[rename]\nunitsx = \"units\"\n".into()),
        ("unitsx/tank.fbi", unit_file("TANK", "MaxVelocity=1;\nCanMove=1;")),
        ("unitsx/gate.fbi", unit_file("GATE", "")),
        ("unitsx/newcom.fbi", unit_file("NEWCOM", "Commander=1;\nMaxVelocity=1;\nCanMove=1;")),
    ]);
    let (_, _, types, mission) = made_up_game_with(&root.join("game"), &root.join("commander"));
    let schema = mission.schema("Easy").unwrap();
    assert_eq!(ta_sim::mission::unplayable(&mission, schema, &types), Some(Unplayable::CommanderMissing(vec!["ARMCOM".into()])));
    // The gate to capture gone: nothing wins it (the player's units all there).
    write_files(&root.join("gateless"), &[
        ("mod.toml", "id = \"gateless\"\nname = \"Gateless\"\n\n[rename]\nunitsx = \"units\"\n".into()),
        ("unitsx/armcom.fbi", unit_file("ARMCOM", "Commander=1;\nMaxVelocity=1;\nCanMove=1;")),
        ("unitsx/tank.fbi", unit_file("TANK", "MaxVelocity=1;\nCanMove=1;")),
    ]);
    let (_, _, types, mission) = made_up_game_with(&root.join("game"), &root.join("gateless"));
    let schema = mission.schema("Easy").unwrap();
    assert_eq!(ta_sim::mission::unplayable(&mission, schema, &types), Some(Unplayable::Unwinnable(vec!["GATE".into()])));
    // A skirmish map listed as a mission: no unit for the player, its goals all the same.
    write_files(&root.join("skirmish"), &[
        ("mod.toml", "id = \"skirmish\"\nname = \"Skirmish\"\n".into()),
        ("maps/Made Up.ota", "[GlobalHeader]{missionname=Made Up;DestroyAllUnits=1;AllUnitsKilled=1;[Schema 0]{Type=Network 1;[specials]{[special0]{specialwhat=StartPos1;XPos=100;ZPos=100;}}}}".into()),
    ]);
    let (_, data, types, mission) = made_up_game_with(&root.join("game"), &root.join("skirmish"));
    let schema = mission.schema("Easy").unwrap();
    assert_eq!(ta_sim::mission::unplayable(&mission, schema, &types), Some(Unplayable::NoUnits));
    // (Played regardless, it is decided at its first look at its goals: why it is said instead.)
    let mut sim = flat_sim(types, data);
    ta_sim::mission::setup_mission(&mut sim, &mission, schema, None);
    let decided = (0..30).find_map(|_| {
        sim.step(&[]);
        ended(&sim.take_events())
    });
    assert_eq!(decided, Some(false), "lost at once, with nothing to play");
    // The game as it is, without the mods: the mission plays.
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&root.join("game"), "base").unwrap();
    let data = GameData::load(&vfs);
    let types = UnitTypes::compile(&data, &|p| vfs.read_opt(p));
    let mission = Mission::load(&vfs, "Made Up.ota").unwrap();
    assert_eq!(ta_sim::mission::unplayable(&mission, mission.schema("Easy").unwrap(), &types), None);
    std::fs::remove_dir_all(&root).ok();
}

/// Every one of TA's campaign missions, at every difficulty, plays as far as `unplayable` can
/// tell (what the game asks before it offers one). With `TA_TEST_MOD`, the mod's missions that
/// can't be played are listed, with why, instead.
#[test]
fn every_campaign_mission_can_be_played() {
    let Some(vfs) = game_vfs() else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let data = GameData::load(&vfs);
    let types = UnitTypes::compile(&data, &|p| vfs.read_opt(p));
    let mut unplayable = Vec::new();
    let mut total = 0;
    for c in mission::campaigns(&vfs) {
        for entry in &c.missions {
            let Some(m) = Mission::load(&vfs, &entry.file) else { continue };
            for difficulty in ["Easy", "Medium", "Hard"] {
                let Some(schema) = m.schema(difficulty) else { continue };
                total += 1;
                if let Some(why) = ta_sim::mission::unplayable(&m, schema, &types) {
                    unplayable.push(format!("{} {} {difficulty}: {why:?}", c.title, entry.file));
                }
            }
        }
    }
    println!("{total} missions and difficulties; not playable: {}", unplayable.len());
    for line in &unplayable {
        println!("  {line}");
    }
    if std::env::var_os("TA_TEST_MOD").is_none() {
        assert!(unplayable.is_empty(), "TA's own missions all play: {unplayable:#?}");
    }
}

/// TA: Escalation's way of keeping a mission's units (`[unitsE]`), on TA's own first mission: put
/// in a mod as its copy of the mission and mounted over the install as the game mounts mods, it
/// places what TA's places, and is not decided at its first looks at its goals.
#[test]
fn a_hero_returns_with_its_units_under_a_mods_own_name_plays() {
    let Some(install) = ta_vfs::install::discover(None).ok() else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let Some(original) = load("AC01.ota", "Medium") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let mut base = ta_vfs::Vfs::new();
    base.mount_game_dir(&install.root, "base").unwrap();
    // (TA's files are bytes, its text Latin-1: kept byte for byte but for the section's name.)
    let text: String = base.read("maps/AC01.ota").unwrap().iter().map(|&b| b as char).collect();
    let renamed = text.replace("[units]", "[unitsE]").replace("[Units]", "[unitsE]").replace("[UNITS]", "[unitsE]");
    assert_ne!(renamed, text, "AC01's units section");
    let root = scratch_folder("ac01");
    write_files(&root, &[("mod.toml", "id = \"escalation-like\"\nname = \"Escalation-like\"\n".into())]);
    std::fs::create_dir_all(root.join("maps")).unwrap();
    std::fs::write(root.join("maps/AC01.ota"), renamed.chars().map(|c| c as u8).collect::<Vec<u8>>()).unwrap();
    let info = ta_vfs::mods::read_mod(&root).unwrap().unwrap();
    let mounted = ta_vfs::mods::mount(Some(&install.root), None, &[&info], &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    mounted.mods.unwrap();
    let vfs = mounted.vfs;
    assert!(vfs.origin("maps/AC01.ota").is_some_and(|o| o.layer == "escalation-like"));
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let Loaded { mut sim, mission, .. } = load_from(&vfs, data, types, "AC01.ota", "Medium").expect("the mod's AC01");
    assert_eq!(ta_sim::mission::unplayable(&mission, mission.schema("Medium").unwrap(), &sim.types), None);
    let count = |sim: &Sim, owner: u8| sim.units().filter(|u| u.owner == owner).count();
    assert_eq!((count(&sim, 0), count(&sim, 1)), (count(&original.sim, 0), count(&original.sim, 1)), "the units TA's places");
    assert!(count(&sim, 0) > 0);
    for t in 0..60 {
        sim.step(&[]);
        assert_eq!(ended(&sim.take_events()), None, "decided at tick {t}");
    }
    std::fs::remove_dir_all(&root).ok();
}

/// Vermin (Core, 2): of the four Peewees in the north-east corner sent south on patrol, the one
/// placed with a foot on the cliff behind them walks off it with the rest. It stood there for good,
/// turning to go and never taking a step.
#[test]
fn a_unit_placed_against_a_cliff_walks_off_it() {
    let Some(Loaded { mut sim, .. }) = load("CC02.ota", "Normal") else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let mut ais = computer_players(&sim);
    let corner: Vec<_> = sim.units().filter(|u| sim.unit_type(u).name == "ARMPW" && u.pos.x.to_int() > 2400 && u.pos.z.to_int() < 700).map(|u| (u.id, u.pos)).collect();
    assert_eq!(corner.len(), 4);
    for _ in 0..300 {
        tick(&mut sim, &mut ais, &[]);
    }
    for (id, from) in corner {
        let at = sim.unit(id).unwrap().pos;
        assert!(at.z - from.z > Fx::from_int(200), "{id:?} from {from:?} at {at:?}");
    }
}

/// Core's missions 9 and 10: every Triton placed on the sea bed for the enemy gets to where it is
/// sent. Half of them stood on slopes steeper than their class crosses on land (`MaxSlope=15`),
/// though not under water (`MaxWaterSlope=30`), and never moved.
#[test]
fn the_tritons_of_cores_missions_leave_the_sea_bed_they_stand_on() {
    for (file, place) in [("CC09.ota", (1700, 1300)), ("CC10.ota", (1500, 1300))] {
        let Some(Loaded { mut sim, .. }) = load(file, "Hard") else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let tritons: Vec<_> = sim.units().filter(|u| sim.unit_type(u).name == "ARMCROC").map(|u| (u.id, u.pos)).collect();
        assert_eq!(tritons.len(), 4, "{file}");
        let owner = sim.unit(tritons[0].0).unwrap().owner;
        sim.step(&[Command::Order { player: owner, units: tritons.iter().map(|t| t.0).collect(), order: Order::Move(FxVec3::from_ints(place.0, 0, place.1)), queue: false }]);
        for _ in 0..450 {
            sim.step(&[]);
        }
        for (id, from) in tritons {
            let at = sim.unit(id).unwrap().pos;
            assert!((at - from).length_xz() > Fx::from_int(100), "{file}: {id:?} from {from:?} at {at:?}");
        }
    }
}

/// Whether the player may ever raise a wreck (what the wrecks' tooltip goes by): not in TA's own
/// missions, which have no Necro; in the last of Core Contingency's, where Core builds one, and Arm
/// captures what does.
#[test]
fn few_missions_let_the_player_come_by_a_necro() {
    for (file, may) in [("AC02.ota", false), ("CC09.ota", false), ("EXP1CC07.ota", false), ("EXP1CC12.ota", true), ("EXP1AC10.ota", true)] {
        let Some(Loaded { sim, .. }) = load(file, "Medium") else {
            eprintln!("TA install not found; skipping");
            return;
        };
        assert_eq!(sim.may_come_by(0, |t| t.def.can_resurrect), may, "{file}");
    }
}
