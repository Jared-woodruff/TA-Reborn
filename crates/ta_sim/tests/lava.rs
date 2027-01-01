//! Nothing goes through the lava of a lava world (`lavaworld` in its OTA, `World::lava`): every kind of unit that moves over the
//! ground, sent about in crowds and into the lava itself, under TA's movement and TA Reborn's. Two of the maps have lakes of it
//! lying at the very level of the sea, which units once drove across.
//!
//! `cargo test --release -p ta_sim --test lava -- --nocapture` tells how near they came to it (`TA_TEST_MAP=<map>` one map alone,
//! `TA_TEST_MINUTES`; `TA_TEST_MOD=<absolute mod folder>` with a mod's units and maps).

use std::collections::BTreeMap;
use std::sync::Arc;

use ta_data::{GameData, MapInfo};
use ta_formats::tdf;
use ta_formats::tnt::TntMap;
use ta_sim::rng::Rng;
use ta_sim::world::{MoveSpec, MoveSpecExt as _, World};
use ta_sim::{Command, Fx, FxVec3, Locomotion, Order, PlayerSetup, Sim, UnitId, UnitTypes};

#[test]
fn nothing_goes_through_lava() {
    let Ok(install) = ta_vfs::install::discover(None) else { return };
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    vfs.mount_builtin();
    if let Ok(folder) = std::env::var("TA_TEST_MOD") {
        vfs.mount_mod_dir(std::path::Path::new(&folder), "mod").unwrap();
    }
    let data = Arc::new(GameData::load(&vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let movers: Vec<usize> = (0..types.types.len())
        .filter(|&t| {
            let t = types.get(t);
            matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval) && t.max_speed > Fx::ZERO
        })
        .collect();
    let minutes: f64 = std::env::var("TA_TEST_MINUTES").ok().and_then(|m| m.parse().ok()).unwrap_or(1.0);
    let only = std::env::var("TA_TEST_MAP").ok();
    for map_name in ["Spire Sports", "Capture Hanan Base", "Lava Run", "Kill the Middle", "Cinder Basin", "Embergate"].into_iter().filter(|_| only.is_none()).chain(only.as_deref()) {
        let map = TntMap::parse(&vfs.read(&format!("maps/{map_name}.tnt")).unwrap()).unwrap();
        let info = MapInfo::from_ota(&tdf::parse_bytes(&vfs.read(&format!("maps/{map_name}.ota")).unwrap()));
        assert!(info.lava_world, "{map_name} is a lava world");
        // The cells well inside the lava: they and those round them all lie at its level or under it.
        let (cw, ch) = (map.width as i64, map.height as i64);
        let low = |x: i64, z: i64| map.heights[(z.clamp(0, ch - 1) * cw + x.clamp(0, cw - 1)) as usize] as i32 <= map.sea_level;
        let inside: Vec<bool> = (0..ch).flat_map(|z| (0..cw).map(move |x| (x, z))).map(|(x, z)| (-1..=2).all(|dz| (-1..=2).all(|dx| low(x + dx, z + dz)))).collect();
        for modern in [false, true] {
            let players: Vec<PlayerSetup> = (0..2)
                .map(|i| PlayerSetup { side: ["ARM", "CORE"][i].into(), color: i as u8, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false })
                .collect();
            let mut sim = Sim::new(types.clone(), data.clone(), &map, &info, 0, &players, 3);
            (sim.local_avoidance, sim.group_formations) = (modern, modern);
            let (w, h) = (map.width_px() as i32, map.height_px() as i32);
            let mut rng = Rng::new(11);
            let mut somewhere = || (rng.range_i32(100, w - 100) as i64, rng.range_i32(100, h - 200) as i64);
            let mut units: Vec<UnitId> = Vec::new();
            for k in 0..240 {
                let t = movers[k * 7 % movers.len()];
                let spec = MoveSpec::for_type(types.get(t), &data.move_classes);
                // (Where it can stand: a ship nowhere.)
                let Some((x, z)) = (0..200).map(|_| somewhere()).find(|&(x, z)| {
                    sim.world.passable(&spec, World::pos_to_anchor(FxVec3::from_ints(x, 0, z), types.get(t).footprint), None)
                }) else { continue };
                units.extend(sim.spawn_unit(t, 0, FxVec3::from_ints(x, 0, z), 0, true));
            }
            assert!(units.len() > 100, "{map_name}: {} units found room", units.len());
            let (mut moved, mut edge) = (Fx::ZERO, 0);
            let mut through: BTreeMap<String, u64> = BTreeMap::new();
            for tick in 0..(minutes * 1800.0) as u64 {
                let mut commands = Vec::new();
                if tick % 300 == 0 {
                    for group in units.chunks(8) {
                        let (x, z) = somewhere();
                        commands.push(Command::Order { player: 0, units: group.to_vec(), order: Order::Move(FxVec3::from_ints(x, 0, z)), queue: false });
                    }
                }
                sim.step(&commands);
                sim.take_events();
                for u in units.iter().filter_map(|&id| sim.unit(id)) {
                    moved += u.speed;
                    edge += (sim.world.height_at(u.pos.x, u.pos.z) <= sim.world.sea_level) as u64;
                    let (x, z) = ((u.pos.x.to_int() / 16).clamp(0, cw - 1), (u.pos.z.to_int() / 16).clamp(0, ch - 1));
                    if inside[(z * cw + x) as usize] {
                        *through.entry(types.get(u.type_id).name.clone()).or_default() += 1;
                    }
                }
            }
            println!(
                "{map_name:<18} {}: {} units went {:.0} px each; {edge} ticks with one's middle over the lava's edge, in it: {through:?}",
                if modern { "TA Reborn's movement" } else { "TA's movement       " },
                units.len(),
                moved.to_f32() / units.len() as f32,
            );
            assert!(moved > Fx::from_int(units.len() as i64 * 300), "{map_name}: they get about");
            assert!(through.is_empty(), "{map_name}: in the lava, by kind: {through:?}");
        }
    }
}
