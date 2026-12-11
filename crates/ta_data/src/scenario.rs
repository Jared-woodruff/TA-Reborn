//! Scenarios' files: battles set up in advance, each with a goal of its own (hold out against
//! waves, hold the hill, get the Commander out...). A scenario is a TOML file: TA Reborn's own are
//! built into the game (`apps/ta_game/scenarios`), the player's own go in the settings folder's
//! `scenarios`, and a mod's in its `scenarios/` (one a mod brings is known by the mod's id and its
//! own, `<mod id>/<id>`: [`mod_id`]). This is the format and what can be told of a file without
//! playing it: the game (`apps/ta_game/src/scenario.rs`) sets them up and plays them, and the mod
//! check reads a mod's as the game does ([`Scenario::parse`], [`Scenario::check_content`]).
//!
//! Units are placed by name at positions given in words that fit any map (`start 2`, `centre`,
//! `start 1 toward start 2 by 600`: [`Ground::place`]).

use serde::Deserialize;

use crate::words::en;

/// The longest id a scenario's own may be, in letters.
pub const MOST_ID_LETTERS: usize = 64;

fn yes() -> bool {
    true
}

fn one() -> u16 {
    1
}

fn one_f() -> f32 {
    1.0
}

/// What kind of challenge a scenario is (its card says so).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Survive,
    Endless,
    Hold,
    Escort,
    Strike,
    Clock,
    Race,
    Battle,
}

impl Kind {
    /// Its name on the scenario's card, to translate.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Survive => en("SURVIVE"),
            Kind::Endless => en("ENDLESS"),
            Kind::Hold => en("HOLD"),
            Kind::Escort => en("ESCORT"),
            Kind::Strike => en("STRIKE"),
            Kind::Clock => en("AGAINST THE CLOCK"),
            Kind::Race => en("RACE"),
            Kind::Battle => en("BATTLE"),
        }
    }
}

/// The time of day: hours (0 midnight, 6.4 dawn, 12 TA's own light, 17.75 dusk), or keys of
/// [seconds, hours] eased between, night falling or dawn coming (past 24 the clock goes round:
/// 30.5 is half past six the next morning).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Hours {
    At(f32),
    Keys(Vec<[f32; 2]>),
}

/// How units placed together stand: in a line facing the enemy, in a grid, or each on a metal
/// deposit of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Formation {
    Line,
    Grid,
    Deposits,
}

/// A battle's mutators as a scenario sets them (`[mutators]`, by the simulation's names:
/// `resources`, `build_speed`, `toughness`, `no_rush_minutes`, `no_air`...): the fields of
/// `ta_sim::Mutators`, which the game makes of them (its tests hold the two alike). A key of
/// another name is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Mutators {
    pub resources: u8,
    pub build_speed: u8,
    pub toughness: u8,
    pub no_rush_minutes: u8,
    pub no_air: bool,
    pub no_naval: bool,
    pub no_nukes: bool,
    pub no_artillery: bool,
    pub no_experimentals: bool,
}

impl Default for Mutators {
    fn default() -> Self {
        Mutators { resources: 4, build_speed: 1, toughness: 4, no_rush_minutes: 0, no_air: false, no_naval: false, no_nukes: false, no_artillery: false, no_experimentals: false }
    }
}

