//! The rock of a map's hills. TA's ground has one height every sixteen units, so its cliffs are smooth slopes with rock
//! painted on them: crags of our own (original models, `tools/features/crags.py`) are set into those slopes as a battle
//! loads, one over another where a cliff is high, each facing the way its slope falls (drawn by `ta_render::crags`).
//! They are the land's, not the battle's: the simulation knows nothing of them, and they stand only where its units do not
//! go (but for spiders and the like), on cells steeper than a tank climbs.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use glam::{Vec2, Vec3};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use ta_render::crags::{Crag, CragModel, FRONT};
use ta_render::terrain::{HeightField, drawn_field};
use ta_render::{GroundPad, Renderer};
use ta_sim::Sim;
use ta_sim::world::World;

/// World units between two vertices of the ground.
const CELL: f32 = 16.0;

/// The steepest a cell may be (the heights of its corners apart) for it to be open ground: what tanks climb. Rock stands on
/// steeper ones.
const OPEN: u8 = 15;

/// A hill goes on for as long as it rises this much for a unit across.
const GENTLE: f32 = 0.5;

/// How deep the kit's models are from their fronts back (crags.py), and how far under the ground their foot is.
const DEEP: f32 = 30.0;
const SUNK: f32 = 8.0;

/// From how steep on a hillside has walls of rock; gentler ones have ledges here and there. And from how steep on it is a
/// cliff, all of it rock, one wall beside another.
const STEEP: f32 = 0.85;
const CLIFF: f32 = 1.5;

/// How much of the ground is drawn as bare stone where a hillside's rock stands out of it, and where it ends.
const STONE: f32 = 0.55;
const STONY: f32 = 0.3;

/// How far over open ground a stone may stand: what walks there wades through the grass about it.
const LOW: f32 = 3.5;

/// A model of the kit, in its own units.
#[derive(Clone, Copy, Debug)]
struct Piece {
    model: u16,
    width: f32,
    height: f32,
    /// What stands out of it the farthest, from its left end to its right, at its foot and higher and higher up.
    front: [Vec3; 32],
}

impl Piece {
    fn of(model: usize, m: &CragModel) -> Piece {
        let mut front = [Vec3::ZERO; 32];
        for &p in &m.points {
            let strip = ((p.x / m.width + 0.5) * 8.0).clamp(0.0, 7.0) as usize;
            // (Its foot in two: what lies flat there tells nothing of the stones behind it.)
            let high = [0.08, 0.2, 0.5].iter().filter(|&&h| p.y > h * m.height).count();
            let out = &mut front[strip + 8 * high];
            if p.z > out.z {
                *out = p;
            }
        }
        Piece { model: model as u16, width: m.width, height: m.height, front }
    }
}

/// The crags of one kind of stone: lengths of cliff, and what breaks through a gentler slope.
struct Kit {
    walls: Vec<Piece>,
    ledges: Vec<Piece>,
    /// Its beds lie level whatever the slope, all along it: else its rock lies with the slope, and only a cliff is all rock.
    level: bool,
}

impl Kit {
    /// Those of a world whose walls have the face `face` (`ta_render::terrain_detail::WALLS`).
    fn of(models: &[CragModel], face: usize) -> Kit {
        let all = |name: &str| -> Vec<Piece> { models.iter().enumerate().filter(|(_, m)| m.name.starts_with(name)).map(|(i, m)| Piece::of(i, m)).collect() };
        let (walls, ledges) = match face {
            1 => ("bed_wall_", "bed_ledge_"),
            2 => ("column_wall_", "crag_ledge_"),
            _ => ("crag_wall_", "crag_ledge_"),
        };
        Kit { walls: all(walls), ledges: all(ledges), level: face == 1 }
    }

    /// How much the tops of a crag rise for a unit back into a hill that rises `steep` for a unit across.
    fn lean(&self, steep: f32) -> f32 {
        if self.level { 0.0 } else { steep * mix(0.64, 0.12, smoothstep(0.8, 2.1, steep)) }
    }

    /// From how steep on a hillside is a cliff, one wall beside another.
    fn cliff(&self) -> f32 {
        if self.level { 0.9 } else { CLIFF }
    }
}

/// A hash of a place, and numbers 0..1 from it.
#[derive(Clone, Copy)]
struct Dice(u32);

impl Dice {
    fn at(x: i32, z: i32) -> Dice {
        Dice((x as u32).wrapping_mul(73_856_093) ^ (z as u32).wrapping_mul(19_349_663) ^ 0x5bd1_e995)
    }

    fn roll(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let h = ((self.0 >> ((self.0 >> 28) + 4)) ^ self.0).wrapping_mul(277_803_737);
        (h >> 22) ^ h
    }

    fn unit(&mut self) -> f32 {
        (self.roll() & 0xffff) as f32 / 65535.0
    }

    fn within(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }
}

/// The hill at a place: where it falls to, and from where down to where.
#[derive(Clone, Copy, Debug)]
struct Hill {
    at: Vec2,
    height: f32,
    /// The way it falls (a unit vector).
    down: Vec2,
    /// Its foot and its brink along that way.
    foot: (Vec2, f32),
    brink: (Vec2, f32),
}

impl Hill {
    fn rise(&self) -> f32 {
        self.brink.1 - self.foot.1
    }

    /// How much it rises for a unit across, from its foot to its brink.
    fn steep(&self) -> f32 {
        self.rise() / self.brink.0.distance(self.foot.0).max(1.0)
    }
}

/// The ground's height at `p`, smooth from vertex to vertex.
fn height(field: &HeightField, p: Vec2) -> f32 {
    let (x, z) = (p.x / CELL, p.y / CELL);
    let (x0, z0) = (x.floor(), z.floor());
    let v = |dx: i32, dz: i32| field.vertex(x0 as i32 + dx, z0 as i32 + dz);
    mix(mix(v(0, 0), v(1, 0), x - x0), mix(v(0, 1), v(1, 1), x - x0), z - z0)
}

