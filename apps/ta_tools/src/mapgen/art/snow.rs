//! Winter: snow dented and drifted by the wind, blue in its shade, near-black rock standing out of it, lakes and
//! rivers of ice, needles under the firs, bare ground round the vents, the villages' cobbled squares.

use super::super::noise::smoothstep;
use super::square::Paving;
use super::{Build, Cover, KINDS, Lie, More, Painter, Rgb, Rock, Track, Water, World, rgb};

const SNOW: usize = 0;
const CRUST: usize = 1;
const DRIFT: usize = 2;
const HALO: usize = 3;
const NEEDLES: usize = 4;
const ICE: usize = 5;
const SWEPT: usize = 6;
const BARE: usize = 7;
const SQUARE: usize = 8;

/// A winter world's few choices.
#[derive(Clone)]
pub struct Snow {
    pub rock: Rock,
    /// How much of the snow is crusted by the wind (0..1).
    pub crusts: f32,
}

/// Snow's grain: `c` and its lights and hollows.
fn snow(c: Rgb, light: Rgb, dark: Rgb) -> Cover {
    Cover::new(vec![(c, 0.46), (super::mix(c, dark, 0.45), 0.22), (light, 0.20), (dark, 0.12)], 0.025)
}

/// Ice: `c`, cracked white.
fn ice(c: [Rgb; 3]) -> Cover {
    Cover { more: More::Cracks { colour: rgb(222, 236, 249), wide: 0.035 }, dents: 0.0, sharp: false, ..Cover::loose(&c, 0.05) }
}

impl Snow {
    pub fn painter(self) -> Painter {
        let s = self;
        let white = rgb(248, 251, 255);
        let world = World {
            covers: vec![
                snow(rgb(224, 236, 252), white, rgb(192, 208, 242)).with(DRIFT, HALO, 0),
                snow(rgb(212, 228, 250), rgb(236, 244, 255), rgb(178, 198, 238)).with(DRIFT, HALO, 0),
                Cover { ripples: 0.35, ..snow(rgb(216, 229, 250), rgb(240, 247, 255), rgb(172, 188, 232)) }.with(DRIFT, HALO, 0),
                snow(rgb(176, 188, 238), rgb(204, 216, 248), rgb(120, 126, 194)).with(HALO, HALO, 0),
                Cover::new(vec![(rgb(216, 229, 247), 0.48), (rgb(196, 211, 240), 0.24), (rgb(240, 247, 255), 0.17), (rgb(136, 140, 138), 0.07), (rgb(96, 102, 88), 0.04)], 0.05).with(DRIFT, HALO, 0),
                ice([rgb(156, 192, 220), rgb(136, 174, 206), rgb(186, 214, 236)]).with(ICE, ICE, 0),
                ice([rgb(134, 173, 205), rgb(115, 155, 190), rgb(165, 197, 223)]).with(SWEPT, SWEPT, 0),
                Cover::loose(&[rgb(96, 82, 66), rgb(74, 62, 52), rgb(122, 108, 88)], 0.14).with(BARE, HALO, 0),
                Cover { dents: 0.0, sharp: true, ..Cover::loose(&[rgb(134, 132, 138), rgb(116, 113, 121), rgb(152, 150, 154)], 0.05) }.with(SQUARE, SQUARE, 0),
            ],
            rocks: vec![s.rock.clone()],
            build: Build { block: 36.0, high: 0.60, flutes: 1.6, tufts: 2.6, knobs: 2.4, from: 0.60, full: 1.0, crags: (0.34, 0.90), patches: 0.4, dents: (10.67, 0.9), ripples: (4, 1.6), ..Build::default() },
            water: Water {
                stops: vec![(0.0, rgb(150, 182, 206)), (2.0, rgb(92, 134, 172)), (8.0, rgb(52, 94, 142)), (20.0, rgb(32, 66, 114)), (44.0, rgb(22, 50, 92))],
                ragged: 4.0,
                dash: (rgb(110, 152, 190), 0.4),
                dots: 0.08,
                flecks: Vec::new(),
            },
            shade: [0.80, 0.87, 1.14],
            track: Some(Track { path: rgb(196, 206, 226), rut: rgb(140, 146, 170), half: 0.62 }),
            steel: None,
            paving: Some(Paving { stones: [rgb(146, 142, 148), rgb(126, 122, 132), rgb(164, 158, 157)], kerb: rgb(112, 110, 122), joint: rgb(76, 74, 86), snow: rgb(232, 241, 254) }),
        };
        Painter { world, lay: Box::new(move |c| s.lay(c)) }
    }

    fn lay(&self, c: &Lie) -> [f32; KINDS] {
        let region = c.noise(1400.0, 33, 3);
        let fields = c.noise(520.0, 34, 3);
        let patch = c.noise(110.0, 35, 3);
        let mut k = [-9.0; KINDS];
        if c.square > 1.0 {
            // (Well within its rim, which its stones are laid up to.)
            k[SQUARE] = 9.0;
        }
        if c.ice > 0.0 {
            // Pale over most of it, a shade clearer where the wind swept it, snow heaped at its shore.
            k[ICE] = 1.0;
            k[SWEPT] = 1.0 + (fields * 0.7 + patch * 0.4 - 0.62) * 6.0 - smoothstep(3.0, 1.0, c.ice) * 2.0;
            k[SNOW] = 1.9 - c.ice * 0.8 + (patch - 0.5) * 1.5;
            return k;
        }
        k[SNOW] = 0.0;
        k[CRUST] = (region * 0.5 + patch * 0.3 + (self.crusts - 0.5) * 0.4 - 0.46) * 4.0;
        if c.forest > 0.0 {
            k[NEEDLES] = (c.forest - 0.12 + (patch - 0.5) * 0.2) * 2.0;
        }
        if c.hot < 6.0 {
            k[BARE] = 2.4 - c.hot * 0.75 + (patch - 0.5);
        }
        k
    }
}

/// Snow under a pale sky.
pub fn winter() -> Snow {
    Snow { rock: Rock { stone: rgb(84, 80, 98), blotch: rgb(102, 97, 112), dark: rgb(58, 55, 74), crack: rgb(22, 20, 34), beds: Vec::new() }, crusts: 0.5 }
}
