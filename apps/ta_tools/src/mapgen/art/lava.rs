//! Worlds of fire: dark basalt in a rough, dented grain, heaped in pillows; ash, cinder, young flows; shores
//! scorched black, fire in their cracks; sulphur round the vents; and a sea of molten rock.

use super::super::noise::{ridged, smoothstep};
use super::{Build, Cover, Crust, KINDS, Lie, More, Painter, Rgb, Rock, Track, Water, World, mix, rgb, scale};

const GROUND: usize = 0;
const ASH: usize = 1;
const CINDER: usize = 2;
const FLOW: usize = 3;
const SCORCH: usize = 4;
const SULPHUR: usize = 5;
const ROUGH: usize = 6;

/// A lava world's colours.
#[derive(Clone)]
pub struct Lava {
    pub ground: [Rgb; 3],
    pub ash: [Rgb; 3],
    pub cinder: [Rgb; 3],
    pub flow: [Rgb; 3],
    pub rock: Rock,
    pub shade: Rgb,
    pub track: Track,
    /// How much of the open ground is ash, cinder and young flows (0..1).
    pub ashes: f32,
    pub cinders: f32,
    pub flows: f32,
}

impl Lava {
    pub fn painter(self) -> Painter {
        let l = self;
        let scorch = [scale(l.ground[0], 0.80), scale(l.ground[1], 0.72), scale(l.ground[0], 0.95)];
        let world = World {
            covers: vec![
                Cover::loose(&l.ground, 0.08).with(ROUGH, ROUGH, 0),
                Cover { dents: 0.6, ..Cover::loose(&l.ash, 0.07) }.with(ROUGH, ROUGH, 0),
                Cover::loose(&l.cinder, 0.10).with(ROUGH, ROUGH, 0),
                Cover::loose(&l.flow, 0.12).with(ROUGH, ROUGH, 0),
                Cover { more: More::Embers { colour: rgb(190, 34, 6), hot: rgb(255, 110, 24), deep: 3.4 }, ..Cover::loose(&scorch, 0.10) }.with(SCORCH, SCORCH, 1),
                Cover::loose(&[rgb(192, 170, 62), rgb(150, 122, 50), rgb(222, 206, 104)], 0.14).with(ROUGH, ROUGH, 0),
                Cover::loose(&[scale(l.ground[0], 0.94), scale(l.ground[1], 0.88), mix(l.ground[2], rgb(110, 112, 76), 0.4)], 0.10).with(ROUGH, ROUGH, 0),
            ],
            rocks: vec![l.rock.clone(), Rock { stone: scale(l.rock.stone, 0.62), blotch: scale(l.rock.blotch, 0.6), dark: scale(l.rock.dark, 0.6), crack: rgb(196, 44, 10), beds: Vec::new() }],
            build: Build { tufts: 1.6, knobs: 6.0, from: 0.50, full: 0.95, crags: (0.26, 0.70), crust: Some(Crust { pillow: 46.0, wrinkles: (7.0, 3.0), torn: (76.0, 11.0) }), patches: 0.0, dents: (5.34, 2.0), ..Build::default() },
            water: Water {
                stops: vec![(0.0, rgb(255, 122, 26)), (1.0, rgb(246, 62, 12)), (5.0, rgb(230, 36, 8)), (16.0, rgb(208, 22, 6)), (40.0, rgb(180, 14, 4))],
                ragged: 3.0,
                dash: (rgb(255, 140, 36), 0.22),
                dots: 0.0,
                flecks: vec![(rgb(150, 12, 2), 0.18), (rgb(255, 104, 20), 0.12), (rgb(255, 176, 60), 0.012)],
            },
            shade: l.shade,
            track: Some(l.track),
            steel: None,
            paving: None,
        };
        Painter { world, lay: Box::new(move |c| l.lay(c)) }
    }

