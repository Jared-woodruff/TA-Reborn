//! Where the walls of a city's buildings are. In TA a shot into one goes off on it (`hitdensity`), and in the end it
//! comes down, its ruin after it. Here they stop shots where the model one sees has walls (`walls.bin`, made from those
//! models by `tools/features/city_walls.py`): each footprint in columns [`STEP`] wide, each column's steps up that are
//! solid, one bit each. Whole numbers all, the same on every computer.

use std::sync::OnceLock;

use ta_data::FeatureDef;

use crate::fixed::Fx;
use crate::world::CELL;

/// The width of a column, and the height of a step of it (px).
const STEP: i64 = 8;

/// One building's: TA's fifteen, each whole, wrecked and as what is left of that.
#[derive(Debug)]
pub(crate) struct Walls {
    name: String,
    /// Its footprint (cells).
    cells: (u32, u32),
    /// How high its walls stand (px).
    pub height: i64,
    /// Row after row from the north, each from the west: a column's solid steps, the lowest its lowest bit.
    columns: Vec<u64>,
}

impl Walls {
    /// Those of a feature of type `def`, if it is one of TA's buildings (as TA has it: a mod's of the same name may be
    /// anything, of another size).
    pub fn of(def: &FeatureDef) -> Option<&'static Walls> {
        // (Asked of every tree of a map: the category first.)
        if !def.blocking || def.hit_density < 50.0 || !def.category.eq_ignore_ascii_case("buildings") {
            return None;
        }
        all().iter().find(|w| w.name.eq_ignore_ascii_case(&def.name) && w.cells == (def.footprint_x, def.footprint_z))
    }

    /// Whether there is wall at a place, from the footprint's north-west corner and its foot (px).
    pub fn holds(&self, east: Fx, up: Fx, south: Fx) -> bool {
        let (across, down) = (i64::from(self.cells.0) * CELL / STEP, i64::from(self.cells.1) * CELL / STEP);
        let (x, y, z) = (east.to_int().div_euclid(STEP), (up.to_int() / STEP).max(0), south.to_int().div_euclid(STEP));
        (0..across).contains(&x) && (0..down).contains(&z) && y < 64 && self.columns[(z * across + x) as usize] >> y & 1 == 1
    }
}

/// The ground TA's building `building` (`07`, as a wreck `07b`, as what is left of that `07c`) covers, in cells: where
/// its walls stand. A mod's feature on other ground is another building.
pub fn city_building_cells(building: &str) -> Option<(u32, u32)> {
    all().iter().find(|w| w.name.strip_prefix("building").is_some_and(|n| n.eq_ignore_ascii_case(building))).map(|w| w.cells)
}

fn all() -> &'static [Walls] {
    static ALL: OnceLock<Vec<Walls>> = OnceLock::new();
    ALL.get_or_init(|| read(include_bytes!("walls.bin")).expect("walls.bin is whole"))
}

/// (After four bytes that say which models they were made from: see the tests.)
fn read(bytes: &[u8]) -> Option<Vec<Walls>> {
    let (count, mut rest) = bytes.get(4..)?.split_at_checked(2)?;
    let mut out = Vec::new();
    for _ in 0..u16::from_le_bytes(count.try_into().ok()?) {
        let (head, body) = rest.split_at_checked(16)?;
        let name = std::str::from_utf8(&head[..12]).ok()?.trim_end_matches('\0').to_string();
        let (cells, tall) = ((u32::from(head[12]), u32::from(head[13])), usize::from(head[14]));
        let wide = tall.div_ceil(8);
        let across = CELL / STEP * (CELL / STEP);
        let (columns, after) = body.split_at_checked((i64::from(cells.0 * cells.1) * across) as usize * wide)?;
        let column = |c: &[u8]| c.iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b));
        out.push(Walls { name, cells, height: tall as i64 * STEP, columns: columns.chunks_exact(wide).map(column).collect() });
        rest = after;
    }
    rest.is_empty().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(name: &str, cells: (u32, u32)) -> FeatureDef {
        FeatureDef { name: name.into(), category: "buildings".into(), footprint_x: cells.0, footprint_z: cells.1, hit_density: 100.0, blocking: true, ..Default::default() }
    }

    /// All fifteen in their three states, each lower than what it was before, and with walls all round its foot.
    #[test]
    fn every_building_has_its_walls() {
        assert_eq!(all().len(), 45);
        for n in 1..=15 {
            let of = |state: &str| all().iter().find(|w| w.name == format!("building{n:02}{state}")).unwrap();
            let [whole, ruin, frame] = [of(""), of("b"), of("c")];
            assert!(whole.cells == ruin.cells && ruin.cells == frame.cells);
            assert!(whole.height >= ruin.height && ruin.height >= frame.height && frame.height >= 24, "{n}");
            for w in [whole, ruin, frame] {
                let (x, z) = (i64::from(w.cells.0) * CELL, i64::from(w.cells.1) * CELL);
                // (A shot along the ground through its middle, from the west and from the north, meets it.)
                let meets = |at: &dyn Fn(i64) -> (i64, i64), to: i64| (0..to).map(at).any(|(x, z)| w.holds(Fx::from_int(x), Fx::from_int(4), Fx::from_int(z)));
                assert!(meets(&|k| (k, z / 2), x) && meets(&|k| (x / 2, k), z), "{}", w.name);
                assert!(!w.holds(Fx::from_int(x / 2), Fx::from_int(w.height), Fx::from_int(z / 2)) && !w.holds(-Fx::ONE, Fx::ONE, Fx::ONE));
            }
        }
    }

    /// The walls are those of the buildings one sees: made from the very models that are shipped (after a change of
    /// those, `python tools/features/city_walls.py`).
    #[test]
    fn the_walls_are_the_models() {
        let models = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../ta_render/features/city/city.glb")).unwrap();
        // (Adler-32.)
        let (mut a, mut b) = (1u32, 0u32);
        for part in models.chunks(5000) {
            for &byte in part {
                a += u32::from(byte);
                b += a;
            }
            (a, b) = (a % 65521, b % 65521);
        }
        assert_eq!(include_bytes!("walls.bin")[..4], (b << 16 | a).to_le_bytes(), "run tools/features/city_walls.py");
    }

    /// TA's own, as its files have them; no other feature, nor a mod's of another size.
    #[test]
    fn the_buildings_are_told_by_name_and_size() {
        assert!(Walls::of(&def("Building10b", (7, 11))).is_some());
        assert!(Walls::of(&def("Building10b", (4, 4))).is_none());
        assert!(Walls::of(&def("MetalTower07", (4, 4))).is_none());
        assert!(Walls::of(&FeatureDef { category: "trees".into(), ..def("Building10", (7, 11)) }).is_none());
        assert!(Walls::of(&FeatureDef { hit_density: 0.0, ..def("Building10", (7, 11)) }).is_none());
        assert_eq!(["10", "10b", "10C", "16", ""].map(city_building_cells), [Some((7, 11)), Some((7, 11)), Some((7, 11)), None, None]);
    }
}
