//! Tracks: paths worn into the ground between the bases and the middle of the map, as convoys
//! would wear them. Each is found where it is easiest to go (cheapest by slope, water and forest)
//! on a grid of two cells, then eased into long bends that wander a little, as wheels leave them.
//! A later one runs along those there are as far as it can and forks from them where it must, so
//! no two lie side by side. Only painted (and kept clear of trees and rocks): the heights are the
//! land's. On a symmetric map the first half's are found and their twins turned round.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::field::Field;
use super::noise::{fbm, smoothstep, turned};
use super::terrain::Land;

/// How far (cells) from a track its distance is kept; beyond, the field holds [`FAR`].
const REACH: f32 = 8.0;
pub const FAR: f32 = 1e6;
/// How near (coarse cells) a way comes to a track to run along it; over how many it leaves one or joins it; and how
/// short a stretch beside one merely crosses it.
const BESIDE: usize = 2;
const FORK: usize = 6;
const CROSSING: usize = 8;

/// The tracks' distance field (cells to the nearest track's middle, [`FAR`] away from them),
/// their courses (cells; all the lines' points in one list, `joined[k]` whether point `k` runs
/// on to point `k + 1`), and for each cell near one the segment nearest it, so the painter can
/// measure the distance exactly ([`Tracks::exact`]).
pub struct Tracks {
    pub dist: Field,
    pub points: Vec<(f32, f32)>,
    pub joined: Vec<bool>,
    pub nearest: Vec<u32>,
    w: usize,
    h: usize,
}

impl Tracks {
    pub fn none(w: usize, h: usize) -> Tracks {
        Tracks { dist: Field::new(w, h, FAR), points: Vec::new(), joined: Vec::new(), nearest: vec![u32::MAX; w * h], w, h }
    }

    /// The distance (cells) from (x, z) (cells) to the nearest track, exactly, near one; beyond
    /// [`REACH`], [`FAR`].
    pub fn exact(&self, x: f32, z: f32) -> f32 {
        if self.points.is_empty() || x < 0.0 || z < 0.0 {
            return FAR;
        }
        let (cx, cz) = ((x as usize).min(self.w - 1), (z as usize).min(self.h - 1));
        let k = self.nearest[cz * self.w + cx];
        if k == u32::MAX {
            return FAR;
        }
        let k = k as usize;
        let mut best = FAR;
        for j in k.saturating_sub(3)..(k + 4).min(self.points.len()) {
            if !self.joined[j] {
                continue;
            }
            let ((ax, az), (bx, bz)) = (self.points[j], self.points[j + 1]);
            let (dx, dz) = (bx - ax, bz - az);
            let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
            best = best.min((x - ax - dx * t).hypot(z - az - dz * t));
        }
        best
    }
}

#[derive(Copy, Clone, PartialEq)]
struct Node {
    cost: f32,
    at: u32,
}

impl Eq for Node {}

impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then(o.at.cmp(&self.at))
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// Finds the tracks: each start to the middle and to its nearest neighbour.
pub fn tracks(land: &Land, forest: &Field, seed: u32) -> Tracks {
    let (w, h) = (land.w, land.h);
    let (gw, gh) = (w / 2, h / 2);
    let slope = land.height.ta_slope();
    let sym = land.sym;
    // The cost of crossing each coarse cell.
    let mut cost: Vec<f32> = (0..gw * gh)
        .map(|g| {
            let (gx, gz) = (g % gw, g / gw);
            let (x, z) = (gx * 2, gz * 2);
            let mut s = 0.0f32;
            let mut wet = false;
            let mut f = 0.0f32;
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (z + dz).min(h - 1) * w + (x + dx).min(w - 1);
                s = s.max(slope.data[i]);
                wet |= land.height.data[i] < land.sea;
                f = f.max(forest.data[i]);
            }
            if s > 13.0 {
                return f32::INFINITY;
            }
            // (In space, across the void only on a gantry.)
            if !land.void.is_empty() && [(0usize, 0usize), (1, 0), (0, 1), (1, 1)].iter().any(|&(dx, dz)| land.void[(z + dz).min(h - 1) * w + (x + dx).min(w - 1)]) {
                return f32::INFINITY;
            }
            // (Wading is cheap at a ford, dear anywhere else.)
            let ford = land.fords.iter().any(|f| (f.0 - x as f32).hypot(f.1 - z as f32) < 14.0);
            let wet_cost = if ford { 3.0 } else { 30.0 };
            let wander = sym.eval(x as f32, z as f32, |x, z| fbm(x / 70.0, z / 70.0, seed ^ 0x7A, 3) * 0.6 + fbm(x / 22.0, z / 22.0, seed ^ 0x7B, 2) * 0.4) * 0.5 + 0.5;
            1.0 + 2.0 * smoothstep(4.0, 12.0, s).powi(2) * 4.0 + if wet { wet_cost } else { 0.0 } + f * 1.5 + wander * 3.0
        })
        .collect();
    let to_grid = |p: (f32, f32)| ((p.0 as usize / 2).min(gw - 1), (p.1 as usize / 2).min(gh - 1));
    // The hub the bases' tracks meet at: the middle, when it is dry ground a track can cross (on
    // a symmetric map a track and its twin meet only there).
    let (mx, mz) = (gw / 2, gh / 2);
    let middle = mz * gw + mx;
    // (Not where the halves are two coasts apart: an island in the middle is no crossroads.)
    let hub = (!land.halves_apart && cost[middle] < 10.0 && land.height.data[(mz * 2) * w + mx * 2] > land.sea).then_some(middle);
    let mut lines: Vec<Vec<(f32, f32)>> = Vec::new();
    let starts: Vec<(f32, f32)> = land.starts.clone();
    let mut routes: Vec<((usize, usize), usize)> = Vec::new();
    let nearest = |s: (f32, f32), among: &[(f32, f32)]| among.iter().copied().filter(|p| (p.0 - s.0).hypot(p.1 - s.1) > 1.0).min_by(|a, b| (a.0 - s.0).hypot(a.1 - s.1).total_cmp(&(b.0 - s.0).hypot(b.1 - s.1)));
    for &s in &starts {
        if !sym.first(s.0, s.1) {
            continue;
        }
        let from = to_grid(s);
        if let Some(hub) = hub {
            routes.push((from, hub));
        }
        let mut to = |p: (f32, f32)| {
            let (tx, tz) = to_grid(p);
            routes.push((from, tz * gw + tx));
        };
        // On to the nearest other start: on a symmetric map one in this half (a track across to
        // the other half would come twice, itself and its twin, side by side through the open
        // middle, where the hub joins the halves), and with no hub the nearest across the line
        // too (it and its twin cross the water at fords of their own); and down to the nearest
        // ford.
        let mine: Vec<(f32, f32)> = starts.iter().copied().filter(|p| sym.first(p.0, p.1)).collect();
        let theirs: Vec<(f32, f32)> = starts.iter().copied().filter(|p| !sym.first(p.0, p.1)).collect();
        if let Some(p) = nearest(s, if sym.on { &mine } else { &starts }) {
            to(p);
        }
        if land.halves_apart {
            // (Two coasts: on along the coast to the next base but one too, so the coast's bases
            // are joined in a line; never across the ocean.)
            let mut by: Vec<(f32, f32)> = mine.iter().copied().filter(|p| (p.0 - s.0).hypot(p.1 - s.1) > 1.0).collect();
            by.sort_by(|a, b| (a.0 - s.0).hypot(a.1 - s.1).total_cmp(&(b.0 - s.0).hypot(b.1 - s.1)));
            if let Some(&p) = by.get(1) {
                to(p);
            }
        } else if sym.on && hub.is_none()
            && let Some(p) = nearest(s, &theirs)
        {
            to(p);
        }
        if let Some(p) = nearest(s, &land.fords) {
            to(p);
        }
    }
    // (The ground as it is before any track is worn into it; and where one runs already, and a little about it.)
    let ground = cost.clone();
    let mut worn = vec![false; gw * gh];
    let turned_round = |c: usize| (gh - 1 - c / gw) * gw + (gw - 1 - c % gw);
    let middle_of = |c: usize| ((c % gw) as f32 * 2.0 + 1.0, (c / gw) as f32 * 2.0 + 1.0);
    // (Straight on over a gantry, and on to it and off it.)
    let straight = |x: f32, z: f32| !land.gantry.is_empty() && (0..9).any(|k| land.gantry[((z as usize + k / 3 * 5).saturating_sub(5)).min(h - 1) * w + ((x as usize + k % 3 * 5).saturating_sub(5)).min(w - 1)]);
    for (from, to) in routes {
        let Some(path) = cheapest(&cost, gw, gh, from.1 * gw + from.0, to) else { continue };
        // (A track to the hub and its twin meet in the very middle, one running on into the other.)
        let to_the_middle = sym.on && Some(to) == hub;
        for (a, b) in own_stretches(&path, gw, gh, &worn, (sym.on && !to_the_middle).then_some(&turned_round)) {
            // From the track it leaves, a little back along it, and on along the one it comes to.
            let back = a.saturating_sub(FORK);
            let on = (b + FORK).min(path.len() - 1);
            let mut way: Vec<(f32, f32)> = path[back..=on].iter().map(|&c| middle_of(c)).collect();
            let last = way.len() - 1;
            if a > 0 {
                way[0] = closest(&lines, way[0]);
            }
            if b + 1 < path.len() {
                way[last] = closest(&lines, way[last]);
            } else if to_the_middle {
                way[last] = (w as f32 / 2.0, h as f32 / 2.0);
            }
            let line = smooth(&eased(way, &|x, z| lie(&ground, gw, gh, x, z), &straight, seed ^ 0x7C));
            let mut wear = |line: &[(f32, f32)]| {
                for &(x, z) in line {
                    let c = (z.max(0.0) as usize / 2).min(gh - 1) * gw + (x.max(0.0) as usize / 2).min(gw - 1);
                    // Later tracks join the earlier ones where they can (on them, far cheaper than the ground beside,
                    // rather than alongside).
                    if ground[c].is_finite() {
                        cost[c] = (ground[c] * 0.2).max(0.3);
                    }
                    about(c, gw, gh, |g| worn[g] = true);
                }
            };
            wear(&line);
            if sym.on {
                let twin: Vec<(f32, f32)> = line.iter().map(|&(x, z)| (w as f32 - x, h as f32 - z)).collect();
                wear(&twin);
                lines.push(twin);
            }
            lines.push(line);
        }
    }
    let mut points = Vec::new();
    let mut joined = Vec::new();
    for line in &lines {
        for (k, &p) in line.iter().enumerate() {
            points.push(p);
            joined.push(k + 1 < line.len());
        }
    }
    let mut dist = Field::new(w, h, FAR);
    let mut nearest = vec![u32::MAX; w * h];
    for j in 0..points.len() {
        if !joined[j] {
            continue;
        }
        {
            let ((ax, az), (bx, bz)) = (points[j], points[j + 1]);
            let (x0, x1) = ((ax.min(bx) - REACH).floor().max(0.0) as usize, ((ax.max(bx) + REACH).ceil().max(0.0) as usize).min(w - 1));
            let (z0, z1) = ((az.min(bz) - REACH).floor().max(0.0) as usize, ((az.max(bz) + REACH).ceil().max(0.0) as usize).min(h - 1));
            let (dx, dz) = (bx - ax, bz - az);
            let len2 = (dx * dx + dz * dz).max(1e-6);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let (px, pz) = (x as f32 + 0.5, z as f32 + 0.5);
                    let t = (((px - ax) * dx + (pz - az) * dz) / len2).clamp(0.0, 1.0);
                    let d = (px - ax - dx * t).hypot(pz - az - dz * t);
                    if d < REACH && d < dist.data[z * w + x] {
                        dist.data[z * w + x] = d;
                        nearest[z * w + x] = j as u32;
                    }
                }
            }
        }
    }
    Tracks { dist, points, joined, nearest, w, h }
}

