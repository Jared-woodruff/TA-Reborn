//! The rock that stands in the way of shots: TA's stone spires (lava, slate and crystal worlds'),
//! which nothing destroys (`indestructible`) and every shot into them hits (`hitdensity=100`: how
//! many in a hundred do). And a city's buildings, which come down in the end ([`crate::walls`]). What
//! else can be shot to pieces, trees and boulders and wrecks, lets shots by.
//!
//! A spire has one shape whichever way a player looks at it: TA's painting of it and the 3D rock that
//! stands in for it put together ([`SHAPES`]): what either shows stops shots. It is
//! no wider than its footprint, which units stand beside. One not listed (a mod's) is as wide as its
//! footprint up to [`SHOULDER`] of its height, and narrows from there to a point at its top.

use ta_data::FeatureDef;

use crate::fixed::{Fx, FxVec3};
use crate::sim::Feature;
use crate::walls::Walls;
use crate::world::CELL;

/// How far up a spire begins to narrow (percent of its height).
const SHOULDER: i64 = 40;
/// The least height that stops a shot (px): what is lower, a kerb or a fallen wall, is shot over.
const LEAST: f64 = 40.0;
/// What grows on the sea bed, by category: tall, but drawn under the water, over which shots go.
const GROWS: [&str; 3] = ["kelp", "corals", "aquacorals"];
/// How far apart a flight is looked at (px).
const STEP: i64 = 8;

/// One height of a spire (px): how far east of the feature's place the painted rock's middle is, how far
/// the painted rock reaches round it, and how far the 3D rock does round the feature's place.
type Level = (i64, i64, i64);

