//! Weapons a unit's script has no function to aim, played out with made-up units and scripts on a flat map
//! (no TA install needed). A turret, or a missile launched upright, fires once the script has aimed it: mods
//! give such a weapon, and no such function, to what is unarmed (TA: Escalation's scouts, radars, jammers and
//! flak, Total Mayhem's), so that it may be sent along with an attack. It never fires, and is none of the
//! unit's weapons; an attack order brings the unit as near as it would reach, or as near as a gun beside it
//! needs. A fixed gun, one without TA's number and one of a unit without a script fire as ever.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo};
use ta_formats::cob::{Assembler, Function};
use ta_formats::model3do::{Model3do, Piece};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, Target, UnitId, UnitTypes};

const LAND: i64 = 60;

/// A script with `Create`, a function for each of `aims` that answers yes at once, and one that keeps the
/// longest reload it is told.
fn script(aims: &[&str]) -> Vec<u8> {
    let mut s = Assembler::new(vec!["base".into()]);
    let reload = s.static_var();
    let mut f = Function::new(0);
    f.ret(0);
    s.define("Create", f);
    let mut f = Function::new(1);
    f.push_local(0).pop_static(reload).ret(0);
    s.define("SetMaxReloadTime", f);
    for name in aims {
        let mut f = Function::new(2);
        f.ret(1);
        s.define(name, f);
    }
    s.finish().to_bytes()
}

fn model() -> Vec<u8> {
    let base = Piece { name: "base".into(), parent: None, offset: [0; 3], vertices: vec![[0; 3], [0, 20 << 16, 0]], primitives: Vec::new(), selection_primitive: None, children: Vec::new() };
    Model3do { pieces: vec![base] }.to_bytes()
}

const VEHICLE: &str = "CanMove=1; BMcode=1; CanAttack=1; MaxVelocity=2; Acceleration=0.4; BrakeRate=1; TurnRate=1200; FootprintX=2; FootprintZ=2; MaxSlope=20;";
const PLANE: &str = "CanFly=1; CanMove=1; CanAttack=1; MaxVelocity=7; Acceleration=0.5; BrakeRate=1; TurnRate=700; CruiseAlt=80; FootprintX=2; FootprintZ=2;";

/// Each unit: its name, its keys, and the functions its script has to aim with (none given: no script).
const UNITS: [(&str, &str, &str, Option<&[&str]>); 15] = [
    ("RADAR", VEHICLE, "Weapon1=DUMMY;", Some(&[])),
    ("JAMMER", VEHICLE, "Weapon2=UPRIGHT;", Some(&["AimPrimary"])),
    ("AIMED", VEHICLE, "Weapon1=DUMMY;", Some(&["AimPrimary"])),
    ("NUMBERED", VEHICLE, "Weapon1=DUMMY;", Some(&["AimWeapon1"])),
    ("FIXED", VEHICLE, "Weapon1=TUBE;", Some(&[])),
    ("OURS", VEHICLE, "Weapon1=UNNUMBERED;", Some(&[])),
    ("RINGED", VEHICLE, "Weapon1=RING;", Some(&[])),
    ("BARE", VEHICLE, "Weapon1=DUMMY;", None),
    ("ESCORT", VEHICLE, "Weapon1=DUMMY; Weapon3=GUN;", Some(&["AimTertiary"])),
    ("FLAK", VEHICLE, "Weapon1=DUMMY; Weapon3=FLAKGUN;", Some(&["AimTertiary"])),
    ("HUNTER", VEHICLE, "Weapon1=DUMMY; Weapon3=TORPEDO;", Some(&["AimTertiary"])),
    ("DIVER", "CanMove=1; BMcode=1; CanAttack=1; MaxVelocity=2; Acceleration=0.4; BrakeRate=1; TurnRate=1200; FootprintX=2; FootprintZ=2; MaxSlope=20; MaxWaterDepth=255;", "Weapon1=DUMMY; Weapon3=GUN;", Some(&["AimTertiary"])),
    ("SCOUT", PLANE, "Weapon1=DUMMY;", Some(&[])),
    ("EYE", PLANE, "Weapon1=DUMMY; HoverAttack=1;", Some(&[])),
    ("FOE", "", "FootprintX=2; FootprintZ=2;", None),
];

