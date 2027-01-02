//! A map's metal, set right on the finished land: no deposit beside another, none on a slope or by a cliff, each with
//! the ground a Moho mine takes.
//!
//! The deposits are laid first of all that stands on a map, and the forests and the weather go round them. Those of a field
//! lay as they fell, a third of them within two cells of another, and the weather made cliffs beside some. So each that
//! lies badly moves to the nearest ground that will do, once the map is painted ([`super::Laid::finish`]): its painting
//! knows nothing of its metal, so not a tile changes, and the repository, which keeps every map there was, grows by next
//! to nothing.

use std::collections::BTreeSet;

use super::field::Field;
use super::place::Placed;
use super::terrain::{self, Drive, Land, Sym};
use super::{Recipe, filmed};

/// How far apart the middles of two deposits lie at least (cells): a Moho mine on each, and a tank's way between them.
pub const APART: f32 = 10.0;
/// The steepest cell of the ground a Moho mine takes over a deposit, five by five (the game builds on 10), and of the
/// two cells round that.
pub const LEVEL: f32 = 6.0;
pub const CLIFF: f32 = 12.0;
/// On an islet too small for that: of the ground an extractor takes, three by three, and the cell round it.
const LEAST: f32 = 8.0;
/// How deep a deposit under the sea lies at least (ARM's underwater extractor stands 19 deep), and how deep one is taken
/// for the sea's at all (one on the land's may have its feet in the water).
const DEEP: f32 = 21.0;
const SEAS: f32 = 15.0;
/// A base's own metal lies within so many cells of its start, and what it builds first stands nearer in.
const BASE: f32 = 36.0;
const YARD: f32 = 14.0;
/// How far a deposit keeps from a vent, middle to middle (cells): a geothermal plant, a Moho mine and a way between.
const VENT: f32 = 8.0;

/// What a map's metal goes by until it is settled.
#[derive(Default)]
pub struct Metal {
    /// The cells that hold a deposit, and those that hold a vent (the first of each footprint).
    pub ores: Vec<bool>,
    pub vents: Vec<bool>,
    /// How far each cell lies from what features keep clear of: the tracks, the way between the bases.
    pub clear: Option<Field>,
}

/// The ground as a deposit is judged on it: how steep each cell is, its lowest corner and its highest.
pub struct Ground {
    w: usize,
    h: usize,
    steep: Vec<f32>,
    low: Vec<f32>,
    high: Vec<f32>,
    sea: f32,
}

impl Ground {
    /// (With `sym` a cell is as bad as the worse of it and its twin: both are judged by the corners' heights, which turn
    /// round a cell apart from what stands on the cells.)
    pub fn of(height: &Field, sea: f32, sym: Option<&Sym>) -> Ground {
        let (w, h) = (height.w, height.h);
        let corners = |i: usize| [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| height.at((i % w + dx).min(w - 1), (i / w + dz).min(h - 1)));
        let twins = |of: Vec<f32>, worse: fn(f32, f32) -> f32| match sym {
            Some(sym) => (0..of.len()).map(|i| worse(of[i], of[sym.twin_index(i)])).collect(),
            None => of,
        };
        let low = (0..w * h).map(|i| corners(i).into_iter().fold(f32::MAX, f32::min)).collect();
        let high = (0..w * h).map(|i| corners(i).into_iter().fold(f32::MIN, f32::max)).collect();
        Ground { w, h, steep: twins(height.ta_slope().data, f32::max), low: twins(low, f32::min), high: twins(high, f32::max), sea }
    }

    /// Whether a deposit there is the sea's.
    fn under_sea(&self, x: usize, z: usize) -> bool {
        self.sea - self.high[(z + 1) * self.w + x + 1] >= SEAS
    }

    /// The cells of a deposit's footprint at (x, z) and of the `round` about it, those off the map left out.
    fn cells(&self, x: usize, z: usize, round: usize) -> impl Iterator<Item = usize> {
        let (w, x0) = (self.w, x.saturating_sub(round));
        let x1 = (x + 3 + round).min(self.w);
        (z.saturating_sub(round)..(z + 3 + round).min(self.h)).flat_map(move |z| (x0..x1).map(move |x| z * w + x))
    }