/// The keys of [`Mutators`], as a scenario's `[mutators]` has them.
pub const MUTATOR_KEYS: [&str; 9] = ["resources", "build_speed", "toughness", "no_rush_minutes", "no_air", "no_naval", "no_nukes", "no_artillery", "no_experimentals"];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    /// One line for the list.
    pub tagline: String,
    pub briefing: String,
    /// The map, by its name or file name.
    pub map: String,
    pub kind: Kind,
    /// About how long it takes, in minutes.
    #[serde(default)]
    pub minutes: u32,
    /// Line of sight (the fog of war), and the map known from the start.
    #[serde(default = "yes")]
    pub fog_of_war: bool,
    #[serde(default = "yes")]
    pub mapped: bool,
    pub player: Force,
    #[serde(default, rename = "enemy")]
    pub enemies: Vec<Force>,
    pub victory: Vec<GoalSpec>,
    #[serde(default)]
    pub defeat: Vec<GoalSpec>,
    #[serde(default, rename = "wave")]
    pub waves: Vec<WaveSpec>,
    /// Forces on the player's side (its team): a computer player each ("easy", "normal",
    /// "hard", "chosen"), or nobody ("none", the default).
    #[serde(default, rename = "ally")]
    pub allies: Vec<Force>,
    /// The battle's mutators, as a skirmish's ([`Mutators`]).
    #[serde(default)]
    pub mutators: Option<Mutators>,
    /// The time of day ([`Hours`]).
    #[serde(default)]
    pub time: Option<Hours>,
    /// Rain from the start (`false`: dry weather), over the map's own weather; else the map's
    /// own, or its world's.
    #[serde(default)]
    pub rain: Option<bool>,
    /// Transmissions at their times.
    #[serde(default, rename = "message")]
    pub messages: Vec<MessageSpec>,
}

/// A transmission at its time: who speaks, and what.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageSpec {
    /// Seconds into the battle.
    pub at: u32,
    /// Who speaks ("Arm Command", "Commander Holt").
    pub from: String,
    pub text: String,
    /// Whose link it comes on: "player" (the default), "ally N" or "enemy N" (from 1, in the
    /// file's order).
    #[serde(default)]
    pub side: Option<String>,
    /// Only from this difficulty up.
    #[serde(default)]
    pub from_difficulty: Option<String>,
}

/// A side in a scenario: the player's or an enemy's.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Force {
    /// "ARM", "CORE", or another side of the game data.
    pub side: String,
    /// Where it stands (position words): its Commander, a computer player's base, the camera.
    pub start: String,
    #[serde(default)]
    pub metal: u64,
    #[serde(default)]
    pub energy: u64,
    #[serde(default)]
    pub commander: bool,
    /// Enemies: a computer player plays it ("easy", "normal", "hard", or "chosen": the
    /// difficulty picked), or nobody ("none", the default: its units follow their orders and
    /// fight what comes near).
    #[serde(default)]
    pub ai: Option<String>,
    #[serde(default)]
    pub units: Vec<Placement>,
}

/// Units placed at the start.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub unit: String,
    #[serde(default = "one")]
    pub count: u16,
    pub at: String,
    /// Deliberate rows, grids, or separate metal deposits. Omitted in older scenarios.
    #[serde(default)]
    pub formation: Option<Formation>,
    /// Centre-to-centre distance in pixels (at least the unit's footprint plus clearance).
    #[serde(default)]
    pub spacing: Option<f32>,
    /// A line faces this place; by default it faces the opposing force.
    #[serde(default)]
    pub facing: Option<String>,
    /// They patrol from where they stand to here and back.
    #[serde(default)]
    pub patrol: Option<String>,
    /// Veterans: their experience, in kills.
    #[serde(default)]
    pub xp: u32,
    /// They hold their position (buildings don't move anyway).
    #[serde(default)]
    pub hold: bool,
    /// They fire at will on what their side has on radar or sonar as well, as guns a spotter
    /// directs do (Iron Rain's battery and the radar post that spots for it): everyone else's
    /// fire at will takes on only what their side sees.
    #[serde(default)]
    pub radar_guided: bool,
    /// Only from this difficulty up ("normal", "hard"): extra defenders.
    #[serde(default)]
    pub from: Option<String>,
    /// Only up to this difficulty ("easy", "normal"): help for the player.
    #[serde(default)]
    pub until: Option<String>,
}

