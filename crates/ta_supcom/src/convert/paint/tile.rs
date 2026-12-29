//! A tile's ground painted at once: what [`Painter::colour`] makes of one place after another, made
//! of a row of pixels side by side, a layer over the last. Each number comes of the same steps in
//! the same order as there, so the colours are the same to the bit (a test holds the two together):
//! a map's tiles are the same whichever way they are painted.

use ta_formats::tnt::TILE_SIZE as SIDE;
use ta_mapart::wide::of_255;

use super::{GRID, Painter};
use crate::dds::Image;

/// The ground a tile shows: where in the world each of its pixels lies. (Those of a column lie at
/// one `u`: TA's camera looks from the south.)
pub struct Ground {
    pub u: [f64; SIDE],
    pub v: [[f64; SIDE]; SIDE],
}

/// A number for each pixel of a row.
type Row = [f64; SIDE];

/// Where a row's pixels lie between the texels of a picture along one of its sides (or between a
/// heightmap's vertices): the two each lies between, and how far it is from the first.
struct Between {
    first: [i32; SIDE],
    second: [i32; SIDE],
    part: Row,
}

/// [`Between`] of positions `at` (whole numbers at the texels) along a side of `side`, which goes
/// round again (`WRAP`) or ends in its last ones.
#[inline(always)]
fn between<const WRAP: bool>(at: &Row, side: u32) -> Between {
    let side = side as i32;
    let mut b = Between { first: [0; SIDE], second: [0; SIDE], part: [0.0; SIDE] };
    for i in 0..SIDE {
        let whole = at[i].floor();
        b.part[i] = at[i] - whole;
        b.first[i] = whole as i32;
    }
    if !WRAP {
        for i in 0..SIDE {
            b.second[i] = (b.first[i].clamp(-1, side - 1) + 1).min(side - 1);
            b.first[i] = b.first[i].clamp(0, side - 1);
        }
    } else if side & (side - 1) == 0 {
        for i in 0..SIDE {
            b.first[i] &= side - 1;
            b.second[i] = (b.first[i] + 1) & (side - 1);
        }
    } else {
        for i in 0..SIDE {
            b.first[i] = b.first[i].rem_euclid(side);
            b.second[i] = if b.first[i] + 1 == side { 0 } else { b.first[i] + 1 };
        }
    }
    b
}

/// [`Between`] of world positions `at` on a picture `size` texels along that side, one repeat of
/// it covering `scale` world units.
#[inline(always)]
fn along<const WRAP: bool>(at: &Row, scale: f64, size: u32) -> Between {
    let mut texel = [0.0; SIDE];
    for i in 0..SIDE {
        texel[i] = at[i] / scale * size as f64 - 0.5;
    }
    between::<WRAP>(&texel, size)
}

/// The four texels round each pixel of a row (four bytes, red the lowest): the two of the first
/// row of texels, then the two of the second.
type Texels = [[u32; SIDE]; 4];

#[inline(always)]
fn texels(image: &Image, x: &Between, y: &Between) -> Texels {
    let (w, rgba) = (image.width as i32, image.rgba.as_slice());
    let mut t = [[0; SIDE]; 4];
    for i in 0..SIDE {
        let (a, b) = (y.first[i] * w, y.second[i] * w);
        t[0][i] = u32::from_le_bytes(rgba[(a + x.first[i]) as usize]);
        t[1][i] = u32::from_le_bytes(rgba[(a + x.second[i]) as usize]);
        t[2][i] = u32::from_le_bytes(rgba[(b + x.first[i]) as usize]);
        t[3][i] = u32::from_le_bytes(rgba[(b + x.second[i]) as usize]);
    }
    t
}

/// Channel `k` (0 to 1) of a row's pixels between their texels.
#[inline(always)]
fn channel(t: &Texels, k: usize, x: &Between, y: &Between) -> Row {
    let shift = 8 * k as u32;
    let mut out = [0.0; SIDE];
    for i in 0..SIDE {
        let a = ((t[0][i] >> shift) & 255) as i32 as f64;
        let b = ((t[1][i] >> shift) & 255) as i32 as f64;
        let c = ((t[2][i] >> shift) & 255) as i32 as f64;
        let d = ((t[3][i] >> shift) & 255) as i32 as f64;
        let top = a + (b - a) * x.part[i];
        let bottom = c + (d - c) * x.part[i];
        out[i] = of_255(top + (bottom - top) * y.part[i]);
    }
    out
}

