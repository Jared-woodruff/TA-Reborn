//! Ways out of a base. The lane every building keeps round it (`SkirmishAi::lane_free`) lets by what
//! is three cells wide, as long as there is ground beside it to go on: a power plant put into the
//! gap between a factory and a cliff, or a factory across a valley, shut in what stood behind it
//! all the same. And a mod's units may be wider than the lane: TA: Escalation's heavier tanks are
//! four and five cells across, its experimentals up to thirteen, and bases built to that lane shut
//! them in behind their own power plants, extractors and metal makers. A lane as wide as the widest
//! of them would spread a base over several times the ground, for units most of it never sees. So
//! buildings stand as near each other as ever, and a site is asked besides whether a building there
//! would shut in anything of ours: a unit where it stands, or what a factory makes (or will, once
//! built) in front of its yard. And a factory goes only where all it makes gets away from it.
//!
//! What a unit stands on is told by its north-west cell here (its place); the places of a stretch of
//! the map are a number a row, a bit a place, so that which of them lead to which is found for a
//! whole base at once.

use std::cell::RefCell;

use ta_ai_api::world::{MoveSpec, Occupant, Region, World};
use ta_ai_api::{Battle, FxVec3, Locomotion, Unit, UnitType};

use super::info::{Role, TypeInfo};
use super::map::region_at;
use super::{Plan, SkirmishAi, Survey, fx};

/// A footprint on the ground: its north-west cell and the cell past its south-east one.
pub(crate) type Bounds = (i32, i32, i32, i32);

/// How far (cells) from a site, past where a unit would touch the building, a way round it is looked
/// for first: most are that near.
const ROUND: i32 = 12;
/// How far (cells) round a site what it may shut off is looked at, and round a place what it leads to.
const OUT: i32 = 40;
/// So many places a unit gets to are the open (a square of 45 cells a side); and so many looks at
/// where a place leads, each [`OUT`] cells on, are the most.
const OPEN: u32 = 2000;
const FOLLOWED: usize = 8;
/// Sites a search asks this of at most, before it gives up (each costs some microseconds, and a
/// search tries thousands of places).
const TRIES: usize = 48;

/// One search for a site, as far as our units' ways go ([`SkirmishAi::leaves_ways`]).
pub(crate) struct Search {
    /// How what has to get out from there moves, once the building stands: all a factory makes, or
    /// the one itself that walks off. And the ground found to lead it nowhere, not looked over again.
    out: Vec<(MoveSpec, Vec<Window>)>,
    /// Whether it stays there. (What walks off shuts nothing in, nor stands in its own way.)
    stays: bool,
    /// Sites it may still look over.
    tries: usize,
}

impl Search {
    /// Whether the search has looked over as many sites as it may.
    pub(crate) fn spent(&self) -> bool {
        self.tries == 0
    }
}

/// Our side's units on the ground, and what they need of it.
#[derive(Default)]
pub(crate) struct Ways {
    /// Our side's unit types (a flag a type).
    tree: Vec<bool>,
    /// How they move, one class or another (each of its own footprint, slope and depth); and each
    /// unit type's class (none for what does not go on the ground, or not for our side), and as one a
    /// factory has to let out.
    classes: Vec<MoveSpec>,
    class_of: Vec<Option<usize>>,
    let_out: Vec<Option<usize>>,
    /// What stands or is to stand in the way besides what the map shows
    /// ([`SkirmishAi::note_ground`]).
    taken: Vec<Bounds>,
    /// The places that must lead out into the open, a class each: where our units stand, and where
    /// our factories send theirs out.
    held: Vec<(usize, (i32, i32))>,
    ground: RefCell<Ground>,
}

/// The ground, a bit a cell, 64 cells a word, as far as it has been read: where each class can stand
/// (its footprint's anchor; it never changes), how many places its regions have (`Ways::extent`), and
/// the cells nothing stands on (as of this think).
#[derive(Default)]
struct Ground {
    land: Vec<(MoveSpec, Vec<Option<Box<[u64]>>>)>,
    regions: Vec<(MoveSpec, Region, u32)>,
    free: Vec<Option<u64>>,
}

