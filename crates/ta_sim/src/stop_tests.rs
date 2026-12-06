//! A unit told to stop slows at its brake rate (`BrakeRate`) along the way it faces, as TA's did,
//! and stays where it comes to rest: tanks, kbots, amphibians, hovercraft, ships and submarines.

use super::*;

/// Land in the west (150 high), a sea 100 deep in the east (sea level 120, its bed at 20). Each
/// kind brakes slowly enough to roll a good way: a tank from 3 px a tick at 0.05 a tick rolls
/// about 90 px.
fn field() -> Sim {
    let data = data_of(&[
        unit("TANK", "CanMove=1; MaxVelocity=3; Acceleration=0.1; BrakeRate=0.05; TurnRate=400; SteeringMode=1; MaxSlope=12; MaxWaterDepth=0; FootprintX=2; FootprintZ=2;"),
        unit("KBOT", "CanMove=1; MaxVelocity=2; Acceleration=0.25; BrakeRate=0.125; TurnRate=1200; SteeringMode=2; MaxSlope=20; MaxWaterDepth=20; FootprintX=2; FootprintZ=2; Upright=1;"),
        unit("AMPHIB", "CanMove=1; MaxVelocity=2; Acceleration=0.1; BrakeRate=0.04; TurnRate=400; SteeringMode=1; MaxSlope=12; MaxWaterDepth=255; FootprintX=2; FootprintZ=2;"),
        unit("HOVER", "CanMove=1; CanHover=1; MaxVelocity=3; Acceleration=0.1; BrakeRate=0.03; TurnRate=400; SteeringMode=1; MaxSlope=12; FootprintX=2; FootprintZ=2;"),
        unit("BOAT", "CanMove=1; Floater=1; MinWaterDepth=10; MaxVelocity=3; Acceleration=0.1; BrakeRate=0.04; TurnRate=300; SteeringMode=1; FootprintX=3; FootprintZ=3;"),
        unit("SUB", "CanMove=1; Floater=1; MinWaterDepth=20; WaterLine=30; MaxVelocity=2.5; Acceleration=0.1; BrakeRate=0.05; TurnRate=300; SteeringMode=1; FootprintX=3; FootprintZ=3;"),
    ]);
    let mut map = flat_map();
    map.sea_level = 120;
    for z in 0..64 {
        for x in 0..64 {
            map.heights[z * 64 + x] = if x < 32 { 150 } else { 20 };
        }
    }
    let mut sim = sim_on_map(data, 1, &map);
    sim.los_enabled = false;
    sim
}

fn order(sim: &mut Sim, id: UnitId, order: Order) {
    sim.step(&[Command::Order { player: 0, units: vec![id], order, queue: false }]);
}

/// A unit set going north (heading 0, +z) to full speed: where it stands, its speed and heading.
fn at_full_speed(sim: &mut Sim, name: &str, x: i64) -> UnitId {
    let id = sim.spawn_unit(sim.types.id(name).unwrap(), 0, FxVec3::from_ints(x, 0, 120), 0, true).unwrap();
    order(sim, id, Order::Move(FxVec3::from_ints(x, 0, 980)));
    let top = sim.unit_type(sim.unit(id).unwrap()).max_speed;
    for _ in 0..300 {
        if sim.unit(id).unwrap().speed == top {
            break;
        }
        sim.step(&[]);
    }
    let u = sim.unit(id).unwrap();
    assert_eq!(u.speed, top, "{name} reaches its top speed");
    assert_eq!(u.heading, 0, "{name} goes straight on");
    id
}

