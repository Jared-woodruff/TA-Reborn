//! A gunship sent at the enemy Commander as it comes (report only; skipped without a TA install;
//! run with `cargo test --release -p ta_ai --test gunship_raid -- --ignored --nocapture`).
//!
//! Conquest's airfields send a gunship (the Arm's Brawler, the Core's Rapier) to each battle. One
//! that took off with the Commander and flew straight at the enemy's killed it before anything
//! could answer: the battle won in its first minutes (issue #213). This plays a computer player
//! against a Commander that stands idle, a gunship of ours coming in `TA_RAID_AT` seconds into the
//! battle (default 0,180,300,420) and flown straight at the enemy's start, set on its Commander as
//! soon as it is in sight (an order on a unit out of sight is refused, as for a player), and says
//! how often the Commander fell within `TA_RAID_SECONDS` (150) of it coming, and how often the
//! gunship lived. `TA_RAID_WARN=<seconds>` tells the computer player of the gunship that long
//! before it comes, as a Conquest battle's enemies are told (`SkirmishAi::expect_aircraft`;
//! `conquest::AIRCRAFT_WARNING`, 120); `TA_RAID_TRACE=1` follows each raid every five seconds.
//! `TA_RAID_MAPS` (Sherwood, Painted Desert, Gasplant Plain, Rock Alley), `TA_RAID_LEVELS` (normal,
//! hard), `TA_RAID_SIDE=CORE` the Core's Rapier against the Arm.

mod common;

use ta_ai::{Difficulty, SkirmishAi};
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Seen, Sim, SimEvent, Target};

/// One raid: whether the Commander fell (and how long after the gunship came), whether the
/// gunship lived.
struct Raid {
    killed: Option<u64>,
    survived: bool,
}

fn raid(map_name: &str, level: Difficulty, side: &str, at: u64, seconds: u64, spots: (usize, usize)) -> Option<Raid> {
    let d = common::data()?;
    let m = common::map(map_name)?;
    let starts = &m.info.schemas[0].start_positions;
    let spot = |k: usize| FxVec3::new(Fx::from_f32(starts[k].1), Fx::ZERO, Fx::from_f32(starts[k].2));
    let foe_side = if side.eq_ignore_ascii_case("ARM") { "CORE" } else { "ARM" };
    let sides = [side, foe_side];
    let at_spot = [spot(spots.0), spot(spots.1)];
    let players: Vec<PlayerSetup> = (0..2)
        .map(|i| PlayerSetup { side: sides[i].into(), color: i as u8, start: at_spot[i], metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: i == 1 })
        .collect();
    let mut sim = Sim::new(d.types.clone(), d.data.clone(), &m.map, &m.info, 0, &players, 7);
    for (i, s) in sides.iter().enumerate() {
        let name = if s.eq_ignore_ascii_case("ARM") { "ARMCOM" } else { "CORCOM" };
        sim.spawn_unit(d.types.id(name)?, i as u8, players[i].start, 0, true);
    }
    sim.reveal_map_for(0);
    let mut ai = SkirmishAi::new(1, &sim, level);
    // (`TA_RAID_WARN=<seconds>`: the computer player told of the gunship that long before it comes.)
    if let Some(warn) = std::env::var("TA_RAID_WARN").ok().and_then(|v| v.parse::<u64>().ok()) {
        ai.expect_aircraft(30 * at.saturating_sub(warn));
    }
    let gunship = d.types.id(if side.eq_ignore_ascii_case("ARM") { "ARMBRAWL" } else { "CORAPE" })?;
    let enemy = sim.units().find(|u| u.owner == 1 && sim.unit_type(u).def.is_commander)?.id;
    let mut ours = None;
    let mut killed = None;
    for tick in 0..30 * (at + seconds) {
        let mut commands = ai.think(&sim);
        if tick == 30 * at {
            let id = sim.spawn_unit(gunship, 0, at_spot[0] + FxVec3::from_ints(64, 0, 0), 0, true)?;
            sim.put_in_flight(id, None);
            commands.push(Command::Order { player: 0, units: vec![id], order: Order::Move(at_spot[1]), queue: false });
            ours = Some(id);
        } else if let Some(id) = ours.filter(|_| tick % 15 == 0)
            && let Some(u) = sim.unit(id).filter(|u| !u.dead)
            && !matches!(u.orders.front(), Some(Order::Attack(Target::Unit(e))) if *e == enemy)
        {
            // (Set on the Commander once it is seen; else on to where it started.)
            let seen = sim.unit(enemy).is_some_and(|c| sim.seen_by(c, 0) == Seen::Visible);
            let order = if seen { Some(Order::Attack(Target::Unit(enemy))) } else { u.orders.is_empty().then_some(Order::Move(at_spot[1])) };
            if let Some(order) = order {
                commands.push(Command::Order { player: 0, units: vec![id], order, queue: false });
            }
        }
        sim.step(&commands);
        if std::env::var("TA_RAID_TRACE").is_ok() && tick >= 30 * at && tick % 150 == 0 {
            let foe = sim.unit(enemy).map(|u| (u.pos, u.health));
            let ship = ours.and_then(|id| sim.unit(id)).map(|u| (u.pos, u.orders.len(), u.dead));
            println!("{map_name} {spots:?} t={} gunship {ship:?} enemy {foe:?}", tick / 30);
        }
        for e in sim.take_events() {
            if let SimEvent::UnitDestroyed { id, removed: false, .. } = e
                && id == enemy
                && killed.is_none()
            {
                killed = Some((tick / 30).saturating_sub(at));
            }
        }
        if killed.is_some() {
            break;
        }
    }
    let survived = ours.and_then(|id| sim.unit(id)).is_some_and(|u| !u.dead);
    Some(Raid { killed, survived })
}