/// How steep the cell at `p` is, as the simulation has it (255 off the map).
fn slope(world: &World, p: Vec2) -> u8 {
    world.slope((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

/// The land as the crags are set into it.
struct Land<'a> {
    world: &'a World,
    field: Arc<HeightField>,
    /// How much of the ground at each vertex is drawn as bare stone.
    stone: Vec<f32>,
    /// What stands on it, by squares of 64 units: where, and how far round it is to stay free.
    standing: FxHashMap<(i32, i32), Vec<(Vec2, f32)>>,
}

/// What stands on the map: where, and how far round it is to stay free of rock.
fn standing(sim: &Sim) -> Vec<(Vec2, f32)> {
    sim.features
        .iter()
        .filter(|f| f.alive)
        .map(|f| {
            let def = &sim.data.features[f.def];
            // (A tree may have rock about its roots.)
            let free = if def.flamable { 5.0 } else { 8.0 * def.footprint_x.max(def.footprint_z) as f32 + 6.0 };
            (Vec2::new(f.pos.x.to_f32(), f.pos.z.to_f32()), free)
        })
        .collect()
}

impl Land<'_> {
    /// `world` as it is drawn (`field`), `painted`: how much of a hillside of stone TA painted at each vertex
    /// (`Renderer::painted_rock`), and what stands there.
    fn new<'a>(world: &'a World, field: Arc<HeightField>, painted: &[u8], standing: &[(Vec2, f32)]) -> Land<'a> {
        // (As `wall` in terrain.wgsl: what faces away from TA's camera, or is too steep for it to have painted, and the slopes
        // that it painted as stone.)
        let (w, h) = (world.width as i32, world.height as i32);
        let stone = (0..h)
            .into_par_iter()
            .flat_map_iter(|z| {
                let field = &field;
                (0..w).map(move |x| {
                    let v = |dx: i32, dz: i32| field.vertex(x + dx, z + dz);
                    let g = Vec2::new(v(1, 0) - v(-1, 0), v(0, 1) - v(0, -1)) / (2.0 * CELL);
                    let inv = 1.0 / (1.0 + g.length_squared()).sqrt();
                    let edge_on = 1.0 - smoothstep(0.22, 0.45, (1.0 - 0.5 * g.y) * inv);
                    let steep = 1.0 - smoothstep(0.38, 0.6, inv);
                    let painted = painted.get((z * w + x) as usize).map_or(0.0, |&p| p as f32 / 255.0);
                    edge_on.max(steep).max(painted * (1.0 - smoothstep(0.78, 0.9, inv)))
                })
            })
            .collect();
        let mut squares: FxHashMap<(i32, i32), Vec<(Vec2, f32)>> = FxHashMap::default();
        for &(at, free) in standing {
            squares.entry(((at.x / 64.0).floor() as i32, (at.y / 64.0).floor() as i32)).or_default().push((at, free));
        }
        Land { world, field, stone, standing: squares }
    }

    /// How much of the ground at `p` is drawn as bare stone.
    fn stone(&self, p: Vec2) -> f32 {
        let (w, h) = (self.world.width as i32, self.world.height as i32);
        let (x, z) = (p.x / CELL, p.y / CELL);
        let (x0, z0) = (x.floor(), z.floor());
        let v = |dx: i32, dz: i32| self.stone[((z0 as i32 + dz).clamp(0, h - 1) * w + (x0 as i32 + dx).clamp(0, w - 1)) as usize];
        mix(mix(v(0, 0), v(1, 0), x - x0), mix(v(0, 1), v(1, 1), x - x0), z - z0)
    }

    fn height(&self, p: Vec2) -> f32 {
        height(&self.field, p)
    }

    fn slope(&self, p: Vec2) -> u8 {
        slope(self.world, p)
    }

    /// Whether `p` is out on open ground: none of what a tank does not climb is so near that what drives along it has its side
    /// over `p`.
    fn far_out(&self, p: Vec2) -> bool {
        const BY: f32 = 6.0;
        [(0.0, 0.0), (BY, 0.0), (-BY, 0.0), (0.0, BY), (0.0, -BY)].iter().all(|&(x, z)| self.slope(p + Vec2::new(x, z)) <= OPEN)
    }

    fn hill(&self, at: Vec2) -> Option<Hill> {
        let gradient = |d: f32| Vec2::new(self.height(at + Vec2::new(d, 0.0)) - self.height(at - Vec2::new(d, 0.0)), self.height(at + Vec2::new(0.0, d)) - self.height(at - Vec2::new(0.0, d))) / (2.0 * d);
        let near = gradient(12.0);
        if near.length() < GENTLE {
            return None;
        }
        // (The way the whole hillside falls, more than this spot of it: the rock of a cliff faces one way for a length.)
        let down = -(near + gradient(28.0)).normalize_or(near.normalize());
        let height = self.height(at);
        let along = |way: f32| {
            let (mut p, mut h) = (at, height);
            for _ in 0..40 {
                let (next, after) = (p + down * way * 4.0, p + down * way * 8.0);
                let (h1, h2) = (self.height(next), self.height(after));
                if (h - h2) * way < 8.0 * GENTLE || self.stone(next) < STONY {
                    break;
                }
                (p, h) = (next, h1);
            }
            (p, h)
        };
        Some(Hill { at, height, down, foot: along(1.0), brink: along(-1.0) })
    }

    /// The hill near `at` where it is `level` high, if it is steep there.
    fn beside(&self, mut at: Vec2, level: f32) -> Option<Hill> {
        for _ in 0..6 {
            let d = 10.0;
            let g = Vec2::new(self.height(at + Vec2::new(d, 0.0)) - self.height(at - Vec2::new(d, 0.0)), self.height(at + Vec2::new(0.0, d)) - self.height(at - Vec2::new(0.0, d))) / (2.0 * d);
            let off = level - self.height(at);
            if off.abs() < 2.0 || g.length_squared() < 0.04 {
                break;
            }
            at += (g * (off / g.length_squared())).clamp_length_max(14.0);
        }
        let slope = self.slope(at);
        (slope > OPEN && slope < 255 && (self.height(at) - level).abs() < 8.0 && self.stone(at) >= STONE).then(|| self.hill(at)).flatten()
    }

    /// Whether something stands within `half` (across, along) of a frame at `at` whose depth runs along `down`.
    fn taken(&self, at: Vec2, down: Vec2, half: Vec2) -> bool {
        let reach = half.length() + 40.0;
        let square = |v: f32| (v / 64.0).floor() as i32;
        let side = Vec2::new(down.y, -down.x);
        (square(at.y - reach)..=square(at.y + reach)).any(|z| {
            (square(at.x - reach)..=square(at.x + reach)).any(|x| {
                self.standing.get(&(x, z)).is_some_and(|list| {
                    list.iter().any(|&(p, free)| {
                        let d = p - at;
                        d.dot(side).abs() < half.x + free && d.dot(down).abs() < half.y + free
                    })
                })
            })
        })
    }
}