/// Every coarse cell within [`BESIDE`] of `c`.
fn about(c: usize, gw: usize, gh: usize, mut f: impl FnMut(usize)) {
    let (x, z) = (c % gw, c / gw);
    for z in z.saturating_sub(BESIDE)..=(z + BESIDE).min(gh - 1) {
        for x in x.saturating_sub(BESIDE)..=(x + BESIDE).min(gw - 1) {
            f(z * gw + x);
        }
    }
}

/// The stretches (first and last) of a way through coarse cells that run on ground of their own: not along a track there
/// is (`worn`), nor along the twin of a stretch further back (on a symmetric map, whose `twin` gives a cell's). What
/// merely crosses a track runs on, and a bend beside one is none.
fn own_stretches(path: &[usize], gw: usize, gh: usize, worn: &[bool], twin: Option<&dyn Fn(usize) -> usize>) -> Vec<(usize, usize)> {
    let n = path.len();
    let mut shared: Vec<bool> = path.iter().map(|&c| worn[c]).collect();
    if let Some(twin) = twin {
        let mut first = vec![usize::MAX; gw * gh];
        for (k, &c) in path.iter().enumerate() {
            about(twin(c), gw, gh, |g| first[g] = first[g].min(k));
        }
        for (k, &c) in path.iter().enumerate() {
            shared[k] |= first[c] < k.saturating_sub(CROSSING);
        }
    }
    let runs = |shared: &[bool]| {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for k in 0..n {
            match runs.last_mut() {
                Some(r) if shared[r.0] == shared[k] => r.1 = k,
                _ => runs.push((k, k)),
            }
        }
        runs
    };
    for (a, b) in runs(&shared) {
        if shared[a] && a > 0 && b + 1 < n && b - a < CROSSING {
            shared[a..=b].fill(false);
        }
    }
    runs(&shared).into_iter().filter(|&(a, b)| !shared[a] && (a == 0 || b + 1 == n || b - a >= CROSSING)).collect()
}

