//! Smooth corners: TA's models share no vertices (every face has its own corners) and are lit
//! flat. Where faces meet at a shallow angle (the facets of a barrel, a dome, a rounded hull)
//! their corners take the faces' normals averaged, so the surface reads as the curve it was
//! drawn as; folds sharper than 45 degrees stay hard.

use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;

use super::ModelVertex;

/// A face of a piece with its corners as they will be drawn.
#[derive(Clone)]
pub(super) struct SourceFace {
    pub vertices: Vec<ModelVertex>,
    /// Outwards.
    pub normal: Vec3,
    /// Added to make a form whole (see `FaceSource::late` in model.rs): TA's own faces are
    /// smoothed and shaded as if it weren't there.
    pub late: bool,
}

type Key = [i32; 3];

/// Positions to a 4096th of a unit: corners there are the same corner.
fn key(p: Vec3) -> Key {
    [p.x, p.y, p.z].map(|x| (x * 4096.0).round() as i32)
}

fn position(v: &ModelVertex) -> Vec3 {
    Vec3::from_array(v.pos)
}

fn edge(a: Vec3, b: Vec3) -> (Key, Key) {
    let (a, b) = (key(a), key(b));
    if a < b { (a, b) } else { (b, a) }
}

fn face_area(f: &SourceFace) -> f32 {
    if f.vertices.len() < 3 {
        return 0.0;
    }
    let p = position(&f.vertices[0]);
    (1..f.vertices.len() - 1)
        .map(|i| (position(&f.vertices[i]) - p).cross(position(&f.vertices[i + 1]) - p).length() * 0.5)
        .sum()
}

/// Smooths the corners of faces that meet shallowly (normals within 45 degrees across an edge
/// they share), weighting each face by its angle at the corner and its size. Returns how many
/// corners changed.
/// Faces meeting at a fold shallower than this (the cosine between their normals) are smoothed
/// together (45 degrees).
pub(super) const SHALLOW: f32 = 0.7072;

pub(super) fn smooth_normals(faces: &mut [SourceFace]) -> usize {
    // TA's own faces as if the late ones weren't there; the late ones with all of them.
    if faces.iter().any(|f| f.late) {
        let own: Vec<usize> = (0..faces.len()).filter(|&f| !faces[f].late).collect();
        let mut alone: Vec<SourceFace> = own.iter().map(|&f| faces[f].clone()).collect();
        let mut all: Vec<SourceFace> = faces.to_vec();
        let late: Vec<bool> = faces.iter().map(|f| f.late).collect();
        let changed = smooth_all(&mut alone, None) + smooth_all(&mut all, Some(&late));
        for (k, &f) in own.iter().enumerate() {
            faces[f] = alone[k].clone();
        }
        for (f, face) in all.into_iter().enumerate() {
            if faces[f].late {
                faces[f] = face;
            }
        }
        return changed;
    }
    smooth_all(faces, None)
}