/// TA's spires by name (lower case): how high they stand (px), and their shape at each eighth of that from
/// the ground to the top. The painted rock's reach is that of the largest disc at that height which it
/// covers as TA's view shows it; the 3D rock's the mean of the models that may stand there, turned every
/// way (it stands turned by its place on the map).
#[rustfmt::skip]
const SHAPES: &[(&str, i64, [Level; 9])] = &[
    ("crystalspire01", 418, [(0, 51, 61), (1, 43, 27), (1, 37, 25), (8, 25, 26), (10, 23, 18), (8, 20, 11), (-3, 9, 9), (-2, 5, 0), (-3, 1, 0)]),
    ("crystalspire02", 226, [(5, 42, 45), (9, 36, 21), (9, 32, 22), (6, 27, 19), (-3, 18, 14), (-7, 13, 14), (18, 8, 11), (17, 7, 6), (17, 1, 0)]),
    ("crystalspire03", 166, [(-3, 38, 55), (-4, 30, 27), (-4, 24, 25), (-4, 21, 27), (-5, 20, 16), (-5, 18, 17), (-7, 13, 15), (-8, 9, 5), (-11, 1, 0)]),
    ("crystalspire04", 132, [(-1, 39, 38), (0, 34, 19), (0, 29, 17), (1, 22, 19), (1, 16, 11), (1, 12, 12), (-1, 9, 11), (-1, 6, 4), (1, 1, 0)]),
    ("crystalspire05", 148, [(14, 65, 76), (15, 59, 34), (19, 51, 34), (23, 42, 32), (27, 34, 23), (28, 26, 19), (28, 18, 11), (28, 10, 9), (24, 1, 0)]),
    ("crystalspire06", 160, [(16, 69, 66), (16, 61, 30), (16, 54, 27), (18, 46, 21), (19, 38, 17), (19, 28, 10), (17, 19, 0), (14, 11, 0), (9, 1, 0)]),
    ("crystalspire07", 288, [(-1, 58, 55), (5, 43, 26), (6, 31, 27), (8, 21, 23), (11, 17, 17), (12, 12, 18), (11, 10, 13), (12, 6, 8), (11, 1, 0)]),
    ("crystalspire08", 150, [(4, 50, 64), (12, 49, 29), (10, 41, 26), (8, 35, 21), (8, 29, 17), (8, 21, 10), (7, 15, 0), (5, 8, 0), (6, 1, 0)]),
    ("crystalspire09", 172, [(-5, 50, 68), (-1, 41, 32), (3, 33, 28), (7, 29, 22), (5, 24, 17), (6, 19, 10), (10, 15, 0), (14, 9, 0), (14, 1, 0)]),
    ("crystalspire10", 118, [(-6, 45, 47), (-4, 41, 22), (-4, 35, 20), (-6, 29, 15), (-7, 23, 12), (-7, 17, 7), (-6, 12, 0), (-5, 7, 0), (3, 1, 0)]),
    ("crystalspire11", 260, [(2, 40, 40), (7, 32, 18), (9, 24, 19), (1, 13, 17), (0, 8, 13), (-1, 8, 10), (1, 7, 6), (0, 4, 5), (2, 1, 0)]),
    ("lavaspire002", 298, [(4, 40, 78), (-6, 47, 64), (-2, 41, 51), (0, 36, 44), (0, 30, 38), (-2, 24, 32), (-3, 21, 23), (-3, 14, 15), (-2, 1, 9)]),
    ("lavaspire003", 242, [(3, 52, 78), (1, 53, 64), (5, 45, 51), (9, 39, 44), (11, 34, 38), (10, 30, 32), (12, 23, 23), (12, 15, 14), (8, 1, 8)]),
    ("lavaspire006a", 192, [(4, 33, 58), (-8, 37, 48), (-8, 32, 38), (-6, 28, 33), (-6, 25, 28), (-4, 20, 24), (-4, 16, 17), (-3, 11, 11), (-7, 1, 6)]),
    ("lavaspire008a", 204, [(17, 35, 83), (4, 44, 67), (-3, 40, 53), (-4, 34, 46), (-3, 30, 39), (-3, 26, 32), (-2, 21, 23), (-5, 12, 13), (-7, 1, 3)]),
    ("lavaspire008b", 252, [(4, 47, 80), (-4, 45, 65), (-3, 35, 51), (-3, 29, 45), (-4, 25, 39), (-5, 22, 32), (-7, 17, 23), (-6, 13, 15), (-8, 1, 8)]),
    ("lavaspire011", 364, [(-10, 78, 154), (-18, 92, 122), (-20, 82, 98), (-18, 69, 82), (-14, 59, 67), (-11, 51, 51), (-11, 40, 26), (-12, 22, 14), (-16, 1, 4)]),
    ("lavaspire012", 300, [(7, 58, 97), (4, 57, 79), (3, 48, 63), (5, 39, 55), (-13, 22, 47), (-18, 14, 39), (25, 9, 29), (23, 6, 18), (22, 1, 10)]),
    ("lavaspire006c", 176, [(5, 37, 68), (-2, 38, 55), (-1, 34, 44), (0, 30, 38), (0, 26, 32), (2, 23, 27), (1, 20, 19), (-3, 12, 11), (-7, 1, 2)]),
    ("lavaspire015", 230, [(-18, 48, 96), (-18, 51, 78), (-20, 42, 61), (-19, 34, 53), (-17, 29, 45), (-15, 23, 37), (-10, 17, 26), (-9, 12, 15), (-11, 1, 3)]),
    ("slatestrata01", 214, [(1, 41, 45), (-2, 33, 49), (-10, 20, 52), (-16, 7, 46), (0, 0, 43), (0, 0, 35), (0, 0, 32), (0, 0, 29), (0, 0, 25)]),
    ("slatestrata02", 288, [(-1, 46, 61), (5, 37, 65), (12, 32, 70), (19, 28, 62), (35, 18, 58), (41, 8, 47), (0, 0, 43), (0, 0, 39), (0, 0, 34)]),
    ("slatestrata03", 394, [(-14, 55, 76), (16, 57, 81), (44, 52, 89), (66, 50, 96), (78, 41, 60), (95, 34, 48), (110, 22, 47), (123, 11, 45), (139, 1, 35)]),
    ("slatestrata04", 302, [(32, 29, 55), (10, 44, 59), (-8, 42, 64), (-11, 36, 66), (-10, 32, 47), (-5, 24, 35), (0, 15, 34), (-1, 10, 31), (-6, 1, 23)]),
    ("slatestrata05", 228, [(-13, 52, 48), (-16, 48, 51), (-19, 40, 55), (-23, 34, 49), (-24, 30, 45), (-21, 21, 36), (-20, 14, 33), (-19, 2, 30), (0, 0, 26)]),
    ("slatestrata06", 158, [(-6, 24, 28), (-5, 27, 30), (-13, 22, 33), (22, 17, 35), (22, 13, 23), (24, 10, 18), (31, 6, 18), (33, 3, 16), (38, 1, 12)]),
    ("slatestrata07", 194, [(4, 29, 41), (9, 20, 44), (13, 10, 47), (22, 3, 42), (0, 0, 39), (0, 0, 32), (0, 0, 29), (0, 0, 26), (0, 0, 23)]),
    ("fogstrata01", 374, [(1, 27, 41), (-15, 37, 44), (-16, 34, 48), (-17, 31, 44), (-17, 26, 37), (-15, 20, 27), (-21, 10, 27), (-24, 5, 25), (-24, 1, 17)]),
    ("fogstrata02", 314, [(0, 24, 25), (3, 30, 26), (4, 28, 29), (5, 26, 26), (-1, 18, 23), (-4, 14, 16), (-5, 10, 17), (-4, 8, 15), (0, 1, 13)]),
    ("fogstrata03", 476, [(6, 46, 40), (7, 41, 43), (8, 38, 47), (1, 28, 43), (-1, 20, 37), (1, 13, 27), (2, 11, 27), (3, 7, 25), (4, 1, 21)]),
    ("fogstrata04", 474, [(1, 35, 28), (0, 32, 30), (-3, 27, 32), (-4, 25, 28), (-6, 19, 26), (-7, 12, 19), (-6, 10, 19), (-11, 3, 17), (2, 1, 15)]),
    ("fogstrata05", 270, [(5, 32, 32), (5, 29, 34), (6, 25, 37), (6, 21, 34), (5, 17, 28), (5, 15, 21), (4, 11, 21), (11, 4, 19), (11, 1, 13)]),
    ("fogstrata06", 275, [(-34, 33, 58), (-35, 24, 62), (-26, 14, 66), (-29, 3, 59), (0, 0, 55), (0, 0, 45), (0, 0, 41), (0, 0, 37), (0, 0, 33)]),
    ("fogstrata07", 208, [(5, 36, 44), (-6, 40, 47), (-8, 35, 50), (-9, 29, 45), (-13, 19, 42), (-15, 7, 34), (0, 0, 31), (0, 0, 28), (0, 0, 25)]),
    ("fogstrata08", 310, [(-16, 45, 65), (-19, 41, 70), (-26, 27, 75), (-27, 20, 66), (-32, 6, 62), (0, 0, 51), (0, 0, 46), (0, 0, 41), (0, 0, 37)]),
    ("fogstrata09", 191, [(-4, 45, 40), (-2, 43, 43), (-7, 36, 46), (-11, 29, 41), (-18, 20, 38), (-21, 13, 31), (-25, 7, 28), (0, 0, 26), (0, 0, 23)]),
    ("fogstrata10", 404, [(-10, 43, 63), (-10, 61, 67), (-11, 63, 73), (-12, 51, 75), (-10, 42, 55), (-10, 37, 40), (-5, 27, 40), (-1, 18, 37), (-3, 1, 26)]),
    ("fogstrata11", 168, [(3, 26, 24), (0, 30, 25), (-2, 29, 28), (-1, 27, 28), (1, 22, 21), (6, 17, 15), (9, 13, 15), (6, 6, 14), (5, 1, 10)]),
];

