//! What things are called in the original game's data, in plain words: a "Metal Extractor", an
//! "Infantry Kbot", a "Rock", the "Lava" worlds. The data itself has them in English (its units'
//! names and descriptions in German, French, Spanish and Italian as well: `lang::own`), and the
//! interface's languages translate them here, as its own words, so that a battle reads in one
//! language ([`all`], `ta_ui::i18n::td`).
//!
//! Words that say what a thing is, and those alone: names that are names (Peewee, Zeus, Big
//! Bertha) are the same in every language, and are not here. Neither is any of the game's prose;
//! what TA Reborn's own maps say of themselves is ([`OWN_MAPS`]).

use crate::words::en;

/// Units named by what they are.
pub const UNITS: &[&str] = &[
    en("Commander"), en("Decoy Commander"),
    en("Kbot Lab"), en("Adv. Kbot Lab"), en("Vehicle Plant"), en("Adv. Vehicle Plant"), en("Aircraft Plant"), en("Adv. Aircraft Plant"),
    en("Shipyard"), en("Adv. Shipyard"), en("Hovercraft Platform"), en("Seaplane Platform"), en("Krogoth Gantry"),
    en("Construction Kbot"), en("Construction KBot"), en("Adv. Construction Kbot"), en("Construction Vehicle"), en("Adv. Construction Vehicle"),
    en("Construction Aircraft"), en("Adv. Construction Aircraft"), en("Construction Ship"), en("Advanced Construction Sub"),
    en("Construction Hovercraft"), en("Construction Seaplane"), en("Resurrection Kbot"),
    en("Metal Extractor"), en("Moho Mine"), en("Underwater Metal Extractor"), en("Metal Maker"), en("Moho Metal Maker"), en("Floating Metal Maker"),
    en("Metal Storage"), en("Underwater Metal Storage"), en("Energy Storage"), en("Underwater Energy Storage"),
    en("Solar Collector"), en("Wind Generator"), en("Tidal Generator"), en("Geothermal Powerplant"), en("Fusion Reactor"),
    en("Cloakable Fusion Reactor"), en("Underwater Fusion Plant"), en("Fusion Power Plant"), en("Hydration Plant"),
    en("Radar Tower"), en("Advanced Radar Tower"), en("Sonar Station"), en("Advanced Sonar Station"), en("Targeting Facility"),
    en("Light Laser Tower"), en("Torpedo Launcher"), en("Advanced Torpedo Launcher"), en("Dragon's Teeth"), en("Floating Dragon's Teeth"),
    en("Fortification Wall"), en("Air Repair Pad"), en("Galactic Gate"), en("Implosion Device"), en("Alien Beacon"),
    en("Mobile Artillery"), en("Missile Frigate"), en("Doomsday Machine"), en("Truck"),
    en("Area Mine"), en("Focused Mine"), en("HE Area Mine"), en("Precision Mine"), en("Nuclear Mine"),
];

