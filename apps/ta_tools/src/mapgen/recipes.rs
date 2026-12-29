//! The maps there are, and how each is made: its size, land, colours, features and weather.
//! Each theme comes as a duel (12 x 12, two players), a team map (20 x 20) and a large one
//! (28 x 28), the menu's three battlefields (32 x 32) apart.

use super::art::{Paint, desert, earth, hull, lava, snow, space, wild};
use super::coasts::{Bank, Coastal, Coasts, Isle};
use super::decks::{Decks, Kind};
use super::geo::Geo;
use super::place::{EarthKit, Kit, Village};
use super::terrain::Shape;
use super::weather::Weather;

/// A map to make: its land, colours and features, and what its OTA says.
pub struct Recipe {
    pub name: &'static str,
    pub planet: &'static str,
    /// What the menus say of it (TA's way: the size first, the players last).
    pub description: String,
    pub shape: Shape,
    /// How its land is weathered once everything stands on it.
    pub weather: Weather,
    pub paint: Paint,
    pub kit: Kit,
    /// Tracks worn between the bases and the middle.
    pub tracks: bool,
    /// Wind (TA's units, min and max), tides, sun.
    pub wind: (u32, u32),
    pub tidal: u32,
    pub solar: u32,
    pub surface_metal: u32,
    /// How many places among its crags have a tile of their own; the others show rubble they share (0: by its size,
    /// [`crags`]). What no other place can show, a coast or a track, has its own whatever this says.
    pub crags: usize,
    /// What a moho mine digs (TA's metal worlds: as much as the surface gives).
    pub moho_metal: u32,
    /// Gravity (TA's 112 a world's; less on the rocks in space: shells fly further).
    pub gravity: u32,
}

/// The maps there are, by id.
pub const IDS: &[&str] = &[
    "highland-rift",
    "cinder-basin",
    "sapphire-reach",
    // Forests.
    "mossvale",
    "timberline",
    "greenmantle",
    // Deserts.
    "sunscar-dunes",
    "redstone-mesas",
    "mirage-basin",
    // Islands.
    "twin-reefs",
    "crescent-keys",
    "stormbreak-archipelago",
    "shore-to-shore-reborn",
    // Lava.
    "embergate",
    "furnace-caldera",
    "obsidian-wastes",
    // Metal.
    "foundry-deck",
    "reactor-grid",
    "hammerfall-works",
    // Space.
    "rift-belt",
    "lagrange-station",
    "starfall-expanse",
    // Seasonal: Christmas and the New Year.
    "frostfall-hollow",
    "hollyridge",
    "midnight-square",
    "first-light-peaks",
    // Real places.
    "australia",
    "united-states",
    "the-world",
];

/// Cells across a map `units` of TA's size long (a unit is 512 pixels, 32 cells).
const fn cells(units: usize) -> usize {
    units * 32
}

/// How many places among the crags of a map `w` x `h` cells have a tile of their own: 4,000 on one of 1024 x 1024, on a
/// smaller one by the root of its area (a duel is looked at as closely as a great map). With more little is gained to the
/// eye, and every tile weighs in the download.
fn crags(w: usize, h: usize) -> usize {
    (4_000.0 * ((w * h) as f64).sqrt() / 1024.0).round() as usize
}

/// A description as TA's skirmish maps have them: "12 X 12  <what it is>. Up to 2 players."
fn describe(shape: &Shape, text: &str) -> String {
    format!("{} X {}  {text} Up to {} players.", shape.w / 32, shape.h / 32, shape.players)
}

/// How the worlds' land weathers: temperate land.
fn temperate() -> Weather {
    Weather { cliffs: 1.0, shores: 0.7, crests: 0.9, tors: 300.0, flat: 0.0, hills: 24.0, stacks: 8.0, mounds: 1100.0, heaps: 0.0, pools: 90.0, rims: 0.0, craters: 0.0, round: 0.0 }
}

/// Islands: coves and points, rocks standing off them.
fn isles() -> Weather {
    Weather { shores: 1.0, tors: 260.0, hills: 20.0, stacks: 20.0, mounds: 800.0, pools: 40.0, ..temperate() }
}

/// Deserts: buttes, their tops level.
fn arid() -> Weather {
    Weather { cliffs: 1.0, shores: 0.4, crests: 0.45, tors: 380.0, flat: 0.75, hills: 18.0, stacks: 0.0, mounds: 260.0, heaps: 0.0, pools: 0.0, rims: 0.0, craters: 0.0, round: 0.0 }
}

/// Lava worlds.
fn scorched() -> Weather {
    Weather { cliffs: 1.0, shores: 0.8, crests: 1.0, tors: 420.0, flat: 0.0, hills: 18.0, stacks: 14.0, mounds: 100.0, heaps: 2400.0, pools: 900.0, rims: 1.0, craters: 0.0, round: 1.0 }
}

/// Rocks in space.
fn airless() -> Weather {
    Weather { cliffs: 0.9, shores: 0.0, crests: 0.6, tors: 200.0, flat: 0.0, hills: 12.0, stacks: 0.0, mounds: 300.0, heaps: 0.0, pools: 0.0, rims: 0.0, craters: 3200.0, round: 0.0 }
}

/// Winter's land, under its snow.
fn frosted() -> Weather {
    Weather { cliffs: 0.9, shores: 0.5, crests: 0.9, tors: 320.0, flat: 0.0, hills: 24.0, stacks: 0.0, mounds: 800.0, heaps: 0.0, pools: 0.0, rims: 0.0, craters: 0.0, round: 0.0 }
}

/// The real places: their coasts as they are.
fn charted() -> Weather {
    Weather { cliffs: 1.0, shores: 0.16, crests: 0.8, tors: 240.0, flat: 0.2, hills: 16.0, stacks: 0.0, mounds: 700.0, heaps: 0.0, pools: 0.0, rims: 0.0, craters: 0.0, round: 0.0 }
}

/// The green worlds' features.
fn green_kit(forest: f32, cover: f32) -> Kit {
    Kit {
        trees: vec!["Tree1", "Tree2", "Tree3", "Tree4", "Tree5", "Tree6"],
        shrubs: vec!["Shrub1", "Shrub2", "Shrub3"],
        rocks_small: vec!["Rock07", "Rock08", "Rock09", "Rock10", "Rock11", "Rock12", "Rock13", "Rock07a", "Rock09a", "Rock11b"],
        rocks_big: vec![("Rock", 4, 3), ("Rock1a", 4, 3), ("Rock2", 3, 3), ("Rock2b", 3, 3), ("Rock3", 3, 2), ("Rock4", 2, 2), ("Rock05", 2, 2), ("Rock06a", 2, 2)],
        metal: vec!["RockMetal", "RockMetal1", "RockMetal2", "RockMetal3"],
        vents: vec!["Geothermal", "GreenVent01", "GreenVent02", "GreenVent03"],
        forest,
        cover,
        ..Kit::default()
    }
}

/// The desert worlds' features.
fn desert_kit() -> Kit {
    Kit {
        rocks_big: vec![("DryRock01", 4, 3), ("DryRock03", 2, 2), ("DryRock04", 3, 4), ("DryRock07", 3, 3), ("DryRock08", 2, 2), ("DryRock10", 4, 4), ("DryRock12", 3, 3), ("DryRock15", 3, 3)],
        rocks_small: vec!["DryRock05"],
        metal: vec!["DryMetal01", "DryMetal02", "DryMetal03", "DryMetalB01", "DryMetalB02"],
        vents: vec!["DryVent01", "DryVent02", "DryVent03", "DryVent04"],
        ruins: vec![("DryRuin01", 4, 4), ("DryRuin02", 3, 3), ("DryRuin04", 1, 2), ("DryRuin05", 2, 3), ("DryRuin06", 3, 2), ("DryRuin09", 3, 3), ("DryRuin14", 5, 5), ("DryRuin16", 5, 2), ("DryRuin17", 2, 3), ("DryRuin11", 5, 4)],
        ruin_density: 60.0,
        grove: vec!["Palm01", "Palm02", "Palm03", "Palm04", "Palm05", "Palm06"],
        base_metal: 6,
        metal_fields: 1.2,
        ..Kit::default()
    }
}

