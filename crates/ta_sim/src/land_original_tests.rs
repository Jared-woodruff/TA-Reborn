//! Original vehicles, kbots, amphibians and hovercraft use their authored motion/scripts.

use super::*;
use super::air_original::{field, original};

#[test]
fn original_dguns_hit_a_line_of_units_when_aimed_at_ground() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    for name in ["ARMCOM", "CORCOM"] {
        for ground in [false, true] {
            let mut sim = field(data, types, false);
            let commander = sim.spawn_unit(types.id(name).unwrap(), 0, FxVec3::from_ints(400, 60, 600), 16384, true).unwrap();
            let targets: Vec<_> = [90, 140, 190].into_iter().map(|dx| {
                sim.spawn_unit(types.id("CORTHUD").unwrap(), 0, FxVec3::from_ints(400 + dx, 60, 600), 0, true).unwrap()
            }).collect();
            for id in std::iter::once(commander).chain(targets.iter().copied()) { sim.unit_mut(id).unwrap().fire_state = 0; }
            let weapon = types.get(types.id(name).unwrap()).weapons.iter().flatten().copied().find(|&w| sim.weapon_types.get(w).command_fire).unwrap();
            let target = if ground { Target::Ground(sim.unit(*targets.last().unwrap()).unwrap().pos) } else { Target::Unit(targets[0]) };
            sim.give_orders(commander, [Order::ManualFire(target)]);
            let mut shots = 0;
            for _ in 0..180 {
                sim.step(&[]);
                for event in sim.take_events() {
                    if matches!(event, SimEvent::WeaponFired { weapon: w, .. } if w == weapon) { shots += 1; }
                }
            }
            let alive: Vec<_> = targets.iter().map(|&id| sim.unit(id).is_some_and(|u| !u.dead)).collect();
            println!("{name} ground={ground}: shots={shots}, alive={alive:?}");
            assert_eq!(shots, 1);
            assert!(alive.iter().all(|&a| !a), "{name} ground={ground}: a D-gun must pierce the line, alive={alive:?}");
        }
    }
}

#[test]
fn original_dguns_run_along_the_ground_past_their_aim_and_spare_the_commanders_side() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let thud = types.id("CORTHUD").unwrap();
    for name in ["ARMCOM", "CORCOM"] {
        let mut sim = field(data, types, false);
        let commander = sim.spawn_unit(types.id(name).unwrap(), 0, FxVec3::from_ints(400, 60, 600), 16384, true).unwrap();
        // Aimed at the ground 120 px east, a shot that kept its way down went under everything past
        // there; it runs on to the end of its range, 240 px, and no farther. A builder beside the Commander, on the side of its gun, is out of the way.
        let line: Vec<_> = [100, 150, 200, 240, 330].into_iter().map(|dx| sim.spawn_unit(thud, 0, FxVec3::from_ints(400 + dx, 60, 600), 0, true).unwrap()).collect();
        let builder = sim.spawn_unit(thud, 0, FxVec3::from_ints(400, 60, 636), 0, true).unwrap();
        for id in [commander, builder].into_iter().chain(line.iter().copied()) { sim.unit_mut(id).unwrap().fire_state = 0; }
        let weapon = types.get(types.id(name).unwrap()).weapons.iter().flatten().copied().find(|&w| sim.weapon_types.get(w).command_fire).unwrap();
        sim.give_orders(commander, [Order::ManualFire(Target::Ground(FxVec3::from_ints(520, 60, 600)))]);
        let mut shots = 0;
        for _ in 0..200 {
            sim.step(&[]);
            for event in sim.take_events() {
                if matches!(event, SimEvent::WeaponFired { weapon: w, .. } if w == weapon) { shots += 1; }
            }
        }
        let alive: Vec<_> = line.iter().map(|&id| sim.unit(id).is_some_and(|u| !u.dead)).collect();
        assert_eq!(shots, 1);
        assert_eq!(alive, [false, false, false, false, true], "{name}: the shot runs on along the ground to its range");
        assert!(sim.unit(builder).is_some_and(|u| !u.dead), "{name}: the builder beside the Commander");
    }
}

