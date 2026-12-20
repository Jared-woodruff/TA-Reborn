//! Skirmish decision regressions using synthetic data rather than original assets.

use super::*;

fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
    sim.spawn_unit(sim.types.id(name).unwrap(), owner, FxVec3::from_ints(x, 60, z), 0, true).unwrap()
}

fn ocean(base: Sim, seam: bool) -> Sim {
    let heights = (0..4096).map(|i| if !seam || (32..48).contains(&(i % 64)) { 0 } else { 60 }).collect();
    let map = TntMap { width: 64, height: 64, sea_level: 50, heights, features: vec![FEATURE_NONE; 4096], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let setup: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &setup, 7);
    sim.los_enabled = false;
    for p in &mut sim.players { p.endless = true; }
    sim
}

fn attacks(out: &[Command], shooter: UnitId, target: UnitId) -> bool {
    out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Attack(Target::Unit(t)), .. } if units.contains(&shooter) && *t == target))
}

#[test]
fn a_scouts_new_tour_is_not_overwritten_by_the_same_thinks_attack_wave() {
    let mut sim = fixture();
    for k in 0..6 { put(&mut sim, "TANK", 0, 150 + k * 20, 200); }
    sim.tick = MINUTE;
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.enemy_bases = vec![FxVec3::from_ints(900, 60, 900)];
    ai.enemy_base_seen = vec![false];
    ai.enemy_base_owners = vec![u8::MAX];
    ai.p.wave_base = 1;
    ai.p.wave_growth = 0;
    ai.p.wave_cooldown = 0;
    let s = ai.survey(&sim);
    let mut out = Vec::new();
    ai.run_scouting(&sim, &s, &mut out);
    let scout = ai.ground_scout.expect("one unit should scout");
    ai.run_army(&sim, &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Fight(_), .. } if units.iter().any(|&id| id != scout))), "the remaining army should still attack");
    assert!(!out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Fight(_) | Order::Attack(_), .. } if units.contains(&scout))), "the scout keeps its tour");
}

/// No rush: no wave goes in while the ceasefire lasts. In its last 45 seconds the wave gathers
/// at the rally point, on our side (on Easy too, whose waves otherwise go straight in), and goes
/// in once it is over. (Waves used to set out 45 seconds before the end and, on a small map, came
/// in with the ceasefire still running.)
#[test]
fn a_ceasefire_holds_the_waves_back_until_it_ends() {
    for d in [Difficulty::Easy, Difficulty::Hard] {
        let mut sim = fixture();
        sim.set_mutators(ta_sim::Mutators { no_rush_minutes: 3, ..Default::default() });
        let end = sim.mutators.ceasefire_ticks();
        for k in 0..6 { put(&mut sim, "TANK", 0, 150 + k * 20, 200); }
        let mut ai = SkirmishAi::new(0, &sim, d);
        let enemy = FxVec3::from_ints(900, 60, 900);
        ai.enemy_bases = vec![enemy];
        ai.enemy_base_seen = vec![false];
        ai.enemy_base_owners = vec![u8::MAX];
        ai.p.wave_base = 1;
        ai.p.wave_growth = 0;
        ai.p.wave_cooldown = 0;
        ai.rally = FxVec3::from_ints(300, 60, 400);
        let fights = |ai: &mut SkirmishAi, sim: &Sim| {
            let mut out = Vec::new();
            ai.run_army(sim, &ai.survey(sim), &mut out);
            out.into_iter().filter_map(|c| match c { Command::Order { order: Order::Fight(p), .. } => Some(p), _ => None }).collect::<Vec<_>>()
        };
        sim.tick = end - MINUTE;
        assert_eq!(fights(&mut ai, &sim), [], "{d:?}: no wave with a minute of the ceasefire left");
        sim.tick = end - 30 * SECOND;
        assert_eq!(fights(&mut ai, &sim), [ai.rally], "{d:?}: in its last seconds the wave gathers at the rally point");
        // (Gathered, or waited there long enough: it still waits for the end.)
        ai.muster.as_mut().unwrap().since = 0;
        sim.tick = end - SECOND;
        assert_eq!(fights(&mut ai, &sim), [], "{d:?}: the wave waits for the ceasefire's end");
        sim.tick = end;
        let sent = fights(&mut ai, &sim);
        assert!(!sent.is_empty() && sent.iter().all(|p| p.within_xz(enemy, fx(300))), "{d:?}: in as it ends: {sent:?}");
    }
}

