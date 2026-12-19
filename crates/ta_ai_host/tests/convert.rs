//! The battle goes through the contract (`sdk/wit`) and back unchanged: the catalogue, a turn (with
//! its own units' kills and its units hit, told beside it since 1.1), the features told turn by
//! turn, every kind of command. (The kit compiles the same conversions over
//! its own bindings: a module reads what the game's own computer players read.)

mod common;

use ta_ai::native::Window;
use ta_ai::{Difficulty, Persona, SkirmishAi};
use ta_ai_api::{self as api, Fx, FxVec3, UnitId};
use ta_ai_host::convert::{to_api, to_wit};
use ta_sim::Sim;

/// The game's own computer players for every player of `sim`.
fn players(sim: &Sim) -> Vec<SkirmishAi> {
    (0..sim.players.len() as u8).map(|p| SkirmishAi::with_persona(p, sim, Difficulty::Hard, Persona::Balanced)).collect()
}

/// Plays `ticks` of `sim` with computer players `ais`.
fn play(sim: &mut Sim, ais: &mut [SkirmishAi], ticks: u64) {
    for _ in 0..ticks {
        let commands: Vec<ta_sim::Command> = ais.iter_mut().flat_map(|ai| ai.think(sim)).collect();
        sim.step(&commands);
    }
}

/// The catalogue there and back, compared piece by piece (to name what changed).
fn catalogue_round_trip(window: &Window) {
    let c = window.catalogue();
    let back = to_api::catalogue(to_wit::catalogue(c));
    assert_eq!(back.types.types.len(), c.types.types.len());
    for (a, b) in c.types.types.iter().zip(&back.types.types) {
        assert!(a == b, "unit type {} changed going through the contract", a.name);
    }
    for (i, (a, b)) in c.weapon_types.types.iter().zip(&back.weapon_types.types).enumerate() {
        assert!(a == b, "weapon type {i} ({}) changed going through the contract", a.def.name);
    }
    for (a, b) in c.data.features.iter().zip(&back.data.features) {
        assert!(a == b, "feature definition {} changed going through the contract", a.name);
    }
    assert!(back == **c, "the catalogue changed going through the contract");
}

/// A turn there and back, the features told from none, with the veterans and the hits the kit asks
/// for beside it (as the host's `battle.veterans` and `battle.hits` answer): what the module keeps
/// is the battle.
fn turn_round_trip(window: &Window, sim: &Sim) -> to_api::Kept {
    let s = window.snapshot();
    let all = sim.features.iter().enumerate().map(|(i, f)| (i as u32, to_wit::feature(f))).collect();
    let mut kept = to_api::Kept::default();
    to_api::take_turn(to_wit::turn(s, &sim.start_spots, sim.priority_targets(), sim.features.len(), all), &mut kept);
    to_api::take_veterans(s.units.iter().flatten().filter_map(to_wit::veteran).collect(), &mut kept);
    kept.snapshot.hits = s.hits.iter().map(|h| to_api::hit(to_wit::hit(h))).collect();
    assert_eq!(kept.snapshot.units.len(), s.units.len());
    for (a, b) in s.units.iter().zip(&kept.snapshot.units) {
        assert!(a == b, "unit {:?} changed going through the contract", a.as_ref().map(|u| u.id));
    }
    for (a, b) in s.players.iter().zip(&kept.snapshot.players) {
        assert!(a == b, "a player changed going through the contract");
    }
    assert!(kept.snapshot == *s, "the snapshot changed going through the contract");
    assert!(kept.features == sim.features, "the features changed going through the contract");
    assert_eq!(kept.start_spots, sim.start_spots);
    assert_eq!(kept.priority_targets, sim.priority_targets());
    kept
}

