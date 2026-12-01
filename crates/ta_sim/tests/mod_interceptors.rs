//! A mod's anti-missile defences against its nukes, and what else takes them on (a report and a
//! check; ignored: it needs a mod): `TA_TEST_MOD=<absolute mod folder> cargo test --release -p
//! ta_sim --test mod_interceptors -- --ignored --nocapture` (TA: Escalation's names by default:
//! `TA_NUKE=CORTRON` the launcher, `TA_ANTI=ARMAMD` the anti-missile defence, `TA_RING=ARMMERL` a unit
//! carrying a range ring, `TA_FAR_RING=ARMSILO` one far off).
//!
//! A launcher fires one missile at a building of the enemy's, past a unit carrying a weapon that
//! only draws a range circle (TA: Escalation's `RANGE_*`: `interceptor=1` and a `coverage`, no
//! stockpile, a plasma ball of 5 damage), with the enemy's anti-missile defence beside the building,
//! or not; and once with a silo of the enemy's far off (its `RANGE_32000` covers the whole map). The
//! report: what fired at the missile, whether it was shot down and by what, and whether the building
//! stood. The check: nothing but the stockpiled anti-missile defence takes the missile on, and it
//! shoots it down.

use std::collections::BTreeMap;
use std::sync::Arc;

use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, Target, UnitTypes};

/// A flat map 256 cells a side (4,096 px).
fn flat_map() -> TntMap {
    let cells = 256 * 256;
    TntMap { width: 256, height: 256, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() }
}

/// The game and the mod `TA_TEST_MOD` names, mounted as the game mounts them.
fn game_and_mod() -> Option<ta_vfs::Vfs> {
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return None;
    };
    let Ok(dir) = std::env::var("TA_TEST_MOD") else {
        eprintln!("TA_TEST_MOD not set; skipping");
        return None;
    };
    let module = ta_vfs::mods::read_mod(std::path::Path::new(&dir)).expect("TA_TEST_MOD: a mod's folder").expect("TA_TEST_MOD: a mod's folder");
    println!("mod: {} {}", module.manifest.name, module.manifest.version);
    let mounted = ta_vfs::mods::mount(Some(&install.root), None, &[&module], &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    mounted.mods.expect("the mod mounts");
    Some(mounted.vfs)
}

fn name(var: &str, default: &str) -> String {
    std::env::var(var).unwrap_or_else(|_| default.to_string()).to_ascii_uppercase()
}

/// What became of one missile.
struct Outcome {
    /// Shots fired at it, by the firing unit's type and weapon.
    shots: BTreeMap<String, u32>,
    /// Shot down (by player), or not.
    intercepted: bool,
    /// The building it was sent at still standing.
    target_stands: bool,
}

/// One missile from `launcher` (player 0) at a building of player 1's 2,400 px off, with player 1's
/// `units` placed beside it (type, offset from the building in px).
fn strike(sim_for: &dyn Fn() -> Sim, launcher: usize, target_type: usize, units: &[(usize, i64, i64)]) -> Outcome {
    let mut sim = sim_for();
    let at = FxVec3::from_ints(600, 60, 2048);
    let goal = FxVec3::from_ints(3000, 60, 2048);
    let silo = sim.spawn_unit(launcher, 0, at, 16384, true).expect("the launcher stands");
    let target = sim.spawn_unit(target_type, 1, goal, 49152, true).expect("the building stands");
    let mut defenders = Vec::new();
    for &(kind, dx, dz) in units {
        let id = sim.spawn_unit(kind, 1, goal + FxVec3::from_ints(dx, 0, dz), 49152, true).expect("the defender stands");
        defenders.push(id);
    }
    // Missiles in stock: one to launch, two for the defence.
    sim.grant_stockpile(silo, 1);
    for &d in &defenders {
        sim.grant_stockpile(d, 2);
    }
    sim.los_enabled = false;
    sim.step(&[Command::Order { player: 0, units: vec![silo], order: Order::Attack(Target::Ground(goal)), queue: false }]);
    let mut outcome = Outcome { shots: BTreeMap::new(), intercepted: false, target_stands: true };
    for _ in 0..30 * 60 {
        sim.step(&[]);
        for e in sim.take_events() {
            match e {
                SimEvent::WeaponFired { unit, weapon, .. } if unit != silo => {
                    let kind = sim.unit(unit).map_or_else(|| "?".into(), |u| sim.unit_type(u).name.clone());
                    *outcome.shots.entry(format!("{kind} {}", sim.weapon_types.get(weapon).name)).or_insert(0) += 1;
                }
                SimEvent::Intercepted { defender: 1, .. } => outcome.intercepted = true,
                _ => {}
            }
        }
        outcome.target_stands = sim.unit(target).is_some_and(|u| !u.dead);
        if !outcome.target_stands || outcome.intercepted && sim.projectiles.is_empty() {
            break;
        }
    }
    outcome
}

#[test]
#[ignore]
fn only_anti_missile_defences_take_on_a_mods_nukes() {
    let Some(vfs) = game_and_mod() else { return };
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let id = |n: &str| types.id(n).unwrap_or_else(|| panic!("no unit {n} in the mod"));
    let (launcher, anti, ring, far_ring) = (id(&name("TA_NUKE", "CORTRON")), id(&name("TA_ANTI", "ARMAMD")), id(&name("TA_RING", "ARMMERL")), id(&name("TA_FAR_RING", "ARMSILO")));
    let target = id(&name("TA_NUKE_TARGET", "ARMLLT"));
    let sim_for = || {
        let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: if i == 0 { "CORE".into() } else { "ARM".into() }, color: i, start: FxVec3::from_ints(400 + 3000 * i as i64, 60, 400), metal: Fx::from_int(100_000), energy: Fx::from_int(100_000), ai: false }).collect();
        let mut sim = Sim::new(types.clone(), data.clone(), &flat_map(), &MapInfo::default(), 0, &setups, 11);
        for p in &mut sim.players {
            p.base_storage = (Fx::from_int(100_000_000), Fx::from_int(100_000_000));
            p.economy.metal = Fx::from_int(50_000_000);
            p.economy.energy = Fx::from_int(50_000_000);
        }
        sim
    };
    let cases: [(&str, Vec<(usize, i64, i64)>); 4] = [
        ("a range ring under its way", vec![(ring, -200, 0)]),
        ("the anti-missile defence", vec![(anti, 0, 300)]),
        ("both", vec![(ring, -200, 0), (anti, 0, 300)]),
        ("a silo far off, and the defence", vec![(far_ring, 400, -1600), (anti, 0, 300)]),
    ];
    let mut wrong = Vec::new();
    for (label, units) in &cases {
        let o = strike(&sim_for, launcher, target, units);
        println!("{label:<34} fired at it: {:?}; shot down {}; the building stands {}", o.shots, o.intercepted, o.target_stands);
        let defence = units.iter().any(|&(k, ..)| k == anti);
        if o.shots.keys().any(|k| !k.starts_with(&types.get(anti).name)) {
            wrong.push(format!("{label}: something other than the defence fired: {:?}", o.shots));
        }
        if defence != o.intercepted {
            wrong.push(format!("{label}: shot down {} with the defence {}", o.intercepted, if defence { "there" } else { "away" }));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