/// A crag in its place.
#[derive(Clone, Copy, Debug)]
struct Set {
    piece: Piece,
    /// Its middle on the ground, and its foot's height.
    at: Vec2,
    foot: f32,
    down: Vec2,
    scale: Vec3,
    /// How much its tops rise for a unit back into the hill.
    lean: f32,
    /// The hill it is set into.
    hill: Hill,
    /// How high a tier it was made for.
    tier: f32,
}

impl Set {
    fn width(&self) -> f32 {
        self.piece.width * self.scale.x
    }

    /// How high it stands in all: its front, and its tops as they rise to the back.
    fn height(&self) -> f32 {
        self.piece.height * self.scale.y + self.lean * DEEP * self.scale.z
    }

    fn crag(&self) -> Crag {
        Crag { model: self.piece.model, at: Vec3::new(self.at.x, self.foot, self.at.y), down: self.down, scale: self.scale, lean: self.lean, tall: self.height(), foot: self.hill.foot, brink: self.hill.brink }
    }

    /// Where a point of its model stands.
    fn stands(&self, p: Vec3) -> Vec3 {
        let (across, out) = (p.x * self.scale.x, p.z * self.scale.z);
        let at = self.at + Vec2::new(self.down.y, -self.down.x) * across + self.down * out;
        Vec3::new(at.x, self.foot + p.y * self.scale.y + self.lean * (FRONT - p.z).max(0.0) * self.scale.z, at.y)
    }
}

/// Those set so far, by squares of 64 units.
#[derive(Default)]
struct Placed {
    list: Vec<Set>,
    squares: FxHashMap<(i32, i32), Vec<u32>>,
}

impl Placed {
    /// Whether the face `height` high at `at` is another's already: within these shares of its width and height.
    fn covered(&self, at: Vec2, height: f32, along: f32, up: f32) -> bool {
        let (x, z) = ((at.x / 64.0).floor() as i32, (at.y / 64.0).floor() as i32);
        (z - 1..=z + 1).any(|z| {
            (x - 1..=x + 1).any(|x| {
                self.squares.get(&(x, z)).is_some_and(|list| {
                    list.iter().any(|&i| {
                        let s = &self.list[i as usize];
                        let d = at - s.at;
                        let side = Vec2::new(s.down.y, -s.down.x);
                        d.dot(side).abs() < along * s.width() && d.dot(s.down).abs() < 40.0 && (height - (s.foot + 0.5 * s.height())).abs() < up * s.height()
                    })
                })
            })
        })
    }

