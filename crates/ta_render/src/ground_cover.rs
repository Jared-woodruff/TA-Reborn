//! The ground at large: what is worked out once for every vertex of a map, when it is loaded and round whatever
//! changes of it, not at every pixel of every frame.
//!
//! Two layers of the texture that the relief's occlusion and the shores lie in (`terrain_ao` in
//! terrain_common.wgsl), a texel a vertex:
//!
//! - how the ground *looks* at large: where the world's broad look ([`WorldLook`]) has drier ground, darker
//!   ground and a band by the water, and how its value swings from region to region;
//! - what it *lies* in: how much of it is the map's plain ground, as TA painted it, and not one of the features,
//!   roads and hills painted on it; where TA painted a hillside of stone; the floor of its woods; and
//!   what has come down off its cliffs.
//!
//! (The first and the two after it were worked out at every pixel until 1.2: nine noises and nine look-ups of
//! the painting, a fifth of all the time the card spent on the ground.)

use std::sync::LazyLock;

use ta_formats::tnt::TILE_SIZE;

use crate::terrain_detail::WorldLook;
use crate::terrain_painting::{SmallTile, texel_of};
use crate::util::srgb_to_linear_lut;

/// Linear light by an sRGB byte.
static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(srgb_to_linear_lut);

/// World units between two vertices of the ground.
const CELL: f32 = 16.0;

/// How far round a vertex (cells) what is worked out for it looks: the coarsest level of the heights, its
/// texels sixteen cells wide.
pub(crate) const REACH: u32 = 32;

/// How far (cells) stones roll from the foot of a cliff: round ground that changed, what lies there changes as far
/// ([`lies`]).
pub(crate) const ROLL: i32 = 5;

/// What stands on a map and marks the ground round it: where (world x and z), and how far its crown or its
/// foot reaches (world units).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    pub trees: Vec<[f32; 3]>,
    pub rocks: Vec<[f32; 3]>,
}

/// The most used of a map's plain ground tiles: those as flat in colour as they are often laid, which carry
/// texture but nothing painted on it. The square roots of their mean colours (linear light): colours are
/// compared in that roughly perceptual space.
#[derive(Clone, Debug, Default)]
pub(crate) struct PlainTiles(Vec<[f32; 3]>);

/// How many of them ([`PlainTiles`]).
const MOST_PLAIN: usize = 16;

impl PlainTiles {
    /// The first of `means` (linear colours, most used first).
    pub fn new(means: impl IntoIterator<Item = [f32; 3]>) -> PlainTiles {
        PlainTiles(means.into_iter().take(MOST_PLAIN).map(root).collect())
    }

    /// How much the colour `c` (its square root) is one of theirs: 1 its very own, 0 another ground's.
    fn share(&self, c: [f32; 3]) -> f32 {
        let away = self.0.iter().map(|p| (0..3).map(|k| (c[k] - p[k]) * (c[k] - p[k])).sum::<f32>()).fold(f32::MAX, f32::min);
        1.0 - smoothstep(0.025, 0.07, away.sqrt())
    }
}

/// A map's land as this is worked out from it.
pub(crate) struct Land<'a> {
    /// Its vertices, and their drawn heights.
    pub width: u32,
    pub height: u32,
    pub heights: &'a [f32],
    pub sea: f32,
    /// The heightmap's levels: height / 255 and the share under the sea.
    pub mips: &'a [(u32, u32, Vec<f32>)],
    /// The tile shown at each tile position, the tiles' own mips, and their mean colours by position (linear).
    pub shown: &'a [u16],
    pub small: &'a [SmallTile],
    pub means: &'a [[f32; 3]],
    pub plain: &'a PlainTiles,
    /// The floor of the woods and the stones round its rocks, at every vertex (see [`standing_round`]).
    pub woods: &'a [f32],
    pub stones: &'a [f32],
    /// Its world's broad look, and how much grass and snow it has (the materials' weights).
    pub look: &'a WorldLook,
    pub grass: f32,
    pub snow: f32,
}

/// What the shaders are given of a part of the ground, row by row: how it looks at large (dry, dark, shore and
/// value) and what it lies in (plain, rock, woods, rubble); see the module.
pub(crate) struct Cover {
    pub looks: Vec<[u8; 4]>,
    pub lies: Vec<[u8; 4]>,
}

