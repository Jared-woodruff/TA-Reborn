//! Where a unit's water begins and ends, by its own file and its movement class: the mods'
//! amphibians that float (`Floater`) and yet drive on land and along the sea bed, the ships that go
//! ashore (a class with a `MinWaterDepth` under 0) and those that do not; and what their scripts are
//! told on the way. Made-up units on a made-up coast; the last looks at TA's own.

use super::*;

/// Land 30 px over the sea in the west (up to x = 320), falling 4 px a cell to a sea bed 70 px under
/// it in the east (from x = 720): the shore runs at x = 440.
fn coast() -> TntMap {
    let mut map = flat_map();
    map.sea_level = 100;
    for z in 0..64 {
        for x in 0..64 {
            map.heights[z * 64 + x] = (130 - (x as i32 - 20).clamp(0, 25) * 4) as u8;
        }
    }
    map
}

/// The classes and the tags are TA: Escalation's: its Triton and Croc (CROC, 20 px tall), its Monitor,
/// Rancor and Inferno (MONITOR: 15 px of water by its own file, 20 px of land by its class); beside them
/// one whose own file says nothing (WALKER), a ship on a class as TA's (SHIP), a floater of no class
/// (RAFT), a submarine on the walking ships' class (SUB), an amphibious tank as TA has them (CROCK: no
/// `Floater`), and three more with the Croc's tags: a transport on legs (COURIER, a tank by its
/// `TEDClass`), one on tracks (ARK, a ship by its) and a kbot (GIMP). Then TA's Sea Serpent and Total
/// Mayhem's capital ship, which float and say a `WaterLine`, and its submarines, which say none (PIKE,
/// and POSEIDON, which floats `Upright`).
fn shore() -> Sim {
    shore_on(&coast())
}

fn shore_on(map: &TntMap) -> Sim {
    let mover = "CanMove=1; MaxVelocity=4; Acceleration=1; BrakeRate=1; TurnRate=4096; SteeringMode=2; FootprintX=2; FootprintZ=2;";
    let made = |name: &str, keys: &str| unit(name, &format!("{mover} {keys}"));
    let data = data_of(&[
        (
            "gamedata/moveinfo.tdf".into(),
            "[CLASS0] { Name=TANKDH2; FootprintX=2; FootprintZ=2; MaxWaterDepth=255; MaxSlope=16; MaxWaterSlope=32; }
             [CLASS1] { Name=BOATA2; FootprintX=2; FootprintZ=2; MinWaterDepth=-20; MaxSlope=16; MaxWaterSlope=255; }
             [CLASS2] { Name=BOATS2; FootprintX=2; FootprintZ=2; MinWaterDepth=3; MaxSlope=255; }"
                .into(),
        ),
        made("CROC", "Floater=1; Upright=1; Digger=1; MovementClass=TANKDH2; TEDClass=TANK;"),
        made("CROCK", "MaxWaterDepth=255; MaxSlope=12; MovementClass=TANKDH2; TEDClass=TANK;"),
        made("COURIER", "Floater=1; Upright=1; Digger=1; MovementClass=TANKDH2; TEDClass=TANK;"),
        made("ARK", "Floater=1; Upright=1; Digger=1; MovementClass=TANKDH2; TEDClass=SHIP;"),
        made("GIMP", "Floater=1; Upright=1; Digger=1; MovementClass=TANKDH2; TEDClass=KBOT;"),
        made("MONITOR", "Floater=1; Digger=1; MinWaterDepth=15; MovementClass=BOATA2; TEDClass=SHIP;"),
        made("WALKER", "Floater=1; MovementClass=BOATA2; TEDClass=SHIP;"),
        made("SHIP", "Floater=1; MovementClass=BOATS2; TEDClass=SHIP;"),
        made("RAFT", "Floater=1;"),
        made("SUB", "MinWaterDepth=15; WaterLine=10; MovementClass=BOATA2;"),
        made("SERPENT", "Floater=1; WaterLine=3; MinWaterDepth=6; MovementClass=BOATS2;"),
        made("CAPITAL", "Floater=1; WaterLine=1; MinWaterDepth=25; MovementClass=BOATS2;"),
        made("PIKE", "Upright=1; MinWaterDepth=25; MovementClass=BOATS2;"),
        made("POSEIDON", "Floater=1; Upright=1; Digger=1; MinWaterDepth=25; MovementClass=BOATS2;"),
        made("CARRIER", "CanFly=1; TransportCapacity=2; TransportSize=4;"),
    ]);
    let mut sim = sim_on_map(data, 2, map);
    let types = Arc::get_mut(&mut sim.types).unwrap();
    // (Made-up units have no models but these.)
    for (name, height) in [("CROC", 20), ("CROCK", 20), ("POSEIDON", 31)] {
        let kind = types.id(name).unwrap();
        types.types[kind].model = Arc::new(crate::defs::ModelDef { height: Fx::from_int(height), ..Default::default() });
    }
    sim
}

