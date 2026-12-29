//! The metal deposits of the battlefield as Reborn draws them (`ta_render::ore`): each kind on
//! the map grown from its own painting as the battle loads, and how each deposit in view is seen.

use glam::Vec3;
use ta_formats::gaf::GafFrame;
use ta_formats::image::Palette;
use ta_render::ore::{Deposit, Lode, assay, grow};
use ta_sim::Sim;

use crate::features::FoliageView;

/// How many pixels a world unit covers where the metal begins to stand out of its bed, and where it
/// stands out in full: any smaller, and the bed's own metal looks the same.
const OUT: (f32, f32) = (0.45, 0.8);

/// What of a building is built when the metal under it is all gone.
const CLEARED: f32 = 0.2;

/// What grows from a deposit's painting (named `name`: the same for every player); none from one with nothing on it.
pub fn grown(frame: &GafFrame, palette: &Palette, name: &str) -> Option<Lode> {
    let image = &frame.image;
    let rgba: Vec<u8> = image.pixels.iter().zip(&image.opaque).flat_map(|(&pixel, &painted)| if painted { palette.rgba(pixel) } else { [0; 4] }).collect();
    let told = assay::assay(image.width as usize, image.height as usize, &rgba, [frame.origin_x as f32, frame.origin_y as f32])?;
    let seed = name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b.to_ascii_lowercase() as u32).wrapping_mul(0x0100_0193));
    Some(grow(&told, seed))
}

/// The deposit of the kind `kind` at `pos` with nothing on it, seen from `eye`, a world unit `scale` pixels at a
/// distance of one: its metal out where its blocks can be told one from another.
pub fn bare(kind: u32, pos: [f32; 3], eye: Vec3, scale: f32) -> Deposit {
    let pixels = scale / Vec3::from_array(pos).distance(eye).max(1.0);
    let out = ((pixels - OUT.0) / (OUT.1 - OUT.0)).clamp(0.0, 1.0);
    Deposit { kind, pos, out, ..Deposit::default() }
}

/// The deposit `feature` (one of `sim`'s, of the kind `kind`) at `pos` as `view` sees it: what a building stands on gone
/// as it is built.
pub fn seen(sim: &Sim, feature: &ta_sim::Feature, kind: u32, pos: [f32; 3], view: &FoliageView) -> Deposit {
    let def = &sim.data.features[feature.def];
    let (x, z) = (feature.origin.0 + def.footprint_x as i32 / 2, feature.origin.1 + def.footprint_z as i32 / 2);
    let building = sim.world.building_at(x, z).and_then(|slot| sim.unit_slots().get(slot as usize)?.as_ref());
    let (taken, gone) = building.and_then(|unit| {
        let ((x, z), (across, down)) = (unit.occupied_origin?, sim.types.get(unit.type_id).footprint);
        let corner = |x: i32, z: i32| [x as f32 * 16.0, z as f32 * 16.0];
        let ([x0, z0], [x1, z1]) = (corner(x, z), corner(x + across as i32, z + down as i32));
        Some(([x0, z0, x1, z1], (unit.build_progress.to_f32() / CLEARED).min(1.0)))
    }).unwrap_or_default();
    Deposit { taken, gone, ..bare(kind, pos, view.eye, view.scale) }
}