/// The ground at large over the vertices `[x0, z0, x1, z1)`.
pub(crate) fn cover(land: &Land, rect: [u32; 4]) -> Cover {
    let (looks, lies) = over(rect, |x, z| {
        let cliffs = land.cliffs(x, z);
        (land.look_at(x, z, &cliffs), land.lies_at(x, z, &cliffs))
    })
    .into_iter()
    .unzip();
    Cover { looks, lies }
}

/// What lies on the ground alone, for the vertices of `rect` (as [`Cover::lies`]): where a building levelled it. Its look at
/// large stays as the land had it, as do its strands: worked out from the level ground, the meadow would change its
/// tint twenty cells round each building put down.
pub(crate) fn lies(land: &Land, rect: [u32; 4]) -> Vec<[u8; 4]> {
    over(rect, |x, z| land.lies_at(x, z, &land.cliffs(x, z)))
}

/// How much of a hillside of stone TA painted at each vertex of the map (as [`Cover::lies`] has it), row by row.
pub(crate) fn painted_rock(land: &Land) -> Vec<u8> {
    over([0, 0, land.width, land.height], |x, z| byte(land.rock_at(x, z)))
}

/// What `at` has for each vertex of `[x0, z0, x1, z1)`, row by row: of a small area on this thread alone, which is done
/// before the others are awake.
fn over<T: Send>([x0, z0, x1, z1]: [u32; 4], at: impl Fn(u32, u32) -> T + Sync) -> Vec<T> {
    use rayon::prelude::*;
    if x1.saturating_sub(x0) * z1.saturating_sub(z0) < 1_000 {
        return (z0..z1).flat_map(|z| (x0..x1).map(move |x| (x, z))).map(|(x, z)| at(x, z)).collect();
    }
    let rows: Vec<Vec<T>> = (z0..z1).into_par_iter().map(|z| (x0..x1).map(|x| at(x, z)).collect()).collect();
    rows.into_iter().flatten().collect()
}

