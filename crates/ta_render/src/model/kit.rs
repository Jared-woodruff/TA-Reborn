//! Reborn's tracks: the outer sides of TA's tracks, painted with their wheels, get road wheels
//! and the track running round them, fitted at load to the installed model's own faces, so the
//! shapes, the paint and the rig stay the original's.
//!
//! It reads nothing but the faces, so it works on every model, mods' included, and it leaves alone
//! what it can't place well (a pod too short for two wheels). Nothing here is drawn from TA's art.
//! (The plates of a hull are no geometry: Reborn's shader draws them on TA's own faces, see
//! plates.rs.)

use glam::{Vec2, Vec3};

use super::{FAR_FROM_EDGES, ModelVertex, f16_bits};

/// What a face is, to Reborn's detail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FaceKind {
    /// Painted plating: cut into plates where it is big (see plates.rs).
    Plating,
    /// Painted with a picture of its own that cuts would cross (a vent panel, an emblem), or in a
    /// palette colour.
    Picture,
    /// A track's side, painted with its wheels (TA's `Tredside` textures).
    TrackSide,
    /// Left as it is: lights, the treads' other faces, logos and markings.
    Keep,
}

/// A face of a piece as the kit sees it.
pub(super) struct KitFace<'a> {
    /// Its corners as the model has them (positions, paint, edges), in order.
    pub vertices: &'a [ModelVertex],
    /// Outwards.
    pub normal: Vec3,
    pub kind: FaceKind,
    /// Added to make a form whole (see `FaceSource::late` in model.rs): no track's side of TA's.
    pub late: bool,
}

/// A piece's detailed surface: its faces, the tracks' sides made tracks.
#[derive(Default)]
pub(super) struct Kit {
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u32>,
    pub wheels: usize,
}

/// How many road wheels one model may have (each is many triangles).
pub(super) const WHEELS: usize = 32;

/// The untextured layer word: no texture, one frame, a physical finish (see `ModelVertex`).
const PLAIN: u32 = 0xFFFF | (1 << 16) | (1 << 28);
/// The layer word's bit for a road wheel's hub: its uv runs across the hub, and the shader turns
/// it as the wheel rolls and draws lug nuts on it (`kit_tread`). The track's band, running, needs
/// none: its uv runs round it (see `TrackLoop`).
const WHEEL: u32 = 1 << 25;
/// How far a track's back lies in front of its face (behind its relief), so that where TA put
/// another face in the same plane facing the other way, that face is the nearer from behind and
/// shows.
const BACK_LIFT: f32 = 0.02;

/// What the tracks are made of: (sRGB colour, metallic, roughness). Rubber, and steel gone dark
/// with oil and dust, rubbed bright where it runs.
const TIRE: ([u8; 3], f32, f32) = ([40, 40, 40], 0.04, 0.84);
const HUB: ([u8; 3], f32, f32) = ([104, 108, 114], 0.7, 0.5);
const BELT: ([u8; 3], f32, f32) = ([40, 40, 39], 0.1, 0.82);
const TRACK: ([u8; 3], f32, f32) = ([66, 67, 68], 0.5, 0.6);
/// A face's back, behind what the kit put in front of it.
const BACK: ([u8; 3], f32, f32) = ([24, 24, 22], 0.1, 0.9);

fn pos(v: &ModelVertex) -> Vec3 {
    Vec3::from_array(v.pos)
}

fn packed_normal(n: Vec3, roughness: f32) -> [i8; 4] {
    let n = n.normalize_or(Vec3::Y);
    [(n.x * 127.0) as i8, (n.y * 127.0) as i8, (n.z * 127.0) as i8, (roughness.clamp(0.0, 1.0) * 127.0).round() as i8]
}

/// A plain (untextured) vertex of the kit's own material.
fn plain(template: &ModelVertex, p: Vec3, n: Vec3, (color, metallic, roughness): ([u8; 3], f32, f32)) -> ModelVertex {
    ModelVertex {
        pos: p.to_array(),
        normal: packed_normal(n, roughness),
        uv: [0, 0],
        layer: PLAIN,
        color: [color[0], color[1], color[2], (metallic * 255.0).round() as u8],
        piece: template.piece,
        edge_dist: [f16_bits(FAR_FROM_EDGES); 4],
        edge_weight: [0; 4],
        tread: [0.0; 2],
    }
}

impl Kit {
    fn start(&self) -> u32 {
        self.vertices.len() as u32
    }

