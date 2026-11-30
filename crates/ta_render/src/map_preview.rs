//! A map's picture for the menus' map pickers: drawn from the map's own art at the size it is
//! shown, not TA's stored minimap (252 pixels at most, each pixel snapped to the nearest
//! palette colour: flat greens, olive deserts, pink speckle, stray pixels, blurred when
//! blown up). The art over the minimap's window is averaged in linear light (a box filter,
//! so dithering becomes the colour it stands for), and the heights add a little relief, lit
//! from the north-west as TA's art is.

use ta_formats::image::Palette;
use ta_formats::tnt::{CELL_SIZE, TILE_SIZE, TntMap, minimap_window};

use crate::util::{linear_to_srgb, srgb_to_linear_lut};

/// A map's picture.
pub struct MapPicture {
    pub width: usize,
    pub height: usize,
    /// Opaque sRGB pixels, row by row.
    pub rgba: Vec<u8>,
    /// The ground it shows in world pixels, from its `origin` (the minimap's window: start
    /// positions are placed on it as on the minimap).
    pub area: (f32, f32),
    /// Where that ground begins (world pixels from the map's top left corner: none but
    /// [`render_area`]'s begin elsewhere).
    pub origin: (f32, f32),
}

/// How strongly the heights shade the picture (0: the art as painted).
const RELIEF: f32 = 0.35;

/// The picture of `map`'s minimap window, `long_side` pixels along its longer side (at most
/// the art's own size).
pub fn render(map: &TntMap, palette: &Palette, long_side: u32) -> MapPicture {
    let (ww, wh) = minimap_window(map.width, map.height);
    render_cells(map, palette, long_side, (0, 0), (ww as usize, wh as usize))
}

/// The picture of the whole of `map` (the battle's minimap: the minimap's window leaves out
/// ground the battle shows), `long_side` pixels along its longer side.
pub fn render_whole(map: &TntMap, palette: &Palette, long_side: u32) -> MapPicture {
    render_cells(map, palette, long_side, (0, 0), (map.width as usize, map.height as usize))
}

/// Something standing on the ground, laid on a map's picture as a shade (a tree, a rock: TA's are
/// drawn over the ground, not in its art): where (world pixels: x, z), how far it reaches, and how
/// much of the ground's light it leaves (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    pub at: [f32; 2],
    pub radius: f32,
    pub light: f32,
}

/// `shades` laid on `picture`: the ground under each darkened as its light says in its middle,
/// less and less out to its edge (a canopy's shadow rather than a disc).
pub fn lay(picture: &mut MapPicture, shades: &[Shade]) {
    let (w, h) = (picture.width, picture.height);
    let (sx, sz) = (w as f32 / picture.area.0.max(1.0), h as f32 / picture.area.1.max(1.0));
    for s in shades {
        let (cx, cz) = ((s.at[0] - picture.origin.0) * sx, (s.at[1] - picture.origin.1) * sz);
        let r = (s.radius * sx).max(0.6);
        if cx + r < 0.0 || cz + r < 0.0 || cx - r > w as f32 || cz - r > h as f32 {
            continue;
        }
        let (x0, x1) = ((cx - r - 1.0).floor().max(0.0) as usize, ((cx + r + 1.0).ceil() as usize).min(w));
        let (y0, y1) = ((cz - r - 1.0).floor().max(0.0) as usize, ((cz + r + 1.0).ceil() as usize).min(h));
        for y in y0..y1 {
            for x in x0..x1 {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cz) / r;
                let cover = (1.0 - d * d).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let k = 1.0 - cover * (1.0 - s.light);
                    for c in &mut picture.rgba[(y * w + x) * 4..][..3] {
                        *c = (*c as f32 * k).round() as u8;
                    }
                }
            }
        }
    }
}

