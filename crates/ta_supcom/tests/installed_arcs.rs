//! Forged Alliance's turrets fire within their arcs alone: the mod made from the player's copy (or
//! `TA_TEST_MOD`, a made mod's folder), mounted over TA as the game mounts it. The Fatboy, on open
//! ground with a target set out on eight bearings round it (the ground far off, by order, and an
//! enemy near by, of its own accord), fires the guns that face each one and not those on its far
//! side, at least two of its four at every bearing, and nothing of its own is hurt. Units whose guns
//! are slaved to their body (the Riptide, the Megalith, the Ythotha), an enemy off their side, turn
//! to face it as near their front as `SlavedToBodyArcRange` says, and every slaved gun of theirs
//! fires once they have come round (where their shots leave their barrels, as they turn too, is
//! `installed_muzzles`'s to judge). And every unit
//! that moves and is given arcs has some weapon that bears every way round it (turning, where slaved
//! to its body), so an attack order never leaves one standing unable to fire.
//!
//! Ignored (it needs both games installed, and makes the mod first unless given one):
//! `cargo test --release -p ta_supcom --test installed_arcs -- --ignored --nocapture`
//! (`TA_SUPCOM_DIR=<folder>` another copy of Forged Alliance).

use std::path::PathBuf;
use std::sync::Arc;

use ta_data::unit::MAX_WEAPONS;
use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{Command, Fx, FxVec3, Locomotion, Order, PlayerSetup, Sim, SimEvent, Target, UnitId, UnitTypes};
use ta_supcom::factions::make;
use ta_supcom::files::Files;
use ta_supcom::install::{self, Install, Store};
use ta_supcom::unit;

fn the_game() -> Option<Install> {
    if let Some(dir) = std::env::var_os("TA_SUPCOM_DIR") {
        return Some(Install { root: PathBuf::from(dir), store: Store::Folder });
    }
    install::discover().into_iter().next()
}

/// A heading's degrees in the simulation's angle units (65,536 a turn).
fn units(degrees: i32) -> i32 {
    degrees * 65536 / 360
}

/// Open ground, 4096 px square.
fn flat(data: &Arc<GameData>, types: &Arc<UnitTypes>) -> Sim {
    let cells = 256;
    let map = TntMap { width: cells as u32, height: cells as u32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells * cells], features: vec![FEATURE_NONE; cells * cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
    let mut sim = Sim::new(types.clone(), data.clone(), &map, &MapInfo::default(), 0, &setups, 7);
    for p in &mut sim.players {
        p.endless = true;
    }
    // (The enemy stays put, whatever it is hit by.)
    sim.players[1].cheats.invulnerable = true;
    sim
}

fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    let y = sim.world.height_at(Fx::from_int(x), Fx::from_int(z));
    sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::new(Fx::from_int(x), y, Fx::from_int(z)), 0, true).unwrap()
}

/// What a unit did in [`played`]: the shots each slot fired, those fired on a tick it turned on, the
/// blasts of its side's within 150 px of it, whether it ever lost health, and its heading at the
/// end.
struct Played {
    fired: [u32; MAX_WEAPONS],
    turning: [u32; MAX_WEAPONS],
    near: u32,
    hurt: bool,
    heading: i32,
}

