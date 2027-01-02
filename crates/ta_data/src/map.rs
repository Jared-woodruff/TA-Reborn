//! Map metadata from `maps/<name>.ota`, where a map comes from ([`Origin`]), and how it is drawn
//! ([`Atmosphere`]: its time of day, weather and world, TA Reborn's own keys).

use std::path::Path;

use ta_formats::tdf::{TdfDocument, TdfSection};

use crate::words::en;

/// One game-type schema of a map (TA maps define several: skirmish/network variants).
#[derive(Clone, Debug, Default)]
pub struct MapSchema {
    pub kind: String,
    pub ai_profile: String,
    pub surface_metal: f64,
    pub moho_metal: f64,
    pub human_metal: f64,
    pub computer_metal: f64,
    pub human_energy: f64,
    pub computer_energy: f64,
    pub meteor_weapon: String,
    pub meteor_radius: f64,
    pub meteor_density: f64,
    pub meteor_duration: f64,
    pub meteor_interval: f64,
    /// Start positions by player slot (1-based in TA; stored in slot order).
    pub start_positions: Vec<(u32, f32, f32)>,
    /// Extra units/features placed by the schema (missions).
    pub placed: Vec<PlacedObject>,
    /// Every key of the schema's own and its value, as written, in the file's order (its
    /// subsections left out): what the computer players made as mods are told of it
    /// (`ta_ai_api::MapKeys`).
    pub keys: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct PlacedObject {
    pub what: String,
    pub x: f32,
    pub z: f32,
    pub player: u32,
    pub ident: String,
}

#[derive(Clone, Debug, Default)]
pub struct MapInfo {
    pub name: String,
    pub description: String,
    /// Its planet (`planet`): the world TA groups it with. Eight of TA's own maps leave it empty: theirs is
    /// known by their names. Empty for any other map that names none (see [`MapInfo::told_by_its_land`]).
    pub planet: String,
    pub tidal_strength: f64,
    pub solar_strength: f64,
    pub lava_world: bool,
    pub min_wind: f64,
    pub max_wind: f64,
    pub gravity: f64,
    pub kill_mul: f64,
    pub num_players: String,
    pub size: String,
    pub water_does_damage: bool,
    pub water_damage: f64,
    /// Its art was painted by TA Reborn's own tools (`rebornart=1`: a map converted from
    /// Supreme Commander), not by TA's painters: the renderer cleans no painter's hatching from it.
    pub reborn_art: bool,
    /// The Supreme Commander map it was made from (`supcommap`, that map's folder: `SCMP_009`).
    pub supcom_source: Option<String>,
    /// Its time of day, weather and the world it is drawn as, where it names them
    /// (`reborntime`, `rebornweather`, `rebornworld`).
    pub atmosphere: Atmosphere,
    pub schemas: Vec<MapSchema>,
    /// Every key of the `[GlobalHeader]`'s own and its value, as written, in the file's order (its
    /// schemas left out): what the computer players made as mods are told of the map
    /// (`ta_ai_api::MapKeys`).
    pub keys: Vec<(String, String)>,
}

/// The keys of a map's [`Atmosphere`] in its OTA's `[GlobalHeader]` (TA Reborn's own: TA ignores
/// them).
pub const TIME_KEY: &str = "reborntime";
pub const WEATHER_KEY: &str = "rebornweather";
pub const WORLD_KEY: &str = "rebornworld";

/// The worlds a map may be drawn as (`rebornworld`): the planets of TA's maps and of TA Reborn's
/// own, each drawn as maps of that planet are (its ground's detail and colour, its sky, the ground
/// beyond the map's edges, the weather and what hangs in the air).
pub const WORLDS: [&str; 17] = [
    "Green Planet", "Lush", "Archipelago", "Water World", "Wet Desert", "Desert", "Red Planet", "Lava", "Metal", "Urban", "Ice", "Slate", "Lunar", "Crystal", "Acid", "Earth", "Asteroid Belt",
];

/// The time of day a map is drawn at (`reborntime`): taken where the player's TIME OF DAY is TA's
/// day (their own dawn, dusk, night or day and night wins), and by the modern camera (the classic
/// view keeps TA's light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MapTime {
    /// TA's own light (`day`): as though the map named none.
    Day,
    /// The settings' dawn, dusk and moonlit night (`dawn`, `dusk`, `night`).
    Dawn,
    Dusk,
    Night,
    /// A day and a night every twenty minutes of play (`cycle`), as the setting's.
    Cycle,
    /// A clock of its own, hours from midnight, 0 to 24 (`reborntime=21.5`).
    Hours(f32),
}