impl Clone for Ways {
    /// (A copy reads the ground again.)
    fn clone(&self) -> Ways {
        Ways { tree: self.tree.clone(), classes: self.classes.clone(), class_of: self.class_of.clone(), let_out: self.let_out.clone(), taken: self.taken.clone(), held: self.held.clone(), ground: Default::default() }
    }
}

/// How many cells across a class's units are, the longer way.
fn across(spec: &MoveSpec) -> i32 {
    spec.footprint.0.max(spec.footprint.1) as i32
}

/// 128 cells of a row from `x` on, the first in the lowest bit; off the map's edges none.
fn stretch(word: impl Fn(usize) -> u64, x: i32) -> u128 {
    let word = |k: i32| usize::try_from(k).map_or(0, |k| u128::from(word(k)));
    let (k, s) = (x.div_euclid(64), x.rem_euclid(64));
    let two = word(k) | word(k + 1) << 64;
    if s == 0 { two } else { two >> s | word(k + 2) << (128 - s) }
}

impl Ways {
    /// Of our side's unit types (`tree`, a flag a type), those that fight or build on the ground; and
    /// where some of them cannot get at the enemy by themselves (`crosses`, likewise), the hovercraft
    /// that carry them there ([`SkirmishAi::pick_transport`]). A factory keeps its front clear for one
    /// where no aircraft of ours does that: with TA's, hovercraft are seldom made. (No other transport:
    /// what one on the ground carries gets off it, and ships have the water to themselves.)
    pub(crate) fn of_side(sim: &Battle, info: &[TypeInfo], tree: Vec<bool>, crosses: &[bool]) -> Ways {
        let on_ground = |i: &TypeInfo| matches!(i.kind, Locomotion::Ground | Locomotion::Hover);
        let stranded: Vec<usize> = (0..info.len()).filter(|&t| tree[t] && !crosses[t] && info[t].role == Role::Combat && on_ground(&info[t])).collect();
        let carries = |t: usize, kind: Locomotion| info[t].transport > 0 && info[t].kind == kind && stranded.iter().any(|&c| sim.types.get(t).can_carry(sim.types.get(c)));
        let works = |i: &TypeInfo| matches!(i.role, Role::Combat | Role::AntiAirUnit | Role::Builder) && on_ground(i);
        let by_air = (0..info.len()).any(|t| tree[t] && carries(t, Locomotion::Air));
        let mut classes: Vec<MoveSpec> = Vec::new();
        let class_of: Vec<Option<usize>> = info
            .iter()
            .enumerate()
            .map(|(t, i)| {
                let spec = i.spec.filter(|_| tree[t] && (works(i) || crosses[t] && carries(t, Locomotion::Hover)))?;
                Some(classes.iter().position(|c| *c == spec).unwrap_or_else(|| {
                    classes.push(spec);
                    classes.len() - 1
                }))
            })
            .collect();
        let let_out = class_of.iter().zip(info).map(|(&class, i)| class.filter(|_| works(i) || !by_air)).collect();
        Ways { tree, classes, class_of, let_out, ..Default::default() }
    }

    /// The same once more, the enemy being somewhere else than was thought.
    pub(crate) fn replan(&mut self, sim: &Battle, info: &[TypeInfo], crosses: &[bool]) {
        let ways = Ways::of_side(sim, info, std::mem::take(&mut self.tree), crosses);
        if ways.class_of == self.class_of && ways.let_out == self.let_out {
            self.tree = ways.tree;
        } else {
            *self = ways;
        }
    }

    /// The classes of what a factory makes, and has to let out.
    fn made_by<'a>(&'a self, factory: &'a UnitType) -> impl Iterator<Item = usize> + 'a {
        (0..self.classes.len()).filter(|&class| factory.ai_build_options.iter().any(|&o| self.let_out.get(o) == Some(&Some(class))))
    }

