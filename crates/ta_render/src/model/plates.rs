//! What Reborn's shader is told of each of TA's faces, so that it draws it as worn plate rather
//! than as a polygon with a picture on it: its own plane, where it is flat and not of a curve,
//! which of its edges are folds between two plates, where a big one is cut into plates and along
//! which of the cuts rivets run, how near a muzzle its corners are (soot) and how near the ground
//! (dust).
//!
//! All of it lies in bytes TA's faces leave unused (a textured face's colour, a plain one's
//! texture coordinates, the tread of a face that is no track), so the models keep TA's own faces
//! and corners: nothing is laid over them, no silhouette moves, a big battle draws no more
//! triangles for it, and Enhanced Classic, which reads none of it, looks as it did.

use glam::{Vec2, Vec3};

/// The face's first edge is a fold too shallow for Enhanced Classic to mark (under 45 degrees, it
/// smooths across it), and still where two plates meet: it wears as an edge. The next bits are its
/// second, third and fourth edge's.
pub(super) const FOLD: u8 = 1;
/// Rivets run along the cuts parallel to the first edge; the next bit, along those parallel to the
/// last.
pub(super) const RIVETS: u8 = 1 << 4;
/// The face wears a camouflage, its patches sprayed on: their edges are soft and stray at the
/// paint's grain, where a plate's painted lines are straight.
pub(super) const SPRAYED: u8 = 1 << 6;
/// The model is one of the Core's (`is_core`): its bare steel is a red-brown one, and rusts, where
/// the Arm's (and everyone else's) is a cold blue-grey.
pub(super) const CORE: u8 = 1 << 7;

/// Whether a model is one of the Core's, by its file's name (`corgol`, `corgol_dead`), which is all
/// that tells a wreck's side.
pub(super) fn is_core(name: &str) -> bool {
    let file = name.rsplit(['/', '\\', ':']).next().unwrap_or(name);
    file.get(..3).is_some_and(|side| side.eq_ignore_ascii_case("cor")) && file.as_bytes().get(3).is_some_and(u8::is_ascii_alphanumeric)
}

/// A flat face's own plane: its light falls on that, whatever its smoothed corners say (they are
/// Enhanced Classic's; a face of a curve, see `smooth::curves`, keeps them). Its normal laid out on
/// a square (an octahedron unfolded), eleven bits each way, as the bits of a number too small to
/// count as one: the vertex's first tread number, which is 0 on a face with nothing told of it and
/// far bigger than this on a track running.
pub(super) fn plane(normal: Vec3) -> f32 {
    let n = normal / (normal.x.abs() + normal.y.abs() + normal.z.abs()).max(1e-6);
    let side = |c: f32| if c < 0.0 { -1.0 } else { 1.0 };
    let (u, v) = if n.z >= 0.0 { (n.x, n.y) } else { ((1.0 - n.y.abs()) * side(n.x), (1.0 - n.x.abs()) * side(n.y)) };
    // (1 to 2047, 1024 the middle: never 0 both.)
    let code = |c: f32| (1024.0 + c * 1023.0).round().clamp(1.0, 2047.0) as u32;
    f32::from_bits(code(u) | code(v) << 11)
}

/// How far from a muzzle a corner is told apart (soot; model units): a byte, 255 at the muzzle, 0
/// from this far.
const SOOT_REACH: f32 = 32.0;

/// How high over the ground a model of lowest and highest points `bottom` and `top` takes its dust:
/// to a Kbot's shins, a tank's skirts and the foot of a wall. None (0) for one that does not stand
/// on the ground: a ship.
pub(super) fn dust_reach(bottom: f32, top: f32) -> f32 {
    if bottom > -2.0 { ((top - bottom) * 0.4).clamp(5.0, 16.0) } else { 0.0 }
}