/// Raids are not answered in a ceasefire, nor an enemy in reach fired on (the enemy's scouts do
/// no harm, and chased about the base, fired on, it looked like an attack); once it is over they
/// are.
#[test]
fn a_ceasefire_leaves_raids_unanswered_until_it_ends() {
    let mut sim = fixture();
    sim.los_enabled = false;
    sim.set_mutators(ta_sim::Mutators { no_rush_minutes: 3, ..Default::default() });
    for k in 0..6 { put(&mut sim, "TANK", 0, 150 + k * 20, 200); }
    // (One of them in our guns' reach.)
    let raid = [(260, 300), (440, 420), (460, 420)];
    for (x, z) in raid { put(&mut sim, "TANK", 1, x, z); }
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let orders = |ai: &mut SkirmishAi, sim: &Sim| {
        let s = ai.survey(sim);
        ai.remember(sim, &s);
        assert!(!ai.threats(sim, &s).is_empty(), "the raid is seen");
        let mut out = Vec::new();
        ai.run_army(sim, &s, &mut out);
        // (Met: sent to fight where the raiders stand. Not counting the fight orders queued after
        // attacks, back where the shooters stood.)
        let met = out.iter().any(|c| matches!(c, Command::Order { order: Order::Fight(p), .. } if raid.iter().any(|&(x, z)| p.within_xz(FxVec3::from_ints(x, 60, z), fx(2)))));
        let fired_on = out.iter().any(|c| matches!(c, Command::Order { order: Order::Attack(Target::Unit(t)), .. } if sim.unit(*t).is_some_and(|u| u.owner == 1)));
        (met, fired_on)
    };
    sim.tick = MINUTE;
    assert_eq!(orders(&mut ai, &sim), (false, false), "in the ceasefire: the raid neither met nor fired on");
    sim.tick = sim.mutators.ceasefire_ticks();
    assert!(orders(&mut ai, &sim).0, "once it is over the raid is met");
}

#[test]
fn mission_scripted_planes_are_not_recruited_as_scouts() {
    let mut sim = fixture_edit(|d| { let t = d.unit_id("BOMBER").unwrap(); d.units[t].weapons = Default::default(); });
    let plane = put(&mut sim, "BOMBER", 0, 200, 200);
    sim.give_orders(plane, [Order::Wait(10000)]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.enemy_bases = vec![FxVec3::from_ints(900, 60, 900)];
    ai.enemy_base_seen = vec![false];
    ai.enemy_base_owners = vec![u8::MAX];
    let mut out = Vec::new();
    ai.run_scouting(&sim, &ai.survey(&sim), &mut out);
    assert!(ai.ground_scout.is_none() && out.is_empty(), "mission orders must retain control of the plane");
}

#[test]
fn loaded_units_remain_owned_but_are_not_available_for_combat_orders() {
    let mut sim = fixture_edit(|d| {
        let b = d.unit_id("BUILDER").unwrap();
        d.units[b].transport_capacity = 2;
        d.units[b].can_load = true;
    });
    for p in &mut sim.players { p.endless = true; }
    let transport = put(&mut sim, "BUILDER", 0, 200, 300);
    let cargo = put(&mut sim, "TANK", 0, 220, 300);
    sim.give_orders(transport, [Order::Load(cargo)]);
    for _ in 0..180 {
        sim.step(&[]);
        if sim.unit(cargo).unwrap().carried_by.is_some() { break; }
    }
    assert_eq!(sim.unit(cargo).unwrap().carried_by, Some(transport));
    let ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let s = ai.survey(&sim);
    assert!(s.own.iter().any(|u| u.id == cargo));
    assert!(!s.army.iter().any(|u| u.id == cargo), "a passenger cannot be counted as a ready combat unit");
}

#[test]
fn torpedoes_do_not_receive_concentrated_fire_orders_against_dry_targets() {
    let mut sim = fixture_edit(|d| { let w = d.weapon_id("GUN").unwrap(); d.weapons[w].water_weapon = true; });
    sim.los_enabled = false;
    let shooter = put(&mut sim, "TANK", 0, 200, 300);
    let target = put(&mut sim, "TANK", 1, 300, 300);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.focus_fire(&sim, &ai.survey(&sim), &mut out);
    assert!(!attacks(&out, shooter, target));
}

#[test]
fn surface_guns_do_not_receive_concentrated_fire_orders_against_submarines() {
    let base = fixture_edit(|d| {
        for name in ["TANK", "BOMBER"] {
            let t = d.unit_id(name).unwrap();
            d.units[t].can_fly = false;
            d.units[t].floater = true;
            d.units[t].min_water_depth = 10.0;
            d.units[t].weapons = std::array::from_fn(|s| (s == 0).then(|| "GUN".into()));
            if name == "BOMBER" { d.units[t].water_line = 20.0; }
        }
    });
    let mut sim = ocean(base, false);
    let shooter = put(&mut sim, "TANK", 0, 200, 300);
    let target = put(&mut sim, "BOMBER", 1, 300, 300);
    assert!(sim.submerged(sim.unit(target).unwrap()));
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.focus_fire(&sim, &ai.survey(&sim), &mut out);
    assert!(!attacks(&out, shooter, target));
}

#[test]
fn zone_groups_do_not_chase_submerged_targets_with_surface_guns() {
    let base = fixture_edit(|d| {
        let tank = d.unit_id("TANK").unwrap();
        d.units[tank].max_water_depth = 1000.0;
    });
    let mut sim = base;
    sim.los_enabled = false;
    sim.world.sea_level = fx(500);
    let tank = sim.types.id("TANK").unwrap();
    let mut ours = Vec::new();
    for i in 0..12 {
        ours.push(sim.spawn_unit(tank, 0, FxVec3::from_ints(200 + i * 8, 60, 300), 0, true).unwrap());
    }
    let enemy = sim.spawn_unit(tank, 1, FxVec3::from_ints(360, 60, 300), 0, true).unwrap();
    assert!(sim.submerged(sim.unit(enemy).unwrap()));
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.update_zones(&sim, &s);
    let s = ai.survey(&sim);
    assert!(!ai.ta42ai_zone_targets(&s).is_empty(), "the submerged enemy's zone is a candidate");
    let mut out = Vec::new();
    ai.run_ta42ai_zone_forces(&sim, &s, &mut out);
    assert!(ai.ta42ai_forces.is_empty(), "surface guns must not form a zone group against submerged enemies: {out:?}");
    assert!(!out.iter().any(|c| matches!(c, Command::Order { order: Order::Fight(_), .. })), "no zone attack-move: {out:?}");

    // A group that was formed before the target went under water is retired; its members
    // must be released with a Fight back to the rally, not left on their old zone order.
    let zone = ai.ta42ai_zone_targets(&s)[0].1;
    ai.ta42ai_forces.push(crate::ta42ai_unit::ZoneForce { zone, units: ours[..2].to_vec(), raiding: false });
    let mut out = Vec::new();
    ai.run_ta42ai_zone_forces(&sim, &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Fight(p), queue: false, .. } if units == &ours[..2] && *p == ai.rally)), "released zone members return to the rally: {out:?}");
}

