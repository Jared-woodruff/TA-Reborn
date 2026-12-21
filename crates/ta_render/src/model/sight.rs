//! What a 3D camera sees of a model's faces from behind: looked at from all round (from a little
//! under the level to high over it), at rest, the faces whose backs are the nearest thing in
//! sight somewhere: the insides of shells through their holes, sheets from their backs. Faces
//! are drawn from the front alone, so where a face's back is nearest one sees past it, through
//! the unit or into it (halves.rs gives such faces their backs; xray.rs measures what is left).

use glam::{Vec2, Vec3};

/// A triangle of the model at rest (model space), its outward normal, and whose it is.
pub(super) struct Tri<T> {
    pub p: [Vec3; 3],
    pub normal: Vec3,
    pub of: T,
}

/// The directions looked from (from the eye into the scene): elevations from a little under the
/// level to high over it, all round, `per_ring` to each.
pub(super) fn directions(elevations: &[f32], per_ring: usize) -> Vec<Vec3> {
    let mut out = Vec::new();
    for (r, &el) in elevations.iter().enumerate() {
        for k in 0..per_ring {
            // (Every other ring turned half a step.)
            let az = std::f32::consts::TAU * (k as f32 + 0.5 * (r % 2) as f32) / per_ring as f32;
            let e = el.to_radians();
            out.push(-Vec3::new(e.cos() * az.sin(), e.sin(), e.cos() * az.cos()));
        }
    }
    out
}

/// [`look_in`] in a room of its own.
#[cfg(test)]
pub(super) fn look<T>(tris: &[Tri<T>], d: Vec3, pixel: f32, most: usize, behind: &mut [f32]) -> f32 {
    look_in(&mut Room::default(), tris, d, pixel, most, behind)
}

/// Room to look in: the picture and the triangles laid on it, kept from one look to the next.
/// (A picture a look, allocated and given back by many threads at once, keeps them waiting on
/// the heap.)
#[derive(Default)]
pub(super) struct Room {
    depth: Vec<f32>,
    what: Vec<u32>,
    laid: Vec<Laid>,
}

/// Looking along `d` (orthographic, `pixel` model units square, at most `most` across) in
/// `room`: for each triangle, the area where it is the nearest thing in sight seen from behind
/// (`behind`); the area the model covers. A triangle and one facing the other way in its plane
/// (a sheet and its back, a door of two faces): the one facing the eye is in sight, as the
/// game's culling has it. Eight pixels at once where the processor has AVX2, one by one where it
/// has not: the same sums, to the bit, either way.
pub(super) fn look_in<T>(room: &mut Room, tris: &[Tri<T>], d: Vec3, pixel: f32, most: usize, behind: &mut [f32]) -> f32 {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: the processor has AVX2.
        return unsafe { look_avx2(room, tris, d, pixel, most, behind) };
    }
    look_by(room, tris, d, pixel, most, behind, lay_on)
}

/// [`look_in`] with AVX2.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn look_avx2<T>(room: &mut Room, tris: &[Tri<T>], d: Vec3, pixel: f32, most: usize, behind: &mut [f32]) -> f32 {
    look_by(room, tris, d, pixel, most, behind, |depth, what, across, laid| lay_avx2(depth, what, across, laid))
}