    /// The cells nothing stands on of a stretch of the map 128 cells across at most.
    fn window(&self, world: &World, (x0, z0, x1, z1): Bounds) -> Window {
        let (width, height) = (world.width as i32, world.height as i32);
        let words = (width as usize).div_ceil(64);
        let ground = &mut *self.ground.borrow_mut();
        ground.free.resize(words * height as usize, None);
        let shown = !0u128 >> (128 - (x1 - x0).clamp(1, 128));
        let rows = (z0..z1)
            .map(|z| {
                if z < 0 || z >= height {
                    return 0;
                }
                let row = &mut ground.free[z as usize * words..][..words];
                for k in x0.max(0) / 64..=(x1 - 1).min(width - 1) / 64 {
                    row[k as usize].get_or_insert_with(|| {
                        let cells = k * 64..(k * 64 + 64).min(width);
                        cells.rev().fold(0, |bits, x| bits << 1 | u64::from(matches!(world.occupant(x, z), Occupant::Free)))
                    });
                }
                stretch(|k| row.get(k).copied().flatten().unwrap_or(0), x0) & shown
            })
            .collect();
        let mut window = Window { x: x0, z: z0, rows };
        for &t in &self.taken {
            window.close(t);
        }
        window
    }

    /// The places of a window whose ground a unit of the class could stand on, were nothing on it.
    fn bare(&self, world: &World, spec: &MoveSpec, x: i32, z: i32, rows: usize) -> Window {
        let (ax, az) = (x + spec.footprint.0 as i32 / 2, z + spec.footprint.1 as i32 / 2);
        let known = &mut self.ground.borrow_mut().land;
        let k = known.iter().position(|(c, _)| c == spec).unwrap_or_else(|| {
            known.push((*spec, vec![None; world.height as usize]));
            known.len() - 1
        });
        let land = &mut known[k].1;
        let rows = (az..az + rows as i32)
            .map(|az| {
                let Some(row) = usize::try_from(az).ok().and_then(|az| land.get_mut(az)) else { return 0 };
                let row = row.get_or_insert_with(|| {
                    let mut regions: Vec<Region> = Vec::new();
                    world.component_row(spec, az, &mut regions);
                    regions.chunks(64).map(|c| c.iter().rev().fold(0, |bits, &r| bits << 1 | u64::from(r != 0))).collect()
                });
                stretch(|k| row.get(k).copied().unwrap_or(0), ax)
            })
            .collect();
        Window { x, z, rows }
    }

    /// How many places a region of the class's has, whatever stands on it (none for no region at
    /// all): twice [`OPEN`] stands for all above.
    fn extent(&self, world: &World, spec: &MoveSpec, region: Region) -> u32 {
        if region == 0 {
            return 0;
        }
        let known = &mut self.ground.borrow_mut().regions;
        if let Some(&(.., places)) = known.iter().find(|(c, r, _)| c == spec && *r == region) {
            return places;
        }
        let (mut places, mut row) = (0, Vec::new());
        for z in 0..world.height as i32 {
            row.clear();
            world.component_row(spec, z, &mut row);
            places += row.iter().filter(|&&r| r == region).count() as u32;
            if places >= 2 * OPEN {
                break;
            }
        }
        let places = places.min(2 * OPEN);
        known.push((*spec, region, places));
        places
    }

    /// The places of `free` a unit of the class can stand on.
    fn places(&self, world: &World, spec: &MoveSpec, free: &Window) -> Window {
        let mut places = self.bare(world, spec, free.x, free.z, free.rows.len());
        let room = free.room(spec.footprint);
        for (place, room) in places.rows.iter_mut().zip(room.rows) {
            *place &= room;
        }
        places
    }
}

/// A stretch of the map, a number a row: a bit for each of 128 cells from `x` on.
pub(crate) struct Window {
    x: i32,
    z: i32,
    rows: Vec<u128>,
}

impl Window {
    /// Shuts the cells from (`x0`, `z0`) up to (`x1`, `z1`).
    fn close(&mut self, (x0, z0, x1, z1): Bounds) {
        let (a, b) = ((x0 - self.x).clamp(0, 128), (x1 - self.x).clamp(0, 128));
        if a >= b {
            return;
        }
        let shut = (!0u128 >> (128 - (b - a))) << a;
        let (top, bottom) = ((z0 - self.z).max(0) as usize, (z1 - self.z).max(0) as usize);
        for row in self.rows.iter_mut().take(bottom).skip(top) {
            *row &= !shut;
        }
    }