    fn lay(&self, c: &Lie) -> [f32; KINDS] {
        let region = c.noise(1300.0, 73, 3);
        let fields = c.noise(420.0, 74, 4);
        let patch = c.noise(110.0, 75, 3);
        let mut k = [-9.0; KINDS];
        k[GROUND] = 0.0;
        k[ASH] = (fields * 0.55 + region * 0.25 + patch * 0.3 + smoothstep(0.5, 2.5, c.hollow) * 0.08 + self.ashes * 0.22 - 0.82) * 5.0;
        k[CINDER] = ((1.0 - fields) * 0.45 + patch * 0.55 + smoothstep(0.1, 0.4, c.lean) * 0.12 + self.cinders * 0.22 - 0.76) * 5.0;
        if self.flows > 0.0 {
            // A few broad tongues, where the ridges of a coarse noise run.
            k[FLOW] = (ridged(c.x / 900.0, c.z / 1300.0, c.seed ^ 76, 2) + (patch - 0.5) * 0.1 + self.flows * 0.16 - 0.92 - c.lean * 0.3) * 9.0;
        }
        if c.shore < 5.0 {
            k[SCORCH] = 1.5 - c.shore * 0.8 + (patch - 0.5) * 2.0;
        }
        if c.hot < 10.0 {
            k[CINDER] = k[CINDER].max(1.4 - (c.hot - 4.0).max(0.0) * 0.35 + (patch - 0.5));
            k[SULPHUR] = 2.6 - c.hot * 0.6 + (patch - 0.5);
        }
        k
    }
}

/// Brown basalt under a dark sky.
pub fn basalt() -> Lava {
    Lava {
        ground: [rgb(78, 64, 48), rgb(60, 50, 38), rgb(98, 88, 64)],
        ash: [rgb(83, 70, 54), rgb(65, 55, 43), rgb(103, 93, 71)],
        cinder: [rgb(80, 62, 47), rgb(61, 48, 38), rgb(100, 85, 62)],
        flow: [rgb(52, 46, 44), rgb(40, 35, 34), rgb(76, 68, 64)],
        rock: Rock { stone: rgb(90, 78, 61), blotch: rgb(107, 95, 70), dark: rgb(60, 50, 42), crack: rgb(18, 12, 12), beds: Vec::new() },
        shade: [1.04, 0.90, 0.92],
        track: Track { path: rgb(118, 104, 84), rut: rgb(56, 46, 38), half: 0.55 },
        ashes: 0.35,
        cinders: 0.30,
        flows: 0.0,
    }
}

/// A great crater's red cinder.
pub fn cinder() -> Lava {
    Lava {
        ground: [rgb(88, 58, 44), rgb(66, 44, 35), rgb(112, 80, 58)],
        ash: [rgb(92, 64, 50), rgb(70, 49, 39), rgb(115, 86, 65)],
        cinder: [rgb(91, 56, 42), rgb(68, 43, 34), rgb(116, 78, 57)],
        rock: Rock { stone: rgb(94, 68, 56), blotch: rgb(116, 80, 58), dark: rgb(62, 46, 42), crack: rgb(20, 12, 12), beds: Vec::new() },
        cinders: 0.6,
        ..basalt()
    }
}

/// Black glass and grey ash.
pub fn obsidian() -> Lava {
    Lava {
        ground: [rgb(64, 60, 58), rgb(48, 45, 45), rgb(86, 81, 74)],
        ash: [rgb(70, 66, 63), rgb(53, 50, 49), rgb(92, 87, 79)],
        flow: [rgb(59, 56, 54), rgb(45, 42, 42), rgb(81, 76, 70)],
        rock: Rock { stone: rgb(74, 70, 70), blotch: rgb(92, 85, 78), dark: rgb(46, 44, 50), crack: rgb(12, 11, 16), beds: Vec::new() },
        shade: [0.98, 0.94, 1.02],
        track: Track { path: rgb(98, 92, 84), rut: rgb(50, 46, 45), half: 0.55 },
        ashes: 0.45,
        cinders: 0.1,
        flows: 0.6,
        ..basalt()
    }
}