/// A goal, in the file: `{ survive = 600 }`, `{ hold = "centre", radius = 400, seconds = 180 }`,
/// `{ destroy = "commander" }`, `{ lose = "commander" }`...
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum GoalSpec {
    /// Victory: still in the game after so many seconds.
    Survive { survive: u32 },
    /// Victory: the player's side alone in the area for so many seconds in all.
    Hold { hold: String, radius: f32, seconds: u32 },
    /// Defeat: the enemy alone in the area for so many seconds in all.
    EnemyHolds { enemy_holds: String, radius: f32, seconds: u32 },
    /// Victory: a unit ("commander", a unit name, or any) gets there.
    Reach {
        reach: String,
        radius: f32,
        #[serde(default)]
        unit: Option<String>,
    },
    /// Victory: "commander" (the enemy's), "everything", "army" (every mobile unit) or every
    /// unit of a type.
    Destroy { destroy: String },
    /// Victory: this much metal made in all.
    Metal { metal: u64 },
    /// Defeat: an enemy made this much metal in all.
    EnemyMetal { enemy_metal: u64 },
    /// Defeat: so many seconds have gone by.
    Time { time: u32 },
    /// Defeat: "commander" (the player's), "everything", or a unit of a type.
    Lose { lose: String },
}

/// Attackers that arrive on schedule.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveSpec {
    /// Seconds into the battle.
    pub at: u32,
    /// Then again every so many seconds, `times` more (0 with `every`: until the battle ends).
    #[serde(default)]
    pub every: u32,
    #[serde(default)]
    pub times: u32,
    /// Each repeat brings this many times the units of the one before.
    #[serde(default = "one_f")]
    pub grow: f32,
    /// Where they appear (position words); several, split by `|`, take turns.
    pub from: String,
    /// Where they attack-move to; by default the player's forces nearest to where they
    /// appear.
    #[serde(default)]
    pub to: Option<String>,
    /// Once there they stay (a hill's defenders) instead of going after the player's forces.
    #[serde(default)]
    pub stay: bool,
    pub units: Vec<WaveUnit>,
    /// Whose they are: the enemy's number in the file, from 1.
    #[serde(default)]
    pub enemy: Option<usize>,
    /// Reinforcements for the player: they come to `to` (else wait where they appear), the
    /// player's to command.
    #[serde(default)]
    pub player: bool,
    /// An ally's reinforcements: its number in the file, from 1.
    #[serde(default)]
    pub ally: Option<usize>,
    /// Only from this difficulty up.
    #[serde(default)]
    pub from_difficulty: Option<String>,
}

impl WaveSpec {
    /// The tick of its `repeat`th coming (0 the first).
    pub fn tick(&self, repeat: u32) -> u64 {
        // A large interval must stay in the future, never wrap back to the opening
        // seconds (or panic in a debug build).
        (self.at as u64 + repeat as u64 * self.every as u64) * 30
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveUnit {
    pub unit: String,
    #[serde(default = "one")]
    pub count: u16,
    /// Always this many, whatever the difficulty and growth (a Krogoth).
    #[serde(default)]
    pub boss: bool,
}

/// Why a file is not a scenario the game plays: its words (English, as the reader or the format
/// gives them), and the line they are about where it is known (from 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    pub message: String,
    pub line: Option<usize>,
}

impl Unread {
    /// A TOML file's fault, from the reader: its words, and the line it is on.
    pub fn of(e: &toml::de::Error, text: &str) -> Unread {
        Unread { message: e.message().trim().to_string(), line: e.span().map(|span| line_at(text, span.start)) }
    }
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for Unread {}

/// Position words that could not be read: the words, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct BadPlace {
    pub words: String,
    pub why: String,
}

impl std::fmt::Display for BadPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{}\": {}", self.words, self.why)
    }
}

impl std::error::Error for BadPlace {}

/// What a scenario needs that the game data or the map lacks (see [`Scenario::check_content`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Need {
    /// A side of this name (`ARM`, or `NAME#index` for a mod's races sharing one).
    Side(String),
    /// A unit of this name.
    Unit(String),
    /// Position words that do not read on this map.
    Place(BadPlace),
    /// A placement on the metal deposits of a unit that extracts none (its name).
    Extractor(String),
}

