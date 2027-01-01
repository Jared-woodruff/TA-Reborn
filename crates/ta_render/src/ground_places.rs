//! Where the map's ground lies by its water, told for squares of eight cells ([`SQUARE`]).
//!
//! A fragment shader runs as slowly as its longest path makes it, however rarely that is taken, and the ground's is the
//! longest of the frame: a shore's waves and wet sand, the bed of the deep, the melt of a lava world. So the ground's
//! triangles, sorted by these squares (ground_mesh.rs), are drawn by shaders that have in them only what may show there
//! ([`crate::terrain::GroundKind`]). The picture is the same.

use glam::Vec3;

use crate::terrain::HeightField;

/// A square's cells along a side: as many as the largest that the ground is drawn in near by (ground_mesh.rs).
pub(crate) const SQUARE: u32 = 8;

/// How far (heightmap cells) from a shore a square may lie and still have one near: as far as anything is drawn by one,
/// 128 units (`shore_at` in terrain_common.wgsl), and no less.
const BY_SHORE: u32 = 9;

/// How far (heightmap cells) from a height or a painted tile that changed the squares lie that may be told anew.
pub(crate) const REACH: u32 = BY_SHORE + 2 * SQUARE;

/// From so far under the water on (world units) the murk hides all that its bed is made of (`murk` in terrain.wgsl).
const MURKY: f32 = 14.0;

/// How high over its level (world units) a lava world's melt lights up the ground (`lava_glow` in terrain.wgsl).
const GLOWS: f32 = 80.0;

/// Land hardly higher than the sea (world units): what is painted on it as the sea is, a marsh's pools, is drawn with the
/// shores (`pooled` in terrain.wgsl), or is a beach's sand seen from low down (`bank_here`).
const LOW: f32 = 8.0;

/// Where ground lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// On dry land, with nothing of the water near.
    Dry,
    /// By a shore, or where there is water painted on low land; by the melt, on a lava world.
    Shore,
    /// On the bed of shallow water, no shore near.
    Bed,
    /// So deep that the murk hides what it is made of ([`MURKY`]), no shore near.
    Deep,
}

impl Place {
    pub(crate) const ALL: [Place; 4] = [Place::Dry, Place::Shore, Place::Bed, Place::Deep];
}

/// What is drawn to stand on the map, up to its sea's level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Liquid {
    Nothing,
    Water,
    Lava,
}

/// The map's painting a colour a tile (linear RGB, row-major), and the colours of its painted land and
/// sea (`PaintedSea::shore_uniforms`: the square roots of linear ones).
pub(crate) struct PaintedTiles<'a> {
    pub land: Vec3,
    pub sea: Vec3,
    pub width: u32,
    pub height: u32,
    pub tiles: &'a [[f32; 3]],
}

impl PaintedTiles<'_> {
    /// Whether any of the tiles `x0..=x1` × `z0..=z1` has some sea painted on it, by how far its hue
    /// goes from the land's towards the sea's, as light or as dark as either may be (`sea_hued` in
    /// terrain.wgsl; there a pool begins at some three times as far).
    fn sea_in(&self, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
        let hue = |c: Vec3| (c + 1e-4).normalize();
        let (land, sea) = (hue(self.land), hue(self.sea));
        let axis = sea - land;
        let (w, h) = (self.width as i32, self.height as i32);
        (z0.max(0)..=z1.min(h - 1)).any(|z| {
            (x0.max(0)..=x1.min(w - 1)).any(|x| {
                let own = Vec3::from(self.tiles[(z * w + x) as usize].map(f32::sqrt));
                (hue(own) - land).dot(axis) > 0.01 * axis.length_squared()
            })
        })
    }
}

/// How many squares a map has along x and z.
pub(crate) fn squares(field: &HeightField) -> [u32; 2] {
    [field.width, field.height].map(|cells| cells.div_ceil(SQUARE))
}

/// The squares that the cells `[x0, z0, x1, z1)` lie in.
pub(crate) fn within(field: &HeightField, [x0, z0, x1, z1]: [u32; 4]) -> [u32; 4] {
    let [w, h] = squares(field);
    [x0 / SQUARE, z0 / SQUARE, x1.div_ceil(SQUARE).min(w), z1.div_ceil(SQUARE).min(h)]
}

