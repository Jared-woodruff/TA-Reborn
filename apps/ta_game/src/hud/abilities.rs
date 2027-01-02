//! TA Reborn's abilities in words (docs/MODDING.md, "Abilities"), for the information page (F1) and
//! the enhancements' lists: a type's or an enhancement's jamming, stealth fields, remote viewing and
//! regeneration aura, what an enhancement makes and takes, a weapon's minimum range and stun, what it
//! takes over and that it uses its unit up, a weapon toggle.

use ta_sim::defs::{Abilities, Enhancement};
use ta_sim::{Fx, UnitType, WeaponType};
use ta_ui::i18n::{t, tf};

fn whole(v: Fx) -> String {
    format!("{:.0}", v.to_f32())
}

/// The lines of `abilities` that TA's own keys do not tell (`with_jamming`: an enhancement's
/// jamming too; a type's is told from its file's keys).
pub(crate) fn lines(abilities: &Abilities, with_jamming: bool) -> Vec<String> {
    let mut out = Vec::new();
    if with_jamming && abilities.radar_jam > 0 {
        out.push(tf("Jams radar {range}", &[("range", &abilities.radar_jam)]));
    }
    if with_jamming && abilities.sonar_jam > 0 {
        out.push(tf("Jams sonar {range}", &[("range", &abilities.sonar_jam)]));
    }
    if abilities.radar_field > 0 {
        out.push(tf("Stealth field {range}: its side's units round it hidden from radar", &[("range", &abilities.radar_field)]));
    }
    if abilities.sonar_field > 0 {
        out.push(tf("Sonar stealth field {range}: its side's units round it hidden from sonar", &[("range", &abilities.sonar_field)]));
    }
    if let Some(view) = abilities.remote_view {
        out.push(tf("Views from afar: {range} round a place, for {energy} energy a second", &[("range", &whole(view.radius)), ("energy", &whole(view.energy * 30))]));
    }
    if let Some(aura) = abilities.aura {
        let rate = if aura.share > Fx::ZERO {
            let share = format!("{:.1}", aura.share.to_f32() * 100.0);
            if aura.rate > Fx::ZERO { tf("{share}% of their health a second, {rate} at most", &[("share", &share), ("rate", &whole(aura.rate))]) } else { tf("{share}% of their health a second", &[("share", &share)]) }
        } else {
            tf("{rate} hit points a second", &[("rate", &whole(aura.rate))])
        };
        out.push(tf("Mends its side's units within {range}: {rate}", &[("range", &whole(aura.radius)), ("rate", &rate)]));
    }
    // (Its shield, a bubble or a personal one: `shield.rs`.)
    if let Some(shield) = &abilities.shield {
        out.extend(super::shield::lines(shield));
    }
    out
}

/// A type's weapon toggle, in words.
pub(crate) fn toggle_line(ty: &UnitType) -> Option<String> {
    let toggle = ty.def.toggle.as_ref().filter(|_| ty.abilities.toggle.is_some())?;
    Some(tf("Weapon toggle: {name}", &[("name", &ta_ui::i18n::td(&toggle.name))]))
}

/// What an enhancement makes and takes a second.
pub(crate) fn production_lines(e: &Enhancement) -> Vec<String> {
    let mut out = Vec::new();
    if e.metal_make > Fx::ZERO {
        out.push(tf("Makes {rate} metal a second", &[("rate", &format!("{:.1}", (e.metal_make * 30).to_f32()))]));
    }
    if e.energy_make > Fx::ZERO {
        out.push(tf("Makes {rate} energy a second", &[("rate", &whole(e.energy_make * 30))]));
    }
    if e.upkeep > Fx::ZERO {
        out.push(tf("Uses {rate} energy a second", &[("rate", &whole(e.upkeep * 30))]));
    }
    out
}