/// The point of the tracks there are nearest `p` (itself where there is none).
fn closest(lines: &[Vec<(f32, f32)>], p: (f32, f32)) -> (f32, f32) {
    let far = |q: &(f32, f32)| (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1);
    lines.iter().flatten().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(p)
}

/// How the ground is to go by at (x, z) (cells): what the coarse cells round it cost on the whole; endless where it
/// cannot be crossed.
fn lie(ground: &[f32], gw: usize, gh: usize, x: f32, z: f32) -> f32 {
    let (x, z) = ((x / 2.0).floor() as i64, (z / 2.0).floor() as i64);
    let at = |x: i64, z: i64| if x < 0 || z < 0 || x >= gw as i64 || z >= gh as i64 { f32::INFINITY } else { ground[z as usize * gw + x as usize] };
    if !at(x, z).is_finite() {
        return f32::INFINITY;
    }
    (0..9).map(|k| at(x - 1 + k % 3, z - 1 + k / 3).min(30.0)).sum::<f32>() / 9.0
}

/// A way found through coarse cells as wheels would wear it (`way` in cells; its ends stay): eased into long bends, which
/// wander a little but where they are to run `straight`, as far as the ground (`lie`) is not much worse there than
/// where it was found.
fn eased(mut way: Vec<(f32, f32)>, lie: &dyn Fn(f32, f32) -> f32, straight: &dyn Fn(f32, f32) -> bool, seed: u32) -> Vec<(f32, f32)> {
    let n = way.len();
    let most: Vec<f32> = way.iter().map(|&(x, z)| lie(x, z) * 1.2 + 0.6).collect();
    let ease = |way: &mut Vec<(f32, f32)>, times: usize| {
        for _ in 0..times {
            let was = way.clone();
            for k in 1..n.max(2) - 1 {
                let (a, m, b) = (was[k - 1], was[k], was[k + 1]);
                let to = ((a.0 + m.0 * 2.0 + b.0) / 4.0, (a.1 + m.1 * 2.0 + b.1) / 4.0);
                if lie(to.0, to.1) <= most[k] {
                    way[k] = to;
                }
            }
        }
    };
    ease(&mut way, 60);
    let was = way.clone();
    for k in 1..n.max(2) - 1 {
        let (x, z) = was[k];
        if straight(x, z) {
            continue;
        }
        let (a, b) = (was[k.saturating_sub(2)], was[(k + 2).min(n - 1)]);
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let far = (7.0 * turned(x / 100.0, z / 100.0, None, seed) + 3.0 * turned(x / 36.0, z / 36.0, None, seed ^ 0x51)) * (k.min(n - 1 - k) as f32 / 12.0).min(1.0) / dx.hypot(dz).max(1e-3);
        for part in [1.0, 0.5] {
            let to = (x - dz * far * part, z + dx * far * part);
            if lie(to.0, to.1) <= most[k] {
                way[k] = to;
                break;
            }
        }
    }
    ease(&mut way, 8);
    way
}