#[test]
fn wave_targeting_skips_an_underwater_extractor_surface_guns_cannot_hit() {
    let base = fixture_edit(|d| {
        let tank = d.unit_id("TANK").unwrap();
        d.units[tank].floater = true;
        d.units[tank].min_water_depth = 10.0;
        let extractor = d.unit_id("EXTRACTOR").unwrap();
        d.units[extractor].min_water_depth = 10.0;
        d.units[extractor].water_line = 0.0;
    });
    let mut sim = ocean(base, false);
    let tank = put(&mut sim, "TANK", 0, 200, 300);
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let target = sim.spawn_unit(extractor, 1, FxVec3::from_ints(600, 0, 600), 0, true).unwrap();
    assert!(sim.submerged(sim.unit(target).unwrap()));
    let target_pos = sim.unit(target).unwrap().pos;
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    ai.enemy_buildings.push((target, target_pos, extractor, 1));
    let picked = ai.weak_target(&sim, ai.base, sim.unit(tank).unwrap(), 1000, false);
    assert_ne!(picked, Some(target_pos), "the wave must not march at an underwater extractor its guns cannot hit");
}

#[test]
fn local_response_does_not_order_surface_guns_at_submarines() {
    let base = fixture_edit(|d| {
        for name in ["TANK", "BOMBER"] {
            let t = d.unit_id(name).unwrap();
            d.units[t].can_fly = false;
            d.units[t].floater = true;
            d.units[t].min_water_depth = 10.0;
            d.units[t].weapons = std::array::from_fn(|s| (s == 0).then(|| "GUN".into()));
            if name == "BOMBER" { d.units[t].water_line = 20.0; }
        }
    });
    let mut sim = ocean(base, false);
    let shooter = put(&mut sim, "TANK", 0, 200, 300);
    let target = put(&mut sim, "BOMBER", 1, 300, 300);
    assert!(sim.submerged(sim.unit(target).unwrap()));
    let mut ai = SkirmishAi::with_persona(0, &sim, Difficulty::Normal, Persona::Ta42Ai);
    let s = ai.survey(&sim);
    ai.under_attack.push((shooter, s.now));
    let mut out = Vec::new();
    let (attacking, retreating) = (FxHashSet::default(), FxHashSet::default());
    let mut defending = FxHashSet::default();
    ai.run_local_response(&sim, &s, &mut out, &attacking, &retreating, &mut defending);
    assert!(!attacks(&out, shooter, target), "surface guns cannot hit a submerged target: {out:?}");
}