/// An enemy's shot hits a Galactic Gate exactly where the gate is drawn, front and side, facing any
/// way: through the open air beside, over and in it, it flies on. A friend's shot passes, but for one
/// fired by hand, which hits as an enemy's.
#[test]
fn shots_hit_the_galactic_gates_where_they_are_drawn() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let laser = data.weapon_id("ARM_LIGHTLASER").unwrap();
    let map = ta_formats::tnt::TntMap { width: 128, height: 128, sea_level: 0, heights: vec![60; 128 * 128], features: vec![ta_formats::tnt::FEATURE_NONE; 128 * 128], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let players = ["ARM", "CORE"].map(|side| PlayerSetup { side: side.into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false });
    for name in ["ARMGATE", "CORGATE"] {
        let (gate, shooter) = (types.id(name).unwrap(), types.id("CORAK").unwrap());
        // Its faces as they stand, flattened as seen from the front and from the side: what is drawn.
        let model = &types.get(gate).model;
        let mut rest: Vec<FxVec3> = Vec::new();
        for p in &model.pieces { rest.push(p.parent.map_or(FxVec3::ZERO, |q| rest[q]) + p.offset); }
        let faces: Vec<[FxVec3; 3]> = model.shells.iter().flat_map(|s| s.faces.iter().map(|f| f.map(|v| v + rest[s.piece]))).collect();
        // (How far, px, inside the nearest face's outline: under 0, outside them all.)
        let inside = |across: f64, up: f64, side: bool| {
            faces.iter().map(|f| {
                let p = f.map(|v| (if side { v.z.to_f64() } else { v.x.to_f64() }, v.y.to_f64()));
                let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
                if area.abs() < 1e-6 { return f64::MIN; }
                (0..3).map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % 3]);
                    ((b.0 - a.0) * (up - a.1) - (b.1 - a.1) * (across - a.0)) * area.signum() / (b.0 - a.0).hypot(b.1 - a.1).max(1e-9)
                }).fold(f64::MAX, f64::min)
            }).fold(f64::MIN, f64::max)
        };
        let mut told = [0, 0];
        for (heading, owner, side, by_hand) in [(0, 0u8, false, false), (16384, 0, true, false), (9000, 0, false, false), (0, 1, false, false), (0, 1, false, true), (16384, 1, true, true)] {
            let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
            let target = sim.spawn_unit(gate, 1, FxVec3::from_ints(600, 60, 600), heading, true).unwrap();
            let gun = sim.spawn_unit(shooter, owner, FxVec3::from_ints(200, 60, 200), 0, true).unwrap();
            sim.step(&[]);
            let at = sim.unit(target).unwrap().pos;
            for across in (-37..=37).step_by(4) {
                for up in (3..=45).step_by(4) {
                    let there = inside(across as f64, up as f64, side);
                    // (Within a hair of an outline, either.)
                    if there.abs() < 0.05 { continue; }
                    let turn = |v: FxVec3| crate::fixed::rotate_y(v, heading);
                    let (from, vel) = if side { (FxVec3::from_ints(100, up, across), FxVec3::from_ints(-20, 0, 0)) } else { (FxVec3::from_ints(across, up, 100), FxVec3::from_ints(0, 0, -20)) };
                    let (pos, vel) = (at + turn(from), turn(vel));
                    let full = sim.unit(target).unwrap().max_health(types.get(gate));
                    sim.unit_mut(target).unwrap().health = full;
                    sim.projectiles.push(crate::Projectile { id: 1, weapon: laser, owner: gun, owner_player: owner, pos, prev_pos: pos, vel, target: None, target_pos: at, age: 0, ttl: 12, hits: Vec::new(), dead: false, own_way: false, within: None, by_hand });
                    for _ in 0..14 { sim.step(&[]); }
                    let hit = sim.unit(target).unwrap().health < full;
                    assert_eq!(hit, there > 0.0 && (owner == 0 || by_hand), "{name}: {across} across, {up} up, facing {heading}, player {owner}'s, {there:.2} px in");
                    told[usize::from(hit)] += 1;
                }
            }
        }
        assert!(told[0] > 100 && told[1] > 100, "{name}: {told:?}");
    }
}