    fn steepest(&self, x: usize, z: usize, round: usize) -> f32 {
        self.cells(x, z, round).fold(0.0, |m, i| m.max(self.steep[i]))
    }

    fn on_the_map(&self, x: usize, z: usize) -> bool {
        x >= 1 && z >= 1 && x + 5 <= self.w && z + 5 <= self.h
    }

    /// What is wrong with the ground of a deposit whose footprint (3 x 3) starts at (x, z), if anything is.
    pub fn fault(&self, x: usize, z: usize) -> Option<&'static str> {
        if !self.on_the_map(x, z) {
            return Some("at the map's edge");
        }
        let under_sea = self.under_sea(x, z);
        if under_sea && self.cells(x, z, 1).any(|i| self.sea - self.high[i] < DEEP) {
            return Some("in water too shallow");
        }
        if !under_sea && self.cells(x, z, 1).any(|i| self.low[i] <= self.sea) {
            return Some("in the water");
        }
        if self.steepest(x, z, 1) > LEVEL {
            return Some("on a slope");
        }
        (self.steepest(x, z, 3) > CLIFF).then_some("by a cliff")
    }

    /// Whether an extractor stands well over a deposit there at least, where the land is too small for a Moho mine.
    pub fn takes_an_extractor(&self, x: usize, z: usize) -> bool {
        self.on_the_map(x, z) && self.cells(x, z, 0).all(|i| self.low[i] > self.sea) && self.steepest(x, z, 0) <= LEAST && self.steepest(x, z, 1) <= CLIFF
    }
}

/// The tanks a deposit is to be reached by: the one every way is laid for, one at the very limits of TA's, and the
/// smallest there is.
const TANKS: [Drive; 3] = [terrain::TANK, Drive { foot: 3, ..terrain::LEAST }, terrain::LEAST];

/// Where each of them drives to from the bases, round what stands on the map and over the bare ground.
struct Ways {
    w: usize,
    h: usize,
    of: [[Vec<bool>; 2]; 3],
}

impl Ways {
    fn over(land: &Land, placed: &Placed) -> Ways {
        let (w, h) = (land.w, land.h);
        let void = |i: usize| land.void.get(i) == Some(&true);
        let closed = [(0..w * h).map(|i| void(i) || placed.blocked[i]).collect::<Vec<_>>(), (0..w * h).map(void).collect()];
        let of = TANKS.map(|tank| {
            [0, 1].map(|k| {
                let label = terrain::label_regions(w, h, &terrain::drivable_by(&land.height, land.sea, Some(&closed[k]), &tank)).0;
                let home: BTreeSet<u32> = land.starts.iter().map(|&s| label[terrain::foot_at(s, w, h)]).filter(|&l| l != u32::MAX).collect();
                label.iter().map(|l| home.contains(l)).collect()
            })
        });
        Ways { w, h, of }
    }

    /// Whether the way of tank `t` (`bare`: over the bare ground) comes by a deposit at (x, z), as near as a builder works
    /// from.
    fn by(&self, t: usize, bare: usize, x: usize, z: usize) -> bool {
        (z.saturating_sub(4)..(z + 6).min(self.h)).any(|zz| (x.saturating_sub(4)..(x + 6).min(self.w)).any(|xx| self.of[t][bare][zz * self.w + xx]))
    }

    /// Whether what stands on the map keeps any of them from it.
    fn shut_in(&self, x: usize, z: usize) -> bool {
        (0..3).any(|t| self.by(t, 1, x, z) && !self.by(t, 0, x, z))
    }
}

/// What came of a map's metal ([`settle`]), its twins counted too.
#[derive(Debug, Default, PartialEq)]
pub struct Settled {
    pub moved: usize,
    pub farthest: f32,
    pub left_out: usize,
}

/// The middle of a deposit whose footprint starts at (x, z).
pub fn middle(x: usize, z: usize) -> (f32, f32) {
    (x as f32 + 1.5, z as f32 + 1.5)
}