#[test]
fn concentrated_fire_uses_the_range_of_a_compatible_weapon() {
    let mut sim = fixture_edit(|d| {
        let gun = d.weapon_id("GUN").unwrap();
        d.weapons[gun].water_weapon = true;
        d.weapons[gun].range = 600.0;
        let short = d.weapon_id("BOMB").unwrap();
        d.weapons[short].dropped = false;
        d.weapons[short].command_fire = false;
        d.weapons[short].range = 100.0;
        let tank = d.unit_id("TANK").unwrap();
        d.units[tank].weapons[1] = Some("BOMB".into());
        let target = d.unit_id("BUILDER").unwrap();
        d.units[target].weapons[0] = Some("BOMB".into());
    });
    sim.los_enabled = false;
    let shooter = put(&mut sim, "TANK", 0, 200, 300);
    let target = put(&mut sim, "BUILDER", 1, 450, 300);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.focus_fire(&sim, &ai.survey(&sim), &mut out);
    assert!(!attacks(&out, shooter, target), "long torpedo range cannot stand in for the short surface gun");
}

#[test]
fn repair_assignments_choose_a_reachable_builder_across_a_water_barrier() {
    let mut sim = ocean(fixture(), true);
    let target = put(&mut sim, "TANK", 0, 850, 300);
    let blocked = put(&mut sim, "BUILDER", 0, 480, 300);
    let reachable = put(&mut sim, "BUILDER", 0, 850, 850);
    sim.set_health(target, fx(100));
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.rally = sim.unit(target).unwrap().pos;
    ai.repairing.push((target, 0));
    let mut out = Vec::new();
    ai.run_repairs(&sim, &ai.survey(&sim), &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(t), .. } if *t == target && units.contains(&reachable))), "the reachable helper must get the job");
    assert!(!out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(_), .. } if units.contains(&blocked))));
}

#[test]
fn construction_aircraft_can_be_assigned_to_repair_a_ship() {
    let base = fixture_edit(|d| {
        let b = d.unit_id("BUILDER").unwrap();
        d.units[b].can_fly = true;
        let t = d.unit_id("TANK").unwrap();
        d.units[t].floater = true;
        d.units[t].min_water_depth = 10.0;
    });
    let mut sim = ocean(base, false);
    let target = put(&mut sim, "TANK", 0, 400, 300);
    let helper = put(&mut sim, "BUILDER", 0, 350, 300);
    sim.set_health(target, fx(100));
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let post = sim.unit(target).unwrap().pos;
    ai.naval = Some(crate::navy::Naval { yard: sim.types.id("FACTORY").unwrap(), site: post, post, reaches: true });
    ai.repairing.push((target, 0));
    let mut out = Vec::new();
    ai.run_repairs(&sim, &ai.survey(&sim), &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(t), .. } if *t == target && units.contains(&helper))));
}

#[test]
fn outbound_air_strikes_keep_their_ledger_until_the_queued_attack_finishes() {
    let mut sim = fixture();
    let plane = put(&mut sim, "BOMBER", 0, 200, 200);
    let target = put(&mut sim, "EXTRACTOR", 1, 900, 900);
    let at = sim.unit(target).unwrap().pos;
    sim.give_orders(plane, [Order::Move(at), Order::Attack(Target::Unit(target))]);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.enemy_buildings.push((target, at, sim.unit(target).unwrap().type_id, 1));
    ai.air_strike = Some(crate::army::AirStrike { targets: vec![(target, 100)], planes: vec![(plane, 100)], started: 0 });
    ai.run_air(&sim, &ai.survey(&sim), &mut Vec::new());
    assert!(ai.air_strike.is_some(), "an outbound approach near home is still part of the strike");
}

#[test]
fn units_now_known_to_be_friendly_are_removed_from_enemy_army_memory() {
    let mut sim = fixture();
    sim.los_enabled = false;
    let enemy = put(&mut sim, "TANK", 1, 700, 700);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.remember(&sim, &ai.survey(&sim));
    assert!(ai.enemy_army.iter().any(|a| a.0 == enemy));
    sim.transfer_unit(enemy, 0);
    ai.remember(&sim, &ai.survey(&sim));
    assert!(!ai.enemy_army.iter().any(|a| a.0 == enemy), "captured units are known friendly immediately");
}