/// Driven from the first-person view, a unit's shots hit whatever they are aimed at: its own side's
/// buildings and units as the enemy's. Ordered to fire, its side's laser still passes through both.
#[test]
fn shots_fired_by_hand_hit_friend_and_enemy_alike() {
    use crate::unit::DirectInput;
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let map = ta_formats::tnt::TntMap { width: 128, height: 128, sea_level: 0, heights: vec![60; 128 * 128], features: vec![ta_formats::tnt::FEATURE_NONE; 128 * 128], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let players = ["ARM", "CORE"].map(|side| PlayerSetup { side: side.into(), color: 0, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false });
    // (Lasers, a machine gun, a cannon's shells, a flame.)
    for shooter in ["CORAK", "ARMCOM", "ARMPW", "ARMSTUMP", "CORPYRO"] {
        for name in ["ARMGATE", "CORGATE", "ARMSOLAR", "CORREAP"] {
            for owner in [0u8, 1] {
                // (The sight on its middle, and near its top, the ground beyond far off: the gun beside
                // the eye must still come onto what the sight is on.)
                for (by_hand, up) in [(true, 4), (true, 7), (false, 4)] {
                    let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
                    let gun = sim.spawn_unit(types.id(shooter).unwrap(), 0, FxVec3::from_ints(600, 60, 600), 0, true).unwrap();
                    let target = sim.spawn_unit(types.id(name).unwrap(), owner, FxVec3::from_ints(600, 60, 690), 0, true).unwrap();
                    for id in [gun, target] { sim.unit_mut(id).unwrap().fire_state = 0; }
                    sim.step(&[]);
                    let full = sim.unit(target).unwrap().health;
                    // (Past it, at the ground beyond, as an order; or the sight on it, from the
                    // player's eye.)
                    let (at, eye) = (sim.unit(gun).unwrap().pos, types.get(types.id(shooter).unwrap()).model.height);
                    let sight = sim.unit(target).unwrap().pos + FxVec3::new(Fx::ZERO, types.get(types.id(name).unwrap()).model.height * up / 8 - eye, Fx::ZERO) - at;
                    let (heading, pitch, eye) = (crate::fixed::heading_of(sight), crate::fixed::atan2(sight.y, sight.length_xz()), (eye * 4).to_int() as i32);
                    if !by_hand {
                        sim.step(&[Command::Order { player: 0, units: vec![gun], order: Order::Attack(Target::Ground(FxVec3::from_ints(600, 60, 760))), queue: false }]);
                    }
                    for tick in 0..240 {
                        let input = DirectInput { throttle: 0, turn: 0, course: None, heading, pitch, fire: tick % 10 < 5, alt: Default::default(), eye: Some(eye) };
                        let drive = Command::DirectControl { player: 0, unit: gun, input: Some(input) };
                        sim.step(if by_hand { std::slice::from_ref(&drive) } else { &[] });
                    }
                    let hurt = sim.unit(target).is_none_or(|u| u.health < full);
                    let laser = ["CORAK", "ARMCOM"].contains(&shooter);
                    if by_hand {
                        assert!(hurt, "{shooter} by hand at player {owner}'s {name}, {up}/8 up");
                        // (Unless what it shot blew up beside it.)
                        assert!(sim.unit(target).is_none() || sim.unit(gun).is_some_and(|u| u.health == u.max_health(types.get(u.type_id))), "{shooter} unhurt by its own");
                    } else if owner == 0 && laser {
                        assert!(!hurt, "{shooter} ordered to fire past its own {name}");
                    }
                }
            }
        }
    }
}

/// A shot fired at a building hits it, from any side, level or coming down, gaps in its model or not:
/// a gun aims at its middle.
#[test]
fn shots_at_the_middle_of_any_building_hit_it() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let laser = data.weapon_id("ARM_LIGHTLASER").unwrap();
    let mut sim = field(data, types, false);
    let mut tried = 0;
    for t in types.types.iter().filter(|t| t.locomotion == Locomotion::Static && t.waterline.is_zero() && !t.def.is_feature) {
        let Some(id) = sim.spawn_unit(t.id, 0, FxVec3::from_ints(600, 60, 600), 0, true) else { continue };
        let u = sim.unit(id).unwrap();
        let (centre, radius) = crate::combat::hit_sphere(u, &sim);
        for k in 0..16 {
            for down in [0, 5, 20] {
                let vel = crate::fixed::rotate_y(FxVec3::from_ints(0, -down, 20), k * 4096);
                let mut p = crate::Projectile { id: 1, weapon: laser, owner: id, owner_player: 1, pos: centre - vel.scale(Fx::from_int(8)), prev_pos: centre, vel, target: Some(Target::Unit(id)), target_pos: centre, age: 0, ttl: 30, hits: Vec::new(), dead: false, own_way: false, within: None, by_hand: false };
                let hit = (0..12).any(|_| {
                    p.prev_pos = p.pos;
                    p.pos += p.vel;
                    crate::combat::building_entry(&p, u, &sim, centre, radius).is_some()
                });
                assert!(hit, "{}: from {k}/16 round, {down} down", t.name);
                tried += 1;
            }
        }
        sim.units[id.slot as usize] = None;
    }
    assert!(tried > 3000, "{tried}");
}