/// The cheapest way from coarse cell `from` to `to` (Dijkstra over 16 neighbours, those beside, aslant and a knight's move
/// off, so that a way across open ground runs nearly straight for where it goes), as cells.
fn cheapest(cost: &[f32], gw: usize, gh: usize, from: usize, to: usize) -> Option<Vec<usize>> {
    let mut best = vec![f32::INFINITY; gw * gh];
    let mut prev = vec![u32::MAX; gw * gh];
    let mut heap = BinaryHeap::new();
    best[from] = 0.0;
    heap.push(Node { cost: 0.0, at: from as u32 });
    while let Some(Node { cost: c, at }) = heap.pop() {
        let at = at as usize;
        if at == to {
            break;
        }
        if c > best[at] {
            continue;
        }
        let (x, z) = ((at % gw) as i64, (at / gw) as i64);
        for dz in -2i64..=2 {
            for dx in -2i64..=2 {
                let (nx, nz) = (x + dx, z + dz);
                let knight = dx.abs() + dz.abs() == 3;
                if !(knight || dx.abs().max(dz.abs()) == 1) || nx < 0 || nz < 0 || nx >= gw as i64 || nz >= gh as i64 {
                    continue;
                }
                let n = nz as usize * gw + nx as usize;
                let nc = c + if knight {
                    // (Over the two cells between.)
                    let (hx, hz) = (dx / 2, dz / 2);
                    let between = cost[((z + hz) * gw as i64 + x + hx) as usize] + cost[((nz - hz) * gw as i64 + nx - hx) as usize];
                    5.0f32.sqrt() * (cost[at] + cost[n] + between) * 0.25
                } else {
                    ((dx * dx + dz * dz) as f32).sqrt() * (cost[at] + cost[n]) * 0.5
                };
                if nc < best[n] {
                    best[n] = nc;
                    prev[n] = at as u32;
                    heap.push(Node { cost: nc, at: n as u32 });
                }
            }
        }
    }
    if !best[to].is_finite() {
        return None;
    }
    let mut path = vec![to];
    let mut at = to;
    while at != from {
        at = prev[at] as usize;
        path.push(at);
    }
    path.reverse();
    Some(path)
}

