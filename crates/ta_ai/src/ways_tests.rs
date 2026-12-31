//! Ways out of a base: the sums over a stretch of the map against plain counting, a cell at a time,
//! and which sites leave our units their ways, on made-up ground (no install needed).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo, map::MapSchema};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::{PlayerSetup, Sim, UnitTypes};

use super::*;
use crate::native::w;
use crate::{Difficulty, LANE, MINUTE, UnitId, Zone};

/// Numbers from a seed.
fn dice(mut seed: u64) -> impl FnMut() -> u64 {
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    }
}

/// Every place of a window that is open and leads to `from`, found a place at a time.
fn spread(window: &Window, from: (i32, i32)) -> Vec<(i32, i32)> {
    let mut got = Vec::new();
    let mut next = vec![from];
    while let Some(p) = next.pop() {
        if window.open(p) && !got.contains(&p) {
            got.push(p);
            next.extend([(p.0 - 1, p.1), (p.0 + 1, p.1), (p.0, p.1 - 1), (p.0, p.1 + 1)]);
        }
    }
    got.sort_unstable();
    got
}

fn open(window: &Window) -> Vec<(i32, i32)> {
    let mut all: Vec<(i32, i32)> = (0..window.rows.len() as i32).flat_map(|z| (0..128).map(move |x| (x, z))).map(|(x, z)| (x + window.x, z + window.z)).filter(|&p| window.open(p)).collect();
    all.sort_unstable();
    all
}

/// The room for a footprint, and what leads to a place, are those counted a cell at a time, up to
/// the window's edges.
#[test]
fn a_windows_sums_are_those_of_plain_counting() {
    let mut next = dice(0x51f1_5eed_c0ff_ee11);
    for shut in [0, 5, 30, 45, 60] {
        for rows in [1, 7, 40] {
            let mut row = || (0..128).fold(0u128, |bits, _| bits << 1 | u128::from(next() % 100 >= shut));
            let window = Window { x: -20, z: 11, rows: (0..rows).map(|_| row()).collect() };
            for fp in [(1, 1), (2, 2), (3, 5), (4, 4), (7, 7), (13, 11)] {
                let room = window.room(fp);
                for z in 11..11 + rows {
                    for x in -20..108 {
                        let all = (0..fp.1 as i32).all(|dz| (0..fp.0 as i32).all(|dx| window.open((x + dx, z + dz))));
                        assert_eq!(room.open((x, z)), all, "{fp:?} at {x}, {z}: {shut} in 100 shut, {rows} rows");
                    }
                }
            }
            for from in [(0, 11), (-20, 11), (107, 10 + rows), (40, 11 + rows / 2), (300, 11)] {
                assert_eq!(open(&window.led_to(from)), spread(&window, from), "from {from:?}: {shut} in 100 shut, {rows} rows");
            }
        }
    }
}

/// Cells shut in a window are those of the rectangle, as far as they lie in it.
#[test]
fn a_rectangle_is_shut_as_far_as_it_lies_in_the_window() {
    let all = || Window { x: 10, z: 20, rows: vec![!0; 8] };
    for b in [(12, 21, 15, 23), (0, 0, 11, 21), (130, 25, 200, 60), (10, 20, 138, 28), (0, 0, 10, 40), (138, 0, 150, 40), (20, 22, 20, 25)] {
        let mut window = all();
        window.close(b);
        let kept: Vec<(i32, i32)> = open(&all()).into_iter().filter(|&(x, z)| !(x >= b.0 && x < b.2 && z >= b.1 && z < b.3)).collect();
        assert_eq!(open(&window), kept, "{b:?}");
    }
    assert_eq!(round((3, 4, 5, 6)), [(2, 3), (3, 3), (4, 3), (5, 3), (5, 4), (5, 5), (5, 6), (4, 6), (3, 6), (2, 6), (2, 5), (2, 4)], "in turn from the north-west corner");
}