#[test]
fn repeated_ally_requests_do_not_send_more_resources_than_the_recipient_can_store() {
    let mut sim = fixture_players(3, |_| {});
    sim.set_team(1, 0);
    sim.set_starting_resources(0, fx(3000), fx(1000));
    sim.players[1].economy.metal = fx(900);
    sim.tick = 15;
    for _ in 0..2 { sim.signals.push(ta_sim::Signal { player: 1, kind: SignalKind::NeedMetal, at: FxVec3::ZERO, tick: 0 }); }
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.hear_allies(&sim, &ai.survey(&sim), &mut out);
    let given: Fx = out.iter().filter_map(|c| match c { Command::Share { to: 1, metal, .. } => Some(*metal), _ => None }).fold(Fx::ZERO, |a, b| a + b);
    assert_eq!(given, fx(100), "pending gifts reserve recipient capacity within the think");
}

#[test]
fn a_former_allys_requests_are_discarded_before_military_orders_are_planned() {
    let mut sim = fixture_players(3, |_| {});
    sim.set_team(1, 0);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let request = crate::ally::Request { at: FxVec3::from_ints(700, 60, 700), until: MINUTE, from: 1, answered: false };
    ai.requests.attack = Some(request);
    ai.requests.defend = Some(request);
    sim.players[1].defeated = true;
    ai.hear_allies(&sim, &ai.survey(&sim), &mut Vec::new());
    assert!(ai.requests.attack.is_none() && ai.requests.defend.is_none());
}

#[test]
fn scripted_metal_makers_are_left_alone_in_a_mixed_economy() {
    let mut sim = fixture_edit(|d| {
        let t = d.unit_id("EXTRACTOR").unwrap();
        d.units[t].extracts_metal = 0.0;
        d.units[t].makes_metal = 1.0;
        d.units[t].energy_use = 60.0;
        d.units[t].on_offable = true;
        d.units[t].activate_when_built = true;
    });
    let scripted = put(&mut sim, "EXTRACTOR", 0, 200, 300);
    let free = put(&mut sim, "EXTRACTOR", 0, 300, 300);
    sim.give_orders(scripted, [Order::Wait(10000)]);
    sim.players[0].economy.energy = Fx::ZERO;
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let commands = ai.think(&sim);
    assert!(commands.iter().any(|c| matches!(c, Command::SetActive { units, on: false, .. } if units.contains(&free))));
    assert!(!commands.iter().any(|c| matches!(c, Command::SetActive { units, .. } if units.contains(&scripted))), "the script retains control of its metal maker");
}

#[test]
fn an_air_scouts_new_tour_is_not_overwritten_by_the_air_wings_strike() {
    let mut sim = fixture();
    for k in 0..3 { put(&mut sim, "BOMBER", 0, 200 + 20 * k, 200); }
    let target = put(&mut sim, "EXTRACTOR", 1, 900, 900);
    sim.tick = MINUTE;
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.enemy_bases = vec![sim.unit(target).unwrap().pos];
    ai.enemy_base_seen = vec![false];
    ai.enemy_base_owners = vec![u8::MAX];
    ai.enemy_buildings.push((target, sim.unit(target).unwrap().pos, sim.unit(target).unwrap().type_id, 1));
    let s = ai.survey(&sim);
    let mut out = Vec::new();
    ai.run_scouting(&sim, &s, &mut out);
    let scout = ai.ground_scout.expect("a spare bomber can scout");
    ai.run_air(&sim, &s, &mut out);
    assert!(!attacks(&out, scout, target), "the air wing cannot take back a scout's pending tour");
}

#[test]
fn compatible_torpedoes_still_receive_concentrated_fire_orders() {
    let base = fixture_edit(|d| {
        let t = d.unit_id("TANK").unwrap();
        d.units[t].floater = true;
        d.units[t].min_water_depth = 10.0;
        let w = d.weapon_id("GUN").unwrap();
        d.weapons[w].water_weapon = true;
    });
    let mut sim = ocean(base, false);
    let shooter = put(&mut sim, "TANK", 0, 200, 300);
    let target = put(&mut sim, "TANK", 1, 300, 300);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    ai.focus_fire(&sim, &ai.survey(&sim), &mut out);
    assert!(attacks(&out, shooter, target));
}

