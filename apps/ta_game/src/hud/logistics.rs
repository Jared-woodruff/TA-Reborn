//! TA Reborn's logistics in words (docs/MODDING.md: air transports with slots, teleporting, drones,
//! factories that move; and what comes out of a unit as it is destroyed, whose it is to build and
//! whether it can be captured), for the information page (F1) and the enhancements' lists.

use ta_sim::defs::Enhancement;
use ta_sim::sim::drones::DroneSpec;
use ta_sim::sim::spawns::SpawnSpec;
use ta_sim::sim::teleport::Teleport;
use ta_sim::{Fx, Sim, Unit, UnitType};
use ta_ui::i18n::{t, tf};

fn whole(v: Fx) -> String {
    format!("{:.0}", v.to_f32())
}

/// A teleport's charge, in words: its energy and seconds (and so much more a pixel of the way).
fn teleport_line(teleport: &Teleport) -> String {
    let secs = format!("{:.1}", teleport.ticks.to_f32() / 30.0);
    if teleport.energy_per_px > Fx::ZERO || teleport.ticks_per_px > Fx::ZERO {
        tf("Teleports anywhere: {energy} energy and {secs} s, more the farther it goes", &[("energy", &whole(teleport.energy)), ("secs", &secs)])
    } else {
        tf("Teleports anywhere: {energy} energy and {secs} s", &[("energy", &whole(teleport.energy)), ("secs", &secs)])
    }
}

/// Drones kept, in words: how many of what, and how long one lost takes to make again.
fn drone_line(sim: &Sim, d: &DroneSpec) -> String {
    let name = crate::chat::unit_label(sim, d.unit_type);
    let secs = format!("{:.0}", d.rebuild_work as f64 / 65536.0 / 30.0);
    tf("Keeps {n} drones ({name}): one lost made again in {secs} s", &[("n", &d.count), ("name", &name), ("secs", &secs)])
}

/// The lines of a type's (or a unit's, with its enhancements) logistics: an air transport's slots,
/// its teleport, its drones, a factory that moves.
pub(crate) fn lines(sim: &Sim, ty: &UnitType, unit: Option<&Unit>) -> Vec<String> {
    let mut out = Vec::new();
    if ty.has_slots() {
        let count = |from: u32, to: u32| ty.transport_slots.iter().filter(|s| s.class >= from && s.class <= to).count();
        out.push(tf(
            "Its passengers hang under it, in slots: {small} small, {medium} medium, {large} large",
            &[("small", &count(1, 1)), ("medium", &count(2, 2)), ("large", &count(3, u32::MAX))],
        ));
    }
    let teleport = match unit {
        Some(u) => sim.teleport_of(u),
        None => ty.teleport,
    };
    if let Some(teleport) = teleport {
        out.push(teleport_line(&teleport));
    }
    let drones = match unit {
        Some(u) => sim.wanted_drones(u),
        None => ty.drones.clone(),
    };
    out.extend(drones.iter().map(|d| drone_line(sim, d)));
    if ty.build_standing {
        out.push(t("A factory that moves: builds its units on itself, standing still").to_string());
    } else if ty.mobile_factory {
        out.push(t("A factory that moves: builds its units on itself as it goes").to_string());
    }
    out
}

/// Units that come out of another, each with the ticks until it would (`name`: what a type of unit is
/// called): in words by that time, the soonest first ("5 × Crawler, 1 × Trooper").
pub(super) fn come_out<'a>(kinds: impl Iterator<Item = (&'a SpawnSpec, u64)>, name: &dyn Fn(usize) -> String) -> Vec<(u64, String)> {
    let mut out: std::collections::BTreeMap<u64, Vec<String>> = Default::default();
    for (k, left) in kinds {
        out.entry(left).or_default().push(format!("{} × {}", k.count, name(k.unit_type)));
    }
    out.into_iter().map(|(left, units)| (left, units.join(", "))).collect()
}

/// What a mod says of a type's making and its end: whose it is to build, what comes out of it once it
/// is destroyed, that nobody captures it. Of a `unit` in play, what comes out of it now and what would
/// later: a weapon that took it over may have left something in it ([`Sim::lets_out`]).
pub(crate) fn fate_lines(sim: &Sim, ty: &UnitType, unit: Option<&Unit>) -> Vec<String> {
    let mut out = Vec::new();
    if !ty.def.only_side.is_empty() {
        let sides: Vec<String> = ty.def.only_side.iter().map(|s| ta_ui::i18n::td(s).to_string()).collect();
        out.push(tf("Built only by {sides}", &[("sides", &sides.join(", "))]));
    }
    let name = |id: usize| crate::chat::unit_label(sim, id);
    let out_of = match unit {
        Some(u) => come_out(sim.lets_out(u), &name),
        None => come_out(ty.death_spawn.iter().map(|k| (k, 0)), &name),
    };
    for (left, units) in out_of {
        out.push(if left == 0 {
            tf("Destroyed, it lets out {units}", &[("units", &units)])
        } else {
            tf("Destroyed in {secs} s or later, it lets out {units}", &[("units", &units), ("secs", &left.div_ceil(30))])
        });
    }
    if !ty.def.capturable {
        out.push(t("Cannot be captured").to_string());
    }
    out
}

/// What an enhancement gives of the logistics: a teleport, drones.
pub(crate) fn enhancement_lines(sim: &Sim, e: &Enhancement) -> Vec<String> {
    e.teleport.as_ref().map(teleport_line).into_iter().chain(e.drones.iter().map(|d| drone_line(sim, d))).collect()
}