    fn put(&mut self, set: Set) {
        self.squares.entry(((set.at.x / 64.0).floor() as i32, (set.at.y / 64.0).floor() as i32)).or_default().push(self.list.len() as u32);
        self.list.push(set);
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `down`, turned `how` much of the way to the nearest of the directions the rock's joints run in: they do all over a map, so
/// that the faces of a cliff catch the light together.
fn along_the_joints(down: Vec2, how: f32) -> Vec2 {
    const STEP: f32 = std::f32::consts::PI / 8.0;
    let a = down.x.atan2(down.y);
    let joint = ((a - 0.21) / STEP).round() * STEP + 0.21;
    let a = a + (joint - a) * how;
    Vec2::new(a.sin(), a.cos())
}

/// What is set into `hill` where it was looked at, if something goes there: `size` of what would be usual; `tier`, how high
/// the walls are beside it (none: as it comes).
fn rock(land: &Land, kit: &Kit, hill: &Hill, size: f32, tier: Option<f32>, mut dice: Dice) -> Option<Set> {
    let (rise, steep) = (hill.rise(), hill.steep());
    if rise < 8.0 {
        return None;
    }
    let wall = steep >= STEEP && rise >= 13.0;
    let sheer = smoothstep(1.0, 2.0, steep);
    // A wall is one of several over another, each so high; on a gentler slope there is a ledge where it was looked at.
    let want = match tier {
        Some(beside) => beside * dice.within(0.93, 1.07),
        None => mix(26.0, 44.0 + 24.0 * smoothstep(50.0, 110.0, rise), sheer) * dice.within(0.75, 1.3) * size,
    };
    let (foot, tall) = if wall {
        let tiers = (rise / want).round().max(1.0);
        let tall = rise / tiers;
        (hill.foot.1 + ((hill.height - hill.foot.1) / tall).floor().clamp(0.0, tiers - 1.0) * tall, tall)
    } else {
        let tall = dice.within(9.0, 16.0) * size;
        ((hill.height - 0.5 * tall).clamp(hill.foot.1, (hill.brink.1 - tall).max(hill.foot.1)), tall)
    };
    // Where the slope is that high.
    let mut front = hill.foot.0;
    while land.height(front) < foot && front.distance_squared(hill.foot.0) < 300.0 * 300.0 {
        front -= hill.down * 2.0;
    }
    // (A cliff's faces run with the joints; what stands alone on a slope looks where it will.)
    let down = along_the_joints(hill.down, mix(0.25, 0.8, sheer));
    let side = Vec2::new(down.y, -down.x);
    let mut width = if wall { mix(52.0, 30.0 + 0.95 * tall.max(34.0), sheer) * size.sqrt() } else { 46.0 * size } * dice.within(0.75, 1.3);
    // Its front stands as high as its tops leave over: these rise with the slope behind it.
    let lean = kit.lean(steep);
    let deep = (1.06 * tall / steep.max(0.5) / DEEP).clamp(0.35, 1.5);
    let face = (tall - lean * DEEP * deep).max(0.25 * tall);
    // (The one whose shape is stretched least, or one of the next.)
    let kind = if wall { &kit.walls } else { &kit.ledges };
    let mut order: Vec<&Piece> = kind.iter().collect();
    order.sort_by(|a, b| {
        let off = |p: &Piece| ((face / p.height) / (width / p.width)).ln().abs();
        off(a).total_cmp(&off(b))
    });
    let piece = **order.get(dice.roll() as usize % order.len().clamp(1, 3))?;
    // Its ends stand on the ground too, or it is narrower.
    for _ in 0..3 {
        let hangs = [-1.0f32, 1.0].iter().any(|e| land.height(front + side * e * width * 0.42) < foot - SUNK * face / piece.height - 1.0);
        if !hangs {
            break;
        }
        width *= 0.72;
    }
    if width < 12.0 {
        return None;
    }
    let high = dice.within(1.0, 1.16);
    // Open ground stays open: what is over it is no higher than a stone. (Lower, then, or further back in the hill.)
    for (squeeze, back) in [(1.0, 0.0), (1.0, 5.0), (0.82, 1.0), (0.82, 7.0), (0.64, 3.0), (0.64, 9.0)] {
        let top = face * high * squeeze;
        let scale = Vec3::new(width / piece.width, (top / piece.height).clamp(0.15, 2.4), deep);
        let at = front - down * (FRONT * deep - 2.0 + back);
        let over: u32 = [(0.0, -0.6), (-0.3, -1.4), (0.3, -1.4)]
            .iter()
            .map(|&(along, out)| {
                let p = at + side * (along * width) + down * (out * FRONT * deep);
                let over = foot + top + lean * (1.0 - out) * FRONT * deep - land.height(p);
                u32::from(land.slope(p) <= OPEN && over > LOW)
            })
            .sum();
        let set = Set { piece, at, foot, down, scale, lean, hill: *hill, tier: want };
        // (And none of it stands out where a tank drives along a cliff's foot.)
        let before = || piece.front.iter().map(|&p| set.stands(p)).any(|p| p.y - land.height(Vec2::new(p.x, p.z)) > 2.0 * LOW && land.far_out(Vec2::new(p.x, p.z)));
        if over <= 1 && !before() && !land.taken(at - down * (0.17 * DEEP * deep), down, Vec2::new(width * 0.42, 0.5 * DEEP * deep)) {
            return Some(set);
        }
    }
    None
}

/// World units between two places of a [`Relief`].
const STEP: f32 = 8.0;

/// How far the crags stand out over the ground as it is drawn: what climbs where they are, spiders and the Commanders, walks
/// over the rock and not inside it, and what falls there lies on it. (Open ground has none.)
#[derive(Clone)]
pub(crate) struct Relief {
    width: usize,
    height: usize,
    /// In world units, row by row.
    over: Vec<u8>,
    /// The crags, as the renderer was given them, and how high its models stand.
    crags: Vec<Crag>,
    tops: Arc<Vec<Tops>>,
    /// Those that gave way to what was built there, and at which tick.
    gone: Vec<(usize, u64)>,
}

/// That of the map loaded last, and whether the crags show now.
static RELIEF: RwLock<Option<Arc<Relief>>> = RwLock::new(None);
static SHOWN: AtomicBool = AtomicBool::new(false);

/// How far over the drawn ground the rock stands about (`x`, `z`), while it shows.
pub(crate) fn over(x: f32, z: f32) -> f32 {
    relief().map_or(0.0, |rock| rock.over(x, z))
}

/// That of the map loaded, while its crags show.
pub(crate) fn relief() -> Option<Arc<Relief>> {
    if SHOWN.load(Ordering::Relaxed) { RELIEF.read().ok()?.clone() } else { None }
}

/// Told every frame whether the crags show.
pub(crate) fn show(shown: bool) {
    SHOWN.store(shown, Ordering::Relaxed);
}

/// The ground was levelled for `pads` (`Renderer::add_ground_pads`): what would stand in the buildings there is taken out of
/// its hill. (TA's missile towers stand on slopes that its tanks do not climb, its dragon's teeth on steeper ones.)
pub(crate) fn give_way(world: &World, pads: &[GroundPad], renderer: &mut Renderer) {
    let Some(mut relief) = (if pads.is_empty() { None } else { RELIEF.read().unwrap().clone() }) else { return };
    let crags = relief.within(pads);
    let Some(field) = drawn_field(world.width, world.height).filter(|_| !crags.is_empty()) else { return };
    for &(crag, _) in &crags {
        renderer.crag_stands(crag, false);
    }
    Arc::make_mut(&mut relief).without(world, &field, crags);
    *RELIEF.write().unwrap() = Some(relief);
}

/// The battle went back to `tick`, and what was built since with it: its crags stand there again.
pub(crate) fn come_back(world: &World, tick: u64, renderer: &mut Renderer) {
    let Some(mut relief) = RELIEF.read().unwrap().clone().filter(|r| r.gone.iter().any(|g| g.1 > tick)) else { return };
    let Some(field) = drawn_field(world.width, world.height) else { return };
    for crag in Arc::make_mut(&mut relief).again(world, &field, tick) {
        renderer.crag_stands(crag, true);
    }
    *RELIEF.write().unwrap() = Some(relief);
}

/// How high a model stands about each place of it: every [`Tops::STEP`] units across, its own.
struct Tops {
    width: f32,
    tops: Vec<f32>,
}

impl Tops {
    const STEP: f32 = 4.0;
    const ACROSS: i32 = 24;

    fn of(model: &CragModel) -> Tops {
        let mut tops = vec![0.0f32; (Tops::ACROSS * Tops::ACROSS) as usize];
        for (i, top) in tops.iter_mut().enumerate() {
            let at = (Vec2::new((i as i32 % Tops::ACROSS) as f32, (i as i32 / Tops::ACROSS) as f32) - 0.5 * (Tops::ACROSS - 1) as f32) * Tops::STEP;
            *top = model.points.iter().filter(|p| (Vec2::new(p.x, p.z) - at).length_squared() < 36.0).map(|p| p.y).fold(0.0, f32::max);
        }
        Tops { width: model.width, tops }
    }

    fn at(&self, x: f32, z: f32) -> f32 {
        let texel = |v: f32| (v / Tops::STEP + 0.5 * Tops::ACROSS as f32).floor() as i32;
        let (x, z) = (texel(x), texel(z));
        if (0..Tops::ACROSS).contains(&x) && (0..Tops::ACROSS).contains(&z) { self.tops[(z * Tops::ACROSS + x) as usize] } else { 0.0 }
    }
}

impl Relief {
    fn of(world: &World, field: &HeightField, crags: Vec<Crag>, models: &[CragModel]) -> Relief {
        let (width, height) = ((world.width as f32 * CELL / STEP) as usize, (world.height as f32 * CELL / STEP) as usize);
        let mut relief = Relief { width, height, over: vec![0; width * height], crags, tops: Arc::new(models.iter().map(Tops::of).collect()), gone: Vec::new() };
        relief.lay(world, field, [0, 0, width, height]);
        relief
    }

    /// How far round its place a crag reaches.
    fn reach(&self, crag: &Crag) -> f32 {
        0.5 * self.tops[crag.model as usize].width * crag.scale.x + 24.0 * crag.scale.z
    }

    /// How high (in the world) `crag` stands at `p`, if it does.
    fn top(&self, crag: &Crag, p: Vec2) -> Option<f32> {
        let d = p - Vec2::new(crag.at.x, crag.at.z);
        let out = d.dot(crag.down) / crag.scale.z;
        let top = self.tops[crag.model as usize].at(d.dot(Vec2::new(crag.down.y, -crag.down.x)) / crag.scale.x, out);
        (top > 0.0).then(|| crag.at.y + top * crag.scale.y + crag.lean * (FRONT - out).max(0.0) * crag.scale.z)
    }

    /// Lays the crags that stand there over `area` of it (`[x0, z0, x1, z1)`, its places).
    fn lay(&mut self, world: &World, field: &HeightField, area: [usize; 4]) {
        let [x0, z0, x1, z1] = area;
        let (left, top, right, bottom) = (x0.saturating_sub(1), z0.saturating_sub(1), (x1 + 1).min(self.width), (z1 + 1).min(self.height));
        let across = right.saturating_sub(left);
        let mut over = vec![0.0f32; across * bottom.saturating_sub(top)];
        for (_, crag) in self.crags.iter().enumerate().filter(|(i, _)| self.gone.iter().all(|g| g.0 != *i)) {
            let reach = self.reach(crag);
            let places = |v: f32, from: usize, to: usize| (((v - reach) / STEP).floor().max(0.0) as usize).max(from)..(((v + reach) / STEP).ceil().max(0.0) as usize).min(to);
            let xs = places(crag.at.x, left, right);
            for z in places(crag.at.z, top, bottom) {
                for x in xs.clone() {
                    let p = Vec2::new(x as f32, z as f32) * STEP;
                    if slope(world, p) > OPEN && let Some(stands) = self.top(crag, p) {
                        let o = &mut over[(z - top) * across + x - left];
                        *o = o.max(stands - height(field, p));
                    }
                }
            }
        }
        // (A step at a time, not from block to block.)
        let (width, height) = (self.width, self.height);
        let soft = |(k, row): (usize, &mut [u8])| {
            let z = z0 + k;
            for x in x0..x1 {
                let mut sum = 0.0;
                for z in [z.saturating_sub(1), z, (z + 1).min(height - 1)] {
                    for x in [x.saturating_sub(1), x, (x + 1).min(width - 1)] {
                        sum += over[(z - top) * across + x - left];
                    }
                }
                row[x] = (sum / 9.0).round().clamp(0.0, 255.0) as u8;
            }
        };
        let rows = &mut self.over[z0 * width..z1 * width];
        // (A whole map's on every core; a few crags' sooner than the others wake.)
        if z1 - z0 > 256 { rows.par_chunks_mut(width).enumerate().for_each(soft) } else { rows.chunks_mut(width).enumerate().for_each(soft) }
    }

    /// Lays it anew where these crags are, on the ground as it is drawn now.
    fn lay_round(&mut self, world: &World, field: &HeightField, crags: &[usize]) {
        for &i in crags {
            let (crag, most) = (self.crags[i], [self.width, self.height]);
            let reach = self.reach(&crag) + STEP;
            let [x, z] = std::array::from_fn(|k| [-1.0, 1.0].map(|way| (((crag.at[2 * k] + way * reach) / STEP).round().max(0.0) as usize).min(most[k])));
            self.lay(world, field, [x[0], z[0], x[1], z[1]]);
        }
    }

    /// The crags that would stand in what is built on `pads`, higher than a stone: which, and since when.
    fn within(&self, pads: &[GroundPad]) -> Vec<(usize, u64)> {
        let across = |from: f32, to: f32| (0..((to - from) / 4.0) as i32).map(move |k| from + 4.0 * k as f32 + 2.0);
        let meets = |crag: &Crag, pad: &GroundPad| {
            let ([x0, z0, x1, z1], reach) = (pad.cells.map(|c| c as f32 * CELL), self.reach(crag));
            let near = crag.at.x + reach > x0 && crag.at.x - reach < x1 && crag.at.z + reach > z0 && crag.at.z - reach < z1;
            near && across(z0, z1).any(|z| across(x0, x1).any(|x| self.top(crag, Vec2::new(x, z)).is_some_and(|top| top > pad.height + LOW)))
        };
        let there = |i: &usize| self.gone.iter().all(|g| g.0 != *i);
        (0..self.crags.len()).filter(there).filter_map(|i| Some((i, pads.iter().find(|pad| meets(&self.crags[i], pad))?.tick))).collect()
    }

    fn without(&mut self, world: &World, field: &HeightField, gone: Vec<(usize, u64)>) {
        let crags: Vec<usize> = gone.iter().map(|g| g.0).collect();
        self.gone.extend(gone);
        self.lay_round(world, field, &crags);
    }

    /// Those that gave way after `tick` stand there again: which.
    fn again(&mut self, world: &World, field: &HeightField, tick: u64) -> Vec<usize> {
        let crags: Vec<usize> = self.gone.iter().filter(|g| g.1 > tick).map(|g| g.0).collect();
        self.gone.retain(|g| g.1 <= tick);
        self.lay_round(world, field, &crags);
        crags
    }

    /// How far over the drawn ground the rock stands about (`x`, `z`).
    pub(crate) fn over(&self, x: f32, z: f32) -> f32 {
        let (x, z) = (x / STEP, z / STEP);
        let (x0, z0) = (x.floor(), z.floor());
        if x0 < 0.0 || z0 < 0.0 || x0 as usize + 1 >= self.width || z0 as usize + 1 >= self.height {
            return 0.0;
        }
        let i = z0 as usize * self.width + x0 as usize;
        let [a, b, c, d] = [i, i + 1, i + self.width, i + self.width + 1].map(|i| self.over[i] as f32);
        mix(mix(a, b, x - x0), mix(c, d, x - x0), z - z0)
    }

    /// The most it stands out within half a cell of the ground's vertex (`x`, `z`).
    pub(crate) fn most_about(&self, x: i32, z: i32) -> f32 {
        let place = |v: i32, d: i32, most: usize| (v * (CELL / STEP) as i32 + d).clamp(0, most as i32 - 1) as usize;
        (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dx, dz))).map(|(dx, dz)| self.over[place(z, dz, self.height) * self.width + place(x, dx, self.width)]).max().unwrap_or(0) as f32
    }
}