#[test]
fn cloned_ai_and_simulation_continue_with_identical_commands_on_every_difficulty() {
    for level in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
        let mut sim = fixture_with_starts(&[(150, 150), (850, 850)]);
        for p in &mut sim.players { p.endless = true; }
        put(&mut sim, "BUILDER", 0, 200, 250);
        for k in 0..6 { put(&mut sim, "TANK", 0, 150 + 20 * k, 200); }
        put(&mut sim, "TANK", 1, 850, 850);
        let mut ai = SkirmishAi::new(0, &sim, level);
        let mut issued = 0;
        for _ in 0..120 {
            let commands = ai.think(&sim);
            issued += commands.len();
            sim.step(&commands);
        }
        let (mut copy, mut copy_ai) = (sim.clone(), ai.clone());
        for _ in 0..360 {
            let (a, b) = (ai.think(&sim), copy_ai.think(&copy));
            issued += a.len();
            assert_eq!(a, b, "{level:?} command stream at tick {}", sim.tick);
            assert_eq!(ai.take_answers(), copy_ai.take_answers());
            sim.step(&a);
            copy.step(&b);
            assert_eq!(sim.checksum(), copy.checksum(), "{level:?} continued simulation at tick {}", sim.tick);
        }
        assert!(issued > 0, "{level:?} must exercise real decisions");
    }
}

#[test]
fn construction_planning_does_not_replace_a_commanders_pending_manual_shot() {
    let mut sim = fixture_edit(|d| {
        let t = d.unit_id("COMMANDER").unwrap();
        d.units[t].worker_time = 300.0;
        d.units[t].build_options = vec!["FACTORY".into()];
        d.units[t].weapons[0] = Some("BOMB".into());
        d.units[t].can_dgun = true;
        let builder = d.unit_id("BUILDER").unwrap();
        d.units[builder].build_options.push("EXTRACTOR".into());
        let factory = d.unit_id("FACTORY").unwrap();
        d.units[factory].build_options.push("BUILDER".into());
    });
    sim.los_enabled = false;
    let commander = put(&mut sim, "COMMANDER", 0, 300, 300);
    put(&mut sim, "TANK", 1, 380, 300);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let s = ai.survey(&sim);
    let mut out = Vec::new();
    ai.run_commander(&sim, &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Order { units, order: Order::ManualFire(_), .. } if units.contains(&commander))));
    ai.run_builders(&sim, &s, &mut out);
    assert!(!out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Build { .. }, .. } if units.contains(&commander))), "the manual shot must survive this think's construction phase");
}

#[test]
fn repair_duties_do_not_replace_a_builders_pending_construction_order() {
    let mut sim = fixture_edit(|d| {
        let builder = d.unit_id("BUILDER").unwrap();
        d.units[builder].build_options.push("EXTRACTOR".into());
        let factory = d.unit_id("FACTORY").unwrap();
        d.units[factory].build_options.push("BUILDER".into());
    });
    let builder = put(&mut sim, "BUILDER", 0, 300, 300);
    let target = put(&mut sim, "TANK", 0, 400, 300);
    sim.set_health(target, fx(100));
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.rally = sim.unit(target).unwrap().pos;
    ai.repairing.push((target, 0));
    let s = ai.survey(&sim);
    let mut out = Vec::new();
    ai.run_builders(&sim, &s, &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Build { .. }, .. } if units.contains(&builder))), "the builder should have a new construction job");
    ai.run_repairs(&sim, &s, &mut out);
    assert!(!out.iter().any(|c| matches!(c, Command::Order { units, order: Order::Repair(_), .. } if units.contains(&builder))), "repairs must not cancel a construction order issued earlier in this think");
}

/// An attack that falls back goes home: Hard's concentrated fire, later in the same think, gives
/// no new order to a unit ordered earlier in it (it gave an attack and the old fight, in place of
/// the retreat; so too for a wave sent in, or units sent to meet a raid).
#[test]
fn concentrated_fire_does_not_take_back_the_same_thinks_retreat() {
    let mut sim = fixture_map(2, 128, |_| {});
    sim.los_enabled = false;
    let ours: Vec<UnitId> = (0..2).map(|k| put(&mut sim, "TANK", 0, 1400 + 30 * k, 1400)).collect();
    for k in 0..6 {
        put(&mut sim, "TANK", 1, 1380 + 30 * k, 1540);
    }
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.base = FxVec3::from_ints(200, 0, 200);
    ai.rally = FxVec3::from_ints(300, 0, 300);
    ai.attacking = ours.clone();
    let mut out = Vec::new();
    ai.run_army(&sim, &ai.survey(&sim), &mut out);
    assert!(ai.attacking.is_empty(), "outmatched, the attack falls back: {out:?}");
    for id in ours {
        let last = out.iter().rev().find_map(|c| match c {
            Command::Order { units, order, queue: false, .. } if units.contains(&id) => Some(order),
            _ => None,
        });
        assert_eq!(last, Some(&Order::Move(ai.rally)), "the retreat stands: {out:?}");
    }
}