/// What position words refer to: the map's size and its start positions (world pixels).
pub struct Ground {
    pub size: (f32, f32),
    pub starts: Vec<(f32, f32)>,
}

impl Ground {
    /// Reads position words: a place, `start N` (the map's start position N), `centre`,
    /// `north`, `south`, `east`, `west`, `northeast`..., `X% Z%` (of the map's size) or `X Z`
    /// (pixels); then, if wanted, `toward <place> by <pixels>` and `+ DX DZ` (pixels).
    pub fn place(&self, words: &str) -> Result<(f32, f32), BadPlace> {
        let tokens: Vec<&str> = words.split_whitespace().collect();
        let bad = |why: String| BadPlace { words: words.to_string(), why };
        let mut i = 0;
        let mut p = self.base(&tokens, &mut i).map_err(bad)?;
        while i < tokens.len() {
            match tokens[i].to_ascii_lowercase().as_str() {
                "toward" | "towards" => {
                    i += 1;
                    let q = self.base(&tokens, &mut i).map_err(bad)?;
                    if tokens.get(i).map(|w| w.to_ascii_lowercase()) != Some("by".into()) {
                        return Err(bad("\"toward\" needs \"by <pixels>\"".into()));
                    }
                    let d = number(tokens.get(i + 1)).map_err(bad)?;
                    i += 2;
                    let (dx, dz) = (q.0 - p.0, q.1 - p.1);
                    let len = (dx * dx + dz * dz).sqrt().max(1e-3);
                    p = (p.0 + dx / len * d, p.1 + dz / len * d);
                }
                "+" => {
                    let dx = number(tokens.get(i + 1)).map_err(bad)?;
                    let dz = number(tokens.get(i + 2)).map_err(bad)?;
                    i += 3;
                    p = (p.0 + dx, p.1 + dz);
                }
                other => return Err(bad(format!("what is \"{other}\"?"))),
            }
        }
        if !(p.0.is_finite() && p.1.is_finite()) {
            return Err(bad("position must be finite".into()));
        }
        let margin = 48.0;
        Ok((p.0.clamp(margin, (self.size.0 - margin).max(margin)), p.1.clamp(margin, (self.size.1 - margin).max(margin))))
    }

    fn base(&self, tokens: &[&str], i: &mut usize) -> Result<(f32, f32), String> {
        let (w, h) = self.size;
        let word = tokens.get(*i).ok_or("a place is missing")?.to_ascii_lowercase();
        *i += 1;
        let edge = 0.07;
        let named = match word.as_str() {
            "centre" | "center" | "middle" => Some((0.5, 0.5)),
            "north" => Some((0.5, edge)),
            "south" => Some((0.5, 1.0 - edge)),
            "east" => Some((1.0 - edge, 0.5)),
            "west" => Some((edge, 0.5)),
            "northeast" => Some((1.0 - edge, edge)),
            "northwest" => Some((edge, edge)),
            "southeast" => Some((1.0 - edge, 1.0 - edge)),
            "southwest" => Some((edge, 1.0 - edge)),
            _ => None,
        };
        if let Some((fx, fz)) = named {
            return Ok((w * fx, h * fz));
        }
        if word == "start" {
            let n = tokens.get(*i).and_then(|n| n.parse::<usize>().ok()).ok_or("start needs a positive whole number")?;
            *i += 1;
            return n.checked_sub(1).and_then(|k| self.starts.get(k)).copied().ok_or_else(|| format!("the map has no start position {n}"));
        }
        // Two numbers: percentages of the map's size, or pixels.
        let second = tokens.get(*i).ok_or_else(|| format!("\"{word}\" needs a second number"))?;
        *i += 1;
        let pct = |s: &str| s.strip_suffix('%').map(|v| v.parse::<f32>());
        match (pct(&word), pct(second)) {
            (Some(Ok(x)), Some(Ok(z))) => Ok((w * x / 100.0, h * z / 100.0)),
            (None, None) => Ok((number(Some(&word.as_str()))?, number(Some(second))?)),
            _ => Err(format!("\"{word} {second}\": both in % or both in pixels")),
        }
    }
}

