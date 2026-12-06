//! TA: Escalation's Olympus (ARMOLYMPUS, its "Mobile Super Nuclear Cannon"): what it fires and when
//! (a check; ignored: it needs the mod): `TA_TEST_MOD=<absolute folder of TA: Escalation> cargo
//! test --release -p ta_sim --test mod_dgun -- --ignored --nocapture`.
//!
//! Its cannon's shot (750,000 energy) is paid for whole from storage as it goes, as in TA, so it
//! fires with its price stored and never with less storage than that (the Olympus stores none
//! itself). Its third weapon, the Crush of Death, is the one its D-gun button fires: it can D-gun
//! and fires nothing only on command (FORMATS.md, `CanDgun`). Its cannon's shells carry 1,090² /
//! 112 = 10,608 px on level ground, short of its 10,752 range: a target between is passed over when
//! it fires at will (FORMATS.md: guns pick targets their shells reach), and an attack order on one
//! closes in to fire. Each test stands it at the west end of a flat strip of land, an invulnerable
//! enemy Fusion Reactor east of it, in sight wherever it is.

use std::sync::Arc;

use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{Cheat, Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, Target, UnitId, UnitTypes};

/// The game and the mod `TA_TEST_MOD` names, mounted as the game mounts them, and their data.
fn game_and_mod() -> Option<(Arc<GameData>, Arc<UnitTypes>)> {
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
    let vfs = mounted.vfs;
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    if types.id("ARMOLYMPUS").is_none() || types.id("CORFUS").is_none() {
        eprintln!("TA_TEST_MOD has no Olympus (ARMOLYMPUS) or Fusion Reactor (CORFUS): not TA: Escalation; skipping");
        return None;
    }
    Some((data, types))
}

/// The Olympus (player 0's: `storage` energy storage, as full as `stored`) at the west end of a flat
/// strip of land 768 cells long, an invulnerable enemy Fusion Reactor `gap` px east of it, on a map of
/// TA's gravity.
struct Battle {
    sim: Sim,
    olympus: UnitId,
    target: UnitId,
}

