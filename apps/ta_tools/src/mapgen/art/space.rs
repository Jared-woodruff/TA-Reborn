//! Rocks adrift in space: dust in a pale speckled grain, craters and their rims, crags; the void between them,
//! full of stars; and the steel of what was built across it ([`super::works`]).

use super::hull::Steel;
use super::{Build, Cover, KINDS, Lie, More, Painter, Rgb, Rock, Track, Water, World, mix, rgb, scale};

const DUST: usize = 0;
const DARK: usize = 1;
const ROUGH: usize = 2;
const VOID: usize = 3;
const ROAD: usize = 4;

/// A rock's colours.
#[derive(Clone)]
pub struct Space {
    /// Its dust: its own, its dark and its light grains, and the grains of another colour.
    pub dust: [Rgb; 4],
    pub rock: Rock,
    pub shade: Rgb,
    pub steel: Steel,
}

fn dust(a: Rgb, dark: Rgb, light: Rgb, other: Rgb) -> Cover {
    Cover::new(vec![(a, 0.42), (mix(a, dark, 0.5), 0.20), (light, 0.18), (other, 0.14), (dark, 0.06)], 0.05)
}

impl Space {
    pub fn painter(self) -> Painter {
        let s = self;
        let [own, dark, light, other] = s.dust;
        let world = World {
            covers: vec![
                dust(own, dark, light, other).with(ROUGH, ROUGH, 0),
                dust(mix(own, dark, 0.20), dark, own, mix(other, dark, 0.3)).with(ROUGH, ROUGH, 0),
                dust(mix(own, dark, 0.12), dark, light, other).with(ROUGH, ROUGH, 0),
                Cover { more: More::Stars, dents: 0.0, sharp: true, ..Cover::new(vec![(rgb(4, 4, 8), 1.0)], 0.0) }.with(VOID, VOID, 0),
                Cover { dents: 0.3, ..dust(mix(own, dark, 0.26), mix(own, dark, 0.6), own, mix(other, dark, 0.3)) }.with(ROAD, ROUGH, 0),
            ],
            rocks: vec![s.rock.clone()],
            build: Build { block: 34.0, high: 0.62, flutes: 1.6, tufts: 2.4, knobs: 4.6, from: 0.50, full: 1.0, crags: (0.28, 0.82), round: 0.25, patches: 0.9, dents: (8.0, 0.5), ..Build::default() },
            water: Water { stops: vec![(0.0, rgb(4, 4, 8)), (1.0, rgb(4, 4, 8))], ragged: 0.0, dash: (rgb(4, 4, 8), 0.0), dots: 0.0, flecks: Vec::new() },
            shade: s.shade,
            track: Some(Track { path: mix(own, dark, 0.30), rut: scale(dark, 0.86), half: 0.52 }),
            steel: Some(s.steel.clone()),
            paving: None,
        };
        Painter { world, lay: Box::new(move |c| s.lay(c)) }
    }

    fn lay(&self, c: &Lie) -> [f32; KINDS] {
        let region = c.noise(1700.0, 133, 3);
        let patch = c.noise(120.0, 135, 3);
        let at = |cells: &[bool]| cells.get(c.cell).copied().unwrap_or(false);
        let mut k = [-9.0; KINDS];
        // (The stars show through where a gantry is open.)
        if at(&c.land.void) || at(&c.land.gantry) {
            k[VOID] = 9.0;
        }
        // Packed dust: the roads, and round a platform in a ragged apron.
        let apron = c.land.pads.iter().map(|p| -p.inside(c.x, c.z) / 16.0).fold(f32::MAX, f32::min);
        if apron < 9.0 {
            k[ROAD] = 1.5 - 0.5 * apron + (patch - 0.5) * 9.0;
        } else if at(&c.land.road) {
            k[ROAD] = 3.0;
        }
        // One dust all over, but for wide dark seas of it.
        k[DUST] = 0.0;
        k[DARK] = (region + (patch - 0.5) * 0.12 - 0.60) * 9.0;
        k
    }
}

