//! What the host's tests share: a battle made up for them (no game install needed: CI's), the
//! installed game's when there is one, and the kit's modules built as the game runs them.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use ta_ai_api::{Fx, FxVec3};
use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{PlayerSetup, Sim, UnitTypes};

/// The battle's own units: a Commander, constructors, a factory, tanks and raiders, extractors,
/// power, towers (names and figures of the test's own, after TA's kinds).
const UNITS: &[(&str, &str)] = &[
    (
        "COMMANDER",
        "Commander=1; Builder=1; WorkerTime=300; BuildDistance=120; CanMove=1; CanAttack=1; CanGuard=1; CanPatrol=1; CanStop=1; CanReclamate=1; CanDgun=1; MaxVelocity=1.2; Acceleration=0.1; BrakeRate=0.2; TurnRate=700; MaxSlope=20; MaxWaterDepth=30; FootprintX=2; FootprintZ=2; MaxDamage=4000; SightDistance=350; RadarDistance=700; MetalMake=1; EnergyMake=25; MetalStorage=1000; EnergyStorage=1000; BuildCostMetal=2500; BuildCostEnergy=25000; BuildTime=60000; Weapon1=LASER; Weapon3=DGUN; TEDClass=COMMANDER; Category=COMMANDER LEVEL1 CTRL_B NOTAIR;",
    ),
    (
        "BUILDER",
        "Builder=1; WorkerTime=120; BuildDistance=100; CanMove=1; CanGuard=1; CanPatrol=1; CanStop=1; CanReclamate=1; MaxVelocity=1.4; Acceleration=0.1; BrakeRate=0.2; TurnRate=600; MaxSlope=16; MaxWaterDepth=20; FootprintX=2; FootprintZ=2; MaxDamage=600; SightDistance=250; BuildCostMetal=110; BuildCostEnergy=1200; BuildTime=3000; Corpse=WRECK; TEDClass=CNSTR; Category=LEVEL1 CONSTR NOTAIR;",
    ),
    (
        "FACTORY",
        "Builder=1; WorkerTime=100; FootprintX=4; FootprintZ=4; MaxSlope=10; MaxWaterDepth=0; MaxDamage=3000; SightDistance=200; BuildCostMetal=500; BuildCostEnergy=1000; BuildTime=6000; TEDClass=PLANT; Category=LEVEL1 PLANT NOTAIR;",
    ),
    (
        "TANK",
        "CanMove=1; CanAttack=1; CanGuard=1; CanPatrol=1; CanStop=1; MaxVelocity=1.6; Acceleration=0.08; BrakeRate=0.2; TurnRate=500; MaxSlope=14; MaxWaterDepth=12; FootprintX=2; FootprintZ=2; MaxDamage=900; SightDistance=300; BuildCostMetal=120; BuildCostEnergy=1000; BuildTime=1800; Weapon1=CANNON; Corpse=WRECK; TEDClass=TANK; Category=LEVEL1 TANK WEAPON NOTAIR;",
    ),
    (
        "RAIDER",
        "CanMove=1; CanAttack=1; CanGuard=1; CanPatrol=1; CanStop=1; MaxVelocity=2.6; Acceleration=0.2; BrakeRate=0.3; TurnRate=900; MaxSlope=18; MaxWaterDepth=12; FootprintX=2; FootprintZ=2; MaxDamage=350; SightDistance=280; BuildCostMetal=60; BuildCostEnergy=600; BuildTime=900; Weapon1=LASER; Corpse=WRECK; TEDClass=TANK; Category=LEVEL1 TANK WEAPON NOTAIR;",
    ),
    (
        "EXTRACTOR",
        "ExtractsMetal=0.002; FootprintX=2; FootprintZ=2; MaxSlope=20; MaxDamage=400; SightDistance=150; MetalStorage=50; BuildCostMetal=50; BuildCostEnergy=500; BuildTime=1800; TEDClass=METAL; Category=LEVEL1 METAL NOTAIR;",
    ),
    (
        "POWER",
        "EnergyMake=20; EnergyStorage=100; FootprintX=3; FootprintZ=3; MaxSlope=20; MaxDamage=500; SightDistance=150; BuildCostMetal=40; BuildCostEnergy=0; BuildTime=1200; TEDClass=ENERGY; Category=LEVEL1 ENERGY NOTAIR;",
    ),
    (
        "TOWER",
        "FootprintX=2; FootprintZ=2; MaxSlope=20; MaxDamage=1500; SightDistance=400; BuildCostMetal=90; BuildCostEnergy=1000; BuildTime=2000; Weapon1=LASER; TEDClass=FORT; Category=LEVEL1 WEAPON NOTAIR;",
    ),
];