/// Where each of the squares `[x0, z0, x1, z1)` lies, row by row. By a shore are those with both land and water within
/// [`BY_SHORE`] of them, and land hardly higher than the sea with some of it painted on (`painted`).
pub(crate) fn places(field: &HeightField, liquid: Liquid, painted: Option<&PaintedTiles<'_>>, [x0, z0, x1, z1]: [u32; 4]) -> Vec<Place> {
    use rayon::prelude::*;
    let sea = field.sea_level;
    let (w, h) = (field.width as usize, field.height as usize);
    let across = x1.saturating_sub(x0) as usize;
    let mut out = vec![Place::Dry; across * z1.saturating_sub(z0) as usize];
    if liquid == Liquid::Nothing || sea <= 0.0 || w == 0 || h == 0 || out.is_empty() {
        return out;
    }
    // (The lowest and the highest vertex up to `reach` cells round a square, its far edges its own.)
    let bounds = |x: u32, z: u32, reach: u32| {
        let span = |c: u32, most: usize| ((c * SQUARE).saturating_sub(reach) as usize)..(((c + 1) * SQUARE + reach + 1) as usize).min(most);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for z in span(z, h) {
            for &v in &field.display[z * w..][span(x, w)] {
                low = low.min(v);
                high = high.max(v);
            }
        }
        (low, high)
    };
    let pools = |x: u32, z: u32| {
        painted.is_some_and(|p| {
            // (What is painted there is found half its height up the map, see `VsOut::art_px`; and a tile more round it, the
            // colours between two tiles being a mix of theirs.)
            let tiles = (SQUARE / 2) as i32;
            let top = ((z * SQUARE * 16) as f32 - (sea + LOW) * 0.5) / 32.0;
            let foot = (((z + 1) * SQUARE * 16) as f32 - sea * 0.5) / 32.0;
            p.sea_in(x as i32 * tiles - 1, top.floor() as i32 - 1, (x as i32 + 1) * tiles + 1, foot.ceil() as i32 + 1)
        })
    };
    let place = |x: u32, z: u32| {
        let (low, high) = bounds(x, z, 0);
        if liquid == Liquid::Lava {
            return if low >= sea + GLOWS { Place::Dry } else { Place::Shore };
        }
        let (lowest, highest) = bounds(x, z, BY_SHORE);
        if lowest < sea && highest >= sea {
            Place::Shore
        } else if low >= sea {
            if low < sea + LOW && pools(x, z) { Place::Shore } else { Place::Dry }
        } else if high <= sea - MURKY {
            Place::Deep
        } else {
            Place::Bed
        }
    };
    let row = |(z, row): (usize, &mut [Place])| row.iter_mut().zip(x0..).for_each(|(p, x)| *p = place(x, z0 + z as u32));
    // (A whole map's on every core; a building's sooner than the others wake.)
    if out.len() > 256 { out.par_chunks_mut(across).enumerate().for_each(row) } else { out.chunks_mut(across).enumerate().for_each(row) }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map of `side` squares each way whose heights are `height`'s, its sea at 20.
    fn field(side: u32, height: impl Fn(u32, u32) -> f32) -> HeightField {
        let side = side * SQUARE;
        let drawn: Vec<f32> = (0..side * side).map(|i| height(i % side, i / side)).collect();
        HeightField { width: side, height: side, heights: drawn.iter().map(|&h| h as u8).collect(), display: drawn, sea_level: 20.0 }
    }

    /// The squares as rows of a map: `.` dry, `#` by a shore, `-` on a shallow bed, `=` on a deep one.
    fn map(field: &HeightField, liquid: Liquid, painted: Option<&PaintedTiles<'_>>) -> Vec<String> {
        let [w, h] = squares(field);
        let told = places(field, liquid, painted, [0, 0, w, h]);
        told.chunks(w as usize).map(|row| row.iter().map(|p| ['.', '#', '-', '='][*p as usize]).collect()).collect()
    }

    fn water(field: &HeightField) -> Vec<String> {
        map(field, Liquid::Water, None)
    }

    /// A pond of a few cells in the middle of a dry map marks the squares it may be seen by, and only them: the others
    /// lie further off than anything is drawn by its shore.
    #[test]
    fn a_shore_marks_the_squares_it_reaches() {
        let pond = |x0: u32, z0: u32| field(7, move |x, z| if (x0..x0 + 4).contains(&x) && (z0..z0 + 4).contains(&z) { 10.0 } else { 60.0 });
        let round = [".......", ".......", "..###..", "..###..", "..###..", ".......", "......."];
        assert_eq!(water(&pond(26, 26)), round);
        // As near to a square's edge as it is seen from the next but one, and a cell further.
        assert_eq!([0, 1].map(|off| water(&pond(24 + BY_SHORE + off, 26))[3].clone()), ["..####.", "...###."]);
        // An isle out at sea the same; open sea and dry land have none at all.
        let isle = water(&field(7, |x, z| if (26..30).contains(&x) && (26..30).contains(&z) { 60.0 } else { 0.0 }));
        assert_eq!(isle, round.map(|row| row.replace('.', "=")));
        for (height, all) in [(0.0, "==="), (6.0, "==="), (6.5, "---"), (19.9, "---"), (20.0, "..."), (60.0, "...")] {
            assert_eq!(water(&field(3, |_, _| height)), [all; 3], "all of it at {height}");
        }
        // A map without a sea has no shores, however low it lies; nor one whose sea is not drawn.
        let slope = field(3, |x, _| x as f32 * 2.0);
        assert!(water(&slope).concat().contains('#'));
        assert_eq!(map(&slope, Liquid::Nothing, None), ["..."; 3]);
        assert_eq!(water(&HeightField { sea_level: 0.0, ..slope }), ["..."; 3]);
    }

    /// The melt lights up what lies up to eighty units over it.
    #[test]
    fn a_lava_worlds_ground_is_by_the_melt_as_far_up_as_it_glows() {
        let steps = field(4, |x, _| [0.0, 30.0, 99.0, 100.0][(x / SQUARE) as usize]);
        assert_eq!(map(&steps, Liquid::Lava, None), ["###."; 4]);
    }

    /// Everything a shore reaches lies in a square with one near: no vertex of another is nearer to a
    /// waterline than what the shaders draw by it, 128 units; and all of the deep is under its murk.
    #[test]
    fn no_other_square_comes_near_a_shore() {
        let wavy = field(24, |x, z| 20.0 + 24.0 * (x as f32 / 31.0).sin() + 11.0 * (z as f32 / 47.0).cos() + 8.0 * ((x + z) as f32 / 90.0).sin());
        let told = water(&wavy);
        for c in ['.', '#', '='] {
            assert!(told.concat().contains(c), "{told:?}");
        }
        let side = wavy.width as i32;
        let at = |x: i32, z: i32| wavy.display[(z * side + x) as usize];
        for (cz, row) in told.iter().enumerate() {
            for (cx, c) in row.chars().enumerate().filter(|&(_, c)| c != '#') {
                let (x0, z0) = (cx as i32 * 8, cz as i32 * 8);
                let own = at(x0, z0) < 20.0;
                assert_eq!(own, c != '.');
                for z in (z0 - 8).max(0)..(z0 + 17).min(side) {
                    for x in (x0 - 8).max(0)..(x0 + 17).min(side) {
                        assert_eq!(at(x, z) < 20.0, own, "square {cx},{cz} has a shore at {x},{z}");
                        let inside = (x0..=x0 + 8).contains(&x) && (z0..=z0 + 8).contains(&z);
                        assert!(c != '=' || !inside || at(x, z) <= 6.0, "{cx},{cz} is not so deep at {x},{z}");
                    }
                }
            }
        }
    }

    /// Low land with the sea painted on it, however far from the water, is drawn with the shores: its
    /// pools are. Not land as low with none, nor pools painted on high ground.
    #[test]
    fn painted_pools_on_low_land_are_told() {
        let (sand, blue) = ([0.5, 0.42, 0.28], [0.05, 0.12, 0.35]);
        let n = 5 * SQUARE / 2;
        let mut tiles = vec![sand; (n * n) as usize];
        // (A pool painted over two tiles in the middle of the square 2,2.)
        for x in 9..11 {
            tiles[(10 * n + x) as usize] = blue;
        }
        let root = |c: [f32; 3]| Vec3::from(c.map(f32::sqrt));
        let painted = PaintedTiles { land: root(sand), sea: root(blue), width: n, height: n, tiles: &tiles };
        let told = |h: f32| map(&field(5, |_, _| h), Liquid::Water, Some(&painted)).concat();
        assert!(told(21.0).contains('#') && told(21.0).as_bytes()[12] == b'#' && !told(21.0).starts_with('#'), "{}", told(21.0));
        assert!(!told(28.5).contains('#'));
        assert!(map(&field(5, |_, _| 21.0), Liquid::Water, None).concat().chars().all(|c| c == '.'));
    }

    /// How the ground of the installed maps divides (`cargo test --release -p ta_render --lib
    /// where_the_ground_of_every_installed_map_lies -- --ignored --nocapture`).
    #[test]
    #[ignore = "surveys every map of the install"]
    fn where_the_ground_of_every_installed_map_lies() {
        use rayon::prelude::*;
        let Ok(install) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "original").unwrap();
        vfs.mount_builtin();
        let mut maps = vfs.list("maps", Some("tnt"), true);
        maps.sort();
        let rows: Vec<(String, [f32; 4])> = maps
            .par_iter()
            .filter_map(|path| {
                let map = vfs.read_opt(path).and_then(|b| ta_formats::tnt::TntMap::parse(&b).ok())?;
                let sea = map.sea_level as f32;
                let display = crate::terrain_surface::display_heights(map.width, map.height, &map.heights, sea, false);
                let field = HeightField { width: map.width, height: map.height, heights: map.heights.clone(), display, sea_level: sea };
                let [w, h] = squares(&field);
                let all = places(&field, Liquid::Water, None, [0, 0, w, h]);
                let share = Place::ALL.map(|p| all.iter().filter(|&&a| a == p).count() as f32 / all.len().max(1) as f32);
                Some((path.trim_start_matches("maps/").to_owned(), share))
            })
            .collect();
        println!("{:<34}   dry  shore    bed   deep", "");
        for (name, share) in &rows {
            println!("{name:<34} {}", share.map(|s| format!("{:>5.0}% ", s * 100.0)).concat());
        }
        let wet: Vec<_> = rows.iter().filter(|(_, s)| s[0] < 1.0).collect();
        println!("{} maps of {} with water, on average: {}", wet.len(), rows.len(), [0, 1, 2, 3].map(|k| format!("{:>5.1}% ", wet.iter().map(|r| r.1[k]).sum::<f32>() / wet.len() as f32 * 100.0)).concat());
    }
}