/// The picture of the ground `area` of `map` (world pixels: left, top, right, bottom; made whole
/// cells, on the map), `long_side` pixels along its longer side: the companion's map zoomed in,
/// what it shows drawn at the size it is shown. Its [`MapPicture::origin`] is where it begins.
pub fn render_area(map: &TntMap, palette: &Palette, area: [f32; 4], long_side: u32) -> MapPicture {
    let cell = CELL_SIZE as f32;
    let (cells_w, cells_h) = (map.width as usize, map.height as usize);
    let first = |v: f32, most: usize| ((v / cell).floor().max(0.0) as usize).min(most.saturating_sub(1));
    let last = |v: f32, most: usize| ((v / cell).ceil().max(0.0) as usize).min(most);
    let (x0, y0) = (first(area[0], cells_w), first(area[1], cells_h));
    let (x1, y1) = (last(area[2], cells_w).max(x0 + 1), last(area[3], cells_h).max(y0 + 1));
    render_cells(map, palette, long_side, (x0, y0), (x1 - x0, y1 - y0))
}

/// The picture of the `ww` × `wh` cells from cell (`cx`, `cy`) of `map`.
fn render_cells(map: &TntMap, palette: &Palette, long_side: u32, (cx, cy): (usize, usize), (ww, wh): (usize, usize)) -> MapPicture {
    let origin = (cx * CELL_SIZE, cy * CELL_SIZE);
    let art_w = (ww * CELL_SIZE).min((map.width_px() as usize).saturating_sub(origin.0)).max(1);
    let art_h = (wh * CELL_SIZE).min((map.height_px() as usize).saturating_sub(origin.1)).max(1);
    let long = (long_side as usize).clamp(1, art_w.max(art_h));
    let (out_w, out_h) = if art_w >= art_h { (long, (long * art_h / art_w).max(1)) } else { ((long * art_w / art_h).max(1), long) };
    // The art in blocks of `r` pixels (each the mean of its block), as fine as needed for a
    // block across an output pixel at least (a cell's 16 at most: the window is whole cells);
    // the blocks' means, weighted by how much of each an output pixel covers, are the art's.
    let mut r = 16;
    while r > 1 && (art_w / r < out_w || art_h / r < out_h) {
        r /= 2;
    }
    let blocks = blocks(map, palette, origin, art_w, art_h, r);
    let (bw, bh) = (art_w.div_ceil(r), art_h.div_ceil(r));
    let picture = area_resample(&blocks, bw, bh, out_w, out_h);
    let shade = relief(map, origin, art_w, art_h, out_w, out_h);
    let mut rgba = Vec::with_capacity(out_w * out_h * 4);
    for (c, f) in picture.iter().zip(&shade) {
        rgba.extend([linear_to_srgb(c[0] * f), linear_to_srgb(c[1] * f), linear_to_srgb(c[2] * f), 255]);
    }
    MapPicture { width: out_w, height: out_h, rgba, area: (art_w as f32, art_h as f32), origin: (origin.0 as f32, origin.1 as f32) }
}