    /// A triangle of the last vertices, wound to face `outward` (as the model's own faces are,
    /// see `ModelLibrary::add`: the cross product of its two edges points out).
    fn tri(&mut self, a: u32, b: u32, c: u32, outward: Vec3) {
        let (pa, pb, pc) = (pos(&self.vertices[a as usize]), pos(&self.vertices[b as usize]), pos(&self.vertices[c as usize]));
        if (pb - pa).cross(pc - pa).dot(outward) >= 0.0 {
            self.indices.extend_from_slice(&[a, b, c]);
        } else {
            self.indices.extend_from_slice(&[a, c, b]);
        }
    }

    /// A convex polygon of vertices already pushed, `first..first + n`, as a fan.
    fn fan(&mut self, first: u32, n: u32, outward: Vec3) {
        for k in 1..n.saturating_sub(1) {
            self.tri(first, first + k, first + k + 1, outward);
        }
    }

    /// A face as the model has it, its triangles wound exactly as the original's (TA's corner
    /// order, which odd polygons' normals can't be trusted to reproduce).
    fn keep(&mut self, face: &KitFace) {
        let first = self.start();
        self.vertices.extend_from_slice(face.vertices);
        for k in 1..face.vertices.len().saturating_sub(1) as u32 {
            self.indices.extend_from_slice(&[first, first + k + 1, first + k]);
        }
    }
}

/// The face again, facing the other way: TA's faces are seen from their front alone, so from
/// behind a track's side (through a pod's open inner side) its road wheels, standing out of it,
/// would show through. Its back hides them, a dark inside. It lies a hair in front of the face
/// (`BACK_LIFT`), so another face of the model in the same plane facing the other way stays in
/// front of it.
fn back(kit: &mut Kit, face: &KitFace, front: Vec3) {
    let first = kit.start();
    for v in face.vertices {
        kit.vertices.push(plain(v, pos(v) + front * BACK_LIFT, -front, BACK));
    }
    kit.fan(first, face.vertices.len() as u32, -front);
}

/// A face's corners, its centre and its area, if it is a convex polygon that is flat.
struct Outline {
    corners: Vec<Vec3>,
    centre: Vec3,
    area: f32,
}

fn outline(face: &KitFace) -> Option<Outline> {
    convex(face.vertices.iter().map(pos).collect(), face.normal)
}

fn convex(corners: Vec<Vec3>, normal: Vec3) -> Option<Outline> {
    let n = corners.len();
    if n < 3 {
        return None;
    }
    let centre = corners.iter().copied().sum::<Vec3>() / n as f32;
    let mut area = 0.0;
    for k in 0..n {
        let (a, b) = (corners[k], corners[(k + 1) % n]);
        // Flat: every corner in the face's plane.
        if (a - centre).dot(normal).abs() > 0.05 {
            return None;
        }
        // Convex: every turn the same way.
        let c = corners[(k + 2) % n];
        if (b - a).cross(c - b).dot(normal) * (corners[1] - corners[0]).cross(corners[2] - corners[1]).dot(normal) < -1e-6 {
            return None;
        }
        area += (a - centre).cross(b - centre).length() * 0.5;
    }
    Some(Outline { corners, centre, area })
}

/// The sides of a road wheel's tyre and of its hub: round, not polygons, in the Archives' and
/// the wallpapers' close-ups (the hub is the brightest part of the running gear).
const TIRE_SIDES: usize = 20;
const HUB_SIDES: usize = 16;

/// A short cylinder: its middle on a face, its axis out of it.
struct Cylinder {
    centre: Vec3,
    axis: Vec3,
    radius: f32,
    length: f32,
    sides: usize,
}

/// A short cylinder standing out of a face (its sides and its outer end).
fn cylinder(kit: &mut Kit, template: &ModelVertex, shape: Cylinder, material: ([u8; 3], f32, f32)) {
    let Cylinder { centre, axis, radius, length, sides } = shape;
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let ring = |r: f32| -> Vec<Vec3> {
        (0..sides)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / sides as f32;
                (u * a.cos() + v * a.sin()) * r
            })
            .collect()
    };
    let spokes = ring(1.0);
    let first = kit.start();
    for s in &spokes {
        kit.vertices.push(plain(template, centre + *s * radius, *s, material));
        kit.vertices.push(plain(template, centre + *s * radius + axis * length, *s, material));
    }
    for i in 0..sides as u32 {
        let j = (i + 1) % sides as u32;
        let (a0, a1, b0, b1) = (first + i * 2, first + i * 2 + 1, first + j * 2, first + j * 2 + 1);
        let out = spokes[i as usize];
        kit.tri(a0, b0, b1, out);
        kit.tri(a0, b1, a1, out);
    }
    // The outer face, its edge a little darker with a smaller ring, like a rim.
    let first = kit.start();
    for s in &spokes {
        kit.vertices.push(plain(template, centre + *s * radius + axis * length, axis, material));
    }
    kit.fan(first, sides as u32, axis);
}