fn number(token: Option<&&str>) -> Result<f32, String> {
    let s = token.ok_or("a number is missing")?;
    let value = s.parse::<f32>().map_err(|_| format!("\"{s}\" is not a number"))?;
    if !value.is_finite() {
        return Err(format!("\"{s}\" is not a finite number"));
    }
    Ok(value)
}

/// A difficulty's rank from its word (0 easy, 1 normal, 2 hard); `None` for "chosen" (the
/// player's pick) or another word.
pub fn difficulty_rank(word: &str) -> Option<u8> {
    match word.to_ascii_lowercase().as_str() {
        "easy" => Some(0),
        "normal" | "medium" => Some(1),
        "hard" => Some(2),
        _ => None,
    }
}

/// The line (from 1) of `text` byte `at` is on.
pub fn line_at(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|&&b| b == b'\n').count() + 1
}

/// The line (from 1) that sets `key` in the table `[table]` of a TOML text: `key = ...` after the
/// table's header and before the next header.
pub fn table_key_line(text: &str, table: &str, key: &str) -> Option<usize> {
    let mut inside = false;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start();
        if line.starts_with('[') {
            inside = line.trim_start_matches('[').split(']').next().is_some_and(|name| name.trim() == table);
        } else if inside && line.strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('=')) {
            return Some(i + 1);
        }
    }
    None
}

/// The line (from 1) of the first place `text` names `name` in quotes, in any case (an unknown
/// unit's: where it is written).
pub fn line_naming(text: &str, name: &str) -> Option<usize> {
    let quoted = format!("\"{}\"", name.to_ascii_lowercase());
    text.lines().position(|line| line.to_ascii_lowercase().contains(&quoted)).map(|i| i + 1)
}

/// A force's side by its key, with a mod's distinct races sharing the same name (`ARM#2`).
pub fn force_side<'a>(data: &'a crate::GameData, key: &str) -> Option<&'a crate::SideDef> {
    match key.split_once('#') {
        Some((name, index)) => data.sides.get(index.parse::<usize>().ok()?).filter(|s| s.name.eq_ignore_ascii_case(name)),
        None => data.sides.iter().find(|s| s.name.eq_ignore_ascii_case(key)),
    }
}

/// The id a mod's scenario is known by: the mod's id, then the scenario's own (`<mod id>/<id>`),
/// so that it is never a built-in one's, the player's own one's or another mod's.
pub fn mod_id(mod_id: &str, id: &str) -> String {
    format!("{mod_id}/{id}")
}

/// The mod a scenario's id says it is of (see [`mod_id`]); none for a built-in one or the
/// player's own.
pub fn mod_of(id: &str) -> Option<&str> {
    id.split_once('/').map(|(module, _)| module)
}