/// A unit of `name`, facing ahead (+z), with a target `reach` px off on a bearing of `degrees` (0
/// ahead, 90 towards +x): the ground, by order, or an enemy, of its own accord; ten seconds.
fn played(data: &Arc<GameData>, types: &Arc<UnitTypes>, name: &str, degrees: i32, reach: i64, ground: bool) -> Played {
    let mut sim = flat(data, types);
    let me = put(&mut sim, name, 0, 2048, 2048);
    let way = (degrees as f64).to_radians();
    let (x, z) = (2048 + (way.sin() * reach as f64).round() as i64, 2048 + (way.cos() * reach as f64).round() as i64);
    if ground {
        let y = sim.world.height_at(Fx::from_int(x), Fx::from_int(z));
        sim.step(&[Command::Order { player: 0, units: vec![me], order: Order::Attack(Target::Ground(FxVec3::new(Fx::from_int(x), y, Fx::from_int(z)))), queue: false }]);
    } else {
        put(&mut sim, "UEL0105", 1, x, z);
    }
    let t = types.get(types.id(name).unwrap());
    let full = sim.unit(me).unwrap().health;
    let mut p = Played { fired: [0; MAX_WEAPONS], turning: [0; MAX_WEAPONS], near: 0, hurt: false, heading: 0 };
    for _ in 0..30 * 10 {
        let before = sim.unit(me).map_or(0, |u| u.heading);
        sim.step(&[]);
        let Some(u) = sim.unit(me) else {
            p.hurt = true;
            break;
        };
        p.hurt |= u.health < full;
        let (at, turned) = (u.pos, u.heading != before);
        p.heading = u.heading;
        for e in sim.take_events() {
            match e {
                SimEvent::WeaponFired { unit, weapon, .. } if unit == me => {
                    if let Some(slot) = t.weapons.iter().position(|w| *w == Some(weapon)) {
                        p.fired[slot] += 1;
                        p.turning[slot] += turned as u32;
                    }
                }
                SimEvent::Explosion { pos, player: Some(0), .. } if pos.distance_xz(at) < Fx::from_int(150) => p.near += 1,
                _ => {}
            }
        }
    }
    p
}