fn far(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Moves each deposit that lies beside another, on a slope or by a cliff to the nearest ground that will do: a base's
/// own within that base's reach, another's clear of the bases, both on the same land (or in the same water) and as well
/// reached by the bases' tanks as before, off the tracks and the vents. What small things stand there (`small` tells the
/// kinds) go.
/// One whose land has no such ground, an islet's, is left out. On a symmetric map each goes with its twin.
pub fn settle(r: &Recipe, land: &Land, placed: &mut Placed, small: &[bool], metal: &mut Metal) -> Settled {
    let (w, h, sym) = (land.w, land.h, land.sym);
    let ground = Ground::of(&land.height, land.sea, sym.on.then_some(&sym));
    let turned = |x: usize, z: usize| (w - 3 - x, h - 3 - z);
    let pair = |x: usize, z: usize| std::iter::once((x, z)).chain(sym.on.then(|| turned(x, z)));
    // The deposits of the first half, each with its start, if it is a base's.
    let base = |m: (f32, f32)| {
        let near = land.starts.iter().map(|&s| far(m, s)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        near.unwrap_or((0, f32::MAX))
    };
    let mut ores: Vec<(usize, usize)> = (0..w * h).filter(|&i| metal.ores[i]).map(|i| (i % w, i / w)).filter(|&(x, z)| sym.first(middle(x, z).0, middle(x, z).1)).collect();
    let everywhere: Vec<(f32, f32)> = ores.iter().flat_map(|&(x, z)| pair(x, z)).map(|(x, z)| middle(x, z)).collect();
    // (A base's first; then those with the fewest beside them, so that as few as can be move.)
    let crowd = |&(x, z): &(usize, usize)| everywhere.iter().filter(|&&o| far(o, middle(x, z)) < APART).count();
    ores.sort_by_cached_key(|o| (base(middle(o.0, o.1)).1 >= BASE, crowd(o), o.1, o.0));
    let mut kept: Vec<(f32, f32)> = Vec::new();
    let clear_of = |kept: &[(f32, f32)], x: usize, z: usize| {
        let m = middle(x, z);
        kept.iter().all(|&k| far(k, m) >= APART) && (!sym.on || far(m, middle(turned(x, z).0, turned(x, z).1)) >= APART)
    };
    let mut left = Vec::new();
    let mut cramped = 0;
    for &(x, z) in &ores {
        if ground.fault(x, z).is_none() && clear_of(&kept, x, z) {
            kept.extend(pair(x, z).map(|(x, z)| middle(x, z)));
        } else {
            left.push((x, z));
        }
    }
    // Each stretch of land and of water, and where a tank gets to round what stands on the map: from a base, and on an
    // island, from where it was set down.
    let ways = Ways::over(land, placed);
    let void = |i: usize| land.void.get(i) == Some(&true) || land.gantry.get(i) == Some(&true) || land.road.get(i) == Some(&true);
    let closed: Vec<bool> = (0..w * h).map(|i| land.void.get(i) == Some(&true) || placed.blocked[i]).collect();
    let driven = terrain::label_regions(w, h, &terrain::drivable_by(&land.height, land.sea, Some(&closed), &terrain::TANK)).0;
    let [dry, wet] = [false, true].map(|sea| terrain::label_regions(w, h, &land.height.data.iter().enumerate().map(|(i, &v)| (v < land.sea) == sea && land.void.get(i) != Some(&true)).collect::<Vec<_>>()).0);
    // (Its middle's; or of a deposit at the water's edge, the land it reaches.)
    let stretch = |x: usize, z: usize| {
        let label = if ground.under_sea(x, z) { &wet } else { &dry };
        let round = (0..25usize).map(|k| (k.abs_diff(12), (z + k / 5).saturating_sub(1).min(h - 1) * w + (x + k % 5).saturating_sub(1).min(w - 1)));
        round.filter(|&(_, i)| label[i] != u32::MAX).min().map(|(_, i)| label[i])
    };
    let reached = |x: usize, z: usize| -> BTreeSet<u32> {
        let round = (z.saturating_sub(4)..(z + 6).min(h)).flat_map(|zz| (x.saturating_sub(4)..(x + 6).min(w)).map(move |xx| zz * w + xx));
        round.map(|i| driven[i]).filter(|&l| l != u32::MAX).collect()
    };
    // (Corals and weed are no hindrance to a ship, but one to a deposit.)
    let mut reef = vec![false; w * h];
    for i in 0..w * h {
        let name = placed.names.get(placed.cells[i] as usize);
        if let Some(&(_, fw, fz)) = name.and_then(|n| r.kit.reef.iter().find(|k| k.0.eq_ignore_ascii_case(n))) {
            (0..fw * fz).map(|k| ((i % w + k % fw).min(w - 1), (i / w + k / fw).min(h - 1))).for_each(|(x, z)| reef[z * w + x] = true);
        }
    }
    let side = r.kit.vent_size.max(1) as f32 * 0.5;
    let vents: Vec<(f32, f32)> = (0..w * h).filter(|&i| metal.vents[i]).map(|i| ((i % w) as f32 + side, (i / w) as f32 + side)).collect();
    let staged: Vec<(f32, f32, f32)> = placed.squares.iter().chain(filmed::places(r.name)).map(|&(x, z, r)| (x, z, r + 3.0)).collect();
    let stands = |placed: &Placed, i: usize| small.get(placed.cells[i] as usize) == Some(&true);
    let mut round: Vec<(i64, i64)> = (-64..=64i64).flat_map(|dz| (-64..=64i64).map(move |dx| (dx, dz))).filter(|d| d.0 * d.0 + d.1 * d.1 <= 64 * 64).collect();
    round.sort_by_key(|d| (d.0 * d.0 + d.1 * d.1, d.1, d.0));
    let mut out = Settled::default();
    let many = if sym.on { 2 } else { 1 };
    for (x0, z0) in left {
        let from = middle(x0, z0);
        let (start, off) = base(from);
        let before = reached(x0, z0);
        // (Which tanks drive there, or to its twin: a tank's footprint turns with a deposit's, the way it stands by it does not.)
        let driven_to = [0, 1, 2].map(|t| pair(x0, z0).any(|(x, z)| ways.by(t, 0, x, z)));
        // How good a place is: how far off, how level, how much goes for it; none where it will not do. (Nothing staged
        // stands there, but in the last resort.)
        let worth = |placed: &Placed, x: usize, z: usize, asked: Asked| -> Option<f32> {
            let m = middle(x, z);
            let (s, d) = base(m);
            let at_home = if off < BASE { s == start && (YARD..BASE - 2.0).contains(&d) } else { d >= off.min(BASE + 2.0) };
            let good = if asked == Asked::Least { ground.takes_an_extractor(x, z) } else { ground.fault(x, z).is_none() };
            if !at_home || sym.on && !sym.first(m.0, m.1) || !good || ground.under_sea(x, z) != ground.under_sea(x0, z0) || stretch(x, z) != stretch(x0, z0) {
                return None;
            }
            if !clear_of(&kept, x, z) || vents.iter().any(|&v| far(v, m) < VENT) || asked != Asked::Far && staged.iter().any(|&(sx, sz, r)| far((sx, sz), m) < r) {
                return None;
            }
            let mut trees = 0;
            for (x, z) in pair(x, z) {
                for i in (z - 1..z + 4).flat_map(|zz| (x - 1..x + 4).map(move |xx| zz * w + xx)) {
                    let middle = (x..x + 3).contains(&(i % w)) && (z..z + 3).contains(&(i / w));
                    if void(i) || reef[i] || placed.blocked[i] && !stands(placed, i) || middle && metal.clear.as_ref().is_some_and(|c| c.data[i] < 2.6) {
                        return None;
                    }
                    trees += stands(placed, i) as usize;
                }
            }
            if !ground.under_sea(x, z) {
                let shut = |(x, z): (usize, usize)| ways.shut_in(x, z) || (0..3).any(|t| driven_to[t] && !ways.by(t, 0, x, z));
                if pair(x, z).any(shut) || driven_to == [false; 3] && !before.is_empty() && reached(x, z).is_disjoint(&before) {
                    return None;
                }
            }
            Some(far(m, from) + 1.5 * ground.steepest(x, z, 1) + 0.4 * trees as f32)
        };
        let mut best: Option<(f32, usize, usize)> = None;
        for (asked, most) in [(Asked::Near, 40.0), (Asked::Least, 24.0), (Asked::Far, 64.0)] {
            for &(dx, dz) in &round {
                let d = ((dx * dx + dz * dz) as f32).sqrt();
                if d > most || best.is_some_and(|b| b.0 <= d) {
                    break;
                }
                let (x, z) = (x0 as i64 + dx, z0 as i64 + dz);
                if x < 1 || z < 1 || x + 5 > w as i64 || z + 5 > h as i64 {
                    continue;
                }
                let (x, z) = (x as usize, z as usize);
                if let Some(v) = worth(placed, x, z, asked)
                    && best.is_none_or(|b| v < b.0)
                {
                    best = Some((v, x, z));
                }
            }
            if best.is_some() {
                cramped += if asked == Asked::Least { many } else { 0 };
                break;
            }
        }
        for (k, (x, z)) in pair(x0, z0).enumerate() {
            let i = z * w + x;
            let slot = std::mem::replace(&mut placed.cells[i], 0xFFFF);
            metal.ores[i] = false;
            let Some((_, nx, nz)) = best else {
                placed.count -= 1;
                continue;
            };
            let (nx, nz) = if k == 0 { (nx, nz) } else { turned(nx, nz) };
            for i in (nz - 1..nz + 4).flat_map(|zz| (nx - 1..nx + 4).map(move |xx| zz * w + xx)) {
                if stands(placed, i) {
                    placed.cells[i] = 0xFFFF;
                    placed.blocked[i] = false;
                    placed.count -= 1;
                }
            }
            placed.cells[nz * w + nx] = slot;
            metal.ores[nz * w + nx] = true;
        }
        match best {
            Some((_, x, z)) => {
                kept.extend(pair(x, z).map(|(x, z)| middle(x, z)));
                out.moved += many;
                out.farthest = out.farthest.max(far(from, middle(x, z)));
            }
            None => {
                eprintln!("  no ground for the deposit at ({x0}, {z0}), {}", ground.fault(x0, z0).unwrap_or("beside another"));
                out.left_out += many;
            }
        }
    }
    if cramped > 0 {
        eprintln!("  {cramped} deposits on ground that takes an extractor, and no Moho mine");
    }
    out
}

/// What is asked of a deposit's new ground: all of it near by; or what an extractor takes; or all of it as far off as it is.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Near,
    Least,
    Far,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A land of 120 by 120 cells, a cliff down its middle (unless `sym`, where it goes round the middle), the recipe of
    /// Mossvale for its kit, and deposits at `ores`.
    fn land(ores: &[(usize, usize)], sym: bool) -> (Recipe, Land, Placed, Metal) {
        let r = super::super::recipe("mossvale").unwrap();
        let n = 120;
        let mut land = Land::level(n, n);
        land.sea = 10.0;
        land.starts = if sym { vec![(20.0, 60.0), (99.0, 59.0)] } else { vec![(15.0, 15.0)] };
        if sym {
            land.sym = Sym::halves(n, n, std::f32::consts::PI);
        }
        let high = |x: usize| if sym { (50..70).contains(&x) } else { x >= 60 };
        land.height = Field::from_fn(n, n, |x, _| if high(x) { 90.0 } else { 40.0 });
        let mut placed = Placed::none(n, n);
        placed.names = vec!["Metal".into(), "Tree".into()];
        let mut metal = Metal { ores: vec![false; n * n], vents: vec![false; n * n], clear: None };
        for &(x, z) in ores {
            placed.cells[z * n + x] = 0;
            metal.ores[z * n + x] = true;
            placed.count += 1;
        }
        (r, land, placed, metal)
    }

    fn places(placed: &Placed, w: usize) -> Vec<(usize, usize)> {
        (0..placed.cells.len()).filter(|&i| placed.cells[i] == 0).map(|i| (i % w, i / w)).collect()
    }

    fn faults(land: &Land, at: &[(usize, usize)]) -> Vec<String> {
        let ground = Ground::of(&land.height, land.sea, land.sym.on.then_some(&land.sym));
        let mut out: Vec<String> = at.iter().filter_map(|&(x, z)| ground.fault(x, z).map(|f| format!("({x}, {z}) {f}"))).collect();
        for (k, &a) in at.iter().enumerate() {
            out.extend(at[..k].iter().filter(|&&b| far(middle(a.0, a.1), middle(b.0, b.1)) < APART).map(|b| format!("{a:?} beside {b:?}")));
        }
        out
    }

    #[test]
    fn deposits_side_by_side_part_and_leave_the_cliff() {
        // Three in a row far from the base, one on the edge of the cliff and one at its foot; a wood stands east of them.
        let laid = [(20, 80), (23, 80), (26, 81), (58, 40), (55, 100)];
        let (r, land, mut placed, mut metal) = land(&laid, false);
        for i in (0..placed.cells.len()).filter(|&i| (30..36).contains(&(i % 120)) && (70..95).contains(&(i / 120))) {
            placed.cells[i] = 1;
            placed.blocked[i] = true;
            placed.count += 1;
        }
        assert_eq!(faults(&land, &laid).len(), 5, "{:?}", faults(&land, &laid));
        let settled = settle(&r, &land, &mut placed, &[false, true], &mut metal);
        let at = places(&placed, 120);
        assert!(faults(&land, &at).is_empty(), "{:?}", faults(&land, &at));
        assert_eq!((at.len(), settled.moved, settled.left_out), (5, 4, 0), "{at:?}");
        assert!(settled.farthest < 16.0, "{settled:?}");
        assert!(at.iter().all(|&(x, z)| metal.ores[z * 120 + x]) && metal.ores.iter().filter(|&&o| o).count() == 5);
        // (Nothing stands on a Moho mine's ground over any of them.)
        assert!(at.iter().all(|&(x, z)| (z - 1..z + 4).all(|zz| (x - 1..x + 4).all(|xx| !placed.blocked[zz * 120 + xx]))));
        assert_eq!(placed.count, placed.cells.iter().filter(|&&c| c != 0xFFFF).count());
        assert_eq!(settle(&r, &land, &mut placed, &[false, true], &mut metal), Settled::default(), "once settled they stay");
    }

    #[test]
    fn a_bases_deposits_stay_its_own() {
        let laid = [(30, 15), (33, 15), (15, 34)];
        let (r, land, mut placed, mut metal) = land(&laid, false);
        settle(&r, &land, &mut placed, &[], &mut metal);
        let at = places(&placed, 120);
        assert!(faults(&land, &at).is_empty(), "{:?}", faults(&land, &at));
        for &(x, z) in &at {
            let d = far(middle(x, z), land.starts[0]);
            assert!((YARD..BASE).contains(&d), "({x}, {z}) is {d} cells from its base");
        }
        assert_eq!(at.len(), 3);
    }

    #[test]
    fn twins_move_together() {
        let turned = |(x, z): (usize, usize)| (117 - x, 117 - z);
        let first = [(26, 100), (28, 103), (47, 30), (44, 62)];
        let laid: Vec<(usize, usize)> = first.iter().copied().chain(first.iter().map(|&o| turned(o))).collect();
        let (r, land, mut placed, mut metal) = land(&laid, true);
        let settled = settle(&r, &land, &mut placed, &[], &mut metal);
        let at = places(&placed, 120);
        assert!(faults(&land, &at).is_empty(), "{:?}", faults(&land, &at));
        assert_eq!((at.len(), settled.left_out), (8, 0), "{at:?}");
        assert!(settled.moved >= 4 && settled.moved.is_multiple_of(2), "{settled:?}");
        assert!(at.iter().all(|&o| at.contains(&turned(o))), "{at:?}");
    }

    /// What settling does to every map (`TA_MAPS=a,b` for some), without painting any:
    /// `cargo test --release -p ta_tools how_the_metal_settles -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn how_the_metal_settles() {
        use rayon::prelude::*;
        let only = std::env::var("TA_MAPS").unwrap_or_default().to_lowercase();
        let lines: Vec<String> = super::super::IDS
            .par_iter()
            .map(|id| super::super::recipe(id).unwrap())
            .filter(|r| only.is_empty() || only.split(',').any(|n| n.trim() == r.name.to_lowercase()))
            .map(|r| {
                let mut laid = super::super::lay(&r).unwrap();
                let before = laid.metal.ores.clone();
                let settled = laid.finish(&r);
                let (land, ores) = (&laid.land, &laid.metal.ores);
                let ground = Ground::of(&land.height, land.sea, land.sym.on.then_some(&land.sym));
                let at = |ores: &[bool]| -> Vec<(usize, usize)> { (0..ores.len()).filter(|&i| ores[i]).map(|i| (i % land.w, i / land.w)).collect() };
                let (was, is) = (at(&before), at(ores));
                let mut why = std::collections::BTreeMap::<&str, usize>::new();
                for &(x, z) in &was {
                    let beside = was.iter().any(|&o| o != (x, z) && far(middle(o.0, o.1), middle(x, z)) < APART);
                    *why.entry(ground.fault(x, z).unwrap_or(if beside { "beside another" } else { "well" })).or_default() += 1;
                }
                let cramped = is.iter().filter(|&&(x, z)| ground.fault(x, z).is_some()).count();
                let bad = is.iter().filter(|&&(x, z)| ground.fault(x, z).is_some() && !ground.takes_an_extractor(x, z)).count();
                let ways = Ways::over(land, &laid.placed);
                let shut: Vec<_> = is.iter().filter(|&&(x, z)| !ground.under_sea(x, z) && ways.shut_in(x, z)).map(|&o| (o, if was.contains(&o) { "as laid" } else { "moved there" })).collect();
                format!("{:24} {} deposits, {} now ({cramped} cramped, {bad} on no ground at all, shut in {shut:?}); {settled:?}; as laid: {why:?}", r.name, was.len(), is.len())
            })
            .collect();
        println!("{}", lines.join("\n"));
    }

    /// The maps there are, as they ship: no deposit beside another, none on a slope or by a cliff.
    #[test]
    fn the_built_in_maps_metal_lies_well() {
        let mut wrong = Vec::new();
        for id in super::super::IDS {
            let r = super::super::recipe(id).unwrap();
            let map = ta_formats::tnt::TntMap::parse(&std::fs::read(super::super::qa::maps_dir().join(format!("{}.tnt", r.name))).unwrap()).unwrap();
            let (w, h) = (map.width as usize, map.height as usize);
            let height = Field::from_fn(w, h, |x, z| map.heights[z * w + x] as f32);
            let sym = terrain::build(&r.shape).sym;
            let ground = Ground::of(&height, map.sea_level as f32, sym.on.then_some(&sym));
            let ore: Vec<bool> = map.feature_names.iter().map(|n| super::super::holds_metal(&r, n)).collect();
            let at: Vec<(usize, usize)> = (0..w * h).filter(|&i| ore.get(map.features[i] as usize) == Some(&true)).map(|i| (i % w, i / w)).collect();
            assert!(at.len() >= 8 || r.kit.metal.is_empty(), "{}: {} deposits", r.name, at.len());
            let mut cramped = 0;
            for (k, &(x, z)) in at.iter().enumerate() {
                if let Some(f) = ground.fault(x, z) {
                    // (A few on islets, where no Moho mine has the room.)
                    cramped += 1;
                    if !ground.takes_an_extractor(x, z) || cramped * 20 > at.len() {
                        wrong.push(format!("{}: the deposit at ({x}, {z}) lies {f}", r.name));
                    }
                }
                wrong.extend(at[..k].iter().filter(|&&(a, b)| far(middle(a, b), middle(x, z)) < APART).map(|o| format!("{}: the deposits at ({x}, {z}) and {o:?} lie side by side", r.name)));
            }
        }
        assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
    }
}
