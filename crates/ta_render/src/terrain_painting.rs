//! TA's painting of a map put together: from a quarter of its size down, one texture with mips, which the
//! graphics card filters by itself.
//!
//! The painting stays in its tiles (`tile_atlas` and `tile_map` in terrain_common.wgsl), or a big map's
//! would take a gigabyte. But a filter over tiles has to look up every texel by itself, and before it which
//! tile lies there. The ground is looked at smoothed in a dozen places (its material goes by the paint averaged
//! round a place, its walls by the hill's, the sea by the coast's), sixteen texels at a time: a fifth of all the
//! time the card spent on the ground. A quarter of its size each way is a sixteenth of the memory, and
//! one look-up in place of four, or four in place of sixteen.
//!
//! Its texels are the atlas's own (each tile's mips laid side by side, which are the mips of the whole
//! picture: tiles are 32 pixels a side), and from a texel a tile on the tiles' mean colours, as before.

use ta_formats::tnt::TILE_SIZE;

/// The art's mips that a tile's own make up, as the atlas has them: 8, 4 and 2 texels a side. (Coarser, a tile
/// is less than a texel.)
const OWN: std::ops::Range<u32> = 2..5;

/// The most texels a side of the painting put together (64 MB of them): a larger map's starts at an eighth of its
/// size, or a sixteenth.
const MOST: u32 = 4096;

/// A tile's texels at the mips [`OWN`], one mip after another (sRGB, and the alpha: 255, or how high plating stands).
pub(crate) type SmallTile = [u8; (8 * 8 + 4 * 4 + 2 * 2) * 4];

/// Where mip `l`'s texels begin in a [`SmallTile`].
const fn first_of(l: u32) -> usize {
    match l {
        2 => 0,
        3 => 8 * 8 * 4,
        _ => (8 * 8 + 4 * 4) * 4,
    }
}

/// The mips of a tile the painting is made of, from `texel(l, i)`: texel `i` (row by row) of its mip `l`.
pub(crate) fn small_tile(texel: impl Fn(u32, usize) -> [u8; 4]) -> SmallTile {
    let mut out = [0; size_of::<SmallTile>()];
    for l in OWN {
        let side = TILE_SIZE >> l;
        for (i, to) in out[first_of(l)..].chunks_exact_mut(4).take(side * side).enumerate() {
            to.copy_from_slice(&texel(l, i));
        }
    }
    out
}

/// The colour (sRGB) of texel `i` (row by row) of mip `l` of a tile, one of [`OWN`].
pub(crate) fn texel_of(tile: &SmallTile, l: u32, i: usize) -> [u8; 3] {
    let at = first_of(l) + i * 4;
    [tile[at], tile[at + 1], tile[at + 2]]
}

/// The art's mip that the painting of a map `tiles` tiles along its longer side begins with, on a graphics card whose
/// textures have at most `limit` texels a side: the finest with no more than [`MOST`], or the coarsest of the tiles'
/// [`OWN`], two texels a tile. That is a texel a cell, as the heightmap has: where the map fits, so does its painting
/// (`TerrainGpu::fits`).
fn begins_at(tiles: u32, limit: u32) -> u32 {
    OWN.clone().find(|&l| tiles * (TILE_SIZE as u32 >> l) <= MOST.min(limit)).unwrap_or(OWN.end - 1)
}

/// The painting of a map put together.
pub(crate) struct Painting {
    pub texture: wgpu::Texture,
    /// The art's mip that its first level is.
    pub from: u32,
    /// The map's size in tiles.
    tiles: [u32; 2],
    /// Every tile's own mips.
    pub small: Vec<SmallTile>,
}

impl Painting {
    /// Room for a map of `tiles` tiles, `small` its tiles' own mips. (Nothing lies in it until [`Self::lay`], and the
    /// tiles' mean colours are the terrain's to write: `averages` is their first level.)
    pub fn new(device: &wgpu::Device, tiles: [u32; 2], small: Vec<SmallTile>) -> Painting {
        let largest = tiles[0].max(tiles[1]).max(1);
        let from = begins_at(largest, device.limits().max_texture_dimension_2d);
        let side = TILE_SIZE as u32 >> from;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("painting"),
            size: wgpu::Extent3d { width: tiles[0] * side, height: tiles[1] * side, depth_or_array_layers: 1 },
            mip_level_count: OWN.end - from + (32 - largest.leading_zeros()),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Painting { texture, from, tiles, small }
    }