#[derive(Clone, Copy, Debug)]
struct Spire {
    /// The feature's index.
    index: u32,
    /// The middle of its foot.
    foot: FxVec3,
    /// Half its footprint, across and down the map.
    half: (Fx, Fx),
    height: Fx,
    /// Its shape at each eighth of its height, if it is known ([`SHAPES`]).
    shape: Option<&'static [Level; 9]>,
    /// A building's walls.
    walls: Option<&'static Walls>,
}

impl Spire {
    fn of(index: u32, foot: FxVec3, def: &FeatureDef) -> Spire {
        let half = |cells: u32| Fx::from_int(i64::from(cells.max(1)) * CELL) / 2;
        let walls = Walls::of(def);
        let known = SHAPES.iter().find(|s| def.name.eq_ignore_ascii_case(s.0));
        let height = walls.map(|w| w.height).or(known.map(|s| s.1)).unwrap_or(def.height as i64);
        Spire { index, foot, half: (half(def.footprint_x), half(def.footprint_z)), height: Fx::from_int(height), shape: known.map(|s| &s.2), walls }
    }

    fn holds(&self, p: FxVec3) -> bool {
        let up = p.y - self.foot.y;
        let (x, z) = ((p.x - self.foot.x).abs(), (p.z - self.foot.z).abs());
        if up >= self.height || x > self.half.0 || z > self.half.1 {
            return false;
        }
        if let Some(walls) = self.walls {
            return walls.holds(p.x - self.foot.x + self.half.0, up, p.z - self.foot.z + self.half.1);
        }
        if let Some(shape) = self.shape {
            let eighths = up.max(Fx::ZERO) * 8 / self.height;
            let k = (eighths.to_int() as usize).min(7);
            let part = eighths - Fx::from_int(k as i64);
            let between = |a: i64, b: i64| Fx::from_int(a) + Fx::from_int(b - a) * part;
            let (low, high) = (shape[k], shape[k + 1]);
            // (No further than the footprint down the map: a wall of blades is as thin as its own.)
            let within = |middle: Fx, reach: Fx| {
                let down = reach.min(self.half.1);
                if reach < Fx::ONE || down < Fx::ONE {
                    return false;
                }
                let (x, z) = ((p.x - self.foot.x - middle) / reach, z / down);
                x.abs() <= Fx::ONE && z <= Fx::ONE && x * x + z * z <= Fx::ONE
            };
            return within(between(low.0, high.0), between(low.1, high.1)) || within(Fx::ZERO, between(low.2, high.2).min(self.half.0));
        }
        let shoulder = self.height * SHOULDER / 100;
        let wide = if up <= shoulder { Fx::ONE } else { (self.height - up) / (self.height - shoulder) };
        let (x, z) = (x / self.half.0, z / self.half.1);
        x * x + z * z <= wide * wide
    }
}