impl MapTime {
    /// The words `reborntime` takes besides a number of hours.
    pub const WORDS: [&str; 5] = ["dawn", "day", "dusk", "night", "cycle"];

    /// A `reborntime` value as the game reads it (case aside); none when it reads as no time.
    pub fn parse(value: &str) -> Option<MapTime> {
        let value = value.trim();
        Some(match value.to_ascii_lowercase().as_str() {
            "dawn" => MapTime::Dawn,
            "day" => MapTime::Day,
            "dusk" => MapTime::Dusk,
            "night" => MapTime::Night,
            "cycle" => MapTime::Cycle,
            _ => MapTime::Hours(value.parse::<f32>().ok().filter(|h| (0.0..=24.0).contains(h))?),
        })
    }

    /// How `reborntime` says it.
    pub fn value(self) -> String {
        match self {
            MapTime::Dawn => "dawn".into(),
            MapTime::Day => "day".into(),
            MapTime::Dusk => "dusk".into(),
            MapTime::Night => "night".into(),
            MapTime::Cycle => "cycle".into(),
            MapTime::Hours(h) => format!("{}", (h * 100.0).round() / 100.0),
        }
    }
}

/// The weather over a map (`rebornweather`), in place of its world's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapWeather {
    /// Nothing falls: no showers, no snow (a world's embers, dust, spores and glitter stay, being
    /// the world's own).
    Clear,
    /// Showers that come and go, as green worlds have them, on any world.
    Showers,
    /// Rain the whole battle, heavier at times, with lightning in the heaviest.
    Rain,
}

impl MapWeather {
    pub const ALL: [MapWeather; 3] = [MapWeather::Clear, MapWeather::Showers, MapWeather::Rain];

    /// A `rebornweather` value as the game reads it (case aside).
    pub fn parse(value: &str) -> Option<MapWeather> {
        MapWeather::ALL.into_iter().find(|w| w.value().eq_ignore_ascii_case(value.trim()))
    }

    /// How `rebornweather` says it.
    pub fn value(self) -> &'static str {
        match self {
            MapWeather::Clear => "clear",
            MapWeather::Showers => "showers",
            MapWeather::Rain => "rain",
        }
    }
}

/// How a map is drawn, where its OTA says (TA Reborn's own keys in its `[GlobalHeader]`; TA
/// ignores them): its time of day (`reborntime`), its weather (`rebornweather`) and the world it is
/// drawn as (`rebornworld`), when that should differ from its `planet` (which TA groups maps by,
/// and the editor offers features by). Presentation only: none of it changes how the battle plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Atmosphere {
    pub time: Option<MapTime>,
    pub weather: Option<MapWeather>,
    /// One of [`WORLDS`], as written there.
    pub world: Option<&'static str>,
}

/// A key of a map's [`Atmosphere`] the game reads as not given: its key and its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtmosphereProblem {
    pub key: &'static str,
    pub value: String,
}

impl Atmosphere {
    /// A map's atmosphere from its OTA's `[GlobalHeader]`, and the keys given that read as none
    /// (an empty value is none given).
    pub fn read(header: &TdfSection) -> (Atmosphere, Vec<AtmosphereProblem>) {
        let mut problems = Vec::new();
        let take = |key: &'static str| {
            let value = header.get(key).map(str::trim).filter(|v| !v.is_empty())?;
            Some((key, value.to_string()))
        };
        let mut atmosphere = Atmosphere::default();
        if let Some((key, value)) = take(TIME_KEY) {
            atmosphere.time = MapTime::parse(&value);
            if atmosphere.time.is_none() {
                problems.push(AtmosphereProblem { key, value });
            }
        }
        if let Some((key, value)) = take(WEATHER_KEY) {
            atmosphere.weather = MapWeather::parse(&value);
            if atmosphere.weather.is_none() {
                problems.push(AtmosphereProblem { key, value });
            }
        }
        if let Some((key, value)) = take(WORLD_KEY) {
            atmosphere.world = world(&value);
            if atmosphere.world.is_none() {
                problems.push(AtmosphereProblem { key, value });
            }
        }
        (atmosphere, problems)
    }
}