#[test]
#[ignore]
fn turrets_fire_within_their_arcs() {
    let Ok(ta) = ta_vfs::install::discover(None) else {
        eprintln!("no copy of TA found: nothing to play");
        return;
    };
    // The mod: `TA_TEST_MOD`'s, or every unit made now into a folder of its own.
    let (dir, made) = match std::env::var_os("TA_TEST_MOD") {
        Some(dir) => (PathBuf::from(dir), false),
        None => {
            let Some(game) = the_game() else {
                eprintln!("no copy of Forged Alliance found: nothing to play");
                return;
            };
            let files = Files::own(&game).unwrap();
            let all: Vec<unit::UnitBlueprint> = unit::catalogue(&files).unwrap().into_iter().filter(|u| u.playable()).collect();
            let dir = std::env::temp_dir().join(format!("ta_reborn_arcs_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            make::make(&files, &all, None, None, "test", &mut |path, bytes| {
                let to = dir.join(path);
                let io = |source: std::io::Error| ta_supcom::Error::Io { path: to.clone(), source };
                std::fs::create_dir_all(to.parent().unwrap()).map_err(io)?;
                std::fs::write(&to, bytes).map_err(io)?;
                Ok(())
            }, &mut |_, _| true)
            .expect("the mod is made");
            (dir, true)
        }
    };
    let module = ta_vfs::mods::read_mod(&dir).expect("a mod's folder").expect("a mod's folder");
    let mounted = ta_vfs::mods::mount(Some(&ta.root), None, &[&module], &|m| m.manifest.id.clone());
    mounted.mods.expect("the mod mounts");
    let vfs = mounted.vfs;
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));

    // Every unit that moves and is given arcs bears every way round it, with the weapons an attack
    // order on a unit on the ground fires (a slaved one's unit turning to bring it round).
    let sim = flat(&data, &types);
    let mut gaps = Vec::new();
    let mut with_arcs = 0;
    for t in types.types.iter().filter(|t| matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval) && t.weapon_arcs.iter().any(Option::is_some)) {
        with_arcs += 1;
        // (Its guns for the ground: none on a carrier armed against aircraft alone.)
        let ground: Vec<usize> = (0..MAX_WEAPONS)
            .filter(|&s| {
                t.weapons[s].is_some_and(|w| {
                    let w = sim.weapon_types.get(w);
                    w.hits_ground && !w.def.interceptor && !w.torpedo
                })
            })
            .collect();
        let bearing = |b: i32| ground.iter().any(|&s| t.weapon_arcs[s].is_none_or(|a| a.slaved || a.holds(b)));
        let missing: Vec<i32> = if ground.is_empty() { Vec::new() } else { (0..72).map(|k| k * 5).filter(|&d| !bearing(units(d))).collect() };
        if !missing.is_empty() {
            gaps.push(format!("{} ({}): nothing bears at {missing:?} degrees", t.name, t.def.name));
        }
    }
    println!("{with_arcs} units given arcs");
    assert!(with_arcs >= 20, "the converter gives arcs: {with_arcs} units");
    assert!(gaps.is_empty(), "{gaps:#?}");

    // The Fatboy's four guns: each fires where its arc faces, not across its hull (bearings within
    // 15 degrees of an arc's edge left out: the guns stand apart, each seeing its target from where
    // it is).
    let t = types.get(types.id("UEL0401").expect("the Fatboy is made"));
    let guns: Vec<usize> = (0..MAX_WEAPONS).filter(|&s| t.weapons[s].is_some_and(|w| sim.weapon_types.get(w).name.contains("TURRET0"))).collect();
    assert_eq!(guns.len(), 4, "its four guns");
    let range = guns.iter().map(|&s| sim.weapon_types.get(t.weapons[s].unwrap()).range.to_int()).min().unwrap();
    let mut wrong = Vec::new();
    for (ground, reach) in [(true, range / 2), (false, 600)] {
        for degrees in (0..360).step_by(45) {
            let Played { fired, near, hurt, .. } = played(&data, &types, "UEL0401", degrees, reach, ground);
            let line: Vec<String> = guns.iter().map(|&s| format!("{}={}", sim.weapon_types.get(t.weapons[s].unwrap()).name, fired[s])).collect();
            println!("{} at {degrees:>3} degrees, {reach} px: {}; blasts by it {near}{}", if ground { "the ground" } else { "an enemy" }, line.join(" "), if hurt { ", HURT" } else { "" });
            for &s in &guns {
                let arc = t.weapon_arcs[s].expect("each gun has an arc");
                let off = (units(degrees) - arc.centre) as i16 as i32;
                let margin = arc.spread - off.abs();
                if margin > units(15) && fired[s] == 0 || margin < -units(15) && fired[s] > 0 {
                    wrong.push(format!("{} at {degrees} degrees ({}): fired {}", sim.weapon_types.get(t.weapons[s].unwrap()).name, if ground { "ground" } else { "enemy" }, fired[s]));
                }
            }
            if guns.iter().filter(|&&s| fired[s] > 0).count() < 2 {
                wrong.push(format!("fewer than two guns fired at {degrees} degrees: {line:?}"));
            }
            if near > 0 || hurt {
                wrong.push(format!("at {degrees} degrees its own shots burst by it ({near}) or hurt it ({hurt})"));
            }
        }
    }

    // Those slaved to their body, an enemy off their side (90 degrees) at half their slaved guns'
    // reach: each faces it, and every slaved gun for the ground fires.
    for name in ["UEL0203", "XRL0403", "XSL0401"] {
        let t = types.get(types.id(name).expect("made"));
        let slaved: Vec<usize> = (0..MAX_WEAPONS)
            .filter(|&s| {
                t.weapon_arcs[s].is_some_and(|a| a.slaved)
                    && t.weapons[s].is_some_and(|w| {
                        let w = sim.weapon_types.get(w);
                        w.hits_ground && !w.torpedo
                    })
            })
            .collect();
        let within = slaved.iter().filter_map(|&s| t.weapon_arcs[s].and_then(|a| a.turn_within)).max().expect("FA gives how near its front it turns");
        let reach = slaved.iter().map(|&s| sim.weapon_types.get(t.weapons[s].unwrap()).range.to_int()).min().unwrap() / 2;
        let p = played(&data, &types, name, 90, reach, false);
        let off = (units(90) - p.heading as i16 as i32).abs();
        let line: Vec<String> = (0..MAX_WEAPONS).filter(|&s| p.fired[s] > 0 || slaved.contains(&s)).map(|s| format!("{}={} ({} turning)", sim.weapon_types.get(t.weapons[s].unwrap()).name, p.fired[s], p.turning[s])).collect();
        println!("{name} ({}), an enemy off its side at {reach} px: turned to {} degrees of it; {}", t.def.name, off * 360 / 65536, line.join(" "));
        // (Its front within the range, as seen from its guns, some way out from its middle.)
        if off > within + units(4) {
            wrong.push(format!("{name} turned to {} degrees of its enemy, not within {}", off * 360 / 65536, within * 360 / 65536));
        }
        for &s in &slaved {
            if p.fired[s] == 0 {
                wrong.push(format!("{name}'s {} never fired", sim.weapon_types.get(t.weapons[s].unwrap()).name));
            }
        }
        if p.near > 0 || p.hurt {
            wrong.push(format!("{name}: {} blasts by it, hurt {}", p.near, p.hurt));
        }
    }
    if made {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
