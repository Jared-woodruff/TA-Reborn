//! Green worlds, temperate and tropical: turf, rank and dry, bare earth, the floor of the woods, heath, marsh, sand
//! and shingle.

use super::super::noise::smoothstep;
use super::{Build, Cover, KINDS, Lie, Painter, Rgb, Rock, Track, Water, World, mix, rgb};

// The kinds of ground, as `lay` numbers them.
const TURF: usize = 0;
const LUSH: usize = 1;
const DRY: usize = 2;
const EARTH: usize = 3;
const LITTER: usize = 4;
const SAND: usize = 5;
const HEATH: usize = 6;
const ROUGH: usize = 7;
const MARSH: usize = 8;

/// A green world's colours: of each ground its own, what is between, and its lights.
#[derive(Clone)]
pub struct Wild {
    pub turf: [Rgb; 3],
    pub lush: [Rgb; 3],
    pub dry: [Rgb; 3],
    pub earth: [Rgb; 3],
    pub litter: [Rgb; 3],
    pub sand: [Rgb; 3],
    pub heath: [Rgb; 3],
    /// Turf in tussocks, on the slopes and in patches.
    pub rough: [Rgb; 3],
    pub marsh: [Rgb; 3],
    pub rock: Rock,
    pub water: Water,
    pub build: Build,
    pub track: Track,
    /// How far above the sea the shore is sand (height units), and how far from it (cells).
    pub beach: f32,
    pub beach_cells: f32,
    /// How wet the land is besides (what grows lush), how much of it is heath, and marsh by its waters.
    pub wetness: f32,
    pub heaths: f32,
    pub marshes: f32,
}

impl Wild {
    pub fn painter(self) -> Painter {
        let w = self;
        // (One meadow, greener here and drier there: no patches.)
        let near = |c: &[Rgb; 3], share: f32| std::array::from_fn::<Rgb, 3, _>(|i| mix(w.turf[i], c[i], share));
        let world = World {
            covers: vec![
                Cover::turf(&w.turf).with(ROUGH, EARTH, 0),
                Cover::turf(&near(&w.lush, 0.5)).with(ROUGH, EARTH, 0),
                Cover::turf(&near(&w.dry, 0.55)).with(ROUGH, EARTH, 0),
                Cover::loose(&w.earth, 0.12).with(ROUGH, EARTH, 0),
                Cover::loose(&w.litter, 0.14).with(ROUGH, EARTH, 0),
                Cover::loose(&w.sand, 0.05).with(SAND, EARTH, 0),
                Cover::loose(&w.heath, 0.14).with(ROUGH, EARTH, 0),
                Cover::turf(&w.rough).with(ROUGH, EARTH, 0),
                Cover::turf(&w.marsh).with(ROUGH, EARTH, 0),
            ],
            rocks: vec![w.rock.clone()],
            build: w.build.clone(),
            water: w.water.clone(),
            shade: [0.92, 0.98, 1.04],
            track: Some(w.track),
            steel: None,
            paving: None,
        };
        Painter { world, lay: Box::new(move |c| w.lay(c)) }
    }

    /// How strongly each kind lies at a cell.
    fn lay(&self, c: &Lie) -> [f32; KINDS] {
        let region = c.noise(1500.0, 33, 3);
        let fields = c.noise(380.0, 34, 4);
        let patch = c.noise(95.0, 35, 3);
        let wet = c.moist * 0.5 + region * 0.35 + (fields - 0.5) * 0.7 + (patch - 0.5) * 0.22 + self.wetness + 0.08;
        let mut k = [-9.0; KINDS];
        k[TURF] = 0.0;
        k[LUSH] = (wet - 0.64) * 3.0;
        k[DRY] = (0.30 - wet) * 3.0;
        k[HEATH] = (smoothstep(60.0, 140.0, c.over) * 0.5 + patch * 0.5 + (0.5 - wet) * 0.6 + self.heaths - 0.86) * 4.0;
        k[EARTH] = (patch * 0.6 + (0.5 - wet) * 0.6 - 0.72) * 4.0;
        if c.forest > 0.0 {
            k[LITTER] = (c.forest - 0.24 + (patch - 0.5) * 0.25) * 1.8;
        }
        if c.shore < 7.0 && c.over < 9.0 {
            k[MARSH] = (fields * 0.6 + patch * 0.5 + self.marshes - 0.95 - c.lean) * 4.0;
        }
        if c.over < self.beach * 2.0 && c.shore < self.beach_cells * 1.5 {
            k[SAND] = 1.6 - (c.over / self.beach.max(0.1)) * 1.1 - (c.shore / self.beach_cells) * 0.8 + (patch - 0.5) * 1.6;
        }
        k
    }
}

