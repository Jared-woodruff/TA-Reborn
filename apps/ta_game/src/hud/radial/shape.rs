//! The radial menu's shapes as meshes. A sector of the ring is tessellated as a grid of rows
//! (inner edge to outer) and columns (across its angle), so that every vertex can be given a light
//! of its own: that is what shades the plates (a dome lit from the top left), bevels their rims,
//! and lets a texture lie inside the shape rather than over its bounding box.
//!
//! A sector is cut as a machined plate is: its sides are parallel to the line between it and its
//! neighbour (so the gap is as wide at the rim as at the hub, not wider), and its corners are
//! square. Everything here is plain geometry, with no egui context to draw in (the drawing is
//! `paint.rs`), so it is tested for what it should be: whole, inside the ring, and where the
//! pointer's picking (`radial::pick`) says it is.

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Pos2, Rect, TextureId, Vec2, pos2, vec2};

/// Where the light comes from on the screen: the top left, as the icon atlas is lit
/// (`tools/hud/icons.py`).
pub const LIGHT: Vec2 = vec2(-0.6459, -0.7634);

/// The angle between the points of a curve drawn as a polyline (radians): fine enough that no
/// facet shows at the largest the ring is drawn.
pub const STEP: f32 = 0.1;

/// Where a point at `angle` (clockwise from straight up) and `radius` from `centre` lies.
pub fn polar(centre: Pos2, angle: f32, radius: f32) -> Pos2 {
    centre + vec2(angle.sin(), -angle.cos()) * radius
}

/// How squarely a surface whose outward normal is `normal` faces the light: 1 towards it, -1 away.
pub fn facing(normal: Vec2) -> f32 {
    normal.x * LIGHT.x + normal.y * LIGHT.y
}

/// The segments a curve of `span` radians is cut into.
pub fn segments(span: f32) -> usize {
    ((span.abs() / STEP).ceil() as usize).clamp(2, 96)
}

/// A sector of the ring: where it lies and how it is cut.
#[derive(Clone, Copy, Debug)]
pub struct Sector {
    pub centre: Pos2,
    /// The radii of its inner and outer edge.
    pub r0: f32,
    pub r1: f32,
    /// The lines the gaps to its neighbours are centred on (clockwise from up, `a0 < a1`).
    pub a0: f32,
    pub a1: f32,
    /// How wide the gap between neighbours is (points): the sides run parallel to its middle line.
    pub gap: f32,
}

/// One row of a sector's grid.
#[derive(Clone, Copy, Debug)]
struct Row {
    r: f32,
    lo: f32,
    hi: f32,
}

impl Sector {
    /// The sector's rows: its inner edge and its outer one, between them the straight sides.
    fn rows(&self) -> [Row; 2] {
        [self.r0, self.r1].map(|r| {
            // (The side is a straight line parallel to the gap's middle one: at radius r the
            // angle it makes with it is the arcsine of its distance over r.)
            let delta = (self.gap / 2.0 / r.max(1.0)).clamp(0.0, 1.0).asin();
            let (lo, hi) = (self.a0 + delta, self.a1 - delta);
            if lo < hi { Row { r, lo, hi } } else { Row { r, lo: (self.a0 + self.a1) / 2.0, hi: (self.a0 + self.a1) / 2.0 } }
        })
    }

    /// Whether the box `b` lies in the sector (of half the ring or less, or a plate on its own),
    /// `margin` points or more clear of its edges: the room for what is laid on it.
    pub fn holds(&self, b: Rect, margin: f32) -> bool {
        let c = self.centre;
        let corners = [b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom()];
        // (The box's nearest point to the middle is past the inner edge; the outer one bulges away from
        // it, so that there its corners count.)
        if (c.clamp(b.min, b.max) - c).length() < self.r0 + margin || corners.iter().any(|&p| (p - c).length() > self.r1 - margin) {
            return false;
        }
        // Its sides, straight and parallel to the lines the gaps are centred on. (One on its own, nearly
        // all the way round, has its gap opposite.)
        if self.a1 - self.a0 > 1.05 * std::f32::consts::PI {
            return true;
        }
        let clear = self.gap / 2.0 + margin;
        let past = |angle: f32, p: Pos2| angle.sin() * (p.y - c.y) + angle.cos() * (p.x - c.x);
        corners.iter().all(|&p| past(self.a0, p) >= clear && past(self.a1, p) <= -clear)
    }