#[cfg(test)]
impl Relief {
    /// That of `world`, a `planet` by its map's word, without a renderer: what of its slopes TA painted as stone is not known then,
    /// and all of them are taken for it.
    pub(crate) fn about(world: &World, planet: &str) -> Relief {
        let (width, height, sea) = (world.width, world.height, world.sea_level.to_f32());
        let heights: Vec<u8> = (0..height as i32).flat_map(|z| (0..width as i32).map(move |x| world.vertex_height(x, z).to_f32() as u8)).collect();
        let (_, built) = ta_render::terrain_detail::world_weights(planet);
        let painted = vec![255; heights.len()];
        let field = Arc::new(HeightField { width, height, display: ta_render::terrain_surface::display_heights(width, height, &heights, sea, built), heights, sea_level: sea });
        let models = ta_render::crags::models().unwrap();
        let kit = Kit::of(&models, ta_render::terrain_detail::world_walls(planet).face);
        let crags = if built { Vec::new() } else { set_into(&Land::new(world, field.clone(), &painted, &[]), &kit).iter().map(Set::crag).collect() };
        Relief::of(world, &field, crags, &models)
    }
}

/// The crags of a map whose walls have the face `face` (`Renderer::rock_face`; none: no rock), of these `models`; `painted`:
/// how much of a hillside of stone TA painted at each vertex (`Renderer::painted_rock`). (`TA_CRAGS=0`: none, to compare.)
pub(crate) fn crags(sim: &Sim, models: &[CragModel], face: Option<usize>, painted: &[u8]) -> Vec<Crag> {
    // (Those of the map before are none of this one's.)
    *RELIEF.write().unwrap() = None;
    let started = std::time::Instant::now();
    let Some(face) = face else { return Vec::new() };
    let kit = Kit::of(models, face);
    if kit.walls.is_empty() || std::env::var("TA_CRAGS").is_ok_and(|v| v == "0") {
        return Vec::new();
    }
    let Some(field) = drawn_field(sim.world.width, sim.world.height) else { return Vec::new() };
    let land = Land::new(&sim.world, field, painted, &standing(sim));
    let crags: Vec<Crag> = set_into(&land, &kit).iter().map(Set::crag).collect();
    *RELIEF.write().unwrap() = Some(Arc::new(Relief::of(&sim.world, &land.field, crags.clone(), models)));
    log::info!("crags: {} set into the hills in {:.0} ms", crags.len(), started.elapsed().as_secs_f64() * 1000.0);
    crags
}

