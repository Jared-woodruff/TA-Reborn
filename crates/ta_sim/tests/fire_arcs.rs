//! Weapons' arcs and whom their shots spare, TA Reborn's keys for mods, played out with made-up
//! units on a flat map (no TA install needed): a turret that turns so far and no further
//! (`FiringArc<n>`), one whose unit turns to bring it to bear (`SlavedToBody<n>`), blasts that
//! spare their own unit (`noselfdamage`), shots that pass through friends (`collidefriendly=0`)
//! and a weapon fired from the water alone (`firesfromland=0`). Supreme Commander's Fatboy, made
//! from the player's copy, is played in `ta_supcom`'s `installed_arcs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::unit::MAX_WEAPONS;
use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, Target, UnitId, UnitTypes};

/// Game data of the files given (path, text), as a mod's would be read.
fn data_of(files: &[(String, String)]) -> GameData {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-sim-fire-arcs-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    for (path, text) in files {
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

fn unit(name: &str, keys: &str) -> (String, String) {
    (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nSightDistance=600;\n{keys}\n}}\n"))
}

/// A weapon with TA's straight shot (`lineofsight=1`), its own keys after.
fn weapon(name: &str, keys: &str) -> (String, String) {
    (format!("weapons/{}.tdf", name.to_ascii_lowercase()), format!("[{name}] {{ range=400; reloadtime=0.5; weaponvelocity=600; lineofsight=1; tolerance=65535; {keys} [DAMAGE] {{ default=10; }} }}"))
}

/// A weapon firing shells (`ballistic=1`), its own keys after.
fn shell(name: &str, keys: &str) -> (String, String) {
    (format!("weapons/{}.tdf", name.to_ascii_lowercase()), format!("[{name}] {{ range=400; reloadtime=0.5; weaponvelocity=400; ballistic=1; tolerance=65535; {keys} [DAMAGE] {{ default=10; }} }}"))
}

/// A flat map of 128 × 128 16-px cells, dry; with `sea` the western half (x under 1024) under 30 px
/// of sea.
fn sim_of(data: GameData, sea: bool) -> Sim {
    let cells = 128;
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let heights = (0..cells * cells).map(|i| if sea && i % cells < cells / 2 { 10 } else { 60 }).collect();
    let map = TntMap { width: cells as u32, height: cells as u32, sea_level: if sea { 40 } else { 0 }, tiles: Vec::new(), tile_map: Vec::new(), heights, features: vec![FEATURE_NONE; cells * cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &setups, 7);
    for p in &mut sim.players {
        // (Nobody is defeated for want of units while a test sets its pieces out.)
        p.endless = true;
    }
    sim
}

/// A unit of `name` for `owner` on the ground (or the sea bed) at x, z, facing +z.
fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    let y = sim.world.height_at(Fx::from_int(x), Fx::from_int(z));
    sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::new(Fx::from_int(x), y, Fx::from_int(z)), 0, true).unwrap()
}

fn order(sim: &mut Sim, id: UnitId, order: Order) {
    sim.step(&[Command::Order { player: 0, units: vec![id], order, queue: false }]);
}

/// The shots each of the units given fires over `ticks`, by its weapon's slot.
fn shots(sim: &mut Sim, units: &[UnitId], ticks: u32) -> Vec<[u32; MAX_WEAPONS]> {
    let slots: Vec<[Option<usize>; MAX_WEAPONS]> = units.iter().map(|&id| sim.unit(id).map_or([None; MAX_WEAPONS], |u| *u.weapon_slots(sim.unit_type(u)))).collect();
    let mut fired = vec![[0; MAX_WEAPONS]; units.len()];
    for _ in 0..ticks {
        sim.step(&[]);
        for e in sim.take_events() {
            if let SimEvent::WeaponFired { unit, weapon, .. } = e
                && let Some(k) = units.iter().position(|&u| u == unit)
                && let Some(slot) = slots[k].iter().position(|w| *w == Some(weapon))
            {
                fired[k][slot] += 1;
            }
        }
    }
    fired
}

fn health(sim: &Sim, id: UnitId) -> Fx {
    sim.unit(id).map_or(Fx::ZERO, |u| u.health)
}

const FULL: Fx = Fx::from_int(1000);

const TANK: &str = "CanMove=1; BMcode=1; MaxVelocity=2; Acceleration=0.5; BrakeRate=1; TurnRate=2000; FootprintX=2; FootprintZ=2; MovementClass=TANKSH2;";