/// The art of the window `art_w` × `art_h` from `origin` (art pixels: whole cells) in blocks of
/// `r` × `r` pixels, each its mean in linear light; each tile's blocks worked out once, however
/// often it is laid.
fn blocks(map: &TntMap, palette: &Palette, origin: (usize, usize), art_w: usize, art_h: usize, r: usize) -> Vec<[f32; 3]> {
    let lut = srgb_to_linear_lut();
    let colour: Vec<[f32; 3]> = palette.colors.iter().map(|c| [lut[c[0] as usize], lut[c[1] as usize], lut[c[2] as usize]]).collect();
    let per = TILE_SIZE / r;
    let mut tiles: Vec<Option<Vec<[f32; 3]>>> = vec![None; map.tiles.len()];
    let tiles_across = map.width_px() as usize / TILE_SIZE;
    let (bw, bh) = (art_w.div_ceil(r), art_h.div_ceil(r));
    let (ox, oy) = origin;
    let mut out = vec![[0.0f32; 3]; bw * bh];
    for ty in oy / TILE_SIZE..(oy + art_h).div_ceil(TILE_SIZE) {
        for tx in ox / TILE_SIZE..(ox + art_w).div_ceil(TILE_SIZE) {
            let index = map.tile_map.get(ty * tiles_across + tx).copied().unwrap_or(0) as usize;
            let Some(tile) = map.tiles.get(index) else { continue };
            let means = tiles[index].get_or_insert_with(|| {
                let mut means = vec![[0.0f32; 3]; per * per];
                for y in 0..TILE_SIZE {
                    for x in 0..TILE_SIZE {
                        let c = colour[tile[y * TILE_SIZE + x] as usize];
                        let m = &mut means[(y / r) * per + x / r];
                        m[0] += c[0];
                        m[1] += c[1];
                        m[2] += c[2];
                    }
                }
                let n = (r * r) as f32;
                means.iter_mut().for_each(|m| m.iter_mut().for_each(|v| *v /= n));
                means
            });
            // (The tile's blocks inside the window, where they fall in it.)
            for by in 0..per {
                let py = ty * TILE_SIZE + by * r;
                if py < oy || py >= oy + art_h {
                    continue;
                }
                for bx in 0..per {
                    let px = tx * TILE_SIZE + bx * r;
                    if px >= ox && px < ox + art_w {
                        out[(py - oy) / r * bw + (px - ox) / r] = means[by * per + bx];
                    }
                }
            }
        }
    }
    out
}