const WEAPONS: &str = "[DUMMY] { ID=201; range=750; reloadtime=2; weaponvelocity=300; turret=1; lineofsight=1; [DAMAGE] { default=5; } }\n\
     [UPRIGHT] { ID=202; range=900; reloadtime=2; weaponvelocity=300; vlaunch=1; [DAMAGE] { default=5; } }\n\
     [TUBE] { ID=203; range=750; reloadtime=2; weaponvelocity=300; lineofsight=1; [DAMAGE] { default=5; } }\n\
     [UNNUMBERED] { range=750; reloadtime=2; weaponvelocity=300; turret=1; lineofsight=1; [DAMAGE] { default=5; } }\n\
     [RING] { ID=204; range=750; reloadtime=2; weaponvelocity=300; turret=1; interceptor=1; [DAMAGE] { default=5; } }\n\
     [GUN] { ID=205; range=300; reloadtime=1; weaponvelocity=600; turret=1; lineofsight=1; [DAMAGE] { default=5; } }\n\
     [TORPEDO] { ID=207; range=500; reloadtime=1; weaponvelocity=200; turret=1; waterweapon=1; selfprop=1; [DAMAGE] { default=5; } }\n\
     [FLAKGUN] { ID=206; range=500; reloadtime=1; weaponvelocity=600; turret=1; lineofsight=1; toairweapon=1; [DAMAGE] { default=5; } }";

struct Play {
    sim: Sim,
    data: Arc<GameData>,
    /// Who fired what, by weapon's name.
    shots: Vec<(UnitId, String)>,
}

impl Play {
    fn new() -> Play {
        Play::on(0, |_| LAND as u8)
    }