/// Guns given arcs (`FiringArc<n>`) take on and fire at only what lies within them: of a tank's two
/// guns, the one over its +x side takes the enemy there and the one over its -x side the enemy
/// there, neither across the hull. Told to attack the enemy on one side, the gun over the other
/// keeps to its own; an enemy behind it, in neither arc, neither gun fires at, by order either.
#[test]
fn guns_fire_within_their_arcs_alone() {
    let mut sim = sim_of(
        data_of(&[
            unit("TWINGUN", &format!("{TANK} Weapon1=EASTGUN; Weapon2=WESTGUN; FiringArc1=90 60; FiringArc2=-90 60;")),
            unit("DUMMY", "FootprintX=1; FootprintZ=1;"),
            weapon("EASTGUN", ""),
            weapon("WESTGUN", ""),
        ]),
        false,
    );
    let me = put(&mut sim, "TWINGUN", 0, 1000, 1000);
    // (Facing +z, its heading 0: +x is 90 to it.)
    let east = put(&mut sim, "DUMMY", 1, 1300, 1000);
    let fired = shots(&mut sim, &[me], 30 * 3)[0];
    assert!(fired[0] > 0 && fired[1] == 0, "the gun over the side it is on alone: {fired:?}");
    assert!(health(&sim, east) < FULL);
    let west = put(&mut sim, "DUMMY", 1, 700, 1000);
    let fired = shots(&mut sim, &[me], 30 * 3)[0];
    assert!(fired[0] > 0 && fired[1] > 0, "each gun its own: {fired:?}");
    assert!(health(&sim, west) < FULL);
    order(&mut sim, me, Order::Attack(Target::Unit(west)));
    let (before_east, before_west) = (health(&sim, east), health(&sim, west));
    let fired = shots(&mut sim, &[me], 30 * 3)[0];
    let u = sim.unit(me).unwrap();
    assert_eq!((u.weapons[0].target, u.weapons[1].target), (Some(Target::Unit(east)), Some(Target::Unit(west))), "told to attack the one in the west, the gun over the east keeps to its own");
    assert!(fired[0] > 0 && fired[1] > 0 && health(&sim, east) < before_east && health(&sim, west) < before_west, "{fired:?}");
    assert_eq!(u.heading, 0, "it never turned");
    // Behind it, in neither arc.
    sim.remove_unit(east);
    sim.remove_unit(west);
    let south = put(&mut sim, "DUMMY", 1, 1000, 700);
    order(&mut sim, me, Order::Attack(Target::Unit(south)));
    let fired = shots(&mut sim, &[me], 30 * 3)[0];
    assert_eq!(fired, [0; MAX_WEAPONS], "nothing fires across its hull, by order either");
    assert_eq!(health(&sim, south), FULL);
}

/// A gun holding a target that leaves its arc (its unit turning under it as it drives off) holds its
/// fire, while the gun whose arc it comes into takes it on.
#[test]
fn a_gun_holds_its_fire_once_its_target_leaves_its_arc() {
    let mut sim = sim_of(
        data_of(&[
            unit("TWINGUN", &format!("{TANK} Weapon1=EASTGUN; Weapon2=WESTGUN; FiringArc1=90 60; FiringArc2=-90 60;")),
            unit("DUMMY", "FootprintX=1; FootprintZ=1;"),
            weapon("EASTGUN", ""),
            weapon("WESTGUN", ""),
        ]),
        false,
    );
    let me = put(&mut sim, "TWINGUN", 0, 1000, 1000);
    let east = put(&mut sim, "DUMMY", 1, 1300, 1000);
    let fired = shots(&mut sim, &[me], 30 * 2)[0];
    assert!(fired[0] > 0 && sim.unit(me).unwrap().weapons[0].target == Some(Target::Unit(east)), "{fired:?}");
    // Sent off south, it turns about, the enemy over its other side, still in reach.
    let south = FxVec3::new(Fx::from_int(1000), sim.world.height_at(Fx::from_int(1000), Fx::from_int(700)), Fx::from_int(700));
    order(&mut sim, me, Order::Move(south));
    shots(&mut sim, &[me], 20);
    let heading = sim.unit(me).unwrap().heading as i16 as i32;
    assert!(heading.abs() > 32768 - 2000, "turned about: {heading}");
    let fired = shots(&mut sim, &[me], 30 * 2)[0];
    let u = sim.unit(me).unwrap();
    assert!(u.pos.distance_xz(sim.unit(east).unwrap().pos) < Fx::from_int(400), "still in reach");
    assert_eq!((fired[0], u.weapons[0].target), (0, Some(Target::Unit(east))), "the gun that held it holds it, and its fire: {fired:?}");
    assert!(fired[1] > 0, "the other takes it on: {fired:?}");
}