/// `src` (`sw` × `sh`) down to `dw` × `dh`, each pixel the mean of what it covers (parts of
/// pixels counted in part); across, then down.
fn area_resample(src: &[[f32; 3]], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<[f32; 3]> {
    // Each output pixel's spans of input pixels: (first, weights).
    let spans = |s: usize, d: usize| -> Vec<(usize, Vec<f32>)> {
        let scale = s as f32 / d as f32;
        (0..d)
            .map(|o| {
                let (a, b) = (o as f32 * scale, ((o + 1) as f32 * scale).min(s as f32));
                let first = (a.floor() as usize).min(s - 1);
                let last = ((b.ceil() as usize).max(first + 1)).min(s);
                let weights: Vec<f32> = (first..last).map(|i| (b.min(i as f32 + 1.0) - a.max(i as f32)).max(0.0)).collect();
                let total: f32 = weights.iter().sum::<f32>().max(1e-6);
                (first, weights.into_iter().map(|w| w / total).collect())
            })
            .collect()
    };
    let (across, down) = (spans(sw, dw), spans(sh, dh));
    let mut rows = vec![[0.0f32; 3]; dw * sh];
    for y in 0..sh {
        for (x, (first, weights)) in across.iter().enumerate() {
            let mut c = [0.0f32; 3];
            for (k, w) in weights.iter().enumerate() {
                let s = src[y * sw + first + k];
                c[0] += s[0] * w;
                c[1] += s[1] * w;
                c[2] += s[2] * w;
            }
            rows[y * dw + x] = c;
        }
    }
    let mut out = vec![[0.0f32; 3]; dw * dh];
    for (y, (first, weights)) in down.iter().enumerate() {
        for x in 0..dw {
            let mut c = [0.0f32; 3];
            for (k, w) in weights.iter().enumerate() {
                let s = rows[(first + k) * dw + x];
                c[0] += s[0] * w;
                c[1] += s[1] * w;
                c[2] += s[2] * w;
            }
            out[y * dw + x] = c;
        }
    }
    out
}

/// How much brighter or darker each output pixel is for the slope under it: lit from the
/// north-west, flat ground (and the sea's bed) as painted. (The window `art_w` × `art_h` from
/// `origin`, world pixels.)
fn relief(map: &TntMap, origin: (usize, usize), art_w: usize, art_h: usize, out_w: usize, out_h: usize) -> Vec<f32> {
    let cell = CELL_SIZE as f32;
    // The heights as a smooth field, in world pixels (a cell's height at its middle).
    let height = |x: f32, z: f32| -> f32 {
        let (fx, fz) = ((x / cell - 0.5).max(0.0), (z / cell - 0.5).max(0.0));
        let (x0, z0) = (fx.floor() as u32, fz.floor() as u32);
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let h = |x: u32, z: u32| map.height_at(x, z) as f32;
        let top = h(x0, z0) + (h(x0 + 1, z0) - h(x0, z0)) * tx;
        let bottom = h(x0, z0 + 1) + (h(x0 + 1, z0 + 1) - h(x0, z0 + 1)) * tx;
        top + (bottom - top) * tz
    };
    let sea = map.sea_level as f32;
    let light = [-0.55f32, 0.75, -0.55];
    let len = (light[0] * light[0] + light[1] * light[1] + light[2] * light[2]).sqrt();
    let light = light.map(|v| v / len);
    let (sx, sz) = (art_w as f32 / out_w as f32, art_h as f32 / out_h as f32);
    let step = sx.max(sz).max(8.0);
    let mut out = Vec::with_capacity(out_w * out_h);
    for oy in 0..out_h {
        for ox in 0..out_w {
            let (x, y) = (origin.0 as f32 + (ox as f32 + 0.5) * sx, origin.1 as f32 + (oy as f32 + 0.5) * sz);
            // (The art draws ground h high h/2 further up: the ground under this pixel.)
            let mut z = y;
            for _ in 0..2 {
                z = y + height(x, z) * 0.5;
            }
            let h = height(x, z);
            if h <= sea {
                out.push(1.0);
                continue;
            }
            let gx = (height(x + step, z) - height(x - step, z)) / (2.0 * step);
            let gz = (height(x, z + step) - height(x, z - step)) / (2.0 * step);
            let n = [-gx, 1.0, -gz];
            let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let lit = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / nl / light[1];
            out.push((1.0 + RELIEF * (lit - 1.0)).clamp(0.55, 1.35));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map `cells` cells square, every tile the same `tile`, flat at `height`.
    fn map(cells: u32, tile: [u8; TILE_SIZE * TILE_SIZE], height: u8) -> TntMap {
        let tiles_across = (cells / 2) as usize;
        TntMap {
            width: cells,
            height: cells,
            sea_level: 0,
            tiles: vec![Box::new(tile)],
            tile_map: vec![0; tiles_across * tiles_across],
            heights: vec![height; (cells * cells) as usize],
            features: vec![0; (cells * cells) as usize],
            feature_names: Vec::new(),
            minimap: ta_formats::image::IndexedImage::new(1, 1, 0),
            flags: Vec::new(),
        }
    }

    #[test]
    fn dithering_becomes_the_colour_it_stands_for() {
        let mut palette = Palette::default();
        palette.colors[1] = [255, 0, 0];
        palette.colors[2] = [0, 0, 255];
        // A checkerboard of two colours: a picture of one even colour, their mean in light.
        let tile: [u8; TILE_SIZE * TILE_SIZE] = std::array::from_fn(|i| if (i % TILE_SIZE + i / TILE_SIZE).is_multiple_of(2) { 1 } else { 2 });
        let p = render(&map(64, tile, 40), &palette, 100);
        let mean = linear_to_srgb(0.5);
        assert!(p.rgba.chunks(4).all(|c| c[0].abs_diff(mean) <= 1 && c[1] == 0 && c[2].abs_diff(mean) <= 1), "{:?}", &p.rgba[..8]);
        // The minimap's window (two cells off the right, eight off the foot), 100 across.
        assert_eq!((p.width, p.height), (100, 100 * 56 / 62));
        assert_eq!(p.area, (62.0 * 16.0, 56.0 * 16.0));
    }

    #[test]
    fn the_whole_map_for_the_battle() {
        let p = render_whole(&map(64, [3; TILE_SIZE * TILE_SIZE], 0), &Palette::default(), 128);
        assert_eq!((p.width, p.height), (128, 128));
        assert_eq!(p.area, (64.0 * 16.0, 64.0 * 16.0));
    }

    /// A part of the map drawn on its own is that part of the whole map's picture, from where it
    /// begins: the companion's view zoomed in, drawn sharp.
    #[test]
    fn a_part_of_the_map_is_drawn_as_the_whole_has_it() {
        let mut palette = Palette::default();
        for i in 0..16u8 {
            palette.colors[i as usize] = [i * 16, 255 - i * 16, (u32::from(i) * 37 % 255) as u8];
        }
        // Each tile a colour of its own, the heights rising along the map (relief too).
        let mut m = map(32, [0; TILE_SIZE * TILE_SIZE], 40);
        m.tiles = (0..16u8).map(|i| Box::new([i; TILE_SIZE * TILE_SIZE])).collect();
        m.tile_map = (0..16 * 16).map(|i| (i % 16) as u16).collect();
        m.heights = (0..32 * 32).map(|i| (i % 32) as u8 * 3).collect();
        // The whole map at its art's size, and a part of it at the same scale.
        let whole = render_whole(&m, &palette, 512);
        let part = render_area(&m, &palette, [100.0, 40.0, 300.0, 200.0], 1000);
        // (Widened to whole cells: from 96, 32 to 304, 208.)
        assert_eq!(part.origin, (96.0, 32.0));
        assert_eq!(part.area, (208.0, 176.0));
        assert_eq!((part.width, part.height), (208, 176));
        for (x, y) in [(0, 0), (37, 90), (207, 175), (120, 3)] {
            let a = &part.rgba[(y * part.width + x) * 4..][..4];
            let (wx, wy) = (x + 96, y + 32);
            let b = &whole.rgba[(wy * whole.width + wx) * 4..][..4];
            assert_eq!(a, b, "at {x}, {y}");
        }
        // Off the map's edge: kept on it.
        let edge = render_area(&m, &palette, [-50.0, 480.0, 600.0, 900.0], 64);
        assert_eq!(edge.origin, (0.0, 480.0));
        assert_eq!(edge.area, (512.0, 32.0));
    }

    /// A tree laid on the picture darkens the ground under it, less towards its edge, and nothing
    /// beyond; off the picture, nothing at all.
    #[test]
    fn a_shade_darkens_the_ground_under_it() {
        let mut palette = Palette::default();
        palette.colors[3] = [200, 180, 160];
        let mut p = render_whole(&map(16, [3; TILE_SIZE * TILE_SIZE], 0), &palette, 256);
        let before = p.rgba.clone();
        lay(&mut p, &[Shade { at: [128.0, 128.0], radius: 16.0, light: 0.5 }, Shade { at: [-500.0, 40.0], radius: 16.0, light: 0.0 }]);
        let at = |rgba: &[u8], x: usize, y: usize| rgba[(y * 256 + x) * 4];
        assert!(at(&p.rgba, 128, 128).abs_diff((at(&before, 128, 128) as f32 * 0.5).round() as u8) <= 1, "half the light in the middle");
        assert!(at(&p.rgba, 140, 128) > at(&p.rgba, 128, 128) && at(&p.rgba, 140, 128) < at(&before, 140, 128), "less towards its edge");
        assert_eq!(at(&p.rgba, 150, 128), at(&before, 150, 128), "nothing beyond it");
        assert_eq!(&p.rgba[..256 * 4], &before[..256 * 4], "the one off the picture lays nothing");
        assert!(p.rgba.chunks(4).all(|c| c[3] == 255));
    }

    #[test]
    fn never_larger_than_the_art() {
        // Eight cells: a window six across, one down (96 by 16 pixels of art).
        let p = render(&map(8, [3; TILE_SIZE * TILE_SIZE], 0), &Palette::default(), 4000);
        assert_eq!((p.width, p.height), (96, 16));
    }
}