/// A way smoothed into a curve (every other point, Chaikin's corner cutting), points about half a cell apart.
fn smooth(way: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut p: Vec<(f32, f32)> = way.iter().copied().step_by(2).collect();
    if let Some(&last) = way.last()
        && p.last() != Some(&last)
    {
        p.push(last);
    }
    for _ in 0..4 {
        if p.len() < 3 {
            break;
        }
        let mut q = vec![p[0]];
        for s in p.windows(2) {
            let (a, b) = (s[0], s[1]);
            q.push((a.0 * 0.75 + b.0 * 0.25, a.1 * 0.75 + b.1 * 0.25));
            q.push((a.0 * 0.25 + b.0 * 0.75, a.1 * 0.25 + b.1 * 0.75));
        }
        q.push(*p.last().unwrap());
        p = q;
    }
    // Resampled half a cell apart.
    let mut out = vec![p[0]];
    for s in p.windows(2) {
        let (a, b) = (s[0], s[1]);
        let l = (b.0 - a.0).hypot(b.1 - a.1);
        let n = (l / 0.5).ceil().max(1.0) as usize;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::terrain::Sym;

    /// The lines of a map's tracks, apart.
    fn lines(t: &Tracks) -> Vec<Vec<(f32, f32)>> {
        let mut lines = vec![Vec::new()];
        for (k, &p) in t.points.iter().enumerate() {
            lines.last_mut().unwrap().push(p);
            if !t.joined[k] {
                lines.push(Vec::new());
            }
        }
        lines.pop();
        lines
    }

    fn open_land(w: usize, h: usize, starts: &[(f32, f32)]) -> (Land, Field) {
        let mut land = Land::level(w, h);
        land.starts = starts.to_vec();
        (land, Field::new(w, h, 0.0))
    }

    #[test]
    fn a_track_bends_and_two_never_run_side_by_side() {
        let (land, forest) = open_land(400, 360, &[(40.0, 40.0), (350.0, 60.0), (60.0, 310.0), (340.0, 300.0)]);
        let lines = lines(&tracks(&land, &forest, 5));
        assert!(lines.len() >= 4, "{} lines", lines.len());
        for (i, a) in lines.iter().enumerate() {
            // (No kink: over some three cells it turns by less than a third of a right angle.)
            for p in a.windows(13).step_by(3) {
                let ((ax, az), (bx, bz)) = ((p[6].0 - p[0].0, p[6].1 - p[0].1), (p[12].0 - p[6].0, p[12].1 - p[6].1));
                let turn = (ax * bz - az * bx).atan2(ax * bx + az * bz).to_degrees().abs();
                assert!(turn < 30.0, "line {i} turns by {turn} at {:?}", p[6]);
            }
            // Beside another, two or three cells off, for no longer than a fork is.
            for (j, b) in lines.iter().enumerate().filter(|&(j, _)| j != i) {
                let mut beside = 0;
                for p in a {
                    let far = b.iter().map(|q| (q.0 - p.0).hypot(q.1 - p.1)).fold(f32::MAX, f32::min);
                    beside = if (1.5..4.0).contains(&far) { beside + 1 } else { 0 };
                    assert!(beside < 40, "lines {i} and {j} run side by side at {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_symmetric_map_s_tracks_run_on_into_their_twins() {
        let (mut land, forest) = open_land(300, 260, &[(30.0, 40.0), (40.0, 200.0), (269.0, 219.0), (259.0, 59.0)]);
        land.sym = Sym::halves(300, 260, std::f32::consts::PI);
        let lines = lines(&tracks(&land, &forest, 9));
        assert_eq!(lines.len() % 2, 0);
        for pair in lines.chunks(2) {
            for (p, q) in pair[0].iter().zip(&pair[1]) {
                assert!((p.0 + q.0 - 300.0).abs() < 1e-3 && (p.1 + q.1 - 260.0).abs() < 1e-3);
            }
        }
        // (The first runs to the middle.)
        assert_eq!(lines[1].last(), Some(&(150.0, 130.0)));
        assert_eq!(lines[0].last(), Some(&(150.0, 130.0)));
    }

    #[test]
    fn a_track_keeps_off_what_it_cannot_cross() {
        let (mut land, forest) = open_land(200, 200, &[(20.0, 100.0), (180.0, 100.0)]);
        // A wall right across, but for a gap of ten cells far from the straight way.
        for z in (0..200).filter(|z| !(30..40).contains(z)) {
            for x in 98..102 {
                land.height.set(x, z, 200.0);
            }
        }
        let t = tracks(&land, &forest, 3);
        assert!(!t.points.is_empty());
        for &(x, z) in &t.points {
            assert!(!(97.0..102.0).contains(&x) || (30.0..40.0).contains(&z), "({x}, {z}) is in the wall");
        }
    }
}
