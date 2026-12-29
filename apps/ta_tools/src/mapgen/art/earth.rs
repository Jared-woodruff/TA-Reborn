//! Real places: Australia, the United States, the world. Each part of the land wears the ground of its biome, by
//! how warm it is; snow lies on the peaks over the snow line, salt crusts the dry lakes, the deserts' rock is
//! bedded red, the poles' is dark.

use super::super::noise::smoothstep;
use super::{Build, Cover, KINDS, Lie, More, Painter, Rock, Water, World, rgb};

const FOREST: usize = 0;
const JUNGLE: usize = 1;
const TAIGA: usize = 2;
const PRAIRIE: usize = 3;
const SAVANNA: usize = 4;
const DESERT: usize = 5;
const STEPPE: usize = 6;
const TUNDRA: usize = 7;
const SNOW: usize = 8;
const SALT: usize = 9;
const BEACH: usize = 10;
const TUSSOCK: usize = 11;
const SCRUB: usize = 12;
const RUBBLE: usize = 13;
const DRIFT: usize = 14;
const EARTH: usize = 15;
const MEADOW: usize = 16;

pub fn painter() -> Painter {
    let stone = |stone, blotch, dark, crack| Rock { stone, blotch, dark, crack, beds: Vec::new() };
    let world = World {
        covers: vec![
            Cover::turf(&[rgb(58, 112, 36), rgb(76, 80, 40), rgb(108, 130, 52)]).with(TUSSOCK, EARTH, 0),
            Cover::turf(&[rgb(38, 100, 34), rgb(56, 70, 32), rgb(80, 132, 46)]).with(TUSSOCK, EARTH, 0),
            Cover::turf(&[rgb(63, 101, 46), rgb(76, 77, 45), rgb(102, 123, 65)]).with(TUSSOCK, EARTH, 0),
            Cover::turf(&[rgb(99, 124, 50), rgb(106, 95, 51), rgb(147, 149, 76)]).with(SCRUB, EARTH, 0),
            Cover::turf(&[rgb(148, 132, 62), rgb(144, 104, 60), rgb(194, 172, 98)]).with(SCRUB, EARTH, 1),
            Cover::new(vec![(rgb(198, 142, 92), 0.36), (rgb(218, 180, 130), 0.20), (rgb(182, 112, 70), 0.20), (rgb(148, 98, 66), 0.12), (rgb(230, 204, 162), 0.07), (rgb(110, 74, 54), 0.05)], 0.05).with(RUBBLE, RUBBLE, 1),
            Cover::new(vec![(rgb(178, 156, 114), 0.36), (rgb(200, 182, 142), 0.20), (rgb(142, 130, 82), 0.22), (rgb(130, 108, 76), 0.12), (rgb(218, 206, 172), 0.06), (rgb(100, 84, 62), 0.04)], 0.06).with(RUBBLE, EARTH, 1),
            Cover::turf(&[rgb(122, 116, 76), rgb(104, 88, 66), rgb(156, 152, 116)]).with(DRIFT, EARTH, 2),
            Cover::new(vec![(rgb(224, 236, 252), 0.46), (rgb(208, 223, 248), 0.22), (rgb(248, 251, 255), 0.20), (rgb(192, 208, 242), 0.12)], 0.025).with(DRIFT, DRIFT, 2),
            Cover { more: More::Polygons { colour: rgb(255, 253, 246), size: 16.0, wide: 0.08 }, dents: 0.4, ..Cover::loose(&[rgb(230, 222, 208), rgb(212, 198, 178), rgb(244, 239, 229)], 0.04) }.with(SALT, RUBBLE, 1),
            Cover::loose(&[rgb(222, 206, 164), rgb(200, 180, 138), rgb(240, 230, 200)], 0.05).with(BEACH, EARTH, 0),
            Cover::turf(&[rgb(48, 98, 38), rgb(62, 68, 36), rgb(82, 126, 60)]).with(TUSSOCK, EARTH, 0),
            Cover::turf(&[rgb(122, 118, 62), rgb(114, 90, 56), rgb(166, 150, 92)]).with(SCRUB, EARTH, 0),
            Cover::new(vec![(rgb(194, 128, 84), 0.34), (rgb(216, 170, 122), 0.20), (rgb(172, 98, 62), 0.24), (rgb(138, 82, 58), 0.14), (rgb(104, 64, 50), 0.08)], 0.08).with(RUBBLE, RUBBLE, 1),
            Cover { ripples: 0.3, ..Cover::new(vec![(rgb(210, 224, 246), 0.42), (rgb(186, 200, 236), 0.24), (rgb(238, 245, 255), 0.18), (rgb(150, 156, 178), 0.16)], 0.04) }.with(DRIFT, DRIFT, 2),
            Cover::loose(&[rgb(116, 92, 60), rgb(90, 70, 48), rgb(144, 118, 80)], 0.12).with(TUSSOCK, EARTH, 0),
            Cover::turf(&[rgb(80, 113, 47), rgb(90, 86, 48), rgb(125, 137, 70)]).with(TUSSOCK, EARTH, 0),
        ],
        rocks: vec![
            stone(rgb(126, 121, 114), rgb(144, 134, 114), rgb(90, 87, 85), rgb(38, 35, 33)),
            Rock {
                beds: vec![(3.0, rgb(196, 118, 76)), (1.3, rgb(226, 198, 160)), (2.3, rgb(176, 96, 62)), (0.7, rgb(100, 60, 48)), (2.4, rgb(208, 142, 98)), (1.6, rgb(216, 208, 186)), (0.6, rgb(118, 70, 54))],
                ..stone(rgb(188, 118, 78), rgb(212, 154, 106), rgb(118, 70, 54), rgb(58, 36, 34))
            },
            stone(rgb(92, 90, 104), rgb(112, 108, 118), rgb(64, 62, 80), rgb(26, 25, 38)),
        ],
        build: Build { block: 36.0, flutes: 1.6, tufts: 3.0, knobs: 4.4, from: 0.46, full: 0.92, crags: (0.28, 0.82), patches: 0.9, dents: (4.0, 0.4), ..Build::default() },
        water: Water {
            stops: vec![(0.0, rgb(140, 176, 164)), (2.0, rgb(84, 146, 164)), (7.0, rgb(50, 112, 154)), (16.0, rgb(34, 84, 132)), (34.0, rgb(24, 64, 110)), (60.0, rgb(18, 50, 92))],
            ragged: 6.0,
            dash: (rgb(72, 130, 174), 0.42),
            dots: 0.12,
            flecks: Vec::new(),
        },
        shade: [0.94, 0.95, 1.04],
        track: None,
        steel: None,
        paving: None,
    };
    Painter { world, lay: Box::new(lay) }
}