/// TA's own maps whose OTA leaves `planet` empty, and the world each of them belongs to by its land and
/// what stands on it ([`world_of`] says the same of them), so that they are listed, told of and drawn as
/// that world's maps are.
const NAME_NO_WORLD: [(&str, &str); 8] = [
    ("Assault on Suburbia", "Urban"),
    ("Crater Islands", "Green Planet"),
    ("Crystal Treasure Island", "Crystal"),
    ("Eastside Westside", "Urban"),
    ("Mounds of Mars", "Red Planet"),
    ("Polyp Fields", "Water World"),
    ("Steel Jungle", "Urban"),
    ("Town & Country", "Urban"),
];

/// Whether a feature `world` belongs on a map of `planet` (both as the data spells them:
/// "Green Planet" maps use "greenworld" features, "Red Planet" "mars", "Lunar" "moon", TA Reborn's
/// asteroids the moon's too).
/// Features of every world ("All Worlds") fit anywhere.
pub fn world_matches(planet: &str, world: &str) -> bool {
    let (p, w) = (plain(planet), plain(world));
    if of_every_world(&w) {
        return true;
    }
    let p = match p.as_str() {
        "red" => "mars".to_string(),
        "lunar" | "asteroidbelt" => "moon".to_string(),
        "" => "green".to_string(),
        // (TA Reborn's real places hold the green, lush, island, desert and ice worlds' features.)
        "earth" => return ["green", "lush", "archipelago", "desert", "ice"].iter().any(|k| world_matches(k, world)),
        _ => p,
    };
    p == w || p.starts_with(&w) || w.starts_with(&p)
}

/// A planet's or a feature's world in small letters, without "planet", "world" and spaces.
fn plain(name: &str) -> String {
    name.to_ascii_lowercase().replace("planet", "").replace("world", "").replace(' ', "")
}

fn of_every_world(plain: &str) -> bool {
    matches!(plain, "" | "all" | "alls")
}

/// The world of a map that names none, by what stands on it: `features` gives the `world` of each feature
/// laid on it, and the one most of them belong to is the map's, one of [`WORLDS`]. (A city's parks hold more
/// trees than its streets do buildings: one in twelve of an urban world makes it one.) None where nothing on
/// it belongs to a world.
pub fn world_of<'a>(features: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    let mut count: std::collections::BTreeMap<String, usize> = Default::default();
    for world in features {
        let world = plain(world);
        if !of_every_world(&world) {
            *count.entry(world).or_default() += 1;
        }
    }
    let all: usize = count.values().sum();
    let mut most: Vec<(String, usize)> = count.into_iter().collect();
    most.sort_by_key(|(world, n)| (!(world == "urban" && n * 12 >= all), std::cmp::Reverse(*n)));
    most.iter().find_map(|(world, _)| WORLDS.into_iter().find(|w| world_matches(w, world)))
}

/// The world of that name (case aside), one of [`WORLDS`].
pub fn world(name: &str) -> Option<&'static str> {
    let name = name.trim();
    WORLDS.into_iter().find(|w| w.eq_ignore_ascii_case(name))
}

/// Where a map comes from, as the menus tell maps apart: Total Annihilation's own, one of its
/// expansions', TA Reborn's own, one made from Supreme Commander's, or a mod's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    /// Total Annihilation's own: its archives', the 3.1 patch's and Cavedog's downloads' (`.ufo`).
    #[default]
    TotalAnnihilation,
    /// Core Contingency's, TA's first expansion (`cc*.ccx`).
    CoreContingency,
    /// Battle Tactics', TA's second expansion (`bt*.ccx`, `tactics*.hpi`).
    BattleTactics,
    /// TA Reborn's own (built in: `assets/reborn/maps`).
    Reborn,
    /// Made from one of Supreme Commander: Forged Alliance's on the player's computer (its OTA
    /// names the map it was made from: `supcommap`).
    SupremeCommander,
    /// A mod's or a map pack's (a map made in the map editor is one).
    Mod,
}