#[test]
#[ignore]
fn gunship_raid_report() {
    if common::data().is_none() {
        return;
    }
    let list = |var: &str, default: &str| std::env::var(var).unwrap_or_else(|_| default.into()).split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
    let maps = list("TA_RAID_MAPS", "Sherwood,Painted Desert,Gasplant Plain,Rock Alley");
    let times: Vec<u64> = list("TA_RAID_AT", "0,180,300,420").iter().filter_map(|s| s.parse().ok()).collect();
    let levels: Vec<Difficulty> = list("TA_RAID_LEVELS", "normal,hard")
        .iter()
        .map(|s| match s.to_ascii_lowercase().as_str() {
            "easy" => Difficulty::Easy,
            "hard" => Difficulty::Hard,
            _ => Difficulty::Normal,
        })
        .collect();
    let side = std::env::var("TA_RAID_SIDE").unwrap_or_else(|_| "ARM".into());
    let seconds: u64 = std::env::var("TA_RAID_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    // Every raid on its own thread: each is a battle of its own.
    let mut jobs = Vec::new();
    for map in &maps {
        for &level in &levels {
            for &at in &times {
                for spots in [(0, 1), (1, 0)] {
                    jobs.push((map.clone(), level, at, spots));
                }
            }
        }
    }
    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = jobs
            .iter()
            .map(|(map, level, at, spots)| {
                let side = side.clone();
                s.spawn(move || raid(map, *level, &side, *at, seconds, *spots))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let warned = std::env::var("TA_RAID_WARN").map_or(String::new(), |w| format!(", the enemy told {w} s before"));
    println!("{side}'s gunship sent at the enemy Commander as it comes, {seconds} s to kill it{warned}:");
    for &level in &levels {
        for &at in &times {
            let (mut n, mut kills, mut back, mut quick) = (0, 0, 0, Vec::new());
            for ((_, l, a, _), r) in jobs.iter().zip(&results) {
                if *l != level || *a != at {
                    continue;
                }
                let Some(r) = r else { continue };
                n += 1;
                kills += r.killed.is_some() as u32;
                back += r.survived as u32;
                quick.extend(r.killed);
            }
            quick.sort_unstable();
            println!("  {level:?}, coming at {}:{:02}: the Commander fell in {kills} of {n} (after {quick:?} s), the gunship lived in {back}", at / 60, at % 60);
        }
    }
    for ((map, level, at, spots), r) in jobs.iter().zip(&results) {
        if let Some(r) = r {
            println!("    {map} {spots:?} {level:?} at {at} s: {}, gunship {}", r.killed.map_or("stood".to_string(), |s| format!("fell after {s} s")), if r.survived { "lived" } else { "lost" });
        }
    }
}
