//! Deserts: sand in coarse speckled grain, dunes rippled by the wind, gravel flats, mesas in beds of many colours
//! under pale tops, dry rivers, salt pans, and green round the few waters.

use super::super::noise::smoothstep;
use super::{Build, Cover, KINDS, Lie, More, Painter, Rgb, Rock, Track, Water, World, mix, rgb, scale};

const SAND: usize = 0;
const PALE: usize = 1;
const RED: usize = 2;
const GRIT: usize = 3;
const CAP: usize = 4;
const SCRUB: usize = 5;
const SILT: usize = 6;
const SALT: usize = 7;
const GREEN: usize = 8;
const DUNE: usize = 9;
const RUBBLE: usize = 10;
const TALUS: usize = 11;
const MUD: usize = 12;
const SPARSE: usize = 13;

/// A desert's colours.
#[derive(Clone)]
pub struct Desert {
    /// Sand: its own colour, its pale and its red grains, and the dark ones.
    pub sand: [Rgb; 4],
    /// The dunes', smoother.
    pub dune: [Rgb; 3],
    /// The tops of the mesas, and the blotches on them.
    pub cap: [Rgb; 3],
    pub silt: [Rgb; 3],
    pub rock: Rock,
    pub build: Build,
    pub shade: Rgb,
    pub track: Track,
    /// How much of the lowest flats is salt, and of the open ground scrub (0..1).
    pub salts: f32,
    pub scrubs: f32,
}

/// Coarse sand: `a` with grains of `pale`, `red` and `dark`.
fn sand(a: Rgb, pale: Rgb, red: Rgb, dark: Rgb) -> Cover {
    Cover::new(vec![(a, 0.36), (pale, 0.20), (red, 0.20), (mix(a, dark, 0.5), 0.11), (scale(pale, 1.08), 0.08), (dark, 0.05)], 0.05)
}

impl Desert {
    pub fn painter(self) -> Painter {
        let d = self;
        let [own, pale, red, dark] = d.sand;
        // The colour of its beds taken together, which their rubble has.
        let thick: f32 = d.rock.beds.iter().map(|b| b.0).sum();
        let beds: Rgb = std::array::from_fn(|k| d.rock.beds.iter().map(|b| b.0 * b.1[k]).sum::<f32>() / thick);
        let world = World {
            covers: vec![
                sand(own, pale, red, dark).with(RUBBLE, TALUS, 0),
                sand(mix(own, pale, 0.28), pale, mix(own, red, 0.6), dark).with(RUBBLE, TALUS, 0),
                sand(mix(own, red, 0.30), mix(own, pale, 0.7), red, dark).with(RUBBLE, TALUS, 0),
                sand(mix(own, dark, 0.14), mix(own, pale, 0.7), mix(red, dark, 0.2), scale(dark, 0.9)).with(RUBBLE, TALUS, 0),
                Cover { more: More::Cracks { colour: mix(d.cap[1], dark, 0.55), wide: 0.03 }, ..Cover::loose(&d.cap, 0.06) }.with(RUBBLE, TALUS, 0),
                Cover::new(vec![(own, 0.34), (pale, 0.14), (rgb(108, 108, 58), 0.24), (rgb(78, 82, 46), 0.12), (mix(own, dark, 0.5), 0.16)], 0.14).with(RUBBLE, TALUS, 0),
                Cover { more: More::Polygons { colour: scale(d.silt[1], 0.84), size: 10.67, wide: 0.07 }, ..Cover::loose(&d.silt, 0.06) }.with(SILT, TALUS, 0),
                Cover { more: More::Polygons { colour: rgb(255, 253, 246), size: 16.0, wide: 0.08 }, dents: 0.4, ..Cover::loose(&[rgb(228, 222, 208), rgb(208, 198, 178), rgb(242, 238, 228)], 0.04) }.with(SALT, TALUS, 0),
                Cover::turf(&[rgb(88, 116, 46), rgb(120, 98, 58), rgb(138, 150, 72)]).with(GREEN, TALUS, 0),
                Cover { ripples: 1.0, dents: 0.5, ..Cover::loose(&d.dune, 0.04) }.with(DUNE, DUNE, 0),
                sand(mix(own, red, 0.35), pale, red, scale(dark, 0.9)).with(RUBBLE, TALUS, 0),
                sand(mix(mix(red, dark, 0.16), beds, 0.45), mix(own, pale, 0.6), mix(red, beds, 0.3), scale(dark, 0.9)).with(TALUS, TALUS, 0),
                Cover { dents: 0.35, ..Cover::loose(&[mix(own, dark, 0.42), mix(own, dark, 0.62), mix(own, dark, 0.24)], 0.06) }.with(MUD, TALUS, 0),
                Cover::new(vec![(own, 0.38), (pale, 0.20), (red, 0.08), (rgb(108, 108, 58), 0.13), (rgb(78, 82, 46), 0.05), (mix(own, dark, 0.5), 0.16)], 0.10).with(RUBBLE, TALUS, 0),
            ],
            rocks: vec![d.rock.clone()],
            build: d.build.clone(),
            water: Water {
                stops: vec![(0.0, rgb(128, 128, 86)), (2.0, rgb(78, 122, 110)), (6.0, rgb(44, 96, 110)), (14.0, rgb(26, 70, 96)), (30.0, rgb(18, 52, 80))],
                ragged: 3.0,
                dash: (rgb(78, 126, 140), 0.40),
                dots: 0.10,
                flecks: Vec::new(),
            },
            shade: d.shade,
            track: Some(d.track),
            steel: None,
            paving: None,
        };
        Painter { world, lay: Box::new(move |c| d.lay(c)) }
    }