/// Total Annihilation's own archives in its folder besides `totala*.hpi` (lower case): its worlds,
/// the 3.1 patch, and Cavedog's downloads, as the game's releases carry them.
const TA_OWN: [&str; 13] = [
    "worlds.hpi", "rev31.gp3", "afark.ufo", "aflea.ufo", "ascarab.ufo", "cometctr.ufo", "cornecro.ufo", "cormabm.ufo", "corplas.ufo",
    "evadrivd.ufo", "example.ufo", "floggen.ufo", "mndsmars.ufo",
];

impl Origin {
    pub const ALL: [Origin; 6] = [Origin::TotalAnnihilation, Origin::CoreContingency, Origin::BattleTactics, Origin::Reborn, Origin::SupremeCommander, Origin::Mod];

    /// The origin of a map whose terrain (`maps/<map>.tnt`) is read from `file`, of the file
    /// system's layer `layer`, its OTA read as `info`. The game's own maps are layer `base`'s, the
    /// archive they are in telling an expansion's.
    pub fn of(layer: &str, file: &Path, info: &MapInfo) -> Origin {
        if info.supcom_source.is_some() {
            return Origin::SupremeCommander;
        }
        if layer == ta_vfs::BUILTIN_LAYER {
            return Origin::Reborn;
        }
        if layer != "base" {
            return Origin::Mod;
        }
        let archive = file.file_name().map(|name| name.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if archive.starts_with("cc") && archive.ends_with(".ccx") {
            Origin::CoreContingency
        } else if (archive.starts_with("bt") && archive.ends_with(".ccx")) || archive.starts_with("tactics") {
            Origin::BattleTactics
        } else if archive.starts_with("totala") || TA_OWN.contains(&archive.as_str()) {
            Origin::TotalAnnihilation
        } else {
            // (An archive a player put in the game's folder: a map pack's, as TA's players
            // brought maps.)
            Origin::Mod
        }
    }

    /// Its name, to translate ("Core Contingency").
    pub fn name(self) -> &'static str {
        match self {
            Origin::TotalAnnihilation => en("Total Annihilation"),
            Origin::CoreContingency => en("Core Contingency"),
            Origin::BattleTactics => en("Battle Tactics"),
            Origin::Reborn => en("TA Reborn"),
            Origin::SupremeCommander => en("Supreme Commander"),
            Origin::Mod => en("Mods and map packs"),
        }
    }

    /// Its tag in a list of maps, short ("CC"), to translate.
    pub fn tag(self) -> &'static str {
        match self {
            Origin::TotalAnnihilation => en("TA"),
            Origin::CoreContingency => en("CC"),
            Origin::BattleTactics => en("BT"),
            Origin::Reborn => en("REBORN"),
            Origin::SupremeCommander => en("SUPCOM"),
            Origin::Mod => en("MOD"),
        }
    }

    /// What a map of it is, in a line, to translate.
    pub fn about(self) -> &'static str {
        match self {
            Origin::TotalAnnihilation => en("One of Total Annihilation's own maps."),
            Origin::CoreContingency => en("From Core Contingency, Total Annihilation's first expansion."),
            Origin::BattleTactics => en("From Battle Tactics, Total Annihilation's second expansion."),
            Origin::Reborn => en("One of TA Reborn's own maps, made for it."),
            Origin::SupremeCommander => en("Made from a map of Supreme Commander: Forged Alliance, from your own copy of the game."),
            Origin::Mod => en("From a mod or a map pack, or made in the map editor."),
        }
    }
}

impl MapInfo {
    pub fn from_ota(doc: &TdfDocument) -> MapInfo {
        let Some(h) = doc.section("GlobalHeader") else { return MapInfo::default() };
        let f = |k: &str, d: f64| h.get_f64_or(k, d);
        let st = |k: &str| h.get(k).unwrap_or("").trim().to_string();
        let schemas = h
            .sections
            .iter()
            .filter(|s| s.name.to_ascii_lowercase().starts_with("schema"))
            .map(parse_schema)
            .collect();
        let name = st("missionname");
        let mut planet = st("planet");
        if planet.is_empty() && let Some((_, world)) = NAME_NO_WORLD.iter().find(|(map, _)| map.eq_ignore_ascii_case(&name)) {
            planet = world.to_string();
        }
        MapInfo {
            name,
            description: st("missiondescription"),
            planet,
            tidal_strength: f("tidalstrength", 0.0),
            solar_strength: f("solarstrength", 0.0),
            lava_world: h.get_bool_or("lavaworld", false),
            min_wind: f("minwindspeed", 0.0),
            max_wind: f("maxwindspeed", 0.0),
            gravity: f("gravity", 112.0),
            kill_mul: f("killmul", 50.0),
            num_players: st("numplayers"),
            size: st("size"),
            water_does_damage: h.get_bool_or("waterdoesdamage", false),
            water_damage: f("waterdamage", 0.0),
            reborn_art: h.get_bool_or("rebornart", false),
            supcom_source: Some(st("supcommap")).filter(|source| !source.is_empty()),
            atmosphere: Atmosphere::read(h).0,
            schemas,
            keys: h.entries.clone(),
        }
    }

