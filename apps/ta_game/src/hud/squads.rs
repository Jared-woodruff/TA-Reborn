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
    use crate::game::raising;
    use ta_sim::{Command, FxVec3, Order, Sim, UnitId};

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

    /// Of those used up by it one goes into each wreck, the nearest that no other wreck uses up first: by the
    /// orders it has, and by those on their way to it.
    #[test]
    fn one_goes_into_each_wreck() {
        let mut sim = battle();
        let tanks = [200, 400].map(|x| put(&mut sim, "TANK", 1, x, 300));
        let mites: Vec<UnitId> = [390, 230, 600].iter().map(|&x| put(&mut sim, "MITE", 0, x, 340)).collect();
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
        let (left, right) = if sim.features[wrecks[0]].pos.x < sim.features[wrecks[1]].pos.x { (wrecks[0], wrecks[1]) } else { (wrecks[1], wrecks[0]) };
        let sent = |sim: &Sim, units: &[UnitId], wrecks: &[usize], queue: bool, waiting: &[Command]| raising::sent(sim, units, wrecks, queue, &raising::promised(sim, units, waiting.iter()));
        let raise = |id: UnitId, wreck: usize, queue: bool| Command::Order { player: 0, units: vec![id], order: Order::Resurrect(wreck), queue };
        let stop = |id: UnitId| Command::Order { player: 0, units: vec![id], order: Order::Stop, queue: false };
        assert_eq!(sent(&sim, &mites, &wrecks, false, &[]), [(mites[0], right), (mites[1], left)], "the nearest to each, the third to none");
        assert_eq!(sent(&sim, &mites[..1], &wrecks, false, &[]).len(), 1);

        // Two of them, the same the nearer to both wrecks, sent into one after the other.
        let two = [mites[0], mites[2]];
        assert_eq!(sent(&sim, &two, &[right], true, &[]), [(two[0], right)]);
        for queue in [false, true] {
            let first = raise(two[0], right, queue);
            assert_eq!(sent(&sim, &two, &[left], queue, &[first.clone()]), [(two[1], left)], "the first has its wreck");
            assert!(sent(&sim, &two, &[left], true, &[first.clone(), raise(two[1], right, queue)]).is_empty(), "both have");
            assert_eq!(sent(&sim, &two, &[left], queue, &[first.clone(), stop(two[0])]), [(two[0], left)], "told to stop since");
            // The wreck it is to raise already: to it again, or to nobody.
            assert_eq!(sent(&sim, &two, &[right], queue, &[first]), if queue { vec![] } else { vec![(two[0], right)] });
        }
        assert_eq!(sent(&sim, &two[..1], &[left], false, &[raise(two[0], right, false)]), [(two[0], left)], "the only one there is, told otherwise");
        // The same once the order has come.
        sim.step(&[raise(two[0], right, false)]);
        assert_eq!(sent(&sim, &two, &[left], true, &[]), [(two[1], left)]);
        assert_eq!(sent(&sim, &two, &[left, right], false, &[]), [(two[0], right), (two[1], left)]);
    }

    /// One order sends 256 of an army into as many wrecks, each into one of its own.
    #[test]
    fn an_order_sends_so_many_into_wrecks() {
        let mut sim = battle();
        sim.unit_limit = u32::MAX;
        let mites: Vec<UnitId> = (0..3000).map(|k| put(&mut sim, "MITE", 0, 20 + (k % 60) * 16, 20 + (k / 60) * 16)).collect();
        let wrecks: Vec<usize> = (0..400).map(|k| sim.place_feature("TANK_DEAD", FxVec3::from_ints(24 + (k % 20) * 48, 60, 24 + (k / 20) * 48), 0).unwrap()).collect();
        let sent = raising::sent(&sim, &mites, &wrecks, false, &Default::default());
        let units: std::collections::HashSet<UnitId> = sent.iter().map(|s| s.0).collect();
        let raised: std::collections::HashSet<usize> = sent.iter().map(|s| s.1).collect();
        assert_eq!((sent.len(), units.len(), raised.len()), (256, 256, 256));
    }
}
