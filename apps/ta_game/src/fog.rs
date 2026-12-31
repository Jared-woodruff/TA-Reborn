//! The viewer's fog of war as it is drawn, and what the viewer remembers of the enemy's buildings.
//!
//! Presentation only: both read the simulation's vision and never feed back into it (what
//! `Sim::seen_by` says is seen, what targeting and the AI may use, is untouched).
//!
//! * [`FogView`] keeps what the renderer shows of the viewer's sight, a texel a vision cell: in
//!   sight, explored, in radar or sonar range, each 0..1, eased from one state to the next (a
//!   place coming into sight lights up in a third of a second, one going out of it dims over a
//!   second and a half) instead of popping with every rebuild of the vision, and spread over the
//!   cells round it so the edges of what is seen are soft slopes that slide as units move. The
//!   shaders shape them further (`fog_state` in common.wgsl).
//! * [`Memory`] remembers the enemy structures the viewer has seen: drawn as ghosts where they
//!   were last seen, as they stood then, until the place is in sight again without them (what a
//!   player would remember; nothing a player has not seen is ever shown). What the ground shows of
//!   a building over it (a vent's steam stopped, a deposit's metal cleared away) goes by the same:
//!   [`Memory::standing_on`].

use std::collections::BTreeMap;
use std::ops::Range;

use glam::{Mat4, Vec3};
use rustc_hash::FxHashMap;
use ta_sim::vision::{EXPLORED, LOS, RADAR, SONAR};
use ta_sim::{Fx, FxVec3, Locomotion, Seen, Sim, UnitId};

/// Seconds a place takes to go from out of sight to in sight, and from in sight to out of it
/// (the light lingers).
const SIGHT_IN: f32 = 0.35;
const SIGHT_OUT: f32 = 1.5;
/// Seconds a place takes to show as explored once it is seen.
const EXPLORED_IN: f32 = 0.6;
/// Seconds a place takes to come into radar range, and to leave it.
const RADAR_IN: f32 = 0.5;
const RADAR_OUT: f32 = 1.1;
/// Grids of more cells than this are changed at once and left sharp: easing and spreading them
/// would cost more than it shows.
const EASED_CELLS: usize = 1 << 18;

/// The fog moves on once this many seconds have gone by, not with every frame of a battle drawn at
/// three hundred a second: finer steps of a fade that takes a third of a second nobody sees. (With
/// every frame at 60 a second, however unevenly they come.)
const STEP: f32 = 1.0 / 90.0;

/// One cell's state, each 0..1: in sight, explored, in radar or sonar range (or whatever else is spread
/// over a vision grid: the minimap's fog has its own four); and the last one whole, as its texel has it.
pub(crate) type Cell = [f32; 4];

/// The viewer's sight, as drawn.
#[derive(Default)]
pub struct FogView {
    width: usize,
    height: usize,
    /// What is drawn, and what it is heading for.
    shown: Vec<Cell>,
    target: Vec<Cell>,
    texels: Vec<u8>,
    /// The viewer and the vision version the target is of.
    key: Option<(u8, u64)>,
    /// The rows of the grid with a cell that has not got where it is heading.
    moving: Vec<bool>,
    /// The rows whose texels changed when it last moved on: from the first of them to the last.
    changed: Range<usize>,
    /// Seconds gone by since then.
    behind: f32,
}

impl FogView {
    /// Brings what is drawn `dt` seconds on towards `viewer`'s sight as `sim` has it now; true
    /// when texels changed (to be uploaded: [`FogView::texels`]).
    pub fn update(&mut self, sim: &Sim, viewer: u8, dt: f32) -> bool {
        let vision = &sim.vision;
        self.towards(vision.player_cells(sim.vision_slot(viewer)), (vision.width, vision.height), (viewer, vision.version), dt)
    }