fn put(sim: &mut Sim, name: &str, x: i64) -> UnitId {
    let at = FxVec3::from_ints(x, 0, 300);
    sim.spawn_unit(sim.types.id(name).unwrap(), 0, at, 16384, true).unwrap()
}

/// Sends `id` to `x` and plays until it has got there or given up, `each` tick told of.
fn go(sim: &mut Sim, id: UnitId, x: i64, mut each: impl FnMut(&Sim, &Unit)) {
    sim.give_orders(id, [Order::Move(FxVec3::from_ints(x, 0, 300))]);
    for _ in 0..900 {
        sim.step(&[]);
        let u = sim.unit(id).unwrap();
        each(sim, u);
        if u.orders.is_empty() && u.speed.is_zero() {
            return;
        }
    }
    panic!("still under way to {x}: {:?}", sim.unit(id).unwrap().pos);
}

#[test]
fn what_floats_is_a_ship_unless_its_class_asks_for_no_water() {
    let sim = shore();
    let of = |name: &str| sim.types.by_name(name).unwrap();
    for (name, locomotion, ashore) in [
        ("CROC", Locomotion::Ground, false),
        ("CROCK", Locomotion::Ground, false),
        ("MONITOR", Locomotion::Naval, true),
        ("WALKER", Locomotion::Naval, true),
        ("SHIP", Locomotion::Naval, false),
        ("RAFT", Locomotion::Naval, false),
        ("SUB", Locomotion::Naval, false),
    ] {
        assert_eq!((of(name).locomotion, of(name).goes_ashore), (locomotion, ashore), "{name}");
    }
}

/// A ship that does not float is a submarine, as deep as its `WaterLine` says or else as the water it asks
/// for, wholly under it whatever its height; in no water less deep than its `WaterLine`, or else than its
/// class asks for. What floats rides on the surface, whatever its draft, but where that is all of it (the
/// Sea Serpent and the capital ships were submarines, and Total Mayhem's submarines sailed on the surface).
#[test]
fn a_ship_that_does_not_float_is_a_submarine() {
    let sim = shore();
    let at_sea = FxVec3::from_ints(900, 100, 500);
    for (name, dives, least) in [("SUB", 10, 10), ("PIKE", 25, 3), ("POSEIDON", 25, 3), ("SHIP", 0, 3), ("MONITOR", 0, -20)] {
        let t = sim.types.by_name(name).unwrap();
        assert_eq!((t.locomotion, t.waterline), (Locomotion::Naval, Fx::from_int(dives)), "{name}");
        assert_eq!(sim.submerged_at(t.id, at_sea), dives > 0, "{name}");
        assert_eq!(sim.move_spec(t.id).min_depth, least, "{name}");
    }
    let dives = |name: &str, height: f64| {
        let t = sim.types.by_name(name).unwrap();
        crate::defs::dives_to(&t.def, t.move_class.map(|c| &sim.data.move_classes[c]), height)
    };
    assert_eq!([dives("SERPENT", 36.0), dives("CAPITAL", 60.0), dives("SHIP", 30.0), dives("RAFT", 0.0)], [0.0; 4]);
    assert_eq!([dives("SERPENT", 2.5), dives("SUB", 36.0), dives("PIKE", 14.0), dives("POSEIDON", 31.0)], [3.0, 10.0, 25.0, 35.0]);
}