impl Land<'_> {
    /// The look at large of the vertex (`x`, `z`), with these cliffs round it.
    fn look_at(&self, x: u32, z: u32, round: &Cliffs) -> [u8; 4] {
        let (wx, wz) = (x as f32 * CELL, z as f32 * CELL);
        let (u, v) = ((x as f32 + 0.5) / self.width as f32, (z as f32 + 0.5) / self.height as f32);
        let fine = level_at(self.mips, 1, u, v);
        let (third, fourth) = (level_at(self.mips, 3, u, v), level_at(self.mips, 4, u, v));
        let hollow = ((fourth[0] - fine[0]) * 25.5).clamp(-1.0, 1.0);
        let by_water = smoothstep(0.02, 0.35, (third[1] + fourth[1]) * 0.5) * (1.0 - fine[1]).clamp(0.0, 1.0);
        let look = broad_look(self.look, wx, wz, hollow);
        let dry = (look[0] + 0.7 * round.lip).min(1.0);
        let shore = by_water * (1.0 - 0.5 * look[1]);
        [byte(dry), byte(look[1]), byte(shore), byte(look[2] / VALUE_SPAN + 0.5)]
    }

    /// Where on the map's picture the ground at the vertex (`x`, `z`) is painted.
    fn picture_at(&self, x: u32, z: u32) -> (f32, f32) {
        // (The art of ground `h` high shows h / 2 further up the map; what would lie north of the picture is
        // its mirror image, as the shaders have it.)
        (x as f32 * CELL, (z as f32 * CELL - 0.5 * self.heights[(z * self.width + x) as usize]).abs())
    }

    /// How much of a hillside of stone TA painted at the vertex (`x`, `z`): neither the map's plain ground nor grass nor snow.
    fn rock_at(&self, x: u32, z: u32) -> f32 {
        let (px, py) = self.picture_at(x, z);
        let tiles = [self.width / 2, self.height / 2];
        let linear = &*LINEAR;
        let texel = |l: u32, x: u32, y: u32| {
            let side = TILE_SIZE as u32 >> l;
            let t = self.shown[(y / side * tiles[0] + x / side) as usize];
            self.small.get(t as usize).map_or([0.0; 3], |tile| texel_of(tile, l, (y % side * side + x % side) as usize).map(|v| linear[v as usize]))
        };
        let [eighth, sixteenth] = [3, 4].map(|l| {
            let side = TILE_SIZE as u32 >> l;
            let texel_px = (1 << l) as f32;
            bilinear(px / texel_px, py / texel_px, tiles.map(|t| t * side), |x, y| texel(l, x, y))
        });
        let paint = root(std::array::from_fn(|k| 0.5 * (eighth[k] + sixteenth[k])));
        let green = smoothstep(0.01, 0.05, paint[1] - paint[0].max(paint[2])) * self.grass.min(1.0);
        let white = smoothstep(0.6, 0.78, 0.2126 * paint[0] + 0.7152 * paint[1] + 0.0722 * paint[2]) * self.snow.min(1.0);
        (1.0 - self.plain.share(root(sixteenth))) * (1.0 - green.max(white))
    }

    /// What lies on the ground at the vertex (`x`, `z`), with these cliffs round it.
    fn lies_at(&self, x: u32, z: u32, round: &Cliffs) -> [u8; 4] {
        let i = (z * self.width + x) as usize;
        let h = self.heights[i];
        let (wx, wz) = (x as f32 * CELL, z as f32 * CELL);
        let (px, py) = self.picture_at(x, z);
        let tiles = [self.width / 2, self.height / 2];
        let mean = bilinear(px / 32.0, py / 32.0, tiles, |x, y| self.means[(y * tiles[0] + x) as usize]);
        let rock = self.rock_at(x, z);
        let dry_land = smoothstep(0.0, 2.0, h - self.sea);
        // (Neither the leaves nor the stones lie evenly.)
        let woods = self.woods.get(i).copied().unwrap_or(0.0) * (1.0 + 0.7 * noise(wx / 58.0 + 2.6, wz / 58.0 - 7.1));
        let rubble = round.rubble.max(self.stones.get(i).copied().unwrap_or(0.0)) * (0.95 + 0.9 * noise(wx / 43.0 - 4.4, wz / 43.0 + 9.2));
        [byte(self.plain.share(root(mean))), byte(rock), byte(woods * dry_land), byte(rubble * dry_land)]
    }

    /// The cliffs round the vertex (`x`, `z`).
    fn cliffs(&self, x: u32, z: u32) -> Cliffs {
        let h = self.heights[(z * self.width + x) as usize];
        let (x, z) = (x as i32, z as i32);
        let at = |dx: i32, dz: i32| {
            let (x, z) = ((x + dx).clamp(0, self.width as i32 - 1), (z + dz).clamp(0, self.height as i32 - 1));
            self.heights[(z * self.width as i32 + x) as usize]
        };
        // (Nothing on level ground, and most ground is: eight places round it say so.)
        let near = [(-ROLL, 0), (ROLL, 0), (0, -ROLL), (0, ROLL), (-3, -3), (3, -3), (-3, 3), (3, 3), (-2, 0), (2, 0), (0, -2), (0, 2)].map(|(dx, dz)| at(dx, dz) - h);
        if near.iter().all(|d| d.abs() < 6.0) {
            return Cliffs::default();
        }
        let (mut rubble, mut lip) = (0.0f32, 0.0f32);
        for dz in -ROLL..=ROLL {
            for dx in -ROLL..=ROLL {
                let far = ((dx * dx + dz * dz) as f32).sqrt();
                if far < 0.5 || far > ROLL as f32 + 0.3 {
                    continue;
                }
                let (rise, away) = (at(dx, dz) - h, far * CELL);
                // Stones lie at the foot of a wall, further out the higher it is.
                if rise > 9.0 {
                    let steep = smoothstep(0.65, 1.3, rise / away) * smoothstep(9.0, 26.0, rise);
                    rubble = rubble.max(steep * (1.0 - smoothstep(0.3, 1.0, away / (0.9 * rise + 14.0))));
                } else if rise < -9.0 && far < 2.5 {
                    lip = lip.max(smoothstep(0.6, 1.2, -rise / away) * smoothstep(9.0, 26.0, -rise));
                }
            }
        }
        // (The wall itself has a face of its own.)
        let slope = (0.5 * (at(1, 0) - at(-1, 0)) / CELL).hypot(0.5 * (at(0, 1) - at(0, -1)) / CELL);
        let level = 1.0 - smoothstep(0.7, 1.4, slope);
        Cliffs { rubble: rubble * level, lip: lip * level }
    }
}