    /// [`FogView::update`] towards a vision grid's `cells`, those of a viewer and a version (`key`).
    fn towards(&mut self, cells: &[u8], size: (usize, usize), key: (u8, u64), dt: f32) -> bool {
        self.changed = 0..0;
        self.behind += dt;
        if self.key != Some(key) {
            // (A new viewer, another map's grid or a clock gone back, as a replay's seek does it:
            // drawn as it is at once.)
            let fresh = (self.width, self.height) != size || self.key.is_none_or(|k| k.0 != key.0 || key.1 < k.1);
            (self.width, self.height) = size;
            self.key = Some(key);
            targets(cells, size.0, size.1, &mut self.target);
            if fresh || size.0 * size.1 > EASED_CELLS {
                self.shown.clone_from(&self.target);
                self.texels.resize(self.shown.len() * 4, 0);
                texels(&self.shown, &mut self.texels);
                self.moving = vec![false; size.1];
                (self.changed, self.behind) = (0..size.1, 0.0);
                return true;
            }
            let rows = self.shown.chunks_exact(size.0).zip(self.target.chunks_exact(size.0));
            self.moving.iter_mut().zip(rows).for_each(|(moving, (shown, target))| *moving = shown != target);
        }
        if self.behind < STEP {
            return false;
        }
        let gone = std::mem::take(&mut self.behind);
        let width = self.width;
        let (Some(first), Some(last)) = (self.moving.iter().position(|&m| m), self.moving.iter().rposition(|&m| m)) else { return false };
        for y in first..=last {
            if !self.moving[y] {
                continue;
            }
            let row = y * width..(y + 1) * width;
            self.moving[y] = !ease(&mut self.shown[row.clone()], &self.target[row.clone()], gone);
            texels(&self.shown[row.clone()], &mut self.texels[row.start * 4..row.end * 4]);
        }
        self.changed = first..last + 1;
        true
    }

    /// The grid's size in cells and its texels: four bytes a cell, row by row (sight, explored,
    /// radar, 255).
    pub fn texels(&self) -> (usize, usize, &[u8]) {
        (self.width, self.height, &self.texels)
    }

    /// The rows whose texels the last [`FogView::update`] changed (and some between them it did not).
    pub fn changed(&self) -> Range<usize> {
        self.changed.clone()
    }
}

/// What a vision grid's cells call for: in sight, explored, in radar or sonar range; each spread
/// over the cells round it (a 3 x 3 filter, 1 2 1 either way), so that the edges of what is seen
/// are slopes a cell or two wide instead of steps.
fn targets(cells: &[u8], width: usize, height: usize, out: &mut Vec<Cell>) {
    let flags = |c: u8| -> Cell { [(c & LOS != 0) as u8 as f32, (c & (LOS | EXPLORED) != 0) as u8 as f32, (c & (RADAR | SONAR) != 0) as u8 as f32, 1.0] };
    out.clear();
    out.extend(cells.iter().take(width * height).map(|&c| flags(c)));
    out.resize(width * height, flags(0));
    if width * height <= EASED_CELLS && width >= 3 && height >= 3 {
        spread(out, width, height);
    }
}

/// A grid of `width` by `height` cells (two either way at least) spread over those round each: a
/// 3 x 3 filter, 1 2 1 along the rows, then down the columns; the grid's edges repeat their cells.
pub(crate) fn spread(cells: &mut [Cell], width: usize, height: usize) {
    let between = |a: &Cell, b: &Cell, c: &Cell| -> Cell { std::array::from_fn(|k| (a[k] + 2.0 * b[k] + c[k]) * 0.25) };
    let mut rows = Vec::with_capacity(cells.len());
    for row in cells.chunks_exact(width) {
        rows.push(between(&row[0], &row[0], &row[1]));
        rows.extend(row.windows(3).map(|w| between(&w[0], &w[1], &w[2])));
        rows.push(between(&row[width - 2], &row[width - 1], &row[width - 1]));
    }
    let of = |y: usize| &rows[y * width..(y + 1) * width];
    for (y, row) in cells.chunks_exact_mut(width).enumerate() {
        for (((cell, above), own), below) in row.iter_mut().zip(of(y.saturating_sub(1))).zip(of(y)).zip(of((y + 1).min(height - 1))) {
            *cell = between(above, own, below);
        }
    }
}