/// Such a submarine keeps under the water where it is deep enough, and off the sea bed where it is not: as
/// near the beach as its class lets it, it lies on it (its torpedoes would leave from inside the ground).
#[test]
fn a_submarine_lies_on_the_sea_bed_where_the_water_is_less_deep_than_it_runs() {
    let mut sim = shore();
    let pike = put(&mut sim, "PIKE", 900);
    let keel = |sim: &Sim, u: &Unit| (u.pos.y - sim.types.get(u.type_id).waterline, sim.world.height_at(u.pos.x, u.pos.z));
    let u = sim.unit(pike).unwrap();
    assert_eq!((u.pos.y, keel(&sim, u)), (Fx::from_int(100), (Fx::from_int(75), Fx::from_int(30))));
    let (mut shallow, mut deep) = (0, 0);
    go(&mut sim, pike, 460, |sim, u| {
        let (keel, bed) = keel(sim, u);
        assert_eq!(keel, bed.max(Fx::from_int(75)), "at {:?}", u.pos);
        assert!(sim.submerged(u), "at {:?}", u.pos);
        *if bed > Fx::from_int(75) { &mut shallow } else { &mut deep } += 1;
    });
    assert!(shallow > 0 && deep > 0, "{shallow} ticks on the sea bed, {deep} over it");
}

/// One lying on the sea bed with its top out of the water is not under it: the capital submarines are 31 px
/// tall and go where it is 18 deep (here 3). Guns reach it there and it is seen; where the water closes over
/// it they do not, though it still lies on the ground.
#[test]
fn a_submarine_aground_with_its_top_out_of_the_water_is_not_under_it() {
    let mut sim = shore();
    let sub = put(&mut sim, "POSEIDON", 900);
    assert!(sim.submerged(sim.unit(sub).unwrap()), "in the deep");
    let (mut out, mut under) = (0, 0);
    go(&mut sim, sub, 460, |sim, u| {
        let depth = sim.world.depth_at(u.pos.x, u.pos.z);
        assert_eq!(sim.submerged(u), depth > Fx::from_int(31) || u.pos.y <= sim.world.sea_level, "in {depth:?} px of water");
        assert!(sim.in_water(u));
        if sim.submerged(u) { under += 1 } else { out += 1 }
    });
    assert!(out > 0 && under > 0, "{under} ticks under the water, {out} out of it");
    go(&mut sim, sub, 900, |_, _| {});
    assert!(sim.submerged(sim.unit(sub).unwrap()), "in the deep again");
}

/// What another unit pushes, or what makes room for a wreck, stands where it is put as high as it does where
/// it sails by itself: a walking ship its keel's depth in the beach (its script takes what is higher for
/// water, and has it lie down), a submarine on the sea bed and not in it.
#[test]
fn a_ship_that_is_pushed_keeps_its_height() {
    for (name, x) in [("MONITOR", 400), ("PIKE", 500), ("MONITOR", 900), ("PIKE", 900)] {
        let mut sim = shore();
        let pushed = put(&mut sim, name, x);
        let other = put(&mut sim, name, x + 100);
        let stands = |sim: &Sim| {
            let u = sim.unit(pushed).unwrap();
            assert_eq!(u.pos.y, sim.unit_type(u).surface(sim.world.height_at(u.pos.x, u.pos.z), sim.world.sea_level), "{name} at {:?}", u.pos);
            u.pos
        };
        let was = stands(&sim);
        // (On top of it, as nothing gets by sailing: both are pushed apart.)
        sim.unit_mut(other).unwrap().pos = was + FxVec3::from_ints(3, 0, 1);
        for _ in 0..20 {
            sim.resolve_collisions();
            stands(&sim);
        }
        let moved = stands(&sim);
        assert!(moved != was, "{name} was pushed at {x}");
        sim.throw_clear(pushed);
        assert!(stands(&sim) != moved, "{name} was thrown clear at {x}");
    }
}