/// What the cliffs round a place make of its ground: stones come down at their feet, and thin dry soil along their brinks.
#[derive(Clone, Copy, Debug, Default)]
struct Cliffs {
    rubble: f32,
    lip: f32,
}

/// The value's swing is kept as a byte over this much, either side of none (`look_of` in terrain.wgsl).
const VALUE_SPAN: f32 = 2.4;

/// The world's broad look at (`x`, `z`), `hollow` how much it lies in a hollow (below 0: on a crest): how much of it is dry
/// ground and how much dark, and how its value swings (about ±1). Patches of drier and of darker ground hundreds of units
/// across, the dark ones gathering in hollows (or winding flows), wider regions lighter or darker. As
/// `look_beyond` in terrain.wgsl works it out for the land beyond the map's edges, which carries it on.
fn broad_look(look: &WorldLook, x: f32, z: f32, hollow: f32) -> [f32; 3] {
    let [_, _, patch, region_size] = look.grade;
    let region = noise(x / region_size, z / region_size) + 0.5 * noise(x / (0.45 * region_size) + 3.7, z / (0.45 * region_size) + 1.3);
    let w = 1.6 * patch;
    let (wx, wz) = (noise(x / w + 5.1, z / w + 2.2) * 0.6 * patch, noise(x / w - 3.3, z / w + 8.4) * 0.6 * patch);
    let patches = noise((x + wx) / patch, (z + wz) / patch) + 0.45 * noise((x + wx) / (0.35 * patch) + 1.9, (z + wz) / (0.35 * patch) - 4.6);
    // (Soft-edged: patches fade in over most of their width.)
    let mut dry = smoothstep(-0.05, 0.4, patches + 0.6 * region - 0.4 * hollow);
    let mut dark = smoothstep(-0.02, 0.4, -patches - 0.4 * region + 0.7 * hollow);
    if look.strength[3] > 0.5 {
        let ridge = 1.0 - 2.2 * noise((x - wx) / (2.2 * patch) - 7.7, (z - wz) / (2.2 * patch) + 2.9).abs();
        dark = smoothstep(0.55, 0.95, ridge + 0.12 * hollow + 0.08 * region);
        dry *= 1.0 - dark;
    }
    [dry, dark, 0.6 * region + 0.4 * patches]
}

/// The floor of the woods and the stones round the rocks that stand on a map of `width` x `height` vertices, at
/// each of them: where trees stand close, all of it; a lone one's foot, some.
pub(crate) fn standing_round(standing: &Standing, width: u32, height: u32) -> (Vec<f32>, Vec<f32>) {
    let spread = |list: &[[f32; 3]], reach: &dyn Fn(f32) -> f32| {
        let mut sum = vec![0.0f32; (width * height) as usize];
        for &[x, z, r] in list {
            let far = reach(r);
            let side = |at: f32, most: u32| ((at - far) / CELL).ceil().max(0.0) as u32..(((at + far) / CELL).floor() + 1.0).clamp(0.0, most as f32) as u32;
            for vz in side(z, height) {
                for vx in side(x, width) {
                    let (dx, dz) = (vx as f32 * CELL - x, vz as f32 * CELL - z);
                    let near = 1.0 - (dx * dx + dz * dz) / (far * far);
                    if near > 0.0 {
                        sum[(vz * width + vx) as usize] += near * near;
                    }
                }
            }
        }
        sum
    };
    let mut woods = spread(&standing.trees, &|r| 1.3 * r.clamp(4.0, 60.0) + 26.0);
    woods.iter_mut().for_each(|v| *v = smoothstep(0.35, 1.6, *v));
    let mut stones = spread(&standing.rocks, &|r| 1.25 * r.clamp(4.0, 60.0) + 12.0);
    stones.iter_mut().for_each(|v| *v = 0.75 * smoothstep(0.05, 0.6, *v));
    (woods, stones)
}

/// Level `l` of the heightmap at (`u`, `v`) of the map (0..1), as the card's filter has it.
fn level_at(mips: &[(u32, u32, Vec<f32>)], l: usize, u: f32, v: f32) -> [f32; 2] {
    let Some((w, h, texels)) = mips.get(l.min(mips.len().saturating_sub(1))) else { return [0.0; 2] };
    bilinear(u * *w as f32, v * *h as f32, [*w, *h], |x, y| {
        let i = ((y * w + x) * 2) as usize;
        [texels[i], texels[i + 1]]
    })
}

