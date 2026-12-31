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
use ta_sim::vision::{EXPLORED, LOS, RADAR, SONAR, VISION_CELL, Vision};

use crate::fog::{Cell, spread};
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

/// Whose sight a picture is of, and which: the viewer, the battle ([`Game::number`]), its vision
/// grid's size and its version. (Never where the grid lies in memory: a battle stepped ahead of its
/// time changes places with its copy at every tick, and each picture was then made anew, at once.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    viewer: u8,
    battle: u64,
    width: usize,
    height: usize,
    version: u64,
}

impl Key {
    fn of(battle: u64, viewer: u8, vision: &Vision) -> Key {
        Key { viewer, battle, width: vision.width, height: vision.height, version: vision.version }
    }

    /// The same viewer's sight in the same battle, at a version before `other`'s. (A replay wound back
    /// has an earlier one: what was seen later never stands in for it.)
    fn same_sight(&self, other: &Key) -> bool {
        Key { version: 0, ..*self } == Key { version: 0, ..*other } && self.version <= other.version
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
    let key = Key::of(game.number, viewer, vision);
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

/// The place of radar's reach and of sonar's among a cell's four (in sight, explored or in sight, these).
const RADAR_AT: usize = 2;
const SONAR_AT: usize = 3;

/// Where the texels along a side of the picture lie among the `cells` middles, `per` of them a cell,
/// those between the same two together: which texels, the two cells (the grid's edges held), and how
/// far each is from the first to the second.
fn between_middles(cells: usize, per: usize) -> Vec<(std::ops::Range<usize>, [usize; 2], Vec<f32>)> {
    let mut runs: Vec<(std::ops::Range<usize>, [usize; 2], Vec<f32>)> = Vec::with_capacity(cells + 1);
    for texel in 0..cells * per {
        let at = ((texel as f32 + 0.5) / per as f32 - 0.5).clamp(0.0, (cells - 1) as f32);
        let first = at.floor() as usize;
        let far = at - first as f32;
        match runs.last_mut() {
            Some((texels, [of, _], fars)) if *of == first => {
                texels.end = texel + 1;
                fars.push(far);
            }
            _ => runs.push((texel..texel + 1, [first, (first + 1).min(cells - 1)], vec![far])),
        }
    }
    runs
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
    // (Rounded by hand: a call to do it, four times a texel, took a third of the picture's time.)
    let k = |v: f32| (v * a * 255.0 + 0.5) as i32 as u8;
    Color32::from_rgba_premultiplied(k(c[0]), k(c[1]), k(c[2]), k(1.0))
}

/// The fog's colour and the SIGHT layer's over ground seen so.
fn shades([sight, explored, radar, sonar]: Cell) -> (Color32, Color32) {
    let (out, seen, r, s) = (1.0 - edge(sight), edge(explored), edge(radar), edge(sonar));
    let shade = premultiplied(mix(UNSEEN_SHADE, EXPLORED_SHADE, seen), out * (1.0 - SENSED * r.max(s)));
    (shade, if r >= s { premultiplied(RADAR_TINT, out * r) } else { premultiplied(SONAR_TINT, out * s) })
}

/// The picture of a vision grid's `cells` (`key`'s size).
fn build(cells: &[u8], key: Key) -> FogPicture {
    let (width, height) = (key.width.max(1), key.height.max(1));
    let mut grid: Vec<Cell> = (0..width * height)
        .map(|i| cells.get(i).copied().unwrap_or(0))
        .map(|cell| [LOS, LOS | EXPLORED, RADAR, SONAR].map(|flags| (cell & flags != 0) as u8 as f32))
        .collect();
    // (Twice: the edges are the round reach of eyes and sensors, three cells of slope made crisp
    // again, their lines smooth rather than the grid's steps.)
    if width >= 2 && height >= 2 {
        spread(&mut grid, width, height);
        spread(&mut grid, width, height);
    }
    let per = (MOST / width.max(height)).clamp(1, PER_CELL);
    let (tw, th) = (width * per, height * per);
    let (mut pixels, mut sensed) = (vec![Color32::TRANSPARENT; tw * th], vec![Color32::TRANSPARENT; tw * th]);
    let across = between_middles(width, per);
    // (Most of a map is far from every edge, seen alike: a shade for all the texels between four cells
    // that are, and for the next four of the same. Only along the edges is each texel worked out.)
    let mut last = ([f32::NAN; 4], (Color32::TRANSPARENT, Color32::TRANSPARENT));
    for (rows, [y0, y1], down) in between_middles(height, per) {
        for (columns, [x0, x1], along) in &across {
            let [a, b, c, d] = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(&x, y)| grid[y * width + x]);
            if a == b && a == c && a == d {
                if last.0 != a {
                    last = (a, shades(a));
                }
                for row in rows.clone() {
                    let texels = row * tw + columns.start..row * tw + columns.end;
                    pixels[texels.clone()].fill(last.1.0);
                    sensed[texels].fill(last.1.1);
                }
                continue;
            }
            for (row, fy) in rows.clone().zip(&down) {
                for (column, fx) in columns.clone().zip(along) {
                    let seen = std::array::from_fn(|k| {
                        let (top, bottom) = (a[k] + (b[k] - a[k]) * fx, c[k] + (d[k] - c[k]) * fx);
                        top + (bottom - top) * fy
                    });
                    (pixels[row * tw + column], sensed[row * tw + column]) = shades(seen);
                }
            }
        }
    }
    let cell = VISION_CELL as f32;
    let reach = |k: usize| contours(&grid.iter().map(|seen| seen[k]).collect::<Vec<_>>(), width, height, cell);
    FogPicture {
        key,
        image: Arc::new(ColorImage::new([tw, th], pixels)),
        sensed: Arc::new(ColorImage::new([tw, th], sensed)),
        extent: Vec2::new(width as f32 * cell, height as f32 * cell),
        radar: reach(RADAR_AT),
        sonar: reach(SONAR_AT),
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
    /// for a new battle's (its versions start again), another viewer's or a time before it.
    #[test]
    fn the_last_battles_fog_never_stands_in_for_a_new_ones() {
        let old = Key { viewer: 0, battle: 1, width: 64, height: 64, version: 5000 };
        assert!(old.same_sight(&Key { version: 5001, ..old }), "the same battle, a moment on");
        assert!(!old.same_sight(&Key { battle: 2, version: 5001, ..old }), "a new battle on a map as large");
        assert!(!old.same_sight(&Key { version: 3, ..old }), "a replay wound back");
        assert!(!old.same_sight(&Key { viewer: 1, version: 5001, ..old }), "another viewer");
    }

    /// The battle and the copy its next tick is stepped on change places at every tick
    /// (`game/next_tick.rs`): the picture of the one is the other's too, not made anew while a frame
    /// waits.
    #[test]
    fn a_battle_stepped_ahead_keeps_its_fog() {
        let mut vision = Vision::new(2048, 2048, 1);
        vision.set_all(0, EXPLORED);
        let (before, copy) = (Key::of(7, 0, &vision), vision.clone());
        assert_ne!(vision.player_cells(0).as_ptr(), copy.player_cells(0).as_ptr(), "in another place");
        assert_eq!(Key::of(7, 0, &copy), before, "the same sight there");
        vision.set_all(0, LOS);
        assert!(before.same_sight(&Key::of(7, 0, &vision)) && before != Key::of(7, 0, &vision), "a moment on, and still the same battle's");
    }

    /// The picture as it was made texel by texel, each channel looked up by itself.
    fn plainly(cells: &[u8], width: usize, height: usize) -> [Vec<Color32>; 2] {
        let channel = |flags: u8| {
            let mut values: Vec<f32> = cells.iter().map(|cell| (cell & flags != 0) as u8 as f32).collect();
            for _ in 0..if width < 2 || height < 2 { 0 } else { 2 } {
                for (across, down) in [(1, 0), (0, 1)] {
                    let at = |x: usize, y: usize| values[y * width + x];
                    values = (0..width * height).map(|i| (i % width, i / width)).map(|(x, y)| {
                        let (before, after) = (at(x.saturating_sub(across), y.saturating_sub(down)), at((x + across).min(width - 1), (y + down).min(height - 1)));
                        (before + 2.0 * at(x, y) + after) * 0.25
                    }).collect();
                }
            }
            values
        };
        let grids = [LOS, LOS | EXPLORED, RADAR, SONAR].map(channel);
        let sample = |values: &[f32], x: f32, y: f32| {
            let (x, y) = (x.clamp(0.0, (width - 1) as f32), y.clamp(0.0, (height - 1) as f32));
            let (x0, y0) = (x.floor() as usize, y.floor() as usize);
            let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
            let (fx, fy) = (x - x0 as f32, y - y0 as f32);
            let along = |y: usize| values[y * width + x0] + (values[y * width + x1] - values[y * width + x0]) * fx;
            along(y0) + (along(y1) - along(y0)) * fy
        };
        let per = (MOST / width.max(height)).clamp(1, PER_CELL);
        let middle = |texel: usize| (texel as f32 + 0.5) / per as f32 - 0.5;
        let texels = (0..height * per).flat_map(|y| (0..width * per).map(move |x| (x, y)));
        let (fog, sensed) = texels.map(|(x, y)| shades(std::array::from_fn(|k| sample(&grids[k], middle(x), middle(y))))).unzip();
        [fog, sensed]
    }

    /// A grid as a battle leaves it: discs of sight, of radar's and of sonar's reach on explored ground,
    /// some off its edges.
    fn battle_grid(width: usize, height: usize, discs: usize) -> Vec<u8> {
        let mut rng = ta_sim::rng::Rng::new(5);
        let mut cells = vec![0u8; width * height];
        for k in 0..discs {
            let (x, y) = (rng.range_i32(-4, width as i32 + 4), rng.range_i32(-4, height as i32 + 4));
            let (least, most, flags) = [(3, 10, LOS | EXPLORED), (4, 15, EXPLORED), (10, 29, RADAR), (8, 19, SONAR)][k % 4];
            let r = rng.range_i32(least, most);
            for (i, cell) in cells.iter_mut().enumerate() {
                let (dx, dy) = ((i % width) as i32 - x, (i / width) as i32 - y);
                if dx * dx + dy * dy <= r * r {
                    *cell |= flags;
                }
            }
        }
        cells
    }

    /// Made block by block, the picture is the same to the last bit as texel by texel, on maps of any
    /// size and shape.
    #[test]
    fn made_in_blocks_the_picture_is_the_same() {
        for (width, height, discs) in [(64, 64, 40), (90, 31, 30), (31, 70, 24), (300, 40, 60), (2, 2, 2), (1, 5, 2), (5, 1, 2), (1, 1, 1)] {
            let cells = battle_grid(width, height, discs);
            let made = build(&cells, key(width, height));
            let [fog, sensed] = plainly(&cells, width, height);
            assert!(made.image.pixels == fog, "{width} by {height}: the fog");
            assert!(made.sensed.pixels == sensed, "{width} by {height}: the SIGHT layer");
            assert!(discs < 24 || (fog.iter().any(|c| c.a() == 0) && sensed.iter().any(|c| c.a() > 0)), "{width} by {height}: something to see in it");
        }
        // (Each cell in sight by lot: here and there three cells are alike beside a fourth that is not, which a battle's edges
        // hardly come to.)
        let mut rng = ta_sim::rng::Rng::new(11);
        let noise: Vec<u8> = (0..200 * 200).map(|_| if rng.next_u32() & 1 == 0 { LOS } else { 0 }).collect();
        assert!(build(&noise, key(200, 200)).image.pixels == plainly(&noise, 200, 200)[0], "a grid of noise");
    }

    /// What the picture of a great map's sight takes to make: `cargo test --release -p ta_game --bin ta-reborn --
    /// minimap::fog::tests::how_long --ignored --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn how_long_a_picture_takes() {
        for (width, height, discs) in [(64, 64, 40), (128, 128, 200), (256, 256, 600), (512, 512, 2000)] {
            let cells = battle_grid(width, height, discs);
            let took = |f: &dyn Fn()| (0..9).map(|_| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f64() * 1000.0 }).fold(f64::MAX, f64::min);
            let (blocks, texels) = (took(&|| { std::hint::black_box(build(&cells, key(width, height))); }), took(&|| { std::hint::black_box(plainly(&cells, width, height)); }));
            println!("{width} x {height}: {blocks:.2} ms in blocks, {texels:.2} texel by texel");
        }
    }

    fn key(width: usize, height: usize) -> Key {
        Key { viewer: 0, battle: 0, width, height, version: 1 }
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
        let lines = build(&cells, key(w, h)).sonar;
        assert_eq!(lines.len(), 1);
        let run = &lines[0];
        assert_ne!(run.first(), run.last(), "open");
        assert!(run.iter().all(|q| (q.x / 32.0 - 5.0).abs() < 0.6), "down the coverage's edge: {run:?}");
    }
}