/// A track's side in relief, fitted inside its outline (the side's faces taken together: some
/// of TA's are two faces): the faces a dark belt, a row of road wheels and the track round them
/// standing a little out of it, as a bas-relief does, deep enough to catch the light and cast
/// shade, shallow enough that nothing sticks out past the model's outline. The band round the
/// wheels is as tall as the side allows, a little smaller where its ends slope in too far for
/// two wheels or more; on a short wedge of a pod even that won't go, and the side keeps TA's
/// paint (a tiny pair of wheels in a big pod would look like eyes). As the unit drives the band's
/// links run round the wheels with the ground under them and the wheels' hubs turn, as TA's
/// painted treads run (`side`: how far to the side the track is in the model, which sets how it
/// runs as the unit turns).
fn track(kit: &mut Kit, members: &[&KitFace], outline: &[Vec3], normal: Vec3, side: f32, wheels_left: &mut usize) -> bool {
    if *wheels_left < 2 || outline.len() < 3 {
        return false;
    }
    // The side's frame: along the track (front to back), up and out.
    let along = (Vec3::Z - normal * normal.z).normalize_or_zero();
    if along == Vec3::ZERO {
        return false;
    }
    let mut up = normal.cross(along).normalize_or(Vec3::Y);
    if up.y < 0.0 {
        up = -up;
    }
    let origin = outline[0];
    let flat: Vec<Vec2> = outline.iter().map(|&p| Vec2::new((p - origin).dot(along), (p - origin).dot(up))).collect();
    let (lo, hi) = flat.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    let (length, height) = (hi.x - lo.x, hi.y - lo.y);
    if height < 1.6 || length < height {
        return false;
    }
    // The outline's edges: a point on each and the direction into the side across it.
    let middle = flat.iter().copied().sum::<Vec2>() / flat.len() as f32;
    let edges: Vec<(Vec2, Vec2)> = (0..flat.len())
        .filter_map(|k| {
            let (a, b) = (flat[k], flat[(k + 1) % flat.len()]);
            let d = b - a;
            if d.length_squared() < 1e-8 {
                return None;
            }
            let mut m = Vec2::new(-d.y, d.x).normalize();
            if (middle - a).dot(m) < 0.0 {
                m = -m;
            }
            Some((a, m))
        })
        .collect();
    // Along the line at height `v`, where a disc of radius `r` can be centred and stay inside
    // the side: the first and last places, if there is room at all.
    let span = |v: f32, r: f32| -> Option<(f32, f32)> {
        let (mut first, mut last) = (f32::MIN, f32::MAX);
        for &(a, m) in &edges {
            // (p - a) . m >= r, for p = (s, v).
            let need = r - m.y * (v - a.y);
            if m.x.abs() < 1e-6 {
                if need > 1e-4 {
                    return None;
                }
            } else if m.x > 0.0 {
                first = first.max(a.x + need / m.x);
            } else {
                last = last.min(a.x + need / m.x);
            }
        }
        (last >= first).then_some((first, last))
    };
    // The band's outer radius, from the most the side's height allows down to three quarters of
    // that, and its height on the side (the middle unless another leaves room for more wheels):
    // the first with three wheels or more, else the first with two.
    const MARGIN: f32 = 0.06;
    let most = (height * 0.5 - MARGIN).min(height * 0.44);
    let wheels = |radius: f32, (first, last): (f32, f32)| ((last - first) / (radius * 2.25)).floor() as usize + 1;
    let (mut fit, mut fallback) = (None, None);
    for step in 0..=4 {
        let outer = most * (1.0 - 0.0625 * step as f32);
        let thickness = (outer * 0.17).max(0.18);
        let inner = outer - thickness;
        let radius = inner - 0.05;
        if radius < 0.4 {
            break;
        }
        let (v0, v1) = (lo.y + outer + MARGIN, hi.y - outer - MARGIN);
        if v1 < v0 {
            continue;
        }
        let centre = ((lo.y + hi.y) * 0.5).clamp(v0, v1);
        let mut best = span(centre, outer + MARGIN).map(|s| (centre, s));
        for i in 0..=8 {
            let v = v0 + (v1 - v0) * i as f32 / 8.0;
            if let Some(s) = span(v, outer + MARGIN)
                && best.is_none_or(|(_, b)| wheels(radius, s) > wheels(radius, b))
            {
                best = Some((v, s));
            }
        }
        let Some((v, s)) = best else { continue };
        let count = wheels(radius, s);
        if count >= 3 {
            fit = Some((outer, inner, radius, v, s));
            break;
        }
        if count >= 2 && fallback.is_none() {
            fallback = Some((outer, inner, radius, v, s));
        }
    }
    let Some((outer, inner, radius, centre_u, (first, last))) = fit.or(fallback) else { return false };
    let tire = (radius * 0.16).clamp(0.12, 0.6);
    let hub = tire + (radius * 0.1).clamp(0.06, 0.4);
    let count = wheels(radius, (first, last)).clamp(2, 12).min(*wheels_left);
    let spacing = (last - first) / (count - 1) as f32;
    // The belt: the faces themselves, a dark rubber (wound as the model has them).
    for face in members {
        let start = kit.start();
        for v in face.vertices {
            kit.vertices.push(plain(v, pos(v), face.normal, BELT));
        }
        for k in 1..face.vertices.len().saturating_sub(1) as u32 {
            kit.indices.extend_from_slice(&[start, start + k + 1, start + k]);
        }
    }
    let template = &members[0].vertices[0];
    for i in 0..count {
        let at = origin + along * (first + spacing * i as f32) + up * centre_u;
        cylinder(kit, template, Cylinder { centre: at, axis: normal, radius, length: tire, sides: TIRE_SIDES }, TIRE);
        let hub_radius = radius * 0.55;
        cylinder(kit, template, Cylinder { centre: at, axis: normal, radius: hub_radius, length: hub, sides: HUB_SIDES }, HUB);
        // The hub's face, across it (along the track and up), turning a radian for each radius
        // of track the wheel's rim rolls over.
        let face = at + normal * hub;
        let start = kit.vertices.len() - HUB_SIDES;
        for v in &mut kit.vertices[start..] {
            let d = (pos(v) - face) / hub_radius;
            v.uv = [unorm16(d.dot(along) * 0.5 + 0.5), unorm16(d.dot(up) * 0.5 + 0.5)];
            v.tread = [1.0 / radius, side];
            v.layer |= WHEEL;
        }
        kit.wheels += 1;
        *wheels_left -= 1;
    }
    // The track round them: over the wheels, under them and round both ends.
    let band = TrackLoop { origin, along, up, normal, ends: (first, last), centre_u, inner, outer, depth: tire + 0.03, side };
    band.build(kit, template);
    true
}