    /// The cells from which as many cells as the footprint holds, east and south, are open.
    fn room(&self, fp: (u32, u32)) -> Window {
        // (Doubling: open for one cell, for two, for four, and then for as many as there are.)
        let steps = |cells: u32| {
            let mut have = 1;
            std::iter::from_fn(move || {
                let step = have.min(cells - have);
                have += step;
                (step > 0).then_some(step)
            })
        };
        let mut rows = self.rows.clone();
        for step in steps(fp.0) {
            for row in &mut rows {
                *row &= *row >> step;
            }
        }
        for step in steps(fp.1) {
            for z in 0..rows.len() {
                rows[z] &= rows.get(z + step as usize).copied().unwrap_or(0);
            }
        }
        Window { x: self.x, z: self.z, rows }
    }

    fn open(&self, (x, z): (i32, i32)) -> bool {
        let (c, r) = (x - self.x, z - self.z);
        (0..128).contains(&c) && usize::try_from(r).ok().and_then(|r| self.rows.get(r)).is_some_and(|row| row >> c & 1 == 1)
    }

    /// The open places that lead to `from`, from one to the next beside it (no corner is cut).
    fn led_to(&self, from: (i32, i32)) -> Window {
        let mut got = vec![0u128; self.rows.len()];
        if self.open(from) {
            got[(from.1 - self.z) as usize] = 1 << (from.0 - self.x);
            let last = got.len() - 1;
            let mut more = true;
            while std::mem::take(&mut more) {
                for z in (0..=last).chain((0..last).rev()) {
                    let beside = got[z] | if z > 0 { got[z - 1] } else { 0 } | if z < last { got[z + 1] } else { 0 };
                    let here = along(self.rows[z], beside & self.rows[z]);
                    more |= here != got[z];
                    got[z] = here;
                }
            }
        }
        Window { x: self.x, z: self.z, rows: got }
    }

    /// The open places of a ring (its places in turn), one for each stretch of them: its first, and
    /// any where all are open.
    fn starts(&self, ring: &[(i32, i32)]) -> Vec<(i32, i32)> {
        let before = |k: usize| ring[(k + ring.len() - 1) % ring.len()];
        let starts: Vec<(i32, i32)> = ring.iter().enumerate().filter(|&(k, &p)| self.open(p) && !self.open(before(k))).map(|(_, &p)| p).collect();
        if starts.is_empty() { ring.first().copied().filter(|&p| self.open(p)).into_iter().collect() } else { starts }
    }

    /// Whether anything open lies on the edge of the square from (`x0`, `z0`) up to (`x1`, `z1`).
    fn on_edge(&self, (x0, z0, x1, z1): Bounds) -> bool {
        (x0..x1).any(|x| self.open((x, z0)) || self.open((x, z1 - 1))) || (z0..z1).any(|z| self.open((x0, z)) || self.open((x1 - 1, z)))
    }

    /// How many open places it has that none of `others` has.
    fn count_besides(&self, others: &[Window]) -> u32 {
        let there = |o: &Window, z: i32| {
            let row = usize::try_from(z - o.z).ok().and_then(|r| o.rows.get(r)).copied().unwrap_or(0);
            let east = self.x - o.x;
            (if east < 0 { row.checked_shl(-east as u32) } else { row.checked_shr(east as u32) }).unwrap_or(0)
        };
        (self.z..).zip(&self.rows).map(|(z, &row)| (row & !others.iter().fold(0, |all, o| all | there(o, z))).count_ones()).sum()
    }
}

/// `from` spread along the open places of a row, both ways.
fn along(open: u128, from: u128) -> u128 {
    if (from << 1 | from >> 1) & open & !from == 0 {
        return from;
    }
    // (Doubling again: a place, two, four... to a side.)
    let (mut east, mut west, mut to_east, mut to_west) = (from, from, open, open);
    for step in [1, 2, 4, 8, 16, 32, 64] {
        east |= to_east & east << step;
        to_east &= to_east << step;
        west |= to_west & west >> step;
        to_west &= to_west >> step;
    }
    east | west
}