/// A picture of `size` texels at (`x`, `y`) texels from its corner, between the four it lies between.
fn bilinear<const N: usize>(x: f32, y: f32, size: [u32; 2], texel: impl Fn(u32, u32) -> [f32; N]) -> [f32; N] {
    let (x, y) = (x - 0.5, y - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let held = |v: f32, most: u32| (v.floor().max(0.0) as u32).min(most.saturating_sub(1));
    let (x0, x1) = (held(x, size[0]), held(x + 1.0, size[0]));
    let (y0, y1) = (held(y, size[1]), held(y + 1.0, size[1]));
    let (a, b, c, d) = (texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1));
    std::array::from_fn(|k| {
        let (top, foot) = (a[k] + (b[k] - a[k]) * fx, c[k] + (d[k] - c[k]) * fx);
        top + (foot - top) * fy
    })
}

fn root(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| v.max(0.0).sqrt())
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `hash_u32` in noise.wgsl.
fn hash(x: u32) -> u32 {
    let h = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    (h >> 22) ^ h
}

/// `noise` in noise.wgsl: the same value at the same place, for the ground beyond the map's edge is the shader's.
pub(crate) fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (ux, uy) = (fade(fx), fade(fy));
    let (ix, iy) = (ix as i32, iy as i32);
    let corner = |dx: i32, dy: i32| {
        let h = hash((ix.wrapping_add(dx)) as u32 ^ hash((iy.wrapping_add(dy) as u32).wrapping_add(0x9E37_79B9)));
        let part = |v: u32| v as f32 * (2.0 / 65535.0) - 1.0;
        part(h & 0xFFFF) * (fx - dx as f32) + part(h >> 16) * (fy - dy as f32)
    };
    let (a, b, c, d) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
    a + ux * (b - a) + uy * (c - a) + ux * uy * (a - b - c + d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiling::Pipelines as _;
    use crate::terrain_painting::small_tile;

    /// A map of `w` x `h` vertices with these heights, green all over but for its middle, which is painted brown.
    struct Map {
        size: [u32; 2],
        heights: Vec<f32>,
        mips: Vec<(u32, u32, Vec<f32>)>,
        shown: Vec<u16>,
        small: Vec<SmallTile>,
        means: Vec<[f32; 3]>,
        plain: PlainTiles,
        woods: Vec<f32>,
        stones: Vec<f32>,
    }

    impl Map {
        fn new(w: u32, h: u32, height: impl Fn(u32, u32) -> f32, standing: &Standing) -> Map {
            let heights: Vec<f32> = (0..h).flat_map(|z| (0..w).map(move |x| (x, z))).map(|(x, z)| height(x, z)).collect();
            let shown: Vec<u16> = (0..h / 2).flat_map(|z| (0..w / 2).map(move |x| (x, z))).map(|(x, z)| u16::from(x.abs_diff(w / 4) < 3 && z.abs_diff(h / 4) < 3)).collect();
            let colours = [[60u8, 110, 50], [120, 80, 50]];
            let lut = srgb_to_linear_lut();
            let linear = colours.map(|c| c.map(|v| lut[v as usize]));
            let (woods, stones) = standing_round(standing, w, h);
            Map {
                size: [w, h],
                mips: crate::terrain::float_mips(w, h, 2, &crate::terrain::height_texels(&heights, 20.0)),
                heights,
                means: shown.iter().map(|&t| linear[t as usize]).collect(),
                small: colours.map(|c| small_tile(|_, _| [c[0], c[1], c[2], 255])).to_vec(),
                shown,
                plain: PlainTiles::new([linear[0]]),
                woods,
                stones,
            }
        }

        fn land<'a>(&'a self, look: &'a WorldLook) -> Land<'a> {
            Land {
                width: self.size[0],
                height: self.size[1],
                heights: &self.heights,
                sea: 20.0,
                mips: &self.mips,
                shown: &self.shown,
                small: &self.small,
                means: &self.means,
                plain: &self.plain,
                woods: &self.woods,
                stones: &self.stones,
                look,
                grass: 1.3,
                snow: 0.0,
            }
        }

        fn whole(&self, look: &WorldLook) -> Cover {
            cover(&self.land(look), [0, 0, self.size[0], self.size[1]])
        }
    }

    /// The land beyond the map's edges carries the map's patches on: worked out by the card there, by this here.
    #[test]
    fn the_noise_is_the_shaders() {
        let points: Vec<[f32; 2]> = (0..512).map(|i| [(i as f32 * 0.731).sin() * 40.0 + i as f32 * 0.013, (i as f32 * 1.177).cos() * 55.0 - 3.0]).chain([[0.0, 0.0], [-1.0, 2.0], [-0.5, -0.25]]).collect();
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("no graphics card: skipped");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("GPU device");
        let source = format!(
            "{}\n@group(0) @binding(0) var<storage, read_write> at: array<vec2<f32>>;\n@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id: vec3<u32>) {{ at[id.x] = vec2<f32>(noise(at[id.x]), 0.0); }}",
            crate::wgsl!("noise.wgsl")
        );
        let module = crate::util::shader_standalone(&device, "the ground's noise", &source);
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let bytes: &[u8] = bytemuck::cast_slice(&points);
        let size = bytes.len() as u64;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        queue.write_buffer(&buffer, 0, bytes);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }] });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(points.len() as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&buffer, 0, &read, 0, size);
        queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let mapped = read.get_mapped_range(..).unwrap();
        let values: Vec<[f32; 2]> = bytemuck::pod_collect_to_vec(&mapped);
        for (p, v) in points.iter().zip(values) {
            let own = noise(p[0], p[1]);
            assert!((own - v[0]).abs() < 1e-4, "at {p:?}: {own}, the shader's {}", v[0]);
        }
    }

    #[test]
    fn a_part_worked_out_again_is_as_in_the_whole() {
        let look = crate::terrain_detail::world_look("Green");
        let height = |x: u32, z: u32| 60.0 + 25.0 * noise(x as f32 / 9.0, z as f32 / 9.0);
        let was = Map::new(96, 80, height, &Standing::default());
        // A hill raised, and what was worked out before it put right only round it.
        let raised = [40u32, 30, 48, 36];
        let now = Map::new(96, 80, |x, z| if (raised[0]..raised[2]).contains(&x) && (raised[1]..raised[3]).contains(&z) { 120.0 } else { height(x, z) }, &Standing::default());
        let mut got = was.whole(&look);
        let rect = [raised[0] - REACH, raised[1].saturating_sub(REACH), (raised[2] + REACH).min(96), (raised[3] + REACH).min(80)];
        let part = cover(&now.land(&look), rect);
        for (k, (looks, lies)) in part.looks.iter().zip(&part.lies).enumerate() {
            let wide = (rect[2] - rect[0]) as usize;
            let i = (rect[1] as usize + k / wide) * 96 + rect[0] as usize + k % wide;
            (got.looks[i], got.lies[i]) = (*looks, *lies);
        }
        let want = now.whole(&look);
        for (i, (a, b)) in got.looks.iter().zip(&want.looks).enumerate() {
            assert_eq!(a, b, "the look at {}, {}", i % 96, i / 96);
        }
        assert_eq!(got.lies, want.lies);
        assert_ne!(was.whole(&look).lies, want.lies, "the hill changed something");
    }

    /// A building's levelled ground changes what lies there, and no further round it than stones roll.
    #[test]
    fn what_lies_on_a_pad_is_laid_anew() {
        let look = crate::terrain_detail::world_look("Green");
        // (Tables with cliffs round them.)
        let height = |x: u32, z: u32| if noise(x as f32 / 13.0, z as f32 / 13.0) > 0.0 { 110.0 } else { 60.0 };
        let was = Map::new(128, 128, height, &Standing::default());
        let before = was.whole(&look).lies;
        let mut changed = 0;
        for i in 0..12 {
            let ([x, z], size) = ([20 + i * 37 % 70, 20 + i * 53 % 70], 3 + i % 6);
            let mut pads = crate::terrain_pads::Pads::new(128, 128, 20.0);
            let pad = crate::GroundPad { cells: [x, z, x + size, z + size], height: height(x as u32, z as u32), tick: 0 };
            let Some(rect) = pads.add(&was.heights, pad) else { continue };
            let mut heights = was.heights.clone();
            pads.apply(rect, &mut heights);
            let now = Map::new(128, 128, |x, z| heights[(z * 128 + x) as usize], &Standing::default());
            let (rect, mut got) = ([rect[0] - ROLL, rect[1] - ROLL, rect[2] + ROLL, rect[3] + ROLL].map(|v| v.clamp(0, 128) as u32), before.clone());
            for (k, lie) in lies(&now.land(&look), rect).into_iter().enumerate() {
                let wide = (rect[2] - rect[0]) as usize;
                got[(rect[1] as usize + k / wide) * 128 + rect[0] as usize + k % wide] = lie;
            }
            assert!(got == now.whole(&look).lies, "round a pad of {size} x {size} at {x}, {z}");
            changed += usize::from(got != before);
        }
        assert!(changed > 3, "{changed} pads changed something");
    }

    #[test]
    fn stones_lie_at_the_foot_of_a_cliff_and_nowhere_else() {
        // A plain, and from x = 32 on a table sixty units higher.
        let map = Map::new(64, 64, |x, _| if x >= 32 { 110.0 } else { 50.0 }, &Standing::default());
        let c = map.whole(&WorldLook::NONE);
        let rubble = |x: usize| (0..64).map(|z| u32::from(c.lies[z * 64 + x][3])).sum::<u32>() / 64;
        assert!(rubble(30) > 170, "at its foot: {}", rubble(30));
        assert!((10..120).contains(&rubble(29)), "thinning out: {}", rubble(29));
        assert_eq!([10, 24, 40, 60].map(rubble), [0; 4], "none on the plain nor on the table");
        // (Along the table's brink the soil is thin and dry.)
        let lip = |x: u32| map.land(&WorldLook::NONE).cliffs(x, 30).lip;
        assert!(lip(33) > 0.4 && [10, 31, 35, 50].map(lip) == [0.0; 4], "{:?}", [31, 32, 33, 34, 35].map(lip));
        // A gentle rise of the same height has none.
        let slope = Map::new(64, 64, |x, _| 50.0 + x as f32, &Standing::default()).whole(&WorldLook::NONE);
        assert!(slope.lies.iter().all(|l| l[3] == 0));
    }

    #[test]
    fn a_wood_has_a_floor_and_a_lone_tree_hardly() {
        // Trees every 40 units over a square, and one on its own.
        let wood = (0..8).flat_map(|i| (0..8).map(move |j| [200.0 + 40.0 * i as f32, 200.0 + 40.0 * j as f32, 20.0])).chain([[800.0, 800.0, 20.0]]).collect();
        let map = Map::new(64, 64, |_, _| 50.0, &Standing { trees: wood, rocks: vec![[600.0, 200.0, 24.0]] });
        let c = map.whole(&WorldLook::NONE);
        let at = |x: usize, z: usize| c.lies[z / 16 * 64 + x / 16];
        let wood = (0..100).map(|i| u32::from(at(272 + 16 * (i % 10), 272 + 16 * (i / 10))[2])).sum::<u32>() / 100;
        assert!(wood > 200, "in the wood: {wood}");
        assert!((20..160).contains(&at(800, 800)[2]), "at the lone tree's foot: {}", at(800, 800)[2]);
        assert_eq!(at(640, 640)[2], 0, "between them");
        assert!(at(608, 208)[3] > 80, "stones round the rock: {}", at(608, 208)[3]);
        // And nothing of it under the water.
        let sea = Map::new(64, 64, |_, _| 5.0, &Standing { trees: vec![[352.0, 352.0, 20.0]; 6], rocks: Vec::new() });
        assert!(sea.whole(&WorldLook::NONE).lies.iter().all(|l| l[2] == 0));
    }

    #[test]
    fn what_is_painted_on_the_plain_is_told_from_it() {
        let map = Map::new(64, 64, |_, _| 50.0, &Standing::default());
        let c = map.whole(&WorldLook::NONE);
        // (Painted for ground fifty units high: shown 25 pixels further up the picture.)
        let [plain, brown] = [c.lies[8 * 64 + 8], c.lies[33 * 64 + 32]];
        assert_eq!(plain[..2], [255, 0], "the plain is the map's own ground, and no rock");
        assert!(brown[0] < 40 && brown[1] > 200, "the brown on it: {brown:?}");
    }
}