/// Units' descriptions: a line under the name.
pub const DESCRIPTIONS: &[&str] = &[
    en("Tech Level 1"), en("Tech Level 2"),
    en("Produces Kbots"), en("Produces Vehicles"), en("Produces Aircraft"), en("Produces Ships"), en("Builds Hovercraft"), en("Builds Seaplanes"), en("Builds Krogoth"),
    en("Extracts Metal"), en("Advanced Metal Extractor"), en("Converts Energy into Metal"), en("Produces Metal"), en("Produces Energy"),
    en("Increases Metal Storage"), en("Increases Energy Storage"), en("Creates Water"),
    en("Long Range Radar Tower"), en("Long Range Radar"), en("Extended Sonar"), en("Locates Water Units"), en("Automatic Radar Targeting"),
    en("Mobile Radar"), en("Mobile Radar Kbot"), en("Radar Plane"), en("Airborne Sonar"), en("Radar Jammer"), en("Mobile Radar Jammer"), en("Radar Jammer Ship"), en("Sonar Jamming Sub"),
    en("Heavy Laser Tower"), en("Floating Heavy Laser Tower"), en("Missile Tower"), en("Missile Tower - Naval Series"), en("Plasma Tower"),
    en("Plasma Battery"), en("Pop-up Heavy Cannon"), en("Pop-Up Heavy Laser"), en("Long Range Plasma Cannon"), en("Rapid Fire Plasma Cannon"), en("Anti-Air Flak Gun"),
    en("Energy weapon"), en("Energy Weapon"), en("Mobile Energy Weapon"), en("Perimeter Defense"),
    en("Nuclear Missile Launcher"), en("Neutron Missile Launcher"), en("EMP Missile Launcher"), en("Anti Missile Defense System"), en("Mobile Missile Defense"),
    en("Automatically repairs aircraft"), en("Space Teleporter"),
    en("Infantry Kbot"), en("Medium Infantry Kbot"), en("Rocket Kbot"), en("Heavy Rocket Kbot"), en("Missile Kbot"), en("Anti-Air Kbot"), en("Artillery Kbot"),
    en("Mobile Mortar Kbot"), en("Assault Kbot"), en("Fast Attack Kbot"), en("Armored Assault Kbot"), en("Adv. Armored Assault Kbot"), en("Gun-slinging Kbot"),
    en("Sniper Kbot"), en("SPY Kbot"), en("Amphibious Kbot"), en("Fast Light Scout Kbot"), en("Fast Assist-Repair Kbot"), en("Experimental Kbot"), en("Crawling Bomb"),
    en("Scout"), en("Fast Attack Vehicle"), en("Fast Assault Tank"), en("Assault Tank"), en("Medium Assault Tank"), en("Heavy Assault Tank"), en("Very Heavy Assault Tank"),
    en("Riot Tank"), en("Lightning Tank"), en("Amphibious Tank"), en("Spider Assault Vehicle"), en("Mobile Missile Launcher"), en("Missile Launcher"),
    en("Mobile Rocket Launcher"), en("Mobile Flak Vehicle"), en("Mine Layer Vehicle"), en("Ground Transport"),
    en("Scout Hovercraft"), en("Hovertank"), en("Anti-Air Hovercraft"), en("Hovercraft Rocket Launcher"), en("Transport Hovercraft"),
    en("Air Scout"), en("Fighter"), en("Stealth Fighter"), en("Seaplane Fighter"), en("Bomber"), en("Strategic Bomber"), en("Torpedo Bomber"), en("Torpedo Seaplane"), en("Gunship"), en("Air Transport"),
    en("Scout Ship"), en("Cruiser"), en("Battleship"), en("Missile Ship"), en("Anti-Air Ship"), en("Light Carrier"), en("Transport Ship"),
    en("Submarine"), en("Submarine Killer"), en("Battle Sub"),
    en("Low Damage, Med. Range Mine"), en("Low Damage, Large Range Mine"), en("Med. Damage, Small Range Mine"), en("Med. Damage, Med. Range Mine"), en("Med. Damage, Large Range Mine"),
    en("High Damage, Small Range Mine"), en("High Damage, Med. Range Mine"), en("High Damage, Large Range Mine"),
    en("Indigenous Lifeform"),
];

/// Weapons.
pub const WEAPONS: &[&str] = &[
    en("Laser"), en("Light Laser"), en("High Energy Laser"), en("Energy Laser"), en("Lightning Gun"), en("Paralyzer"), en("Flame Thrower"), en("Disintegrator"),
    en("Light Cannon"), en("Heavy Cannon"), en("Plasma Cannon"), en("Pop-up Cannon"), en("Gauss Cannon"), en("Flak Cannon"), en("Bertha Cannon"), en("Intimidator Cannon"),
    en("Cruiser Cannon"), en("BattleShip Cannon"), en("Annihilator Weapon"), en("Doomsday Weapon"),
    en("Rocket"), en("Rockets"), en("Heavy Rockets"), en("Missiles"), en("Guided Missiles"), en("Nuclear Missile"), en("Atomic Blast Weapon"),
    en("Bombs"), en("Advanced Bombs"), en("Depth Charge"), en("Guided Torpedo"), en("Unguided Torpedo"),
];