/// A texture coordinate 0..1 as the vertex has it.
fn unorm16(x: f32) -> u16 {
    (x.clamp(0.0, 1.0) * 65535.0).round() as u16
}

/// A track seen from the side: a band round the row of wheels (two half circles joined over
/// and under them), as wide as the wheels stand out of the face.
struct TrackLoop {
    /// The face's frame: a corner, its long axis, its upward axis and outwards.
    origin: Vec3,
    along: Vec3,
    up: Vec3,
    normal: Vec3,
    /// The first and last wheels' centres along the face, and their height on it.
    ends: (f32, f32),
    centre_u: f32,
    /// The band's inner and outer radius round the wheels' centres, and how far out it stands.
    inner: f32,
    outer: f32,
    depth: f32,
    /// How far to the side the track is in the model (see `track`).
    side: f32,
}

impl TrackLoop {
    fn build(&self, kit: &mut Kit, template: &ModelVertex) {
        const ARC: usize = 8;
        // Round the far end from below to above, then the near end from above to below.
        let ring: Vec<(Vec2, f32)> = (0..=ARC)
            .map(|i| (std::f32::consts::PI * (i as f32 / ARC as f32 - 0.5), self.ends.1))
            .chain((0..=ARC).map(|i| (std::f32::consts::PI * (i as f32 / ARC as f32 + 0.5), self.ends.0)))
            .map(|(angle, centre)| (Vec2::new(angle.cos(), angle.sin()), centre))
            .collect();
        let n = ring.len();
        let at = |k: usize, r: f32, out: f32| {
            let (dir, centre) = ring[k];
            self.origin + self.along * (centre + dir.x * r) + self.up * (self.centre_u + dir.y * r) + self.normal * out
        };
        let radial = |k: usize| (self.along * ring[k].0.x + self.up * ring[k].0.y).normalize_or(self.up);
        // How far round the band each point is (along its middle, from the front's foot: over
        // the front, back along the top, round the back and forward along the bottom). The
        // links run back along it as the unit drives, the bottom's staying on the ground.
        let middle = (self.inner + self.outer) * 0.5;
        let mut round = vec![0.0f32; n + 1];
        for k in 0..n {
            round[k + 1] = round[k] + at(k, middle, 0.0).distance(at((k + 1) % n, middle, 0.0));
        }
        let length = round[n].max(1e-3);
        // About a link a band's width and a half long, a whole number of them round it.
        let links = (length / ((self.outer - self.inner) * 3.2).max(0.6)).round().clamp(8.0, 255.0);
        let running = |v: &mut ModelVertex, along_band: f32| {
            v.uv = [unorm16(along_band / length), unorm16(links / 255.0)];
            v.tread = [1.0 / length, self.side];
        };
        for k in 0..n {
            let j = (k + 1) % n;
            let (uk, uj) = (round[k], round[k + 1]);
            // The band's outside, its inside (towards the wheels), and its flat side.
            for (r, sign) in [(self.outer, 1.0f32), (self.inner, -1.0)] {
                let first = kit.start();
                for (p, n, u) in [(at(k, r, 0.0), radial(k), uk), (at(j, r, 0.0), radial(j), uj), (at(j, r, self.depth), radial(j), uj), (at(k, r, self.depth), radial(k), uk)] {
                    let mut v = plain(template, p, n * sign, TRACK);
                    running(&mut v, u);
                    kit.vertices.push(v);
                }
                let out = (radial(k) + radial(j)) * sign;
                kit.tri(first, first + 1, first + 2, out);
                kit.tri(first, first + 2, first + 3, out);
            }
            let first = kit.start();
            for (p, u) in [(at(k, self.inner, self.depth), uk), (at(j, self.inner, self.depth), uj), (at(j, self.outer, self.depth), uj), (at(k, self.outer, self.depth), uk)] {
                let mut v = plain(template, p, self.normal, TRACK);
                running(&mut v, u);
                kit.vertices.push(v);
            }
            kit.tri(first, first + 1, first + 2, self.normal);
            kit.tri(first, first + 2, first + 3, self.normal);
        }
    }
}