/// The crags of `kit` that go into the hills of `land`: the same for the same land.
fn set_into(land: &Land, kit: &Kit) -> Vec<Set> {
    let (w, h) = (land.world.width as i32, land.world.height as i32);
    let sea = land.world.sea_level.to_f32();
    // The hills: a look at each steep cell, the highest first.
    let mut hills: Vec<(u32, u32, Hill)> = (0..h)
        .into_par_iter()
        .flat_map_iter(|cz| {
            (0..w).filter_map(move |cx| {
                let slope = land.world.slope(cx, cz);
                if slope <= OPEN || slope == 255 || land.world.is_void(cx, cz) {
                    return None;
                }
                let mut dice = Dice::at(cx, cz);
                let at = Vec2::new(cx as f32 + dice.within(0.1, 0.9), cz as f32 + dice.within(0.1, 0.9)) * CELL;
                if land.stone(at) < STONE {
                    return None;
                }
                let hill = land.hill(at)?;
                (hill.brink.1 > sea - 4.0).then_some((((255.0 - hill.rise()).max(0.0) / 12.0) as u32, dice.0, hill))
            })
        })
        .collect();
    hills.sort_by_key(|h| (h.0, h.1));
    let mut placed = Placed::default();
    // A cliff's walls stand one beside another, from where the first was set on along it. On other slopes great ones stand
    // here and there, smaller ones in some of the gaps, and the ground between them is the stone it is painted as.
    let sheer = kit.cliff();
    for (size, along, up, share) in [(1.0, 0.40, 0.46, 0.75), (0.52, 0.46, 0.5, 0.45)] {
        for &(_, seed, ref hill) in &hills {
            let mut dice = Dice(seed ^ (size * 8.0) as u32);
            let steep = hill.steep();
            let cliff = steep >= sheer;
            if !cliff && dice.unit() > share * mix(0.5, 1.0, smoothstep(0.7, 1.3, steep)) || placed.covered(hill.at, hill.height, along, up) {
                continue;
            }
            let size = if cliff { size } else { size * mix(0.8, 1.7, dice.unit().powi(3)) };
            let Some(set) = rock(land, kit, hill, size, None, dice) else { continue };
            let mut next = placed.list.len();
            placed.put(set);
            while cliff && let Some(&set) = placed.list.get(next) {
                next += 1;
                let side = Vec2::new(set.down.y, -set.down.x);
                let level = set.foot + 0.5 * set.height();
                for way in [-1.0, 1.0] {
                    let Some(hill) = land.beside(set.at + side * (way * 0.80 * set.width()), level) else { continue };
                    if hill.steep() < sheer || placed.covered(hill.at, hill.height, along, up) {
                        continue;
                    }
                    if let Some(set) = rock(land, kit, &hill, size, Some(set.tier), Dice(dice.roll() ^ next as u32)) {
                        placed.put(set);
                    }
                }
            }
        }
    }
    placed.list
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_formats::tnt::{FEATURE_NONE, TntMap};

    const SIDE: u32 = 96;

    /// A plain 20 high, a plateau `high` over it from x = 640 on: a slope `cells` cells wide between them, straight from north
    /// to south but for a bay in its middle.
    fn step(high: f32, cells: f32) -> (World, Arc<HeightField>) {
        let heights: Vec<u8> = (0..SIDE * SIDE)
            .map(|i| {
                let (x, z) = ((i % SIDE) as f32, (i / SIDE) as f32);
                let edge = 40.0 + 5.0 * smoothstep(12.0, 4.0, (z - 48.0).abs());
                (20.0 + high * ((x - edge) / cells).clamp(0.0, 1.0)).round() as u8
            })
            .collect();
        let map = TntMap { width: SIDE, height: SIDE, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), features: vec![FEATURE_NONE; heights.len()], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new(), heights };
        let field = HeightField { width: SIDE, height: SIDE, display: map.heights.iter().map(|&h| h as f32).collect(), heights: map.heights.clone(), sea_level: 0.0 };
        (World::new(&map), Arc::new(field))
    }

    const STONE_ALL_OVER: [u8; (SIDE * SIDE) as usize] = [255; (SIDE * SIDE) as usize];
    const GRASS_ALL_OVER: [u8; (SIDE * SIDE) as usize] = [0; (SIDE * SIDE) as usize];

    /// Whatever its stone, a cliff is set with rock along its whole length, from its foot to its brink, facing out of it; the
    /// open ground over and under it stays open: no stone stands higher on it than what walks there wades through.
    #[test]
    fn a_cliff_is_rock_and_the_open_ground_is_not() {
        let models = ta_render::crags::models().unwrap();
        for (high, cells) in [(60.0, 3.0), (110.0, 4.0), (40.0, 2.0)] {
            let (world, field) = step(high, cells);
            for face in 0..3 {
                let what = format!("{high} high over {cells} cells, stone {face}");
                let land = Land::new(&world, field.clone(), &STONE_ALL_OVER, &[]);
                let set = set_into(&land, &Kit::of(&models, face));
                // (Its length is some 100 cells, a crag 2 to 6 of them wide.)
                assert!((18..400).contains(&set.len()), "{what}: {} crags", set.len());
                let covered = (4..SIDE - 4).filter(|&z| set.iter().any(|s| (s.at.y - z as f32 * CELL).abs() < 0.6 * s.width())).count();
                assert!(covered > 84, "{what}: {covered} of 88 rows have rock");
                assert!(set.iter().all(|s| s.down.x < 0.0), "{what}: every one faces west, as the slope does");
                let top = set.iter().map(|s| s.foot + s.height()).fold(0.0, f32::max);
                assert!(top > 20.0 + 0.8 * high && top < 20.0 + high + 16.0, "{what}: up to {top}");
                let (mut all, mut open, mut high_over, mut most) = (0, 0, 0, 0.0f32);
                for p in set.iter().flat_map(|s| models[s.piece.model as usize].points.iter().map(|&p| s.stands(p))) {
                    all += 1;
                    // (A stone may stand out of a slope by less than half a tank: its middle never comes nearer to a steep cell
                    // than a cell.)
                    if land.far_out(Vec2::new(p.x, p.z)) {
                        open += 1;
                        let over = p.y - land.height(Vec2::new(p.x, p.z));
                        most = most.max(over);
                        high_over += usize::from(over > 2.0 * LOW);
                    }
                }
                println!("{what}: {} crags, {open} of their {all} points over open ground, {high_over} of them high over it, {most:.1} at the most", set.len());
                assert!(most < 16.0 && high_over * 500 < all, "{what}: {high_over} of {open} places on open ground are high over it, up to {most}");
            }
        }
    }

    /// Where TA painted a hillside as grass no rock stands on it, but where it is too steep for grass to have been painted;
    /// where it is stone, rock stands here and there, leaning back with the slope, and beds lie level.
    #[test]
    fn rock_stands_where_the_ground_is_stone() {
        let models = ta_render::crags::models().unwrap();
        let (world, field) = step(60.0, 4.0);
        let at = |painted: &[u8], face: usize| set_into(&Land::new(&world, field.clone(), painted, &[]), &Kit::of(&models, face));
        assert!(at(&GRASS_ALL_OVER, 0).is_empty(), "a meadow on a slope");
        let hillside = at(&STONE_ALL_OVER, 0);
        assert!(!hillside.is_empty() && hillside.iter().all(|s| s.lean > 0.2), "rock lies with the slope");
        let beds = at(&STONE_ALL_OVER, 1);
        assert!(beds.iter().all(|s| s.lean == 0.0), "beds lie level");
        assert!(beds.len() > hillside.len(), "and run all along it");
        let (world, field) = step(110.0, 2.0);
        assert!(!set_into(&Land::new(&world, field, &GRASS_ALL_OVER, &[]), &Kit::of(&models, 0)).is_empty(), "a cliff is rock whatever is painted there");
        let (world, field) = step(14.0, 5.0);
        assert!(set_into(&Land::new(&world, field, &STONE_ALL_OVER, &[]), &Kit::of(&models, 0)).is_empty(), "ground a tank climbs has none");
    }

    /// What stands on a cliff already stays clear of rock; the rest of it is as it was, and the same each time.
    #[test]
    fn what_stands_there_stays_free() {
        let models = ta_render::crags::models().unwrap();
        let (world, field) = step(80.0, 3.0);
        let kit = Kit::of(&models, 0);
        let places = |standing: &[(Vec2, f32)]| set_into(&Land::new(&world, field.clone(), &STONE_ALL_OVER, standing), &kit).iter().map(|s| (s.at, s.foot, s.scale, s.piece.model)).collect::<Vec<_>>();
        let bare = places(&[]);
        assert_eq!(bare, places(&[]), "the same each time");
        let (deposit, free) = (bare[bare.len() / 2].0, 30.0);
        let round = |list: &[(Vec2, f32, Vec3, u16)]| list.iter().filter(|p| p.0.distance(deposit) < free).count();
        assert!(round(&bare) > 0);
        assert_eq!(round(&places(&[(deposit, free)])), 0);
    }

    /// What climbs a cliff walks over its rock; on the open ground there is nothing to walk over.
    #[test]
    fn climbers_walk_over_the_rock() {
        let models = ta_render::crags::models().unwrap();
        let (world, field) = step(80.0, 3.0);
        let land = Land::new(&world, field, &STONE_ALL_OVER, &[]);
        let set = set_into(&land, &Kit::of(&models, 0));
        let relief = Relief::of(&world, &land.field, set.iter().map(Set::crag).collect(), &models);
        let over: Vec<f32> = (64..SIDE * 16 - 64).step_by(8).map(|z| (620..720).step_by(4).map(|x| relief.over(x as f32, z as f32)).fold(0.0, f32::max)).collect();
        assert!(over.iter().filter(|&&o| o > 2.0).count() * 10 > over.len() * 8, "rock nearly all along it");
        // (Before a wall's front it is the whole of that wall: one of the two that stand over each other here.)
        assert!(over.iter().all(|&o| o < 56.0), "{over:?}");
        for x in [64.0, 400.0, 1000.0, 1400.0] {
            assert!((64..SIDE * 16 - 64).step_by(16).all(|z| relief.over(x, z as f32) == 0.0), "open ground at {x}");
        }
        assert_eq!(relief.over(-50.0, 30.0), 0.0, "off the map");
    }

    /// What is built on a cliff stands free: the rock that would stand in it is gone, and that round it is not. Gone back to
    /// before, it is all there again.
    #[test]
    fn rock_gives_way_to_what_is_built_there() {
        let models = ta_render::crags::models().unwrap();
        let (world, field) = step(80.0, 3.0);
        let land = Land::new(&world, field.clone(), &STONE_ALL_OVER, &[]);
        let whole = Relief::of(&world, &field, set_into(&land, &Kit::of(&models, 0)).iter().map(Set::crag).collect(), &models);
        // (The cell of the cliff that has the most rock over it.)
        let at = |x: i32, z: i32| whole.most_about(x, z);
        let (x, z) = (20..76).flat_map(|z| (38..46).map(move |x| (x, z))).max_by(|a, b| at(a.0, a.1).total_cmp(&at(b.0, b.1))).unwrap();
        let p = Vec2::new(x as f32, z as f32) * CELL;
        assert!(whole.over(p.x, p.y) > 8.0, "rock over {p}");
        let tower = GroundPad { cells: [x - 1, z - 1, x + 1, z + 1], height: height(&field, p), tick: 90 };
        let mut relief = whole.clone();
        let gone = relief.within(&[tower]);
        assert!((1..8).contains(&gone.len()) && gone.iter().all(|g| g.1 == 90), "{} of {}", gone.len(), whole.crags.len());
        relief.without(&world, &field, gone.clone());
        assert!(relief.within(&[tower]).is_empty(), "once");
        let left = |from: f32, to: f32| (0..8).flat_map(|k| (0..8).map(move |i| (k, i))).map(|(k, i)| Vec2::new(from + (to - from) * k as f32 / 7.0, from + (to - from) * i as f32 / 7.0) + p).map(|q| relief.over(q.x, q.y) + height(&field, q) - tower.height).fold(f32::MIN, f32::max);
        assert!(left(-8.0, 8.0) < whole.over(p.x, p.y), "free of it: {}", left(-8.0, 8.0));
        let far = |r: &Relief| (64..SIDE * 16 - 64).step_by(16).filter(|&z| (z as f32 - p.y).abs() > 120.0).map(|z| (600..740).step_by(8).map(|x| r.over(x as f32, z as f32)).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(far(&relief), far(&whole), "the rest of the cliff");
        // (Gone back to when the tower stood there already: nothing. To before it: all of it.)
        assert!(relief.again(&world, &field, 90).is_empty());
        assert_eq!(relief.again(&world, &field, 89), gone.iter().map(|g| g.0).collect::<Vec<_>>());
        assert!(relief.over == whole.over && relief.gone.is_empty());
    }
}