/// A gun slaved to its unit's body (`SlavedToBody<n>`) turns its unit, standing, to bring its target
/// round, and fires once it bears: as near the unit's front as `SlavedToBodyArcRange<n>` says (its
/// arc's middle off to one side of it), else just into its arc. The same gun not slaved leaves its
/// unit facing as it was, waiting for its target to come round.
#[test]
fn a_gun_slaved_to_its_body_turns_its_unit() {
    let mut sim = sim_of(
        data_of(&[
            unit("RIPTIDE", &format!("{TANK} Weapon1=RIOT; FiringArc1=0 40; SlavedToBody1=1;")),
            unit("SQUARE", &format!("{TANK} Weapon1=RIOT; FiringArc1=15 40; SlavedToBody1=1; SlavedToBodyArcRange1=10;")),
            unit("FIXED", &format!("{TANK} Weapon1=RIOT; FiringArc1=0 40;")),
            unit("DUMMY", "FootprintX=1; FootprintZ=1;"),
            weapon("RIOT", "range=300;"),
        ]),
        false,
    );
    let slaved = put(&mut sim, "RIPTIDE", 0, 400, 1000);
    let square = put(&mut sim, "SQUARE", 0, 1000, 1000);
    let fixed = put(&mut sim, "FIXED", 0, 1600, 1000);
    // (Each with an enemy behind it.)
    let enemies = [put(&mut sim, "DUMMY", 1, 400, 800), put(&mut sim, "DUMMY", 1, 1000, 800), put(&mut sim, "DUMMY", 1, 1600, 800)];
    let fired = shots(&mut sim, &[slaved, square, fixed], 30 * 6);
    // How far round from facing its enemy each ended, degrees.
    let off = |sim: &Sim, id: UnitId| (32768 - (sim.unit(id).unwrap().heading as i16 as i32).abs()) * 360 / 65536;
    assert!(fired[0][0] > 0 && health(&sim, enemies[0]) < FULL, "the slaved gun's unit turned round and fired: {:?}", fired[0]);
    assert!((35..=40).contains(&off(&sim, slaved)), "just into its arc: {} degrees off", off(&sim, slaved));
    assert!(fired[1][0] > 0 && off(&sim, square) <= 10, "as near its front as it says: {} degrees off", off(&sim, square));
    assert_eq!((fired[2][0], health(&sim, enemies[2])), (0, FULL), "the gun not slaved waits");
    assert_eq!(sim.unit(fixed).unwrap().heading, 0, "its unit never turned");
}

/// A weapon that spares its own unit (`noselfdamage=1`) hurts a friend beside where it bursts, never
/// its own unit; TA's own blasts hurt the unit that fires them, as ever.
#[test]
fn a_weapon_may_spare_its_own_unit() {
    let mut sim = sim_of(
        data_of(&[
            unit("SPARING", "Weapon1=SPARINGMORTAR;"),
            unit("PLAIN", "Weapon1=MORTAR;"),
            unit("DUMMY", "FootprintX=1; FootprintZ=1;"),
            weapon("SPARINGMORTAR", "areaofeffect=256; noselfdamage=1;"),
            weapon("MORTAR", "areaofeffect=256;"),
        ]),
        false,
    );
    let sparing = put(&mut sim, "SPARING", 0, 600, 600);
    let plain = put(&mut sim, "PLAIN", 0, 1400, 600);
    let beside = put(&mut sim, "DUMMY", 0, 650, 660);
    // Each at the ground just in front of it.
    let ground = |sim: &Sim, x: i64, z: i64| Target::Ground(FxVec3::new(Fx::from_int(x), sim.world.height_at(Fx::from_int(x), Fx::from_int(z)), Fx::from_int(z)));
    let (at_sparing, at_plain) = (ground(&sim, 600, 660), ground(&sim, 1400, 660));
    order(&mut sim, sparing, Order::Attack(at_sparing));
    order(&mut sim, plain, Order::Attack(at_plain));
    let fired = shots(&mut sim, &[sparing, plain], 30 * 3);
    assert!(fired[0][0] > 0 && fired[1][0] > 0, "{fired:?}");
    assert_eq!(health(&sim, sparing), FULL, "its own blasts spared it");
    assert!(health(&sim, beside) < FULL, "not its friend beside it");
    assert!(health(&sim, plain) < FULL, "TA's own blasts hurt the unit that fired them");
}