/// An advanced constructor and the big power plant it builds, which none of the others makes: only
/// in the battle of [`synthetic_advanced`] (the others' unit list stays as it is, and with it the
/// checksum the parity test knows).
const ADVANCED: &[(&str, &str)] = &[
    (
        "ENGINEER",
        "Builder=1; WorkerTime=200; BuildDistance=100; CanMove=1; CanGuard=1; CanPatrol=1; CanStop=1; CanReclamate=1; MaxVelocity=1.4; Acceleration=0.1; BrakeRate=0.2; TurnRate=600; MaxSlope=16; MaxWaterDepth=20; FootprintX=2; FootprintZ=2; MaxDamage=900; SightDistance=250; BuildCostMetal=400; BuildCostEnergy=5000; BuildTime=9000; Corpse=WRECK; TEDClass=CNSTR; Category=LEVEL2 CONSTR NOTAIR;",
    ),
    (
        "REACTOR",
        "EnergyMake=1000; EnergyStorage=1000; FootprintX=5; FootprintZ=5; MaxSlope=20; MaxDamage=4000; SightDistance=200; BuildCostMetal=600; BuildCostEnergy=1000; BuildTime=12000; TEDClass=ENERGY; Category=LEVEL2 ENERGY NOTAIR;",
    ),
];

const WEAPONS: &str = "
[LASER] { range=220; reloadtime=0.8; weaponvelocity=800; lineofsight=1; beamweapon=1; [DAMAGE] { default=40; } }
[CANNON] { range=330; reloadtime=1.6; weaponvelocity=300; ballistic=1; areaofeffect=32; [DAMAGE] { default=110; } }
[DGUN] { range=160; reloadtime=1; weaponvelocity=300; commandfire=1; energypershot=400; areaofeffect=48; [DAMAGE] { default=5000; } }
";

const FEATURES: &str = "
[DEPOSIT] { category=metal; metal=200; footprintx=2; footprintz=2; indestructible=1; height=0; reclaimable=0; blocking=0; }
[ROCK] { footprintx=1; footprintz=1; blocking=1; reclaimable=1; metal=15; energy=0; damage=300; height=12; }
[TREE] { footprintx=1; footprintz=1; blocking=1; reclaimable=1; energy=40; metal=0; damage=100; height=30; flamable=1; }
[WRECK] { footprintx=2; footprintz=2; blocking=1; reclaimable=1; metal=60; energy=0; damage=600; height=10; }
";

/// The made-up battle's data and unit types, made once; with the [`ADVANCED`] units too, when
/// `advanced`.
fn data(advanced: bool) -> &'static (Arc<GameData>, Arc<UnitTypes>) {
    static DATA: [OnceLock<(Arc<GameData>, Arc<UnitTypes>)>; 2] = [const { OnceLock::new() }; 2];
    DATA[usize::from(advanced)].get_or_init(|| {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-ai-host-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        for sub in ["units", "weapons", "features/all worlds"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        for (name, keys) in UNITS.iter().chain(if advanced { ADVANCED } else { &[] }) {
            std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; Name={name}; Objectname={name}; Side=ARM; {keys} }}")).unwrap();
        }
        std::fs::write(dir.join("weapons/test.tdf"), WEAPONS).unwrap();
        std::fs::write(dir.join("features/all worlds/test.tdf"), FEATURES).unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let mut data = GameData::load(&vfs);
        std::fs::remove_dir_all(dir).unwrap();
        let options: &[(&str, &[&str])] = &[
            ("COMMANDER", &["EXTRACTOR", "POWER", "FACTORY", "TOWER"]),
            ("BUILDER", &["EXTRACTOR", "POWER", "FACTORY", "TOWER"]),
            ("FACTORY", &["BUILDER", "TANK", "RAIDER"]),
            ("ENGINEER", &["REACTOR", "POWER"]),
        ];
        for (name, builds) in options.iter().filter(|(name, _)| advanced || *name != "ENGINEER") {
            let id = data.unit_id(name).unwrap();
            data.units[id].build_options = builds.iter().map(|s| s.to_string()).collect();
        }
        let data = Arc::new(data);
        let mut types = UnitTypes::compile(&data, &|_| None);
        // The factory's script readies it as it opens (TA's factories' scripts raise the build
        // stance once their yards are open; a factory with none never starts a unit).
        let factory = types.id("FACTORY").unwrap();
        types.types[factory].script = Some(Arc::new(factory_script()));
        (data, Arc::new(types))
    })
}