/// A corner's soot and dust bytes: `p` its place in the model at rest, `muzzles` where the model's
/// weapons fire from and its engines blow, `reach` how high its dust goes (`dust_reach`): 255 on the
/// ground, 0 from there.
pub(super) fn weather(p: Vec3, muzzles: &[Vec3], reach: f32) -> [u8; 2] {
    let near = |d: f32, reach: f32| (255.0 * (1.0 - d / reach)).round().clamp(0.0, 255.0) as u8;
    let soot = muzzles.iter().map(|m| m.distance(p)).fold(f32::MAX, f32::min);
    [near(soot, SOOT_REACH), if reach > 0.0 { near(p.y.max(0.0), reach) } else { 0 }]
}

/// A plate is about this long at most (model units, some four to a metre): a bigger face is laid
/// with several.
const PLATE_SPAN: f32 = 13.0;
/// The smallest face (square model units) worth cutting.
const PLATE_AREA: f32 = 90.0;
/// How much the paint may change along a cut (its mean change of lightness from one texel to the
/// next): busier, the cut would cross what TA painted there (its lamps, its emblems), and is left
/// out. And how much a cut prefers its own share of the face to a calmer place further off.
const CALM: f32 = 0.012;
const CUT_DRIFT: f32 = 0.01;

/// A texture's paint at its own size, as its lightness a little smoothed (TA's dither evened
/// out): where the cuts laying a big face with several plates may run without crossing what is
/// painted on it (see [`cuts`]), and how it draws out (see model.rs `brushed_uvs`).
pub(super) struct PaintMap {
    w: usize,
    h: usize,
    light: Vec<f32>,
    /// TA painted it with plates of its own: they are the face's, and it is cut into no others.
    has_plates: bool,
}

impl PaintMap {
    /// From a texture's lightness (0..1), `w` by `h`, row by row.
    pub fn new(w: usize, h: usize, light: &[f32]) -> Option<PaintMap> {
        if w == 0 || h == 0 || light.len() != w * h {
            return None;
        }
        let has_plates = super::camouflage::has_plates(&super::remaster::Grid { w, h, data: light.to_vec() });
        let at = |x: isize, y: isize| light[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize];
        let light = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                (at(x, y) * 4.0 + (at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1)) * 2.0 + at(x - 1, y - 1) + at(x + 1, y - 1) + at(x - 1, y + 1) + at(x + 1, y + 1)) / 16.0
            })
            .collect();
        Some(PaintMap { w, h, light, has_plates })
    }

    /// Its texels across (u) and down (v).
    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// The lightness at texture coordinates `uv` (bilinear).
    fn at(&self, uv: Vec2) -> f32 {
        let p = (uv.clamp(Vec2::ZERO, Vec2::ONE) * Vec2::new(self.w as f32, self.h as f32) - 0.5).max(Vec2::ZERO);
        let (x0, y0) = (p.x.floor() as usize, p.y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (p.x - x0 as f32, p.y - y0 as f32);
        let l = |x: usize, y: usize| self.light[y * self.w + x];
        let top = l(x0.min(self.w - 1), y0.min(self.h - 1)) * (1.0 - fx) + l(x1, y0.min(self.h - 1)) * fx;
        let bottom = l(x0.min(self.w - 1), y1) * (1.0 - fx) + l(x1, y1) * fx;
        top * (1.0 - fy) + bottom * fy
    }

    /// How much the paint changes along v (`along_v`) or along u, from texel to texel on
    /// average, but for each line's change from end to end: what drawing the paint out that way
    /// turns into streaks (a ramp across it, or stripes along it, nothing).
    pub fn streaky(&self, along_v: bool) -> f32 {
        let (lines, n) = if along_v { (self.w, self.h) } else { (self.h, self.w) };
        let l = |line: usize, k: usize| if along_v { self.light[k * self.w + line] } else { self.light[line * self.w + k] };
        let mut total = 0.0;
        for line in 0..lines {
            let changes: f32 = (1..n).map(|k| (l(line, k) - l(line, k - 1)).abs()).sum();
            total += (changes - (l(line, n - 1) - l(line, 0)).abs()) / (n - 1).max(1) as f32;
        }
        total / lines.max(1) as f32
    }

    /// The few lines of the paint (`lines` of them, side by side) running along u (`along_u`)
    /// or along v that draw out best into stripes: the most painted along them (lines, panel
    /// edges, the paint's tones), the least changing from one to the next, and nearest the
    /// paint's own lightness on the whole. Their start (0..1).
    pub fn stripe_lines(&self, along_u: bool, lines: usize) -> f32 {
        let (count, n) = if along_u { (self.h, self.w) } else { (self.w, self.h) };
        let l = |line: usize, k: usize| if along_u { self.light[line * self.w + k] } else { self.light[k * self.w + line] };
        let mean = self.light.iter().sum::<f32>() / self.light.len().max(1) as f32;
        let lines = lines.clamp(1, count);
        let score = |first: usize| {
            let band = first..first + lines;
            let rich: f32 = band.clone().map(|a| (1..n).map(|k| (l(a, k) - l(a, k - 1)).abs()).sum::<f32>()).sum::<f32>() / lines as f32;
            let unlike: f32 = band.clone().skip(1).map(|a| (0..n).map(|k| (l(a, k) - l(a - 1, k)).abs()).sum::<f32>()).sum::<f32>() / (lines - 1).max(1) as f32;
            let light = band.map(|a| (0..n).map(|k| l(a, k)).sum::<f32>()).sum::<f32>() / (lines * n) as f32;
            rich - 2.0 * unlike - (light - mean).abs() * n as f32
        };
        let best = (0..=count - lines).max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap_or(0);
        best as f32 / count as f32
    }

    /// How much is painted along the line from `a` to `b` (texture coordinates): the mean change
    /// of its lightness from one sample to the next, about a texel apart, but for the change from
    /// end to end (a gradient along it paints nothing in its way).
    fn busy(&self, a: Vec2, b: Vec2) -> f32 {
        let span = ((b - a) * Vec2::new(self.w as f32, self.h as f32)).length();
        let n = (span.ceil() as usize).clamp(2, 128);
        let first = self.at(a);
        let mut previous = first;
        let mut total = 0.0;
        for k in 1..=n {
            let l = self.at(a.lerp(b, k as f32 / n as f32));
            total += (l - previous).abs();
            previous = l;
        }
        (total - (previous - first).abs()) / n as f32
    }
}