/// The archipelago worlds' features, the sea's own among them.
fn isle_kit() -> Kit {
    let mut reef: Vec<(&'static str, usize, usize)> = vec![
        ("AquaCoral02", 2, 2),
        ("AquaCoral03", 2, 2),
        ("AquaCoral04", 2, 2),
        ("AquaCoral05", 2, 2),
        ("AquaCoral06", 2, 2),
        ("aquacoral07", 2, 2),
        ("aquacoral08", 2, 2),
        ("aquacoral09", 2, 2),
        ("aquacoral10", 2, 2),
        ("aquacoral12", 2, 2),
        ("aquacoral14", 2, 2),
        ("aquacoral16", 2, 2),
    ];
    reef.extend([("anemone01", 2, 2), ("anemone04", 2, 2), ("anemone07", 2, 2), ("anemone10", 2, 2), ("anemone13", 2, 2), ("anemone18", 2, 2), ("anemone22", 2, 2), ("anemone27", 2, 2), ("anemone31", 2, 2), ("anemone36", 2, 2)]);
    Kit {
        trees: vec!["ArchiTree01", "ArchiTree02", "ArchiTree03", "ArchiTree04", "ArchiTree05", "ArchiTree06", "Palm01", "Palm02", "Palm03", "Palm04", "Palm05", "Palm06"],
        shrubs: vec!["ArchiFoliage01", "ArchiFoliage02", "ArchiFoliage03", "ArchiFoliage04", "ArchiFoliage05", "ArchiFoliage06"],
        rocks_small: vec!["Rock07", "Rock09", "Rock11", "Rock12"],
        rocks_big: vec![("Rock2", 3, 3), ("Rock3", 3, 2), ("Rock4", 2, 2), ("Rock05", 2, 2)],
        metal: vec!["ArchMetal1", "ArchMetal2", "ArchMetal3", "ArchMetalB1", "ArchMetalB2", "ArchMetalB3"],
        vents: vec!["ArchiVent01", "ArchiVent02"],
        forest: 0.4,
        cover: 0.0,
        glades: 0.5,
        clearing: 48.0,
        base_metal: 6,
        metal_fields: 1.3,
        reef,
        reef_density: 260.0,
        sea_metal: vec!["ArchiAquaOre1", "ArchiAquaOre2", "ArchiAquaOre3"],
        sea_metal_every: 7.0,
        ..Kit::default()
    }
}

/// The lava worlds' features.
fn lava_kit(landmarks: f32) -> Kit {
    Kit {
        rocks_big: vec![("LavaRockB017", 2, 2), ("LavaRockC012", 3, 2), ("LavaRockC008", 4, 4), ("LavaRockC005", 4, 4), ("LavaRockB012", 4, 4), ("LavaRockC015", 4, 3), ("LavaRockA005", 3, 3), ("LavaRockA016", 2, 2)],
        metal: vec!["LavaMetal1", "LavaMetal2", "LavaMetal3"],
        vents: vec!["Lavavent001", "Lavavent002", "Lavavent003", "Lavavent004", "Lavavent005", "Lavavent006", "Lavavent007", "Lavavent008"],
        landmarks: vec![("LavaSpire006A", 5, 4), ("LavaSpire006C", 6, 5), ("LavaSpire008A", 7, 5), ("LavaSpire003", 7, 7), ("LavaNode015", 3, 3), ("LavaNode010", 4, 4), ("LavaNode003D", 4, 4), ("LavaNode005", 6, 6)],
        landmark_density: landmarks,
        base_metal: 6,
        metal_fields: 1.3,
        ..Kit::default()
    }
}

/// The metal worlds' features: comm towers, pipes and steam vents (no deposits: the plating
/// gives metal anywhere).
fn metal_kit(towers: f32, pipes: f32) -> Kit {
    Kit {
        landmarks: vec![("MetalTower01", 5, 5), ("MetalTower02", 5, 5), ("MetalTower03", 8, 7), ("MetalTower04", 7, 7), ("MetalTower05", 5, 5), ("MetalTower06", 5, 5), ("MetalTower07", 6, 5), ("MetalTower08", 5, 6), ("MetalTower11", 5, 5), ("MetalTower12", 5, 5), ("MetalTower13", 5, 5), ("MetalTower14", 5, 5)],
        landmark_density: towers,
        ruins: vec![("Pipe01", 7, 4), ("Pipe02", 6, 4), ("Pipe03", 8, 5), ("Pipe05", 3, 3), ("Pipe06", 5, 4), ("Pipe07", 4, 4), ("Pipe09", 7, 2), ("Pipe10", 7, 2), ("Pipe11", 3, 3), ("Pipe13", 7, 5), ("Pipe14", 4, 2), ("Pipe15", 4, 3), ("Pipe17", 4, 2)],
        ruin_density: pipes,
        vents: vec!["MetalVent01", "MetalVent02", "MetalVent03", "MetalVent04", "MetalVent05", "MetalVent06"],
        vent_size: 3,
        ..Kit::default()
    }
}

/// The moon's features: boulders and craters, ore.
fn moon_kit(boulders: f32) -> Kit {
    Kit {
        rocks_small: vec!["MoonRock01", "MoonRock02", "MoonRock03", "MoonRock04", "MoonRock05"],
        rocks_big: vec![("MoonRock06", 3, 1), ("MoonRock07", 3, 2), ("MoonRock08", 3, 3), ("MoonRock09", 3, 3), ("MoonRock10", 3, 4), ("MoonRock12", 4, 4), ("MoonRock14", 4, 4), ("MoonRock16", 4, 4)],
        metal: vec!["MoonMetal01", "MoonMetal02", "MoonMetal03", "MoonMetalDark01", "MoonMetalDark02", "MoonMetalDark03"],
        landmarks: vec![("MoonRock15", 6, 6), ("MoonRock17", 5, 5), ("MoonRock19", 6, 7), ("MoonRock13", 5, 5), ("MoonCrater06", 8, 8), ("MoonCrater08", 7, 6)],
        landmark_density: boulders,
        base_metal: 6,
        metal_fields: 1.6,
        corridor: true,
        ..Kit::default()
    }
}

/// A Christmas village: the great fir in its square, cottages, lanterns, snowmen, presents, ice
/// sculptures and a sleigh, decorated firs at its edge.
fn christmas(density: f32) -> Village {
    Village {
        centre: ("GreatFir", 4, 4),
        houses: vec![("Cottage1", 4, 4), ("Cottage2", 4, 4), ("Cottage3", 4, 4)],
        lamps: vec!["StreetLantern"],
        decorations: vec![("Snowman1", 1, 1), ("Presents1", 2, 2), ("IceStar", 2, 2), ("Snowman2", 1, 1), ("Presents2", 2, 2), ("Sleigh", 3, 2), ("IceFir", 2, 2), ("IceLanterns", 1, 1)],
        firs: vec!["FestiveFir1", "FestiveFir2"],
        density,
        ..Village::default()
    }
}

/// A New Year's village: a clock tower in its square, fireworks round it waiting for midnight,
/// strings of lanterns, ice lanterns.
fn new_year(density: f32, middle: bool) -> Village {
    Village {
        centre: ("ClockTower", 4, 4),
        houses: vec![("Cottage3", 4, 4), ("Cottage1", 4, 4), ("Cottage2", 4, 4)],
        lamps: vec!["StreetLantern"],
        decorations: vec![("IceLanterns", 1, 1), ("Snowman1", 1, 1), ("IceStar", 2, 2), ("Presents1", 2, 2), ("IceLanterns", 1, 1), ("Snowman2", 1, 1)],
        fireworks: vec![("Fireworks1", 2, 1), ("Fireworks2", 2, 1)],
        strings: vec![("LanternString", 3, 1)],
        firs: vec!["FestiveFir2"],
        density,
        middle,
    }
}

