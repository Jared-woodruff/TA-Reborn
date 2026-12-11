//! What a soak battle counts units as: their tier, their place in the tech tree audit and in the
//! army, by their properties (a mod's units too).

use ta_sim::{Fx, Locomotion, Sim};

/// A unit type's tier: its LEVELn (or a mod's LEVn) tag, 1 to 3.
pub fn tier(t: &ta_sim::UnitType) -> u8 {
    t.def.category.split_whitespace().filter_map(|token| {
        let token = token.to_ascii_uppercase();
        token.strip_prefix("LEVEL").or_else(|| token.strip_prefix("LEV"))?.parse::<u8>().ok().filter(|l| (1..=5).contains(l)).map(|l| l.min(3))
    }).max().unwrap_or(1)
}

/// What the tech tree audit counts a finished unit as, by its properties (a mod's units too):
/// factories by tier, strategic buildings, artillery, experimentals and the army by tier; none
/// for the rest (constructors, economy, small towers, the Commander).
pub fn audit_kind(sim: &Sim, type_id: usize) -> Option<&'static str> {
    let t = sim.types.get(type_id);
    if t.def.is_commander {
        return None;
    }
    let weapons: Vec<&ta_sim::WeaponType> = t.weapons.iter().flatten().map(|&w| sim.weapon_types.get(w)).collect();
    let cost = (t.cost_metal + t.cost_energy / 60).to_int();
    let nuclear = |w: &&ta_sim::WeaponType| w.def.stockpile && w.command_fire && w.def.targetable_classes() & ta_sim::STRATEGIC_CLASS != 0;
    let anti = |w: &&ta_sim::WeaponType| w.def.interceptor && w.def.interceptor_classes() & ta_sim::STRATEGIC_CLASS != 0;
    let gun = |w: &&ta_sim::WeaponType| w.hits_ground && !w.def.stockpile && !w.def.interceptor && !w.command_fire && w.default_damage > Fx::ZERO;
    let tier = tier(t);
    if t.locomotion == Locomotion::Static {
        if sim.types.makes_units(t) {
            return Some(["factory T1", "factory T2", "factory T3"][tier as usize - 1]);
        }
        if weapons.iter().any(nuclear) {
            return Some("nuclear silo");
        }
        if weapons.iter().any(|w| w.def.stockpile && w.command_fire) {
            return Some("other silo");
        }
        if weapons.iter().any(anti) {
            return Some("anti-nuke");
        }
        if weapons.iter().any(|w| gun(w) && w.range >= Fx::from_int(2000)) {
            return Some("long-range gun");
        }
        if weapons.iter().any(gun) && cost >= 2000 {
            return Some("heavy defence");
        }
        return None;
    }
    let armed = weapons.iter().any(|w| gun(w) || w.hits_air && !w.def.interceptor && w.default_damage > Fx::ZERO);
    // (One that builds units too, Forged Alliance's Fatboy, is an experimental all the same; one
    // that puts up buildings, its support commanders, a constructor.)
    if armed && cost >= 5000 && !constructs(sim, t) {
        return Some("experimental");
    }
    if t.is_builder {
        return None;
    }
    if weapons.iter().any(anti) {
        return Some("mobile anti-nuke");
    }
    if !armed {
        return None;
    }
    let artillery = weapons.iter().any(|w| gun(w) && matches!(w.trajectory, ta_sim::Trajectory::Ballistic | ta_sim::Trajectory::Guided) && w.range >= Fx::from_int(600));
    Some(match (t.locomotion, tier) {
        (Locomotion::Ground | Locomotion::Hover, _) if artillery => "mobile artillery",
        (Locomotion::Air, 1) => "aircraft T1",
        (Locomotion::Air, 2) => "aircraft T2",
        (Locomotion::Air, _) => "aircraft T3",
        (Locomotion::Naval, 1) => "ships T1",
        (Locomotion::Naval, 2) => "ships T2",
        (Locomotion::Naval, _) => "ships T3",
        (_, 1) => "army T1",
        (_, 2) => "army T2",
        _ => "army T3",
    })
}

/// A builder that puts up buildings (a constructor, the factions' support commanders among them),
/// not one that turns out units (Forged Alliance's Fatboy).
pub fn constructs(sim: &Sim, t: &ta_sim::UnitType) -> bool {
    t.is_builder && t.ai_build_options.iter().any(|&o| sim.types.get(o).locomotion == Locomotion::Static)
}

/// A unit type's place in the army: 0 to 2 its tier (`tier`), 3 an experimental (armed, mobile,
/// costing 5,000 or more: TA's Krogoth, Forged Alliance's Monkeylord, and its Fatboy, a factory
/// on tracks); none for what is no part of the army (buildings, constructors, the Commanders,
/// unarmed units).
pub fn army_tier(sim: &Sim, type_id: usize) -> Option<usize> {
    let t = sim.types.get(type_id);
    if t.locomotion == Locomotion::Static || t.def.is_commander || constructs(sim, t) {
        return None;
    }
    let armed = t.weapons.iter().flatten().any(|&w| {
        let w = sim.weapon_types.get(w);
        !w.def.interceptor && w.default_damage > Fx::ZERO
    });
    if !armed {
        return None;
    }
    if (t.cost_metal + t.cost_energy / 60).to_int() >= 5000 {
        return Some(3);
    }
    (!t.is_builder).then(|| tier(t) as usize - 1)
}

/// A player's finished army by tier (`army_tier`): how many, and what they cost.
pub fn army_by_tier(sim: &Sim, player: u8) -> ([u32; 4], [i64; 4]) {
    let (mut count, mut cost) = ([0u32; 4], [0i64; 4]);
    for u in sim.units().filter(|u| u.owner == player && !u.dead && u.is_complete()) {
        if let Some(k) = army_tier(sim, u.type_id) {
            let t = sim.unit_type(u);
            count[k] += 1;
            cost[k] += (t.cost_metal + t.cost_energy / 60).to_int();
        }
    }
    (count, cost)
}

/// A player's big projects under way: experimentals (in a factory or in the field), missile silos
/// and anti-missile defences going up, each with how far along it is and how many are at work on
/// it (its factory among them); and its strategic silos standing, with the missiles they hold and
/// how far along the next is.
pub fn projects_under_way(sim: &Sim, player: u8) -> String {
    let mut out: Vec<String> = Vec::new();
    for u in sim.units().filter(|u| u.owner == player && !u.dead) {
        let t = sim.unit_type(u);
        let missiles = t.weapons.iter().flatten().any(|&w| {
            let w = sim.weapon_types.get(w);
            w.def.stockpile && (w.command_fire || w.def.interceptor)
        });
        if u.is_complete() {
            let strategic = t.weapons.iter().flatten().any(|&w| {
                let w = sim.weapon_types.get(w);
                w.def.stockpile && w.command_fire && w.def.targetable_classes() & ta_sim::STRATEGIC_CLASS != 0
            });
            if t.locomotion == Locomotion::Static && strategic {
                out.push(format!("{} standing, {} missiles and the next {:.0}%", t.name, u.stockpile, u.stockpile_progress.to_f32() * 100.0));
            }
            continue;
        }
        if army_tier(sim, u.type_id) != Some(3) && !(t.locomotion == Locomotion::Static && missiles) {
            continue;
        }
        let hands = sim.units().filter(|h| h.owner == player && h.build.is_some_and(|b| b.target == u.id)).count();
        out.push(format!("{} {:.0}% ({} at it)", t.name, u.build_progress.to_f32() * 100.0, hands));
    }
    out.join(", ")
}