/// A big four-cornered face of plating, for [`cuts`].
pub(super) struct Sheet<'a> {
    pub corners: &'a [Vec3],
    /// Where each corner is in its texture.
    pub uvs: &'a [[f32; 2]],
    pub normal: Vec3,
    pub paint: Option<&'a PaintMap>,
    /// Painted with a camouflage: sprayed over the plates once they were on, so a cut may cross it.
    pub camouflaged: bool,
}

/// Where the paint of a four-cornered face lies under `p`: through the two triangles it is drawn as.
fn paint_at(corners: &[Vec3], uvs: &[[f32; 2]], p: Vec3) -> Vec2 {
    let uv = |k: usize| Vec2::from(uvs[k]);
    let mut best = (f32::MAX, uv(0));
    for k in 1..corners.len().saturating_sub(1) {
        let (a, b, c) = (corners[0], corners[k], corners[k + 1]);
        let (e0, e1, e2) = (b - a, c - a, p - a);
        let (d00, d01, d11, d20, d21) = (e0.dot(e0), e0.dot(e1), e1.dot(e1), e2.dot(e0), e2.dot(e1));
        let det = d00 * d11 - d01 * d01;
        if det.abs() < 1e-9 {
            continue;
        }
        let s = (d11 * d20 - d01 * d21) / det;
        let t = (d00 * d21 - d01 * d20) / det;
        let r = 1.0 - s - t;
        // How far outside this triangle (0 inside): the best fit wins.
        let outside = (-s).max(0.0) + (-t).max(0.0) + (-r).max(0.0);
        if outside < best.0 {
            best = (outside, uv(0) * r + uv(k) * s + uv(k + 1) * t);
        }
    }
    best.1.clamp(Vec2::ZERO, Vec2::ONE)
}

/// How finely a cut's place is told (in a byte of [`cuts`]'s word; the top bit is left alone, so
/// that the word is a number wherever it passes for one).
const CUT_STEPS: f32 = 127.0;