#[test]
fn a_made_up_battle_goes_through_the_contract_unchanged() {
    let mut sim = common::synthetic(2, 7);
    let mut window = Window::default();
    window.take(&sim, None);
    catalogue_round_trip(&window);
    turn_round_trip(&window, &sim);
    // Four minutes on: units building, fighting, wrecks; as the battle is and as each side sees it.
    let mut ais = players(&sim);
    play(&mut sim, &mut ais, 4 * 60 * 30);
    let mut told = (0, 0);
    for eyes in [None, Some(0), Some(1)] {
        window.take(&sim, eyes);
        let kept = turn_round_trip(&window, &sim);
        told.0 += kept.snapshot.units.iter().flatten().filter(|u| u.kills > 0 || u.xp > Fx::ZERO).count();
        told.1 += kept.snapshot.hits.len();
    }
    let built = sim.units().count();
    println!("four minutes in: {built} units, {} features; {} veterans and {} hits told", sim.features.len(), told.0, told.1);
    assert!(built > 10, "the made-up battle went on: {built} units");
    assert!(told.0 > 0 && told.1 > 0, "kills and hits went through the contract: {told:?}");
}

/// The features told as a module is told them, turn by turn (those changed, and new ones),
/// make the battle's.
#[test]
fn features_told_by_their_changes_make_the_battles() {
    let mut sim = common::synthetic(2, 11);
    let mut window = Window::default();
    let mut sent: Vec<api::Feature> = Vec::new();
    let mut kept = to_api::Kept::default();
    let mut changes = 0;
    let mut ais = players(&sim);
    for turn in 0..60 {
        window.take(&sim, Some(0));
        let mut changed = Vec::new();
        for (i, f) in sim.features.iter().enumerate() {
            if sent.get(i) != Some(f) {
                changed.push((i as u32, to_wit::feature(f)));
            }
        }
        if turn > 0 {
            changes += changed.len();
        }
        sent = sim.features.clone();
        to_api::take_turn(to_wit::turn(window.snapshot(), &sim.start_spots, sim.priority_targets(), sim.features.len(), changed), &mut kept);
        assert!(kept.features == sim.features, "turn {turn}: the features kept are not the battle's");
        play(&mut sim, &mut ais, 300);
    }
    println!("ten minutes: {changes} features told changed, {} in all", sim.features.len());
    assert!(changes > 0, "the battle's features changed in ten minutes");
}

/// Every command, every order, through the contract and back.
#[test]
fn every_command_goes_through_the_contract_unchanged() {
    let u = |slot, generation| UnitId { slot, generation };
    let at = FxVec3::new(Fx(123_456), Fx(-7), Fx(9_876_543));
    let orders = [
        api::Order::Move(at),
        api::Order::Attack(api::Target::Unit(u(3, 1))),
        api::Order::Attack(api::Target::Ground(at)),
        api::Order::Attack(api::Target::Projectile(77)),
        api::Order::Fight(at),
        api::Order::Reclaim(17),
        api::Order::Resurrect(4),
        api::Order::ReclaimUnit(u(9, 2)),
        api::Order::ManualFire(api::Target::Ground(at)),
        api::Order::Build { type_id: 5, pos: at },
        api::Order::Repair(u(1, 7)),
        api::Order::Patrol(at),
        api::Order::Guard(u(2, 3)),
        api::Order::Capture(u(8, 8)),
        api::Order::Wait(450),
        api::Order::WaitAttacked(None),
        api::Order::WaitAttacked(Some(u(6, 1))),
        api::Order::AttackType(3),
        api::Order::SetStates { fire: 2, movement: 1 },
        api::Order::Load(u(4, 4)),
        api::Order::Unload(at),
        api::Order::Stop,
        api::Order::Upgrade(6),
        api::Order::Enhance { index: 2, remove: true },
        api::Order::RemoteView(at),
        api::Order::Teleport(at),
    ];
    let mut commands: Vec<api::Command> = orders.iter().map(|o| api::Command::Order { player: 1, units: vec![u(1, 1), u(2, 5)], order: o.clone(), queue: true }).collect();
    commands.extend([
        api::Command::Produce { player: 2, factory: u(7, 3), type_id: 4, count: -5 },
        api::Command::SetRally { player: 0, factory: u(7, 3), pos: at },
        api::Command::SetActive { player: 3, units: vec![u(1, 1)], on: false },
        api::Command::SetStates { player: 1, units: vec![u(5, 2)], fire: Some(0), movement: None },
        api::Command::SetStates { player: 1, units: vec![u(5, 2)], fire: None, movement: Some(2) },
        api::Command::SelfDestruct { player: 1, units: vec![u(5, 2), u(6, 6)] },
        api::Command::Share { player: 0, to: 2, metal: Fx(500 << 16), energy: Fx(-1) },
        api::Command::SetToggle { player: 1, units: vec![u(3, 3)], on: true },
    ]);
    for kind in [api::SignalKind::Look, api::SignalKind::Attack, api::SignalKind::Defend, api::SignalKind::OnMyWay, api::SignalKind::NeedMetal, api::SignalKind::NeedEnergy] {
        commands.push(api::Command::Signal { player: 1, kind, at });
    }
    for c in &commands {
        assert_eq!(&to_api::command(to_wit::command(c)), c);
    }
}