/// Shots that pass through friends (TA's straight ones, and any with `collidefriendly=0`) are fired
/// with a friend in the way and fly on through it to the enemy beyond, the friend unhurt; TA's
/// shells wait for a clear shot. Fired at the ground beyond a friend just in front of the gun
/// (deliberate fire, not held), TA's shell bursts on the friend, and one that passes through
/// friends flies on.
#[test]
fn shots_may_pass_through_friends() {
    let mut sim = sim_of(
        data_of(&[
            unit("GUNNER", "Weapon1=GUN;"),
            unit("PASSER", "Weapon1=PASSGUN;"),
            unit("LOBBER", "Weapon1=SHELL;"),
            unit("PASSLOBBER", "Weapon1=PASSSHELL;"),
            unit("DUMMY", "FootprintX=1; FootprintZ=1;"),
            weapon("GUN", ""),
            weapon("PASSGUN", "collidefriendly=0;"),
            shell("SHELL", ""),
            shell("PASSSHELL", "collidefriendly=0;"),
        ]),
        false,
    );
    // Each gun with a friend half way to an enemy.
    let mut lines = Vec::new();
    for (k, name) in ["GUNNER", "PASSER", "LOBBER", "PASSLOBBER"].into_iter().enumerate() {
        let x = 300 + 400 * k as i64;
        let gun = put(&mut sim, name, 0, x, 300);
        let friend = put(&mut sim, "DUMMY", 0, x, 450);
        let enemy = put(&mut sim, "DUMMY", 1, x, 600);
        lines.push((gun, friend, enemy));
    }
    let guns: Vec<UnitId> = lines.iter().map(|l| l.0).collect();
    let fired = shots(&mut sim, &guns, 30 * 4);
    for (k, &(_, friend, enemy)) in lines.iter().enumerate() {
        let passes = k != 2;
        assert_eq!(health(&sim, friend), FULL, "line {k}: the friend unhurt");
        if passes {
            assert!(fired[k][0] > 0 && health(&sim, enemy) < FULL, "line {k}: fired through the friend at the enemy: {:?}", fired[k]);
        } else {
            assert_eq!((fired[k][0], health(&sim, enemy)), (0, FULL), "line {k}: TA's shell waits for a clear shot");
        }
    }
    // At the ground beyond a friend just in front: TA's shell meets the friend, the other flies on.
    let mut fronts = Vec::new();
    for (k, name) in ["LOBBER", "PASSLOBBER"].into_iter().enumerate() {
        let x = 500 + 800 * k as i64;
        let gun = put(&mut sim, name, 0, x, 1300);
        let friend = put(&mut sim, "DUMMY", 0, x, 1324);
        let y = sim.world.height_at(Fx::from_int(x), Fx::from_int(1650));
        order(&mut sim, gun, Order::Attack(Target::Ground(FxVec3::new(Fx::from_int(x), y, Fx::from_int(1650)))));
        fronts.push((gun, friend));
    }
    let guns: Vec<UnitId> = fronts.iter().map(|f| f.0).collect();
    let fired = shots(&mut sim, &guns, 30 * 3);
    assert!(fired[0][0] > 0 && fired[1][0] > 0, "both fired at the ground: {fired:?}");
    assert!(health(&sim, fronts[0].1) < FULL, "TA's shell burst on the friend in front of it");
    assert_eq!(health(&sim, fronts[1].1), FULL, "the other passed through it");
}

/// A weapon fired from the water alone (`firesfromland=0`) waits while its unit is on dry land, told
/// to attack an enemy in the water in its reach (on the sea bed, found by sonar), and fires from the
/// water; TA's torpedoes fire from anywhere. (Told to: a shot from the land at the sea bed passes
/// through the shore, which hides the target from a weapon choosing its own.)
#[test]
fn a_weapon_may_be_fired_from_the_water_alone() {
    let mut sim = sim_of(
        data_of(&[
            unit("SEAONLY", "Weapon1=SEATORPEDO; SonarDistance=600;"),
            unit("ANYWHERE", "Weapon1=TORPEDO; SonarDistance=600;"),
            unit("DUMMY", "FootprintX=1; FootprintZ=1;"),
            weapon("SEATORPEDO", "waterweapon=1; rendertype=1; firesfromland=0;"),
            weapon("TORPEDO", "waterweapon=1; rendertype=1;"),
        ]),
        true,
    );
    // (The sea is west of x 1024.)
    let on_land = put(&mut sim, "SEAONLY", 0, 1200, 400);
    let in_sea = put(&mut sim, "SEAONLY", 0, 600, 1100);
    let ta = put(&mut sim, "ANYWHERE", 0, 1200, 1800);
    let targets = [put(&mut sim, "DUMMY", 1, 900, 400), put(&mut sim, "DUMMY", 1, 600, 1400), put(&mut sim, "DUMMY", 1, 900, 1800)];
    assert!(sim.in_water(sim.unit(in_sea).unwrap()) && !sim.in_water(sim.unit(on_land).unwrap()) && !sim.in_water(sim.unit(ta).unwrap()));
    for (&id, &target) in [on_land, in_sea, ta].iter().zip(&targets) {
        order(&mut sim, id, Order::Attack(Target::Unit(target)));
    }
    let fired = shots(&mut sim, &[on_land, in_sea, ta], 30 * 4);
    assert_eq!((fired[0][0], health(&sim, targets[0])), (0, FULL), "on dry land it waits");
    assert!(fired[1][0] > 0, "in the water it fires: {:?}", fired[1]);
    assert!(fired[2][0] > 0, "TA's fire from the land: {:?}", fired[2]);
}