/// `c` on its way to `to` by `t` (0 to 1).
#[inline(always)]
fn lay_over(c: &mut Row, to: &Row, t: &Row) {
    for i in 0..SIDE {
        c[i] += (to[i] - c[i]) * t[i];
    }
}

/// Whether any of a row is more than nothing.
#[inline(always)]
fn any(row: &Row) -> bool {
    let mut some = false;
    for v in row {
        some |= *v > 0.0;
    }
    some
}

/// A picture laid over the world, and where a tile's columns lie on it.
struct Laid<'a> {
    image: &'a Image,
    /// World units one repeat of it covers, down it.
    down: f64,
    x: Between,
}

impl<'a> Laid<'a> {
    #[inline(always)]
    fn new<const WRAP: bool>(image: &'a Image, across: f64, down: f64, u: &Row) -> Laid<'a> {
        Laid { image, down, x: along::<WRAP>(u, across, image.width) }
    }

    /// Its texels round a row's pixels, and where they lie between them down it.
    #[inline(always)]
    fn at<const WRAP: bool>(&self, v: &Row) -> (Texels, Between) {
        let y = along::<WRAP>(v, self.down, self.image.height);
        (texels(self.image, &self.x, &y), y)
    }
}

/// The heights (world units) of a row's pixels between the heightmap's vertices, as
/// [`super::height`].
#[inline(always)]
fn heights(m: &crate::scmap::ScMap, x: &Between, z: &Between) -> Row {
    let (w, raw, scale) = (m.width as i32 + 1, m.heights.as_slice(), m.height_scale as f64);
    let mut h = [[0i32; SIDE]; 4];
    for i in 0..SIDE {
        let (a, b) = (z.first[i] * w, z.second[i] * w);
        h[0][i] = raw[(a + x.first[i]) as usize] as i32;
        h[1][i] = raw[(a + x.second[i]) as usize] as i32;
        h[2][i] = raw[(b + x.first[i]) as usize] as i32;
        h[3][i] = raw[(b + x.second[i]) as usize] as i32;
    }
    let mut out = [0.0; SIDE];
    for i in 0..SIDE {
        let (h00, h10) = (h[0][i] as f64 * scale, h[1][i] as f64 * scale);
        let (h01, h11) = (h[2][i] as f64 * scale, h[3][i] as f64 * scale);
        let a = h00 + (h10 - h00) * x.part[i];
        let b = h01 + (h11 - h01) * x.part[i];
        out[i] = a + (b - a) * z.part[i];
    }
    out
}

/// `row`, each `by` further on.
#[inline(always)]
fn moved(row: &Row, by: f64) -> Row {
    let mut out = [0.0; SIDE];
    for i in 0..SIDE {
        out[i] = row[i] + by;
    }
    out
}

/// The decals that may lie over some of a tile, and the squares of the world ([`GRID`]) it
/// touches: a decal is looked for only over the squares it was put down for.
struct Over {
    /// Each decal's number, and the squares it was put down for (a bit for each).
    decals: Vec<(u32, u32)>,
    /// The first of the squares, across and down, and how many there are across.
    first: [f64; 2],
    across: u32,
}

impl Over {
    /// Those over the ground between `lo` and `hi`: none, or more squares than there are bits
    /// for (`Err`: ground seen from very far off).
    fn of(p: &Painter<'_>, lo: [f64; 2], hi: [f64; 2]) -> Result<Over, ()> {
        let middle = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
        let half = [(hi[0] - lo[0]) * 0.5, (hi[1] - lo[1]) * 0.5];
        // (Squares outside the world hold none.)
        let first = [(lo[0] / GRID).floor().max(0.0), (lo[1] / GRID).floor().max(0.0)];
        let last = [(hi[0] / GRID).floor().min(p.grid_w as f64 - 1.0), (hi[1] / GRID).floor().min(p.grid_h as f64 - 1.0)];
        let mut over = Over { decals: Vec::new(), first, across: 0 };
        if last[0] < first[0] || last[1] < first[1] {
            return Ok(over);
        }
        let (across, down) = ((last[0] - first[0]) as usize + 1, (last[1] - first[1]) as usize + 1);
        if across * down > u32::BITS as usize {
            return Err(());
        }
        over.across = across as u32;
        for z in 0..down {
            for x in 0..across {
                let square = (first[1] as usize + z) * p.grid_w + first[0] as usize + x;
                for &d in &p.grid[square] {
                    match over.decals.iter_mut().find(|o| o.0 == d) {
                        Some(o) => o.1 |= 1 << (z * across + x),
                        None if p.decals[d as usize].may_reach(middle, half) => over.decals.push((d, 1 << (z * across + x))),
                        None => {}
                    }
                }
            }
        }
        // (In the map's order, as each square has them.)
        over.decals.sort_unstable();
        Ok(over)
    }