/// Where a big face is cut into plates, as armour is laid: up to two cuts each way, about
/// [`PLATE_SPAN`] apart, those parallel to its first edge and those parallel to its last. Each a
/// byte of the word returned, its share of the way from that edge to the one across (in
/// [`CUT_STEPS`]ths, 0: none): the first edge's cuts in the low two bytes, the last's in the high
/// two. Each runs near its even share of the face, moved to where the paint is calmest along it
/// and left out where it would cross what is painted wherever it went; none where TA painted
/// plates of its own (a gap across those was one line too many). Only across sides that run
/// parallel (within about 6 degrees), so that the cuts do too: cuts fanning across an odd
/// quadrilateral would read as cracks in it. And the flags of the rivets along them.
pub(super) fn cuts(sheet: &Sheet) -> (u32, u8) {
    let c = sheet.corners;
    if c.len() != 4 || sheet.uvs.len() != 4 || sheet.paint.is_some_and(|paint| paint.has_plates) {
        return (0, 0);
    }
    let centre = c.iter().copied().sum::<Vec3>() / 4.0;
    // (Flat and convex.)
    if c.iter().any(|&p| (p - centre).dot(sheet.normal).abs() > 0.05) {
        return (0, 0);
    }
    let turns = [0, 1, 2, 3].map(|k| (c[(k + 1) % 4] - c[k]).cross(c[(k + 2) % 4] - c[(k + 1) % 4]).dot(sheet.normal));
    if turns.iter().any(|t| t * turns[0] <= 0.0) {
        return (0, 0);
    }
    let area = (c[2] - c[0]).cross(c[3] - c[1]).length() * 0.5;
    if area < PLATE_AREA {
        return (0, 0);
    }
    let parallel = |a: Vec3, b: Vec3| a.normalize_or_zero().dot(b.normalize_or_zero()) > 0.995;
    // How far apart two parallel sides are.
    let between = |a: Vec3, b: Vec3, p: Vec3| {
        let along = (b - a).normalize_or_zero();
        ((p - a) - along * (p - a).dot(along)).length()
    };
    let at = |s: f32, t: f32| c[0] * ((1.0 - s) * (1.0 - t)) + c[1] * (s * (1.0 - t)) + c[2] * (s * t) + c[3] * ((1.0 - s) * t);
    let place = |plates: usize, line: &dyn Fn(f32) -> (Vec3, Vec3)| -> [u8; 2] {
        let mut out = [0u8; 2];
        for (k, cut) in (1..plates).zip(&mut out) {
            let even = k as f32 / plates as f32;
            let best = match sheet.paint {
                Some(paint) if !sheet.camouflaged => {
                    let cost = |s: f32| {
                        let (a, b) = line(s);
                        paint.busy(paint_at(c, sheet.uvs, a), paint_at(c, sheet.uvs, b)) + CUT_DRIFT * (s - even).abs() * plates as f32
                    };
                    let (cost, s) = (0..=12)
                        .map(|i| even + (i as f32 / 12.0 - 0.5) * 0.6 / plates as f32)
                        .map(|s| (cost(s), s))
                        .fold((f32::MAX, even), |b, c| if c.0 < b.0 { c } else { b });
                    (cost <= CALM).then_some(s)
                }
                _ => Some(even),
            };
            if let Some(s) = best {
                *cut = (s * CUT_STEPS).round().clamp(1.0, CUT_STEPS - 1.0) as u8;
            }
        }
        out
    };
    let plates = |extent: f32| ((extent / PLATE_SPAN).round() as usize).clamp(1, 3);
    // From the first edge to the third, and from the last to the second.
    let down = if parallel(c[1] - c[0], c[2] - c[3]) { between(c[0], c[1], c[3]) } else { 0.0 };
    let across = if parallel(c[3] - c[0], c[2] - c[1]) { between(c[0], c[3], c[1]) } else { 0.0 };
    let first = place(plates(down), &|t| (at(0.04, t), at(0.96, t)));
    let last = place(plates(across), &|s| (at(s, 0.04), at(s, 0.96)));
    let word = u32::from_le_bytes([first[0], first[1], last[0], last[1]]);
    // (Riveted across the face's length: the plates butt there. Along it they are welded.)
    let rivets = if down >= across { first[0] | first[1] } else { 0 } != 0;
    let rivets_last = if across > down { last[0] | last[1] } else { 0 } != 0;
    (word, u8::from(rivets) * RIVETS | u8::from(rivets_last) * (RIVETS << 1))
}