/// The mods' amphibious tanks say `Upright` for the water: on land they lie on their slope. What walks
/// among them stands upright: a kbot by its class, the rest by their models' legs.
#[test]
fn a_floating_tank_lies_on_its_slope_and_a_floating_walker_stands() {
    let sim = shore();
    let model = |pieces: &[&str]| crate::defs::ModelDef {
        pieces: pieces.iter().map(|&name| crate::defs::PieceDef { name: name.into(), parent: None, offset: FxVec3::ZERO, top: Fx::ZERO }).collect(),
        ..Default::default()
    };
    let stands = |name: &str, pieces: &[&str]| crate::defs::stands_upright(&sim.types.by_name(name).unwrap().def, &model(pieces));
    let hull = ["base", "body", "turret", "barrel"];
    for name in ["CROC", "ARK"] {
        assert!(sim.types.by_name(name).unwrap().def.upright && !stands(name, &hull), "{name}");
    }
    assert!(stands("COURIER", &["base", "body", "Legs", "Leg1-0", "Leg1-1"]) && stands("COURIER", &["base", "lthigh", "lfoot"]));
    assert!(stands("GIMP", &hull) && !stands("CROCK", &hull));
}

/// The mods' amphibious tanks float by their tags, and drive all the same: off the land, down along
/// the sea bed as fast as on it, and up again (they were ships, and never came ashore).
#[test]
fn a_floating_amphibian_drives_along_the_sea_bed_and_ashore() {
    let mut sim = shore();
    let mut took = Vec::new();
    for name in ["CROC", "CROCK"] {
        let tank = put(&mut sim, name, 200);
        let (mut deepest, mut tilted) = (Fx::ZERO, false);
        let started = sim.tick;
        for x in [900, 200] {
            go(&mut sim, tank, x, |sim, u| {
                assert_eq!(u.pos.y, sim.world.height_at(u.pos.x, u.pos.z), "{name} is on the ground at {:?}", u.pos);
                deepest = deepest.max(sim.world.depth_at(u.pos.x, u.pos.z));
                tilted |= u.pitch != 0;
            });
            let at = sim.unit(tank).unwrap().pos;
            assert!((at.x - Fx::from_int(x)).abs() < Fx::from_int(32), "{name} was sent to {x}: {at:?}");
        }
        assert!(deepest > Fx::from_int(60), "{name} went no deeper than {deepest:?}");
        assert!(tilted, "{name} lies on the slope it climbs");
        took.push(sim.tick - started);
        sim.remove_unit(tank);
    }
    assert!(took[0].abs_diff(took[1]) < 30, "there and back in as long as TA's own: {took:?}");
}

/// A ship whose class lets it onto low land goes up the beach as far as that and no farther, over the
/// ground there and tilted with it; back on the water it lies level. Any other ship stays afloat.
#[test]
fn a_ship_goes_ashore_only_as_far_as_its_class_lets_it() {
    for (name, ashore) in [("MONITOR", true), ("WALKER", true), ("SHIP", false), ("RAFT", false), ("SUB", false)] {
        let mut sim = shore();
        let sea = sim.world.sea_level;
        let ship = put(&mut sim, name, 900);
        let (mut highest, mut tilted) = (Fx::MIN, false);
        go(&mut sim, ship, 200, |sim, u| {
            let ground = sim.world.height_at(u.pos.x, u.pos.z);
            let keel = if ashore { crate::defs::KEEL_ASHORE } else { Fx::ZERO };
            assert_eq!(u.pos.y, (ground - keel).max(sea), "{name} is on the water or the ground at {:?}", u.pos);
            highest = highest.max(ground - sea);
            tilted |= u.pitch != 0;
        });
        assert_eq!(tilted, ashore, "{name}");
        if ashore {
            assert!(highest > Fx::from_int(8) && highest <= Fx::from_int(20), "{name} stopped {highest:?} over the sea");
        } else {
            assert!(highest < Fx::ZERO, "{name} came ashore: {highest:?}");
        }
        go(&mut sim, ship, 900, |_, _| {});
        let u = sim.unit(ship).unwrap();
        assert!((u.pos.x - Fx::from_int(900)).abs() < Fx::from_int(32), "{name} put to sea again: {:?}", u.pos);
        assert_eq!((u.pos.y, u.pitch, u.roll), (sea, 0, 0), "{name} lies level on the water");
    }
}