    /// The first level of it whose texels are tiles: their mean colours.
    pub fn averages(&self) -> u32 {
        OWN.end - self.from
    }

    /// Lays the tiles `shown` (the whole map's, row by row) at the tile positions `[x0, z0, x1, z1)`, their own mips.
    pub fn lay(&self, queue: &wgpu::Queue, shown: &[u16], [x0, z0, x1, z1]: [u32; 4]) {
        let [x1, z1] = [x1.min(self.tiles[0]), z1.min(self.tiles[1])];
        if x0 >= x1 || z0 >= z1 {
            return;
        }
        for l in self.from..OWN.end {
            let side = TILE_SIZE as u32 >> l;
            let texels = laid(&self.small, shown, self.tiles[0], [x0, z0, x1, z1], l);
            crate::terrain::write_packed(queue, &self.texture, l - self.from, [x0 * side, z0 * side, x1 * side, z1 * side], &texels, 4);
        }
    }
}

/// The texels of mip `l` of the art over the tile positions `[x0, z0, x1, z1)` of a map `across` tiles wide.
fn laid(small: &[SmallTile], shown: &[u16], across: u32, [x0, z0, x1, z1]: [u32; 4], l: u32) -> Vec<u8> {
    use rayon::prelude::*;
    let side = TILE_SIZE >> l;
    let wide = (x1 - x0) as usize;
    let line = side * 4;
    let mut out = vec![0u8; wide * line * side * (z1 - z0) as usize];
    out.par_chunks_mut(wide * line * side).zip(z0..z1).for_each(|(rows, z)| {
        let row = (z * across + x0) as usize;
        for (k, &t) in shown[row..row + wide].iter().enumerate() {
            let Some(tile) = small.get(t as usize) else { continue };
            for (y, from) in tile[first_of(l)..].chunks_exact(line).take(side).enumerate() {
                let at = (y * wide + k) * line;
                rows[at..at + line].copy_from_slice(from);
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every map whose ground a graphics card takes has a painting it takes too, and the usual maps theirs at a quarter.
    #[test]
    fn a_painting_is_no_larger_than_the_card_takes() {
        for limit in [2048, 4096, 8192, 16384] {
            // (As many cells a side as the card's textures have texels, at most.)
            for tiles in (1..=limit / 2).step_by(7).chain([limit / 2]) {
                let from = begins_at(tiles, limit);
                assert!(OWN.contains(&from) && tiles * (TILE_SIZE as u32 >> from) <= limit, "{tiles} tiles, at most {limit} texels: from mip {from}");
            }
        }
        assert_eq!([512, 513, 1024, 1025, 4096, 8192].map(|tiles| begins_at(tiles, 16384)), [2, 3, 3, 4, 4, 4]);
    }

    #[test]
    fn the_tiles_lie_side_by_side() {
        // Two tiles, told by their first byte; a texel's second is its place in the tile, its third its mip.
        let tile = |t: u8| small_tile(|l, i| [t, i as u8, l as u8, 255]);
        let small = [tile(7), tile(9)];
        // (Three tiles across, two down.)
        let shown = [0, 1, 1, 1, 0, 0];
        for l in OWN {
            let side = TILE_SIZE >> l;
            let all = laid(&small, &shown, 3, [0, 0, 3, 2], l);
            assert_eq!(all.len(), 3 * 2 * side * side * 4);
            for (i, texel) in all.chunks_exact(4).enumerate() {
                let (x, y) = (i % (3 * side), i / (3 * side));
                let want = [[7, 9][shown[y / side * 3 + x / side] as usize], (y % side * side + x % side) as u8, l as u8, 255];
                assert_eq!(texel, want, "mip {l} at {x}, {y}");
            }
            // A part of it is that part of the whole.
            let part = laid(&small, &shown, 3, [1, 1, 3, 2], l);
            for (y, row) in part.chunks_exact(2 * side * 4).enumerate() {
                let at = ((side + y) * 3 * side + side) * 4;
                assert_eq!(row, &all[at..at + 2 * side * 4], "mip {l}, row {y}");
            }
        }
    }
}