/// `Activate` raises the build stance; `Deactivate` drops it.
fn factory_script() -> ta_sim::cob::CobProgram {
    use ta_formats::cob::{CobFunction, CobScript, op};
    use ta_sim::host::value::IN_BUILD_STANCE;
    let mut script = CobScript::default();
    for (name, stance) in [("Activate", 1), ("Deactivate", 0)] {
        script.functions.push(CobFunction { name: name.into(), offset: script.code.len() as u32 });
        script.code.extend([op::PUSH_CONSTANT, IN_BUILD_STANCE as u32, op::PUSH_CONSTANT, stance, op::SET_VALUE, op::PUSH_CONSTANT, 0, op::RETURN]);
    }
    ta_sim::cob::CobProgram::new(script, &[])
}

/// The made-up map's size, in 16-pixel cells.
pub const CELLS: u32 = 128;

/// A battle on a made-up map (rolling ground, deposits, rocks and trees) for `players` (2 or 4),
/// each with its Commander at its start.
pub fn synthetic(players: u8, seed: u64) -> Sim {
    synthetic_on(players, seed, &MapInfo::default())
}

/// The same, the map's OTA saying `info`.
pub fn synthetic_on(players: u8, seed: u64, info: &MapInfo) -> Sim {
    synthetic_with(players, seed, info, |_| {})
}

/// The same, `shape` changing the map before the battle is made on it (its heights, its sea, its
/// features).
pub fn synthetic_with(players: u8, seed: u64, info: &MapInfo, shape: impl FnOnce(&mut TntMap)) -> Sim {
    made_up(data(false), players, seed, info, shape)
}

/// The battle of [`synthetic`], the [`ADVANCED`] units to be had in it too.
pub fn synthetic_advanced(players: u8, seed: u64) -> Sim {
    made_up(data(true), players, seed, &MapInfo::default(), |_| {})
}

fn made_up(data: &(Arc<GameData>, Arc<UnitTypes>), players: u8, seed: u64, info: &MapInfo, shape: impl FnOnce(&mut TntMap)) -> Sim {
    let (data, types) = data.clone();
    let n = (CELLS * CELLS) as usize;
    let mut heights = vec![0u8; n];
    let mut features = vec![FEATURE_NONE; n];
    let names = vec!["DEPOSIT".to_string(), "ROCK".to_string(), "TREE".to_string()];
    let c = CELLS as i64;
    for z in 0..c {
        for x in 0..c {
            // A hill in the middle and gentle swells (two cells of height a cell at most).
            let d = ((x - c / 2).pow(2) + (z - c / 2).pow(2)).isqrt();
            let hill = (40 - d / 2).max(0);
            let swell = ((x / 16 + z / 16) % 4) * 2;
            heights[(z * c + x) as usize] = (60 + hill + swell) as u8;
        }
    }
    let starts: Vec<(i64, i64)> = match players {
        2 => vec![(20, 20), (c - 22, c - 22)],
        _ => vec![(20, 20), (c - 22, c - 22), (c - 22, 20), (20, c - 22)],
    };
    let mut put = |x: i64, z: i64, f: u16| {
        if (0..c).contains(&x) && (0..c).contains(&z) {
            features[(z * c + x) as usize] = f;
        }
    };
    // Deposits round each start and across the middle.
    for &(sx, sz) in &starts {
        for (dx, dz) in [(-8, -2), (6, -6), (-4, 8), (10, 4), (2, 14), (14, -10)] {
            put(sx + dx, sz + dz, 0);
        }
    }
    for (x, z) in [(c / 2 - 10, c / 2), (c / 2 + 10, c / 2), (c / 2, c / 2 - 10), (c / 2, c / 2 + 10), (30, c - 30), (c - 30, 30)] {
        put(x, z, 0);
    }
    // Rocks and trees in clumps, by a fixed pattern.
    for k in 0..140i64 {
        let (x, z) = ((k * 37 + 11) % c, (k * 53 + 29) % c);
        if starts.iter().any(|&(sx, sz)| (x - sx).abs() < 12 && (z - sz).abs() < 12) {
            continue;
        }
        put(x, z, if k % 3 == 0 { 1 } else { 2 });
        put(x + 1, z, 2);
    }
    let mut map = TntMap { width: CELLS, height: CELLS, sea_level: 0, heights, features, tiles: vec![], tile_map: vec![], feature_names: names, minimap: Default::default(), flags: Vec::new() };
    shape(&mut map);
    let setups: Vec<PlayerSetup> = starts
        .iter()
        .take(players as usize)
        .enumerate()
        .map(|(i, &(x, z))| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::from_ints(x * 16, 0, z * 16), metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: true })
        .collect();
    let mut sim = Sim::new(types.clone(), data, &map, info, 0, &setups, seed);
    sim.unit_limit = 1500;
    sim.start_spots = setups.iter().map(|p| p.start).collect();
    let commander = types.id("COMMANDER").unwrap();
    for (i, p) in setups.iter().enumerate() {
        sim.spawn_unit(commander, i as u8, p.start, 0, true);
    }
    sim
}