/// The footprint of a building of `fp` cells at `pos`.
pub(crate) fn bounds(pos: FxVec3, fp: (u32, u32)) -> Bounds {
    let (x, z) = World::footprint_origin(World::pos_to_anchor(pos, fp), fp);
    (x, z, x + fp.0 as i32, z + fp.1 as i32)
}

/// The cells right round a rectangle, in turn from its north-west corner.
fn round((x0, z0, x1, z1): Bounds) -> Vec<(i32, i32)> {
    let (l, t, r, b) = (x0 - 1, z0 - 1, x1, z1);
    let top = (l..r).map(move |x| (x, t));
    let right = (t..b).map(move |z| (r, z));
    let bottom = (l + 1..=r).rev().map(move |x| (x, b));
    let left = (t + 1..=b).rev().map(move |z| (l, z));
    top.chain(right).chain(bottom).chain(left).collect()
}

impl SkirmishAi {
    /// What our units need of the ground this think: what stands or is to stand on it besides what
    /// the map shows (our factories, their yards with them, kept for what they make; the room kept
    /// for the advanced one; the free deposits and vents, for an extractor or a power plant), and what
    /// must keep its way out into the open (our units, and in front of our factories what they make).
    /// The sites given out come to it as they are ([`SkirmishAi::plan_site`]).
    pub(crate) fn note_ground(&mut self, sim: &Battle, s: &Survey) {
        self.ways.ground.get_mut().free.clear();
        self.ways.taken.clear();
        self.ways.held.clear();
        for u in &s.own {
            if let Some(class) = self.ways.class_of.get(u.type_id).copied().flatten() {
                let fp = self.ways.classes[class].footprint;
                self.ways.held.push((class, World::footprint_origin(World::pos_to_anchor(u.pos, fp), fp)));
            } else if self.info[u.type_id].role == Role::Factory {
                self.hold_ground(sim, u.type_id, u.pos);
            }
        }
        if let Some((pos, t)) = self.tech_site {
            self.hold_ground(sim, t, pos);
        }
        self.ways.taken.extend(self.deposits.iter().filter(|d| d.marked && d.owner.is_none()).map(|d| bounds(d.pos, (3, 3))));
        self.ways.taken.extend(self.vents.iter().map(|v| bounds(v.pos, (4, 4))));
    }

    /// A building of type `t` stands at `pos`, or is to: what a factory makes wants out from in front
    /// of it.
    pub(crate) fn hold_ground(&mut self, sim: &Battle, t: usize, pos: FxVec3) {
        let ty = sim.types.get(t);
        let site = bounds(pos, ty.footprint);
        let ways = &mut self.ways;
        ways.taken.push(site);
        if self.info[t].role == Role::Factory {
            let fronts: Vec<_> = ways.made_by(ty).map(|class| (class, in_front(site, &ways.classes[class]))).collect();
            ways.held.extend(fronts);
        }
    }

    /// A site given out: a building will stand there, and nothing else is planned on it or close by.
    pub(crate) fn plan_site(&mut self, sim: &Battle, plan: &mut Plan, type_id: usize, pos: FxVec3) {
        plan.reserved.push((pos, fx(sim.types.get(type_id).radius.to_int() + 16)));
        self.hold_ground(sim, type_id, pos);
    }

    /// What a search for a site for `type_id` asks of our units' ways: that the building shuts none
    /// of them in; that a factory lets out all it makes (units of ours on the ground, each way they
    /// move, and the biggest of all); that what walks off itself once it is built (an experimental put
    /// up in the field) gets out of where it is to stand. None for a deposit's or a vent's building,
    /// which has no other place.
    pub(crate) fn ways_asked(&self, sim: &Battle, type_id: usize) -> Option<Search> {
        let (t, i) = (sim.types.get(type_id), &self.info[type_id]);
        if !self.p.ways || i.role == Role::Extractor || t.needs_geo {
            return None;
        }
        let stays = t.locomotion == Locomotion::Static;
        let mut out: Vec<MoveSpec> = if stays { Vec::new() } else { i.spec.into_iter().collect() };
        if stays && i.role == Role::Factory {
            out.extend(self.biggest_product(sim, t));
            out.extend(self.ways.made_by(t).map(|class| self.ways.classes[class]).filter(|spec| !out.contains(spec)).collect::<Vec<_>>());
        }
        Some(Search { out: out.into_iter().map(|spec| (spec, Vec::new())).collect(), stays, tries: TRIES })
    }