    /// The square each pixel of a row lies in (its bit; none outside the world).
    #[inline(always)]
    fn squares(&self, p: &Painter<'_>, u: &Row, v: &Row) -> [u32; SIDE] {
        let mut out = [0; SIDE];
        for i in 0..SIDE {
            let (gx, gz) = ((u[i] / GRID).floor(), (v[i] / GRID).floor());
            if gx >= 0.0 && gz >= 0.0 && gx < p.grid_w as f64 && gz < p.grid_h as f64 {
                out[i] = 1 << ((gz - self.first[1]) as u32 * self.across + (gx - self.first[0]) as u32);
            }
        }
        out
    }
}

ta_mapart::wide! {
    /// [`Painter::tile`], where no way for tanks is on it.
    fn paint(p: &Painter<'_>, ground: &Ground, over: &Over, out: &mut [[f32; 3]]) {
        let (m, u) = (p.map, &ground.u);
        // What of each picture lies under the tile's columns.
        let lower = p.lower.as_ref().map(|s| Laid::new::<true>(&s.image, s.scale, s.scale, u));
        let upper = p.upper.as_ref().map(|s| Laid::new::<true>(&s.image, s.scale, s.scale, u));
        let (width, height) = (m.width as f64, m.height as f64);
        let masks: [Option<Laid<'_>>; 2] = [
            p.masks[0].as_ref().map(|i| Laid::new::<false>(i, width, height, u)),
            p.masks[1].as_ref().map(|i| Laid::new::<false>(i, width, height, u)),
        ];
        let mut strata: Vec<(usize, Laid<'_>)> = Vec::with_capacity(8);
        for (k, s) in &p.strata {
            strata.push((*k, Laid::new::<true>(&s.image, s.scale, s.scale, u)));
        }
        let step = p.frame.cell().max(1.0);
        let vertices = m.width + 1;
        let (x_here, x_west, x_east) = (between::<false>(u, vertices), between::<false>(&moved(u, -step), vertices), between::<false>(&moved(u, step), vertices));
        for (v, out) in ground.v.iter().zip(out.as_chunks_mut::<SIDE>().0) {
            // The ground's textures, each over the last.
            let mut c = [[0.4; SIDE]; 3];
            if let Some(s) = &lower {
                let (t, y) = s.at::<true>(v);
                for k in 0..3 {
                    c[k] = channel(&t, k, &s.x, &y);
                }
            }
            if !strata.is_empty() {
                let mut shares = [const { None }; 2];
                for (share, mask) in shares.iter_mut().zip(&masks) {
                    if let Some(mask) = mask {
                        let (t, y) = mask.at::<false>(v);
                        *share = Some((t, y, &mask.x));
                    }
                }
                for (k, s) in &strata {
                    let Some((t, y, x)) = &shares[k / 4] else { continue };
                    let mut share = channel(t, k % 4, x, y);
                    for i in 0..SIDE {
                        share[i] = (2.0 * share[i] - 1.0).clamp(0.0, 1.0);
                    }
                    if any(&share) {
                        let (t, y) = s.at::<true>(v);
                        for k in 0..3 {
                            lay_over(&mut c[k], &channel(&t, k, &s.x, &y), &share);
                        }
                    }
                }
            }
            if let Some(s) = &upper {
                let (t, y) = s.at::<true>(v);
                let share = channel(&t, 3, &s.x, &y);
                if any(&share) {
                    for k in 0..3 {
                        lay_over(&mut c[k], &channel(&t, k, &s.x, &y), &share);
                    }
                }
            }
            if !over.decals.is_empty() {
                let squares = over.squares(p, u, v);
                for &(d, its) in &over.decals {
                    let d = &p.decals[d as usize];
                    // (Where it is not over a pixel, that pixel's share of it is none.)
                    let (mut a, mut b, mut on, mut some) = ([0.0; SIDE], [0.0; SIDE], [0.0; SIDE], false);
                    for i in 0..SIDE {
                        let (dx, dz) = (u[i] - d.corner[0], v[i] - d.corner[1]);
                        a[i] = dx * d.along[0] + dz * d.along[1];
                        b[i] = dx * d.across[0] + dz * d.across[1];
                        let here = (a[i] >= 0.0) & (a[i] < 1.0) & (b[i] >= 0.0) & (b[i] < 1.0) & (squares[i] & its != 0);
                        on[i] = if here { 1.0 } else { 0.0 };
                        some |= here;
                    }
                    if !some {
                        continue;
                    }
                    for i in 0..SIDE {
                        a[i] = a[i] * d.image.width as f64 - 0.5;
                        b[i] = b[i] * d.image.height as f64 - 0.5;
                    }
                    let (x, y) = (between::<false>(&a, d.image.width), between::<false>(&b, d.image.height));
                    let t = texels(&d.image, &x, &y);
                    let mut share = channel(&t, 3, &x, &y);
                    for i in 0..SIDE {
                        share[i] *= on[i];
                    }
                    if any(&share) {
                        for k in 0..3 {
                            lay_over(&mut c[k], &channel(&t, k, &x, &y), &share);
                        }
                    }
                }
            }
            // Its light, by its slope: the heights a cell apart.
            let vertices = m.height + 1;
            let z = between::<false>(v, vertices);
            let (hx0, hx1) = (heights(m, &x_west, &z), heights(m, &x_east, &z));
            let (hz0, hz1) = (heights(m, &x_here, &between::<false>(&moved(v, -step), vertices)), heights(m, &x_here, &between::<false>(&moved(v, step), vertices)));
            let mut facing = [0.0; SIDE];
            for i in 0..SIDE {
                let (nx, nz) = (-(hx1[i] - hx0[i]) / (2.0 * step), -(hz1[i] - hz0[i]) / (2.0 * step));
                let l = (nx * nx + 1.0 + nz * nz).sqrt();
                facing[i] = (nx / l * p.sun[0] + 1.0 / l * p.sun[1] + nz / l * p.sun[2]).max(0.0);
            }
            for k in 0..3 {
                for i in 0..SIDE {
                    let l = p.sun_colour[k] * facing[i] + p.ambience[k];
                    c[k][i] *= p.multiplier * l + p.shadow_fill[k] * (1.0 - l);
                }
            }
            // The water over it.
            if let Some((surface, abyss, ramp)) = &p.water {
                let h = heights(m, &x_here, &z);
                let (mut deep, mut under) = ([0.0; SIDE], [0.0; SIDE]);
                for i in 0..SIDE {
                    under[i] = if h[i] < *surface { 1.0 } else { 0.0 };
                    deep[i] = ((surface - h[i]) / (surface - abyss)).clamp(0.0, 1.0);
                }
                if any(&under) {
                    let mut share = [0.0; SIDE];
                    let mut tint = [[0.0; SIDE]; 3];
                    match ramp {
                        Some(r) => {
                            let mut at = [0.0; SIDE];
                            for i in 0..SIDE {
                                at[i] = deep[i] * (r.width as f64 - 1.0) + 0.5 - 0.5;
                            }
                            let (x, y) = (between::<false>(&at, r.width), between::<false>(&[r.height as f64 * 0.5 - 0.5; SIDE], r.height));
                            let t = texels(r, &x, &y);
                            share = channel(&t, 3, &x, &y);
                            for k in 0..3 {
                                tint[k] = channel(&t, k, &x, &y);
                            }
                        }
                        None => {
                            let colour = m.water.as_ref().map_or([0.0, 0.1, 0.2], |w| w.colour);
                            for i in 0..SIDE {
                                share[i] = 0.15 + 0.7 * deep[i];
                            }
                            for k in 0..3 {
                                tint[k] = [colour[k] as f64; SIDE];
                            }
                        }
                    }
                    for i in 0..SIDE {
                        share[i] *= under[i];
                    }
                    for k in 0..3 {
                        lay_over(&mut c[k], &tint[k], &share);
                    }
                }
            }
            let mut shown = [[0.0f32; SIDE]; 3];
            for k in 0..3 {
                for i in 0..SIDE {
                    shown[k][i] = (c[k][i] * p.gain[k]).clamp(0.0, 1.0) as f32;
                }
            }
            for i in 0..SIDE {
                out[i] = [shown[0][i], shown[1][i], shown[2][i]];
            }
        }
    }
}

ta_mapart::wide! {
    /// [`Painter::tile`], one place after another.
    fn paint_places(p: &Painter<'_>, ground: &Ground, out: &mut [[f32; 3]]) {
        for (v, out) in ground.v.iter().zip(out.as_chunks_mut::<SIDE>().0) {
            for i in 0..SIDE {
                out[i] = p.colour_at(ground.u[i], v[i]);
            }
        }
    }
}

impl Painter<'_> {
    /// [`Painter::colour`] of each pixel of a tile (row by row) showing `ground`.
    pub fn tile(&self, ground: &Ground) -> Vec<[f32; 3]> {
        let (mut lo, mut hi) = (ground.v[0], ground.v[0]);
        for v in &ground.v {
            for i in 0..SIDE {
                lo[i] = lo[i].min(v[i]);
                hi[i] = hi[i].max(v[i]);
            }
        }
        let least = |row: &Row| row.iter().copied().fold(f64::INFINITY, f64::min);
        let most = |row: &Row| row.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let (lo, hi) = ([least(&ground.u), least(&lo)], [most(&ground.u), most(&hi)]);
        let mut out = vec![[0.0; 3]; SIDE * SIDE];
        match Over::of(self, lo, hi) {
            Ok(over) if !self.ways_within(lo, hi) => paint(self, ground, &over, &mut out),
            _ => paint_places(self, ground, &mut out),
        }
        out
    }

    /// Whether a way for tanks ([`Painter::open_ways`]) lies on the ground between `lo` and `hi`.
    fn ways_within(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        if self.ways.is_empty() {
            return false;
        }
        let ((x0, z0), (x1, z1)) = (self.frame.pixels(lo[0], lo[1]), self.frame.pixels(hi[0], hi[1]));
        let cells = |a: f64, b: f64, n: usize| (a / 16.0).floor().max(0.0) as usize..((b / 16.0).floor() + 1.0).clamp(0.0, n as f64) as usize;
        cells(z0, z1, self.frame.h).any(|z| cells(x0, x1, self.frame.w).any(|x| self.ways[z * self.frame.w + x].is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::land::Frame;
    use crate::files::Files;
    use crate::scmap::{Decal, Layer, Lighting, ScMap, Water};

    /// Numbers from 0 to 1, the same every time.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f64 / (1u64 << 24) as f64
        }

        fn upto(&mut self, n: f64) -> f64 {
            self.next() * n
        }
    }

    /// A picture (uncompressed) of any texels, `side` across and `down` down, a `clear` share of
    /// them seen through whole.
    fn texture(side: u32, down: u32, clear: f64, dice: &mut Dice) -> Vec<u8> {
        let mut b = crate::dds::header(side, down, 1, None);
        for _ in 0..side * down {
            let a = if dice.next() < clear { 0 } else { dice.upto(256.0) as u8 };
            b.extend([dice.upto(256.0) as u8, dice.upto(256.0) as u8, dice.upto(256.0) as u8, a]);
        }
        b
    }

    /// A tile painted at once is each of its places painted alone, to the bit: over strata of
    /// textures of every size, their masks, the upper stratum, decals turned every way (over the
    /// squares they are found by and past the world's edge), hills, the water with its ramp and
    /// without, ways for tanks, and beyond the map.
    #[test]
    fn a_tile_painted_at_once_is_its_places_painted_alone() {
        let mut dice = Dice(0x6b2f_1d93);
        let dir = crate::tests::Temp::new("paint-tile");
        let archive = dir.0.join("env.scd");
        let ramp = texture(64, 1, 0.0, &mut dice);
        let pictures: Vec<(String, Vec<u8>)> = [(8, 8), (16, 4), (6, 10), (5, 5), (64, 64), (32, 16), (7, 8), (128, 128), (3, 16), (12, 12)]
            .iter()
            .enumerate()
            .map(|(i, &(w, h))| (format!("env/x/{i}.dds"), texture(w, h, if i == 9 { 0.6 } else { 0.3 }, &mut dice)))
            .chain([("env/x/ramp.dds".to_string(), ramp)])
            .collect();
        let entries: Vec<(&str, &[u8], bool)> = pictures.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice(), false)).collect();
        std::fs::write(&archive, crate::scd::tests::zip(&entries)).unwrap();
        let files = Files::of(Vec::new(), vec![crate::scd::Scd::open(&archive).unwrap()]);
        let (w, h) = (48u32, 40u32);
        let layer = |i: usize, scale: f32| Layer { path: format!("/env/x/{i}.dds"), scale };
        // (The fourth stratum has no texture.)
        let mut albedo = vec![layer(0, 4.0), layer(1, 3.3), layer(2, 10.0), layer(3, 0.7), Layer::default(), layer(4, 4.0), layer(5, 6.5), layer(6, 2.0), layer(8, 1.3), layer(9, 9.0)];
        albedo.resize(10, Layer::default());
        let decals: Vec<Decal> = (0..40)
            .map(|i| Decal {
                kind: 1,
                textures: vec![format!("/env/x/{}.dds", [7, 9, 2][i % 3])],
                scale: [1.0 + dice.upto(9.0) as f32, 1.0, 1.0 + dice.upto(12.0) as f32],
                position: [dice.upto(56.0) as f32 - 6.0, 0.0, dice.upto(48.0) as f32 - 6.0],
                rotation: [0.0, if i % 4 == 0 { 0.0 } else { dice.upto(6.4) as f32 - 3.2 }, 0.0],
            })
            .collect();
        let hills: Vec<u16> = (0..(w + 1) * (h + 1)).map(|i| ((((i % (w + 1)) as f64 / 9.0).sin() * 6.0 + ((i / (w + 1)) as f64 / 7.0).cos() * 5.0 + 20.0 + dice.next()) * 128.0) as u16).collect();
        let (mut painted, mut under, mut decalled, mut waylaid) = (0, 0, 0, 0);
        for (shader, ramp, s) in [("TTerrainXP", "/env/x/ramp.dds", 48.0), ("TTerrain", "", 48.0), ("TTerrainXP", "", 700.0)] {
            let map = ScMap {
                width: w,
                height: h,
                height_scale: 1.0 / 128.0,
                heights: hills.clone(),
                shader: shader.into(),
                albedo: albedo.clone(),
                masks: [texture(24, 20, 0.4, &mut dice), texture(17, 20, 0.4, &mut dice)],
                decals: decals.clone(),
                lighting: Lighting { multiplier: 1.3, sun_direction: [0.6, 0.5, -0.3], ambience: [0.1, 0.05, 0.0], sun_colour: [1.1, 0.9, 0.7], shadow_fill: [0.4, 0.5, 0.7], ..Default::default() },
                water: Some(Water { surface: 20.0, deep: 12.0, abyss: 10.0, colour: [0.0, 0.4, 0.6], ramp: ramp.into() }),
                ..Default::default()
            };
            // (The third seen from so far off that a tile lies over more of the squares the decals
            // are found by than there are bits for.)
            let frame = Frame { x0: 0.0, z0: 0.0, s: 48.0 * 16.0 / s, w: 48, h: 40 };
            let mut p = Painter::new(&map, &files, frame).unwrap();
            p.gain = [1.07, 0.93, 1.0];
            for ways in [false, true] {
                if ways {
                    // (A way in one tile of nine.)
                    let way: Vec<bool> = (0..48 * 40).map(|i| (i % 48) % 6 == 2 && (i / 48) % 6 == 3).collect();
                    p.open_ways(&way, &vec![false; 48 * 40]);
                }
                for tz in -1i32..12 {
                    for tx in -1i32..13 {
                        let mut ground = Ground { u: [0.0; SIDE], v: [[0.0; SIDE]; SIDE] };
                        let lean: Vec<f64> = (0..SIDE).map(|_| dice.upto(20.0) - 10.0).collect();
                        for j in 0..SIDE {
                            for i in 0..SIDE {
                                (ground.u[i], ground.v[j][i]) = frame.world(tx as f64 * 32.0 + i as f64 + 0.5, tz as f64 * 32.0 + j as f64 * 1.1 + lean[i]);
                            }
                        }
                        let (at_once, squares) = (p.tile(&ground), |u: f64, v: f64| p.square(u, v).map_or(0, |s| p.grid[s].len()));
                        for (n, c) in at_once.iter().enumerate() {
                            let (u, v) = (ground.u[n % SIDE], ground.v[n / SIDE][n % SIDE]);
                            let alone = p.colour(u, v);
                            assert_eq!(c.map(f32::to_bits), alone.map(f32::to_bits), "{shader}, ramp {ramp:?}, ways {ways}, tile ({tx}, {tz}), pixel {n}, at ({u}, {v}): {c:?} for {alone:?}");
                            painted += 1;
                            under += (super::super::height(&map, u, v) < 20.0) as usize;
                            decalled += (squares(u, v) > 0) as usize;
                            waylaid += p.way_at(u, v).is_some() as usize;
                        }
                    }
                }
            }
        }
        // (Enough of each to have met it.)
        assert!(under * 8 > painted && decalled * 8 > painted && waylaid > 1_000, "of {painted}: {under} under water, {decalled} where decals are looked for, {waylaid} on a way");
    }
}