    /// The sector as a grid of triangles.
    pub fn tessellate(&self) -> Tess {
        let rows = self.rows();
        let cols = segments(self.a1 - self.a0);
        let mut points = Vec::with_capacity(rows.len() * (cols + 1));
        let mut param = Vec::with_capacity(points.capacity());
        let depth = (self.r1 - self.r0).max(1e-3);
        for row in &rows {
            for k in 0..=cols {
                let u = k as f32 / cols as f32;
                points.push(polar(self.centre, row.lo + (row.hi - row.lo) * u, row.r));
                param.push([u, (row.r - self.r0) / depth]);
            }
        }
        let stride = (cols + 1) as u32;
        let mut indices = Vec::with_capacity((rows.len() - 1) * cols * 6);
        for j in 0..rows.len() as u32 - 1 {
            for k in 0..cols as u32 {
                let a = j * stride + k;
                indices.extend([a, a + 1, a + stride, a + 1, a + stride + 1, a + stride]);
            }
        }
        // The outline, clockwise on the screen: along the outer edge, down the right side, back
        // along the inner edge, up the left.
        let last = rows.len() as u32 - 1;
        let at = |j: u32, k: u32| j * stride + k;
        let mut outline: Vec<u32> = (0..=cols as u32).map(|k| at(last, k)).collect();
        outline.extend((0..last).rev().map(|j| at(j, cols as u32)));
        outline.extend((0..cols as u32).rev().map(|k| at(0, k)));
        outline.extend((1..last).map(|j| at(j, 0)));
        Tess { points, param, indices, outline }
    }
}

/// A shape as a grid: its points, where each lies across it (`u` from the first side to the last,
/// `v` from the inner edge to the outer, both 0 to 1), its triangles and the points of its
/// outline in order, clockwise on the screen.
#[derive(Clone, Debug)]
pub struct Tess {
    pub points: Vec<Pos2>,
    pub param: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub outline: Vec<u32>,
}

impl Tess {
    /// The points of the outline, in order.
    pub fn outline_points(&self) -> Vec<Pos2> {
        self.outline.iter().map(|&i| self.points[i as usize]).collect()
    }

    /// The outline's outward normals, one to each of its points (unit length).
    pub fn outline_normals(&self) -> Vec<Vec2> {
        let p = self.outline_points();
        let n = p.len();
        (0..n)
            .map(|i| {
                let t = p[(i + 1) % n] - p[(i + n - 1) % n];
                let normal = vec2(t.y, -t.x);
                if normal.length() > 1e-6 { normal.normalized() } else { Vec2::ZERO }
            })
            .collect()
    }

    /// The shape filled, each point's colour from `colour(position, u, v)`.
    pub fn fill(&self, colour: impl Fn(Pos2, f32, f32) -> Color32) -> Mesh {
        let vertices = self.points.iter().zip(&self.param).map(|(&p, &[u, v])| Vertex::untextured(p, colour(p, u, v))).collect();
        Mesh { indices: self.indices.clone(), vertices, texture_id: TextureId::default() }
    }

    /// The shape filled with `texture`, laid over the screen at `tile` points a repeat (so that
    /// neighbouring shapes match), tinted.
    pub fn textured(&self, texture: TextureId, tile: f32, tint: Color32) -> Mesh {
        let vertices = self.points.iter().map(|&p| Vertex { pos: p, uv: pos2(p.x / tile, p.y / tile), color: tint }).collect();
        Mesh { indices: self.indices.clone(), vertices, texture_id: texture }
    }