impl Scenario {
    /// A scenario's file read, and held to what the game plays: an id, a goal, difficulties it
    /// knows, sides of the battle that are there... (What it needs of the game data and the map is
    /// [`Scenario::check_content`].)
    pub fn parse(source: &str) -> Result<Scenario, Unread> {
        let s: Scenario = toml::from_str(source).map_err(|e| Unread::of(&e, source))?;
        let invalid = |message: &str| Err(Unread { message: message.to_string(), line: None });
        if s.enemies.len() + s.allies.len() + 1 > MAX_FORCES {
            return invalid("too many scenario players");
        }
        if s.id.trim().is_empty() || s.victory.is_empty() && s.kind != Kind::Endless {
            return invalid("a scenario needs an id and something to win");
        }
        let difficulty = |word: &str| difficulty_rank(word).ok_or_else(|| Unread { message: format!("unknown scenario difficulty {word}"), line: line_naming(source, word) });
        for force in s.forces() {
            if let Some(ai) = force.ai.as_deref()
                && !ai.eq_ignore_ascii_case("none") && !ai.eq_ignore_ascii_case("chosen")
            { difficulty(ai)?; }
            for placement in &force.units {
                if !placement.spacing.is_none_or(|s| s.is_finite() && (16.0..=2048.0).contains(&s)) {
                    return invalid("placement spacing must be between 16 and 2048 pixels");
                }
                if placement.formation.is_none() && (placement.spacing.is_some() || placement.facing.is_some()) {
                    return invalid("spacing and facing need a formation");
                }
                let from = placement.from.as_deref().map(difficulty).transpose()?;
                let until = placement.until.as_deref().map(difficulty).transpose()?;
                if from.zip(until).is_some_and(|(from, until)| from > until) {
                    return invalid("a placement's minimum difficulty exceeds its maximum");
                }
            }
        }
        match &s.time {
            Some(Hours::At(hour)) if !hour.is_finite() => return invalid("scenario time must be finite"),
            Some(Hours::Keys(keys)) if keys.is_empty() || !keys.iter().all(|[time, hour]| time.is_finite() && *time >= 0.0 && hour.is_finite()) => {
                return invalid("scenario time needs finite [seconds, hours] keys with nonnegative seconds");
            }
            _ => {}
        }
        for m in &s.messages {
            s.side_player(m.side.as_deref()).map_err(|message| Unread { message, line: None })?;
            if let Some(word) = &m.from_difficulty { difficulty(word)?; }
        }
        for goal in s.victory.iter().chain(&s.defeat) {
            if let GoalSpec::Hold { radius, .. } | GoalSpec::EnemyHolds { radius, .. } | GoalSpec::Reach { radius, .. } = goal
                && !(radius.is_finite() && *radius > 0.0)
            {
                return invalid("a goal's radius must be finite and positive");
            }
        }
        for w in &s.waves {
            if let Some(word) = &w.from_difficulty { difficulty(word)?; }
            if !w.ally.is_none_or(|k| (1..=s.allies.len()).contains(&k)) {
                return invalid("a wave for an ally the scenario hasn't");
            }
            if w.player as u8 + w.ally.is_some() as u8 + w.enemy.is_some() as u8 > 1 {
                return invalid("a wave is the player's, an ally's or an enemy's");
            }
            if !(w.grow.is_finite() && w.grow >= 0.0) {
                return invalid("wave growth must be finite and nonnegative");
            }
            // (An enemy's wave needs that enemy: else its units would be nobody's.)
            if !w.player && w.ally.is_none() {
                if s.enemies.is_empty() {
                    return invalid("an enemy wave in a scenario without enemies");
                }
                if !w.enemy.is_none_or(|k| (1..=s.enemies.len()).contains(&k)) {
                    return invalid("a wave for an enemy the scenario hasn't");
                }
            }
        }
        Ok(s)
    }

    /// The forces in player order: the player, the enemies, then the allies.
    pub fn forces(&self) -> impl Iterator<Item = &Force> {
        std::iter::once(&self.player).chain(&self.enemies).chain(&self.allies)
    }

    /// An ally's player number (`k` from 0).
    pub fn ally_player(&self, k: usize) -> u8 {
        (1 + self.enemies.len() + k) as u8
    }

    /// The player a message's side names: the player (0), "enemy N" or "ally N".
    pub fn side_player(&self, side: Option<&str>) -> Result<u8, String> {
        let words = side.unwrap_or("player").trim().to_ascii_lowercase();
        let mut parts = words.split_whitespace();
        let (what, which) = (parts.next(), parts.next().map(str::parse::<usize>));
        if parts.next().is_some() {
            return Err(format!("\"{words}\": too many words in a side"));
        }
        match (what, which) {
            (Some("player"), None) => Ok(0),
            (Some("enemy"), Some(Ok(k))) if (1..=self.enemies.len()).contains(&k) => Ok(k as u8),
            (Some("ally"), Some(Ok(k))) if (1..=self.allies.len()).contains(&k) => Ok(self.ally_player(k - 1)),
            _ => Err(format!("\"{words}\": a side is \"player\", \"enemy N\" or \"ally N\"")),
        }
    }

