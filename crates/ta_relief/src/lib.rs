//! A map read for the war room's table (`ta_render::sand_table`): its ground and its seas from its
//! own files, and the trees and rocks standing on it from the game's. For the game's pages and its
//! loading screen, and the launcher's.

pub mod looks;

use std::collections::HashMap;

use ta_data::GameData;
use ta_formats::gaf::first_frame;
use ta_formats::image::Palette;
use ta_formats::tnt::{CELL_SIZE, TntMap};
use ta_render::Fluid;
use ta_render::sand_table::{Ground, Growth};
use ta_vfs::Vfs;

use looks::{Kind, Painting, kind_of};

/// Reads the map named `name` for the table: a tenth of a second or so, on a worker. `sea`: whether its
/// sea is lava, and whether it does harm, where that is known already (else as its OTA has it: a
/// campaign's map is not among the skirmish's). None without the map, or where it cannot be read.
pub fn read(vfs: &Vfs, data: &GameData, name: &str, sea: Option<(bool, bool)>) -> Option<Ground> {
    read_from(vfs, &data.palette, vfs, data, name, sea)
}

/// [`read`], the map and what it is painted in from `files` (a map pack's own, on or not), and what grows
/// on it from there or from the `game`, whose `data` it is.
pub fn read_from(files: &Vfs, palette: &Palette, game: &Vfs, data: &GameData, name: &str, sea: Option<(bool, bool)>) -> Option<Ground> {
    let map = files.read_opt(&format!("maps/{name}.tnt")).and_then(|b| TntMap::parse(&b).ok())?;
    let (lava, acid) = sea.or_else(|| {
        let ota = files.read_opt(&format!("maps/{name}.ota"))?;
        let info = ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&ota));
        Some((info.lava_world, info.water_does_damage))
    }).unwrap_or_default();
    // (As a battle has it: see the game's `Game::start`.)
    let fluid = |painted: Fluid| match painted {
        Fluid::Water if lava => Fluid::Lava,
        Fluid::Water if acid => Fluid::Acid,
        painted => painted,
    };
    Some(Ground::read(&map, palette, fluid, &growth(&map, data, &[files, game])))
}

/// The trees and rocks standing on `map`, each kind told by its painting as the battle's 3D ones
/// are, in its painting's colours; the paintings from the first of `files` that has them.
fn growth(map: &TntMap, data: &GameData, files: &[&Vfs]) -> Vec<Growth> {
    let mut gafs: HashMap<String, Option<Vec<u8>>> = HashMap::new();
    let mut looks = |name: &String| -> Option<(Growth, (u32, u32))> {
        let def = &data.features[data.feature_id(name)?];
        if def.is_metal_deposit() || def.geothermal || def.filename.is_empty() {
            return None;
        }
        let file = def.filename.to_ascii_lowercase();
        let gaf = gafs.entry(file).or_insert_with_key(|file| files.iter().find_map(|vfs| vfs.read_opt(&format!("anims/{file}.gaf")))).as_ref()?;
        let p = first_frame(gaf, &def.seq_name).ok().flatten().and_then(|f| Painting::of(&f, &data.palette))?;
        // (How it comes to a point, how much of its painted height it stands, and its colour.)
        let (point, tall, colour) = match kind_of(def, &p, None)? {
            Kind::Conifer | Kind::Tropical | Kind::JungleTall => (1.0, 0.85, p.crown_lit),
            Kind::Broadleaf | Kind::JungleCanopy | Kind::Tuber => (0.5, 0.75, p.crown_lit),
            Kind::Bush | Kind::Fern => (0.5, 0.45, p.crown_lit),
            Kind::Spire | Kind::Pillar | Kind::Hoodoos | Kind::Shards | Kind::Crystal | Kind::Node => (0.8, 0.9, p.all_lit),
            Kind::Boulder | Kind::Ice | Kind::Gasbag | Kind::Dome | Kind::Optimizer => (0.0, 0.6, p.all_lit),
            _ => return None,
        };
        Some((Growth { at: [0.0; 2], across: p.width, high: p.above.max(6.0) * tall, colour, point }, (def.footprint_x, def.footprint_z)))
    };
    let kinds: Vec<Option<(Growth, (u32, u32))>> = map.feature_names.iter().map(&mut looks).collect();
    let cell = CELL_SIZE as f32;
    map.features
        .iter()
        .enumerate()
        .filter_map(|(i, &f)| {
            let (look, (w, h)) = kinds.get(f as usize).copied().flatten()?;
            let (x, z) = ((i as u32 % map.width) as f32, (i as u32 / map.width) as f32);
            Some(Growth { at: [(x + w as f32 / 2.0) * cell, (z + h as f32 / 2.0) * cell], ..look })
        })
        .collect()
}