/// The outer sides of the piece's tracks, each with its outline: a side's faces in one plane
/// that meet at an edge are taken together where they make one convex shape (ARMMART's sides are
/// two faces each). Only the sides facing out from the model's middle, left or right: the inner
/// sides face its hull, and a face painted with tracks that faces another way (a Kbot's, a
/// submarine's tail) is no track's side.
fn track_sides(faces: &[KitFace], outlines: &[Option<Outline>], offset: Vec3) -> Vec<(Vec<usize>, Vec<Vec3>)> {
    let middle = -offset;
    let sides: Vec<usize> = (0..faces.len())
        .filter(|&i| {
            let n = faces[i].normal;
            faces[i].kind == FaceKind::TrackSide && !faces[i].late && n.x.abs() >= 0.9 && outlines[i].as_ref().is_some_and(|o| n.x * (o.centre.x - middle.x) > 0.0)
        })
        .collect();
    // Faces of one side: in one plane, sharing two corners.
    let mut group: Vec<usize> = (0..sides.len()).collect();
    let root = |group: &Vec<usize>, mut k: usize| {
        while group[k] != k {
            k = group[k];
        }
        k
    };
    for a in 0..sides.len() {
        for b in a + 1..sides.len() {
            let (fa, fb) = (&faces[sides[a]], &faces[sides[b]]);
            let (Some(oa), Some(ob)) = (&outlines[sides[a]], &outlines[sides[b]]) else { continue };
            if fa.normal.dot(fb.normal) < 0.999 || (ob.centre - oa.centre).dot(fa.normal).abs() > 0.05 {
                continue;
            }
            let shared = oa.corners.iter().filter(|p| ob.corners.iter().any(|q| p.distance(*q) < 0.01)).count();
            if shared >= 2 {
                let (ra, rb) = (root(&group, a), root(&group, b));
                group[rb] = ra;
            }
        }
    }
    let mut out = Vec::new();
    for k in 0..sides.len() {
        if root(&group, k) != k {
            continue;
        }
        let members: Vec<usize> = (0..sides.len()).filter(|&j| root(&group, j) == k).map(|j| sides[j]).collect();
        if members.len() > 1
            && let Some(hull) = merged(faces[members[0]].normal, members.iter().filter_map(|&i| outlines[i].as_ref()))
        {
            out.push((members, hull));
            continue;
        }
        for i in members {
            if let Some(o) = &outlines[i] {
                out.push((vec![i], o.corners.clone()));
            }
        }
    }
    out
}