/// Smooths the corners of these faces (of those `only` names, where it does).
fn smooth_all(faces: &mut [SourceFace], only: Option<&[bool]>) -> usize {
    if faces.len() > 4096 || faces.iter().map(|f| f.vertices.len()).sum::<usize>() > 40_000 {
        return 0;
    }
    let mut corners: BTreeMap<Key, Vec<(usize, usize)>> = BTreeMap::new();
    for (f, face) in faces.iter().enumerate() {
        for (v, vertex) in face.vertices.iter().enumerate() {
            corners.entry(key(position(vertex))).or_default().push((f, v));
        }
    }
    let areas: Vec<f32> = faces.iter().map(face_area).collect();
    let normals: Vec<Vec3> = faces.iter().map(|f| f.normal).collect();
    // A shared position alone is not a smooth fan: two shells may touch at a point. Corners
    // join only through an edge exactly two faces share.
    let mut edges: BTreeMap<(Key, Key), Vec<(usize, usize)>> = BTreeMap::new();
    for (f, face) in faces.iter().enumerate() {
        let n = face.vertices.len();
        for i in 0..n {
            edges.entry(edge(position(&face.vertices[i]), position(&face.vertices[(i + 1) % n]))).or_default().push((f, i));
        }
    }
    let mut adjacent: BTreeMap<(usize, usize), Vec<(usize, usize)>> = BTreeMap::new();
    for sharing in edges.values().filter(|v| v.len() == 2) {
        let ((a, i), (b, j)) = (sharing[0], sharing[1]);
        if a == b || normals[a].dot(normals[b]) < SHALLOW {
            continue;
        }
        for ia in [i, (i + 1) % faces[a].vertices.len()] {
            let at = key(position(&faces[a].vertices[ia]));
            let jb = if at == key(position(&faces[b].vertices[j])) { j } else { (j + 1) % faces[b].vertices.len() };
            adjacent.entry((a, ia)).or_default().push((b, jb));
            adjacent.entry((b, jb)).or_default().push((a, ia));
        }
    }
    let mut changed = 0;
    for shared in corners.values() {
        if shared.len() > 64 {
            continue;
        }
        for &(f, v) in shared {
            if only.is_some_and(|only| !only[f]) {
                continue;
            }
            let mut normal = Vec3::ZERO;
            let mut connected = BTreeSet::new();
            let mut pending = vec![(f, v)];
            while let Some(node) = pending.pop() {
                if normals[f].dot(normals[node.0]) >= SHALLOW && connected.insert(node) && let Some(next) = adjacent.get(&node) {
                    pending.extend(next);
                }
            }
            for &(other, corner) in &connected {
                let polygon = &faces[other].vertices;
                let p = position(&polygon[corner]);
                let before = (position(&polygon[(corner + polygon.len() - 1) % polygon.len()]) - p).normalize_or_zero();
                let after = (position(&polygon[(corner + 1) % polygon.len()]) - p).normalize_or_zero();
                let angle = before.dot(after).clamp(-1.0, 1.0).acos();
                normal += normals[other] * angle * areas[other].sqrt();
            }
            let smoothed = normal.normalize_or(normals[f]);
            changed += usize::from(smoothed.dot(normals[f]) < 0.9999);
            let vertex = &mut faces[f].vertices[v];
            vertex.normal = [(smoothed.x * 127.0).round() as i8, (smoothed.y * 127.0).round() as i8, (smoothed.z * 127.0).round() as i8, vertex.normal[3]];
        }
    }
    changed
}

/// A dome's facets at the least, how many folds each has with the next on average, and the cosine
/// of how far they turn; a ring's facets at the least, the cosine of how far they turn, and how
/// wide each may be (model units) where it folds by more than [`FINE`]: an octagonal hub is round,
/// a building's octagonal foot is not.
const DOME: usize = 12;
const DOME_FOLDS: f32 = 1.4;
const DOME_TURN: f32 = -0.17;
const RING: usize = 8;
const RING_TURN: f32 = -0.8;
const RING_WIDE: f32 = 3.5;
const FINE: f32 = 0.79;

/// The folds between a piece's faces, given as `curves` takes them: two faces that meet shallowly
/// along an edge they share, the edge, and the cosine between their normals. (Two faces, or, where
/// a shell of TA's one-sided faces has its inside added, two and the two behind them: each folds
/// into the one it meets shallowly, and into no other. No hashing: the same on every run.)
fn folds(faces: &[(&[Vec3], Vec3)]) -> Vec<(usize, usize, (Key, Key), f32)> {
    let mut edges: Vec<((Key, Key), usize)> = Vec::with_capacity(faces.len() * 4);
    for (f, (corners, _)) in faces.iter().enumerate() {
        edges.extend((0..corners.len()).map(|i| (edge(corners[i], corners[(i + 1) % corners.len()]), f)));
    }
    edges.sort_unstable();
    let mut out = Vec::new();
    for same in edges.chunk_by(|a, b| a.0 == b.0).filter(|same| same.len() <= 4) {
        let meets = |i: usize, j: usize| {
            let (a, b) = (same[i].1, same[j].1);
            a != b && faces[a].1.dot(faces[b].1) >= SHALLOW
        };
        for i in 0..same.len() {
            let Some(j) = (i + 1..same.len()).find(|&j| meets(i, j)) else { continue };
            if [i, j].iter().any(|&one| (0..same.len()).filter(|&other| other != one && meets(one, other)).count() != 1) {
                continue;
            }
            let (a, b) = (same[i].1, same[j].1);
            out.push((a, b, same[i].0, faces[a].1.dot(faces[b].1)));
        }
    }
    out
}

