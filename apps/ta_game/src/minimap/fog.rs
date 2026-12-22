//! The fog of war over the map, drawn from the viewer's vision cells (32 world pixels each): a
//! picture of soft rounded edges, several texels a cell, darker where the ground is out of sight,
//! lighter where it was never seen (the land is known from the map, not what is on it), and a
//! little lighter again within radar or sonar range; and the edges of that range as lines.
//!
//! Made once each time the sight changes, on a worker (the picture before it stands in
//! meanwhile), and shared: the battle's minimap and the companion's are in different interfaces,
//! each with a texture of its own, of the same pixels.

use std::sync::{Arc, Mutex};

use egui::{Color32, ColorImage};
use glam::Vec2;
use ta_sim::vision::{EXPLORED, LOS, RADAR, SONAR, VISION_CELL};

use crate::game::Game;

/// Texels a vision cell, and on the picture's longer side, at most.
const PER_CELL: usize = 4;
const MOST: usize = 1024;

/// The shades over ground out of sight, unpremultiplied (red, green, blue, opacity): explored,
/// and never seen, a bluer grey that leaves the land to be made out.
const EXPLORED_SHADE: [f32; 4] = [0.0, 0.0, 0.0, 0.38];
const UNSEEN_SHADE: [f32; 4] = [0.06, 0.07, 0.09, 0.62];
/// How much lighter ground in radar or sonar range is.
const SENSED: f32 = 0.25;
/// The sight overlay's radar blue and sonar teal (`overlay::sight`, the sensors' rings), for the
/// SIGHT layer: a light wash, its edges outlined.
const RADAR_TINT: [f32; 4] = [88.0 / 255.0, 160.0 / 255.0, 1.0, 0.24];
const SONAR_TINT: [f32; 4] = [50.0 / 255.0, 214.0 / 255.0, 198.0 / 255.0, 0.24];

/// Whose sight a picture is of, and which: the viewer, the vision grid (its size, and the battle
/// it is of: its cells' place in memory) and its version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    viewer: u8,
    width: usize,
    height: usize,
    grid: usize,
    version: u64,
}

impl Key {
    /// The same viewer's sight in the same battle, at a version before `other`'s. (A new battle on a
    /// map of the same size may have its grid where the last one's was, but starts its versions
    /// again: the last battle's picture never stands in for it.)
    fn same_sight(&self, other: &Key) -> bool {
        (self.viewer, self.width, self.height, self.grid) == (other.viewer, other.width, other.height, other.grid) && self.version <= other.version
    }
}

/// The fog's picture.
pub(crate) struct FogPicture {
    key: Key,
    /// Its pixels, premultiplied: handed to each interface's texture as they are.
    pub image: Arc<ColorImage>,
    /// The SIGHT layer's: radar's reach blue and sonar's teal, out of sight.
    pub sensed: Arc<ColorImage>,
    /// The ground it covers (world pixels from the map's top left): whole vision cells, a little
    /// past the map's edges.
    pub extent: Vec2,
    /// The edges of radar's and of sonar's reach (world pixels), as lines.
    pub radar: Vec<Vec<Vec2>>,
    pub sonar: Vec<Vec<Vec2>>,
}

/// The pictures made: the latest, and whether one is being made.
struct Shared {
    ready: Option<Arc<FogPicture>>,
    making: bool,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { ready: None, making: false });

/// The fog's picture for `game`'s viewer now: the one made already for this sight; else the
/// latest of the same sight while a worker makes the new one; else (a new battle, another viewer:
/// nothing of the old may stand in) made at once. None where there is no fog: everything seen.
pub(crate) fn picture(game: &Game) -> Option<Arc<FogPicture>> {
    let viewer = game.viewer().filter(|_| game.sim.los_enabled)?;
    let vision = &game.sim.vision;
    let cells = vision.player_cells(game.sim.vision_slot(viewer));
    let key = Key { viewer, width: vision.width, height: vision.height, grid: cells.as_ptr() as usize, version: vision.version };
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    match shared.ready.as_ref() {
        Some(ready) if ready.key == key => return Some(ready.clone()),
        Some(ready) if ready.key.same_sight(&key) => {
            // (One at a time: a battle played fast changes its sight every frame.)
            if !shared.making {
                shared.making = true;
                let cells = cells.to_vec();
                rayon::spawn(move || {
                    let made = Arc::new(build(&cells, key));
                    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
                    shared.making = false;
                    if shared.ready.as_ref().is_none_or(|r| r.key.same_sight(&key) && r.key.version < key.version) {
                        shared.ready = Some(made);
                    }
                });
            }
        }
        _ => shared.ready = Some(Arc::new(build(cells, key))),
    }
    shared.ready.clone()
}