    /// Its planet told by what stands on it ([`world_of`]), where neither its OTA nor its name tells it.
    pub fn told_by_its_land(mut self, map: &ta_formats::tnt::TntMap, data: &crate::GameData) -> MapInfo {
        if self.planet.is_empty() {
            let laid = map.features.iter().filter_map(|&f| data.feature(map.feature_names.get(f as usize)?));
            self.planet = world_of(laid.map(|f| f.world.as_str())).unwrap_or_default().to_string();
        }
        self
    }

    /// The world the map is drawn as: the one its `rebornworld` names, else its planet.
    pub fn drawn_as(&self) -> &str {
        self.atmosphere.world.unwrap_or(&self.planet)
    }
}

/// A map Skirmish offers (and a scenario may be set on): its file stem, its title (the OTA's
/// name, else the stem), what its OTA says, and its start positions as the designer meant them.
#[derive(Clone, Debug)]
pub struct SkirmishMap {
    pub stem: String,
    pub title: String,
    pub info: MapInfo,
    pub starts: usize,
}

/// The maps Skirmish offers of the game's files: those with an OTA and a terrain and at least two
/// start positions, the campaigns' left out by their numbering ([`campaign_stem`]). In the files'
/// order (by stem; their OTAs read on every core).
pub fn skirmish_maps(vfs: &ta_vfs::Vfs) -> Vec<SkirmishMap> {
    use rayon::prelude::*;
    vfs.list("maps", Some("ota"), false)
        .par_iter()
        .filter_map(|path| {
            let bytes = vfs.read_opt(path)?;
            let info = MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&bytes));
            // OTAs list StartPos1..10 even on small maps; `numplayers` ("2, 3, 4") is the
            // designer's real limit.
            let listed = info.schemas.first().map_or(0, |s| s.start_positions.len());
            let designed = info.num_players.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<usize>().ok()).max();
            let starts = designed.map_or(listed, |d| d.min(listed));
            let stem = path.trim_start_matches("maps/").trim_end_matches(".ota").to_string();
            if starts < 2 || campaign_stem(&stem) || !vfs.exists(&format!("maps/{stem}.tnt")) {
                return None;
            }
            // Title-case the file stem when the OTA has no name.
            let title = if info.name.trim().is_empty() { stem.clone() } else { info.name.trim().to_string() };
            Some(SkirmishMap { stem, title, info, starts })
        })
        .collect()
}

/// Whether a map's file stem is one of the campaigns' ("cc5", "ac12", "exp1ac3"...): Skirmish
/// doesn't list those.
pub fn campaign_stem(stem: &str) -> bool {
    let stem = stem.to_ascii_lowercase();
    stem.len() <= 9
        && ["ac", "cc", "bt", "exp1ac", "exp1cc", "ec", "am", "cm", "ct"].iter().any(|p| {
            stem.strip_prefix(p).is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
        })
}