/// [`look_in`], laying the triangles on the picture with `lay`.
#[inline(always)]
fn look_by<T>(room: &mut Room, tris: &[Tri<T>], d: Vec3, pixel: f32, most: usize, behind: &mut [f32], lay: impl FnOnce(&mut [f32], &mut [u32], usize, &[Laid])) -> f32 {
    const TIE: f32 = 0.02;
    if tris.is_empty() {
        return 0.0;
    }
    assert!(tris.len() < AWAY as usize);
    let (lo, hi) = tris.iter().flat_map(|t| t.p).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let (centre, radius) = ((lo + hi) * 0.5, ((hi - lo) * 0.5).length().max(0.5));
    let n = ((2.0 * radius / pixel).ceil() as usize).clamp(16, most);
    let px = 2.0 * radius / n as f32;
    let u = d.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let v = u.cross(d);
    let Room { depth, what, laid } = room;
    // Each triangle as it lies on the picture, those whose pixels' middles it may cover.
    laid.clear();
    laid.extend(tris.iter().enumerate().filter_map(|(i, t)| {
        let (front, away) = (t.normal.dot(d) <= 0.05, t.normal.dot(d) > 0.05);
        let s: [Vec2; 3] = t.p.map(|p| {
            let q = p - centre;
            Vec2::new((q.dot(u) + radius) / px, (q.dot(v) + radius) / px)
        });
        let z: [f32; 3] = t.p.map(|p| (p - centre).dot(d));
        let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
        if area.abs() < 1e-9 {
            return None;
        }
        let (a, b) = (s[0].min(s[1]).min(s[2]), s[0].max(s[1]).max(s[2]));
        let (x0, x1) = ((a.x - 0.5).ceil().max(0.0) as usize, ((b.x - 0.5).floor() as isize).min(n as isize - 1));
        let (y0, y1) = ((a.y - 0.5).ceil().max(0.0) as usize, ((b.y - 0.5).floor() as isize).min(n as isize - 1));
        if x1 < 0 || y1 < 0 || x0 > x1 as usize || y0 > y1 as usize {
            return None;
        }
        // (A triangle facing the eye shows over what lies a hair nearer in its plane; one
        // facing away only where it is a hair nearer still.)
        let i = i as u32 | if away { AWAY } else { 0 };
        Some(Laid { i, s, z, area, by: if front { TIE } else { -TIE }, x: (x0, x1 as usize), y: (y0, y1 as usize) })
    }));
    // The picture, its rows `across` pixels apart (a whole number of eights, the last pixels past
    // its right edge), its first pixel on a 32-byte line: eight pixels side by side are read
    // where eight were written (see `lay_avx2`).
    let across = n.div_ceil(LANES) * LANES;
    depth.clear();
    depth.resize(n * across + LANES, f32::MAX);
    what.clear();
    what.resize(n * across + LANES, u32::MAX);
    let (depth, what) = (aligned(depth, n * across), aligned(what, n * across));
    lay(depth, what, across, laid);
    let cell = px * px;
    let covered = count(what, behind, cell);
    covered as f32 * cell
}

/// `len` values of `store` from the first on a 32-byte line (it holds `LANES` more).
fn aligned<T>(store: &mut [T], len: usize) -> &mut [T] {
    let skip = store.as_ptr().align_offset(32).min(LANES);
    &mut store[skip..skip + len]
}

/// A triangle as [`look_in`] lays it on the picture: which it is (and whether it faces away, see
/// [`AWAY`]), its corners (in pixels) and their depths, twice its area (signed, in square
/// pixels), how much nearer than what is there a pixel of it must be to show over it (`TIE`, the
/// other way for one facing away from the eye), and the columns and rows of the pixels whose
/// middles it may cover.
struct Laid {
    i: u32,
    s: [Vec2; 3],
    z: [f32; 3],
    area: f32,
    by: f32,
    x: (usize, usize),
    y: (usize, usize),
}

/// Pixels [`lay_avx2`] takes side by side.
const LANES: usize = 8;

/// Marks a triangle facing away from the eye where the picture says which shows (`u32::MAX`
/// none).
const AWAY: u32 = 1 << 31;

/// The pixels covered, of the picture `what` shows (a whole number of eights); and to each
/// triangle facing away, the area where it is in sight (`cell` a pixel): an eight at a time,
/// those showing none facing away passed over.
#[inline(always)]
fn count(what: &[u32], behind: &mut [f32], cell: f32) -> usize {
    let shown_away = |w: u32| (w & AWAY != 0) & (w != u32::MAX);
    for eight in what.as_chunks::<LANES>().0 {
        if eight.iter().fold(false, |any, &w| any | shown_away(w)) {
            for &w in eight.iter().filter(|&&w| shown_away(w)) {
                behind[(w & !AWAY) as usize] += cell;
            }
        }
    }
    what.iter().filter(|&&w| w != u32::MAX).count()
}