/// A grid of `width` by `height` values spread over the cells round each (1 2 1 either way; the
/// grid's edges repeat their cells): an edge becomes a slope.
fn spread(values: &mut [f32], width: usize, height: usize) {
    if width < 2 || height < 2 {
        return;
    }
    let mut rows = values.to_vec();
    for y in 0..height {
        for x in 0..width {
            let (l, c, r) = (values[y * width + x.saturating_sub(1)], values[y * width + x], values[y * width + (x + 1).min(width - 1)]);
            rows[y * width + x] = (l + 2.0 * c + r) * 0.25;
        }
    }
    for y in 0..height {
        for x in 0..width {
            let (u, c, d) = (rows[y.saturating_sub(1) * width + x], rows[y * width + x], rows[(y + 1).min(height - 1) * width + x]);
            values[y * width + x] = (u + 2.0 * c + d) * 0.25;
        }
    }
}

/// The value between cell middles at (`x`, `y`) cells, bilinearly (the grid's edges held).
fn sample(values: &[f32], width: usize, height: usize, x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, (width - 1) as f32), y.clamp(0.0, (height - 1) as f32));
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let top = values[y0 * width + x0] + (values[y0 * width + x1] - values[y0 * width + x0]) * fx;
    let bottom = values[y1 * width + x0] + (values[y1 * width + x1] - values[y1 * width + x0]) * fx;
    top + (bottom - top) * fy
}

