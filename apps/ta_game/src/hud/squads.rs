//! Units that come by the squad (`SquadSize`) as the interface tells of them: what an order for one costs, the
//! mark on its picture, and the words of the unit page, those of units that raise wrecks by going into them among
//! them (`ta_sim`'s `sim/squads.rs` and `sim/raise.rs`).

use egui::{Align2, Color32, Pos2, Rect};
use ta_sim::{Fx, UnitType};
use ta_ui::i18n::{t, tf};

use crate::theme::*;

/// What one order for `kind` costs at a builder of the type `maker`, metal and energy: all of the squad's.
pub(crate) fn price(kind: &UnitType, maker: &UnitType) -> (Fx, Fx) {
    let squad = kind.made_at_once(maker) as i64;
    (kind.cost_metal * squad, kind.cost_energy * squad)
}

/// What is said of an order that makes `squad` of a unit, if it is more than one.
pub(crate) fn made_line(squad: u32) -> Option<String> {
    (squad > 1).then(|| tf("A squad of {count}, made one after another", &[("count", &squad)]))
}

/// How many an order makes, on the picture's top left corner, where it is more than one.
pub(crate) fn stamp(painter: &egui::Painter, rect: Rect, squad: u32) {
    if squad > 1 {
        let (at, words) = (rect.left_top() + egui::vec2(5.0, 3.0), format!("×{squad}"));
        let size = (rect.width() * 0.2).clamp(11.0, 16.0);
        painter.text(Pos2::new(at.x + 1.0, at.y + 1.0), Align2::LEFT_TOP, &words, strong(size), Color32::from_black_alpha(230));
        painter.text(at, Align2::LEFT_TOP, &words, strong(size), pal().text_bright);
    }
}

