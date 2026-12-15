//! Speed by where a unit is and how it is switched (`LandSpeedMultiplier`, `WaterSpeedMultiplier`,
//! a toggle's `SpeedMultiplier`: Supreme Commander's), played out with made-up units on a map of
//! land and sea bed (no TA install needed): a walker at half speed on land and its whole in the
//! water, and back; another faster on the sea bed; one slower with its toggle on; one held to a
//! share under its acceleration, and one held still by a toggle at no speed; and one with none of
//! them at its speed everywhere. With a Supreme Commander mod made by `ta-tools supcom-units`
//! (`TA_TEST_MOD=<absolute mod folder> cargo test --release -p ta_sim --test speed_shares --
//! --ignored --nocapture`), its own Salem, Megalith and Usha-Ah on the same field, and its Fatboy
//! on the sea bed and sent off mid-build.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{BuildHold, Command, Fx, FxVec3, Order, PlayerSetup, Sim, SimEvent, UnitId, UnitTypes};

fn data_of(files: &[(String, String)]) -> GameData {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-sim-speed-shares-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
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

const WALKER: &str = "CanMove=1; BMcode=1; MaxVelocity=2; Acceleration=0.25; BrakeRate=1; TurnRate=2000; FootprintX=2; FootprintZ=2; MaxWaterDepth=255;";

/// Land in the west up to x = 1280, a slope to x = 1536, then a sea bed 30 px under the water.
fn field() -> Sim {
    let data = Arc::new(data_of(&[
        unit("SALEM", &format!("{WALKER} LandSpeedMultiplier=0.5;")),
        unit("MEGALITH", &format!("{WALKER} WaterSpeedMultiplier=1.25;")),
        unit("SNIPER", &format!("{WALKER}\n[TOGGLE]\n{{\nName=Sniper;\nSpeedMultiplier=0.75;\n}}")),
        // (A mod's: a share of its speed under its acceleration on land, and a toggle at no speed.)
        unit("CRAWLER", &format!("{WALKER} LandSpeedMultiplier=0.0625;")),
        unit("HALTED", &format!("{WALKER}\n[TOGGLE]\n{{\nName=Halt;\nSpeedMultiplier=0;\n}}")),
        unit("WALKER", WALKER),
    ]));
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    field_of(data, types)
}

/// [`field`] for the given data.
fn field_of(data: Arc<GameData>, types: Arc<UnitTypes>) -> Sim {
    let cells = 128;
    let height = |x: usize| if x <= 80 { 60 } else if x >= 96 { 10 } else { 60 - (x - 80) * 50 / 16 } as u8;
    let map = TntMap { width: cells as u32, height: cells as u32, sea_level: 40, tiles: Vec::new(), tile_map: Vec::new(), heights: (0..cells * cells).map(|k| height(k % cells)).collect(), features: vec![FEATURE_NONE; cells * cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
    Sim::new(types, data, &map, &MapInfo::default(), 0, &setups, 7)
}

fn put(sim: &mut Sim, name: &str, x: i64, z: i64) -> UnitId {
    let y = sim.world.height_at(Fx::from_int(x), Fx::from_int(z));
    sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::new(Fx::from_int(x), y, Fx::from_int(z)), 0, true).unwrap()
}

/// The fastest a unit went in the water (x past 1600) and on land (x short of 1200), walked from
/// where it is to x = `to` on z = 600.
fn walk(sim: &mut Sim, id: UnitId, to: i64) -> (Fx, Fx) {
    sim.step(&[Command::Order { player: 0, units: vec![id], order: Order::Move(FxVec3::from_ints(to, 0, 600)), queue: false }]);
    let (mut wet, mut dry) = (Fx::ZERO, Fx::ZERO);
    for _ in 0..30 * 60 {
        sim.step(&[]);
        let u = sim.unit(id).unwrap();
        if u.pos.x > Fx::from_int(1600) {
            wet = wet.max(u.speed);
        } else if u.pos.x < Fx::from_int(1200) {
            dry = dry.max(u.speed);
        }
        if u.pos.within_xz(FxVec3::from_ints(to, 0, 600), Fx::from_int(8)) && u.path_goal.is_none() {
            break;
        }
    }
    (wet, dry)
}

#[test]
fn a_walker_at_half_speed_on_land_walks_its_whole_in_the_water_and_back() {
    let mut sim = field();
    let salem = put(&mut sim, "SALEM", 1800, 600);
    let t = sim.unit_type(sim.unit(salem).unwrap()).clone();
    assert_eq!((t.land_speed, t.water_speed), (Fx::from_ratio(1, 2), Fx::ONE));
    assert_eq!(sim.top_speed(sim.unit(salem).unwrap()), Fx::from_int(2), "its whole in the water");
    let (wet, dry) = walk(&mut sim, salem, 600);
    assert_eq!(wet, Fx::from_int(2), "its whole speed walking out of the sea");
    assert_eq!(dry, Fx::ONE, "half on land");
    assert_eq!(sim.top_speed(sim.unit(salem).unwrap()), Fx::ONE);
    // And back into the water.
    let (wet, dry) = walk(&mut sim, salem, 1900);
    assert_eq!((wet, dry), (Fx::from_int(2), Fx::ONE), "back again");
}

#[test]
fn another_is_faster_on_the_sea_bed() {
    let mut sim = field();
    let megalith = put(&mut sim, "MEGALITH", 600, 600);
    let (wet, dry) = walk(&mut sim, megalith, 1900);
    assert_eq!(dry, Fx::from_int(2), "its speed on land");
    assert_eq!(wet, Fx::from_ratio(5, 2), "a quarter faster on the sea bed");
}

#[test]
fn a_toggle_slows_its_unit_while_it_is_on() {
    let mut sim = field();
    let sniper = put(&mut sim, "SNIPER", 200, 600);
    assert!(sim.can_toggle(sim.unit(sniper).unwrap()), "a speed alone is a toggle");
    sim.step(&[Command::SetToggle { player: 0, units: vec![sniper], on: true }]);
    assert!(sim.unit(sniper).unwrap().toggled);
    let (_, slow) = walk(&mut sim, sniper, 600);
    assert_eq!(slow, Fx::from_ratio(3, 2), "three quarters with it on");
    sim.step(&[Command::SetToggle { player: 0, units: vec![sniper], on: false }]);
    let (_, fast) = walk(&mut sim, sniper, 1100);
    assert_eq!(fast, Fx::from_int(2), "its whole with it off");
}

/// One that must be moving to turn (`SteeringMode` 1, as these are) keeps way on as it comes round,
/// at its acceleration at the least, but never past its top speed where it is: a share under its
/// acceleration holds it to that share, and a toggle at no speed holds it where it stands.
#[test]
fn a_share_under_its_acceleration_holds_it_to_that_share() {
    let mut sim = field();
    let crawler = put(&mut sim, "CRAWLER", 200, 700);
    let t = sim.unit_type(sim.unit(crawler).unwrap()).clone();
    assert!(t.def.steering_mode < 2 && sim.top_speed(sim.unit(crawler).unwrap()) < t.acceleration, "turns only moving, its top speed on land under its acceleration");
    let (_, dry) = walk(&mut sim, crawler, 600);
    assert_eq!(dry, Fx::from_ratio(1, 8), "its sixteenth of its speed on land, coming round or not");
    let mut sim = field();
    let halted = put(&mut sim, "HALTED", 200, 600);
    sim.step(&[Command::SetToggle { player: 0, units: vec![halted], on: true }]);
    let from = sim.unit(halted).unwrap().pos;
    let (_, dry) = walk(&mut sim, halted, 600);
    let at = sim.unit(halted).unwrap().pos;
    assert_eq!(dry, Fx::ZERO, "no speed at all with its toggle on");
    assert_eq!((at.x, at.z), (from.x, from.z), "where it stood");
}

#[test]
fn one_without_shares_goes_at_its_speed_everywhere() {
    let mut sim = field();
    let walker = put(&mut sim, "WALKER", 600, 600);
    let t = sim.unit_type(sim.unit(walker).unwrap()).clone();
    assert_eq!((t.land_speed, t.water_speed), (Fx::ONE, Fx::ONE));
    assert!(t.abilities.toggle.is_none());
    let (wet, dry) = walk(&mut sim, walker, 1900);
    assert_eq!((wet, dry), (Fx::from_int(2), Fx::from_int(2)));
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

/// A Supreme Commander mod's own units on the field: the Salem at half speed on land, the
/// Megalith a quarter faster on the sea bed, the Usha-Ah at three quarters in sniper mode; its
/// Fatboy starting nothing on the sea bed, and building nothing while it walks out of the sea and
/// up onto land, then building once it stands there; sent off mid-build, its script left at work
/// (its bay open, the stance up) all the way, the unit on it built no further, and built on at once
/// as it stops.
#[test]
#[ignore]
fn a_supreme_commander_mods_speeds_and_fatboy() {
    let Some(vfs) = game_and_mod() else { return };
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let speed = |name: &str| types.get(types.id(name).unwrap()).max_speed;
    let ratio = |a: Fx, b: Fx| a.to_f64() / b.to_f64();
    // The Salem: out of the sea onto land, and back.
    let mut sim = field_of(data.clone(), types.clone());
    let salem = put(&mut sim, "URS0201", 1800, 600);
    let (wet, dry) = walk(&mut sim, salem, 600);
    let (wet2, dry2) = walk(&mut sim, salem, 1900);
    println!("URS0201 Salem, speed {:.3}: in the water {:.3}, on land {:.3} ({:.2} of it); back: {:.3}, {:.3}", speed("URS0201").to_f64(), wet.to_f64(), dry.to_f64(), ratio(dry, wet), wet2.to_f64(), dry2.to_f64());
    assert!((ratio(dry, wet) - 0.5).abs() < 0.02 && (ratio(dry2, wet2) - 0.5).abs() < 0.02, "half on land");
    // The Megalith: off the land onto the sea bed.
    let mut sim = field_of(data.clone(), types.clone());
    let megalith = put(&mut sim, "XRL0403", 600, 600);
    let (wet, dry) = walk(&mut sim, megalith, 1900);
    println!("XRL0403 Megalith, speed {:.3}: on land {:.3}, on the sea bed {:.3} ({:.2} of it)", speed("XRL0403").to_f64(), dry.to_f64(), wet.to_f64(), ratio(wet, dry));
    assert!((ratio(wet, dry) - 1.25).abs() < 0.03, "a quarter faster on the sea bed");
    // The Usha-Ah, in sniper mode and out of it.
    let mut sim = field_of(data.clone(), types.clone());
    let usha = put(&mut sim, "XSL0305", 200, 600);
    sim.step(&[Command::SetToggle { player: 0, units: vec![usha], on: true }]);
    let (_, slow) = walk(&mut sim, usha, 900);
    sim.step(&[Command::SetToggle { player: 0, units: vec![usha], on: false }]);
    let (_, fast) = walk(&mut sim, usha, 200);
    println!("XSL0305 Usha-Ah, speed {:.3}: sniper mode {:.3}, out of it {:.3} ({:.2} of it)", speed("XSL0305").to_f64(), slow.to_f64(), fast.to_f64(), ratio(slow, fast));
    assert!((ratio(slow, fast) - 0.75).abs() < 0.02, "three quarters in sniper mode");
    // The Fatboy: on the sea bed with a queue, then walked out onto land.
    let mut sim = field_of(data.clone(), types.clone());
    let fatboy = put(&mut sim, "UEL0401", 1900, 600);
    assert!(sim.unit_type(sim.unit(fatboy).unwrap()).build_standing, "the mod's Fatboy builds standing");
    // (Resources to spare.)
    let fill = |sim: &mut Sim| {
        let p = &mut sim.players[0];
        p.base_storage = (Fx::from_int(10_000_000), Fx::from_int(10_000_000));
        (p.economy.metal, p.economy.energy) = (Fx::from_int(5_000_000), Fx::from_int(5_000_000));
    };
    let tank = types.id("UEL0303").unwrap();
    fill(&mut sim);
    sim.step(&[Command::Produce { player: 0, factory: fatboy, type_id: tank, count: 3 }]);
    let mut said = 0;
    for _ in 0..30 * 5 {
        fill(&mut sim);
        sim.step(&[]);
        said += sim.take_events().iter().filter(|e| matches!(e, SimEvent::OrderFailed { unit, reason } if *unit == fatboy && reason.contains("sea bed"))).count();
    }
    let f = sim.unit(fatboy).unwrap();
    println!("UEL0401 Fatboy on the sea bed, {:.0} px under: started {:?}, hold {:?}, told {said} time(s)", sim.world.depth_at(f.pos.x, f.pos.z).to_f64(), f.build.map(|j| j.target), f.build_hold);
    assert!(f.build.is_none() && f.build_hold == Some(BuildHold::SeaBed) && said == 1, "nothing started on the sea bed, and said once");
    sim.step(&[Command::Order { player: 0, units: vec![fatboy], order: Order::Move(FxVec3::from_ints(700, 0, 600)), queue: false }]);
    let (mut started_moving, mut ticks) = (0, 0);
    let mut arrived = None;
    for tick in 0..30 * 120 {
        fill(&mut sim);
        sim.step(&[]);
        let f = sim.unit(fatboy).unwrap();
        if f.build.is_some() && !f.speed.is_zero() {
            started_moving += 1;
        }
        if f.pos.within_xz(FxVec3::from_ints(700, 0, 600), Fx::from_int(16)) && f.speed.is_zero() && f.path_goal.is_none() {
            arrived = Some(tick);
            ticks = tick;
            break;
        }
    }
    let arrived = arrived.expect("the Fatboy walks out of the sea onto land");
    // (Standing: its script readying it, the stance raised, its first unit started on it.)
    let (mut progress, mut stance_up, mut started) = (Fx::ZERO, None, None);
    for tick in 0..30 * 10 {
        let stance = sim.unit(fatboy).unwrap().in_build_stance;
        fill(&mut sim);
        sim.step(&[]);
        let f = sim.unit(fatboy).unwrap();
        if f.build.is_some() && started.is_none() {
            started = Some(tick);
            assert!(stance, "started with its stance up");
        }
        if f.in_build_stance && stance_up.is_none() {
            stance_up = Some(tick);
        }
        if let Some(j) = f.build {
            progress = sim.unit(j.target).map(|p| p.build_progress).unwrap_or(progress);
        }
    }
    let seconds = |t: Option<u32>| t.map_or("never".to_string(), |t| format!("{:.2} s", t as f64 / 30.0));
    println!("UEL0401 Fatboy walked onto land in {:.1} s, building {started_moving} tick(s) of it; standing there, its stance up at {}, its first unit started at {}; ten seconds on: {:.1}% of it", arrived as f64 / 30.0, seconds(stance_up), seconds(started), progress.to_f64() * 100.0);
    assert!(ticks > 0 && started_moving == 0, "nothing built on the way");
    assert!(started.is_some() && started > stance_up, "started once its stance was up");
    assert!(progress > Fx::ZERO, "built once standing on land");
    // Sent off mid-build (a unit on it, built on), along the land.
    let mut ticks = 0;
    while sim.unit(fatboy).unwrap().build.is_none() || sim.unit(fatboy).unwrap().build_hold.is_some() {
        ticks += 1;
        assert!(ticks < 30 * 10, "at work on a unit");
        fill(&mut sim);
        sim.step(&[]);
    }
    let on_it = sim.unit(fatboy).unwrap().build.unwrap().target;
    fill(&mut sim);
    sim.step(&[Command::Order { player: 0, units: vec![fatboy], order: Order::Move(FxVec3::from_ints(400, 0, 600)), queue: false }]);
    let done = sim.unit(on_it).unwrap().build_progress;
    let (mut away, mut readying, mut built_on) = (0, 0, false);
    for _ in 0..30 * 60 {
        fill(&mut sim);
        sim.step(&[]);
        let (f, p) = (sim.unit(fatboy).unwrap(), sim.unit(on_it).unwrap());
        if f.build_hold == Some(BuildHold::Moving) {
            away += 1;
            assert!(f.in_build_stance, "its bay open on its way");
            assert_eq!(p.build_progress, done, "built no further on its way");
        } else if away > 0 {
            readying += (f.build_hold == Some(BuildHold::Readying)) as u32;
            if p.build_progress > done {
                built_on = true;
                break;
            }
        }
    }
    println!("UEL0401 Fatboy sent off with a unit on it ({:.1}% of it): {:.1} s on its way, its bay open; readying {readying} tick(s) once stopped", done.to_f64() * 100.0, away as f64 / 30.0);
    assert!(away > 30 && readying == 0 && built_on, "on its way with its bay open, built on at once as it stops");
}