    fn lay(&self, c: &Lie) -> [f32; KINDS] {
        let region = c.noise(1600.0, 63, 3);
        let fields = c.noise(420.0, 64, 4);
        let patch = c.noise(130.0, 65, 3);
        let mut k = [-9.0; KINDS];
        k[SAND] = 0.0;
        k[PALE] = (0.40 - region * 0.6 - fields * 0.4 + (patch - 0.5) * 0.2) * 5.0;
        k[RED] = (region * 0.6 + fields * 0.4 + (patch - 0.5) * 0.2 - 0.60) * 5.0;
        k[GRIT] = (fields * 0.45 + patch * 0.6 - 0.62 - c.lean) * 5.0;
        // The mesas' tops, pale, the red under them showing through in blotches.
        k[CAP] = (smoothstep(4.0, 10.0, c.stand) * smoothstep(0.5, 0.25, c.lean) * 1.6 - 0.75) * 2.0 - smoothstep(0.58, 0.68, c.noise(70.0, 66, 2)) * 2.6;
        k[SCRUB] = (self.scrubs * (0.25 + c.moist * 0.7 + smoothstep(14.0, 3.0, c.bed) * 0.6) + patch * 0.6 - 0.80) * 4.0;
        if c.bed < 9.0 {
            k[SILT] = 1.8 - (c.bed - 4.2).max(-1.0) * 0.9 + (patch - 0.5);
        }
        if self.salts > 0.0 {
            let low = smoothstep(26.0, 9.0, c.over) * smoothstep(0.12, 0.04, c.lean) * smoothstep(0.2, 0.0, c.dune);
            k[SALT] = ((fields * 0.8 + low * 0.35 + self.salts * 0.12) - 0.82) * 6.0 * low - (1.0 - low) * 9.0;
        }
        if c.dune > 0.05 {
            k[DUNE] = (c.dune - 0.22) * 5.0;
        }
        // Round the few waters green, whatever the ground is there: mud at their edge, turf, and scrub thinning out into
        // the sand.
        if c.shore < 26.0 {
            let best = k.iter().fold(f32::MIN, |a, &v| a.max(v));
            let uneven = (patch - 0.5) * 3.0 + (c.noise(46.0, 67, 2) - 0.5) * 3.0;
            k[SCRUB] = k[SCRUB].max(best + 2.2 - (c.shore - 9.0).max(0.0) * 0.5 + uneven);
            k[SPARSE] = best + 1.7 - (c.shore - 14.0).max(0.0) * 0.4 + uneven;
            k[GREEN] = best + 3.8 - (c.shore - 4.0).max(0.0) * 0.62 + uneven;
            k[MUD] = best + 6.4 - c.shore * 1.5 + (c.noise(30.0, 68, 2) - 0.5) * 2.0;
        }
        k
    }
}