#[test]
fn a_stopped_unit_slows_at_its_brake_rate_along_its_heading_and_stays_where_it_comes_to_rest() {
    for (name, x) in [("TANK", 200), ("KBOT", 300), ("AMPHIB", 800), ("HOVER", 700), ("BOAT", 900), ("SUB", 600)] {
        let mut sim = field();
        let id = at_full_speed(&mut sim, name, x);
        let (brake, top) = {
            let t = sim.unit_type(sim.unit(id).unwrap());
            (t.brake, t.max_speed)
        };
        let start = sim.unit(id).unwrap().pos;
        order(&mut sim, id, Order::Stop);
        // Tick by tick: the speed falls by the brake rate, and the unit goes on that far along
        // the way it faces, until it is at rest.
        let (mut speed, mut last, mut ticks) = (top, start, 0);
        loop {
            let u = sim.unit(id).unwrap();
            speed = speed.approach(Fx::ZERO, brake);
            assert_eq!(u.speed, speed, "{name}: the speed lost each tick is the brake rate (tick {ticks})");
            assert_eq!(u.heading, 0, "{name}: it keeps its heading as it slows");
            assert!(u.path_goal.is_none() && u.orders.is_empty(), "{name}: it has nowhere to go");
            let step = u.pos - last;
            assert!((step.length_xz() - speed).abs() <= Fx::from_ratio(1, 256), "{name}: it rolls on at its speed, {:?} for {:?} (tick {ticks})", step.length_xz(), speed);
            assert!(step.x.is_zero() && step.z >= Fx::ZERO, "{name}: straight on, never back: {step:?}");
            last = u.pos;
            ticks += 1;
            if speed.is_zero() {
                break;
            }
            assert!(ticks < 200, "{name} comes to rest");
            sim.step(&[]);
        }
        let rolled = (last - start).length_xz();
        let expected = {
            // (Its speed after each tick, summed.)
            let (mut v, mut d) = (top, Fx::ZERO);
            while v > Fx::ZERO {
                v = v.approach(Fx::ZERO, brake);
                d += v;
            }
            d
        };
        assert!((rolled - expected).abs() <= Fx::ONE, "{name} rolls {rolled:?} px, not {expected:?}");
        assert!(rolled > Fx::from_int(10), "{name} rolls on, not stopping dead: {rolled:?} px");
        // At rest it stays there, its script told it stopped.
        assert!(!sim.unit(id).unwrap().moving, "{name}: StopMoving once at rest");
        for _ in 0..90 {
            sim.step(&[]);
        }
        let u = sim.unit(id).unwrap();
        assert_eq!((u.pos.x, u.pos.z, u.heading), (last.x, last.z, 0), "{name} stays where it came to rest, not turning back");
        assert!(u.speed.is_zero() && !u.moving);
        println!("{name}: {top:?} px a tick, brake {brake:?}: rolled {rolled:?} px in {ticks} ticks");
    }
}

/// Rolling to a stop, a unit stops at what lies in its way (a wall of rocks across it), not
/// through it.
#[test]
fn a_stopped_unit_rolls_no_further_than_what_is_in_its_way() {
    let mut sim = field();
    let id = at_full_speed(&mut sim, "TANK", 200);
    let t = sim.unit_type(sim.unit(id).unwrap()).clone();
    let spec = sim.move_spec(t.id);
    // A wall of rocks across its way, 40 px ahead of its front (it would roll about 90).
    let front = sim.unit(id).unwrap().pos.z + Fx::from_int(t.footprint.1 as i64 * 8);
    let row = ((front + Fx::from_int(40)).to_int() / 16) as i32;
    for x in 0..32 {
        sim.world.occupy(Occupant::Feature(900), (x, row), (1, 1), &[]);
    }
    order(&mut sim, id, Order::Stop);
    for _ in 0..120 {
        sim.step(&[]);
        let u = sim.unit(id).unwrap();
        assert!(sim.world.passable(&spec, World::pos_to_anchor(u.pos, t.footprint), None), "never onto the rocks: {:?}", u.pos);
    }
    let u = sim.unit(id).unwrap();
    assert!(u.speed.is_zero() && !u.moving, "at rest against the rocks");
    // (Its cells as the grid has them, the rocks' row not among them.)
    let (_, z0) = World::footprint_origin(World::pos_to_anchor(u.pos, t.footprint), t.footprint);
    assert!(z0 + t.footprint.1 as i32 <= row, "short of the rocks: {:?}", u.pos);
    assert!(u.pos.z > front - Fx::from_int(t.footprint.1 as i64 * 8) + Fx::from_int(20), "but rolled up to them: {:?}", u.pos);
    assert!(u.pos.z < front - Fx::from_int(t.footprint.1 as i64 * 8) + Fx::from_int(60), "not the whole way it would have rolled: {:?}", u.pos);
}