/// A stray shot fired at a building, passing within its sphere beside its middle, hits it all the
/// same: TA's mobile artillery scatters its shells about the slender towers it is for. Not one over
/// its roof, though, nor one fired at something else: that meets the model or flies on.
#[test]
fn stray_shots_at_a_building_hit_it_below_its_roof() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let laser = data.weapon_id("ARM_LIGHTLASER").unwrap();
    let mut sim = field(data, types, false);
    let (mut beside, mut over, mut passed) = (0, 0, Vec::new());
    for t in types.types.iter().filter(|t| t.locomotion == Locomotion::Static && t.waterline.is_zero() && !t.def.is_feature && !t.model.shells.is_empty()) {
        let Some(id) = sim.spawn_unit(t.id, 0, FxVec3::from_ints(600, 60, 600), 0, true) else { continue };
        let u = sim.unit(id).unwrap();
        let (centre, radius) = crate::combat::hit_sphere(u, &sim);
        // (Level, `off` its middle, from `k` sixteenths round.)
        let hits = |k: i32, off: FxVec3, target: Option<Target>| {
            let turn = |v: FxVec3| crate::fixed::rotate_y(v, k * 4096);
            let vel = turn(FxVec3::from_ints(0, 0, 20));
            let pos = centre + turn(off) - vel.scale(Fx::from_int(8));
            let mut p = crate::Projectile { id: 1, weapon: laser, owner: id, owner_player: 1, pos, prev_pos: pos, vel, target, target_pos: centre, age: 0, ttl: 30, hits: Vec::new(), dead: false, own_way: false, within: None, by_hand: false };
            (0..16).any(|_| {
                p.prev_pos = p.pos;
                p.pos += p.vel;
                crate::combat::building_entry(&p, u, &sim, centre, radius).is_some()
            })
        };
        let side = FxVec3::new(radius * 9 / 10, Fx::ZERO, Fx::ZERO);
        // (Half way from its roof to the top of its sphere.)
        let roof = u.model_pos(t).y + t.model.height.max(Fx::from_int(8)) - centre.y;
        let above = FxVec3::new(Fx::ZERO, (roof + radius) / 2, Fx::ZERO);
        for k in 0..16 {
            assert!(hits(k, side, Some(Target::Unit(id))), "{}: beside it, from {k}/16 round", t.name);
            beside += 1;
            if !hits(k, side, None) { passed.push(t.name.as_str()); }
            if roof < radius && above.y > radius / 2 {
                assert!(!hits(k, above, Some(Target::Unit(id))), "{}: over its roof, from {k}/16 round", t.name);
                over += 1;
            }
        }
        sim.units[id.slot as usize] = None;
    }
    assert!(beside > 1000 && over > 300, "{beside} beside, {over} over");
    // (The towers' models are far narrower than their spheres.)
    assert!(["ARMLLT", "CORLLT"].iter().all(|n| passed.contains(n)), "{passed:?}");
}

/// TA's units come apart in the times of the table in Core Prime's guide (`sim/work_times.rs`), which
/// counts whole bites of sixteen ticks.
#[test]
fn original_units_are_reclaimed_in_the_guides_times() {
    use crate::sim::work_times::{PULSE_TICKS, reclaim_pulse};
    let Some((_, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    for (name, commander, constructor) in [("ARMPW", 2.1, 7.5), ("ARMSOLAR", 5.3, 21.9), ("ARMBULL", 17.1, 62.4)] {
        let t = types.by_name(name).unwrap();
        for (builder, expected) in [("ARMCOM", commander), ("ARMCK", constructor)] {
            let pulse = reclaim_pulse(types.by_name(builder).unwrap().work_rate, t.max_health, t.cost_metal, 0);
            let bites = (t.max_health.0 as u64).div_ceil(pulse.0 as u64);
            let seconds = (bites * PULSE_TICKS) as f64 / 30.0;
            assert!((seconds - expected).abs() <= 0.55, "{name} by {builder}: {seconds:.1} s, {expected} in the guide");
        }
    }
}

#[test]
fn original_commanders_capture_the_galactic_gate_in_half_a_minute() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let (Some(commander), Some(gate)) = (types.id("ARMCOM"), types.id("CORGATE")) else { return };
    let map = ta_formats::tnt::TntMap { width: 128, height: 128, sea_level: 0, heights: vec![60; 128 * 128], features: vec![ta_formats::tnt::FEATURE_NONE; 128 * 128], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let players = [
        PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false },
        PlayerSetup { side: "CORE".into(), color: 1, start: FxVec3::from_ints(1500, 60, 1500), metal: Fx::ZERO, energy: Fx::ZERO, ai: false },
    ];
    let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
    let com = sim.spawn_unit(commander, 0, FxVec3::from_ints(400, 60, 600), 16384, true).unwrap();
    let target = sim.spawn_unit(gate, 1, FxVec3::from_ints(520, 60, 600), 0, true).unwrap();
    sim.unit_mut(com).unwrap().fire_state = 0;
    // Its file gives it 197,485 metal and 1,982,431 energy: four times that took 51 minutes.
    sim.give_orders(com, [Order::Capture(target)]);
    let mut ticks = 0;
    while ticks < 30 * 300 && sim.unit(target).is_some_and(|u| u.owner == 1) {
        sim.step(&[]);
        ticks += 1;
    }
    assert_eq!(sim.unit(target).map(|u| u.owner), Some(0), "captured within five minutes");
    let seconds = ticks as f64 / 30.0;
    assert!((30.0..35.0).contains(&seconds), "half a minute of work and the walk up, not {seconds:.1} s");
}

#[test]
fn original_land_units_move_stop_and_reverse_direction() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let mut checked = 0;
    for t in types.types.iter().filter(|t| matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover)) {
        let mut sim = field(data, types, false);
        let unit = sim.spawn_unit(t.id, 0, FxVec3::from_ints(400, 60, 600), 16384, true).unwrap();
        sim.unit_mut(unit).unwrap().fire_state = 0;
        for x in [1000, 400] {
            let goal = FxVec3::from_ints(x, 60, 600);
            sim.give_orders(unit, [Order::Move(goal)]);
            for _ in 0..2400 {
                sim.step(&[]);
                if sim.unit(unit).unwrap().orders.is_empty() { break; }
            }
            for _ in 0..120 { sim.step(&[]); }
            let u = sim.unit(unit).unwrap();
            assert!(u.orders.is_empty() && u.path_goal.is_none() && u.pos.within_xz(goal, t.radius * 3 + Fx::from_int(24)), "{} failed its Move to {x}: {:?}, {:?}, {:?}", t.name, u.pos, u.path_goal, u.orders);
            assert!(u.speed.is_zero() && !u.moving, "{} must stop its motion/script after arrival", t.name);
            assert!(sim.world.terrain_passable(&sim.move_spec(t.id), World::pos_to_anchor(u.pos, t.footprint)));
        }
        checked += 1;
    }
    assert!(checked >= 40, "expected the original land roster, checked {checked}");
    println!("{checked} original land units moved, stopped and reversed direction");
}