/// Which edges of a face with corners in order a fold's bit is for.
pub(super) fn folds(edges: impl Iterator<Item = bool>) -> u8 {
    edges.take(4).enumerate().fold(0, |bits, (k, fold)| bits | u8::from(fold) * (FOLD << k))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet lying flat, `w` along its first edge and `h` along its second, its paint laid
    /// corner to corner.
    fn sheet(w: f32, h: f32) -> Vec<Vec3> {
        vec![Vec3::ZERO, Vec3::new(w, 0.0, 0.0), Vec3::new(w, 0.0, -h), Vec3::new(0.0, 0.0, -h)]
    }

    const UVS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    fn cut(corners: &[Vec3], paint: Option<&PaintMap>, camouflaged: bool) -> ([[f32; 2]; 2], u8) {
        let (word, rivets) = cuts(&Sheet { corners, uvs: &UVS, normal: Vec3::Y, paint, camouflaged });
        assert_eq!(word & 0x8080_8080, 0, "a number wherever the word passes for one");
        let [a, b, c, d] = word.to_le_bytes().map(|b| f32::from(b) / CUT_STEPS);
        ([[a, b], [c, d]], rivets)
    }

    /// A big plain sheet is laid with plates of about the same size, their short ends riveted;
    /// a small one is one plate, and so is one with no parallel sides.
    #[test]
    fn a_big_sheet_is_laid_with_plates() {
        // (Across 40 units three plates; across 13 one.)
        let ([first, last], rivets) = cut(&sheet(40.0, 13.0), None, false);
        assert_eq!(first, [0.0, 0.0]);
        assert!((last[0] - 1.0 / 3.0).abs() < 0.01 && (last[1] - 2.0 / 3.0).abs() < 0.01, "{last:?}");
        assert_eq!(rivets, RIVETS << 1);
        let ([first, last], rivets) = cut(&sheet(13.0, 26.0), None, false);
        assert!((first[0] - 0.5).abs() < 0.01 && first[1] == 0.0 && last == [0.0, 0.0], "{first:?} {last:?}");
        assert_eq!(rivets, RIVETS);
        assert_eq!(cut(&sheet(9.0, 9.0), None, false), ([[0.0; 2]; 2], 0));
        // (A kite: no two sides run the same way.)
        let kite = [Vec3::ZERO, Vec3::new(20.0, 0.0, 6.0), Vec3::new(44.0, 0.0, 0.0), Vec3::new(20.0, 0.0, -24.0)];
        assert_eq!(cut(&kite, None, false), ([[0.0; 2]; 2], 0));
        // (A wedge: cut across the two sides that do, never along the one that slants.)
        let wedge = [Vec3::ZERO, Vec3::new(40.0, 0.0, 0.0), Vec3::new(30.0, 0.0, -26.0), Vec3::new(0.0, 0.0, -26.0)];
        let ([first, last], _) = cut(&wedge, None, false);
        assert!(first[0] > 0.0 && last == [0.0, 0.0], "{first:?} {last:?}");
    }

    /// On plain paint a cut keeps clear of what TA painted there (a lamp in the middle: the cut
    /// goes beside it), and there is none where all of it is painted; on a camouflage, sprayed
    /// over the plates, it runs where it falls.
    #[test]
    fn a_cut_keeps_clear_of_what_is_painted() {
        let n = 32;
        let lamp = |x: usize| if (14..19).contains(&x) { 1.0 } else { 0.3 };
        let paint = |f: &dyn Fn(usize, usize) -> f32| PaintMap::new(n, n, &(0..n * n).map(|i| f(i % n, i / n)).collect::<Vec<_>>()).unwrap();
        let lamps = paint(&|x, y| if y % 6 < 3 { lamp(x) } else { 0.3 });
        let ([_, last], _) = cut(&sheet(26.0, 13.0), Some(&lamps), false);
        assert!(last[0] > 0.0 && !(13.5 / 32.0..19.5 / 32.0).contains(&last[0]), "{last:?}");
        let noise = paint(&|x, y| ((x * 7 + y * 13) % 5) as f32 * 0.2);
        assert_eq!(cut(&sheet(26.0, 13.0), Some(&noise), false), ([[0.0; 2]; 2], 0));
        let ([_, last], _) = cut(&sheet(26.0, 13.0), Some(&noise), true);
        assert!((last[0] - 0.5).abs() < 0.01, "{last:?}");
        // (TA's own panel lines, faint as they are, are the plates of that face, camouflaged or not.)
        let panels = paint(&|x, y| if y == 11 || (x == 9 && y > 11) { 0.4 } else { 0.47 });
        for camouflaged in [false, true] {
            assert_eq!(cut(&sheet(26.0, 13.0), Some(&panels), camouflaged), ([[0.0; 2]; 2], 0));
        }
    }

    /// A plane's bits: never none, never big enough for a track's, and the normal back from them
    /// (as unit.wgsl's `face_plane` reads them) to a tenth of a degree.
    #[test]
    fn a_plane_is_told_in_a_number_that_is_none() {
        let read = |bits: u32| {
            let c = [bits & 2047, (bits >> 11) & 2047].map(|c| (c as f32 - 1024.0) / 1023.0);
            let z = 1.0 - c[0].abs() - c[1].abs();
            let k = (-z).max(0.0);
            let [x, y] = c.map(|c| if c >= 0.0 { c - k } else { c + k });
            Vec3::new(x, y, z).normalize()
        };
        let mut normals: Vec<Vec3> = (0..2000)
            .map(|i| {
                let (y, a) = (1.0 - (i as f32 + 0.5) / 1000.0, i as f32 * 2.399_963);
                Vec3::new(a.cos() * (1.0 - y * y).max(0.0).sqrt(), y, a.sin() * (1.0 - y * y).max(0.0).sqrt())
            })
            .collect();
        normals.extend([Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z]);
        for n in normals {
            let told = plane(n);
            assert!(told.to_bits() != 0 && told.to_bits() < 0x0080_0000 && told.abs() < 1e-30);
            assert!(read(told.to_bits()).angle_between(n) < 0.002, "{n} {}", read(told.to_bits()));
        }
        assert!(plane(Vec3::Y).to_bits() != plane(-Vec3::Y).to_bits());
    }

    /// A model's side is told by its file's name, a wreck's too: three letters and the unit's.
    #[test]
    fn a_core_model_is_known_by_its_name() {
        for core in ["objects3d/corgol.3do", "objects3d/CORGOL_dead.3do", "corak", "mods:objects3d\\corlab.3do"] {
            assert!(is_core(core), "{core}");
        }
        for other in ["objects3d/armcom.3do", "objects3d/cor.3do", "objects3d/core/armpw.3do", "talscout", "", "co"] {
            assert!(!is_core(other), "{other}");
        }
    }

    /// Soot is thickest at the muzzle and dust on the ground, and neither reaches far; a ship
    /// takes no dust.
    #[test]
    fn soot_gathers_at_the_muzzle_and_dust_at_the_foot() {
        let muzzles = [Vec3::new(0.0, 10.0, 20.0), Vec3::new(4.0, 10.0, 20.0)];
        let reach = dust_reach(0.0, 30.0);
        assert_eq!(weather(muzzles[1], &muzzles, reach)[0], 255);
        assert!((100..250).contains(&weather(Vec3::new(4.0, 10.0, 10.0), &muzzles, reach)[0]));
        assert_eq!(weather(Vec3::new(0.0, 10.0, -20.0), &muzzles, reach)[0], 0);
        assert_eq!(weather(Vec3::ZERO, &[], reach), [0, 255]);
        assert_eq!(weather(Vec3::new(0.0, 15.0, 0.0), &[], reach), [0, 0]);
        // (A ship's hull goes down under its waterline: none on it.)
        assert_eq!(weather(Vec3::ZERO, &[], dust_reach(-9.0, 40.0)), [0, 0]);
    }
}