    /// A band along the outline, from `offsets.0` to `offsets.1` points out along the normal
    /// (negative: inside), the colours at its two edges from `colour(index along the outline,
    /// normal)`: a glow or a shadow round the shape.
    pub fn strip(&self, offsets: (f32, f32), colour: impl Fn(usize, Vec2) -> (Color32, Color32)) -> Mesh {
        let p = self.outline_points();
        let normals = self.outline_normals();
        let n = p.len();
        let mut mesh = Mesh::default();
        for i in 0..n {
            let (a, b) = colour(i, normals[i]);
            mesh.vertices.push(Vertex::untextured(p[i] + normals[i] * offsets.0, a));
            mesh.vertices.push(Vertex::untextured(p[i] + normals[i] * offsets.1, b));
        }
        for i in 0..n as u32 {
            let (a, b) = (2 * i, 2 * ((i + 1) % n as u32));
            mesh.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
        mesh
    }

    /// A bevel cut into the shape, from `offsets.0` to `offsets.1` points in from its outline, the
    /// colours at its two edges from `colour(normal)`: as wide at a corner as along a side, each
    /// side lit by the way it faces itself, up to the line where it meets the next.
    pub fn bevel(&self, offsets: (f32, f32), colour: impl Fn(Vec2) -> (Color32, Color32)) -> Mesh {
        let p = self.outline_points();
        let n = p.len();
        // (The way each stretch of the outline faces, from its point to the next.)
        let faces: Vec<Vec2> = (0..n)
            .map(|i| {
                let t = p[(i + 1) % n] - p[i];
                vec2(t.y, -t.x).normalized()
            })
            .collect();
        let mut mesh = Mesh::default();
        for i in 0..n {
            for k in [i, (i + 1) % n] {
                let (before, after) = (faces[(k + n - 1) % n], faces[k]);
                let along = before.dot(after);
                // (In from both stretches at once. The small turns of a curve share one light.)
                let inwards = -(before + after) / (1.0 + along).max(0.5);
                let (a, b) = colour(if along > 0.9 { (before + after).normalized() } else { faces[i] });
                mesh.vertices.push(Vertex::untextured(p[k] + inwards * offsets.0, a));
                mesh.vertices.push(Vertex::untextured(p[k] + inwards * offsets.1, b));
            }
            let at = 4 * i as u32;
            mesh.indices.extend([at, at + 1, at + 2, at + 1, at + 3, at + 2]);
        }
        mesh
    }

    /// Whether `p` is inside the outline.
    #[cfg(test)]
    pub fn contains(&self, p: Pos2) -> bool {
        let o = self.outline_points();
        let mut inside = false;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
        inside
    }

    /// The area the triangles cover.
    #[cfg(test)]
    pub fn area(&self) -> f32 {
        self.indices
            .chunks_exact(3)
            .map(|t| {
                let (a, b, c) = (self.points[t[0] as usize], self.points[t[1] as usize], self.points[t[2] as usize]);
                ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0
            })
            .sum()
    }
}

/// A ring (or an arc of one) between radii `r0` and `r1` from angle `a0` to `a1`, in `across`
/// bands, each point's colour from `colour(angle, w)` with `w` from -1 at the inner edge to 1 at the
/// outer: a steel tube bent into a circle, a gauge's track.
pub fn ring(centre: Pos2, (r0, r1): (f32, f32), (a0, a1): (f32, f32), across: usize, colour: impl Fn(f32, f32) -> Color32) -> Mesh {
    let cols = segments(a1 - a0);
    let across = across.max(1);
    let mut mesh = Mesh::default();
    for j in 0..=across {
        let w = -1.0 + 2.0 * j as f32 / across as f32;
        let r = r0 + (r1 - r0) * j as f32 / across as f32;
        for k in 0..=cols {
            let a = a0 + (a1 - a0) * k as f32 / cols as f32;
            mesh.vertices.push(Vertex::untextured(polar(centre, a, r), colour(a, w)));
        }
    }
    let stride = (cols + 1) as u32;
    for j in 0..across as u32 {
        for k in 0..cols as u32 {
            let a = j * stride + k;
            mesh.indices.extend([a, a + 1, a + stride, a + 1, a + stride + 1, a + stride]);
        }
    }
    mesh
}

/// A disc of concentric rings, each at its radius with its colour (the first at the middle): a pool
/// of shade, a lamp's glow.
pub fn disc(centre: Pos2, stops: &[(f32, Color32)]) -> Mesh {
    let cols = 72;
    let mut mesh = Mesh::default();
    for &(r, colour) in stops {
        for k in 0..cols {
            let a = std::f32::consts::TAU * k as f32 / cols as f32;
            mesh.vertices.push(Vertex::untextured(polar(centre, a, r), colour));
        }
    }
    let n = cols as u32;
    // (A disc of fewer than two rings has nothing between them.)
    for j in 0..(stops.len() as u32).saturating_sub(1) {
        for k in 0..n {
            let (a, b) = (j * n + k, j * n + (k + 1) % n);
            mesh.indices.extend([a, b, a + n, b, b + n, a + n]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sector(count: usize, i: usize, gap: f32) -> Sector {
        let step = std::f32::consts::TAU / count as f32;
        let a = i as f32 * step;
        Sector { centre: pos2(300.0, 300.0), r0: 52.0, r1: 132.0, a0: a - step / 2.0, a1: a + step / 2.0, gap }
    }

    /// Every vertex lies inside the ring between the radii, and the triangles are whole and
    /// reach no vertex that is not there.
    #[test]
    fn a_sector_is_a_whole_grid_inside_the_ring() {
        for count in [1usize, 2, 3, 5, 8, 9, 12] {
            for i in 0..count {
                let s = sector(count, i, 3.0);
                let t = s.tessellate();
                assert_eq!(t.points.len(), t.param.len());
                assert_eq!(t.indices.len() % 3, 0);
                assert!(t.indices.iter().all(|&k| (k as usize) < t.points.len()), "{count}/{i}: an index out of range");
                for p in &t.points {
                    assert!(p.x.is_finite() && p.y.is_finite());
                    let r = (*p - s.centre).length();
                    assert!(r >= s.r0 - 1e-2 && r <= s.r1 + 1e-2, "{count}/{i}: {r} outside the ring");
                }
                assert!(t.area() > 0.0);
            }
        }
    }

    /// The outline visits each point of the grid's rim once, in a closed loop, and nothing inside.
    #[test]
    fn the_outline_is_the_grids_rim() {
        let s = sector(8, 3, 3.0);
        let t = s.tessellate();
        let mut seen = t.outline.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), t.outline.len(), "no point twice");
        // (Along the outer and inner edge, and up each side.)
        let (rows, cols) = (s.rows().len(), segments(s.a1 - s.a0));
        assert_eq!(t.outline.len(), 2 * cols + 2 * (rows - 1));
        let normals = t.outline_normals();
        assert_eq!(normals.len(), t.outline.len());
        assert!(normals.iter().all(|n| (n.length() - 1.0).abs() < 1e-3), "unit normals");
    }

    /// The normals point out of the shape: a step along each lands outside it, a step against it inside.
    #[test]
    fn the_normals_point_outwards() {
        for count in [2usize, 5, 9] {
            let t = sector(count, 1, 3.0).tessellate();
            let (points, normals) = (t.outline_points(), t.outline_normals());
            for (p, n) in points.iter().zip(&normals) {
                assert!(!t.contains(*p + *n * 1.5), "{count}: out of the shape at {p:?}");
                assert!(t.contains(*p - *n * 1.5), "{count}: in the shape at {p:?}");
            }
        }
    }

    /// A box is held by the sector whose middle it is small enough for, wherever that stands on the ring,
    /// and what is held is inside its outline; one that reaches over an edge or a side is not.
    #[test]
    fn a_sector_holds_what_lies_inside_it() {
        for count in [2usize, 3, 5, 8, 9] {
            for i in 0..count {
                let s = sector(count, i, 3.0);
                let t = s.tessellate();
                let middle = polar(s.centre, i as f32 * std::f32::consts::TAU / count as f32, (s.r0 + s.r1) / 2.0);
                assert!(s.holds(Rect::from_center_size(middle, vec2(20.0, 12.0)), 2.0), "{count}/{i}");
                assert!(!s.holds(Rect::from_center_size(middle, vec2(20.0, 100.0)), 2.0), "{count}/{i}: over an edge");
                assert!(!s.holds(Rect::from_center_size(s.centre, vec2(20.0, 12.0)), 2.0), "{count}/{i}: in the hub");
                let next = polar(s.centre, (i as f32 + 0.5) * std::f32::consts::TAU / count as f32, (s.r0 + s.r1) / 2.0);
                assert!(!s.holds(Rect::from_center_size(next, vec2(20.0, 12.0)), 2.0), "{count}/{i}: over a side");
                for wide in 4..120 {
                    let b = Rect::from_center_size(middle, vec2(wide as f32, 14.0));
                    if s.holds(b, 0.5) {
                        for p in [b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom()] {
                            assert!(t.contains(p), "{count}/{i}: {p:?} of a box {wide} wide");
                        }
                    }
                }
            }
        }
    }

    /// The point where the pointer's picking puts a choice (the middle of its sector, half way
    /// between the edges) is on the plate that is drawn there, whatever the count.
    #[test]
    fn a_plate_covers_the_place_the_pointer_picks_it_at() {
        for count in 1..=9usize {
            for i in 0..count {
                let a = crate::radial::angle(i, count);
                let s = if count == 1 { Sector { a0: a - 3.0, a1: a + 3.0, ..sector(1, 0, 3.0) } } else { sector(count, i, 3.0) };
                let t = s.tessellate();
                let mid = polar(s.centre, a, (s.r0 + s.r1) / 2.0);
                assert!(t.contains(mid), "{i} of {count}");
                // ...and a point between neighbours is on neither.
                if count > 1 {
                    let between = polar(s.centre, a + std::f32::consts::PI / count as f32, (s.r0 + s.r1) / 2.0);
                    assert!(!t.contains(between), "{i} of {count}: the gap");
                }
            }
        }
    }

    /// The gap between two neighbours is as wide at the rim as at the hub: each side runs parallel
    /// to the line between them, half the gap from it.
    #[test]
    fn the_gap_between_neighbours_does_not_widen_outwards() {
        let s = sector(8, 0, 4.0);
        let divider = polar(s.centre, s.a1, 1.0) - s.centre;
        for row in s.rows() {
            let edge = polar(s.centre, row.hi, row.r) - s.centre;
            let distance = (edge.x * divider.y - edge.y * divider.x).abs();
            assert!((distance - 2.0).abs() < 0.01, "at {}: {distance} from the line between them", row.r);
        }
    }

    /// A plate's corners are square: its outline turns by about a right angle four times, and elsewhere
    /// by no more than a step of its curves.
    #[test]
    fn the_corners_are_square() {
        for count in [2usize, 3, 5, 8, 9, 12] {
            let p = sector(count, 1, 3.0).tessellate().outline_points();
            let n = p.len();
            let turns: Vec<f32> = (0..n)
                .map(|i| {
                    let (a, b) = (p[i] - p[(i + n - 1) % n], p[(i + 1) % n] - p[i]);
                    (a.x * b.y - a.y * b.x).atan2(a.dot(b)).abs()
                })
                .collect();
            let corners: Vec<f32> = turns.iter().copied().filter(|&t| t > STEP + 0.01).collect();
            assert_eq!(corners.len(), 4, "{count}: {corners:?}");
            assert!(corners.iter().all(|t| (t - std::f32::consts::FRAC_PI_2).abs() < 0.12), "{count}: {corners:?}");
        }
    }

    /// A bevel is as wide at a corner as along a side, and each side is lit the way it faces itself:
    /// the light turns at the corner, not somewhere along the side.
    #[test]
    fn a_bevel_turns_at_the_corner() {
        let t = sector(8, 1, 3.0).tessellate();
        let (p, n) = (t.outline_points(), t.outline.len());
        let asked = std::cell::RefCell::new(Vec::new());
        let bevel = t.bevel((0.0, 3.0), |normal| {
            asked.borrow_mut().push(normal);
            (Color32::WHITE, Color32::BLACK)
        });
        assert!(bevel.is_valid());
        // How far a point is from the nearest stretch of the outline.
        let within = |q: Pos2| {
            (0..n)
                .map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % n]);
                    let along = ((q - a).dot(b - a) / (b - a).length_sq()).clamp(0.0, 1.0);
                    (q - (a + (b - a) * along)).length()
                })
                .fold(f32::MAX, f32::min)
        };
        for v in bevel.vertices.iter().filter(|v| v.color == Color32::BLACK) {
            assert!(t.contains(v.pos), "{:?} is outside the plate", v.pos);
            assert!((within(v.pos) - 3.0).abs() < 0.05, "{:?}: {} in from the edge", v.pos, within(v.pos));
        }
        // (Four vertices a stretch, two at each end: its two straight sides ask for their own way of facing.)
        let asked = asked.into_inner();
        let sides: Vec<usize> = (0..n).filter(|&i| (p[(i + 1) % n] - p[i]).length() > 70.0).collect();
        assert_eq!(sides.len(), 2, "the two sides");
        for i in sides {
            let side = p[(i + 1) % n] - p[i];
            for normal in &asked[2 * i..2 * i + 2] {
                assert!(normal.dot(side).abs() < 1e-2 && (normal.length() - 1.0).abs() < 1e-3, "{normal:?} is not square to {side:?}");
            }
        }
    }

    /// A sector next to nothing deep, or too narrow for its gap, still comes out whole.
    #[test]
    fn a_thin_sector_does_not_fold() {
        let thin = Sector { centre: pos2(0.0, 0.0), r0: 50.0, r1: 53.0, a0: 0.0, a1: 0.5, gap: 3.0 };
        let narrow = Sector { centre: pos2(0.0, 0.0), r0: 50.0, r1: 130.0, a0: 0.0, a1: 0.03, gap: 3.0 };
        for s in [thin, narrow] {
            let t = s.tessellate();
            assert!(t.points.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
            assert!(t.indices.iter().all(|&k| (k as usize) < t.points.len()));
            assert!(t.bevel((0.0, 2.0), |_| (Color32::WHITE, Color32::BLACK)).vertices.iter().all(|v| v.pos.x.is_finite() && v.pos.y.is_finite()));
        }
    }

    /// A ring of bands and a disc of stops are whole meshes.
    #[test]
    fn rings_and_discs_are_whole() {
        let m = ring(pos2(0.0, 0.0), (40.0, 46.0), (0.0, std::f32::consts::TAU), 4, |a, w| Color32::from_gray(((a + w + 2.0) * 20.0) as u8));
        assert!(m.is_valid() && !m.indices.is_empty());
        let d = disc(pos2(0.0, 0.0), &[(0.0, Color32::BLACK), (50.0, Color32::from_black_alpha(100)), (90.0, Color32::TRANSPARENT)]);
        assert!(d.is_valid() && !d.indices.is_empty());
        // Nothing between fewer than two rings: an empty mesh, not a wrapped count.
        assert!(disc(pos2(0.0, 0.0), &[]).indices.is_empty());
        assert!(disc(pos2(0.0, 0.0), &[(10.0, Color32::WHITE)]).indices.is_empty());
    }

    /// Light from the top left: a surface facing up and left is lit, down and right shaded.
    #[test]
    fn the_light_comes_from_the_top_left() {
        assert!(facing(vec2(-0.7, -0.7)) > 0.95);
        assert!(facing(vec2(0.7, 0.7)) < -0.95);
        assert!(facing(vec2(0.7, -0.7)).abs() < 0.2);
        assert!((LIGHT.length() - 1.0).abs() < 1e-3);
    }

    /// A strip along the outline has two vertices to each of its points and closes on itself.
    #[test]
    fn a_strip_closes_round_the_outline() {
        let t = sector(6, 2, 3.0).tessellate();
        let m = t.strip((0.0, -2.0), |_, _| (Color32::WHITE, Color32::TRANSPARENT));
        assert_eq!(m.vertices.len(), 2 * t.outline.len());
        assert_eq!(m.indices.len(), 6 * t.outline.len());
        assert!(m.is_valid());
    }
}