fn parse_schema(s: &TdfSection) -> MapSchema {
    let f = |k: &str, d: f64| s.get_f64_or(k, d);
    let mut schema = MapSchema {
        kind: s.get_str("Type", ""),
        ai_profile: s.get_str("aiprofile", "DEFAULT"),
        surface_metal: f("SurfaceMetal", 0.0),
        moho_metal: f("MohoMetal", 0.0),
        human_metal: f("HumanMetal", 1000.0),
        computer_metal: f("ComputerMetal", 1000.0),
        human_energy: f("HumanEnergy", 1000.0),
        computer_energy: f("ComputerEnergy", 1000.0),
        meteor_weapon: s.get_str("MeteorWeapon", ""),
        meteor_radius: f("MeteorRadius", 0.0),
        meteor_density: f("MeteorDensity", 0.0),
        meteor_duration: f("MeteorDuration", 0.0),
        meteor_interval: f("MeteorInterval", 0.0),
        keys: s.entries.clone(),
        ..Default::default()
    };
    for group in ["specials", "units", "features"] {
        let Some(list) = s.section(group) else { continue };
        for item in &list.sections {
            let what = item.get("specialwhat").or_else(|| item.get("Unitname")).or_else(|| item.get("featurename")).unwrap_or("");
            let x = item.get_f32_or("XPos", 0.0);
            let z = item.get_f32_or("ZPos", 0.0);
            let lower = what.trim().to_ascii_lowercase();
            if let Some(n) = lower.strip_prefix("startpos").and_then(|n| n.trim().parse::<u32>().ok()) {
                schema.start_positions.push((n, x, z));
            } else if !lower.is_empty() {
                schema.placed.push(PlacedObject {
                    what: what.trim().to_string(),
                    x,
                    z,
                    player: item.get_i32_or("Player", 0).max(0) as u32,
                    ident: item.get_str("Ident", ""),
                });
            }
        }
    }
    schema.start_positions.sort_by_key(|p| p.0);
    schema
}