/// Driven past an enemy under its sight, its trigger held, every original land unit with a turret
/// goes on firing as it does standing, its own script aiming it.
#[test]
fn original_land_units_driven_past_an_enemy_go_on_firing() {
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let map = ta_formats::tnt::TntMap { width: 128, height: 128, sea_level: 0, heights: vec![60; 128 * 128], features: vec![ta_formats::tnt::FEATURE_NONE; 128 * 128], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
    let players = ["ARM", "CORE"].map(|side| PlayerSetup { side: side.into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false });
    let (mut checked, mut held) = (0, Vec::new());
    for t in types.types.iter().filter(|t| matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover) && t.max_speed > Fx::ZERO) {
        let mut fired = [0; 2];
        let mut reload = 0;
        for (moving, fired) in fired.iter_mut().enumerate() {
            let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
            sim.los_enabled = false;
            let Some(w) = t.weapons[0].map(|w| sim.weapon_types.get(w).clone()) else { break };
            if !w.def.turret || !w.hits_ground || w.water || w.command_fire || w.def.stockpile || w.def.interceptor || w.range < Fx::from_int(150) { break; }
            reload = w.reload_ticks;
            let unit = sim.spawn_unit(t.id, 0, FxVec3::from_ints(400, 60, 600), 16384, true).unwrap();
            let enemy = sim.spawn_unit(types.id("CORTHUD").unwrap(), 1, FxVec3::from_ints(500, 60, 700), 0, true).unwrap();
            sim.unit_mut(enemy).unwrap().fire_state = 0;
            for tick in 0..240 {
                // (No shot of theirs kills it.)
                sim.unit_mut(enemy).unwrap().health = Fx::from_int(1_000_000);
                sim.players[0].economy.energy = Fx::from_int(5_000);
                // (Never out of reach: it stands a little ahead and to the side, keeping pace but
                // for a sway to and fro.)
                let at = sim.unit(unit).unwrap().pos;
                let sway = if moving == 1 { (tick as i64 % 120 - 60).abs() - 30 } else { 0 };
                sim.unit_mut(enemy).unwrap().pos = at + FxVec3::from_ints(60 + sway, 0, 110);
                let u = sim.unit(unit).unwrap();
                let from = u.model_pos(t) + FxVec3::new(Fx::ZERO, t.model.height / 2, Fx::ZERO);
                let to = sim.target_point(Target::Unit(enemy)).unwrap() - from;
                let input = crate::DirectInput { throttle: moving as i8 * 100, turn: 0, course: None, heading: crate::fixed::heading_of(to), pitch: atan2(to.y, to.length_xz()), fire: true, alt: crate::AltTrigger::Off, eye: None };
                sim.step(&[Command::DirectControl { player: 0, unit, input: Some(input) }]);
                *fired += sim.take_events().iter().filter(|e| matches!(e, SimEvent::WeaponFired { unit: u, weapon, .. } if *u == unit && *weapon == w.id)).count();
            }
        }
        if fired[0] < 3 { continue; }
        checked += 1;
        println!("{}: reload {reload}, {fired:?} shots standing and moving", t.name);
        if fired[1] * 4 < fired[0] * 3 { held.push((t.name.clone(), fired)); }
    }
    println!("{checked} units, held their fire: {held:?}");
    assert!(checked > 0 && held.is_empty(), "held their fire on the move: {held:?}");
}

