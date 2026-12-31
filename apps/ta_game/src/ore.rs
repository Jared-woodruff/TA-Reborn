//! The metal deposits of the battlefield as Reborn draws them (`ta_render::ore`): each kind on
//! the map grown from its own painting as the battle loads, and how each deposit in view is seen.

use glam::Vec3;
use ta_formats::gaf::GafFrame;
use ta_formats::image::Palette;
use ta_render::ore::{Deposit, Lode, assay, grow};
use ta_sim::Sim;

use crate::features::FoliageView;
use crate::fog::Memory;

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
/// as it is built, as far as the viewer knows of one (`known`: an enemy's extractor they have not seen must not be told by
/// its deposit).
pub fn seen(sim: &Sim, known: &Memory, feature: &ta_sim::Feature, kind: u32, pos: [f32; 3], view: &FoliageView) -> Deposit {
    let def = &sim.data.features[feature.def];
    let (x, z) = (feature.origin.0 + def.footprint_x as i32 / 2, feature.origin.1 + def.footprint_z as i32 / 2);
    let over = known.standing_on(sim, x, z);
    let (taken, gone) = over.map(|over| (over.cells.map(|cell| cell as f32 * 16.0), (over.built / CLEARED).min(1.0))).unwrap_or_default();
    Deposit { taken, gone, ..bare(kind, pos, view.eye, view.scale) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::clicks::tests::Yard;

    /// The metal is gone under a building the viewer knows of, and there for them under one they do not.
    #[test]
    fn the_metal_is_gone_under_a_building_the_viewer_knows_of() {
        let mut yard = Yard::new();
        yard.sim.place_feature("ROCK", ta_sim::FxVec3::from_ints(200, 60, 300), 0).expect("a deposit");
        let view = FoliageView { eye: Vec3::new(200.0, 160.0, 300.0), scale: 100.0, ..Default::default() };
        let look = |sim: &Sim, known: &Memory| {
            let shown = seen(sim, known, &sim.features[0], 3, [200.0, 60.0, 300.0], &view);
            assert_eq!((shown.kind, shown.pos, shown.out), (3, [200.0, 60.0, 300.0], 1.0));
            (shown.taken, shown.gone)
        };
        let (everything, none) = (Memory::default(), ([0.0; 4], 0.0));
        assert_eq!(look(&yard.sim, &everything), none);
        let lab = yard.put("LAB", 2, 200, true);
        let (x, z) = yard.sim.unit(lab).unwrap().occupied_origin.unwrap();
        let taken = ([x, z, x + 6, z + 6].map(|cell| cell as f32 * 16.0), 1.0);
        let mut known = Memory::default();
        known.update(&yard.sim, Some(0));
        assert_eq!((look(&yard.sim, &everything), look(&yard.sim, &known)), (taken, none), "an enemy's, never seen");
        yard.sim.vision.set_all(0, ta_sim::vision::LOS);
        assert_eq!(look(&yard.sim, &known), taken, "seen");
        // A frame just begun has taken nothing yet.
        yard.sim.remove_unit(lab);
        yard.sim.step(&[]);
        yard.sim.step(&[]);
        yard.put("LAB", 0, 200, false);
        assert_eq!(look(&yard.sim, &everything), (taken.0, 0.0));
    }
}