/// The spires of a map, by how far east they stand. (Made from its features, which are in the
/// state the players' games compare.)
#[derive(Clone, Default)]
pub(crate) struct Spires {
    list: Vec<Spire>,
    /// Half the widest one's footprint.
    reach: Fx,
    /// Some of them are buildings.
    city: bool,
}

/// Whether shots stop at a feature: solid, not to be destroyed, hit by all that comes its way, and
/// standing up (a crater's rim is low and wide). Or a city's building.
fn stops_shots(def: &FeatureDef) -> bool {
    if Walls::of(def).is_some() {
        return true;
    }
    let wide = def.footprint_x.max(def.footprint_z) as f64 * CELL as f64;
    def.blocking && def.indestructible && def.hit_density >= 100.0 && def.height >= LEAST && def.height * 2.0 > wide && !GROWS.iter().any(|c| def.category.eq_ignore_ascii_case(c))
}

impl Spires {
    pub fn new(features: &[Feature], defs: &[FeatureDef]) -> Spires {
        let mut spires = Spires::default();
        for (index, f) in features.iter().enumerate() {
            spires.add(index, f, &defs[f.def]);
        }
        spires
    }

    /// Feature `index` was added.
    pub fn add(&mut self, index: usize, f: &Feature, def: &FeatureDef) {
        if !f.alive || !stops_shots(def) {
            return;
        }
        let spire = Spire::of(index as u32, f.pos, def);
        let at = self.list.partition_point(|s| (s.foot.x, s.index) < (spire.foot.x, spire.index));
        self.list.insert(at, spire);
        self.reach = self.reach.max(spire.half.0);
        self.city |= spire.walls.is_some();
    }

    /// The buildings standing within `round` of the way from `a` to `b` (a blast's place, twice, and how far it
    /// reaches), by their index: measured to the ground they stand on, out to its edges, and up to their height.
    pub fn buildings(&self, features: &[Feature], a: FxVec3, b: FxVec3, round: Fx) -> Vec<usize> {
        let mut out = Vec::new();
        if !self.city {
            return out;
        }
        let steps = ((b - a).length().to_int() / STEP + 1).max(1);
        let far = self.reach + round;
        let from = self.list.partition_point(|s| s.foot.x + far < a.x.min(b.x));
        for s in self.list[from..].iter().take_while(|s| s.foot.x - far <= a.x.max(b.x)) {
            let Some(walls) = s.walls else { continue };
            let reached = |p: FxVec3| {
                let past = |away: Fx, half: Fx| (away.abs() - half).max(Fx::ZERO);
                let (x, z) = (past(p.x - s.foot.x, s.half.0), past(p.z - s.foot.z, s.half.1));
                p.y - round < s.foot.y + Fx::from_int(walls.height) && x <= round && z <= round && x * x + z * z <= round * round
            };
            if features.get(s.index as usize).is_some_and(|f| f.alive) && (0..=steps).any(|k| reached(a + (b - a).scale(Fx::from_ratio(k, steps)))) {
                out.push(s.index as usize);
            }
        }
        out.sort_unstable();
        out
    }