/// The second trigger with the original units' own scripts: each Commander charges its D-gun and
/// fires it once on the enemy under its sight, standing and on the move, its laser's trigger held
/// meanwhile or not; every other land unit and ship with more than one weapon fires each by one of
/// the two triggers alone: the Krogoth its Annihilator by the second, the anti-air ships their flak.
#[test]
fn original_units_second_trigger_fires_their_d_guns_and_second_weapons() {
    use crate::{AltFire, AltTrigger, CHARGE_TICKS, DirectInput};
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let players = ["ARM", "CORE"].map(|side| PlayerSetup { side: side.into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false });
    let (mut commanders, mut others) = (0, 0);
    for t in types.types.iter().filter(|t| matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval)) {
        let wet = t.locomotion == Locomotion::Naval;
        for (throttle, fire) in [(0, false), (0, true), (100, false), (100, true)] {
            let (sea_level, y) = if wet { (150, 150) } else { (0, 60) };
            let map = ta_formats::tnt::TntMap { width: 128, height: 128, sea_level, heights: vec![60; 128 * 128], features: vec![ta_formats::tnt::FEATURE_NONE; 128 * 128], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
            let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
            sim.los_enabled = false;
            let unit = sim.spawn_unit(t.id, 0, FxVec3::from_ints(600, y, 600), 0, true).unwrap();
            let Some(kind) = sim.alt_fire(unit) else { break };
            let enemy = sim.spawn_unit(types.id(if wet { "CORCRUS" } else { "CORRAID" }).unwrap(), 1, FxVec3::from_ints(600, y, 720), 0, true).unwrap();
            sim.unit_mut(enemy).unwrap().fire_state = 0;
            let first = sim.weapon_types.get(t.weapons[0].unwrap()).id;
            let [main, alt] = sim.trigger_slots(t, &t.weapons).map(|slots| (0..slots.len()).filter(|&slot| slots[slot]).map(|slot| t.weapons[slot].unwrap()).collect::<Vec<_>>());
            match t.name.as_str() {
                "CORKROG" => assert_eq!((t.weapons[0], t.weapons[2], t.weapons[1]), (Some(main[0]), Some(main[1]), Some(alt[0]))),
                "ARMAAS" | "CORARCH" => assert_eq!((t.weapons[0], t.weapons[1], t.weapons[2]), (Some(main[0]), Some(main[1]), Some(alt[0]))),
                _ => assert!(main.len() == 1 && alt.len() == 1, "{}", t.name),
            }
            // (Flak does not fire at a ship.)
            if alt.iter().all(|&w| sim.weapon_types.get(w).def.to_air_weapon) { others += 1; break; }
            let mut fired = Vec::new();
            let held = if kind == AltFire::Charge { CHARGE_TICKS as usize + 15 } else { 240 };
            // (Long enough for a rocket ship to load again.)
            let after = if kind == AltFire::Charge { 40 } else { 420 };
            for tick in 0..held + after {
                sim.players[0].economy.energy = Fx::from_int(50_000);
                let at = sim.unit(unit).unwrap().pos;
                let u = sim.unit_mut(enemy).unwrap();
                // (It keeps pace, swaying to and fro across the sight. No shot of theirs but a D-gun's
                // kills it.)
                u.health = Fx::from_int(1_000_000);
                let sway = if throttle == 0 { 0 } else { (tick as i64 % 120 - 60).abs() - 30 };
                u.pos = FxVec3::new(at.x + Fx::from_int(sway), u.pos.y, at.z + Fx::from_int(120));
                let u = sim.unit(unit).unwrap();
                let from = u.model_pos(t) + FxVec3::new(Fx::ZERO, t.model.height / 2, Fx::ZERO);
                let to = sim.target_point(Target::Unit(enemy)).unwrap() - from;
                let alt = if tick < held { AltTrigger::Held } else if tick == held { AltTrigger::Released } else { AltTrigger::Off };
                let input = DirectInput { throttle, turn: 0, course: None, heading: crate::fixed::heading_of(to), pitch: atan2(to.y, to.length_xz()), fire, alt, eye: None };
                sim.step(&[Command::DirectControl { player: 0, unit, input: Some(input) }]);
                for e in sim.take_events() {
                    if let SimEvent::WeaponFired { unit: u, weapon, .. } = e && u == unit { fired.push((tick, weapon)); }
                }
                if kind == AltFire::Charge && sim.unit(enemy).is_none_or(|u| u.dead) { break; }
            }
            let case = format!("{} throttle {throttle} trigger {fire} ({held} ticks held): {:?}", t.name, fired.iter().map(|&(tick, w)| (tick, sim.weapon_types.get(w).name.as_str())).collect::<Vec<_>>());
            if kind == AltFire::Charge {
                let dgun: Vec<_> = fired.iter().filter(|&&(_, w)| w != first).collect();
                assert!(dgun.len() == 1 && (held..held + 5).contains(&dgun[0].0), "its D-gun once, as it is let go: {case}");
                assert_eq!(fired.len() > 1, fire, "its laser by the trigger alone: {case}");
                commanders += 1;
            } else {
                let same = t.weapons.iter().flatten().skip(1).any(|&w| w == first);
                assert!(fired.iter().any(|&(_, w)| alt.contains(&w)), "its other weapons: {case}");
                if !fire && !same { assert!(fired.iter().all(|&(_, w)| alt.contains(&w)), "those alone: {case}"); }
                // (A burst begun as the second trigger was let go runs out first.)
                if !same {
                    let late: Vec<_> = fired.iter().filter(|&&(tick, _)| tick > held + 30).collect();
                    assert!(late.iter().all(|&&(_, w)| main.contains(&w)) && late.is_empty() != fire, "the trigger: its own alone: {case}");
                }
                others += 1;
            }
        }
    }
    println!("{commanders} Commanders' cases, {others} others'");
    assert!(commanders >= 8 && others >= 40, "{commanders} Commanders' cases, {others} others'");
}