/// Gives each corner of a model's curves one normal, for Reborn's rounding of them close up: the
/// mean of the facets' that fold into one another there, the same for them all. (`smooth_normals`,
/// by which the shapes as TA drew them are lit, takes for each facet those within 45 degrees of its
/// own alone: where four facets of a coarse globe meet, each had another mean, and all its edges
/// showed.) Where the facets turn too far from their mean to share it, at a cone's tip, they keep
/// their own. `pieces`: each one's faces, which of them are of a curve (`curves`), and its place in
/// the model at rest: a globe can be two half globes.
pub(super) fn round_normals(pieces: &mut [(&mut Vec<SourceFace>, &[bool], Vec3)]) {
    let all: Vec<(usize, usize)> = pieces.iter().enumerate().flat_map(|(pi, (_, curves, _))| (0..curves.len()).filter(|&f| curves[f]).map(move |f| (pi, f))).collect();
    let corners: Vec<Vec<Vec3>> = all.iter().map(|&(pi, f)| pieces[pi].0[f].vertices.iter().map(|v| position(v) + pieces[pi].2).collect()).collect();
    let shape: Vec<(&[Vec3], Vec3)> = corners.iter().zip(&all).map(|(c, &(pi, f))| (&c[..], pieces[pi].0[f].normal)).collect();
    // At each corner, which facets fold into which.
    let mut meeting: BTreeMap<Key, Vec<(usize, usize)>> = BTreeMap::new();
    for (a, b, ends, _) in folds(&shape) {
        for at in [ends.0, ends.1] {
            meeting.entry(at).or_default().push((a, b));
        }
    }
    for (at, pairs) in meeting {
        let mut left: BTreeSet<usize> = pairs.iter().flat_map(|&(a, b)| [a, b]).collect();
        while let Some(first) = left.pop_first() {
            let mut fan = vec![first];
            let mut k = 0;
            while k < fan.len() {
                for &(a, b) in &pairs {
                    let next = if a == fan[k] { b } else if b == fan[k] { a } else { continue };
                    if left.remove(&next) {
                        fan.push(next);
                    }
                }
                k += 1;
            }
            // (Each counts by its angle at the corner and its size, as in `smooth_all`.)
            let mine: Vec<(usize, usize)> = fan.iter().filter_map(|&f| corners[f].iter().position(|&p| key(p) == at).map(|v| (f, v))).collect();
            let sum: Vec3 = mine
                .iter()
                .map(|&(f, v)| {
                    let (c, (pi, face)) = (&corners[f], all[f]);
                    let before = (c[(v + c.len() - 1) % c.len()] - c[v]).normalize_or_zero();
                    let after = (c[(v + 1) % c.len()] - c[v]).normalize_or_zero();
                    shape[f].1 * before.dot(after).clamp(-1.0, 1.0).acos() * face_area(&pieces[pi].0[face]).sqrt()
                })
                .sum();
            let mean = sum.normalize_or_zero();
            if mine.iter().all(|&(f, _)| shape[f].1.dot(mean) >= SHALLOW) {
                for (f, v) in mine {
                    let (pi, face) = all[f];
                    let normal = &mut pieces[pi].0[face].vertices[v].normal;
                    *normal = [(mean.x * 127.0).round() as i8, (mean.y * 127.0).round() as i8, (mean.z * 127.0).round() as i8, normal[3]];
                }
            }
        }
    }
}

/// Which of a piece's faces are of a curve TA drew with facets (a dome, a globe, a barrel, a
/// drum), and which are flat plates: a run of faces meeting shallowly is a curve where it closes
/// on itself, a dome's mesh of [`DOME`] facets or a ring of [`RING`], turning most of the way
/// round; a hull's sides, a turret's, a bomber's back fold just as shallowly from plate to plate,
/// and are no curve. (Enhanced Classic smooths across them all; Reborn, the curves alone.) `faces`:
/// each one's corners and normal, those added to make a form whole among them: half a barrel of
/// TA's and its other half are a barrel.
pub(super) fn curves(faces: &[(&[Vec3], Vec3)]) -> Vec<bool> {
    let mut out = vec![false; faces.len()];
    if faces.len() < RING || faces.len() > 4096 {
        return out;
    }
    let mut parent: Vec<usize> = (0..faces.len()).collect();
    fn root(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k {
            parent[k] = parent[parent[k]];
            k = parent[k];
        }
        k
    }
    let folds = folds(faces);
    for &(a, b, ..) in &folds {
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        parent[rb] = ra;
    }
    // Each run's faces and folds; how many faces each face joins.
    let mut runs: BTreeMap<usize, (Vec<usize>, Vec<f32>)> = BTreeMap::new();
    for f in 0..faces.len() {
        runs.entry(root(&mut parent, f)).or_default().0.push(f);
    }
    let mut joins = vec![0usize; faces.len()];
    for &(a, b, _, cos) in &folds {
        runs.entry(root(&mut parent, a)).or_default().1.push(cos);
        joins[a] += 1;
        joins[b] += 1;
    }
    for (members, mut folds) in runs.into_values() {
        if members.len() < RING || folds.len() < members.len() {
            continue;
        }
        let turn = members.iter().enumerate().flat_map(|(k, &a)| members[k + 1..].iter().map(move |&b| (a, b))).map(|(a, b)| faces[a].1.dot(faces[b].1)).fold(1.0f32, f32::min);
        let dome = members.len() >= DOME && folds.len() as f32 >= members.len() as f32 * DOME_FOLDS && turn <= DOME_TURN;
        // (Two halves of one flat facet fold by nothing: no fold to judge by.)
        folds.retain(|&cos| cos < 0.9998);
        folds.sort_by(f32::total_cmp);
        let fine = folds.get(folds.len() / 2).is_some_and(|&cos| cos >= FINE);
        // (A facet's width: its shortest side.)
        let wide = |f: usize| {
            let c = faces[f].0;
            (0..c.len()).map(|k| c[k].distance(c[(k + 1) % c.len()])).fold(f32::MAX, f32::min)
        };
        let ring = turn <= RING_TURN && members.iter().all(|&f| joins[f] >= 2) && (fine || members.iter().all(|&f| wide(f) <= RING_WIDE));
        if dome || ring {
            for f in members {
                out[f] = true;
            }
        }
    }
    out
}