/// Moves what is `shown` `dt` seconds towards the `target`, each channel at its own pace (a place
/// comes into sight quicker than it goes out of it, and what has been explored stays so). True
/// when it has got there.
fn ease(shown: &mut [Cell], target: &[Cell], dt: f32) -> bool {
    let up = [dt / SIGHT_IN, dt / EXPLORED_IN, dt / RADAR_IN, 0.0];
    let down = [dt / SIGHT_OUT, 0.0, dt / RADAR_OUT, 0.0];
    let mut under_way = [false; 4];
    for (s, t) in shown.iter_mut().zip(target) {
        // (No choice in it, so that the processor takes the four at once.)
        for k in 0..4 {
            let to = t[k].max(s[k] - down[k]).min(s[k] + up[k]);
            s[k] = to;
            under_way[k] |= to != t[k];
        }
    }
    under_way == [false; 4]
}

/// The texels of cells: four bytes each.
fn texels(cells: &[Cell], out: &mut [u8]) {
    for (texel, cell) in out.as_chunks_mut::<4>().0.iter_mut().zip(cells) {
        *texel = cell.map(|v| (v * 255.0 + 0.5) as i32 as u8);
    }
}

/// An enemy structure as the viewer last saw it.
pub struct Remembered {
    pub type_id: usize,
    /// Where it stood (as drawn), its radius, how far its construction had got and the colour of
    /// its player.
    pub pos: Vec3,
    pub radius: f32,
    pub build: f32,
    pub color: u32,
    /// The world matrices of its pieces as it stood (its doors as the script had them).
    pub matrices: Vec<Mat4>,
    /// The first of the cells it stands on.
    corner: Option<(i32, i32)>,
    /// The tick it was last seen.
    seen: u64,
}

/// A building on the ground as the viewer knows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// The cells it stands on: from the first (x and z) to those past the last.
    pub cells: [i32; 4],
    /// How far it is built, 0 to 1.
    pub built: f32,
}

impl Standing {
    fn new(sim: &Sim, type_id: usize, (x, z): (i32, i32), built: f32) -> Standing {
        let (across, down) = sim.types.get(type_id).footprint;
        Standing { cells: [x, z, x + across as i32, z + down as i32], built: built.clamp(0.0, 1.0) }
    }

    /// The cells it stands on, one by one.
    fn each(self) -> impl Iterator<Item = (i32, i32)> {
        let [x0, z0, x1, z1] = self.cells;
        (z0..z1).flat_map(move |z| (x0..x1).map(move |x| (x, z)))
    }
}

/// Ticks between two looks at a structure that stays in sight (its doors and turrets move; its
/// remembered pose follows them at a third of a second's pace).
const REFRESH: u64 = 10;

/// The enemy structures the viewer has seen, by where they were last seen.
#[derive(Default)]
pub struct Memory {
    seen: BTreeMap<(u32, u32), Remembered>,
    /// Which of them stands on each cell of the ground (the one seen last, where two were; one
    /// forgotten since tells nothing any more).
    ground: FxHashMap<(i32, i32), (u32, u32)>,
    viewer: Option<u8>,
    tick: u64,
    /// The viewer and tick the memory was last brought up to date at (once each is plenty).
    done: Option<(Option<u8>, u64)>,
    /// Bumped whenever the memory changes.
    pub version: u64,
}

/// Whether a structure remembered is no longer there to the viewer: its place is in sight and it
/// is not seen in it. (A structure that is gone out of sight stays remembered as it was: that is
/// what the viewer knows.)
pub fn forgotten(place_in_sight: bool, seen_now: bool) -> bool {
    place_in_sight && !seen_now
}