/// Grey moon dust, tan grains in it.
pub fn moon() -> Space {
    Space {
        dust: [rgb(172, 171, 164), rgb(122, 120, 116), rgb(190, 190, 185), rgb(152, 143, 120)],
        rock: Rock { stone: rgb(142, 141, 139), blotch: rgb(160, 156, 146), dark: rgb(104, 104, 110), crack: rgb(36, 36, 46), beds: Vec::new() },
        shade: [0.92, 0.94, 1.08],
        steel: Steel {
            seed: 0x71f7,
            plates: vec![
                [rgb(110, 114, 116), rgb(94, 98, 102), rgb(124, 126, 125), rgb(140, 142, 138), rgb(80, 84, 90)],
                [rgb(104, 112, 104), rgb(88, 97, 92), rgb(118, 124, 114), rgb(134, 138, 128), rgb(74, 82, 80)],
                [rgb(122, 116, 106), rgb(104, 99, 92), rgb(134, 127, 116), rgb(146, 139, 128), rgb(88, 84, 80)],
            ],
            dark: rgb(18, 19, 23),
            bare: rgb(212, 212, 204),
            pipes: [rgb(150, 134, 96), rgb(96, 108, 112), rgb(128, 130, 128)],
            mark: rgb(216, 212, 190),
            stripe: rgb(206, 162, 44),
            lamp: rgb(255, 200, 30),
            rust: rgb(124, 82, 52),
            rusty: 0.35,
            grime: rgb(34, 34, 38),
            grimy: 0.7,
            wall: [rgb(108, 110, 112), rgb(64, 66, 72)],
            coolant: [rgb(4, 4, 8), rgb(4, 4, 8)],
            gleam: 0.0,
        },
    }
}

/// Dark iron rocks round a station.
pub fn iron() -> Space {
    Space {
        dust: [rgb(128, 131, 138), rgb(86, 88, 97), rgb(150, 154, 162), rgb(120, 110, 104)],
        rock: Rock { stone: rgb(110, 112, 120), blotch: rgb(128, 122, 118), dark: rgb(76, 78, 90), crack: rgb(24, 25, 36), beds: Vec::new() },
        shade: [0.90, 0.94, 1.10],
        steel: Steel {
            seed: 0x1a67,
            plates: vec![
                [rgb(96, 104, 114), rgb(80, 88, 100), rgb(110, 118, 126), rgb(128, 135, 142), rgb(66, 74, 87)],
                [rgb(116, 122, 126), rgb(98, 105, 111), rgb(130, 135, 137), rgb(144, 149, 150), rgb(80, 88, 96)],
                [rgb(80, 92, 104), rgb(66, 78, 91), rgb(94, 106, 116), rgb(112, 122, 130), rgb(54, 64, 78)],
            ],
            dark: rgb(12, 15, 21),
            bare: rgb(212, 220, 226),
            pipes: [rgb(140, 150, 156), rgb(72, 98, 124), rgb(108, 116, 126)],
            mark: rgb(206, 220, 226),
            stripe: rgb(200, 164, 56),
            lamp: rgb(112, 250, 218),
            rust: rgb(100, 76, 60),
            rusty: 0.2,
            grime: rgb(22, 27, 36),
            grimy: 0.65,
            wall: [rgb(96, 106, 118), rgb(54, 62, 75)],
            coolant: [rgb(4, 4, 8), rgb(4, 4, 8)],
            gleam: 0.0,
        },
    }
}

/// Rust-brown rocks without number.
pub fn rust() -> Space {
    Space {
        dust: [rgb(156, 124, 102), rgb(106, 80, 68), rgb(180, 150, 126), rgb(146, 100, 74)],
        rock: Rock { stone: rgb(134, 104, 86), blotch: rgb(156, 118, 90), dark: rgb(92, 70, 64), crack: rgb(34, 24, 26), beds: Vec::new() },
        shade: [0.94, 0.92, 1.06],
        steel: Steel {
            seed: 0x57a2,
            plates: vec![
                [rgb(106, 102, 100), rgb(90, 87, 87), rgb(118, 113, 109), rgb(132, 126, 120), rgb(77, 75, 77)],
                [rgb(114, 104, 96), rgb(97, 89, 83), rgb(127, 115, 105), rgb(138, 127, 116), rgb(82, 76, 73)],
                [rgb(94, 98, 98), rgb(79, 83, 85), rgb(107, 110, 108), rgb(124, 126, 122), rgb(66, 70, 74)],
            ],
            dark: rgb(20, 17, 18),
            bare: rgb(206, 198, 184),
            pipes: [rgb(150, 98, 62), rgb(110, 108, 104), rgb(140, 118, 80)],
            mark: rgb(214, 202, 174),
            stripe: rgb(204, 156, 44),
            lamp: rgb(255, 138, 10),
            rust: rgb(130, 74, 44),
            rusty: 0.7,
            grime: rgb(36, 28, 26),
            grimy: 0.85,
            wall: [rgb(108, 100, 95), rgb(66, 60, 60)],
            coolant: [rgb(4, 4, 8), rgb(4, 4, 8)],
            gleam: 0.0,
        },
    }
}