/// TA shaded some curved parts by hand, each facet in its own shade of a palette ramp (a fusion
/// reactor's globe, a dish's back): lit by Reborn as well, they would show every facet. The faces
/// in TA's palette colours (`colour`) joined smoothly (as `smooth_normals` joins them, three or
/// more together, across the model's pieces at rest: a globe can be two half globes) take one
/// colour, the mean of the lit half of their shades (Reborn's light shades the rest), so the light
/// falls on one surface. `pieces`: each piece's faces and its place in the model at rest (the late
/// ones left out: see `SourceFace::late`). Returns how many faces changed.
pub(super) fn even_hand_shading(pieces: &mut [(&mut Vec<SourceFace>, Vec3)], colour: impl Fn(&ModelVertex) -> bool) -> usize {
    let all: Vec<(usize, usize)> = pieces
        .iter()
        .enumerate()
        .flat_map(|(pi, (faces, _))| (0..faces.len()).filter(|&f| !faces[f].late && faces[f].vertices.first().is_some_and(&colour)).map(move |f| (pi, f)))
        .collect();
    if all.is_empty() || all.len() > 4096 {
        return 0;
    }
    let face = |k: usize| &pieces[all[k].0].0[all[k].1];
    let at = |k: usize, v: &ModelVertex| position(v) + pieces[all[k].0].1;
    let mut edges: BTreeMap<(Key, Key), Vec<usize>> = BTreeMap::new();
    for k in 0..all.len() {
        let f = face(k);
        let n = f.vertices.len();
        for i in 0..n {
            edges.entry(edge(at(k, &f.vertices[i]), at(k, &f.vertices[(i + 1) % n]))).or_default().push(k);
        }
    }
    // The groups of faces joined smoothly (union-find).
    let mut parent: Vec<usize> = (0..all.len()).collect();
    fn root(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k {
            parent[k] = parent[parent[k]];
            k = parent[k];
        }
        k
    }
    for sharing in edges.values().filter(|v| v.len() == 2) {
        let (a, b) = (sharing[0], sharing[1]);
        if a != b && face(a).normal.dot(face(b).normal) >= SHALLOW {
            let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
            parent[rb] = ra;
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for k in 0..all.len() {
        let r = root(&mut parent, k);
        groups.entry(r).or_default().push(k);
    }
    let lut = crate::util::srgb_to_linear_lut();
    // Each group's colour, then each face of it given it.
    let mut colours: Vec<(Vec<usize>, [u8; 3])> = Vec::new();
    for members in groups.values().filter(|m| m.len() >= 3) {
        // Each face's colour (linear), its brightness and its area; the lit half by area.
        let mut shades: Vec<([f32; 3], f32, f32)> = members
            .iter()
            .map(|&k| {
                let c = face(k).vertices[0].color;
                let rgb = [0, 1, 2].map(|i| lut[c[i] as usize]);
                (rgb, 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2], face_area(face(k)))
            })
            .collect();
        shades.sort_by(|a, b| b.1.total_cmp(&a.1));
        let total: f32 = shades.iter().map(|s| s.2).sum();
        if total <= 0.0 {
            continue;
        }
        let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
        for (rgb, _, area) in &shades {
            if weight >= total * 0.5 {
                break;
            }
            for i in 0..3 {
                sum[i] += rgb[i] * area;
            }
            weight += area;
        }
        colours.push((members.clone(), sum.map(|v| crate::util::linear_to_srgb(v / weight.max(1e-6)))));
    }
    let mut changed = 0;
    for (members, mean) in colours {
        for k in members {
            let (pi, f) = all[k];
            let face = &mut pieces[pi].0[f];
            changed += usize::from(face.vertices[0].color[..3] != mean);
            for v in &mut face.vertices {
                v.color[..3].copy_from_slice(&mean);
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normal(c: &[Vec3]) -> Vec3 {
        (c[1] - c[0]).cross(c[2] - c[0]).normalize()
    }

    /// The side of a drum of `n` facets (`round` of them drawn), `r` wide and `h` long.
    fn drum(n: usize, round: usize, r: f32, h: f32) -> Vec<Vec<Vec3>> {
        let at = |k: usize, y: f32| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos() * r, y, a.sin() * r)
        };
        (0..round).map(|k| vec![at(k, 0.0), at(k, h), at(k + 1, h), at(k + 1, 0.0)]).collect()
    }

    fn of_a_curve(faces: &[Vec<Vec3>]) -> Vec<bool> {
        let faces: Vec<(&[Vec3], Vec3)> = faces.iter().map(|c| (&c[..], normal(c))).collect();
        curves(&faces)
    }

    /// Curves are what closes on itself: a barrel, a wheel, a dome; a building's broad foot of
    /// many sides is as many walls, half a drum a hull's bent plate, a roof of two slopes two plates.
    #[test]
    fn a_barrel_is_a_curve_and_a_hull_is_not() {
        assert_eq!(of_a_curve(&drum(12, 12, 6.0, 20.0)), [true; 12]);
        assert_eq!(of_a_curve(&drum(9, 9, 2.0, 12.0)), [true; 9], "a thin barrel of nine sides");
        assert_eq!(of_a_curve(&drum(9, 9, 24.0, 10.0)), [false; 9], "a building's foot of nine");
        // (Eight sides fold by 45 degrees: plates, as they are to Enhanced Classic.)
        assert_eq!(of_a_curve(&drum(8, 8, 2.0, 12.0)), [false; 8]);
        assert_eq!(of_a_curve(&drum(12, 6, 6.0, 20.0)), [false; 6], "half a drum");
        let ridge = [Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, 3.0, 20.0)];
        let roof = [vec![ridge[0], ridge[1], Vec3::new(10.0, 0.0, 20.0), Vec3::new(10.0, 0.0, 0.0)], vec![ridge[1], ridge[0], Vec3::new(-10.0, 0.0, 0.0), Vec3::new(-10.0, 0.0, 20.0)]];
        assert_eq!(of_a_curve(&roof), [false; 2]);
        // A dome: rings of facets up to its top.
        let (rings, n) = (4, 12);
        let at = |ring: usize, k: usize| {
            let (up, a) = (ring as f32 / rings as f32 * std::f32::consts::FRAC_PI_2, k as f32 / n as f32 * std::f32::consts::TAU);
            Vec3::new(a.cos() * up.cos(), up.sin(), a.sin() * up.cos()) * 20.0
        };
        let dome: Vec<Vec<Vec3>> = (0..rings)
            .flat_map(|ring| (0..n).map(move |k| (ring, k)))
            .map(|(ring, k)| if ring + 1 == rings { vec![at(ring, k), Vec3::Y * 20.0, at(ring, k + 1)] } else { vec![at(ring, k), at(ring + 1, k), at(ring + 1, k + 1), at(ring, k + 1)] })
            .collect();
        assert!(of_a_curve(&dome).iter().all(|&c| c));
        // (And with the inside added that making it whole gives it: four faces to an edge.)
        let both: Vec<Vec<Vec3>> = dome.iter().cloned().chain(dome.iter().map(|c| c.iter().rev().copied().collect())).collect();
        assert!(of_a_curve(&both).iter().all(|&c| c), "a dome seen from inside too");
        // (Two crossed plates share an edge as well: no curve of them.)
        let cross = |k: usize| { let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_2).sin_cos(); vec![Vec3::ZERO, Vec3::Y * 9.0, Vec3::new(c * 9.0, 9.0, s * 9.0), Vec3::new(c * 9.0, 0.0, s * 9.0)] };
        assert_eq!(of_a_curve(&(0..8).map(|k| cross(k % 4)).collect::<Vec<_>>()), [false; 8]);
    }

    /// A globe in rings of eight facets, as coarse as the Core fusion reactor's and as it is in two
    /// pieces: four facets meet at a corner, the two across it more than 45 degrees apart. Rounded
    /// close up, all have one normal there, straight out; by `smooth_normals` each had its own, and
    /// showed its edges. A wall keeps its own; so do a cone's sides at its tip, too far apart there
    /// to share one.
    #[test]
    fn a_coarse_globes_facets_share_one_normal_at_each_corner() {
        let source = |c: &Vec<Vec3>| SourceFace {
            vertices: c.iter().map(|p| ModelVertex { pos: p.to_array(), normal: [1, 2, 3, 64], ..bytemuck::Zeroable::zeroed() }).collect(),
            normal: normal(c),
            late: false,
        };
        let rings = [-57.0f32, -29.0, 0.0, 29.0, 57.0, 90.0];
        let at = |ring: usize, k: usize| {
            let ((up, out), a) = (rings[ring].to_radians().sin_cos(), (k % 8) as f32 / 8.0 * std::f32::consts::TAU);
            if ring == 5 { Vec3::Y * 20.0 } else { Vec3::new(a.cos() * out, up, a.sin() * out) * 20.0 }
        };
        let globe: Vec<Vec<Vec3>> = (0..5)
            .flat_map(|ring| (0..8).map(move |k| (ring, k)))
            .map(|(ring, k)| if ring == 4 { vec![at(4, k), at(5, k), at(4, k + 1)] } else { vec![at(ring, k), at(ring + 1, k), at(ring + 1, k + 1), at(ring, k + 1)] })
            .collect();
        assert!(of_a_curve(&globe).iter().all(|&c| c));
        // (The lower half where it stands, a wall beside it; the upper one moved to its own origin.)
        let wall = vec![Vec3::new(40.0, 0.0, 0.0), Vec3::new(40.0, 9.0, 0.0), Vec3::new(40.0, 9.0, 9.0), Vec3::new(40.0, 0.0, 9.0)];
        let place = Vec3::new(3.0, 7.0, -2.0);
        let mut lower: Vec<SourceFace> = globe[..16].iter().chain([&wall]).map(source).collect();
        let mut upper: Vec<SourceFace> = globe[16..].iter().map(|c| source(&c.iter().map(|&p| p - place).collect())).collect();
        let curved: Vec<bool> = (0..17).map(|f| f < 16).collect();
        round_normals(&mut [(&mut lower, &curved[..], Vec3::ZERO), (&mut upper, &[true; 24][..], place)]);
        assert!(lower[16].vertices.iter().all(|v| v.normal == [1, 2, 3, 64]));
        let round: Vec<[i8; 4]> = lower[..16].iter().chain(&upper).flat_map(|f| f.vertices.iter().map(|v| v.normal)).collect();
        let mut lit: Vec<SourceFace> = globe.iter().map(source).collect();
        smooth_normals(&mut lit);
        let lit: Vec<[i8; 4]> = lit.iter().flat_map(|f| f.vertices.iter().map(|v| v.normal)).collect();
        let corners: Vec<Vec3> = globe.iter().flatten().copied().collect();
        let mut apart = 0;
        for (&p, &n) in corners.iter().zip(&round) {
            for other in (0..corners.len()).filter(|&o| key(corners[o]) == key(p)) {
                assert_eq!(round[other], n, "at {p}");
                apart += usize::from(lit[other] != lit[corners.iter().position(|&q| key(q) == key(p)).unwrap()]);
            }
            // (Round its open bottom the facets are all on one side.)
            let out = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32).normalize();
            assert!(p.y < -16.0 || out.dot(p.normalize()) > 0.99, "{out} at {p}");
            assert_eq!(n[3], 64, "its roughness stays");
        }
        assert!(apart > 0, "what the shared ones are for");
        let mut cone: Vec<SourceFace> = drum(12, 12, 4.0, 1.0).iter().map(|c| source(&vec![c[0], Vec3::Y * 30.0, c[3]])).collect();
        round_normals(&mut [(&mut cone, &[true; 12][..], Vec3::ZERO)]);
        for side in &cone {
            assert_eq!([0, 1, 2].map(|v| side.vertices[v].normal == [1, 2, 3, 64]), [false, true, false]);
        }
    }
}