/// An old wood's colours: temperate land.
pub fn woodland() -> Wild {
    Wild {
        turf: [rgb(58, 112, 34), rgb(76, 80, 40), rgb(108, 128, 50)],
        lush: [rgb(46, 106, 34), rgb(58, 76, 36), rgb(86, 130, 48)],
        dry: [rgb(74, 114, 38), rgb(88, 86, 44), rgb(126, 134, 60)],
        earth: [rgb(94, 78, 50), rgb(72, 60, 40), rgb(118, 100, 66)],
        litter: [rgb(52, 92, 32), rgb(64, 64, 34), rgb(92, 100, 44)],
        sand: [rgb(166, 150, 108), rgb(140, 126, 90), rgb(188, 176, 134)],
        heath: [rgb(76, 90, 42), rgb(76, 70, 40), rgb(116, 104, 64)],
        rough: [rgb(48, 98, 36), rgb(62, 68, 36), rgb(80, 128, 60)],
        marsh: [rgb(72, 92, 40), rgb(56, 62, 34), rgb(118, 118, 62)],
        rock: Rock { stone: rgb(122, 117, 110), blotch: rgb(140, 130, 110), dark: rgb(88, 85, 82), crack: rgb(36, 34, 31), beds: Vec::new() },
        water: Water {
            stops: vec![(0.0, rgb(104, 118, 92)), (2.0, rgb(72, 118, 124)), (8.0, rgb(44, 92, 128)), (20.0, rgb(26, 66, 108)), (44.0, rgb(18, 50, 90))],
            ragged: 5.0,
            dash: (rgb(66, 116, 152), 0.34),
            dots: 0.09,
            flecks: Vec::new(),
        },
        build: Build::default(),
        track: Track { path: rgb(128, 106, 68), rut: rgb(84, 70, 46), half: 0.55 },
        beach: 4.0,
        beach_cells: 10.0,
        wetness: 0.05,
        heaths: 0.0,
        marshes: 0.0,
    }
}

/// A mossy vale: deeper greens, the rock grown over.
pub fn moss() -> Wild {
    Wild {
        turf: [rgb(50, 106, 38), rgb(64, 76, 38), rgb(96, 126, 52)],
        lush: [rgb(38, 98, 40), rgb(50, 72, 36), rgb(76, 128, 56)],
        dry: [rgb(64, 110, 40), rgb(76, 82, 42), rgb(112, 132, 60)],
        litter: [rgb(46, 88, 34), rgb(58, 60, 34), rgb(84, 98, 46)],
        rough: [rgb(42, 94, 42), rgb(54, 66, 38), rgb(74, 124, 70)],
        rock: Rock { stone: rgb(112, 113, 104), blotch: rgb(102, 118, 84), dark: rgb(80, 82, 76), crack: rgb(32, 34, 28), beds: Vec::new() },
        wetness: 0.12,
        marshes: 0.12,
        ..woodland()
    }
}

/// Timber country: cool ridges, thin grass, grey rock.
pub fn timber() -> Wild {
    Wild {
        turf: [rgb(72, 112, 42), rgb(86, 84, 46), rgb(122, 130, 60)],
        lush: [rgb(54, 106, 42), rgb(68, 78, 42), rgb(96, 128, 56)],
        dry: [rgb(88, 114, 48), rgb(98, 90, 50), rgb(136, 136, 72)],
        heath: [rgb(84, 94, 50), rgb(82, 74, 46), rgb(122, 108, 74)],
        rough: [rgb(60, 98, 42), rgb(70, 70, 42), rgb(94, 128, 68)],
        rock: Rock { stone: rgb(128, 128, 129), blotch: rgb(146, 140, 130), dark: rgb(90, 92, 98), crack: rgb(36, 37, 42), beds: Vec::new() },
        wetness: -0.04,
        heaths: 0.12,
        ..woodland()
    }
}

/// The rainforest: dark greens over red earth, brown rivers.
pub fn jungle() -> Wild {
    Wild {
        turf: [rgb(46, 106, 34), rgb(72, 74, 34), rgb(100, 134, 44)],
        lush: [rgb(32, 96, 34), rgb(48, 68, 30), rgb(72, 130, 46)],
        dry: [rgb(64, 110, 36), rgb(84, 78, 38), rgb(116, 138, 52)],
        earth: [rgb(112, 76, 46), rgb(84, 56, 36), rgb(138, 100, 62)],
        litter: [rgb(42, 86, 32), rgb(60, 56, 30), rgb(82, 100, 42)],
        sand: [rgb(176, 148, 102), rgb(146, 118, 80), rgb(198, 176, 130)],
        heath: [rgb(88, 88, 40), rgb(76, 62, 34), rgb(116, 104, 58)],
        rough: [rgb(38, 90, 34), rgb(58, 60, 30), rgb(70, 124, 56)],
        marsh: [rgb(60, 88, 36), rgb(50, 54, 30), rgb(108, 116, 56)],
        rock: Rock { stone: rgb(116, 108, 96), blotch: rgb(104, 112, 78), dark: rgb(82, 76, 70), crack: rgb(34, 30, 26), beds: Vec::new() },
        water: Water {
            stops: vec![(0.0, rgb(102, 104, 66)), (2.0, rgb(70, 100, 78)), (8.0, rgb(40, 82, 86)), (20.0, rgb(24, 60, 80)), (44.0, rgb(16, 44, 66))],
            ragged: 5.0,
            dash: (rgb(62, 112, 118), 0.38),
            dots: 0.12,
            flecks: Vec::new(),
        },
        track: Track { path: rgb(134, 96, 60), rut: rgb(86, 60, 40), half: 0.55 },
        wetness: 0.10,
        marshes: 0.22,
        ..woodland()
    }
}