/// Each triangle in turn on the pixels whose middles it covers, where it is nearer than what is
/// there, a row at a time. The sums are a pixel's as it always had them (`c` its middle): `w0 =
/// (s2 - s1).perp_dot(c - s1) / area`, `w1` the same from `s2` to `s0`, `w2 = 1 - w0 - w1`, its
/// depth `w0 z0 + w1 z1 + w2 z2`, in that order, the terms the same along the row taken once for
/// it.
fn lay_on(depth: &mut [f32], what: &mut [u32], across: usize, laid: &[Laid]) {
    for t in laid {
        let [s0, s1, s2] = t.s;
        let (e0, e1) = (s2 - s1, s0 - s2);
        let [z0, z1, z2] = t.z;
        for y in t.y.0..=t.y.1 {
            let cy = y as f32 + 0.5;
            let (a0, a1) = (e0.x * (cy - s1.y), e1.x * (cy - s2.y));
            let cells = y * across + t.x.0..=y * across + t.x.1;
            for (x, (depth, what)) in (t.x.0..).zip(depth[cells.clone()].iter_mut().zip(&mut what[cells])) {
                let cx = x as f32 + 0.5;
                let w0 = (a0 - e0.y * (cx - s1.x)) / t.area;
                let w1 = (a1 - e1.y * (cx - s2.x)) / t.area;
                let w2 = 1.0 - w0 - w1;
                let zz = w0 * z0 + w1 * z1 + w2 * z2;
                // (No branch, so that the compiler may take several pixels at once.)
                let shows = !((w0 < 0.0) | (w1 < 0.0) | (w2 < 0.0)) & (zz < *depth + t.by);
                *depth = if shows { zz } else { *depth };
                *what = if shows { t.i } else { *what };
            }
        }
    }
}