impl Battle {
    fn new(data: &Arc<GameData>, types: &Arc<UnitTypes>, storage: i64, stored: i64, gap: i64) -> Battle {
        let (long, wide) = (768u32, 96u32);
        let cells = (long * wide) as usize;
        let map = TntMap { width: long, height: wide, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let info = MapInfo { gravity: 112.0, ..MapInfo::default() };
        let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i, start: FxVec3::from_ints(200 + 1000 * i as i64, 60, 200), metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
        let mut sim = Sim::new(types.clone(), data.clone(), &map, &info, 0, &setups, 5);
        // (The target in sight however far: its own sight is 1,344.)
        sim.los_enabled = false;
        sim.set_starting_resources(0, Fx::from_int(1000), Fx::from_int(storage));
        sim.players[0].economy.energy = Fx::from_int(stored);
        // Facing east (a heading of a quarter turn: +x), its cannon on the target from the start.
        let west = FxVec3::from_ints(400, 60, 768);
        let olympus = sim.spawn_unit(types.id("ARMOLYMPUS").unwrap(), 0, west, 16384, true).expect("the Olympus stands on the strip");
        let target = sim.spawn_unit(types.id("CORFUS").unwrap(), 1, west + FxVec3::from_ints(gap, 0, 0), 0, true).expect("the Fusion Reactor stands on the strip");
        sim.step(&[Command::Cheat { player: 1, cheat: Cheat::Invulnerable(true) }]);
        Battle { sim, olympus, target }
    }

    /// Runs up to `ticks` (with `commands` given first), counting the Olympus's shots of its cannon
    /// and of its Crush of Death, and how far off the target was at the first of them; until `done`
    /// says so of the counts.
    fn run(&mut self, ticks: usize, commands: &[Command], done: impl Fn(&Shots) -> bool) -> Shots {
        let weapon = |name: &str| self.sim.weapon_types.by_name(name).unwrap_or_else(|| panic!("TA: Escalation's {name}")).id;
        let (cannon, crush) = (weapon("CANNON_OLYMPUS"), weapon("MCV_CRUSH"));
        let mut shots = Shots::default();
        for k in 0..ticks {
            self.sim.step(if k == 0 { commands } else { &[] });
            for e in self.sim.take_events() {
                let SimEvent::WeaponFired { unit, weapon, .. } = e else { continue };
                if unit != self.olympus || weapon != cannon && weapon != crush {
                    continue;
                }
                if weapon == cannon { shots.cannon += 1 } else { shots.crush += 1 }
                shots.first_from = shots.first_from.or(self.gap());
            }
            if done(&shots) {
                break;
            }
        }
        shots
    }

    fn energy(&self) -> i64 {
        self.sim.players[0].economy.energy.to_int()
    }

    /// How far the Olympus is from its target (none once either is gone).
    fn gap(&self) -> Option<i64> {
        let (a, b) = (self.sim.unit(self.olympus)?.pos, self.sim.unit(self.target)?.pos);
        Some((a - b).xz().length_xz().to_int())
    }

    fn order(&self, order: Order) -> Command {
        Command::Order { player: 0, units: vec![self.olympus], order, queue: false }
    }

    fn hold_fire(&self) -> Command {
        Command::SetStates { player: 0, units: vec![self.olympus], fire: Some(0), movement: None }
    }
}

/// The Olympus's shots over a run, and how far off its target the first was fired.
#[derive(Debug, Default)]
struct Shots {
    cannon: usize,
    crush: usize,
    first_from: Option<i64>,
}

fn never(_: &Shots) -> bool {
    false
}

/// Its price stored, it fires its cannon of its own accord at an enemy 3,000 px off, and pays the
/// price; with 700,000 storage, full, it never does; holding fire, an attack order fires it.
#[test]
#[ignore]
fn the_olympus_fires_its_cannon_with_its_price_stored_and_never_with_less_storage() {
    let Some((data, types)) = game_and_mod() else { return };
    let mut b = Battle::new(&data, &types, 760_000, 760_000, 3000);
    let shots = b.run(900, &[], never);
    println!("760,000 stored, fire at will: {shots:?}, {} energy left", b.energy());
    assert_eq!(shots.cannon, 1, "with its price stored it fires (once: the store is spent)");
    assert!(b.energy() < 760_000 - 700_000, "and pays 750,000: {} left", b.energy());

    let mut b = Battle::new(&data, &types, 700_000, 700_000, 3000);
    let shots = b.run(1800, &[], never);
    println!("700,000 stored (all it can store), fire at will: {shots:?}, {} energy left", b.energy());
    assert_eq!(shots.cannon, 0, "with storage for less than its price it never fires");
    assert_eq!(b.energy(), 700_000, "nor pays anything");

    let mut b = Battle::new(&data, &types, 760_000, 760_000, 3000);
    let held = b.hold_fire();
    assert_eq!(b.run(300, &[held], never).cannon, 0, "holding fire, nothing of its own accord");
    let attack = b.order(Order::Attack(Target::Unit(b.target)));
    let shots = b.run(900, &[attack], never);
    println!("760,000 stored, holding fire, an attack order: {shots:?}");
    assert_eq!(shots.cannon, 1, "an attack order fires it");
}

/// The D-gun order fires its third weapon, the Crush of Death (480 px), at the enemy named 1,500 px
/// off: the Olympus closes in and fires its burst of two, and the order is done; its cannon, with no
/// energy stored, fires nothing.
#[test]
#[ignore]
fn the_olympus_dgun_order_fires_its_crush_of_death() {
    let Some((data, types)) = game_and_mod() else { return };
    let mut b = Battle::new(&data, &types, 1000, 0, 1500);
    let held = b.hold_fire();
    b.run(1, &[held], never);
    let dgun = b.order(Order::ManualFire(Target::Unit(b.target)));
    let olympus = b.olympus;
    let shots = b.run(3600, &[dgun], |_| false);
    let done = b.sim.unit(olympus).unwrap().orders.is_empty();
    println!("the D-gun order: {shots:?}, the order done: {done}");
    assert_eq!(shots.crush, 2, "its burst of two");
    assert!(done, "and the order is done");
    assert!(shots.first_from.is_some_and(|gap| gap <= 480 + 160), "fired from within the Crush of Death's reach");
    assert_eq!(shots.cannon, 0, "no cannon without its price");
}

/// An enemy 10,700 px off, past its shells' carry (10,608) and within its range (10,752): firing at
/// will it passes the target over; an attack order closes in until its shells carry, and fires.
#[test]
#[ignore]
fn the_olympus_closes_in_on_a_target_past_its_shells_carry() {
    let Some((data, types)) = game_and_mod() else { return };
    let mut b = Battle::new(&data, &types, 760_000, 760_000, 10_700);
    let shots = b.run(900, &[], never);
    println!("10,700 px off, fire at will: {shots:?}, still {:?} px off", b.gap());
    assert_eq!(shots.cannon, 0, "a target past its shells' carry is passed over");
    let attack = b.order(Order::Attack(Target::Unit(b.target)));
    let shots = b.run(6000, &[attack], |s| s.cannon > 0);
    println!("an attack order: {shots:?}");
    assert_eq!(shots.cannon, 1, "an attack order closes in and fires");
    assert!(shots.first_from.is_some_and(|gap| gap <= 10_608), "from within its shells' carry");
}