impl Memory {
    /// What the viewer knows of the enemy's structures as of now: those seen are remembered as
    /// they stand; those whose place is in sight and which are not seen there are forgotten.
    pub fn update(&mut self, sim: &Sim, viewer: Option<u8>) {
        let viewer = viewer.filter(|_| sim.los_enabled);
        if self.done == Some((viewer, sim.tick)) {
            return;
        }
        self.done = Some((viewer, sim.tick));
        if viewer != self.viewer || sim.tick < self.tick {
            if !self.seen.is_empty() {
                self.version += 1;
            }
            self.seen.clear();
            self.viewer = viewer;
        }
        self.tick = sim.tick;
        let Some(player) = viewer else { return };
        for u in sim.units() {
            if u.dead || u.carried_by.is_some() || !sim.is_enemy(player, u.owner) {
                continue;
            }
            let t = sim.unit_type(u);
            if t.locomotion != Locomotion::Static || sim.seen_by(u, player) != Seen::Visible {
                continue;
            }
            let key = (u.id.slot, u.id.generation);
            if self.seen.get(&key).is_some_and(|r| sim.tick < r.seen + REFRESH) {
                continue;
            }
            let record = self.seen.entry(key).or_insert_with(|| {
                let on = u.occupied_origin.map(|corner| Standing::new(sim, u.type_id, corner, 0.0));
                self.ground.extend(on.into_iter().flat_map(Standing::each).map(|cell| (cell, key)));
                Remembered {
                    type_id: u.type_id,
                    pos: Vec3::ZERO,
                    radius: t.radius.to_f32(),
                    build: 0.0,
                    color: 0,
                    matrices: Vec::new(),
                    corner: u.occupied_origin,
                    seen: 0,
                }
            });
            let mut pos = Vec3::from_array(u.pos.to_f32());
            pos.y += crate::scene::ground_offset(&sim.world, pos);
            (record.pos, record.build, record.seen) = (pos, u.build_progress.to_f32().clamp(0.0, 1.0), sim.tick);
            record.color = sim.players.get(u.owner as usize).map_or(0, |p| p.color as u32);
            crate::scene::standing_matrices(sim, u, &mut record.matrices);
            self.version += 1;
        }
        let before = self.seen.len();
        self.seen.retain(|&(slot, generation), r| {
            let unit = sim.unit(UnitId { slot, generation });
            // (One captured since, or given to the viewer's side, is no enemy's to be remembered.)
            if unit.is_some_and(|u| !sim.is_enemy(player, u.owner)) {
                return false;
            }
            let seen_now = unit.is_some_and(|u| sim.seen_by(u, player) == Seen::Visible);
            let place = FxVec3::new(Fx::from_f32(r.pos.x), Fx::from_f32(r.pos.y), Fx::from_f32(r.pos.z));
            !forgotten(sim.in_sight(player, place), seen_now)
        });
        if self.seen.len() != before {
            self.version += 1;
        }
    }

    /// The building on the cell (`x`, `z`) as the viewer knows it: as it stands while they see it,
    /// else as they last saw it. (What is built or lost out of their sight they do not know of.)
    pub fn standing_on(&self, sim: &Sim, x: i32, z: i32) -> Option<Standing> {
        let there = sim.world.building_at(x, z).and_then(|slot| sim.unit_slots().get(slot as usize)?.as_ref());
        if let Some(u) = there.filter(|u| self.viewer.is_none_or(|player| sim.seen_by(u, player) == Seen::Visible))
            && let Some(corner) = u.occupied_origin
        {
            return Some(Standing::new(sim, u.type_id, corner, u.build_progress.to_f32()));
        }
        let known = self.seen.get(self.ground.get(&(x, z))?)?;
        Some(Standing::new(sim, known.type_id, known.corner?, known.build))
    }

    /// What the structure `id` was when the viewer last saw it; none for one they do not remember.
    pub fn type_of(&self, id: UnitId) -> Option<usize> {
        self.seen.get(&(id.slot, id.generation)).map(|r| r.type_id)
    }