/// What the unit page says of how a unit keeps with others of its kind, and of the wrecks it raises.
pub(crate) fn lines(ty: &UnitType) -> Vec<String> {
    let mut out = Vec::new();
    if ty.squad > 1 {
        out.push(tf("Made in squads of {count}, which count as one unit and are selected together", &[("count", &ty.squad)]));
    }
    if ty.loose {
        out.push(t("In loose order: your units that move so pass through each other").to_string());
    }
    if let Some(raise) = ty.raises {
        let pct = format!("{:.0}", (raise.health * 100).to_f32());
        out.push(tf("Goes into a wreck, raises it as the unit it was at {pct}% of its health, and is used up", &[("pct", &pct)]));
        if raise.range > Fx::ZERO {
            out.push(tf("Goes for wrecks within {range} by itself", &[("range", &raise.range.to_int())]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::raising::{pairs, who_goes};
    use ta_sim::{Command, FxVec3, Sim, UnitId};

    /// A battle of two with a lab, mites that come by the squad and raise wrecks, and a tank that leaves one.
    fn battle() -> Sim {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-squad-words-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let goes = "CanMove=1; MaxVelocity=2; FootprintX=1; FootprintZ=1; MaxDamage=100; BuildTime=100;";
        let files = [
            ("units/lab.fbi", "[UNITINFO] { UnitName=LAB; Builder=1; WorkerTime=100; FootprintX=3; FootprintZ=3; MaxDamage=1000; }".to_string()),
            ("units/van.fbi", format!("[UNITINFO] {{ UnitName=VAN; Builder=1; WorkerTime=100; CanResurrect=1; {goes} }}")),
            ("units/mite.fbi", format!("[UNITINFO] {{ UnitName=MITE; Name=Mite; BuildCostMetal=10; BuildCostEnergy=200; SquadSize=5; LooseOrder=1; RaisesWrecks=1; RaiseHealth=0.25; RaiseRange=160; {goes} }}")),
            ("units/tank.fbi", format!("[UNITINFO] {{ UnitName=TANK; Name=Tank; BuildCostMetal=100; Corpse=TANK_DEAD; {goes} }}")),
            ("features/wrecks.tdf", "[TANK_DEAD] { footprintx=1; footprintz=1; blocking=1; reclaimable=1; damage=500; metal=50; }".to_string()),
            ("download/lab.tdf", "[MENUENTRY1] { UNITMENU=LAB; MENU=2; BUTTON=1; UNITNAME=MITE; }".to_string()),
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
        Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7)
    }

    fn put(sim: &mut Sim, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
        let kind = sim.types.id(name).unwrap();
        sim.spawn_unit(kind, owner, FxVec3::from_ints(x, 60, z), 0, true).unwrap()
    }

    /// A factory's order is for the whole squad, at the whole squad's price, and the build menu's hint says so;
    /// a constructor makes one. The unit page tells the rest.
    #[test]
    fn a_squad_is_offered_at_its_price() {
        let mut sim = battle();
        let kind = |name: &str| sim.types.by_name(name).unwrap();
        let (lab, van, mite, tank) = (kind("LAB"), kind("VAN"), kind("MITE"), kind("TANK"));
        assert_eq!(price(mite, lab), (Fx::from_int(50), Fx::from_int(1000)));
        assert_eq!(price(mite, van), (Fx::from_int(10), Fx::from_int(200)), "one by one");
        let tip = crate::hud::build_tip::BuildTip::of(&sim, mite.id, lab);
        assert_eq!((tip.metal.as_str(), tip.facts[0].as_str()), ("50", "A squad of 5, made one after another"));
        assert!(!crate::hud::build_tip::BuildTip::of(&sim, tank.id, lab).facts.iter().any(|f| f.contains("squad")));
        assert_eq!(lines(mite), [
            "Made in squads of 5, which count as one unit and are selected together",
            "In loose order: your units that move so pass through each other",
            "Goes into a wreck, raises it as the unit it was at 25% of its health, and is used up",
            "Goes for wrecks within 160 by itself",
        ]);
        assert!(lines(tank).is_empty());

        // What is under way: of the whole squad, from its first to its last.
        let mite = mite.id;
        for p in 0..2 {
            sim.set_starting_resources(p, Fx::from_int(10_000), Fx::from_int(10_000));
        }
        let lab = put(&mut sim, "LAB", 0, 480, 480);
        sim.step(&[Command::Produce { player: 0, factory: lab, type_id: mite, count: 1 }]);
        assert_eq!(sim.order_under_way(sim.unit(lab).unwrap()), None, "nothing stands on the pad yet");
    }

    /// Of those used up by it one goes into each wreck, the nearest; those with a nanolathe are told of any.
    #[test]
    fn one_goes_into_each_wreck() {
        let mut sim = battle();
        let tanks = [200, 400].map(|x| put(&mut sim, "TANK", 1, x, 300));
        let mites: Vec<UnitId> = [390, 230, 600].iter().map(|&x| put(&mut sim, "MITE", 0, x, 340)).collect();
        let van = put(&mut sim, "VAN", 0, 800, 300);
        for id in tanks {
            sim.step(&[Command::SelfDestruct { player: 1, units: vec![id] }]);
        }
        for id in &mites {
            sim.step(&[Command::SetStates { player: 0, units: vec![*id], fire: None, movement: Some(0) }]);
        }
        for _ in 0..200 {
            sim.step(&[]);
        }
        let wrecks: Vec<usize> = (0..sim.features.len()).filter(|&f| sim.raised_from(f).is_some()).collect();
        assert_eq!(wrecks.len(), 2, "two wrecks lie there");
        let at = |f: usize| sim.features[f].pos.x.to_int();
        let sent: Vec<(UnitId, i64)> = pairs(&sim, &mites, &wrecks).into_iter().map(|(id, f)| (id, at(f) / 200 * 200)).collect();
        assert_eq!(sent, [(mites[0], 400), (mites[1], 200)], "the nearest to each, the third to none");
        assert_eq!(pairs(&sim, &mites[..1], &wrecks).len(), 1);
        let all: Vec<UnitId> = mites.iter().copied().chain([van]).collect();
        assert_eq!(who_goes(&sim, all, wrecks[0]).len(), 2, "the van and one of the mites");
    }
}