/// Every shape of mark, through the contract and back.
#[test]
fn every_mark_goes_through_the_contract_unchanged() {
    let at = FxVec3::new(Fx(-5 << 16), Fx(7), Fx(1 << 30));
    let to = FxVec3::from_ints(300, 0, -40);
    let marks = [
        api::Mark::point(at, api::mark::colours::RED),
        api::Mark::line(at, to, 0x12_34_56),
        api::Mark::circle(to, Fx::from_int(120), 0),
        api::Mark::label(at, "wave 3: ÉCLAIR", 0xFF_FF_FF),
    ];
    for m in &marks {
        assert_eq!(&to_api::mark(to_wit::mark(m)), m);
    }
}

/// Every answer and every kind of line, through the contract and back.
#[test]
fn every_answer_and_line_goes_through_the_contract_unchanged() {
    use api::{Answer, Audience, Blank, Line};
    let answers = [
        Answer::Defending { to: 1 },
        Answer::CannotDefend { to: 2 },
        Answer::CannotReach { to: 3 },
        Answer::WillAttack { to: 4 },
        Answer::Attacking { to: 5 },
        Answer::Sent { to: 6, metal: 250, energy: -1 },
        Answer::NothingToSpare { to: 9 },
    ];
    for a in &answers {
        let (to, answer) = to_wit::answer(a);
        assert_eq!(&to_api::answer(to, answer), a);
    }
    for to in [Audience::Ally(3), Audience::Allies, Audience::Everyone] {
        let line = Line { to, key: "wave-2_b".into(), blanks: vec![("n".into(), Blank::Number(i64::MIN)), ("t".into(), Blank::UnitType(77)), ("p".into(), Blank::Player(7))] };
        let blanks = line.blanks.iter().map(|(name, b)| (name.clone(), to_wit::blank(b))).collect();
        assert_eq!(to_api::line(to_wit::audience(&line.to), line.key.clone(), blanks), line);
    }
}

/// The installed game's units, weapons and features, and a battle of them, through the contract
/// and back (skipped without an install).
#[test]
fn the_installed_games_battle_goes_through_the_contract_unchanged() {
    let Some(vfs) = common::installed() else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let setup = ta_ai::soak::Setup { map: "Coast To Coast".into(), minutes: 5, ..Default::default() };
    let mut battle = ta_ai::soak::Battle::new(&vfs, setup, &mut |_| {}).unwrap_or_else(|e| panic!("{e}"));
    let mut window = Window::default();
    window.take(battle.sim(), None);
    catalogue_round_trip(&window);
    while battle.tick(&mut |_| {}) {}
    println!("installed: tick {}, {} units, {} features", battle.sim().tick, battle.sim().units().count(), battle.sim().features.len());
    for eyes in [None, Some(0)] {
        window.take(battle.sim(), eyes);
        turn_round_trip(&window, battle.sim());
    }
}