/// The outline of faces in one plane taken together, if they make one convex shape (their hull
/// no bigger than their areas added up).
fn merged<'a>(normal: Vec3, outlines: impl Iterator<Item = &'a Outline>) -> Option<Vec<Vec3>> {
    let outlines: Vec<&Outline> = outlines.collect();
    let origin = outlines.first()?.corners[0];
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    let mut points: Vec<Vec2> = outlines.iter().flat_map(|o| o.corners.iter()).map(|&p| Vec2::new((p - origin).dot(u), (p - origin).dot(v))).collect();
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance(*b) < 0.01);
    // Andrew's monotone chain: the lower hull left to right, then the upper right to left.
    let turn = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<Vec2> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        for k in 0..points.len() {
            let p = if pass == 0 { points[k] } else { points[points.len() - 1 - k] };
            while hull.len() >= start + 2 && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 1e-6 {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    if hull.len() < 3 {
        return None;
    }
    let area = (0..hull.len()).map(|k| hull[k].perp_dot(hull[(k + 1) % hull.len()])).sum::<f32>().abs() * 0.5;
    let sum: f32 = outlines.iter().map(|o| o.area).sum();
    ((area - sum).abs() <= sum * 0.02).then(|| hull.iter().map(|p| origin + u * p.x + v * p.y).collect())
}

/// A piece's surface with the kit fitted: every face as it was, the tracks' sides made tracks.
/// `offset`: the piece's place in the model at rest; `wheels`: how many the model may still have.
pub(super) fn build(faces: &[KitFace], offset: Vec3, wheels: &mut usize) -> Kit {
    let mut kit = Kit::default();
    let outlines: Vec<Option<Outline>> = faces.iter().map(|face| if face.kind == FaceKind::TrackSide { outline(face) } else { None }).collect();
    let mut done = vec![false; faces.len()];
    // (A side can be several faces.)
    for (members, hull) in track_sides(faces, &outlines, offset) {
        let normal = faces[members[0]].normal;
        let on: Vec<&KitFace> = members.iter().map(|&i| &faces[i]).collect();
        let side = offset.x + hull.iter().map(|p| p.x).sum::<f32>() / hull.len().max(1) as f32;
        if track(&mut kit, &on, &hull, normal, side, wheels) {
            for &i in &members {
                back(&mut kit, &faces[i], normal);
                done[i] = true;
            }
        }
    }
    for (face, _) in faces.iter().zip(&done).filter(|&(_, done)| !done) {
        kit.keep(face);
    }
    kit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(p: Vec3, n: Vec3, uv: [f32; 2]) -> ModelVertex {
        ModelVertex {
            pos: p.to_array(),
            normal: packed_normal(n, 0.5),
            uv: [(uv[0] * 65535.0) as u16, (uv[1] * 65535.0) as u16],
            layer: 3,
            color: [255; 4],
            piece: 2,
            edge_dist: [f16_bits(FAR_FROM_EDGES); 4],
            edge_weight: [0; 4],
            tread: [0.0; 2],
        }
    }

    fn face(vertices: &[ModelVertex], normal: Vec3, kind: FaceKind) -> KitFace<'_> {
        KitFace { vertices, normal, kind, late: false }
    }

    /// A track's side facing -x at x = -12.5 (the left of a unit facing +z), from its corners
    /// given as (z, y).
    fn side(corners: &[(f32, f32)]) -> Vec<ModelVertex> {
        corners.iter().map(|&(z, y)| vertex(Vec3::new(-12.5, y, z), -Vec3::X, [0.0, 0.0])).collect()
    }

    /// Every vertex of the relief within the side's outline (seen from the side), and none
    /// into the hull.
    fn within(kit: &Kit, outline: &[(f32, f32)]) -> Result<(), String> {
        let n = outline.len();
        let centre = outline.iter().fold(Vec2::ZERO, |s, &(z, y)| s + Vec2::new(z, y)) / n as f32;
        for v in &kit.vertices {
            if v.pos[0] > -12.5 + 1e-3 || v.pos[0] < -13.6 {
                return Err(format!("out of the side's relief: {:?}", v.pos));
            }
            let p = Vec2::new(v.pos[2], v.pos[1]);
            for k in 0..n {
                let (a, b) = (Vec2::from(outline[k]), Vec2::from(outline[(k + 1) % n]));
                let d = b - a;
                let mut m = Vec2::new(-d.y, d.x).normalize();
                if (centre - a).dot(m) < 0.0 {
                    m = -m;
                }
                if (p - a).dot(m) < -1e-3 {
                    return Err(format!("{:?} past the edge from {a} to {b}", v.pos));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_tracks_side_gets_a_row_of_wheels() {
        // A side 23.5 long and 4 high, facing -x, as Stumpy's left track.
        let outline = [(-11.0, 0.5), (-11.0, 4.5), (12.5, 4.5), (12.5, 0.5)];
        let quad = side(&outline);
        let offset = Vec3::ZERO;
        let kit = build(&[face(&quad, -Vec3::X, FaceKind::TrackSide)], offset, &mut WHEELS.clone());
        assert_eq!(kit.wheels, 7);
        // A relief: a little out of the side (under a unit here), never into the hull.
        within(&kit, &outline).unwrap();
        assert!(kit.vertices.iter().any(|v| v.pos[0] < -12.6));
    }

    /// As the unit drives the band's links run round it and the hubs turn, with the ground: the
    /// band's u runs once round it, a whole number of links to it, at a unit of the band a unit
    /// driven; a hub turns a radian for each radius of its wheel driven. The side's place sets
    /// how they run as the unit turns.
    #[test]
    fn a_tracks_band_and_wheels_run_with_the_ground() {
        let outline = [(-11.0, 0.5), (-11.0, 4.5), (12.5, 4.5), (12.5, 0.5)];
        let quad = side(&outline);
        let offset = Vec3::new(-2.0, 0.0, 0.0);
        let kit = build(&[face(&quad, -Vec3::X, FaceKind::TrackSide)], offset, &mut WHEELS.clone());
        let u = |v: &ModelVertex| v.uv[0] as f32 / 65535.0;
        let band: Vec<&ModelVertex> = kit.vertices.iter().filter(|v| v.layer & WHEEL == 0 && v.tread[0] != 0.0).collect();
        let hubs: Vec<&ModelVertex> = kit.vertices.iter().filter(|v| v.layer & WHEEL != 0).collect();
        assert!(!band.is_empty() && hubs.len() == HUB_SIDES * 7, "{} band corners, {} hub corners", band.len(), hubs.len());
        // The band: round it once, its length the inverse of its rate.
        let (lo, hi) = band.iter().map(|v| u(v)).fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        assert!(lo < 1e-4 && hi > 1.0 - 1e-4, "u from {lo} to {hi}");
        let length = 1.0 / band[0].tread[0];
        assert!((40.0..60.0).contains(&length), "a band {length} long round wheels 23.5 apart at most");
        let links = (band[0].uv[1] as f32 / 65535.0 * 255.0).round();
        assert!(band.iter().all(|v| v.tread == band[0].tread && v.uv[1] == band[0].uv[1]));
        assert!((8.0..=255.0).contains(&links) && (length / links - 0.95).abs() < 0.4, "{links} links of {}", length / links);
        // Its top run, going back as u rises, and its bottom run, going forward.
        let top = band.iter().filter(|v| v.pos[1] > 4.0).max_by(|a, b| a.pos[2].total_cmp(&b.pos[2])).unwrap();
        let top_back = band.iter().filter(|v| v.pos[1] > 4.0).min_by(|a, b| a.pos[2].total_cmp(&b.pos[2])).unwrap();
        assert!(u(top) < u(top_back), "u runs back along the top");
        // Hubs: a radian for each radius of the wheel (a little bigger than the hub).
        for v in &hubs {
            let hub_radius = (Vec2::new(u(v), v.uv[1] as f32 / 65535.0) - 0.5).length() * 2.0;
            assert!((hub_radius - 1.0).abs() < 0.02, "a hub's rim at {hub_radius} of its radius");
            assert!((0.8..2.5).contains(&(1.0 / v.tread[0])), "a wheel of radius {}", 1.0 / v.tread[0]);
        }
        // Both run as a track 14.5 to the side of the unit's middle (the piece's place and the
        // side's own).
        assert!(band.iter().chain(&hubs).all(|v| (v.tread[1] + 14.5).abs() < 0.01));
    }

    #[test]
    fn a_sloping_tracks_wheels_and_band_keep_inside_it() {
        // Sides whose ends slope in towards the ground, as most of TA's do (a Flash's, an
        // advanced Construction Vehicle's): the band and the end wheels stay inside them.
        for outline in [vec![(-10.2, 0.6), (8.2, 0.6), (11.2, 4.7), (-12.7, 4.7)], vec![(-11.25, 0.25), (6.25, 0.25), (13.75, 9.0), (-17.5, 9.0)]] {
            let quad = side(&outline);
            let kit = build(&[face(&quad, -Vec3::X, FaceKind::TrackSide)], Vec3::ZERO, &mut WHEELS.clone());
            assert!(kit.wheels >= 3, "{outline:?}: {} wheels", kit.wheels);
            within(&kit, &outline).unwrap_or_else(|e| panic!("{outline:?}: {e}"));
        }
        // A short wedge of a pod (a Construction Vehicle's, a Construction Truck's) has no room
        // for a track: it keeps TA's paint.
        for outline in [vec![(-16.25, 0.0), (-12.5, 0.0), (-8.75, 8.75), (-20.0, 8.75)], vec![(10.0, 0.05), (2.5, 0.05), (0.0, 8.8), (12.5, 8.8)]] {
            let quad = side(&outline);
            let kit = build(&[face(&quad, -Vec3::X, FaceKind::TrackSide)], Vec3::ZERO, &mut WHEELS.clone());
            assert_eq!((kit.wheels, kit.vertices.len()), (0, 4), "{outline:?}");
        }
    }

    #[test]
    fn a_side_of_two_faces_gets_one_row_of_wheels() {
        // ARMMART's sides: a lower and an upper face, together a long hexagon.
        let lower = [(-19.25, 0.5), (-3.5, 0.5), (1.0, 6.0), (-22.75, 6.0)];
        let upper = [(-3.5, 11.0), (-18.75, 11.0), (-22.75, 6.0), (1.0, 6.0)];
        let (a, b) = (side(&lower), side(&upper));
        let faces = [face(&a, -Vec3::X, FaceKind::TrackSide), face(&b, -Vec3::X, FaceKind::TrackSide)];
        let kit = build(&faces, Vec3::ZERO, &mut WHEELS.clone());
        assert!((3..=8).contains(&kit.wheels), "{} wheels", kit.wheels);
        let hexagon = [(-19.25, 0.5), (-3.5, 0.5), (1.0, 6.0), (-3.5, 11.0), (-18.75, 11.0), (-22.75, 6.0)];
        within(&kit, &hexagon).unwrap();
        // One band: the wheels in a single row at one height.
        let hubs: Vec<f32> = kit.vertices.iter().filter(|v| v.color[0] == HUB.0[0]).map(|v| v.pos[1]).collect();
        let (lo, hi) = hubs.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &y| (lo.min(y), hi.max(y)));
        assert!(hi - lo < 6.0, "two rows: hubs from {lo} to {hi}");
    }

    #[test]
    fn only_the_outer_sides_of_tracks_get_wheels() {
        let outline = [(-11.0, 0.5), (-11.0, 4.5), (12.5, 4.5), (12.5, 0.5)];
        // The left pod's inner side (at x = -7.5, facing the hull, +x) stays as TA painted it.
        let inner: Vec<ModelVertex> = outline.iter().map(|&(z, y)| vertex(Vec3::new(-7.5, y, z), Vec3::X, [0.0, 0.0])).collect();
        let kit = build(&[face(&inner, Vec3::X, FaceKind::TrackSide)], Vec3::ZERO, &mut WHEELS.clone());
        assert_eq!((kit.wheels, kit.vertices.len()), (0, 4));
        // So does a face painted with tracks facing forwards (a Kbot's, a submarine's tail).
        let front: Vec<ModelVertex> = [(-4.0, 1.0), (4.0, 1.0), (4.0, 6.0), (-4.0, 6.0)].iter().map(|&(x, y)| vertex(Vec3::new(x, y, 10.0), Vec3::Z, [0.0, 0.0])).collect();
        let kit = build(&[face(&front, Vec3::Z, FaceKind::TrackSide)], Vec3::ZERO, &mut WHEELS.clone());
        assert_eq!(kit.wheels, 0);
        // A track in a piece of its own (a pod at the side, the piece's origin at x = -12): which
        // side faces out is the model's, not the piece's.
        let pod: Vec<ModelVertex> = outline.iter().map(|&(z, y)| vertex(Vec3::new(2.0, y, z), Vec3::X, [0.0, 0.0])).collect();
        let offset = Vec3::new(-12.0, 0.0, 0.0);
        let kit = build(&[face(&pod, Vec3::X, FaceKind::TrackSide)], offset, &mut WHEELS.clone());
        assert_eq!(kit.wheels, 0, "the pod's inner side (x = -10 in the model, facing +x)");
    }
}