/// An extractor upgrade goes only where the better extractor can stand: an advanced constructor's
/// land extractor never in place of one under water (the old one was taken apart, then the new one
/// could not go there, and the deposit was left bare).
#[test]
fn a_land_extractor_upgrade_leaves_the_extractors_under_water_alone() {
    // The constructor's factory made a better extractor (on land), the bomber an extractor under
    // water as good as the land one.
    let base = fixture_edit(|d| {
        let moho = d.unit_id("FACTORY").unwrap();
        d.units[moho].build_options.clear();
        d.units[moho].extracts_metal = 4.0;
        let wet = d.unit_id("BOMBER").unwrap();
        let wet = &mut d.units[wet];
        (wet.can_fly, wet.can_move, wet.max_velocity) = (false, false, 0.0);
        wet.weapons = Default::default();
        wet.extracts_metal = 1.0;
        wet.min_water_depth = 10.0;
        (wet.footprint_x, wet.footprint_z) = (2, 2);
    });
    // Dry land west of x 640, the sea east of it.
    let heights = (0..4096).map(|i| if i % 64 < 40 { 60 } else { 0 }).collect();
    let map = TntMap { width: 64, height: 64, sea_level: 50, heights, features: vec![FEATURE_NONE; 4096], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let setup: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &setup, 7);
    // (Metal everywhere: deposits all over, on land and under the sea.)
    sim.world.metal.fill(200);
    let builder = put(&mut sim, "BUILDER", 0, 560, 300);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let nearest = |ai: &SkirmishAi, x: i64, z: i64| (0..ai.deposits.len()).min_by_key(|&k| dist(ai.deposits[k].pos, FxVec3::from_ints(x, 0, z))).unwrap();
    let (wet, dry) = (nearest(&ai, 690, 300), nearest(&ai, 560, 420));
    let sea = sim.world.sea_level;
    let under = |k: usize| sim.world.height_at(ai.deposits[k].pos.x, ai.deposits[k].pos.z) < sea;
    assert!(under(wet) && !under(dry));
    let (wet_pos, dry_pos) = (ai.deposits[wet].pos, ai.deposits[dry].pos);
    sim.spawn_unit(sim.types.id("BOMBER").unwrap(), 0, wet_pos, 0, true).unwrap();
    let old = sim.spawn_unit(sim.types.id("EXTRACTOR").unwrap(), 0, dry_pos, 0, true).unwrap();
    // (The one under water nearer home: taken first, were it not under water.)
    ai.base = wet_pos;
    sim.players[0].economy.metal_income = fx(20);
    let s = ai.survey(&sim);
    ai.remember(&sim, &s);
    assert!(ai.deposits[wet].ours.is_some() && ai.deposits[dry].ours.is_some_and(|o| o.0 == old));
    let b = sim.unit(builder).unwrap();
    let opts: Vec<usize> = b.ai_build_options(sim.unit_type(b)).iter().copied().filter(|&o| sim.is_allowed(o) && ai.info[o].land).collect();
    let moho = sim.types.id("FACTORY").unwrap();
    assert_eq!((ai.info[moho].role, ai.info[sim.types.id("BOMBER").unwrap()].role), (Role::Extractor, Role::Extractor));
    // (The better one cannot stand under the sea: on a free deposit there, too deep.)
    let free = ai.deposits[nearest(&ai, 690, 600)].pos;
    assert_eq!(sim.placement_error(moho, free), Some(ta_sim::world::PlacementError::TooDeep));
    let task = ai.upgrade_task(&sim, &s, b, &opts, None);
    assert!(matches!(task, Some(Task::Upgrade(k, id, t)) if k == dry && id == old && t == moho), "the one on dry land: {task:?}");
}