/// Where the sight of the player driving looks past the ground within range, the straight shots of
/// the original units still go to what it is on, as far as they fly, or up to the sight's line
/// there, never over it (the Commander's laser, the Warrior's EMG ran some way under it all along).
#[test]
fn original_guns_driven_come_onto_the_sights_line_past_their_range() {
    use crate::{AltTrigger, DirectInput, Trajectory};
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let players = ["ARM"].map(|side| PlayerSetup { side: side.into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::from_int(5_000), ai: false });
    for (name, eye) in [("ARMCOM", 45), ("CORCOM", 45), ("ARMWAR", 30), ("ARMPW", 25), ("CORAK", 25), ("ARMFLASH", 20)] {
        let t = types.get(types.id(name).unwrap());
        let range = t.weapons.iter().flatten().map(|&w| data.weapons[w].range).filter(|&r| r < 250.0).fold(0.0, f64::max);
        // (The last: at the ground a fifth past the range.)
        let past = atan2(Fx::from_int(-eye), Fx::from_f64(range * 1.2));
        for pitch in [0, 1500, past] {
            let map = ta_formats::tnt::TntMap { width: 256, height: 256, sea_level: 0, heights: vec![60; 256 * 256], features: vec![ta_formats::tnt::FEATURE_NONE; 256 * 256], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
            let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
            let unit = sim.spawn_unit(t.id, 0, FxVec3::from_ints(1000, 60, 1000), 0, true).unwrap();
            let at = sim.unit(unit).unwrap().pos;
            // How far under the sight's line each shot was last seen, and the most any was over it.
            let (mut last, mut over) = (std::collections::BTreeMap::new(), f32::MIN);
            for _ in 0..200 {
                let alt = if t.def.is_commander { AltTrigger::Off } else { AltTrigger::Held };
                let input = DirectInput { throttle: 0, turn: 0, course: None, heading: 0, pitch, fire: true, alt, eye: Some(eye as i32 * DirectInput::EYE) };
                sim.step(&[Command::DirectControl { player: 0, unit, input: Some(input) }]);
                for p in &sim.projectiles {
                    let w = sim.weapon_types.get(p.weapon);
                    if w.trajectory == Trajectory::Straight {
                        let out = (p.pos - at).length_xz();
                        let line = at.y + Fx::from_int(eye) + out * crate::fixed::sin(pitch) / crate::fixed::cos(pitch);
                        let under = (line - p.pos.y).to_f32();
                        over = over.max(-under);
                        last.insert(p.id, (under, p.age + 1 >= p.ttl || pitch == past && out > w.range));
                    }
                }
            }
            let ends: Vec<f32> = last.values().filter(|(_, ended)| *ended).map(|&(under, _)| under).collect();
            println!("{name} at {pitch}: {ends:?}, over it by {over}");
            assert!(!ends.is_empty(), "{name} at {pitch}");
            // (The EMGs scatter: they are on the line between them.)
            let mean = ends.iter().sum::<f32>() / ends.len() as f32;
            assert!(mean.abs() < 4.0 && over < 12.0 && ends.iter().all(|under| under.abs() < 12.0), "{name} at {pitch}: {ends:?}, over it by {over}");
        }
    }
}

/// A Commander's laser fired by hand at the sky flies no farther than the Commander sees, and
/// fizzles out there without a blast; fired on order it flies as far as ever, and the Warrior's
/// EMG, driven or not, too.
#[test]
fn a_driven_commanders_laser_flies_no_farther_than_it_sees() {
    use crate::{AltTrigger, DirectInput};
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let players = ["ARM"].map(|side| PlayerSetup { side: side.into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::from_int(5_000), ai: false });
    let farthest = |name: &str, driven: bool| {
        let t = types.get(types.id(name).unwrap());
        let map = ta_formats::tnt::TntMap { width: 256, height: 256, sea_level: 0, heights: vec![60; 256 * 256], features: vec![ta_formats::tnt::FEATURE_NONE; 256 * 256], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
        let unit = sim.spawn_unit(t.id, 0, FxVec3::from_ints(1000, 60, 1000), 0, true).unwrap();
        let w = t.weapons[0].unwrap();
        let (mut most, mut ttl, mut blasts) = (Fx::ZERO, 0, 0);
        for tick in 0..120 {
            let commands = if driven {
                vec![Command::DirectControl { player: 0, unit, input: Some(DirectInput { throttle: 0, turn: 0, course: None, heading: 0, pitch: 600, fire: true, alt: AltTrigger::Off, eye: Some(45 * DirectInput::EYE) }) }]
            } else if tick == 0 {
                vec![Command::Order { player: 0, units: vec![unit], order: crate::Order::Attack(crate::Target::Ground(FxVec3::from_ints(1000, 60, 1190))), queue: false }]
            } else {
                Vec::new()
            };
            sim.step(&commands);
            blasts += sim.events.iter().filter(|e| matches!(e, crate::SimEvent::Explosion { weapon, .. } if *weapon == w)).count();
            let at = sim.unit(unit).unwrap().pos;
            for p in sim.projectiles.iter().filter(|p| p.weapon == w) {
                most = most.max((p.pos - at).length_xz());
                ttl = ttl.max(p.ttl);
            }
        }
        (most.to_int(), ttl, sim.weapon_types.get(w).flight_ticks, t.sight.to_int(), blasts)
    };
    let (driven, ttl, flight, sight, blasts) = farthest("ARMCOM", true);
    println!("ARMCOM driven: {driven} px, {ttl} ticks of {flight}, sight {sight}, {blasts} blasts");
    assert!(driven > 200 && driven <= sight + 14 && ttl < flight, "{driven} {ttl} {flight}");
    assert_eq!(blasts, 0, "fizzling out");
    let (_, ttl, flight, _, blasts) = farthest("ARMCOM", false);
    assert_eq!(ttl, flight, "on order, as ever");
    assert!(blasts > 0, "striking the ground ordered");
    let (_, ttl, flight, _, _) = farthest("ARMWAR", true);
    assert_eq!(ttl, flight, "not a Commander's");
}

/// The guns of the original units that lob their shells (the Crusader, the Millennium, the Warrior)
/// and those that fire straight (the Skeeter's laser) strike the ground under the sight of the
/// player who drives them, near and far, the eye high over the gun.
#[test]
fn original_guns_driven_strike_the_ground_under_the_sight() {
    use crate::DirectInput;
    let Some((data, types)) = original() else { eprintln!("TA install not found; skipping"); return };
    let players = ["ARM"].map(|side| PlayerSetup { side: side.into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::from_int(5_000), ai: false });
    for (name, eye) in [("ARMROY", 60), ("CORROY", 60), ("ARMBATS", 90), ("CORCRUS", 80), ("ARMWAR", 30), ("CORAMPH", 30), ("ARMBULL", 25), ("ARMPT", 40), ("ARMCOM", 45)] {
        let t = types.get(types.id(name).unwrap());
        let wet = t.locomotion == Locomotion::Naval;
        let (sea_level, y) = if wet { (150, 150) } else { (0, 60) };
        for share in [4, 6, 8] {
            let map = ta_formats::tnt::TntMap { width: 256, height: 256, sea_level, heights: vec![60; 256 * 256], features: vec![ta_formats::tnt::FEATURE_NONE; 256 * 256], tiles: Vec::new(), tile_map: Vec::new(), feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
            let mut sim = Sim::new(types.clone(), data.clone(), &map, &ta_data::MapInfo::default(), 0, &players, 73);
            let unit = sim.spawn_unit(t.id, 0, FxVec3::from_ints(1000, y, 1000), 0, true).unwrap();
            let w = t.weapons[0].unwrap();
            let range = sim.weapon_types.get(w).range.to_int();
            let mut struck = Vec::new();
            for _ in 0..400 {
                let at = sim.unit(unit).unwrap().pos;
                let surface = sim.world.height_at(at.x, at.z).max(sim.world.sea_level);
                let over = at.y + Fx::from_int(eye) - surface;
                let pitch = atan2(-over, Fx::from_int(range * share / 10));
                sim.step(&[Command::DirectControl { player: 0, unit, input: Some(DirectInput { throttle: 0, turn: 0, course: None, heading: 0, pitch, fire: true, alt: crate::AltTrigger::Off, eye: Some(eye as i32 * DirectInput::EYE) }) }]);
                struck.extend(sim.take_events().into_iter().filter_map(|e| match e {
                    SimEvent::Explosion { weapon, pos, .. } if weapon == w => Some((pos.x - at.x, pos.z - at.z)),
                    _ => None,
                }));
            }
            let case = format!("{name}, the sight {} away: {:?}", range * share / 10, struck.iter().map(|(x, z)| (x.to_int(), z.to_int())).collect::<Vec<_>>());
            println!("{case}");
            assert!(!struck.is_empty(), "{case}");
            // (Its guns scatter a little.)
            let near = Fx::from_int(12 + range * share / 10 / 12);
            assert!(struck.iter().all(|&(x, z)| x.abs() <= near && (z - Fx::from_int(range * share / 10)).abs() <= near), "{case}");
        }
    }
}