    /// What `p` is inside of, by its feature's index: a plane flies between a tall building's walls, and the muzzle of
    /// a tank right before one may be in it. What is fired from there is not stopped by that one.
    pub fn around(&self, features: &[Feature], p: FxVec3) -> Option<u32> {
        let from = self.list.partition_point(|s| s.foot.x + self.reach < p.x);
        self.list[from..].iter().take_while(|s| s.foot.x - self.reach <= p.x)
            .find(|s| s.holds(p) && features.get(s.index as usize).is_some_and(|f| f.alive)).map(|s| s.index)
    }

    /// How far (0 to 1) along the way from `a` to `b` a shot meets a spire still standing, other than the one it was
    /// fired from `within`.
    pub fn entry(&self, features: &[Feature], a: FxVec3, b: FxVec3, within: Option<u32>) -> Option<Fx> {
        let (west, east) = (a.x.min(b.x), a.x.max(b.x));
        let from = self.list.partition_point(|s| s.foot.x + self.reach < west);
        let mut first: Option<Fx> = None;
        for s in self.list[from..].iter().take_while(|s| s.foot.x - self.reach <= east) {
            let clear = a.y.min(b.y) >= s.foot.y + s.height || a.z.max(b.z) < s.foot.z - s.half.1 || a.z.min(b.z) > s.foot.z + s.half.1;
            if clear || within == Some(s.index) || !features.get(s.index as usize).is_some_and(|f| f.alive) {
                continue;
            }
            let steps = ((b - a).length().to_int() / STEP + 1).max(1);
            let met = (0..=steps).map(|k| Fx::from_ratio(k, steps)).take_while(|&t| first.is_none_or(|f| t < f)).find(|&t| s.holds(a + (b - a).scale(t)));
            first = met.or(first);
        }
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spire(name: &str, footprint: (u32, u32), height: f64) -> Spire {
        let def = FeatureDef { name: name.into(), footprint_x: footprint.0, footprint_z: footprint.1, height, hit_density: 100.0, blocking: true, indestructible: true, ..Default::default() };
        Spire::of(0, FxVec3::from_ints(0, 0, 0), &def)
    }

    /// Crystal Maze's tallest spire but one: its painted top leans east, its 3D rock's crystals reach
    /// further than the painted ones half way up. Both stop shots, what neither shows does not, nor
    /// does the painted plate past its footprint, where units stand.
    #[test]
    fn a_spire_stops_shots_where_either_of_its_pictures_stands() {
        let s = spire("CrystalSpire07", (8, 7), 340.0);
        let holds = |x: i64, y: i64, z: i64| s.holds(FxVec3::from_ints(x, y, z));
        assert!(holds(0, 10, 0) && holds(-55, 0, 0));
        assert!(!holds(70, 0, 0) && !holds(0, 0, 60), "past its footprint");
        assert!(holds(0, 100, 0) && !holds(50, 100, 0), "narrower half way up");
        assert!(holds(18, 240, 0) && !holds(-18, 240, 0), "its top leans as painted");
        assert!(!holds(0, 300, 0), "over it");
    }

    /// Every shape is one a rock could have: wider at its foot than at its top, and high enough to
    /// stop a shot.
    #[test]
    fn the_shapes_known_are_rocks() {
        for (name, height, shape) in SHAPES {
            assert_eq!(*name, name.to_ascii_lowercase());
            assert!(*height as f64 >= LEAST, "{name}");
            assert!(shape.iter().all(|s| s.1 >= 0 && s.2 >= 0) && shape[0].1 > shape[8].1 && shape[0].2 > shape[8].2, "{name}: {shape:?}");
        }
    }
}