/// A winter world's features: TA Reborn's own snowy firs and boulders, the ice world's metal and
/// vents, and its villages.
fn winter_kit(forest: f32, cover: f32, village: Village) -> Kit {
    Kit {
        trees: vec!["SnowPine1", "SnowPine2", "SnowPine3"],
        rocks_big: vec![("SnowRock1", 2, 2), ("SnowRock2", 2, 2), ("SnowRock3", 3, 3)],
        metal: vec!["IceMetal01", "IceMetal02", "IceMetal03"],
        vents: vec!["IceVent01", "IceVent02", "IceVent03", "IceVent04"],
        forest,
        cover,
        glades: 0.55,
        clearing: 50.0,
        base_metal: 6,
        metal_fields: 1.5,
        corridor: true,
        village: Some(village),
        ..Kit::default()
    }
}

/// A real place's features: the green worlds', given the tropics', the north's, the deserts'
/// and the cold's by biome where they stand ([`EarthKit`]).
fn earth_kit(forest: f32) -> Kit {
    Kit {
        earth: Some(EarthKit {
            tropical: vec!["LushTree01", "Lush02", "Lush03", "Lush04", "Lush05", "Lush06", "ArchiTree01", "ArchiTree02", "ArchiTree03"],
            boreal: vec!["Tree4", "Tree5", "Tree6"],
            palms: vec!["Palm01", "Palm02", "Palm03", "Palm04", "Palm05", "Palm06"],
            desert_rocks: vec![("DryRock01", 4, 3), ("DryRock03", 2, 2), ("DryRock07", 3, 3), ("DryRock08", 2, 2), ("DryRock12", 3, 3), ("DryRock15", 3, 3)],
            cold_rocks: vec![("SnowRock1", 2, 2), ("SnowRock2", 2, 2), ("SnowRock3", 3, 3)],
            // (Kind for kind with the green kit's RockMetal, RockMetal1, 2 and 3, which hold 187,
            // 127, 86 and 223 a cell: the nearest of the biome's, so a base in the desert or the
            // cold has as much metal as one in the woods.)
            desert_metal: vec!["DryMetal03", "DryMetal01", "DryMetal02", "DryMetal03"],
            cold_metal: vec!["IceMetal03", "IceMetal01", "IceMetal02", "IceMetal03"],
            desert_vents: vec!["DryVent01", "DryVent02", "DryVent03", "DryVent04"],
            cold_vents: vec!["IceVent01", "IceVent02", "IceVent03", "IceVent04"],
        }),
        glades: 0.5,
        clearing: 50.0,
        base_metal: 6,
        metal_fields: 1.5,
        ..green_kit(forest, 0.1)
    }
}