/// What is special about a weapon of TA Reborn's: its minimum range, its stun, that it takes over what
/// it would destroy (and what comes out of that in its turn; `name`: what a type of unit is called),
/// that it uses up the unit firing it.
pub(crate) fn weapon_lines(w: &WeaponType, name: &dyn Fn(usize) -> String) -> Vec<String> {
    let mut out = Vec::new();
    if w.min_range > Fx::ZERO {
        out.push(tf("Fires no nearer than {range}", &[("range", &whole(w.min_range))]));
    }
    if let Some(stun) = w.stun {
        out.push(tf("Stuns for {secs} s", &[("secs", &format!("{:.1}", stun.ticks as f32 / 30.0))]));
    }
    if let Some(take) = &w.takeover {
        out.push(tf("Takes over what it would destroy, at {pct}% of its health", &[("pct", &whole(take.health * 100))]));
        for (after, units) in super::logistics::come_out(take.spawns.iter().map(|k| (k, k.after)), name) {
            out.push(if after == 0 {
                tf("What it took lets out {units} once destroyed", &[("units", &units)])
            } else {
                tf("What it took {secs} s ago or earlier lets out {units} once destroyed", &[("units", &units), ("secs", &after.div_ceil(30))])
            });
        }
    }
    if w.def.dies_on_hit {
        out.push(t("Uses up its own unit as it hits an enemy").to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::logistics::fate_lines;
    use ta_sim::{Command, FxVec3, Order, Sim, Target};

    /// A weapon that takes over what it would destroy says so, and what comes out of that; what it took keeps
    /// its colours and says what it lets out and from when on, as does a kind of unit that always does.
    #[test]
    fn what_takes_over_and_what_was_taken_say_so() {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-takeover-words-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let files = [
            ("units/biter.fbi", "[UNITINFO] { UnitName=BITER; Name=Biter; MaxDamage=1000; SightDistance=600; CanAttack=1; Weapon1=BITE; }"),
            ("units/tank.fbi", "[UNITINFO] { UnitName=TANK; Name=Tank; MaxDamage=1000; SightDistance=600; [DEATHSPAWN] { Unit=CREW; Count=2; } }"),
            ("units/crew.fbi", "[UNITINFO] { UnitName=CREW; Name=Trooper; MaxDamage=100; }"),
            ("units/crawler.fbi", "[UNITINFO] { UnitName=CRAWLER; Name=Crawler; MaxDamage=100; }"),
            (
                "weapons/bite.tdf",
                "[BITE] { range=400; reloadtime=1; weaponvelocity=400; tolerance=65535; rendertype=0; lineofsight=1; captureonkill=1; capturehealth=0.25; capturecolors=1; diesonhit=1;
                 [CAPTURESPAWN] { [A] { Unit=CRAWLER; Count=5; After=60; } [B] { Unit=CREW; } } [DAMAGE] { default=5000; } }",
            ),
        ];
        for (path, text) in files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let cells = 64 * 64;
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; cells], features: vec![ta_formats::tnt::FEATURE_NONE; cells], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players: Vec<ta_sim::PlayerSetup> = [3, 7].into_iter().map(|color| ta_sim::PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
        let mut sim = Sim::new(types.clone(), data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let kind = |name: &str| types.by_name(name).unwrap();
        let label = |id: usize| crate::chat::unit_label(&sim, id);
        assert_eq!(weapon_lines(sim.weapon_types.get(kind("BITER").weapons[0].unwrap()), &label), [
            "Takes over what it would destroy, at 25% of its health",
            "What it took lets out 1 × Trooper once destroyed",
            "What it took 60 s ago or earlier lets out 5 × Crawler once destroyed",
            "Uses up its own unit as it hits an enemy",
        ]);
        assert_eq!(fate_lines(&sim, kind("TANK"), None), ["Destroyed, it lets out 2 × Trooper"]);

        let at = |x: i64| FxVec3::from_ints(x, 60, 496);
        let biter = sim.spawn_unit(kind("BITER").id, 0, at(304), 0, true).unwrap();
        let tank = sim.spawn_unit(kind("TANK").id, 1, at(496), 0, true).unwrap();
        sim.step(&[]);
        assert_eq!(crate::scene::colour_worn(&sim, sim.unit(tank).unwrap()), 7);
        sim.step(&[Command::Order { player: 0, units: vec![biter], order: Order::Attack(Target::Unit(tank)), queue: false }]);
        let mut career = crate::profile_progress::MatchProgress::default();
        for _ in 0..90 {
            sim.step(&[]);
            for event in sim.take_events() {
                career.note(&event, &sim, 0);
            }
            if sim.unit(tank).unwrap().owner == 0 {
                break;
            }
        }
        assert_eq!(career.captures(), 1, "a capture in the player's career");
        let u = sim.unit(tank).unwrap();
        assert_eq!((u.owner, crate::scene::colour_worn(&sim, u)), (0, 7), "ours, in the colours it had");
        assert_eq!(fate_lines(&sim, kind("TANK"), Some(u)), ["Destroyed, it lets out 2 × Trooper, 1 × Trooper", "Destroyed in 60 s or later, it lets out 5 × Crawler"]);
    }
}