    /// Whether a building of `fp` cells at `anchor` leaves our units their ways, as `search` asks.
    pub(crate) fn leaves_ways(&self, sim: &Battle, search: &mut Search, anchor: (i32, i32), fp: (u32, u32)) -> bool {
        let (x, z) = World::footprint_origin(anchor, fp);
        let yard = search.stays.then_some((x, z, x + fp.0 as i32, z + fp.1 as i32));
        let from = |spec: &MoveSpec| yard.map_or((x, z), |yard| in_front(yard, spec));
        if search.out.iter().any(|(spec, shut)| shut.iter().any(|ground| ground.open(from(spec)))) {
            return false;
        }
        search.tries -= 1;
        search.out.iter_mut().all(|(spec, shut)| self.gets_out(sim, spec, from(spec), yard, shut)) && (!search.stays || self.shuts_nothing_in(sim, anchor, fp))
    }

    /// Whether a building of `fp` cells at `anchor` shuts in nothing of ours: of any two places beside
    /// it that lead to each other now and would no longer (as far as [`OUT`] round it), one leads
    /// nowhere and has nothing in it that must get out.
    pub(crate) fn shuts_nothing_in(&self, sim: &Battle, anchor: (i32, i32), fp: (u32, u32)) -> bool {
        let ways = &self.ways;
        let (x, z) = World::footprint_origin(anchor, fp);
        let site = (x, z, x + fp.0 as i32, z + fp.1 as i32);
        let around = |out: i32| ways.window(&sim.world, (site.0 - out, site.1 - out, site.2 + out, site.3 + out));
        let mut windows: [Option<Window>; 3] = [None, None, None];
        (0..ways.classes.len()).all(|class| {
            // (Nothing of ours moves so, nor will soon.)
            if !ways.held.iter().any(|h| h.0 == class) {
                return true;
            }
            let spec = &ways.classes[class];
            let size = across(spec);
            // Where a unit of the class would touch the building, and the places round that in turn:
            // where they are one stretch, whoever passed there goes round it.
            let shut = (site.0 - spec.footprint.0 as i32 + 1, site.1 - spec.footprint.1 as i32 + 1, site.2, site.3);
            let beside = round(shut);
            let widest = ways.classes.iter().map(across).max().unwrap_or(0);
            // (Looked at right beside it, then a little farther, then as far as it matters.)
            for (window, out) in windows.iter_mut().zip([widest + 1, widest + ROUND, OUT + widest]) {
                let free = window.get_or_insert_with(|| around(out.min((128 - fp.0 as i32) / 2)));
                let before = ways.places(&sim.world, spec, free);
                let starts = before.starts(&beside);
                if starts.len() < 2 {
                    return true;
                }
                if out == widest + 1 {
                    continue;
                }
                let mut after = Window { x: before.x, z: before.z, rows: before.rows.clone() };
                after.close(shut);
                let mut parts: Vec<((i32, i32), Window)> = Vec::new();
                for p in starts {
                    if !parts.iter().any(|(_, part)| part.open(p)) {
                        parts.push((p, after.led_to(p)));
                    }
                }
                if parts.len() == 1 {
                    return true;
                }
                if out == widest + ROUND {
                    continue;
                }
                // Parts that led to each other through here, one of them at least out in the open: the
                // others must be shut off with nothing in them.
                let edge = (free.x, free.z, free.x + 2 * out.min((128 - fp.0 as i32) / 2) + fp.0 as i32 - size + 1, free.z + free.rows.len() as i32 - size + 1);
                let holds = |part: &Window| ways.held.iter().any(|h| h.0 == class && (-1..=1).any(|dz| (-1..=1).any(|dx| part.open((h.1.0 + dx, h.1.1 + dz)))));
                while let Some((p, part)) = parts.pop() {
                    let led = before.led_to(p);
                    let (mut one, rest): (Vec<_>, Vec<_>) = parts.into_iter().partition(|(q, _)| led.open(*q));
                    parts = rest;
                    one.push((p, part));
                    let out: Vec<bool> = one.iter().map(|(_, part)| part.on_edge(edge)).collect();
                    let open = out.iter().filter(|&&o| o).count();
                    if one.len() > 1 && (open > 1 || open == 1 && one.iter().zip(&out).any(|((_, part), &out)| !out && holds(part))) {
                        return false;
                    }
                }
                return true;
            }
            true
        })
    }