/// What stands and lies on the maps.
pub const FEATURES: &[&str] = &[
    en("Wreckage"), en("Damaged Terrain"), en("Damaged Surface"), en("Rubble"), en("Crater"), en("Hole"), en("Rock"), en("Spire"), en("Ice Chunks"),
    en("Metal Deposit"), en("Thermal Vent"), en("Tree"), en("Burnt Tree"), en("Plant"), en("Burnt Plant"), en("Foliage"), en("Burnt Foliage"), en("Oolok Tree"),
    en("Anemone"), en("Coral"), en("seaweed"), en("Gasbag"), en("Building"), en("Ruin"), en("Glyph"), en("Car"), en("Pipe"), en("Streetlight"), en("Manhole"),
    en("Monorail Track"), en("Public Art"), en("Cheese Factory"), en("Public Hygiene Pod"), en("Climatic Optimizer"), en("Thermal Regulator"), en("Regulator Complex"),
    en("Transit Node"), en("Node"), en("Comm Uplink"), en("Microwave Relay"), en("Seismic Monitor"), en("Pressure Valve"), en("Ventilation Engine"), en("DragonsTeeth"), en("barrier"),
];

/// What stands on TA Reborn's own winter maps (`assets/reborn/features/festive`).
pub const FESTIVE: &[&str] = &[
    en("Decorated Fir"), en("Great Decorated Fir"), en("Snowy Pine"), en("Snowy Boulder"), en("Snowman"), en("Ice Sculpture"), en("Ice Lanterns"),
    en("Street Lantern"), en("Lantern String"), en("Cottage"), en("Clock Tower"), en("Presents"), en("Sleigh"), en("Fireworks"),
];

/// What TA Reborn's own maps say of themselves (`assets/reborn/maps`), without their size and how many they are for
/// (`map::blurb`, `map::for_up_to`).
pub const OWN_MAPS: &[&str] = &[
    en("The island continent: the red centre's deserts and salt lakes, the tropical north, the Great Dividing Range and the bases round the coasts."),
    en("Basalt terraces over a river of fire and its molten lakes, spires on the heights."),
    en("A ring of wooded keys round a turquoise lagoon, reefs in the shallows and deep water between: a map for fleets."),
    en("Two basalt plateaus over a river of fire and its molten lake, crossed by bridges of rock."),
    en("Mountain villages ring in the New Year over three frozen lakes: clock towers and fireworks in their squares, the passes lit with lanterns."),
    en("Decks of plating over coolant channels, ramps between the levels and bunkers to fight from."),
    en("Christmas in a snowbound valley: a frozen river and its pond, two villages round their great firs, lanterns lit along the roads through the pines."),
    en("A volcano's great crater, its molten lake ringed by the rim, terraces of basalt and ash falling away to seas of fire."),
    en("A rainforest without end: rivers and lakes, reed marshes and tarns, and the jungle closing over the trails."),
    en("A world-forge of decks stacked three high over coolant canals, towers and pipework on every level."),
    en("A river cuts a canyon through green highlands: forests, lakes, cliffs and passes."),
    en("Four bases on the snowy ridges, a frozen river winding through the vale below, villages along its banks hung with lights for Christmas."),
    en("Six rocks round a station at the balance point, gantries spoked out to them across the void."),
    en("A town in the snow waits for the New Year: its clock tower in the square between the bases, fireworks ready round it, lanterns strung over the lanes."),
    en("A great basin of salt pans and dunes ringed by mesas, oases strung along dry river beds."),
    en("An old wood in a mossy vale: a stream and its tarn between two clearings, fords and forest paths."),
    en("A continent of basalt in a sea of fire, its arms reaching out across it, spires on the ash and young flows down the slopes."),
    en("A reactor's grid of armoured blocks on two levels of plating, cut by coolant canals."),
    en("Red mesas and buttes over a dry river's canyon: talus, desert pavement and the ramps between the heights."),
    en("Two great rocks drifting in the void, smaller ones between them, long gantries from rock to rock and the stars below."),
    en("Wooded islands on a turquoise sea: beaches, coves and deep channels for the fleets."),
    en("Two coasts face each other across a wide ocean: headlands and beaches, coves and river mouths, island chains rich in metal, and a shallow bank for hovercraft cut by deep channels for the fleets."),
    en("A field of rocks without number adrift in the void, a web of gantries between them, and the stars all round."),
    en("Islands without number under rocky peaks, reefs and channels between them: fleets, landings and the air."),
    en("A sea of dunes between two rock plateaus, an oasis on either flank and ruins half buried in the sand."),
    en("The whole world from the Arctic's ice to the Southern Ocean: the deserts and the rainforests, a base on every inhabited continent, the oceans between them for fleets."),
    en("Forested ridges climb to bare peaks over a river and its lakes: passes, fords and long timber trails."),
    en("Two islands face each other across a coral sea, a sand bar to wade between them, islets and a harbour by each base for the fleets."),
    en("From sea to shining sea: the Rockies and the Sierra, the south-west's deserts, the Great Plains, the Great Lakes and the forests of the east."),
];