/// The walking ships' scripts look for land under them as TA: Escalation's do, ten times a second: the
/// ground at their base higher than that base. Up the beach, standing on it (on its slope, and on the
/// level above it) and back at sea they are told land and water as it is, so that they come up on their
/// legs once and stay on them.
#[test]
fn a_walking_ships_script_tells_land_from_water() {
    use ta_formats::cob::{CobFunction, CobScript, op};
    // (Rising to the east, so that the whole px a script asks about lies lower than the ship: a sea bed
    // 40 px deep, the shore at x = 320, a shelf 12 px over the sea from 368.)
    let mut map = flat_map();
    map.sea_level = 100;
    for z in 0..64 {
        for x in 0..64 {
            map.heights[z * 64 + x] = (60 + (x as i32 - 10).clamp(0, 13) * 4) as u8;
        }
    }
    let mut sim = shore_on(&map);
    let kind = sim.types.id("MONITOR").unwrap();
    // Look() { static0 = (get GROUND_HEIGHT(get PIECE_XZ(base)) - get PIECE_Y(base)) > 0; }
    let none = |n: usize| [op::PUSH_CONSTANT, 0].repeat(n);
    let mut code = vec![op::PUSH_CONSTANT, 16, op::PUSH_CONSTANT, 7, op::PUSH_CONSTANT, 0];
    code.extend(none(3));
    code.push(op::GET);
    code.extend(none(3));
    code.extend([op::GET, op::PUSH_CONSTANT, 8, op::PUSH_CONSTANT, 0]);
    code.extend(none(3));
    code.extend([op::GET, op::SUB, op::PUSH_CONSTANT, 0, op::SET_GREATER, op::POP_STATIC, 0, op::PUSH_CONSTANT, 0, op::RETURN]);
    let script = CobScript { pieces: vec!["base".into()], static_var_count: 1, functions: vec![CobFunction { name: "Look".into(), offset: 0 }], code, ..Default::default() };
    let t = &mut Arc::get_mut(&mut sim.types).unwrap().types[kind];
    t.model = Arc::new(crate::defs::ModelDef { pieces: vec![crate::defs::PieceDef { name: "base".into(), parent: None, offset: FxVec3::ZERO, top: Fx::ZERO }], ..Default::default() });
    t.model_to_cob = vec![Some(0)];
    t.script = Some(Arc::new(crate::cob::CobProgram::new(script, &["base".into()])));
    let ship = put(&mut sim, "MONITOR", 80);
    let sea = sim.world.sea_level;
    let looks = |sim: &mut Sim| {
        sim.call_script(ship, "Look", &[]);
        let u = sim.unit(ship).unwrap();
        (u.cob.as_ref().unwrap().statics[0] != 0, sim.world.height_at(u.pos.x, u.pos.z) - sea)
    };
    let mut told = vec![looks(&mut sim).0];
    for x in [345, 500, 80] {
        sim.give_orders(ship, [Order::Move(FxVec3::from_ints(x, 0, 300))]);
        for _ in 0..600 {
            sim.step(&[]);
            let (land, height) = looks(&mut sim);
            // (On the very waterline either will do.)
            if height.abs() > Fx::from_int(2) {
                assert_eq!(land, height > Fx::ZERO, "{height:?} over the sea");
                if told.last() != Some(&land) {
                    told.push(land);
                }
            }
        }
        let u = sim.unit(ship).unwrap();
        assert!(u.orders.is_empty() && u.speed.is_zero(), "it has stood still a while at {:?}", u.pos);
    }
    assert_eq!(told, [false, true, false], "at sea, ashore, at sea");
}