/// The soft slope of a spread edge made crisper, its line kept where it was and as round.
fn edge(v: f32) -> f32 {
    let t = ((v - 0.3) / 0.4).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `a` to `b` by `t`, each channel.
fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// A colour (unpremultiplied, 0..1) at an opacity, premultiplied.
fn premultiplied(c: [f32; 4], alpha: f32) -> Color32 {
    let a = (c[3] * alpha).clamp(0.0, 1.0);
    let k = |v: f32| (v * a * 255.0).round() as u8;
    Color32::from_rgba_premultiplied(k(c[0]), k(c[1]), k(c[2]), (a * 255.0).round() as u8)
}

/// The picture of a vision grid's `cells` (`key`'s size).
fn build(cells: &[u8], key: Key) -> FogPicture {
    let (width, height) = (key.width.max(1), key.height.max(1));
    let channel = |flags: u8| -> Vec<f32> { (0..width * height).map(|i| (cells.get(i).copied().unwrap_or(0) & flags != 0) as u8 as f32).collect() };
    let (mut sight, mut explored, mut radar, mut sonar) = (channel(LOS), channel(LOS | EXPLORED), channel(RADAR), channel(SONAR));
    // (Twice: the edges are the round reach of eyes and sensors, three cells of slope made crisp
    // again, their lines smooth rather than the grid's steps.)
    for grid in [&mut sight, &mut explored, &mut radar, &mut sonar] {
        spread(grid, width, height);
        spread(grid, width, height);
    }
    let per = (MOST / width.max(height)).clamp(1, PER_CELL);
    let (tw, th) = (width * per, height * per);
    let mut pixels = Vec::with_capacity(tw * th);
    let mut sensed = Vec::with_capacity(tw * th);
    for ty in 0..th {
        let y = (ty as f32 + 0.5) / per as f32 - 0.5;
        for tx in 0..tw {
            let x = (tx as f32 + 0.5) / per as f32 - 0.5;
            let out = 1.0 - edge(sample(&sight, width, height, x, y));
            let seen = edge(sample(&explored, width, height, x, y));
            let (r, s) = (edge(sample(&radar, width, height, x, y)), edge(sample(&sonar, width, height, x, y)));
            let shade = mix(UNSEEN_SHADE, EXPLORED_SHADE, seen);
            pixels.push(premultiplied(shade, out * (1.0 - SENSED * r.max(s))));
            sensed.push(if r >= s { premultiplied(RADAR_TINT, out * r) } else { premultiplied(SONAR_TINT, out * s) });
        }
    }
    let cell = VISION_CELL as f32;
    FogPicture {
        key,
        image: Arc::new(ColorImage::new([tw, th], pixels)),
        sensed: Arc::new(ColorImage::new([tw, th], sensed)),
        extent: Vec2::new(width as f32 * cell, height as f32 * cell),
        radar: contours(&radar, width, height, cell),
        sonar: contours(&sonar, width, height, cell),
    }
}

/// The lines where a spread grid crosses a half (marching squares between the cells' middles,
/// joined up into runs), in world pixels (`cell` of them a cell).
fn contours(values: &[f32], width: usize, height: usize, cell: f32) -> Vec<Vec<Vec2>> {
    if width < 2 || height < 2 || !values.iter().any(|&v| v >= 0.5) {
        return Vec::new();
    }
    const ISO: f32 = 0.5;
    let at = |x: usize, y: usize| values[y * width + x];
    // An edge between two cell middles: (x, y) and the next across (0) or down (1).
    let key = |x: usize, y: usize, down: usize| ((y * width + x) * 2 + down) as u64;
    let point = |x: usize, y: usize, down: usize| {
        let (a, b) = (at(x, y), if down == 1 { at(x, y + 1) } else { at(x + 1, y) });
        let t = ((ISO - a) / (b - a)).clamp(0.0, 1.0);
        let (px, py) = if down == 1 { (x as f32, y as f32 + t) } else { (x as f32 + t, y as f32) };
        Vec2::new((px + 0.5) * cell, (py + 0.5) * cell)
    };
    let mut segments: Vec<(u64, u64)> = Vec::new();
    for y in 0..height - 1 {
        for x in 0..width - 1 {
            let corners = [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)];
            let case = corners.iter().enumerate().fold(0u8, |c, (k, &v)| c | (((v >= ISO) as u8) << k));
            // The square's sides: top, right, bottom, left.
            let (top, right, bottom, left) = (key(x, y, 0), key(x + 1, y, 1), key(x, y + 1, 0), key(x, y, 1));
            let middle = corners.iter().sum::<f32>() / 4.0 >= ISO;
            match case {
                1 | 14 => segments.push((left, top)),
                2 | 13 => segments.push((top, right)),
                3 | 12 => segments.push((left, right)),
                4 | 11 => segments.push((right, bottom)),
                6 | 9 => segments.push((top, bottom)),
                7 | 8 => segments.push((left, bottom)),
                5 if middle => segments.extend([(left, bottom), (top, right)]),
                5 => segments.extend([(left, top), (right, bottom)]),
                10 if middle => segments.extend([(left, top), (right, bottom)]),
                10 => segments.extend([(top, right), (left, bottom)]),
                _ => {}
            }
        }
    }
    // Joined into runs: from each end not yet used, along the segments that meet it.
    let mut ends: rustc_hash::FxHashMap<u64, Vec<usize>> = Default::default();
    for (i, &(a, b)) in segments.iter().enumerate() {
        ends.entry(a).or_default().push(i);
        ends.entry(b).or_default().push(i);
    }
    let place = |edge: u64| {
        let (index, down) = ((edge / 2) as usize, (edge % 2) as usize);
        point(index % width, index / width, down)
    };
    let mut used = vec![false; segments.len()];
    let mut runs = Vec::new();
    // (Open runs from their loose ends first, then the closed ones.)
    let mut starts: Vec<usize> = (0..segments.len()).filter(|&i| ends[&segments[i].0].len() == 1 || ends[&segments[i].1].len() == 1).collect();
    starts.extend(0..segments.len());
    for start in starts {
        if used[start] {
            continue;
        }
        let (a, b) = segments[start];
        let mut at_end = if ends[&a].len() == 1 { b } else { a };
        let mut run = vec![place(if at_end == a { b } else { a }), place(at_end)];
        used[start] = true;
        while let Some(&next) = ends[&at_end].iter().find(|&&i| !used[i]) {
            used[next] = true;
            let (a, b) = segments[next];
            at_end = if a == at_end { b } else { a };
            run.push(place(at_end));
        }
        runs.push(run);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A battle's fog picture stands in for a later one of the same sight while it is made, never
    /// for a new battle's whose grid is where the last one's was (its versions start again).
    #[test]
    fn the_last_battles_fog_never_stands_in_for_a_new_ones() {
        let old = Key { viewer: 0, width: 64, height: 64, grid: 1, version: 5000 };
        assert!(old.same_sight(&Key { version: 5001, ..old }), "the same battle, a moment on");
        assert!(!old.same_sight(&Key { version: 3, ..old }), "a new battle where the last one's grid was");
        assert!(!old.same_sight(&Key { viewer: 1, version: 5001, ..old }), "another viewer");
    }

    fn key(width: usize, height: usize) -> Key {
        Key { viewer: 0, width, height, grid: 0, version: 1 }
    }

    /// Opacity of a picture's texel.
    fn alpha(p: &FogPicture, x: usize, y: usize) -> u8 {
        p.image.pixels[y * p.image.size[0] + x].a()
    }

    /// In sight, clear; explored and out of sight, shaded; never seen, shaded more but lighter
    /// than it was (the minimap's 185 of 255), so that the land shows through.
    #[test]
    fn sight_is_clear_and_ground_never_seen_shows_through() {
        let (w, h) = (24, 8);
        let mut cells = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..8 {
                cells[y * w + x] = LOS | EXPLORED;
            }
            for x in 8..16 {
                cells[y * w + x] = EXPLORED;
            }
        }
        let p = build(&cells, key(w, h));
        assert_eq!(p.image.size, [w * PER_CELL, h * PER_CELL]);
        let row = h * PER_CELL / 2;
        let (sight, explored, unseen) = (alpha(&p, 2 * PER_CELL, row), alpha(&p, 12 * PER_CELL, row), alpha(&p, 20 * PER_CELL, row));
        assert_eq!(sight, 0, "in sight: clear");
        assert!(explored > 80 && explored < unseen, "explored {explored}, never seen {unseen}");
        assert!(unseen < 185, "never seen is lighter than it was: {unseen}");
        assert_eq!(p.extent, Vec2::new(w as f32 * 32.0, h as f32 * 32.0));
    }

    /// The edge of sight is a slope over several texels, not a step a cell wide.
    #[test]
    fn the_edge_of_sight_is_soft() {
        let (w, h) = (16, 4);
        let cells: Vec<u8> = (0..w * h).map(|i| if i % w < 8 { LOS } else { EXPLORED }).collect();
        let p = build(&cells, key(w, h));
        let row = 2 * PER_CELL;
        let line: Vec<u8> = (0..w * PER_CELL).map(|x| alpha(&p, x, row)).collect();
        let between = line.iter().filter(|&&a| a > 5 && a < line[line.len() - 1] - 5).count();
        assert!(between >= 3, "texels between clear and shaded: {line:?}");
        assert!(line.windows(2).all(|w| w[1] >= w[0]), "from clear to shaded, never back: {line:?}");
    }

    /// Radar's reach is outlined: a disc of coverage makes one closed run round it, within a cell
    /// of its rim; and ground in range is lighter.
    #[test]
    fn radar_reach_is_outlined() {
        let (w, h) = (32, 32);
        let centre = Vec2::new(16.0, 16.0);
        let cells: Vec<u8> = (0..w * h).map(|i| if Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5).distance(centre) < 8.0 { RADAR | EXPLORED } else { EXPLORED }).collect();
        let p = build(&cells, key(w, h));
        assert_eq!(p.radar.len(), 1, "one line round it");
        assert!(p.sonar.is_empty());
        let run = &p.radar[0];
        assert!(run.len() > 20 && run.first() == run.last(), "closed: {} points", run.len());
        for q in run {
            let r = q.distance(centre * 32.0) / 32.0;
            assert!((r - 8.0).abs() < 1.0, "on the rim: {r}");
        }
        let (inside, outside) = (alpha(&p, 16 * PER_CELL, 16 * PER_CELL), alpha(&p, 2, 2));
        assert!(inside < outside, "in range lighter: {inside} against {outside}");
    }

    /// Coverage running off the grid's edge leaves an open line there, not one along the edge.
    #[test]
    fn reach_off_the_edge_is_an_open_line() {
        let (w, h) = (12, 12);
        let cells: Vec<u8> = (0..w * h).map(|i| if i % w < 5 { SONAR } else { 0 }).collect();
        let lines = contours(&{
            let mut v: Vec<f32> = cells.iter().map(|&c| (c & SONAR != 0) as u8 as f32).collect();
            spread(&mut v, w, h);
            spread(&mut v, w, h);
            v
        }, w, h, 32.0);
        assert_eq!(lines.len(), 1);
        let run = &lines[0];
        assert_ne!(run.first(), run.last(), "open");
        assert!(run.iter().all(|q| (q.x / 32.0 - 5.0).abs() < 0.6), "down the coverage's edge: {run:?}");
    }
}