/// Golden sand between plateaus of tawny rock.
pub fn golden() -> Desert {
    Desert {
        sand: [rgb(212, 168, 108), rgb(234, 204, 152), rgb(196, 134, 82), rgb(128, 90, 62)],
        dune: [rgb(224, 184, 122), rgb(208, 162, 102), rgb(238, 208, 154)],
        cap: [rgb(222, 206, 172), rgb(202, 178, 138), rgb(236, 226, 200)],
        silt: [rgb(206, 182, 140), rgb(184, 158, 116), rgb(222, 204, 168)],
        rock: Rock {
            stone: rgb(196, 140, 90),
            blotch: rgb(220, 178, 122),
            dark: rgb(130, 84, 58),
            crack: rgb(66, 42, 34),
            beds: vec![(3.0, rgb(198, 138, 86)), (1.3, rgb(234, 212, 170)), (2.3, rgb(182, 118, 72)), (0.7, rgb(112, 70, 50)), (2.6, rgb(212, 158, 104)), (1.7, rgb(238, 222, 188)), (0.6, rgb(130, 82, 58))],
        },
        build: Build { block: 34.0, high: 0.55, flutes: 1.3, tufts: 2.2, knobs: 3.8, step: 5.0, sharp: 0.55, from: 0.34, full: 0.72, crags: (0.24, 0.72), patches: 0.35, dents: (4.0, 0.7), ripples: (5, 1.5), ..Build::default() },
        shade: [0.98, 0.90, 0.98],
        track: Track { path: rgb(230, 204, 158), rut: rgb(172, 132, 88), half: 0.52 },
        salts: 0.0,
        scrubs: 0.35,
    }
}

/// Red mesas over a dry river.
pub fn red() -> Desert {
    Desert {
        sand: [rgb(186, 131, 88), rgb(212, 176, 130), rgb(171, 100, 62), rgb(104, 68, 50)],
        dune: [rgb(200, 146, 98), rgb(182, 123, 80), rgb(218, 175, 124)],
        cap: [rgb(205, 186, 156), rgb(196, 156, 118), rgb(222, 212, 188)],
        silt: [rgb(214, 178, 142), rgb(192, 150, 114), rgb(228, 202, 172)],
        rock: Rock {
            stone: rgb(188, 102, 66),
            blotch: rgb(212, 142, 98),
            dark: rgb(112, 60, 48),
            crack: rgb(56, 32, 32),
            beds: vec![(3.2, rgb(194, 104, 66)), (1.4, rgb(226, 206, 180)), (2.4, rgb(174, 86, 56)), (0.7, rgb(94, 52, 44)), (2.2, rgb(208, 130, 88)), (2.1, rgb(212, 214, 200)), (0.6, rgb(114, 62, 50))],
        },
        shade: [0.98, 0.88, 1.0],
        track: Track { path: rgb(224, 172, 130), rut: rgb(156, 92, 62), half: 0.52 },
        scrubs: 0.25,
        ..golden()
    }
}

/// A basin of salt pans, pale and dusty.
pub fn pans() -> Desert {
    Desert {
        sand: [rgb(200, 174, 130), rgb(222, 204, 168), rgb(184, 142, 98), rgb(122, 98, 74)],
        dune: [rgb(216, 190, 144), rgb(198, 170, 124), rgb(232, 214, 176)],
        cap: [rgb(208, 198, 176), rgb(190, 166, 132), rgb(224, 218, 202)],
        silt: [rgb(206, 192, 164), rgb(186, 168, 138), rgb(222, 212, 190)],
        rock: Rock {
            stone: rgb(172, 134, 98),
            blotch: rgb(196, 166, 126),
            dark: rgb(112, 86, 68),
            crack: rgb(58, 44, 38),
            beds: vec![(3.0, rgb(178, 136, 96)), (1.5, rgb(222, 210, 184)), (2.2, rgb(160, 114, 78)), (0.7, rgb(100, 74, 58)), (2.6, rgb(194, 158, 118)), (1.8, rgb(228, 222, 204)), (0.6, rgb(118, 88, 68))],
        },
        track: Track { path: rgb(222, 206, 174), rut: rgb(160, 134, 100), half: 0.52 },
        salts: 0.9,
        scrubs: 0.45,
        ..golden()
    }
}