/// The installed game, when there is one (the integration tests' rule: skip without one).
pub fn installed() -> Option<ta_vfs::Vfs> {
    let install = ta_vfs::install::discover(None).ok()?;
    let assets = ta_vfs::builtin_dir().unwrap_or_else(|| workspace().join("assets/reborn"));
    let mounted = ta_vfs::mods::mount(Some(&install.root), Some(&assets), &[], &|m| m.manifest.id.clone());
    mounted.install.ok()?;
    Some(mounted.vfs)
}

/// The workspace's root.
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// The kit's modules (its workspace's), built for WebAssembly and made components as the game's
/// tools make them.
pub struct Modules {
    dir: PathBuf,
}

impl Modules {
    /// The kit's crate `name` as the compiler leaves it: a module, not yet a component.
    pub fn core(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(format!("{name}.wasm"))).unwrap_or_else(|e| panic!("{name}.wasm: {e}"))
    }

    /// The module of the kit's crate `name`.
    pub fn get(&self, name: &str) -> Vec<u8> {
        let core = std::fs::read(self.dir.join(format!("{name}.wasm"))).unwrap_or_else(|e| panic!("{name}.wasm: {e}"));
        wit_component::ComponentEncoder::default().module(&core).unwrap().validate(true).encode().unwrap()
    }
}

/// The kit's modules, built once (into `target/ai-modules`); none when this computer cannot build
/// them (no WebAssembly target installed for the toolchain), unless `TA_AI_MODULES_REQUIRED=1`
/// (CI) makes that a failure.
pub fn modules() -> Option<&'static Modules> {
    static MODULES: OnceLock<Option<Modules>> = OnceLock::new();
    MODULES
        .get_or_init(|| {
            let sdk = workspace().join("sdk");
            let target = workspace().join("target/ai-modules");
            let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let mut build = Command::new(cargo);
            build.current_dir(&sdk).args(["build", "--release", "--workspace", "--target", "wasm32-unknown-unknown", "--target-dir"]).arg(&target);
            // (The game's build settings are not the modules'.)
            for var in ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_BUILD_TARGET", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"] {
                build.env_remove(var);
            }
            let out = build.output().expect("cargo to build the kit's modules");
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                let missing = err.contains("may not be installed") || err.contains("can't find crate for `core`") || err.contains("can't find crate for `std`");
                if missing && std::env::var("TA_AI_MODULES_REQUIRED").is_err() {
                    eprintln!("skipped: no WebAssembly target for this toolchain (rustup target add wasm32-unknown-unknown)");
                    return None;
                }
                panic!("the kit's modules did not build:\n{err}");
            }
            Some(Modules { dir: target.join("wasm32-unknown-unknown/release") })
        })
        .as_ref()
}

/// Runs `f` on a thread with a battle's room on its stack (modules' calls nest deep).
pub fn with_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(32 << 20).spawn(f).unwrap().join().unwrap_or_else(|e| std::panic::resume_unwind(e))
}