/// A made-up battle on ground 96 cells across, cliffs where `cliff` says (and with a `strait` the enemy
/// is over the water, which runs from the south-west to the north-east): a constructor (which puts up a
/// plant for aircraft that carry tanks too, if they are to be had `by_air`), a factory
/// of tanks three cells wide (LAB) and one of tanks five cells wide too (WORKS), a power plant two
/// cells wide and one of twelve, an extractor three cells wide and one of five; and a yard (DOCK) of
/// transports four cells wide, a hovercraft (BARGE) and one on wheels (TRUCK). The ground holds
/// `metal` (a cell).
fn game(cliff: impl Fn(i32, i32) -> bool, metal: f64) -> Sim {
    battle(cliff, metal, false, false)
}

fn battle(cliff: impl Fn(i32, i32) -> bool, metal: f64, strait: bool, by_air: bool) -> Sim {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    const UNITS: [(&str, &str); 14] = [
        ("BUILDER", "Builder=1; WorkerTime=300; BuildDistance=200; CanMove=1; FootprintX=2; FootprintZ=2;"),
        ("LAB", "Builder=1; WorkerTime=30; FootprintX=6; FootprintZ=6;"),
        ("WORKS", "Builder=1; WorkerTime=30; FootprintX=6; FootprintZ=6;"),
        ("TANK", "CanMove=1; Weapon1=GUN; FootprintX=3; FootprintZ=3;"),
        ("HEAVY", "CanMove=1; Weapon1=GUN; FootprintX=5; FootprintZ=5;"),
        ("POWER", "EnergyMake=20; FootprintX=2; FootprintZ=2;"),
        ("BIGPOWER", "EnergyMake=200; FootprintX=12; FootprintZ=12;"),
        ("MINE", "ExtractsMetal=0.001; FootprintX=3; FootprintZ=3;"),
        ("MOHO", "ExtractsMetal=0.003; FootprintX=5; FootprintZ=5;"),
        ("DOCK", "Builder=1; WorkerTime=30; FootprintX=6; FootprintZ=6;"),
        ("BARGE", "CanMove=1; CanHover=1; CanLoad=1; TransportCapacity=5; TransportSize=3; FootprintX=4; FootprintZ=4;"),
        ("TRUCK", "CanMove=1; CanLoad=1; TransportCapacity=5; TransportSize=3; FootprintX=4; FootprintZ=4;"),
        ("AIRPORT", "Builder=1; WorkerTime=30; FootprintX=6; FootprintZ=6;"),
        ("CRANE", "CanMove=1; CanFly=1; CanLoad=1; TransportCapacity=1; TransportSize=3; FootprintX=3; FootprintZ=3;"),
    ];
    let dir = std::env::temp_dir().join(format!("ta-ai-ways-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(dir.join("units")).unwrap();
    std::fs::create_dir_all(dir.join("weapons")).unwrap();
    for (name, keys) in UNITS {
        std::fs::write(dir.join(format!("units/{name}.fbi")), format!("[UNITINFO] {{ UnitName={name}; Objectname={name}; SightDistance=100; MaxDamage=1000; BuildCostMetal=100; MaxVelocity=2; MaxSlope=14; {keys} }}")).unwrap();
    }
    std::fs::write(dir.join("weapons/test.tdf"), "[GUN] { tolerance=65535; range=200; reloadtime=1; weaponvelocity=400; [DAMAGE] { default=10; } }").unwrap();
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let mut data = GameData::load(&vfs);
    std::fs::remove_dir_all(dir).unwrap();
    for (name, options) in [("BUILDER", &["LAB", "WORKS", "POWER", "BIGPOWER", "MINE", "DOCK"][..]), ("LAB", &["TANK"]), ("WORKS", &["TANK", "HEAVY"]), ("DOCK", &["BARGE", "TRUCK"]), ("AIRPORT", &["CRANE"])] {
        let unit = data.unit_id(name).unwrap();
        data.units[unit].build_options = options.iter().map(|s| s.to_string()).collect();
        if by_air && name == "BUILDER" {
            data.units[unit].build_options.push("AIRPORT".into());
        }
    }
    let data = Arc::new(data);
    let types = Arc::new(UnitTypes::compile(&data, &|_| None));
    let n = (CELLS * CELLS) as usize;
    let height = |x: i32, z: i32| if cliff(x, z) { 250 } else if strait { (20 + 5 * (x + z - 136).abs()).min(60) as u8 } else { 60 };
    let heights = (0..n as i32).map(|i| height(i % CELLS, i / CELLS)).collect();
    let map = TntMap { width: CELLS as u32, height: CELLS as u32, sea_level: if strait { 50 } else { 0 }, heights, features: vec![FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let info = MapInfo { schemas: vec![MapSchema { surface_metal: metal, ..Default::default() }], ..Default::default() };
    let players: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(types, data, &map, &info, 0, &players, 7);
    sim.start_spots = vec![FxVec3::from_ints(300, 0, 300), FxVec3::from_ints(1300, 0, 1300)];
    sim.players[0].start = sim.start_spots[0];
    sim.players[1].start = sim.start_spots[1];
    if strait {
        // (With no Commander there our own start would be taken for an enemy's.)
        sim.start_spots.remove(0);
    }
    sim.tick = 10 * MINUTE;
    sim
}

const CELLS: i32 = 96;

/// Ground walled in, some 28 cells across, but for a gap in its south wall eight cells wide: the
/// cells 41 to 48 across, 59 and 60 down.
fn pocket(x: i32, z: i32) -> bool {
    let within = (30..=60).contains(&x) && (30..=60).contains(&z);
    within && (x == 30 || x == 60 || z == 30 || z == 60 && !(41..50).contains(&x))
}

/// Puts one of ours down, its north-west cell given.
fn put(sim: &mut Sim, name: &str, at: (i32, i32)) -> UnitId {
    let t = sim.types.id(name).unwrap();
    let fp = sim.types.get(t).footprint;
    let pos = sim.world.anchor_to_pos((at.0 + fp.0 as i32 / 2, at.1 + fp.1 as i32 / 2), fp);
    sim.spawn_unit(t, 0, pos, 0, true).unwrap()
}

/// The computer player for the first player, the ground noted.
fn brain(sim: &Sim) -> SkirmishAi {
    let mut ai = SkirmishAi::new(0, sim, Difficulty::Normal);
    let s = ai.survey(&w(sim));
    ai.note_ground(&w(sim), &s);
    ai
}

/// Whether a building with its north-west cell there leaves our units their ways.
fn keeps_ways(ai: &SkirmishAi, sim: &Sim, name: &str, at: (i32, i32)) -> bool {
    let t = sim.types.id(name).unwrap();
    let fp = sim.types.get(t).footprint;
    ai.ways_asked(&w(sim), t).is_none_or(|mut search| ai.leaves_ways(&w(sim), &mut search, (at.0 + fp.0 as i32 / 2, at.1 + fp.1 as i32 / 2), fp))
}

/// A building goes into the gap a tank stands behind only where it leaves the tank room to get out;
/// with the tank outside, and nothing behind the gap that wants out, anywhere in it.
#[test]
fn a_building_shuts_none_of_our_units_in() {
    let mut sim = game(pocket, 0.0);
    put(&mut sim, "BUILDER", (20, 75));
    let empty = sim.clone();
    put(&mut sim, "HEAVY", (42, 42));
    let ai = brain(&sim);
    // (Five cells across: with a building two cells wide in the middle of the gap there are three
    // left on either side of it, with one against a wall six on the other.)
    assert!(!keeps_ways(&ai, &sim, "POWER", (44, 59)));
    assert!(!keeps_ways(&ai, &sim, "POWER", (43, 61)), "nor right in front of the gap");
    assert!(keeps_ways(&ai, &sim, "POWER", (41, 59)) && keeps_ways(&ai, &sim, "POWER", (47, 59)));
    assert!(keeps_ways(&ai, &sim, "POWER", (36, 45)) && keeps_ways(&ai, &sim, "POWER", (70, 45)), "in the open, or in a corner behind the gap");
    assert!(!keeps_ways(&ai, &sim, "BIGPOWER", (38, 61)) && keeps_ways(&ai, &sim, "BIGPOWER", (38, 70)));
    // Off for experiments: as before.
    let mut as_before = brain(&sim);
    assert!(as_before.tweak("ways", 0));
    assert!(keeps_ways(&as_before, &sim, "POWER", (44, 59)));

    let mut sim = empty.clone();
    assert!(keeps_ways(&brain(&sim), &sim, "POWER", (44, 59)), "no wide unit yet");
    put(&mut sim, "HEAVY", (70, 42));
    assert!(keeps_ways(&brain(&sim), &sim, "POWER", (44, 59)), "nothing behind the gap");
    // A smaller one, three cells across, has the room beside that power plant; a factory across the
    // whole gap shuts it in like any other.
    let mut sim = empty;
    assert!(keeps_ways(&brain(&sim), &sim, "LAB", (42, 57)));
    put(&mut sim, "TANK", (42, 42));
    let ai = brain(&sim);
    assert!(keeps_ways(&ai, &sim, "POWER", (44, 59)));
    assert!(!keeps_ways(&ai, &sim, "LAB", (42, 57)) && keeps_ways(&ai, &sim, "LAB", (42, 48)));
}

/// A hovercraft that carries others over the sea keeps its way out, where it stands and from the yard
/// that makes it (unless there are aircraft for it, when few hovercraft are made): it has to get there
/// with them. One on wheels is let be, as what it carries gets off; and so is the hovercraft where the
/// tanks get at the enemy by themselves, as they do once the enemy is found on this side of the water.
#[test]
fn a_hovercraft_that_carries_others_keeps_its_way_out() {
    for (strait, by_air) in [(true, false), (true, true), (false, false)] {
        let mut sim = battle(pocket, 0.0, strait, by_air);
        put(&mut sim, "BUILDER", (20, 75));
        for (name, minded) in [("BARGE", strait), ("TRUCK", false)] {
            let mut sim = sim.clone();
            put(&mut sim, name, (42, 42));
            let ai = brain(&sim);
            assert_eq!(keeps_ways(&ai, &sim, "POWER", (44, 59)), !minded, "{name}, {strait}: three cells left on either side");
            assert!(keeps_ways(&ai, &sim, "POWER", (41, 59)), "{name}, {strait}: six on one");
        }
        put(&mut sim, "DOCK", (42, 36));
        let mut ai = brain(&sim);
        assert_eq!(keeps_ways(&ai, &sim, "POWER", (44, 59)), !strait || by_air, "what the yard makes, {strait}, {by_air}");
        for (at, near) in [((1200, 300), true), ((1300, 1300), false)] {
            ai.enemy_bases = vec![FxVec3::from_ints(at.0, 0, at.1)];
            ai.replan(&w(&sim));
            let s = ai.survey(&w(&sim));
            ai.note_ground(&w(&sim), &s);
            assert_eq!(keeps_ways(&ai, &sim, "POWER", (44, 59)), near || !strait || by_air, "the enemy found at {at:?}, {strait}, {by_air}");
        }
        // One that does not get across itself is of no use for that.
        let barge = sim.types.id("BARGE").unwrap();
        ai.crosses[barge] = false;
        ai.ways.replan(&w(&sim), &ai.info, &ai.crosses);
        let s = ai.survey(&w(&sim));
        ai.note_ground(&w(&sim), &s);
        assert!(keeps_ways(&ai, &sim, "POWER", (44, 59)), "{strait}, {by_air}");
    }
}

/// A yard that a hovercraft would not get away from makes none; the same yard with room for it does.
#[test]
fn a_yard_makes_no_hovercraft_that_would_not_get_away() {
    for shut in [false, true] {
        let mut sim = battle(pocket, 0.0, true, false);
        put(&mut sim, "BUILDER", (20, 75));
        let dock = put(&mut sim, "DOCK", (42, 36));
        if shut {
            put(&mut sim, "POWER", (44, 59));
        }
        // (Whom it is to carry.)
        for k in 0..4 {
            put(&mut sim, "TANK", (10 + 4 * k, 66));
        }
        let mut ai = brain(&sim);
        let [barge, heavy] = ["BARGE", "HEAVY"].map(|name| sim.types.id(name).unwrap());
        assert_eq!(ai.floats_away(&w(&sim), w(&sim).unit(dock).unwrap(), barge), !shut);
        assert!(ai.floats_away(&w(&sim), w(&sim).unit(dock).unwrap(), heavy), "not asked of what goes on the ground");
        let (s, mut out) = (ai.survey(&w(&sim)), Vec::new());
        ai.run_factories(&w(&sim), &s, &mut out);
        let made = out.iter().any(|c| matches!(c, ta_ai_api::Command::Produce { factory, type_id, count, .. } if *factory == dock && *type_id == barge && *count > 0));
        assert_eq!(made, !shut, "{out:?}");
    }
}

/// What a factory makes, or will once it is built, keeps its way out from in front of the yard: from
/// a factory standing there, and from one a site was given out for this very think, as buildings
/// given out count as if they stood.
#[test]
fn what_a_factory_makes_keeps_its_way_out() {
    let mut sim = game(pocket, 0.0);
    put(&mut sim, "BUILDER", (20, 75));
    let (works, power) = (sim.types.id("WORKS").unwrap(), sim.types.id("POWER").unwrap());
    let at = |sim: &Sim, x: i32, z: i32, fp| sim.world.anchor_to_pos((x + 1, z + 1), fp);
    let mut ai = brain(&sim);
    assert!(keeps_ways(&ai, &sim, "POWER", (44, 59)));
    let mut plan = Plan::default();
    ai.plan_site(&w(&sim), &mut plan, power, at(&sim, 41, 59, (2, 2)));
    assert!(keeps_ways(&ai, &sim, "POWER", (47, 59)), "nothing wide wants out yet");
    ai.plan_site(&w(&sim), &mut plan, works, sim.world.anchor_to_pos((45, 39), (6, 6)));
    assert!(!keeps_ways(&ai, &sim, "POWER", (47, 59)), "four cells left between the two");
    assert!(keeps_ways(&ai, &sim, "POWER", (36, 45)));
    assert_eq!(plan.reserved.len(), 2);

    let mut standing = sim.clone();
    put(&mut standing, "WORKS", (42, 36));
    assert!(!keeps_ways(&brain(&standing), &standing, "POWER", (44, 59)));
    // One that makes no more than the smaller tank leaves room for the power plant.
    put(&mut sim, "LAB", (42, 36));
    assert!(keeps_ways(&brain(&sim), &sim, "POWER", (44, 59)));
}

/// A factory goes only where the biggest of what it makes gets away from it; with no such place in
/// reach it goes where it can.
#[test]
fn a_factory_goes_where_what_it_makes_gets_away() {
    let mut sim = game(pocket, 0.0);
    let builder = put(&mut sim, "BUILDER", (20, 75));
    let ai = brain(&sim);
    assert!(keeps_ways(&ai, &sim, "LAB", (42, 36)) && keeps_ways(&ai, &sim, "WORKS", (42, 36)));
    // Three cells left on either side of a building in the gap: the smaller tanks pass.
    put(&mut sim, "POWER", (44, 59));
    let ai = brain(&sim);
    assert!(keeps_ways(&ai, &sim, "LAB", (42, 36)) && !keeps_ways(&ai, &sim, "WORKS", (42, 36)));
    assert!(keeps_ways(&ai, &sim, "WORKS", (70, 36)));
    // And with two there, none does.
    let mut sim = game(pocket, 0.0);
    put(&mut sim, "BUILDER", (20, 75));
    put(&mut sim, "POWER", (43, 59));
    put(&mut sim, "POWER", (46, 59));
    let mut ai = brain(&sim);
    assert!(!keeps_ways(&ai, &sim, "LAB", (42, 36)) && keeps_ways(&ai, &sim, "LAB", (70, 36)));
    let inside = |p: FxVec3| (31..59).contains(&(p.x.to_int() / 16)) && (31..58).contains(&(p.z.to_int() / 16));
    let b = w(&sim);
    let lab = sim.types.id("LAB").unwrap();
    let plan = Plan::default();
    let site = ai.place(&b, b.unit(builder).unwrap(), lab, Zone::Ring, 100, &plan);
    assert!(site.is_some_and(|p| !inside(p)), "{site:?}");
    let site = ai.place_where(&b, b.unit(builder).unwrap(), lab, Zone::Ring, 100, &plan, &inside);
    assert!(site.is_some_and(inside), "better there than none: {site:?}");
}

/// A factory lets out all it makes: in a valley whose only gap is too narrow for the bigger of its
/// tanks it goes nowhere while our start is outside; with our start in the valley, whose ground is
/// all that the bigger ones have then, it goes there as long as the smaller ones get out.
#[test]
fn a_factory_lets_out_all_it_makes() {
    // (The gap three cells wide: 41 to 43 across.)
    let valley = |x: i32, z: i32| pocket(x, z) || z == 60 && (45..50).contains(&x);
    let mut sim = game(valley, 0.0);
    put(&mut sim, "BUILDER", (20, 75));
    let ai = brain(&sim);
    assert!(keeps_ways(&ai, &sim, "LAB", (42, 36)) && !keeps_ways(&ai, &sim, "WORKS", (42, 36)));
    assert!(keeps_ways(&ai, &sim, "WORKS", (70, 36)));

    let mut sim = game(valley, 0.0);
    sim.start_spots[0] = FxVec3::from_ints(36 * 16, 0, 48 * 16);
    sim.players[0].start = sim.start_spots[0];
    put(&mut sim, "BUILDER", (36, 48));
    assert!(keeps_ways(&brain(&sim), &sim, "WORKS", (42, 36)));
    put(&mut sim, "POWER", (42, 59));
    assert!(!keeps_ways(&brain(&sim), &sim, "WORKS", (42, 36)), "the smaller ones are shut in");
}

/// A way out is followed past what is looked over at once: a lane as long as that, shut at its far
/// end, is no way out.
#[test]
fn a_long_lane_shut_at_its_ends_is_no_way_out() {
    let mut sim = game(|x, z| (x == 14 || x == 25) && (8..88).contains(&z), 0.0);
    put(&mut sim, "BUILDER", (50, 75));
    let shut = |sim: &mut Sim, z: i32| [15, 18, 21].into_iter().for_each(|x| _ = put(sim, "POWER", (x, z)));
    shut(&mut sim, 9);
    assert!(keeps_ways(&brain(&sim), &sim, "LAB", (17, 25)), "out by its south end, sixty cells off");
    shut(&mut sim, 84);
    let ai = brain(&sim);
    assert!(!keeps_ways(&ai, &sim, "LAB", (17, 25)) && keeps_ways(&ai, &sim, "LAB", (50, 40)));
}

/// On metal ground, where an extractor may stand anywhere, extractors keep the lane between them
/// like any other building, and the way out of a factory.
#[test]
fn extractors_on_metal_ground_keep_the_lane() {
    let mut sim = game(|_, _| false, 255.0);
    put(&mut sim, "BUILDER", (20, 75));
    let ai = brain(&sim);
    let spots: Vec<(i32, i32)> = ai.deposits.iter().map(|d| World::footprint_origin(World::pos_to_anchor(d.pos, (3, 3)), (3, 3))).collect();
    assert!(spots.len() > 50);
    for (k, a) in spots.iter().enumerate() {
        for b in &spots[..k] {
            assert!((a.0 - b.0).abs().max((a.1 - b.1).abs()) >= 3 + LANE, "{a:?} and {b:?}");
        }
    }
    let mine = sim.types.id("MINE").unwrap();
    let spot = ai.deposits.iter().find(|d| d.pos.within_xz(FxVec3::from_ints(800, 0, 800), fx(100))).unwrap().pos;
    let (x, z) = World::footprint_origin(World::pos_to_anchor(spot, (3, 3)), (3, 3));
    assert!(ai.spot_site(&w(&sim), mine, spot).is_some());
    // (An extractor may move a cell either way.)
    let mut beside = sim.clone();
    put(&mut beside, "POWER", (x + 3 + LANE - 2, z));
    assert!(brain(&beside).spot_site(&w(&beside), mine, spot).is_none());
    let mut beside = sim.clone();
    put(&mut beside, "POWER", (x + 3 + LANE - 1, z));
    assert!(brain(&beside).spot_site(&w(&beside), mine, spot).is_some());
}

/// Nor does a better one, wider than the one it takes the place of, shut our units in there.
#[test]
fn a_better_extractor_shuts_none_of_our_units_in() {
    let mut sim = game(pocket, 255.0);
    put(&mut sim, "BUILDER", (20, 75));
    let old = put(&mut sim, "MINE", (44, 59));
    let moho = sim.types.id("MOHO").unwrap();
    let fits = |sim: &Sim| {
        let mut ai = brain(sim);
        ai.deposits[0].pos = sim.unit(old).unwrap().pos;
        ai.room_for_better(&w(sim), moho, 0, old)
    };
    assert!(fits(&sim), "nothing behind the gap");
    // (Three cells are left on either side of the small one, two on either side of the better one.)
    put(&mut sim, "TANK", (42, 42));
    assert!(!fits(&sim));
}