/// Islands in a warm sea: cream sand, bright greens, a blue sea turquoise in its shallows.
pub fn isles() -> Wild {
    Wild {
        turf: [rgb(62, 120, 40), rgb(86, 90, 44), rgb(120, 142, 58)],
        lush: [rgb(44, 110, 40), rgb(60, 80, 38), rgb(86, 138, 54)],
        dry: [rgb(86, 124, 46), rgb(104, 100, 52), rgb(144, 152, 74)],
        earth: [rgb(126, 102, 66), rgb(98, 78, 52), rgb(154, 130, 88)],
        litter: [rgb(54, 96, 36), rgb(70, 70, 38), rgb(98, 112, 50)],
        sand: [rgb(230, 220, 186), rgb(208, 190, 150), rgb(246, 240, 218)],
        heath: [rgb(92, 112, 48), rgb(94, 86, 46), rgb(136, 130, 72)],
        rough: [rgb(54, 106, 40), rgb(74, 76, 40), rgb(92, 138, 62)],
        rock: Rock { stone: rgb(140, 129, 112), blotch: rgb(160, 144, 116), dark: rgb(100, 91, 82), crack: rgb(44, 38, 32), beds: Vec::new() },
        water: Water {
            stops: vec![(0.0, rgb(150, 188, 172)), (2.0, rgb(92, 158, 170)), (7.0, rgb(54, 120, 160)), (16.0, rgb(36, 90, 138)), (34.0, rgb(26, 68, 114)), (60.0, rgb(20, 54, 96))],
            ragged: 6.0,
            dash: (rgb(68, 126, 170), 0.34),
            dots: 0.11,
            flecks: Vec::new(),
        },
        track: Track { path: rgb(172, 148, 100), rut: rgb(124, 102, 68), half: 0.55 },
        beach: 7.0,
        beach_cells: 13.0,
        wetness: 0.04,
        heaths: 0.0,
        marshes: 0.0,
        ..woodland()
    }
}

/// Rocky islands in a grey-green sea.
pub fn storm() -> Wild {
    Wild {
        turf: [rgb(66, 112, 44), rgb(84, 84, 46), rgb(116, 130, 62)],
        lush: [rgb(48, 104, 42), rgb(62, 76, 40), rgb(88, 130, 58)],
        sand: [rgb(204, 192, 160), rgb(178, 162, 130), rgb(224, 216, 192)],
        rock: Rock { stone: rgb(124, 122, 120), blotch: rgb(142, 134, 118), dark: rgb(86, 86, 90), crack: rgb(34, 34, 38), beds: Vec::new() },
        water: Water {
            stops: vec![(0.0, rgb(126, 160, 150)), (2.0, rgb(78, 134, 148)), (7.0, rgb(46, 102, 140)), (16.0, rgb(32, 78, 122)), (34.0, rgb(24, 60, 102)), (60.0, rgb(18, 48, 86))],
            ragged: 6.0,
            dash: (rgb(74, 124, 156), 0.38),
            dots: 0.10,
            flecks: Vec::new(),
        },
        beach: 5.0,
        beach_cells: 9.0,
        heaths: 0.08,
        ..isles()
    }
}

/// Two coasts and an ocean: pale beaches under temperate green.
pub fn coasts() -> Wild {
    Wild {
        turf: [rgb(62, 116, 38), rgb(82, 86, 42), rgb(114, 134, 54)],
        lush: [rgb(46, 106, 38), rgb(60, 78, 38), rgb(86, 132, 52)],
        sand: [rgb(218, 206, 170), rgb(194, 178, 140), rgb(238, 230, 204)],
        rock: Rock { stone: rgb(132, 124, 112), blotch: rgb(152, 140, 116), dark: rgb(94, 88, 82), crack: rgb(40, 36, 32), beds: Vec::new() },
        beach: 6.0,
        beach_cells: 11.0,
        marshes: 0.04,
        ..isles()
    }
}