pub fn recipe(id: &str) -> Option<Recipe> {
    let r = match id {
        "highland-rift" => Recipe {
            name: "Highland Rift",
            planet: "Green planet",
            description: "32 X 32  A river cuts a canyon through green highlands: forests, lakes, cliffs and passes. Up to 10 players.".into(),
            shape: Shape {
                w: 1024,
                h: 1024,
                seed: 0x4852_1F07,
                sea: 40.0,
                levels: vec![64.0, 104.0, 146.0, 186.0],
                steps: vec![0.36, 0.68, 0.90],
                hills: 12.0,
                hill_scale: 70.0,
                peaks: 52.0,
                river: true,
                lakes: 2,
                ocean: 0.0,
                scale: 2.4,
                players: 10,
                ..Shape::default()
            },
            weather: temperate(),
            paint: Paint::Ground(wild::woodland().painter()),
            kit: green_kit(0.42, 0.0),
            tracks: false,
            wind: (600, 2400),
            tidal: 20,
            solar: 150,
            surface_metal: 3,
            crags: 0,
            moho_metal: 30,
            gravity: 112,
        },
        "cinder-basin" => Recipe {
            name: "Cinder Basin",
            planet: "Lava",
            description: "32 X 32  Basalt terraces over a river of fire and its molten lakes, spires on the heights. Up to 8 players.".into(),
            shape: Shape {
                w: 1024,
                h: 1024,
                seed: 0x0C1D_E4B5,
                sea: 42.0,
                levels: vec![62.0, 98.0, 140.0, 182.0],
                steps: vec![0.40, 0.70, 0.90],
                hills: 9.0,
                hill_scale: 55.0,
                peaks: 60.0,
                river: true,
                lakes: 3,
                ocean: 0.0,
                scale: 2.8,
                players: 8,
                ..Shape::default()
            },
            weather: scorched(),
            paint: Paint::Ground(lava::basalt().painter()),
            kit: Kit {
                rocks_big: vec![("LavaRockB017", 2, 2), ("LavaRockC012", 3, 2), ("LavaRockC008", 4, 4), ("LavaRockC005", 4, 4), ("LavaRockB012", 4, 4), ("LavaRockC015", 4, 3)],
                metal: vec!["LavaMetal1", "LavaMetal2", "LavaMetal3"],
                vents: vec!["Lavavent001", "Lavavent002", "Lavavent003", "Lavavent004", "Lavavent005", "Lavavent006"],
                landmarks: vec![("LavaSpire006A", 5, 4), ("LavaSpire006C", 6, 5), ("LavaSpire008A", 7, 5), ("LavaSpire012", 9, 8), ("LavaSpire003", 7, 7), ("LavaNode015", 3, 3), ("LavaNode010", 4, 4), ("LavaNode003D", 4, 4), ("LavaNode005", 6, 6)],
                landmark_density: 260.0,
                ..Kit::default()
            },
            tracks: false,
            wind: (200, 1400),
            tidal: 0,
            solar: 120,
            surface_metal: 4,
            crags: 0,
            moho_metal: 30,
            gravity: 112,
        },
        "sapphire-reach" => Recipe {
            name: "Sapphire Reach",
            planet: "Archipelago",
            description: "32 X 32  Wooded islands on a turquoise sea: beaches, coves and deep channels for the fleets. Up to 8 players.".into(),
            shape: Shape {
                w: 1024,
                h: 1024,
                seed: 0x5A9F_1E2D,
                sea: 60.0,
                levels: vec![40.0, 84.0, 122.0, 160.0],
                steps: vec![0.50, 0.78, 0.93],
                hills: 14.0,
                hill_scale: 60.0,
                peaks: 40.0,
                river: false,
                lakes: 0,
                ocean: 0.52,
                scale: 4.2,
                players: 8,
                ..Shape::default()
            },
            weather: isles(),
            paint: Paint::Ground(wild::isles().painter()),
            kit: Kit {
                trees: vec!["ArchiTree01", "ArchiTree02", "ArchiTree03", "ArchiTree04", "Palm01", "Palm02", "Palm03", "Palm04", "Palm05", "Palm06"],
                shrubs: vec!["ArchiFoliage01", "ArchiFoliage02", "ArchiFoliage03", "ArchiFoliage04", "ArchiFoliage05"],
                rocks_small: vec!["Rock07", "Rock09", "Rock11", "Rock12"],
                rocks_big: vec![("Rock2", 3, 3), ("Rock3", 3, 2), ("Rock4", 2, 2)],
                metal: vec!["ArchMetal1", "ArchMetal2", "ArchMetal3", "ArchMetalB1", "ArchMetalB2"],
                vents: vec!["ArchiVent01", "ArchiVent02"],
                forest: 0.38,
                ..Kit::default()
            },
            tracks: false,
            wind: (900, 3000),
            tidal: 30,
            solar: 170,
            surface_metal: 3,
            crags: 0,
            moho_metal: 30,
            gravity: 112,
        },
        // ---- Forests --------------------------------------------------------------------------
        "mossvale" => {
            let shape = Shape {
                w: cells(12),
                h: cells(12),
                seed: 0x3055_7A1E,
                sea: 30.0,
                levels: vec![50.0, 84.0, 120.0],
                steps: vec![0.42, 0.80],
                hills: 10.0,
                hill_scale: 50.0,
                peaks: 0.0,
                river: true,
                lakes: 1,
                scale: 1.6,
                players: 2,
                symmetric: true,
                ramps: 0.1,
                guide: vec![(0.16, 0.16, 0.16, 0.9)],
                connect: true,
                ..Shape::default()
            };
            Recipe {
                name: "Mossvale",
                planet: "Green planet",
                description: describe(&shape, "An old wood in a mossy vale: a stream and its tarn between two clearings, fords and forest paths."),
                shape,
                weather: temperate(),
                paint: Paint::Ground(wild::moss().painter()),
                kit: Kit { glades: 0.7, clearing: 52.0, base_metal: 6, metal_fields: 2.0, ..green_kit(0.45, 0.08) },
                tracks: true,
                wind: (500, 1800),
                tidal: 15,
                solar: 140,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "timberline" => {
            let shape = Shape {
                w: cells(20),
                h: cells(20),
                seed: 0x71B3_E2C9,
                sea: 32.0,
                levels: vec![54.0, 92.0, 132.0, 170.0],
                steps: vec![0.38, 0.68, 0.88],
                hills: 12.0,
                hill_scale: 60.0,
                peaks: 46.0,
                river: true,
                lakes: 2,
                scale: 2.2,
                players: 6,
                symmetric: true,
                axis: std::f32::consts::PI,
                ramps: 0.05,
                connect: true,
                ..Shape::default()
            };
            Recipe {
                name: "Timberline",
                planet: "Green planet",
                description: describe(&shape, "Forested ridges climb to bare peaks over a river and its lakes: passes, fords and long timber trails."),
                shape,
                weather: temperate(),
                paint: Paint::Ground(wild::timber().painter()),
                kit: Kit { glades: 0.6, clearing: 55.0, base_metal: 6, metal_fields: 1.5, ..green_kit(0.45, 0.06) },
                tracks: true,
                wind: (700, 2600),
                tidal: 15,
                solar: 130,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "greenmantle" => {
            let shape = Shape {
                w: cells(28),
                h: cells(28),
                seed: 0x6EE4_0D35,
                sea: 34.0,
                levels: vec![52.0, 88.0, 126.0],
                steps: vec![0.46, 0.82],
                hills: 14.0,
                hill_scale: 64.0,
                peaks: 24.0,
                river: true,
                lakes: 3,
                scale: 2.8,
                players: 8,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_4 * 3.0,
                ramps: 0.15,
                pools: (3, 16.0),
                connect: true,
                ..Shape::default()
            };
            Recipe {
                name: "Greenmantle",
                planet: "Lush",
                description: describe(&shape, "A rainforest without end: rivers and lakes, reed marshes and tarns, and the jungle closing over the trails."),
                shape,
                weather: temperate(),
                paint: Paint::Ground(wild::jungle().painter()),
                kit: Kit {
                    trees: vec!["LushTree01", "Lush02", "Lush03", "Lush04", "Lush05", "Lush06"],
                    shrubs: vec!["lushfoliage01", "lushfoliage02", "lushfoliage03", "lushfoliage04", "lushfoliage05", "lushvine01", "lushvine02"],
                    rocks_small: vec!["LushRock01", "LushRock02"],
                    rocks_big: vec![("LushRock03", 2, 2), ("LushRock04", 2, 2), ("LushRock05", 3, 3), ("LushRock06", 4, 4)],
                    metal: vec!["LushMetal1", "LushMetal2", "LushMetal3"],
                    vents: vec!["LushVent01", "LushVent02", "LushVent03"],
                    forest: 0.5,
                    cover: 0.14,
                    glades: 0.45,
                    clearing: 60.0,
                    base_metal: 6,
                    metal_fields: 1.2,
                    ..Kit::default()
                },
                tracks: true,
                wind: (300, 1500),
                tidal: 25,
                solar: 120,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        // ---- Deserts --------------------------------------------------------------------------
        "sunscar-dunes" => {
            let shape = Shape {
                w: cells(12),
                h: cells(12),
                seed: 0x5C4A_D11E,
                sea: 22.0,
                levels: vec![40.0, 92.0, 150.0],
                steps: vec![0.56, 0.84],
                hills: 6.0,
                hill_scale: 50.0,
                peaks: 0.0,
                scale: 1.8,
                players: 2,
                symmetric: true,
                ramps: 0.05,
                guide: vec![(0.17, 0.17, 0.15, 1.0)],
                dunes: (30.0, 28.0, 0.35),
                pools: (1, 7.0),
                connect: true,
                ..Shape::default()
            };
            Recipe {
                name: "Sunscar Dunes",
                planet: "Desert",
                description: describe(&shape, "A sea of dunes between two rock plateaus, an oasis on either flank and ruins half buried in the sand."),
                shape,
                weather: arid(),
                paint: Paint::Ground(desert::golden().painter()),
                kit: Kit { metal_fields: 2.0, ..desert_kit() },
                tracks: true,
                wind: (1200, 3200),
                tidal: 0,
                solar: 200,
                surface_metal: 3,
                crags: 2_500,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "redstone-mesas" => {
            let shape = Shape {
                w: cells(20),
                h: cells(20),
                seed: 0x4ED5_70E1,
                sea: 20.0,
                levels: vec![38.0, 96.0, 156.0, 206.0],
                steps: vec![0.46, 0.74, 0.92],
                hills: 5.0,
                hill_scale: 50.0,
                peaks: 0.0,
                river: true,
                dry: true,
                scale: 3.6,
                players: 6,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_2 * 3.0,
                ramps: -0.12,
                dunes: (18.0, 24.0, 0.6),
                connect: true,
                ..Shape::default()
            };
            Recipe {
                name: "Redstone Mesas",
                planet: "Desert",
                description: describe(&shape, "Red mesas and buttes over a dry river's canyon: talus, desert pavement and the ramps between the heights."),
                shape,
                weather: arid(),
                paint: Paint::Ground(desert::red().painter()),
                kit: Kit { ruin_density: 30.0, grove: Vec::new(), metal_fields: 1.5, ..desert_kit() },
                tracks: true,
                wind: (1000, 3000),
                tidal: 0,
                solar: 210,
                surface_metal: 3,
                crags: 5_000,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "mirage-basin" => {
            let shape = Shape {
                w: cells(28),
                h: cells(28),
                seed: 0x3122_A5E7,
                sea: 18.0,
                levels: vec![34.0, 80.0, 128.0, 170.0],
                steps: vec![0.52, 0.78, 0.93],
                hills: 6.0,
                hill_scale: 60.0,
                peaks: 0.0,
                river: true,
                dry: true,
                scale: 2.6,
                players: 8,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_4,
                guide: vec![(0.5, 0.5, 0.2, -0.5)],
                dunes: (26.0, 32.0, 0.2),
                pools: (3, 9.0),
                connect: true,
                ..Shape::default()
            };
            Recipe {
                name: "Mirage Basin",
                planet: "Desert",
                description: describe(&shape, "A great basin of salt pans and dunes ringed by mesas, oases strung along dry river beds."),
                shape,
                weather: arid(),
                paint: Paint::Ground(desert::pans().painter()),
                kit: desert_kit(),
                tracks: true,
                wind: (1400, 3600),
                tidal: 0,
                solar: 220,
                surface_metal: 3,
                crags: 5_000,
                moho_metal: 30,
                gravity: 112,
            }
        }
        // ---- Islands -------------------------------------------------------------------------
        "twin-reefs" => {
            let shape = Shape {
                w: cells(12),
                h: cells(12),
                seed: 0x7E1F_5A11,
                sea: 52.0,
                levels: vec![40.0, 76.0, 112.0],
                steps: vec![0.55, 0.85],
                hills: 10.0,
                hill_scale: 45.0,
                peaks: 20.0,
                ocean: 0.6,
                scale: 1.9,
                players: 2,
                symmetric: true,
                guide: vec![(0.22, 0.22, 0.15, 1.1), (0.5, 0.5, 0.1, -1.0), (0.8, 0.18, 0.05, 0.9)],
                shoals: vec![(0.36, 0.36, 0.64, 0.64, 4.0, -5.0)],
                connect: true,
                causeway: Some(-5.0),
                harbours: 60.0,
                ..Shape::default()
            };
            Recipe {
                name: "Twin Reefs",
                planet: "Archipelago",
                description: describe(&shape, "Two islands face each other across a coral sea, a sand bar to wade between them, islets and a harbour by each base for the fleets."),
                shape,
                weather: isles(),
                paint: Paint::Ground(wild::isles().painter()),
                kit: Kit { metal_fields: 2.0, ..isle_kit() },
                tracks: true,
                wind: (1100, 3000),
                tidal: 32,
                solar: 180,
                surface_metal: 3,
                // (Its shallows and reefs need more tiles than a duel of land.)
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "crescent-keys" => {
            let shape = Shape {
                w: cells(20),
                h: cells(20),
                seed: 0x5C3E_7A0B,
                sea: 54.0,
                levels: vec![40.0, 80.0, 118.0, 150.0],
                steps: vec![0.6, 0.84, 0.95],
                hills: 12.0,
                hill_scale: 55.0,
                peaks: 30.0,
                ocean: 0.7,
                scale: 4.6,
                players: 6,
                symmetric: true,
                axis: std::f32::consts::PI,
                guide: vec![(0.5, 0.5, 0.16, -1.0), (0.345, 0.768, 0.075, 1.25), (0.190, 0.500, 0.075, 1.25), (0.345, 0.232, 0.075, 1.25), (0.268, 0.634, 0.045, -1.0), (0.128, 0.715, 0.025, 0.65), (0.267, 0.366, 0.045, -1.0), (0.128, 0.285, 0.025, 0.65), (0.500, 0.232, 0.045, -1.0), (0.500, 0.070, 0.025, 0.65)],
                harbours: 60.0,
                ..Shape::default()
            };
            Recipe {
                name: "Crescent Keys",
                planet: "Archipelago",
                description: describe(&shape, "A ring of wooded keys round a turquoise lagoon, reefs in the shallows and deep water between: a map for fleets."),
                shape,
                weather: isles(),
                paint: Paint::Ground(wild::isles().painter()),
                kit: isle_kit(),
                tracks: true,
                wind: (1000, 3200),
                tidal: 36,
                solar: 180,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "stormbreak-archipelago" => {
            let shape = Shape {
                w: cells(28),
                h: cells(28),
                seed: 0x57B7_EA4C,
                sea: 56.0,
                levels: vec![40.0, 84.0, 124.0, 164.0],
                steps: vec![0.6, 0.83, 0.94],
                hills: 14.0,
                hill_scale: 60.0,
                peaks: 56.0,
                ocean: 0.64,
                scale: 6.0,
                players: 8,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_4 * 3.0,
                harbours: 60.0,
                ..Shape::default()
            };
            Recipe {
                name: "Stormbreak Archipelago",
                planet: "Archipelago",
                description: describe(&shape, "Islands without number under rocky peaks, reefs and channels between them: fleets, landings and the air."),
                shape,
                weather: isles(),
                paint: Paint::Ground(wild::storm().painter()),
                kit: isle_kit(),
                tracks: true,
                wind: (1400, 3600),
                tidal: 40,
                solar: 160,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        // TA's "Shore to Shore" (29 x 4: two coasts, a wide ocean between and a few sandy
        // islands) as a map of our own: four bases on each coast, a coast of headlands and bays,
        // coves and river mouths, island chains, and a bank across the ocean.
        "shore-to-shore-reborn" => {
            let shape = Shape {
                w: cells(48),
                h: cells(20),
                seed: 0x5503_E2E0,
                sea: 76.0,
                hills: 10.0,
                hill_scale: 60.0,
                peaks: 80.0,
                players: 8,
                symmetric: true,
                axis: std::f32::consts::PI,
                ramps: 0.05,
                // (Each coast's bases are joined by land, `coasts::build`; across the ocean, by
                // sea and air only.)
                connect: false,
                whole: true,
                harbours: 64.0,
                coasts: Some(Coasts {
                    line: 290.0,
                    wander: 14.0,
                    features: vec![
                        Coastal::Headland { z: 0.04, reach: 56.0, width: 80.0, bend: -16.0 },
                        Coastal::Bay { z: 0.15, depth: 34.0, width: 110.0 },
                        Coastal::Cove { z: 0.205, radius: 18.0, mouth: 13.0 },
                        Coastal::River { z: 0.262, source: (0.05, 0.20), mouth: 26.0 },
                        Coastal::Headland { z: 0.315, reach: 60.0, width: 72.0, bend: 10.0 },
                        Coastal::Cove { z: 0.40, radius: 20.0, mouth: 14.0 },
                        Coastal::Bay { z: 0.50, depth: 46.0, width: 124.0 },
                        Coastal::Lagoon { z: 0.50, length: 92.0, width: 14.0, back: 30.0 },
                        Coastal::River { z: 0.555, source: (0.05, 0.47), mouth: 30.0 },
                        Coastal::Cove { z: 0.67, radius: 19.0, mouth: 13.0 },
                        Coastal::Headland { z: 0.75, reach: 74.0, width: 84.0, bend: 16.0 },
                        Coastal::Cove { z: 0.815, radius: 19.0, mouth: 13.0 },
                        Coastal::Bay { z: 0.915, depth: 40.0, width: 100.0 },
                    ],
                    isles: vec![
                        // Sea stacks off the headlands.
                        Isle { x: 0.245, z: 0.03, r: 6.0, height: 14.0, peak: 0.0, stretch: 1.0, angle: 0.0 },
                        Isle { x: 0.25, z: 0.33, r: 5.0, height: 12.0, peak: 0.0, stretch: 1.0, angle: 0.0 },
                        Isle { x: 0.262, z: 0.775, r: 8.0, height: 16.0, peak: 0.0, stretch: 1.0, angle: 0.0 },
                        // The outer chain, beyond the shelf.
                        Isle { x: 0.30, z: 0.11, r: 24.0, height: 22.0, peak: 12.0, stretch: 1.4, angle: 0.5 },
                        Isle { x: 0.345, z: 0.25, r: 16.0, height: 18.0, peak: 0.0, stretch: 1.3, angle: -0.3 },
                        Isle { x: 0.37, z: 0.64, r: 28.0, height: 26.0, peak: 20.0, stretch: 1.3, angle: -0.4 },
                        Isle { x: 0.31, z: 0.86, r: 20.0, height: 20.0, peak: 8.0, stretch: 1.2, angle: 0.9 },
                        // A cay on the bank.
                        Isle { x: 0.40, z: 0.52, r: 9.0, height: 8.0, peak: 0.0, stretch: 1.6, angle: 0.2 },
                        // The middle: a great island with its peak, and a sentinel to the north (its
                        // twin to the south).
                        Isle { x: 0.5, z: 0.5, r: 52.0, height: 30.0, peak: 60.0, stretch: 1.25, angle: 1.2 },
                        Isle { x: 0.5, z: 0.17, r: 22.0, height: 22.0, peak: 16.0, stretch: 1.5, angle: 0.3 },
                    ],
                    bank: Some(Bank { course: vec![(0.215, 0.50), (0.29, 0.47), (0.37, 0.53), (0.44, 0.49)], half: 26.0, depth: 16.0, channels: vec![(0.425, 15.0)] }),
                    seamounts: vec![(0.40, 0.25, 28.0, 22.0), (0.44, 0.78, 24.0, 24.0)],
                    plain: 13.0,
                    upland: 46.0,
                    highland: 92.0,
                    scarps: (118.0, 205.0),
                    shelf: 18.0,
                    shelf_width: 48.0,
                    abyss: 64.0,
                    bases: vec![(0.62, 54.0), (0.14, 54.0), (0.38, 54.0), (0.86, 54.0)],
                }),
                ..Shape::default()
            };
            Recipe {
                name: "Shore to Shore Reborn",
                planet: "Archipelago",
                description: describe(&shape, "Two coasts face each other across a wide ocean: headlands and beaches, coves and river mouths, island chains rich in metal, and a shallow bank for hovercraft cut by deep channels for the fleets."),
                shape,
                weather: isles(),
                paint: Paint::Ground(wild::coasts().painter()),
                kit: Kit {
                    forest: 0.45,
                    cover: 0.05,
                    metal_fields: 0.8,
                    corridor: true,
                    isle_metal: vec!["ArchMetal3", "ArchMetalB3", "ArchMetalC3"],
                    isle_metal_every: 700.0,
                    isle_vent: 900,
                    tight: true,
                    reef_density: 420.0,
                    ..isle_kit()
                },
                tracks: true,
                wind: (1400, 3800),
                tidal: 36,
                solar: 150,
                surface_metal: 3,
                // (Its shelves of coral and the bank need more tiles than land of its size: the
                // most a map may have.)
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        // ---- Lava ----------------------------------------------------------------------------
        "embergate" => {
            let shape = Shape {
                w: cells(12),
                h: cells(12),
                seed: 0xE3B0_6A7E,
                sea: 34.0,
                levels: vec![50.0, 88.0, 124.0],
                steps: vec![0.4, 0.78],
                hills: 8.0,
                hill_scale: 40.0,
                peaks: 30.0,
                river: true,
                lakes: 1,
                fords: false,
                scale: 1.6,
                players: 2,
                symmetric: true,
                guide: vec![(0.17, 0.17, 0.14, 0.9)],
                shoals: vec![(0.58, 0.3, 0.7, 0.42, 4.0, 4.0)],
                connect: true,
                causeway: Some(4.0),
                ..Shape::default()
            };
            Recipe {
                name: "Embergate",
                planet: "Lava",
                description: describe(&shape, "Two basalt plateaus over a river of fire and its molten lake, crossed by bridges of rock."),
                shape,
                weather: scorched(),
                paint: Paint::Ground(lava::basalt().painter()),
                kit: Kit { metal_fields: 2.0, ..lava_kit(120.0) },
                tracks: true,
                wind: (200, 1400),
                tidal: 0,
                solar: 110,
                surface_metal: 4,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "furnace-caldera" => {
            let shape = Shape {
                w: cells(20),
                h: cells(20),
                seed: 0xCA1D_E7A5,
                sea: 36.0,
                levels: vec![56.0, 96.0, 136.0, 172.0],
                steps: vec![0.2, 0.56, 0.86],
                hills: 10.0,
                hill_scale: 50.0,
                peaks: 36.0,
                ocean: 0.07,
                scale: 2.2,
                players: 6,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_2 * 3.0,
                rings: vec![(0.5, 0.5, 0.21, 0.06, 1.7)],
                guide: vec![(0.5, 0.5, 0.11, -1.6)],
                connect: true,
                causeway: Some(4.0),
                ..Shape::default()
            };
            Recipe {
                name: "Furnace Caldera",
                planet: "Lava",
                description: describe(&shape, "A volcano's great crater, its molten lake ringed by the rim, terraces of basalt and ash falling away to seas of fire."),
                shape,
                weather: scorched(),
                paint: Paint::Ground(lava::cinder().painter()),
                kit: lava_kit(160.0),
                tracks: true,
                wind: (300, 1600),
                tidal: 0,
                solar: 100,
                surface_metal: 4,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "obsidian-wastes" => {
            let shape = Shape {
                w: cells(28),
                h: cells(28),
                seed: 0x0B51_D1A5,
                sea: 38.0,
                levels: vec![60.0, 100.0, 140.0],
                steps: vec![0.55, 0.85],
                hills: 10.0,
                hill_scale: 55.0,
                peaks: 46.0,
                ocean: 0.4,
                scale: 3.0,
                players: 8,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_4,
                connect: true,
                causeway: Some(4.0),
                ..Shape::default()
            };
            Recipe {
                name: "Obsidian Wastes",
                planet: "Lava",
                description: describe(&shape, "A continent of basalt in a sea of fire, its arms reaching out across it, spires on the ash and young flows down the slopes."),
                shape,
                weather: scorched(),
                paint: Paint::Ground(lava::obsidian().painter()),
                kit: lava_kit(200.0),
                tracks: true,
                wind: (200, 1200),
                tidal: 0,
                solar: 100,
                surface_metal: 4,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        // ---- Metal ---------------------------------------------------------------------------
        "foundry-deck" => {
            let shape = Shape {
                w: cells(12),
                h: cells(12),
                seed: 0xF0D1_DECC,
                sea: 40.0,
                players: 2,
                symmetric: true,
                connect: true,
                decks: Some(Decks {
                    block: 32,
                    levels: vec![64.0, 128.0],
                    floor: 22.0,
                    channels: 0.2,
                    cut: 7,
                    built: 0.45,
                    kinds: vec![(Kind::Silo { size: 6, high: 44.0 }, [2, 2], 1.0), (Kind::Silo { size: 14, high: 40.0 }, [1, 1], 0.8), (Kind::Bunker { w: 14, d: 6, high: 26.0 }, [1, 1], 0.7), (Kind::Bunker { w: 6, d: 14, high: 26.0 }, [2, 1], 0.7), (Kind::Steps { w: 14, d: 14, each: 18.0, tiers: 2 }, [1, 1], 0.8)],
                    ramps: 0.65,
                }),
                ..Shape::default()
            };
            Recipe {
                name: "Foundry Deck",
                planet: "Metal",
                description: describe(&shape, "Decks of plating over coolant channels, ramps between the levels and bunkers to fight from."),
                shape,
                weather: Weather::NONE,
                paint: Paint::Hull(hull::foundry()),
                kit: metal_kit(60.0, 120.0),
                tracks: false,
                wind: (0, 3000),
                // (No tides: the coolant is 18 deep, a tidal generator needs 20.)
                tidal: 0,
                solar: 100,
                surface_metal: 255,
                // (Every panel of its hull is drawn whole, however small the map.)
                crags: 0,
                moho_metal: 255,
                gravity: 112,
            }
        }
        "reactor-grid" => {
            let shape = Shape {
                w: cells(20),
                h: cells(20),
                seed: 0x5EAC_7012,
                sea: 40.0,
                players: 6,
                symmetric: true,
                axis: std::f32::consts::PI,
                connect: true,
                decks: Some(Decks {
                    block: 40,
                    levels: vec![64.0, 128.0],
                    floor: 22.0,
                    channels: 0.12,
                    cut: 9,
                    built: 0.62,
                    kinds: vec![(Kind::Well { size: 22, rim: 8.0 }, [1, 1], 1.0), (Kind::Dome { size: 14, high: 50.0 }, [1, 1], 1.0), (Kind::Bunker { w: 14, d: 14, high: 28.0 }, [1, 1], 0.6), (Kind::Silo { size: 6, high: 36.0 }, [3, 1], 0.6), (Kind::Silo { size: 6, high: 36.0 }, [1, 3], 0.6)],
                    ramps: 0.75,
                }),
                ..Shape::default()
            };
            Recipe {
                name: "Reactor Grid",
                planet: "Metal",
                description: describe(&shape, "A reactor's grid of armoured blocks on two levels of plating, cut by coolant canals."),
                shape,
                weather: Weather::NONE,
                paint: Paint::Hull(hull::reactor()),
                kit: metal_kit(80.0, 100.0),
                tracks: false,
                wind: (0, 3000),
                // (No tides: the coolant is 18 deep, a tidal generator needs 20.)
                tidal: 0,
                solar: 100,
                surface_metal: 255,
                crags: 0,
                moho_metal: 255,
                gravity: 112,
            }
        }
        "hammerfall-works" => {
            let shape = Shape {
                w: cells(28),
                h: cells(28),
                seed: 0x4A3F_A11E,
                sea: 40.0,
                players: 8,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_4 * 3.0,
                connect: true,
                decks: Some(Decks {
                    block: 32,
                    levels: vec![64.0, 128.0, 192.0],
                    floor: 20.0,
                    channels: 0.2,
                    cut: 7,
                    built: 0.36,
                    kinds: vec![(Kind::Steps { w: 14, d: 14, each: 18.0, tiers: 3 }, [1, 1], 1.0), (Kind::Pyramid { size: 14, high: 44.0 }, [1, 1], 0.7), (Kind::Bunker { w: 14, d: 6, high: 28.0 }, [1, 2], 1.0), (Kind::Bunker { w: 6, d: 14, high: 28.0 }, [1, 1], 0.7), (Kind::Silo { size: 6, high: 50.0 }, [2, 2], 0.8), (Kind::Silo { size: 14, high: 36.0 }, [1, 1], 0.6)],
                    ramps: 0.55,
                }),
                ..Shape::default()
            };
            Recipe {
                name: "Hammerfall Works",
                planet: "Metal",
                description: describe(&shape, "A world-forge of decks stacked three high over coolant canals, towers and pipework on every level."),
                shape,
                weather: Weather::NONE,
                paint: Paint::Hull(hull::hammerfall()),
                kit: metal_kit(100.0, 160.0),
                tracks: false,
                wind: (0, 3500),
                tidal: 22,
                solar: 90,
                surface_metal: 255,
                crags: 0,
                moho_metal: 255,
                gravity: 112,
            }
        }
        // ---- Space ---------------------------------------------------------------------------
        "rift-belt" => {
            let shape = Shape {
                w: cells(12),
                h: cells(12),
                seed: 0x41F7_BE17,
                sea: 0.0,
                levels: vec![60.0, 92.0, 120.0],
                steps: vec![0.72, 0.9],
                hills: 12.0,
                hill_scale: 40.0,
                peaks: 0.0,
                ocean: 0.72,
                scale: 3.0,
                players: 2,
                symmetric: true,
                guide: vec![(0.25, 0.25, 0.12, 1.8), (0.74, 0.2, 0.06, 1.5), (0.41, 0.59, 0.055, 1.5), (0.5, 0.5, 0.06, -0.8)],
                // (Round by the outcrops, and through the middle by the two between.)
                shoals: vec![(0.34, 0.24, 0.7, 0.2, 3.0, 0.0), (0.76, 0.26, 0.76, 0.6, 3.0, 0.0), (0.4, 0.62, 0.62, 0.7, 3.0, 0.0), (0.42, 0.58, 0.58, 0.42, 3.0, 0.0)],
                space: true,
                craters: (140.0, 18.0),
                connect: true,
                causeway: Some(84.0),
                ..Shape::default()
            };
            Recipe {
                name: "Rift Belt",
                planet: "Asteroid Belt",
                description: describe(&shape, "Two great rocks drifting in the void, smaller ones between them, long gantries from rock to rock and the stars below."),
                shape,
                weather: airless(),
                paint: Paint::Ground(space::moon().painter()),
                kit: moon_kit(80.0),
                tracks: true,
                wind: (0, 0),
                tidal: 0,
                solar: 30,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 60,
            }
        }
        "lagrange-station" => {
            let shape = Shape {
                w: cells(20),
                h: cells(20),
                seed: 0x7A62_A57E,
                sea: 0.0,
                levels: vec![60.0, 96.0, 128.0],
                steps: vec![0.74, 0.9],
                hills: 12.0,
                hill_scale: 50.0,
                peaks: 0.0,
                ocean: 0.74,
                scale: 4.0,
                players: 6,
                symmetric: true,
                axis: std::f32::consts::PI,
                guide: vec![(0.5, 0.5, 0.08, 1.8), (0.335, 0.786, 0.085, 1.8), (0.170, 0.500, 0.085, 1.8), (0.335, 0.214, 0.085, 1.8)],
                shoals: vec![(0.5, 0.5, 0.335, 0.786, 3.0, 0.0), (0.5, 0.5, 0.170, 0.500, 3.0, 0.0), (0.5, 0.5, 0.335, 0.214, 3.0, 0.0)],
                platforms: vec![(0.5, 0.5, 6)],
                space: true,
                craters: (110.0, 22.0),
                connect: true,
                causeway: Some(90.0),
                ..Shape::default()
            };
            Recipe {
                name: "Lagrange Station",
                planet: "Asteroid Belt",
                description: describe(&shape, "Six rocks round a station at the balance point, gantries spoked out to them across the void."),
                shape,
                weather: airless(),
                paint: Paint::Ground(space::iron().painter()),
                kit: moon_kit(90.0),
                tracks: true,
                wind: (0, 0),
                tidal: 0,
                solar: 30,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 60,
            }
        }
        "starfall-expanse" => {
            let shape = Shape {
                w: cells(28),
                h: cells(28),
                seed: 0x57A2_FA11,
                sea: 0.0,
                levels: vec![56.0, 90.0, 124.0, 150.0],
                steps: vec![0.72, 0.86, 0.95],
                hills: 14.0,
                hill_scale: 56.0,
                peaks: 30.0,
                ocean: 0.42,
                scale: 6.0,
                players: 8,
                symmetric: true,
                axis: std::f32::consts::FRAC_PI_4 * 3.0,
                space: true,
                web: 96.0,
                shatter: (185.0, 34.0),
                craters: (120.0, 26.0),
                connect: true,
                causeway: Some(96.0),
                ..Shape::default()
            };
            Recipe {
                name: "Starfall Expanse",
                planet: "Asteroid Belt",
                description: describe(&shape, "A field of rocks without number adrift in the void, a web of gantries between them, and the stars all round."),
                shape,
                weather: airless(),
                paint: Paint::Ground(space::rust().painter()),
                kit: moon_kit(110.0),
                tracks: true,
                wind: (0, 0),
                tidal: 0,
                solar: 30,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 60,
            }
        }
        "frostfall-hollow" => {
            let shape = Shape {
                w: cells(16),
                h: cells(16),
                seed: 0x5F05_7FA1,
                sea: 34.0,
                levels: vec![54.0, 90.0, 126.0],
                steps: vec![0.42, 0.76],
                hills: 10.0,
                hill_scale: 52.0,
                peaks: 30.0,
                river: true,
                lakes: 1,
                fords: false,
                scale: 2.0,
                players: 2,
                symmetric: true,
                ramps: 0.1,
                connect: true,
                whole: true,
                frozen: true,
                ..Shape::default()
            };
            Recipe {
                name: "Frostfall Hollow",
                planet: "Ice",
                description: describe(&shape, "Christmas in a snowbound valley: a frozen river and its pond, two villages round their great firs, lanterns lit along the roads through the pines."),
                shape,
                weather: frosted(),
                paint: Paint::Ground(snow::winter().painter()),
                kit: winter_kit(0.4, 0.05, christmas(7.6)),
                tracks: true,
                wind: (1800, 4200),
                // (No tides: the water is frozen.)
                tidal: 0,
                solar: 25,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "hollyridge" => {
            let shape = Shape {
                w: cells(20),
                h: cells(20),
                seed: 0x4011_7D6E,
                sea: 32.0,
                levels: vec![54.0, 92.0, 132.0, 170.0],
                steps: vec![0.38, 0.68, 0.88],
                hills: 12.0,
                hill_scale: 60.0,
                peaks: 40.0,
                river: true,
                lakes: 2,
                fords: false,
                scale: 2.2,
                players: 4,
                symmetric: true,
                axis: std::f32::consts::PI,
                ramps: 0.08,
                connect: true,
                whole: true,
                frozen: true,
                ..Shape::default()
            };
            Recipe {
                name: "Hollyridge",
                planet: "Ice",
                description: describe(&shape, "Four bases on the snowy ridges, a frozen river winding through the vale below, villages along its banks hung with lights for Christmas."),
                shape,
                weather: frosted(),
                paint: Paint::Ground(snow::winter().painter()),
                kit: winter_kit(0.42, 0.07, christmas(10.0)),
                tracks: true,
                wind: (1800, 4400),
                // (No tides: the water is frozen.)
                tidal: 0,
                solar: 25,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "midnight-square" => {
            let shape = Shape {
                w: cells(16),
                h: cells(16),
                seed: 0x3D1D_2F00,
                sea: 32.0,
                levels: vec![62.0, 98.0, 132.0],
                steps: vec![0.5, 0.82],
                hills: 7.0,
                hill_scale: 48.0,
                peaks: 20.0,
                scale: 2.0,
                players: 2,
                symmetric: true,
                guide: vec![(0.5, 0.5, 0.16, -0.9)],
                pools: (3, 12.0),
                ramps: 0.1,
                connect: true,
                whole: true,
                frozen: true,
                ..Shape::default()
            };
            Recipe {
                name: "Midnight Square",
                planet: "Ice",
                description: describe(&shape, "A town in the snow waits for the New Year: its clock tower in the square between the bases, fireworks ready round it, lanterns strung over the lanes."),
                shape,
                weather: frosted(),
                paint: Paint::Ground(snow::winter().painter()),
                kit: winter_kit(0.36, 0.04, new_year(7.6, true)),
                tracks: true,
                wind: (1600, 3800),
                // (No tides: the water is frozen.)
                tidal: 0,
                solar: 25,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "first-light-peaks" => {
            let shape = Shape {
                w: cells(24),
                h: cells(24),
                seed: 0x1F57_1C47,
                sea: 34.0,
                levels: vec![56.0, 94.0, 134.0, 176.0],
                steps: vec![0.36, 0.66, 0.88],
                hills: 13.0,
                hill_scale: 64.0,
                peaks: 56.0,
                river: true,
                lakes: 3,
                fords: false,
                scale: 2.6,
                players: 6,
                symmetric: true,
                axis: std::f32::consts::PI,
                ramps: 0.08,
                connect: true,
                whole: true,
                frozen: true,
                ..Shape::default()
            };
            Recipe {
                name: "First Light Peaks",
                planet: "Ice",
                description: describe(&shape, "Mountain villages ring in the New Year over three frozen lakes: clock towers and fireworks in their squares, the passes lit with lanterns."),
                shape,
                weather: frosted(),
                paint: Paint::Ground(snow::winter().painter()),
                kit: winter_kit(0.4, 0.06, new_year(8.0, false)),
                tracks: true,
                wind: (2000, 4600),
                // (No tides: the water is frozen.)
                tidal: 0,
                solar: 25,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "australia" => {
            let shape = Shape {
                w: cells(28),
                h: cells(24),
                seed: 0xA057_4A11,
                sea: 34.0,
                levels: vec![44.0, 70.0, 100.0, 136.0, 172.0],
                steps: vec![0.2, 0.32, 0.46, 0.6],
                hills: 9.0,
                hill_scale: 60.0,
                peaks: 30.0,
                ramps: 0.12,
                players: 8,
                connect: true,
                whole: true,
                geo: Some(Geo {
                    land: include_bytes!("../../geo/australia_land.png"),
                    lakes: include_bytes!("../../geo/australia_lakes.png"),
                    relief: include_bytes!("../../geo/australia_relief.png"),
                    biome: include_bytes!("../../geo/australia_biome.png"),
                    warmth: include_bytes!("../../geo/australia_warmth.png"),
                    // Perth, Brisbane, Darwin, Melbourne, Cairns, Adelaide, Port Hedland, Sydney.
                    starts: vec![(0.1250, 0.6507), (0.8917, 0.5360), (0.4396, 0.1413), (0.7208, 0.8027), (0.7417, 0.2587), (0.5979, 0.7280), (0.1854, 0.3547), (0.8500, 0.6987)],
                    dry_lakes: true,
                    snow_line: 205.0,
                }),
                // (Ports: the bases on the coast have harbours.)
                harbours: 56.0,
                ..Shape::default()
            };
            Recipe {
                name: "Australia",
                planet: "Earth",
                description: describe(&shape, "The island continent: the red centre's deserts and salt lakes, the tropical north, the Great Dividing Range and the bases round the coasts."),
                shape,
                weather: charted(),
                paint: Paint::Ground(earth::painter()),
                kit: Kit { corridor: true, ..earth_kit(0.55) },
                tracks: true,
                wind: (1200, 3600),
                tidal: 20,
                solar: 120,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "united-states" => {
            let shape = Shape {
                w: cells(32),
                h: cells(18),
                seed: 0x0005_A1A8,
                sea: 34.0,
                levels: vec![44.0, 70.0, 100.0, 136.0, 172.0, 204.0],
                steps: vec![0.12, 0.23, 0.36, 0.52, 0.7],
                hills: 10.0,
                hill_scale: 60.0,
                peaks: 40.0,
                ramps: 0.12,
                players: 8,
                connect: true,
                whole: true,
                geo: Some(Geo {
                    land: include_bytes!("../../geo/usa_land.png"),
                    lakes: include_bytes!("../../geo/usa_lakes.png"),
                    relief: include_bytes!("../../geo/usa_relief.png"),
                    biome: include_bytes!("../../geo/usa_biome.png"),
                    warmth: include_bytes!("../../geo/usa_warmth.png"),
                    // Seattle, Miami, Los Angeles, New York, Denver, Chicago, Houston, Minneapolis.
                    starts: vec![(0.0623, 0.1148), (0.7475, 0.9074), (0.1328, 0.6074), (0.8443, 0.3556), (0.3475, 0.4000), (0.6230, 0.3222), (0.4984, 0.7630), (0.5344, 0.2037)],
                    dry_lakes: false,
                    snow_line: 238.0,
                }),
                // (Ports: the bases on the coast have harbours.)
                harbours: 56.0,
                ..Shape::default()
            };
            Recipe {
                name: "United States",
                planet: "Earth",
                description: describe(&shape, "From sea to shining sea: the Rockies and the Sierra, the south-west's deserts, the Great Plains, the Great Lakes and the forests of the east."),
                shape,
                weather: charted(),
                paint: Paint::Ground(earth::painter()),
                kit: Kit { corridor: true, ..earth_kit(0.55) },
                tracks: true,
                wind: (900, 3000),
                tidal: 20,
                solar: 90,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        "the-world" => {
            let shape = Shape {
                w: cells(40),
                h: cells(20),
                seed: 0x0E47_7400,
                sea: 34.0,
                levels: vec![44.0, 70.0, 100.0, 136.0, 172.0, 204.0],
                steps: vec![0.12, 0.24, 0.38, 0.54, 0.74],
                hills: 9.0,
                hill_scale: 50.0,
                peaks: 36.0,
                ramps: 0.1,
                players: 10,
                connect: false,
                whole: true,
                geo: Some(Geo {
                    land: include_bytes!("../../geo/world_land.png"),
                    lakes: include_bytes!("../../geo/world_lakes.png"),
                    relief: include_bytes!("../../geo/world_relief.png"),
                    biome: include_bytes!("../../geo/world_biome.png"),
                    warmth: include_bytes!("../../geo/world_warmth.png"),
                    // Washington, Beijing, Paris, Sydney, Sao Paulo, Moscow, Lagos, Delhi, Los
                    // Angeles, Nairobi.
                    starts: vec![(0.2833, 0.4016), (0.8222, 0.3984), (0.5069, 0.3368), (0.9167, 0.8157), (0.3694, 0.7535), (0.6042, 0.2871), (0.5111, 0.5848), (0.7139, 0.4660), (0.1736, 0.4310), (0.6022, 0.6340)],
                    dry_lakes: false,
                    snow_line: 205.0,
                }),
                // (Ports: the bases on the coast have harbours.)
                harbours: 56.0,
                ..Shape::default()
            };
            Recipe {
                name: "The World",
                planet: "Earth",
                description: describe(&shape, "The whole world from the Arctic's ice to the Southern Ocean: the deserts and the rainforests, a base on every inhabited continent, the oceans between them for fleets."),
                shape,
                weather: charted(),
                paint: Paint::Ground(earth::painter()),
                kit: earth_kit(0.4),
                tracks: false,
                wind: (800, 3200),
                tidal: 25,
                solar: 100,
                surface_metal: 3,
                crags: 0,
                moho_metal: 30,
                gravity: 112,
            }
        }
        _ => return None,
    };
    let crags = if r.crags > 0 { r.crags } else { crags(r.shape.w, r.shape.h) };
    Some(Recipe { crags, ..r })
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_map_has_a_recipe_and_a_name_of_its_own() {
        let mut names = std::collections::HashSet::new();
        for id in super::IDS {
            let r = super::recipe(id).unwrap_or_else(|| panic!("{id}"));
            assert!(names.insert(r.name), "{} twice", r.name);
            assert!(r.description.starts_with(&format!("{} X {}  ", r.shape.w / 32, r.shape.h / 32)), "{id}: {}", r.description);
            assert_eq!(r.shape.w % 32, 0, "{id}");
            assert_eq!(r.shape.h % 32, 0, "{id}");
        }
    }
}