    /// The structures remembered, to be drawn where they stood.
    pub fn ghosts(&self) -> impl Iterator<Item = &Remembered> {
        self.seen.values()
    }

    /// The structures remembered that `in_sight` does not show: those in the world's view. One in
    /// sight is drawn itself; its ghost over it, posed as it stood a third of a second ago, gave an
    /// enemy's extractor a second, jerking mill.
    pub fn ghosts_out_of_sight<'a>(&'a self, in_sight: impl Fn(UnitId) -> bool) -> impl Iterator<Item = &'a Remembered> {
        self.seen.iter().filter(move |&(&(slot, generation), _)| !in_sight(UnitId { slot, generation })).map(|(_, r)| r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid `w` x `h` of cells with the given flags set at the given places.
    fn grid(w: usize, h: usize, set: &[(usize, usize, u8)]) -> Vec<u8> {
        let mut cells = vec![0u8; w * h];
        for &(x, y, f) in set {
            cells[y * w + x] |= f;
        }
        cells
    }

    fn targets_of(cells: &[u8], w: usize, h: usize) -> Vec<Cell> {
        let mut out = vec![[0.5; 4]; 3];
        targets(cells, w, h, &mut out);
        out
    }

    #[test]
    fn what_is_seen_is_explored_and_a_radar_cell_is_in_range() {
        let t = targets_of(&grid(2, 2, &[(0, 0, LOS), (1, 0, EXPLORED), (0, 1, RADAR), (1, 1, SONAR | EXPLORED)]), 2, 2);
        assert_eq!(t[0], [1.0, 1.0, 0.0, 1.0], "in sight is explored too");
        assert_eq!(t[1], [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(t[2], [0.0, 0.0, 1.0, 1.0], "radar range does not explore");
        assert_eq!(t[3], [0.0, 1.0, 1.0, 1.0], "sonar counts as range");
    }

    #[test]
    fn an_edge_is_spread_over_the_cells_round_it_and_nothing_is_lost() {
        // One cell in sight in the middle of 5 x 5: spread over its eight neighbours, the weights
        // 1 2 1 either way, adding up to what it was.
        let t = targets_of(&grid(5, 5, &[(2, 2, LOS)]), 5, 5);
        assert_eq!(t[2 * 5 + 2][0], 0.25);
        assert_eq!(t[2 * 5 + 3][0], 0.125);
        assert_eq!(t[3 * 5 + 3][0], 0.0625);
        assert_eq!(t[0][0], 0.0);
        let total: f32 = t.iter().map(|c| c[0]).sum();
        assert!((total - 1.0).abs() < 1e-6, "{total}");
        // A place wholly in sight stays so.
        let full = targets_of(&vec![LOS; 25], 5, 5);
        assert!(full.iter().all(|c| *c == [1.0, 1.0, 0.0, 1.0]));
        // (And a viewer without a grid of its own sees nothing.)
        assert_eq!(targets_of(&[], 4, 3), vec![[0.0, 0.0, 0.0, 1.0]; 12]);
    }

    #[test]
    fn a_place_lights_up_quick_and_dims_slow_and_stays_explored() {
        let mut shown = vec![[0.0, 0.0, 0.0, 1.0], [1.0; 4]];
        let target = vec![[1.0; 4], [0.0, 1.0, 0.0, 1.0]];
        // 0.1 s: the first a third of the way in, the second a fifteenth of the way out.
        assert!(!ease(&mut shown, &target, 0.1));
        assert!((shown[0][0] - 0.1 / SIGHT_IN).abs() < 1e-5 && (shown[1][0] - (1.0 - 0.1 / SIGHT_OUT)).abs() < 1e-5, "{shown:?}");
        assert!(shown[0][0] > 1.0 - shown[1][0], "in is quicker than out");
        assert_eq!(shown[1][1], 1.0, "explored is not lost");
        // (Nor where a grid should say it is.)
        let mut known = vec![[1.0; 4]];
        ease(&mut known, &[[0.0, 0.0, 0.0, 1.0]], 5.0);
        assert_eq!(known[0], [0.0, 1.0, 0.0, 1.0]);
        // Left to run, both arrive, exactly.
        assert!(ease(&mut shown, &target, 5.0));
        assert_eq!(shown, target);
        // And a pause (no time passes) moves nothing.
        let mut still = vec![[0.5, 0.5, 0.5, 1.0]];
        assert!(!ease(&mut still, &[[1.0; 4]], 0.0));
        assert_eq!(still[0], [0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn texels_are_four_bytes_a_cell_rounded() {
        let mut out = [7; 8];
        texels(&[[0.0, 0.5, 1.0, 1.0], [1.0, 0.0, 0.25, 1.0]], &mut out);
        assert_eq!(out, [0, 128, 255, 255, 255, 0, 64, 255]);
    }

    /// Only the rows where something still fades are moved on, and each looks as if all of them were;
    /// the card is told which.
    #[test]
    fn the_rows_at_rest_are_left_alone_and_none_looks_different_for_it() {
        let (w, h) = (24, 40);
        let seen = |i: usize, at: usize| (i % w).abs_diff(12) + (i / w).abs_diff(at) < 6;
        let sight = |at: usize| (0..w * h).map(|i| if seen(i, at) { LOS | RADAR | EXPLORED } else { EXPLORED }).collect::<Vec<u8>>();
        let mut fog = FogView::default();
        assert!(fog.towards(&sight(10), (w, h), (0, 1), 0.0), "drawn at once at first");
        assert_eq!(fog.changed(), 0..h);
        // As it would be with every cell moved on at every step.
        let (mut plain, mut card) = (fog.shown.clone(), fog.texels.clone());
        let of_all = |cells: &[Cell]| {
            let mut out = vec![0; cells.len() * 4];
            texels(cells, &mut out);
            out
        };
        let (mut told, mut rows) = (0, 0);
        // (The second change comes while the first still fades, the third after a rest.)
        for (version, at, steps) in [(2, 12, 9), (3, 13, 200), (4, 30, 200)] {
            let cells = sight(at);
            for step in 0..steps {
                let moved = fog.towards(&cells, (w, h), (0, version), 0.02);
                ease(&mut plain, &targets_of(&cells, w, h), 0.02);
                assert!(fog.shown == plain, "version {version}, step {step}");
                let changed = fog.changed();
                assert_eq!(moved, !changed.is_empty());
                card[changed.start * w * 4..changed.end * w * 4].copy_from_slice(&fog.texels[changed.start * w * 4..changed.end * w * 4]);
                assert!(card == of_all(&plain), "the card shows something else: version {version}, step {step}");
                (told, rows) = (told + moved as usize, rows + changed.len());
            }
        }
        assert!(fog.shown == targets_of(&sight(30), w, h) && !fog.moving.contains(&true), "it got there");
        assert!(told < 170 && rows < told * h * 3 / 4, "{told} steps, {rows} rows");
        // Everyone else's sight, or the clock gone back: drawn as it is, all of it.
        assert!(fog.towards(&sight(5), (w, h), (1, 5), 0.0) && fog.changed() == (0..h) && fog.shown == targets_of(&sight(5), w, h));
        assert!(fog.towards(&sight(9), (w, h), (1, 2), 0.0) && fog.changed() == (0..h) && fog.shown == targets_of(&sight(9), w, h));
    }

    /// At three hundred frames a second the fog moves on with every fourth, and gets as far as at fifty.
    #[test]
    fn many_frames_a_second_move_it_no_oftener_and_no_slower() {
        let (w, h) = (16, 16);
        let run = |dt: f32, frames: usize| {
            let mut fog = FogView::default();
            fog.towards(&vec![0; w * h], (w, h), (0, 1), 0.0);
            let moved = (0..frames).filter(|_| fog.towards(&vec![RADAR; w * h], (w, h), (0, 2), dt)).count();
            (moved, fog.shown[0][2])
        };
        let ((many, far), (few, as_far)) = (run(1.0 / 300.0, 75), run(1.0 / 50.0, 12));
        assert!((18..=19).contains(&many) && few == 12, "{many} and {few} steps");
        assert!((far - as_far).abs() < 0.05 && (0.4..0.6).contains(&far), "{far} against {as_far}");
        // A battle paused uploads nothing.
        assert_eq!(run(0.0, 50).0, 0);
    }

    /// Game data from TDF files (path, text), loaded as a mod's folder is.
    fn data_of(files: &[(&str, &str)]) -> ta_data::GameData {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("ta-fog-memory-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        for (path, text) in files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = ta_data::GameData::load(&vfs);
        std::fs::remove_dir_all(&dir).ok();
        data
    }

    #[test]
    fn an_enemy_structure_seen_is_remembered_until_its_place_is_seen_without_it() {
        let data = std::sync::Arc::new(data_of(&[
            ("units/eye.fbi", "[UNITINFO]{UnitName=EYE;MaxDamage=1000;BuildTime=100;FootprintX=1;FootprintZ=1;SightDistance=300;}"),
            ("units/tower.fbi", "[UNITINFO]{UnitName=TOWER;MaxDamage=1000;BuildTime=100;FootprintX=2;FootprintZ=2;SightDistance=0;}"),
        ]));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 128, height: 128, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![10; 128 * 128], features: vec![ta_formats::tnt::FEATURE_NONE; 128 * 128], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players: Vec<_> = (0..2).map(|color| ta_sim::PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
        let mut sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        let (eye, tower) = (sim.types.id("EYE").unwrap(), sim.types.id("TOWER").unwrap());
        let at = |x: i64| FxVec3::from_ints(x, 0, 600);
        let watch = |sim: &mut Sim| (0..8).for_each(|_| sim.step(&[]));
        let first = sim.spawn_unit(eye, 0, at(300), 0, true).unwrap();
        let structure = sim.spawn_unit(tower, 1, at(500), 0, true).unwrap();
        let mut memory = Memory::default();
        // What is known to stand where the tower does, and that it is whole, or where it does not.
        let (x, z) = sim.unit(structure).unwrap().occupied_origin.unwrap();
        let ground = |memory: &Memory, sim: &Sim| memory.standing_on(sim, x + 1, z + 1).map(|s| (s.cells, s.built));
        let whole = Some(([x, z, x + 2, z + 2], 1.0));
        assert_eq!(ground(&memory, &sim), whole, "with everything shown");
        assert_eq!((memory.standing_on(&sim, x + 2, z), memory.standing_on(&sim, x, z - 1)), (None, None), "beside it");
        // Before anything is looked at: nothing remembered.
        memory.update(&sim, Some(0));
        assert_eq!((memory.ghosts().count(), ground(&memory, &sim)), (0, None));
        watch(&mut sim);
        assert!(sim.seen_by(sim.unit(structure).unwrap(), 0) == Seen::Visible, "the eye sees the tower 200 away");
        memory.update(&sim, Some(0));
        let ghosts: Vec<_> = memory.ghosts().collect();
        assert_eq!(ghosts.len(), 1, "the enemy's structure is remembered, the viewer's own is not");
        assert!((ghosts[0].pos.x - 500.0).abs() < 32.0 && ghosts[0].type_id == tower, "where it stands (on its footprint's grid), what it is");
        let shown = |sim: &Sim, memory: &Memory| memory.ghosts_out_of_sight(|id| sim.unit(id).is_some_and(|u| sim.seen_by(u, 0) == Seen::Visible)).count();
        assert_eq!((shown(&sim, &memory), ground(&memory, &sim)), (0, whole), "in sight it is drawn itself, with no ghost over it");
        // Out of sight again: it stays where it was last seen, even destroyed out there.
        sim.remove_unit(first);
        watch(&mut sim);
        memory.update(&sim, Some(0));
        assert_eq!(shown(&sim, &memory), 1, "out of sight its ghost is drawn");
        assert_eq!((memory.ghosts().count(), ground(&memory, &sim)), (1, whole), "out of sight it is remembered as it was");
        assert_eq!((memory.standing_on(&sim, x + 2, z), memory.standing_on(&sim, x, z - 1)), (None, None), "beside it");
        assert_eq!((memory.type_of(structure), memory.type_of(first)), (Some(tower), None), "what it was, by its unit; a unit of the viewer's own is none");
        sim.remove_unit(structure);
        watch(&mut sim);
        memory.update(&sim, Some(0));
        assert_eq!((memory.ghosts().count(), ground(&memory, &sim)), (1, whole), "what happens to it out of sight is not known");
        // Looked at again: it is not there.
        sim.spawn_unit(eye, 0, at(400), 0, true).unwrap();
        watch(&mut sim);
        memory.update(&sim, Some(0));
        assert_eq!((memory.ghosts().count(), memory.type_of(structure)), (0, None), "its place in sight, it is not there: forgotten");
        assert_eq!(ground(&memory, &sim), None);
        // Another viewer starts afresh.
        sim.spawn_unit(tower, 1, at(700), 0, true).unwrap();
        sim.spawn_unit(eye, 0, at(600), 0, true).unwrap();
        watch(&mut sim);
        memory.update(&sim, Some(0));
        assert_eq!(memory.ghosts().count(), 1);
        memory.update(&sim, Some(1));
        assert_eq!(memory.ghosts().count(), 0, "a new viewer remembers nothing of another's, and the tower is its own");
        let its_own = memory.standing_on(&sim, 700 / 16, 600 / 16);
        assert_eq!(its_own.map(|s| s.built), Some(1.0));
        assert_eq!(its_own.map(|s| s.cells[2] - s.cells[0]), Some(2));
    }

    /// A building goes on where nobody of ours sees it: how far it is built stays as it was last seen.
    #[test]
    fn a_building_is_known_as_far_as_it_was_seen_built() {
        let mut yard = crate::game::clicks::tests::Yard::new();
        let frame = yard.put("LAB", 2, 200, false);
        let (x, z) = yard.sim.unit(frame).unwrap().occupied_origin.unwrap();
        let mut memory = Memory::default();
        let built = |memory: &Memory, sim: &Sim| memory.standing_on(sim, x, z).map(|s| s.built);
        yard.sim.vision.set_all(0, LOS);
        memory.update(&yard.sim, Some(0));
        assert_eq!(built(&memory, &yard.sim), Some(0.0), "its frame, in sight");
        // Out of sight again (nobody of ours is there) its builder finishes it.
        let builder = yard.put("CON", 2, 300, true);
        yard.sim.step(&[ta_sim::Command::Order { player: 2, units: vec![builder], order: ta_sim::Order::Repair(frame), queue: false }]);
        let whole = |sim: &Sim| sim.unit(frame).unwrap().is_complete();
        (0..3000).any(|_| {
            yard.sim.step(&[]);
            whole(&yard.sim)
        });
        memory.update(&yard.sim, Some(0));
        assert!(whole(&yard.sim));
        assert_eq!(built(&memory, &yard.sim), Some(0.0), "as it was last seen");
        assert_eq!(built(&Memory::default(), &yard.sim), Some(1.0), "with everything shown");
        yard.sim.vision.set_all(0, LOS);
        assert_eq!(built(&memory, &yard.sim), Some(1.0), "seen again");
    }

    #[test]
    fn only_a_place_in_sight_without_its_structure_forgets_it() {
        assert!(forgotten(true, false), "looked at and not there");
        assert!(!forgotten(true, true), "there");
        assert!(!forgotten(false, false), "out of sight stays as it was");
        assert!(!forgotten(false, true));
    }
}