    /// On a map whose heights go by the column, with the sea so high.
    fn on(sea_level: i32, height: impl Fn(usize) -> u8) -> Play {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-sim-unaimed-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let put = |path: String, text: String| {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let mut files = HashMap::new();
        for (name, keys, weapons, aims) in UNITS {
            put(format!("units/{name}.fbi").to_ascii_lowercase(), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nSightDistance=900;\n{keys}\n{weapons}\n}}\n"));
            files.insert(format!("objects3d/{name}.3do").to_ascii_lowercase(), model());
            if let Some(aims) = aims {
                files.insert(format!("scripts/{name}.cob").to_ascii_lowercase(), script(aims));
            }
        }
        put("weapons/all.tdf".into(), WEAPONS.into());
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = Arc::new(GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = Arc::new(UnitTypes::compile(&data, &|p| files.get(p).cloned()));
        let cells = 256 * 128;
        let map = TntMap { width: 256, height: 128, sea_level, tiles: Vec::new(), tile_map: Vec::new(), heights: (0..cells).map(|i| height(i % 256)).collect(), features: vec![FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = || PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::from_ints(100, LAND, 100), metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false };
        let sim = Sim::new(types, data.clone(), &map, &MapInfo::default(), 0, &[player(), player()], 7);
        Play { sim, data, shots: Vec::new() }
    }

    fn weapons(&self, unit: &str) -> (Vec<Option<&str>>, Vec<&str>) {
        let t = self.sim.types.get(self.sim.types.id(unit).unwrap());
        let name = |w: usize| self.data.weapons[w].name.as_str();
        (t.weapons[..3].iter().map(|w| w.map(name)).collect(), t.unaimed.iter().map(|&w| name(w)).collect())
    }

    fn put(&mut self, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
        let id = self.sim.types.id(name).unwrap_or_else(|| panic!("no {name}"));
        self.sim.spawn_unit(id, owner, FxVec3::from_ints(x, LAND, z), 0, true).unwrap()
    }

    fn step(&mut self, commands: &[Command]) {
        self.sim.step(commands);
        for e in self.sim.take_events() {
            if let SimEvent::WeaponFired { unit, weapon, .. } = e {
                self.shots.push((unit, self.data.weapons[weapon].name.clone()));
            }
        }
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 30 {
            self.step(&[]);
        }
    }

    fn attack(&mut self, unit: UnitId, target: Target) {
        self.step(&[Command::Order { player: 0, units: vec![unit], order: Order::Attack(target), queue: false }]);
    }

    fn apart(&self, a: UnitId, b: UnitId) -> i64 {
        self.sim.unit(a).unwrap().pos.distance_xz(self.sim.unit(b).unwrap().pos).to_int()
    }

    fn orders(&self, u: UnitId) -> usize {
        self.sim.unit(u).unwrap().orders.len()
    }

    fn fired(&self, u: UnitId) -> Vec<&str> {
        let mut all: Vec<&str> = self.shots.iter().filter(|s| s.0 == u).map(|s| s.1.as_str()).collect();
        all.dedup();
        all
    }
}

#[test]
fn a_weapon_no_function_aims_is_none_of_a_units_weapons() {
    let p = Play::new();
    for (unit, weapons, unaimed) in [
        ("RADAR", [None, None, None], &["DUMMY"][..]),
        // (The function that aims another slot is none for this one.)
        ("JAMMER", [None, None, None], &["UPRIGHT"]),
        ("AIMED", [Some("DUMMY"), None, None], &[]),
        ("NUMBERED", [Some("DUMMY"), None, None], &[]),
        ("FIXED", [Some("TUBE"), None, None], &[]),
        ("OURS", [Some("UNNUMBERED"), None, None], &[]),
        ("RINGED", [Some("RING"), None, None], &[]),
        ("BARE", [Some("DUMMY"), None, None], &[]),
        ("ESCORT", [None, None, Some("GUN")], &["DUMMY"]),
    ] {
        assert_eq!(p.weapons(unit), (weapons.to_vec(), unaimed.to_vec()), "{unit}");
    }
}

#[test]
fn it_never_fires_and_its_script_is_told_its_reload_all_the_same() {
    let mut p = Play::new();
    let armed = ["AIMED", "NUMBERED", "FIXED", "OURS", "BARE"];
    let mut units = Vec::new();
    for (i, name) in ["RADAR", "JAMMER"].iter().chain(&armed).enumerate() {
        let x = 300 + 500 * i as i64;
        units.push((*name, p.put(name, 0, x, 600)));
        p.put("FOE", 1, x, 900);
    }
    p.run(8);
    for &(name, u) in &units {
        assert_eq!(!p.fired(u).is_empty(), armed.contains(&name), "{name} fired {:?}", p.fired(u));
        let aims = p.sim.unit(u).unwrap().weapons.iter().any(|w| w.target.is_some());
        assert_eq!(aims, armed.contains(&name), "{name}");
        // (Two seconds, whether it fires or not: turrets time their rest by it.)
        if name != "BARE" {
            assert_eq!(p.sim.unit(u).unwrap().cob.as_ref().unwrap().statics[0], 2000, "{name}");
        }
    }
}

#[test]
fn sent_to_attack_it_goes_along_as_near_as_it_would_reach() {
    let mut p = Play::new();
    let foe = p.put("FOE", 1, 3000, 900);
    let radar = p.put("RADAR", 0, 600, 900);
    p.attack(radar, Target::Unit(foe));
    p.run(60);
    let at = p.apart(radar, foe);
    assert!((600..=750).contains(&at), "{at} px from it");
    assert!(p.orders(radar) == 1 && p.fired(radar).is_empty(), "it stays with the attack: {} orders, fired {:?}", p.orders(radar), p.fired(radar));
    p.run(20);
    assert!((at - p.apart(radar, foe)).abs() < 8, "and stands there");
    // A place likewise.
    p.attack(radar, Target::Ground(FxVec3::from_ints(600, LAND, 900)));
    p.run(60);
    let x = p.sim.unit(radar).unwrap().pos.x.to_int();
    assert!((1200..=1350).contains(&x), "{} px from the place", x - 600);
}

#[test]
fn a_gun_beside_it_decides_how_near_where_it_can_fire() {
    let mut p = Play::new();
    let foe = p.put("FOE", 1, 3000, 900);
    let escort = p.put("ESCORT", 0, 600, 800);
    p.attack(escort, Target::Unit(foe));
    p.run(60);
    assert!(p.apart(escort, foe) <= 300, "{} px from it, its gun reaching 300", p.apart(escort, foe));
    assert_eq!(p.fired(escort), ["GUN"]);
    // What its gun may not fire at (a flak at a building), or never reaches (a torpedo what stands on land), it
    // goes along to.
    for (name, z) in [("FLAK", 1100), ("HUNTER", 1300)] {
        let u = p.put(name, 0, 600, z);
        p.attack(u, Target::Unit(foe));
        p.run(60);
        let at = p.apart(u, foe);
        assert!((600..=750).contains(&at) && p.orders(u) == 1 && p.fired(u).is_empty(), "{name}: {at} px from it, {} orders, fired {:?}", p.orders(u), p.fired(u));
    }
}

#[test]
fn a_gun_under_water_goes_on_to_where_it_can_fire() {
    // (The sea reaches from the west to a beach at x = 2240 to 2400, 40 px deep: the tank is wholly under it.)
    let mut p = Play::on(50, |x| (10 + 5 * x.saturating_sub(140)).min(LAND as usize) as u8);
    let foe = p.put("FOE", 1, 2700, 900);
    let diver = p.put("DIVER", 0, 600, 900);
    p.attack(diver, Target::Unit(foe));
    p.run(60);
    assert!(p.apart(diver, foe) <= 330 && p.fired(diver) == ["GUN"], "{} px from it, fired {:?}", p.apart(diver, foe), p.fired(diver));
}

#[test]
fn a_scout_passes_over_and_a_radar_plane_keeps_round_it() {
    let mut p = Play::new();
    let foe = p.put("FOE", 1, 3000, 900);
    let (scout, eye) = (p.put("SCOUT", 0, 600, 700), p.put("EYE", 0, 600, 1100));
    p.attack(scout, Target::Unit(foe));
    p.attack(eye, Target::Unit(foe));
    p.run(20);
    let (mut nearest, mut within) = (i64::MAX, (i64::MAX, 0));
    for _ in 0..40 {
        p.run(1);
        nearest = nearest.min(p.apart(scout, foe));
        let d = p.apart(eye, foe);
        within = (within.0.min(d), within.1.max(d));
    }
    assert!(nearest < 120, "{nearest} px at the nearest");
    assert!(within.0 > 200 && within.1 <= 750, "{within:?} px from it");
    assert!(p.shots.is_empty(), "{:?}", p.shots);
}