/// Ashore a ship is in the open as a tank is: sonar finds it only while it is in the water, and an acid
/// sea does not eat at it.
#[test]
fn a_ship_ashore_is_out_of_the_water() {
    for (x, eaten, seen) in [(900, true, Seen::Radar), (400, false, Seen::Hidden)] {
        let mut sim = shore();
        sim.water_damage = Fx::from_int(10);
        let ship = put(&mut sim, "MONITOR", x);
        for _ in 0..60 {
            sim.step(&[]);
        }
        sim.vision.set_all(1, vision::SONAR);
        let u = sim.unit(ship).unwrap();
        assert_eq!((u.health < Fx::from_int(1000), sim.seen_by(u, 1)), (eaten, seen), "at {x}");
    }
}

/// TA's scripts are told what their unit moves over (`SetSFXoccupy`): land, the shallows, deeper water,
/// wholly under it, and that it is carried. The mods' amphibians hang on the last but one: TA:
/// Escalation's armour themselves there, Total Mayhem's Mammoth fires its torpedoes.
#[test]
fn a_script_is_told_what_its_unit_moves_over() {
    use ta_formats::cob::{Assembler, Function};
    let mut sim = shore();
    let kind = sim.types.id("CROC").unwrap();
    let mut script = Assembler::new(vec!["base".into()]);
    let told = script.static_var();
    let mut heard = Function::new(1);
    heard.push_local(0).pop_static(told).ret(0);
    script.define("SetSFXoccupy", heard);
    let t = &mut Arc::get_mut(&mut sim.types).unwrap().types[kind];
    t.script = Some(Arc::new(crate::cob::CobProgram::new(script.finish(), &[])));
    t.callins.set_sfx_occupy = true;
    let tank = put(&mut sim, "CROC", 200);
    let mut states = Vec::new();
    for x in [900, 200] {
        go(&mut sim, tank, x, |_, u| {
            let now = u.cob.as_ref().unwrap().statics[0];
            if now != 0 && states.last() != Some(&now) {
                states.push(now);
            }
        });
    }
    assert_eq!(states, [4, 1, 2, 3, 2, 1, 4], "down the beach, under the water and back");
    let carrier = put(&mut sim, "CARRIER", 200);
    sim.attach(carrier, tank, None);
    for _ in 0..16 {
        sim.step(&[]);
    }
    assert_eq!(sim.unit(tank).unwrap().cob.as_ref().unwrap().statics[0], 0, "carried");
}

/// TA's own units move as they always have: whatever floats is a ship, none of them goes ashore, and
/// none of its tanks says `Upright`. Its ships float but for its submarines, which say how deep they run.
#[test]
fn tas_own_floaters_are_all_ships() {
    let Some((_, types)) = super::air_original::original() else { eprintln!("TA install not found; skipping"); return };
    let mut ships = 0;
    for t in types.types.iter().filter(|t| t.locomotion != Locomotion::Static) {
        assert!(!t.def.floater || t.locomotion == Locomotion::Naval, "{}: {:?}", t.name, t.locomotion);
        assert!(!t.goes_ashore, "{}", t.name);
        assert_eq!(t.stands_upright, t.def.upright, "{}", t.name);
        if t.locomotion == Locomotion::Naval {
            assert_eq!(t.waterline, Fx::from_f64(if t.def.floater { 0.0 } else { t.def.water_line }), "{}", t.name);
            assert_eq!(t.waterline.is_zero(), t.def.floater, "{}", t.name);
        }
        ships += t.def.floater as usize;
    }
    assert!(ships >= 16, "TA's ships: {ships}");
}