    /// Where each force stands, in player order.
    pub fn starts(&self, ground: &Ground) -> Result<Vec<(f32, f32)>, BadPlace> {
        self.forces().map(|f| ground.place(&f.start)).collect()
    }

    /// Players nobody plays (their units follow their orders).
    pub fn passive(&self, player: u8) -> bool {
        player > 0 && self.forces().nth(player as usize).is_some_and(|f| f.ai.as_deref().is_none_or(|a| a.eq_ignore_ascii_case("none")))
    }

    /// Whether it can be played with this game data on this ground: its sides, its units by name
    /// (a force's `commander`: its side's Commander) and its position words; the first thing
    /// missing.
    pub fn check_content(&self, ground: &Ground, data: &crate::GameData) -> Result<(), Need> {
        self.needs(ground, data).into_iter().next().map_or(Ok(()), Err)
    }

    /// Everything it needs that this game data or this ground lacks, each once, in the order the
    /// file names them (the first is [`Scenario::check_content`]'s).
    pub fn needs(&self, ground: &Ground, data: &crate::GameData) -> Vec<Need> {
        let mut out: Vec<Need> = Vec::new();
        let mut need = |what: Need| if !out.contains(&what) { out.push(what) };
        let unit = |name: &str, owner: u8, need: &mut dyn FnMut(Need)| -> Option<&crate::UnitDef> {
            let def = self.unit(data, name, owner);
            if def.is_none() { need(Need::Unit(name.to_string())) }
            def
        };
        let place = |words: &str, need: &mut dyn FnMut(Need)| if let Err(bad) = ground.place(words) { need(Need::Place(bad)) };
        for (owner, force) in self.forces().enumerate() {
            let side = force_side(data, &force.side).is_some();
            if !side {
                need(Need::Side(force.side.clone()));
            }
            place(&force.start, &mut need);
            // (Without its side, no Commander to look for.)
            if force.commander && side { unit("commander", owner as u8, &mut need); }
            for placement in &force.units {
                place(&placement.at, &mut need);
                if let Some(facing) = &placement.facing { place(facing, &mut need); }
                if let Some(patrol) = &placement.patrol { place(patrol, &mut need); }
                let def = unit(&placement.unit, owner as u8, &mut need);
                if placement.formation == Some(Formation::Deposits) && def.is_some_and(|def| def.extracts_metal <= 0.0) {
                    need(Need::Extractor(placement.unit.clone()));
                }
            }
        }
        for wave in &self.waves {
            for from in wave.from.split('|') { place(from, &mut need); }
            if let Some(to) = &wave.to { place(to, &mut need); }
            let owner = if wave.player { 0 } else if let Some(ally) = wave.ally { self.ally_player(ally - 1) } else { wave.enemy.unwrap_or(1) as u8 };
            for which in &wave.units { unit(&which.unit, owner, &mut need); }
        }
        for goal in self.victory.iter().chain(&self.defeat) {
            match goal {
                GoalSpec::Hold { hold, .. } => place(hold, &mut need),
                GoalSpec::EnemyHolds { enemy_holds, .. } => place(enemy_holds, &mut need),
                GoalSpec::Reach { reach, unit: which, .. } => {
                    place(reach, &mut need);
                    if let Some(which) = which && !which.eq_ignore_ascii_case("any") { unit(which, 0, &mut need); }
                }
                GoalSpec::Destroy { destroy } if !["commander", "everything", "army"].iter().any(|word| destroy.eq_ignore_ascii_case(word)) => { unit(destroy, 1, &mut need); }
                GoalSpec::Lose { lose } if !["commander", "everything"].iter().any(|word| lose.eq_ignore_ascii_case(word)) => { unit(lose, 0, &mut need); }
                _ => {}
            }
        }
        out
    }