/// The campaigns, by the names of their files (`mission::campaigns`): the original's, Core Contingency's and Battle
/// Tactics'.
pub const CAMPAIGNS: &[&str] = &[
    en("Arm Campaign"), en("Core Campaign"), en("Arm Campaign - Core Contingency"), en("Core Campaign - Core Contingency"),
    en("Battle Tactics - Arm Very Short"), en("Battle Tactics - Arm Short"), en("Battle Tactics - Arm Medium"), en("Battle Tactics - Arm Long"),
    en("Battle Tactics - Core Very Short"), en("Battle Tactics - Core Short"), en("Battle Tactics - Core Medium"), en("Battle Tactics - Core Long"),
];

/// The kinds of world.
pub const WORLDS: &[&str] = &[
    en("Green planet"), en("Red Planet"), en("Water World"), en("Archipelago"), en("Desert"), en("Wet Desert"), en("Lava"), en("Ice"), en("Lush"), en("Metal"),
    en("Lunar"), en("Slate"), en("Acid"), en("Crystal"), en("Urban"), en("Earth"), en("Asteroid Belt"),
];

/// Words the interface uses for something else as well (an achievement is called Destroyer): the
/// data's, and the interface's words for what the data means by it, which another language has
/// another word for.
pub const SAID_APART: &[(&str, &str)] = &[("Destroyer", en("Destroyer (ship)"))];

/// Every text of the data that the interface has words for, with those words: what they are
/// translated by.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    [UNITS, DESCRIPTIONS, WEAPONS, FEATURES, FESTIVE, CAMPAIGNS, OWN_MAPS, WORLDS].into_iter().flatten().map(|&word| (word, word)).chain(SAID_APART.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_are_their_own_key_and_names_have_none() {
        let key = |text: &str| all().find(|(word, _)| *word == text).map(|(_, key)| key);
        assert_eq!(key("Metal Extractor"), Some("Metal Extractor"));
        assert_eq!(key("Destroyer"), Some("Destroyer (ship)"), "the interface's Destroyer is an achievement");
        assert_eq!(key("Peewee"), None);
        assert_eq!(key("Destroyer (ship)"), None);
    }

    /// What TA Reborn's own maps and what stands on them are called has its words: a new map, or other words for one,
    /// would be in English in every language.
    #[test]
    fn our_own_maps_have_their_words() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/reborn");
        let files = |folder: &str, ending: &str| -> Vec<std::path::PathBuf> {
            std::fs::read_dir(assets.join(folder)).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == ending)).collect()
        };
        let known: std::collections::HashSet<&str> = all().map(|(word, _)| word).collect();
        let (mut said, mut maps) = (std::collections::HashSet::new(), 0);
        for file in files("maps", "ota") {
            let map = crate::map::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&std::fs::read(&file).unwrap()));
            let whole = crate::map::blurb(&map.description);
            let (words, players) = crate::map::for_up_to(&whole);
            assert!(known.contains(words) && players.is_some(), "{}: {words:?}", file.display());
            assert!(known.contains(map.planet.as_str()), "{}: the world {:?}", file.display(), map.planet);
            said.insert(words.to_string());
            maps += 1;
        }
        assert!(maps >= 29 && OWN_MAPS.iter().all(|words| said.contains(*words)), "{maps} maps, none of whose words are left over");
        for file in files("features/festive", "tdf") {
            for section in &ta_formats::tdf::parse_bytes(&std::fs::read(&file).unwrap()).sections {
                let what = section.get_str("description", "");
                assert!(known.contains(what.as_str()), "{}: {what:?}", file.display());
            }
        }
    }

    #[test]
    fn each_word_is_there_once() {
        let mut seen = std::collections::HashSet::new();
        for (word, _) in all() {
            assert!(seen.insert(word), "{word} twice");
            assert_eq!(word, word.trim(), "{word:?}: as the data's texts are looked up");
        }
    }
}