/// [`lay_on`] eight pixels at once: the same sums, each as IEEE has it (a pixel's middle, a whole
/// number and a half, is the same however it is reached), the pixels on either side of the run
/// left as they were. The eights start on eights, so that each is read where one was written:
/// eights overlapping a store not yet made would wait for it.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn lay_avx2(depth: &mut [f32], what: &mut [u32], across: usize, laid: &[Laid]) {
    use std::arch::x86_64::*;
    let step = _mm256_setr_ps(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0);
    let (zero, one, eight) = (_mm256_setzero_ps(), _mm256_set1_ps(1.0), _mm256_set1_ps(LANES as f32));
    // Each eight's terms of the sums that are the same on every row, and which of its pixels lie
    // in the run.
    let mut columns: Vec<(__m256, __m256, __m256)> = Vec::with_capacity(across / LANES);
    for t in laid {
        let [s0, s1, s2] = t.s;
        let (e0, e1) = (s2 - s1, s0 - s2);
        let (e0y, e1y, s1x, s2x) = (_mm256_set1_ps(e0.y), _mm256_set1_ps(e1.y), _mm256_set1_ps(s1.x), _mm256_set1_ps(s2.x));
        let (z0, z1, z2) = (_mm256_set1_ps(t.z[0]), _mm256_set1_ps(t.z[1]), _mm256_set1_ps(t.z[2]));
        let (area, by, id) = (_mm256_set1_ps(t.area), _mm256_set1_ps(t.by), _mm256_set1_epi32(t.i as i32));
        // (Before the run's first pixel's middle, past its last one's.)
        let (start, end) = (_mm256_set1_ps(t.x.0 as f32), _mm256_set1_ps((t.x.1 + 1) as f32));
        // The eights each row's run lies in, and their first pixels' middles.
        let first = t.x.0 / LANES * LANES;
        let len = (t.x.1 + 1 - first).div_ceil(LANES) * LANES;
        let mut cx = _mm256_add_ps(_mm256_set1_ps(first as i32 as f32 + 0.5), step);
        columns.clear();
        for _ in 0..len / LANES {
            let run = _mm256_and_ps(_mm256_cmp_ps::<_CMP_GT_OQ>(cx, start), _mm256_cmp_ps::<_CMP_LT_OQ>(cx, end));
            columns.push((_mm256_mul_ps(e0y, _mm256_sub_ps(cx, s1x)), _mm256_mul_ps(e1y, _mm256_sub_ps(cx, s2x)), run));
            cx = _mm256_add_ps(cx, eight);
        }
        for y in t.y.0..=t.y.1 {
            let cy = y as i32 as f32 + 0.5;
            let (a0, a1) = (_mm256_set1_ps(e0.x * (cy - s1.y)), _mm256_set1_ps(e1.x * (cy - s2.y)));
            let at = y * across + first;
            let (depth, what) = (&mut depth[at..at + len], &mut what[at..at + len]);
            for ((depth, what), &(m0, m1, run)) in depth.as_chunks_mut::<LANES>().0.iter_mut().zip(what.as_chunks_mut::<LANES>().0).zip(&columns) {
                let (w0, w1) = (_mm256_div_ps(_mm256_sub_ps(a0, m0), area), _mm256_div_ps(_mm256_sub_ps(a1, m1), area));
                let w2 = _mm256_sub_ps(_mm256_sub_ps(one, w0), w1);
                let zz = _mm256_add_ps(_mm256_add_ps(_mm256_mul_ps(w0, z0), _mm256_mul_ps(w1, z1)), _mm256_mul_ps(w2, z2));
                // SAFETY: eight values each, the ranges just taken.
                let (was, was_what) = unsafe { (_mm256_loadu_ps(depth.as_ptr()), _mm256_loadu_si256(what.as_ptr().cast())) };
                let outside = _mm256_or_ps(_mm256_or_ps(_mm256_cmp_ps::<_CMP_LT_OQ>(w0, zero), _mm256_cmp_ps::<_CMP_LT_OQ>(w1, zero)), _mm256_cmp_ps::<_CMP_LT_OQ>(w2, zero));
                let nearer = _mm256_and_ps(_mm256_cmp_ps::<_CMP_LT_OQ>(zz, _mm256_add_ps(was, by)), run);
                let shows = _mm256_andnot_ps(outside, nearer);
                // (Blended byte by byte, the depths too: the compiler makes a blend of floats stored
                // back where they were read a masked store, which is slow, and which a load after
                // it waits on.)
                let shows = _mm256_castps_si256(shows);
                let depth_now = _mm256_blendv_epi8(_mm256_castps_si256(was), _mm256_castps_si256(zz), shows);
                // SAFETY: as above.
                unsafe {
                    _mm256_storeu_si256(depth.as_mut_ptr().cast(), depth_now);
                    _mm256_storeu_si256(what.as_mut_ptr().cast(), _mm256_blendv_epi8(was_what, id, shows));
                }
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// [`look`] as it was first written, a pixel at a time: what it must still see, to the bit.
    pub(in super::super) fn look_by_pixel<T>(tris: &[Tri<T>], d: Vec3, pixel: f32, most: usize, behind: &mut [f32]) -> f32 {
        const TIE: f32 = 0.02;
        if tris.is_empty() {
            return 0.0;
        }
        let (lo, hi) = tris.iter().flat_map(|t| t.p).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let (centre, radius) = ((lo + hi) * 0.5, ((hi - lo) * 0.5).length().max(0.5));
        let n = ((2.0 * radius / pixel).ceil() as usize).clamp(16, most);
        let px = 2.0 * radius / n as f32;
        let u = d.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let v = u.cross(d);
        let mut depth = vec![f32::MAX; n * n];
        let mut what = vec![u32::MAX; n * n];
        for (i, t) in tris.iter().enumerate() {
            let front = t.normal.dot(d) <= 0.05;
            let s: [Vec2; 3] = t.p.map(|p| {
                let q = p - centre;
                Vec2::new((q.dot(u) + radius) / px, (q.dot(v) + radius) / px)
            });
            let z: [f32; 3] = t.p.map(|p| (p - centre).dot(d));
            let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let (a, b) = (s[0].min(s[1]).min(s[2]), s[0].max(s[1]).max(s[2]));
            let (x0, x1) = ((a.x - 0.5).ceil().max(0.0) as usize, ((b.x - 0.5).floor() as isize).min(n as isize - 1));
            let (y0, y1) = ((a.y - 0.5).ceil().max(0.0) as usize, ((b.y - 0.5).floor() as isize).min(n as isize - 1));
            if x1 < 0 || y1 < 0 {
                continue;
            }
            for y in y0..=y1 as usize {
                for x in x0..=x1 as usize {
                    let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = (s[2] - s[1]).perp_dot(c - s[1]) / area;
                    let w1 = (s[0] - s[2]).perp_dot(c - s[2]) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let zz = w0 * z[0] + w1 * z[1] + w2 * z[2];
                    let k = y * n + x;
                    if if front { zz < depth[k] + TIE } else { zz < depth[k] - TIE } {
                        depth[k] = zz;
                        what[k] = i as u32;
                    }
                }
            }
        }
        let mut covered = 0.0;
        for &w in &what {
            if w == u32::MAX {
                continue;
            }
            covered += px * px;
            if tris[w as usize].normal.dot(d) > 0.05 {
                behind[w as usize] += px * px;
            }
        }
        covered
    }

    /// The triangles laid with the widest lanes the processor has.
    fn lay_widest(depth: &mut [f32], what: &mut [u32], across: usize, laid: &[Laid]) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: the processor has AVX2.
            return unsafe { lay_avx2(depth, what, across, laid) };
        }
        lay_on(depth, what, across, laid)
    }

    /// Triangles of every size and shape, slivers, flat ones and sheets with their backs in
    /// their plane, looked at from every height and at every fineness: [`look`] sees what it saw
    /// a pixel at a time, to the bit (and what the processor's widest lanes see, the narrower
    /// ones see too).
    #[test]
    fn a_row_at_a_time_sees_what_a_pixel_at_a_time_saw() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut seen = 0.0;
        for case in 0..48 {
            let scale = [0.3, 2.0, 15.0, 60.0][case % 4];
            let mut tris = Vec::new();
            for _ in 0..1 + case * 3 {
                let c = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * scale;
                let reach = scale * next();
                let mut p = [0, 1, 2].map(|_| c + Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * reach);
                // (Slivers, and triangles with no area at all.)
                match (next() * 10.0) as u32 {
                    0 => p[2] = p[0] + (p[1] - p[0]) * next() + Vec3::splat(1e-4 * next()),
                    1 => p[2] = p[1],
                    _ => {}
                }
                let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                tris.push(Tri { p, normal, of: () });
                if next() < 0.25 {
                    tris.push(Tri { p: [p[0], p[2], p[1]], normal: -normal, of: () });
                }
            }
            for d in directions(&[-12.0, 2.0, 16.0, 52.0, 89.9, 90.0], 7) {
                for (pixel, most) in [(0.6, 160), (0.35, 320), (2.0, 16), (0.05, 40), (1e-3, 24)] {
                    let (mut by_pixel, mut by_rows, mut narrow) = (vec![0.0f32; tris.len()], vec![0.0f32; tris.len()], vec![0.0f32; tris.len()]);
                    let a = look_by_pixel(&tris, d, pixel, most, &mut by_pixel);
                    let b = look(&tris, d, pixel, most, &mut by_rows);
                    // (And without the processor's widest lanes, as where it has none.)
                    let c = look_by(&mut Room::default(), &tris, d, pixel, most, &mut narrow, lay_on);
                    assert_eq!(b.to_bits(), c.to_bits());
                    // (The area covered, once summed pixel by pixel, drifted from the pixels' count
                    // times their area by up to a few tenths of a percent.)
                    assert!((a - b).abs() <= 0.005 * a.max(b), "case {case}, {d}, {pixel}: {a} {b}");
                    let bits = |v: &[f32]| v.iter().map(|a| a.to_bits()).collect::<Vec<_>>();
                    assert_eq!(bits(&by_pixel), bits(&by_rows), "case {case}, {d}, {pixel}");
                    assert_eq!(bits(&by_pixel), bits(&narrow), "case {case}, {d}, {pixel}");
                    // (And the narrower lanes as the widest.)
                    let (mut depth, mut what) = (vec![f32::MAX; 64 * 64 + LANES], vec![u32::MAX; 64 * 64 + LANES]);
                    let laid: Vec<Laid> = (0..tris.len().min(40))
                        .map(|i| {
                            let s = [(); 3].map(|_| Vec2::new(next() * 70.0 - 3.0, next() * 70.0 - 3.0));
                            let (a, b) = (s[0].min(s[1]).min(s[2]), s[0].max(s[1]).max(s[2]));
                            let clamp = |v: f32| v.clamp(0.0, 63.0) as usize;
                            Laid { i: i as u32, s, z: [next(), next(), next()], area: (s[1] - s[0]).perp_dot(s[2] - s[0]), by: if next() < 0.5 { 0.02 } else { -0.02 }, x: (clamp((a.x - 0.5).ceil()), clamp((b.x - 0.5).floor())), y: (clamp((a.y - 0.5).ceil()), clamp((b.y - 0.5).floor())) }
                        })
                        .filter(|t| t.area.abs() >= 1e-9 && t.x.0 <= t.x.1 && t.y.0 <= t.y.1)
                        .collect();
                    let (mut narrow_depth, mut narrow_what) = (depth.clone(), what.clone());
                    lay_widest(&mut depth, &mut what, 64, &laid);
                    lay_on(&mut narrow_depth, &mut narrow_what, 64, &laid);
                    assert_eq!(bits(&depth), bits(&narrow_depth));
                    assert_eq!(what, narrow_what);
                    seen += a;
                }
            }
        }
        assert!(seen > 0.0);
    }
}