    /// Whether a hovercraft of type `t` that the factory `f` makes gets away from it, as things stand
    /// there. (All else gets away.)
    pub(crate) fn floats_away(&self, sim: &Battle, f: &Unit, t: usize) -> bool {
        let front = |spec: &MoveSpec| in_front(bounds(f.pos, sim.unit_type(f).footprint), spec);
        self.info[t].spec.filter(|_| self.info[t].kind == Locomotion::Hover).is_none_or(|spec| self.leads_out(sim, &spec, front(&spec), None).is_ok())
    }

    /// Whether a unit moving so that comes to stand at `from` gets out into the open. (`yard`: a
    /// factory not there yet that it comes out of. `shut`: what this search has found to lead nowhere,
    /// and what this finds so, yard or no yard.)
    fn gets_out(&self, sim: &Battle, spec: &MoveSpec, from: (i32, i32), yard: Option<Bounds>, shut: &mut Vec<Window>) -> bool {
        let Err(mut ground) = self.leads_out(sim, spec, from, yard) else { return true };
        if yard.is_some() {
            match self.leads_out(sim, spec, from, None) {
                Ok(()) => return false,
                Err(without) => ground = without,
            }
        }
        shut.extend(ground);
        false
    }

    /// Whether `from` leads out into the open with that `yard` shut: to [`OPEN`] places, or where the
    /// ground itself has fewer (an island), there and round our start, to half of them. Looked over
    /// [`OUT`] cells round it, and where it goes on past that (a lane through the base, a valley), round
    /// there too, [`FOLLOWED`] times in all: a way as long as that is one. Else what it leads to.
    fn leads_out(&self, sim: &Battle, spec: &MoveSpec, from: (i32, i32), yard: Option<Bounds>) -> Result<(), Vec<Window>> {
        let (size, side) = (across(spec), 2 * OUT + 1);
        let (mut ground, mut places): (Vec<Window>, u32) = (Vec::new(), 0);
        // (The places to look round, each with the look that led to it.)
        let mut next = vec![(from, usize::MAX)];
        while let Some((at, by)) = next.pop() {
            if ground.iter().enumerate().any(|(k, g)| k != by && g.open(at)) {
                continue;
            }
            if ground.len() == FOLLOWED {
                return Ok(());
            }
            let (x, z) = (at.0 - OUT, at.1 - OUT);
            let mut free = self.ways.window(&sim.world, (x, z, x + side + size, z + side + size));
            if let Some(yard) = yard {
                free.close(yard);
            }
            let mut open = self.ways.places(&sim.world, spec, &free);
            open.rows.truncate(side as usize);
            open.rows.iter_mut().for_each(|row| *row &= !0 >> (128 - side));
            let got = open.led_to(at);
            places += got.count_besides(&ground);
            if places >= OPEN {
                return Ok(());
            }
            next.extend(got.starts(&round((x + 1, z + 1, x + side - 1, z + side - 1))).into_iter().map(|p| (p, ground.len())));
            ground.push(got);
        }
        let here = sim.world.component(spec, (from.0 + spec.footprint.0 as i32 / 2, from.1 + spec.footprint.1 as i32 / 2));
        let all = [here, region_at(&sim.world, spec, self.base)].map(|region| self.ways.extent(&sim.world, spec, region));
        if places > 0 && all.iter().all(|&all| places * 2 >= all) { Ok(()) } else { Err(ground) }
    }
}

/// Where a unit of the class stands (its north-west cell) that has just left a factory's yard: right
/// in front of its middle, to the south.
fn in_front(yard: Bounds, spec: &MoveSpec) -> (i32, i32) {
    ((yard.0 + yard.2) / 2 - spec.footprint.0 as i32 / 2, yard.3)
}

#[cfg(test)]
#[path = "ways_tests.rs"]
mod tests;