fn lay(c: &Lie) -> [f32; KINDS] {
    let mut k = [-9.0; KINDS];
    let Some(geo) = c.land.geo.as_ref() else {
        k[FOREST] = 0.0;
        return k;
    };
    let patch = c.noise(95.0, 35, 3);
    // How warm, its bounds wandering; and the biomes, theirs wandering some ten cells either way, each by a little noise
    // of its own as well. (At the coast the cell's own: the water has none.)
    let warm = geo.warmth.data[c.cell] + 0.05 * (c.noise(420.0, 0x92, 3) * 2.0 - 1.0);
    let wander = |which: u32| (c.noise(260.0, which, 3) * 2.0 - 1.0) * 14.0;
    let mut b = geo.biome_at(c.land.w, c.land.h, c.x / 16.0 + wander(0x94), c.z / 16.0 + wander(0x95));
    if b.iter().sum::<f32>() < 0.98 {
        b = geo.biome[c.cell];
    }
    let of = |n: usize| (b[n] + 0.05 * (c.noise(320.0, 0xA0 + n as u32, 3) * 2.0 - 1.0) + 0.04 * (c.noise(110.0, 0xB0 + n as u32, 3) * 2.0 - 1.0)) * 14.0;
    let (forest, grass, desert, cold) = (of(0), of(1), of(2), of(3));
    // (Within a biome by how warm it is.)
    let step = |a: f32, x: f32| (x - a) * 16.0;
    let within = |s: f32| s.min(1.0);
    k[JUNGLE] = forest + within(step(0.72, warm));
    k[TAIGA] = forest + within(step(warm, 0.34));
    k[FOREST] = forest + 0.02;
    k[SAVANNA] = grass + within(step(0.66, warm));
    // Where the woods end the grass begins greener: meadows, then prairie, and only then the savanna's straw.
    k[PRAIRIE] = grass + 0.02 + 1.7 * smoothstep(-3.6, -1.6, forest - grass);
    k[MEADOW] = forest.min(grass) + 1.9;
    k[DESERT] = desert + within(step(0.42, warm));
    k[STEPPE] = desert + 0.02;
    // Where the green meets the desert the land dries out by steps: scrub, then steppe.
    let green = forest.max(grass);
    k[SCRUB] = green.min(desert) + 1.9;
    k[STEPPE] = k[STEPPE].max(desert + 1.7 * smoothstep(-3.6, -1.6, green - desert));
    k[TUNDRA] = cold + 0.02;
    k[SNOW] = cold + within(step(warm, 0.06));
    // Bare earth in the grass here and there.
    k[EARTH] = grass.max(forest) + (patch - 0.70) * 5.0;
    let best = k.iter().fold(f32::MIN, |a, &v| a.max(v));
    if geo.pans.get(c.cell).copied().unwrap_or(false) {
        k[SALT] = best + 3.0;
    }
    if c.over < 8.0 && c.shore < 9.0 && warm > 0.2 {
        k[BEACH] = best + 1.3 - c.over * 0.22 - c.shore * 0.10 + (patch - 0.5) * 1.6;
    }
    // Snow on the peaks, its line wandering.
    let line = geo.snow_line + 10.0 * (c.noise(140.0, 0x93, 3) * 2.0 - 1.0) - 18.0 * (warm - 0.5);
    let snowy = smoothstep(line - 4.0, line + 6.0, c.height);
    if snowy > 0.0 {
        k[SNOW] = k[SNOW].max(best - 1.5 + 3.0 * snowy);
    }
    k
}