/// A player out of the game takes what is remembered of it along (as every player is told of it):
/// its buildings are no targets, its army no strength to be met, its Commander no quarry, and the
/// metal it mined is free; another enemy's are kept.
#[test]
fn what_is_remembered_of_a_defeated_enemy_is_forgotten() {
    let mut sim = fixture_players(3, |_| {});
    sim.world.metal.fill(200);
    put(&mut sim, "BUILDER", 0, 150, 150);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mined = ai.deposits.iter().min_by_key(|d| dist(d.pos, FxVec3::from_ints(800, 0, 300))).unwrap().pos;
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let theirs = [
        put(&mut sim, "FACTORY", 1, 800, 200),
        sim.spawn_unit(extractor, 1, mined, 0, true).unwrap(),
        put(&mut sim, "COMMANDER", 1, 700, 300),
        put(&mut sim, "TANK", 1, 700, 400),
    ];
    let other = put(&mut sim, "FACTORY", 2, 800, 800);
    sim.vision.set_all(0, ta_sim::vision::LOS);
    ai.remember(&sim, &ai.survey(&sim));
    assert!(ai.enemy_buildings.iter().any(|b| b.0 == theirs[0]) && ai.enemy_buildings.iter().any(|b| b.0 == other));
    assert!(ai.enemy_army.iter().any(|a| a.0 == theirs[3]) && ai.enemy_commander.is_some_and(|c| c.0 == theirs[2]));
    assert!(ai.deposits.iter().any(|d| d.owner == Some(1)));
    // Beaten out of our sight: its units blew up where we could not see them.
    sim.vision.rebuild(&[]);
    for id in theirs {
        sim.remove_unit(id);
    }
    sim.players[1].defeated = true;
    ai.remember(&sim, &ai.survey(&sim));
    ai.forget_defeated(&sim);
    assert!(!ai.enemy_buildings.iter().any(|b| theirs.contains(&b.0)), "its buildings are forgotten");
    assert!(ai.enemy_buildings.iter().any(|b| b.0 == other), "the other enemy's are kept");
    assert!(!ai.enemy_army.iter().any(|a| theirs.contains(&a.0)), "its army is forgotten");
    assert!(ai.enemy_commander.is_none(), "its Commander is no quarry");
    assert!(ai.deposits.iter().all(|d| d.owner != Some(1)), "its metal is free");
}

/// Riders set down on the ground they were picked up from are home again (a lift over, its load
/// set down at the rally point however far that is from their post), not units landed across,
/// which fight on over there and never come home; across is other ground, however near (up a
/// cliff from where they were picked up).
#[test]
fn riders_set_down_on_their_own_ground_are_home_not_landed_across() {
    let base = fixture_edit(|d| {
        let plane = d.unit_id("BOMBER").unwrap();
        d.units[plane].transport_capacity = 1;
        d.units[plane].can_load = true;
        let tank = d.unit_id("TANK").unwrap();
        d.units[tank].max_slope = 12.0;
    });
    // 2,048 px across: low land west of x 1,600 and east of x 1,760, the sea between, and in the
    // west a plateau from z 1,600 up a cliff.
    let n = 128 * 128;
    let heights = (0..n).map(|i| if (100..110).contains(&(i % 128)) { 0 } else if i / 128 >= 100 && i % 128 < 100 { 250 } else { 60 }).collect();
    let map = TntMap { width: 128, height: 128, sea_level: 50, heights, features: vec![FEATURE_NONE; n], tiles: vec![], tile_map: vec![], feature_names: vec![], minimap: Default::default(), flags: Vec::new() };
    let setup: Vec<_> = (0..2).map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: fx(1000), energy: fx(1000), ai: false }).collect();
    let mut sim = Sim::new(base.types.clone(), base.data.clone(), &map, &MapInfo::default(), 0, &setup, 7);
    for p in &mut sim.players {
        p.endless = true;
    }
    let plane = put(&mut sim, "BOMBER", 0, 200, 200);
    let home = put(&mut sim, "TANK", 0, 1400, 1500);
    let across = put(&mut sim, "TANK", 0, 1900, 300);
    let up = put(&mut sim, "TANK", 0, 300, 1720);
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let (post, foot) = (FxVec3::from_ints(150, 60, 150), FxVec3::from_ints(300, 60, 1576));
    for (unit, from) in [(home, post), (across, post), (up, foot)] {
        ai.riders.push(crate::transport::Rider { unit, transport: plane, aboard: true, since: 0, from });
    }
    ai.run_transports(&sim, &ai.survey(&sim), &mut Vec::new());
    assert!(ai.riders.is_empty());
    assert!(!ai.landed.contains(&home), "set down on the ground it was picked up from: home again");
    assert!(ai.landed.contains(&across), "set down across the water: landed over there");
    assert!(ai.landed.contains(&up), "set down up the cliff from the foot of it: landed up there");
}