    /// The unit a name means for the force of player `owner`: "commander" its side's Commander.
    fn unit<'a>(&self, data: &'a crate::GameData, name: &str, owner: u8) -> Option<&'a crate::UnitDef> {
        if name.eq_ignore_ascii_case("commander") {
            let force = self.forces().nth(owner as usize)?;
            data.unit(&force_side(data, &force.side)?.commander)
        } else {
            data.unit(name)
        }
    }
}

/// Most forces a scenario has (the player's, its enemies' and its allies'): a battle's players
/// (`ta_sim::unit::MAX_PLAYERS`, which the game's tests hold it to).
pub const MAX_FORCES: usize = 64;

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = r#"
id = "small"
title = "Small"
tagline = "A test."
briefing = "Hold."
map = "Coast To Coast"
kind = "survive"
victory = [{ survive = 60 }]

[player]
side = "ARM"
start = "start 1"
commander = true

[[enemy]]
side = "CORE"
start = "start 2"
ai = "chosen"
"#;

    /// A file read as the game reads it: its keys, its words for difficulties and sides; a key
    /// the format has not is said with its line, as the mod check tells it.
    #[test]
    fn a_scenarios_file_is_read_and_its_faults_have_their_lines() {
        let s = Scenario::parse(SMALL).unwrap();
        assert_eq!((s.id.as_str(), s.enemies.len(), s.kind), ("small", 1, Kind::Survive));
        let typo = SMALL.replace("commander = true", "comander = true");
        let fault = Scenario::parse(&typo).unwrap_err();
        assert_eq!(fault.line, Some(typo.lines().position(|l| l.starts_with("comander")).unwrap() + 1), "{fault:?}");
        assert!(fault.message.contains("comander"), "{fault:?}");
        let hard = SMALL.replace("ai = \"chosen\"", "ai = \"brutal\"");
        let fault = Scenario::parse(&hard).unwrap_err();
        assert_eq!(fault.message, "unknown scenario difficulty brutal");
        assert_eq!(fault.line, Some(hard.lines().position(|l| l.contains("brutal")).unwrap() + 1));
        assert_eq!(Scenario::parse(&SMALL.replace("victory = [{ survive = 60 }]", "victory = []")).unwrap_err().message, "a scenario needs an id and something to win");
    }

    /// A mod's scenario is known by the mod's id and its own; the built-in ones and the player's
    /// own by theirs alone.
    #[test]
    fn a_mods_scenario_is_known_by_the_mods_id() {
        assert_eq!(mod_id("siege-pack", "last-stand"), "siege-pack/last-stand");
        assert_eq!(mod_of("siege-pack/last-stand"), Some("siege-pack"));
        assert_eq!(mod_of("last-stand"), None);
    }

    /// Position words: places, starts, percentages, pixels and moves from them; what does not
    /// read is said with the words.
    #[test]
    fn position_words_are_read_on_the_ground() {
        let ground = Ground { size: (4096.0, 2048.0), starts: vec![(500.0, 500.0), (3500.0, 1500.0)] };
        assert_eq!(ground.place("centre").unwrap(), (2048.0, 1024.0));
        assert_eq!(ground.place("start 2").unwrap(), (3500.0, 1500.0));
        assert_eq!(ground.place("50% 25%").unwrap(), (2048.0, 512.0));
        assert_eq!(ground.place("start 1 + 100 -50").unwrap(), (600.0, 450.0));
        assert_eq!(ground.place("start 3").unwrap_err().to_string(), "\"start 3\": the map has no start position 3");
        assert_eq!(ground.place("start 1 toward start 2").unwrap_err().to_string(), "\"start 1 toward start 2\": \"toward\" needs \"by <pixels>\"");
        assert_eq!(ground.place("nowhere").unwrap_err().to_string(), "\"nowhere\": \"nowhere\" needs a second number");
    }
}