/// TA's map descriptions open with the size their designer typed ("18 X 18  Battle in the
/// Many Mesas area."), now and then wrong; the menus show the map's own size beside them. The
/// text without it, its runs of spaces closed up.
pub fn blurb(description: &str) -> String {
    let text = description.trim();
    let rest = size_prefix_end(text).map_or(text, |i| &text[i..]);
    rest.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What is said of a map ([`blurb`]) without how many it is for at most, where it ends so, as
/// TA Reborn's own do ("... Up to 8 players."); and how many.
pub fn for_up_to(blurb: &str) -> (&str, Option<u32>) {
    let split = || {
        let (words, rest) = blurb.strip_suffix(" players.")?.rsplit_once(" Up to ")?;
        Some((words, rest.parse().ok()?))
    };
    split().map_or((blurb, None), |(words, players)| (words, Some(players)))
}

/// Where a leading "W x H" ends (in either case or as ×, then perhaps "map", and the stops
/// after it).
fn size_prefix_end(s: &str) -> Option<usize> {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let width = digits(s);
    if width == 0 {
        return None;
    }
    let rest = s[width..].trim_start().strip_prefix(['x', 'X', '×'])?.trim_start();
    let height = digits(rest);
    if height == 0 {
        return None;
    }
    let mut rest = &rest[height..];
    let word = rest.trim_start();
    if word.get(..3).is_some_and(|m| m.eq_ignore_ascii_case("map")) && !word[3..].starts_with(|c: char| c.is_alphanumeric()) {
        rest = &word[3..];
    }
    let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | ':' | ';' | '-' | '–'));
    Some(s.len() - rest.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map's origin: by the archive TA's own come in, TA Reborn's layer, a mod's, and the OTA of
    /// a map made from Supreme Commander's, wherever it is.
    #[test]
    fn a_maps_origin_is_told_by_where_it_comes_from() {
        let plain = MapInfo::default();
        let of = |layer: &str, file: &str| Origin::of(layer, Path::new(file), &plain);
        assert_eq!(of("base", "C:/GOG Games/Total Annihilation/totala2.hpi"), Origin::TotalAnnihilation);
        assert_eq!(of("base", "C:/TA/Evadrivd.ufo"), Origin::TotalAnnihilation, "Cavedog's downloads are TA's");
        assert_eq!(of("base", "C:/TA/rev31.gp3"), Origin::TotalAnnihilation);
        assert_eq!(of("base", "C:/TA/CCMAPS.CCX"), Origin::CoreContingency);
        assert_eq!(of("base", "C:/TA/btmaps.ccx"), Origin::BattleTactics);
        assert_eq!(of("base", "C:/TA/tactics5.hpi"), Origin::BattleTactics);
        assert_eq!(of(ta_vfs::BUILTIN_LAYER, "C:/TA Reborn/assets/reborn"), Origin::Reborn);
        assert_eq!(of("escalation", "C:/mods/escalation"), Origin::Mod);
        assert_eq!(of("base", "C:/TA/tamec_maps.ufo"), Origin::Mod, "a map pack a player put in the game's folder");
        assert_eq!(of("base", "C:/GOG Games/Total Annihilation"), Origin::Mod, "loose maps in the game's folder");
        let ota = "[GlobalHeader]{missionname=Seton's Clutch;supcommap=SCMP_009;supcomversion=1;}";
        let made = MapInfo::from_ota(&ta_formats::tdf::parse_bytes(ota.as_bytes()));
        assert_eq!(made.supcom_source.as_deref(), Some("SCMP_009"));
        for layer in ["map-pack-supreme-commander", "map-setons-clutch-sc-0123456789abcdef"] {
            assert_eq!(Origin::of(layer, Path::new("C:/mods/x"), &made), Origin::SupremeCommander, "{layer}");
        }
        assert!(Origin::ALL.iter().all(|o| !o.name().is_empty() && !o.tag().is_empty() && !o.about().is_empty()));
    }

    /// A map's time of day, weather and world are read from its header's keys, case aside; one
    /// that reads as none is told, and the map drawn as though it named none.
    #[test]
    fn a_maps_atmosphere_is_read_from_its_header() {
        let read = |keys: &str| {
            let doc = ta_formats::tdf::parse_bytes(format!("[GlobalHeader]{{planet=Green Planet;{keys}}}").as_bytes());
            (MapInfo::from_ota(&doc), Atmosphere::read(doc.section("GlobalHeader").unwrap()).1)
        };
        let (info, problems) = read("reborntime=Night;rebornweather=RAIN;rebornworld=lava;");
        assert_eq!(info.atmosphere, Atmosphere { time: Some(MapTime::Night), weather: Some(MapWeather::Rain), world: Some("Lava") });
        assert_eq!(info.drawn_as(), "Lava");
        assert!(problems.is_empty());
        let (info, _) = read("reborntime=21.5;rebornweather=clear;");
        assert_eq!(info.atmosphere.time, Some(MapTime::Hours(21.5)));
        assert_eq!(info.drawn_as(), "Green Planet", "no world named: its planet");
        let (info, _) = read("reborntime=;");
        assert_eq!(info.atmosphere, Atmosphere::default(), "an empty value is none given");
        let (info, problems) = read("reborntime=25;rebornweather=snow;rebornworld=Mars;");
        assert_eq!(info.atmosphere, Atmosphere::default());
        let told: Vec<(&str, &str)> = problems.iter().map(|p| (p.key, p.value.as_str())).collect();
        assert_eq!(told, [("reborntime", "25"), ("rebornweather", "snow"), ("rebornworld", "Mars")]);
        assert_eq!(MapInfo::default().atmosphere, Atmosphere::default(), "TA's maps name none");
    }

    /// TA's maps whose OTA leaves their world empty have one all the same; any other that names none is told by
    /// what stands on it.
    #[test]
    fn a_map_that_names_no_world_has_one() {
        let read = |keys: &str| MapInfo::from_ota(&ta_formats::tdf::parse_bytes(format!("[GlobalHeader]{{{keys}}}").as_bytes()));
        assert_eq!(read("missionname=Town & Country;planet=;").drawn_as(), "Urban");
        assert_eq!(read("missionname=polyp fields;").planet, "Water World");
        assert_eq!(read("missionname=Town & Country;planet=Lava;").planet, "Lava", "what it names is taken");
        assert_eq!(read("missionname=Town & Country;rebornworld=Ice;").drawn_as(), "Ice");
        assert_eq!(read("missionname=Somewhere Else;").planet, "");
        assert!(NAME_NO_WORLD.iter().all(|(_, w)| world(w) == Some(*w)), "each is a world of ours");

        let of = |worlds: &[&str]| world_of(worlds.iter().copied());
        assert_eq!(of(&["urban", "greenworld", "Urban", "All Worlds"]), Some("Urban"));
        assert_eq!(world_of(["urban"; 9].into_iter().chain(["greenworld"; 90])), Some("Urban"), "a city with its parks");
        assert_eq!(world_of(["urban"; 9].into_iter().chain(["greenworld"; 110])), Some("Green Planet"), "a ruin in the woods");
        assert_eq!(of(&["mars"]), Some("Red Planet"));
        assert_eq!(of(&["moon"]), Some("Lunar"));
        assert_eq!(of(&["greenworld"]), Some("Green Planet"));
        assert_eq!(of(&["desert"]), Some("Desert"));
        assert_eq!(of(&["nowhere", "nowhere", "ice"]), Some("Ice"), "a world nobody knows is passed over");
        assert_eq!(of(&["All Worlds", "", "all"]), None);
        assert_eq!(of(&[]), None);
    }

    /// In the game on this computer: what stands on its maps belongs to the world they name, and on those that
    /// name none to the one given them here.
    #[test]
    fn installed_maps_hold_their_worlds_features() {
        let Ok(game) = ta_vfs::install::discover(None) else { return };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&game.root, "base").unwrap();
        let data = crate::GameData::load(&vfs);
        let (mut told, mut others, mut unnamed) = (0, Vec::new(), 0);
        for path in vfs.list("maps", Some("ota"), false) {
            let info = MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&vfs.read(&path).unwrap()));
            let Some(map) = vfs.read_opt(&format!("{}.tnt", &path[..path.len() - 4])).and_then(|b| ta_formats::tnt::TntMap::parse(&b).ok()) else { continue };
            let land = MapInfo::default().told_by_its_land(&map, &data).planet;
            let named = ta_formats::tdf::parse_bytes(&vfs.read(&path).unwrap()).section("GlobalHeader").and_then(|h| h.get("planet")).is_some_and(|p| !p.trim().is_empty());
            if !named && !info.planet.is_empty() {
                unnamed += 1;
                assert_eq!(land, info.planet, "{path}: what stands on it");
            } else if named && !land.is_empty() {
                told += 1;
                if !land.eq_ignore_ascii_case(&info.planet) {
                    others.push(format!("{path}: {} says its file, {land} what stands on it", info.planet));
                }
            }
        }
        println!("{told} maps name a world, {unnamed} do not; {} hold more of another's features:\n{}", others.len(), others.join("\n"));
        assert!(others.len() * 20 <= told, "what stands on a map tells its world: not so on {} of {told}", others.len());
    }

    /// What `reborntime` and `rebornweather` say reads back as itself.
    #[test]
    fn the_atmospheres_values_read_back() {
        for time in [MapTime::Dawn, MapTime::Day, MapTime::Dusk, MapTime::Night, MapTime::Cycle, MapTime::Hours(0.0), MapTime::Hours(6.25), MapTime::Hours(24.0)] {
            assert_eq!(MapTime::parse(&time.value()), Some(time), "{time:?}");
        }
        for weather in MapWeather::ALL {
            assert_eq!(MapWeather::parse(weather.value()), Some(weather));
        }
        assert!(MapTime::WORDS.iter().all(|w| MapTime::parse(w).is_some_and(|t| !matches!(t, MapTime::Hours(_)))));
        assert!(WORLDS.iter().all(|w| world(&w.to_ascii_uppercase()) == Some(*w)));
    }

    #[test]
    fn map_descriptions_lose_their_typed_size() {
        for (typed, shown) in [
            ("18 X 18  Battle in the Many Mesas area.", "Battle in the Many Mesas area."),
            ("12 x 12  Islands", "Islands"),
            ("11 X 10 map.  Intermittent winds", "Intermittent winds"),
            ("14 X 14, Battle for the Evad River Delta", "Battle for the Evad River Delta"),
            ("9 X 9   Many  spaces", "Many spaces"),
            ("23 X 21  4 Symmetrical Metal Islands", "4 Symmetrical Metal Islands"),
            ("20 X 20 Great map for team play.  Light side vs. dark side.", "Great map for team play. Light side vs. dark side."),
            ("Fight in the open.", "Fight in the open."),
            ("2 v 2 on islands", "2 v 2 on islands"),
            ("10 Xenon pits", "10 Xenon pits"),
            ("", ""),
            ("16 X 16", ""),
        ] {
            assert_eq!(blurb(typed), shown, "{typed:?}");
        }
        assert_eq!(for_up_to("Fords and paths. Up to 2 players."), ("Fords and paths.", Some(2)));
        for other in ["Fords and paths.", "Great map for up to 4 players.", "Up to 4 players.", "Islands. Up to many players."] {
            assert_eq!(for_up_to(other), (other, None));
        }
    }
}
