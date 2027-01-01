//! Shared assets loaded once per session, game setup descriptions and the map catalogue.

use std::sync::Arc;

use ta_data::map::Origin;
use ta_data::{GameData, MapInfo};
use ta_net::Start;
use ta_render::Renderer;
use ta_sim::UnitTypes;
use ta_ui::i18n::{n, t, td};
use ta_vfs::Vfs;

/// Everything that does not change between matches.
#[derive(Clone)]
pub struct Assets {
    pub vfs: Arc<Vfs>,
    pub data: Arc<GameData>,
    pub types: Arc<UnitTypes>,
    /// Authoritative metadata, independent of the local profile. Network setup,
    /// scenarios and existing battles must see identical start positions on every peer.
    pub maps: Vec<MapEntry>,
    /// Only new local battle choices honor the profile's deactivated map versions.
    pub selectable_maps: Vec<MapEntry>,
    pub campaigns: Vec<ta_data::mission::Campaign>,
    /// Game data fingerprint, every input (maps included): what old records and caches go by.
    /// Multiplayer peers match on [`Assets::network_hash`].
    pub data_hash: u64,
    pub compatibility: ta_data::Compatibility,
    /// The mods mounted, which saved games and replays made now name (`record_mods`).
    pub mods: crate::record_mods::InPlay,
}

impl Assets {
    /// What multiplayer peers must match on: the game data without its maps (the lobby checks
    /// the battle's map on its own), so a map pack one player has keeps nobody out, and what a
    /// battle goes by of the mods' computer players (`record_mods::InPlay::network_hash`).
    pub fn network_hash(&self) -> u64 {
        self.mods.network_hash(self.compatibility.network(), &self.vfs)
    }

    /// What a record of `setup` made now is checked against: the shared rules, its map and
    /// mission, the units its mission allows (named in the mission's OTA, itself in the hash), and
    /// the mods it seats computer players of that count only where seated (their digests:
    /// `record_mods::InPlay::seated_digest`; a battle seating none has the hash it always had).
    pub fn record_data_hash(&self, setup: &GameSetup) -> u64 {
        let mission = setup.mission.as_ref();
        let use_only = mission.and_then(|m| ta_data::mission::Mission::load(&self.vfs, &m.file)).map(|m| m.use_only);
        let battle = self.compatibility.for_battle(&setup.map, mission.map(|m| m.file.as_str()), use_only.as_deref());
        self.mods.seated_digest(battle, setup)
    }

    /// The hash a record of `version` was made with (41 to 44 left a mission's units out).
    pub fn expected_record_hash(&self, version: u32, setup: &GameSetup) -> u64 {
        match version {
            45.. => self.record_data_hash(setup),
            41..=44 => self.compatibility.for_match(&setup.map, setup.mission.as_ref().map(|m| m.file.as_str())),
            _ => self.data_hash,
        }
    }

    /// Whether a record can be opened (a saved game made with other data only when the player
    /// chose to: [`crate::replay::Record::opened_anyway`]); for a replay, whether it plays back
    /// approximately.
    pub fn validate_record(&self, record: &crate::replay::Record) -> anyhow::Result<bool> {
        let hash = self.expected_record_hash(record.version, &record.setup);
        if record.kind == crate::replay::RecordKind::Save {
            if record.opened_anyway { record.validate_anyway()? } else { record.validate(hash)? }
            Ok(false)
        } else {
            record.validate_playback(hash)
        }
    }

    /// [`Assets::begin`] and [`Assets::finish`] one after the other.
    #[cfg(test)]
    pub fn load(vfs: Arc<Vfs>, mods: crate::record_mods::InPlay, renderer: &mut Renderer, skin: Option<&ta_skins::Pack>, enemy_skin: Option<&ta_skins::Pack>, maps: &ta_config::maps::Maps) -> anyhow::Result<Assets> {
        let reading = Self::begin(vfs.clone(), &mods, renderer.gpu.device.limits().max_texture_array_layers)?;
        Self::finish(reading, vfs, mods, renderer, skin, enemy_skin, maps)
    }

    /// Begins reading what of the assets needs no graphics (the game's data, its unit types, the
    /// maps, the campaigns, the compatibility digests and the models' paint, for a card whose
    /// texture arrays hold `max_texture_layers` layers) on a thread of its own, so that it is read
    /// while the graphics start: [`Assets::finish`] takes it. (Begun before the card is open, it
    /// is read for [`ta_render::gpu::MOST_TEXTURE_LAYERS`]: `finish` makes the paint again for a
    /// card holding fewer.)
    pub fn begin(vfs: Arc<Vfs>, mods: &crate::record_mods::InPlay, max_texture_layers: u32) -> anyhow::Result<Reading> {
        // (The mods that count only where a battle seats their computer players: not the game's
        // data, accounted for seat by seat.)
        let seated_only = mods.seated_only();
        let read = move || {
            let started = std::time::Instant::now();
            let data = Arc::new(GameData::load(&vfs));
            // (The models' paint, the most of the work, beside the rest.)
            let (paint, (types, maps, campaigns, compatibility)) = rayon::join(
                || crate::scene::model_paint(&vfs, &data.palette, max_texture_layers),
                || {
                    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
                    let maps = MapEntry::catalogue(&vfs);
                    let campaigns = ta_data::mission::campaigns(&vfs);
                    let compatibility = ta_data::Compatibility::load_leaving_out(&vfs, &seated_only);
                    (types, maps, campaigns, compatibility)
                },
            );
            Read { data, types, maps, campaigns, compatibility, paint, took: started.elapsed() }
        };
        // (On a pool of its own: the graphics have work for rayon's while it reads. Its threads
        // below the others' priority: the window and the graphics card open meanwhile, in the
        // graphics driver, and the renderer's pipelines are built, and the cores are theirs
        // first; the reading takes the rest.)
        let thread = std::thread::Builder::new().name("assets reader".into()).stack_size(16 << 20).spawn(move || {
            match rayon::ThreadPoolBuilder::new().thread_name(|i| format!("assets reader {i}")).stack_size(16 << 20).start_handler(|_| below_normal_priority()).build() {
                Ok(pool) => pool.install(read),
                Err(_) => read(),
            }
        })?;
        Ok(Reading(thread))
    }

    /// The assets, with [`Assets::begin`]'s reading: the models' textures and models made for
    /// `renderer`, the maps on offer by the profile's `maps`.
    pub fn finish(reading: Reading, vfs: Arc<Vfs>, mods: crate::record_mods::InPlay, renderer: &mut Renderer, skin: Option<&ta_skins::Pack>, enemy_skin: Option<&ta_skins::Pack>, maps: &ta_config::maps::Maps) -> anyhow::Result<Assets> {
        let t0 = std::time::Instant::now();
        let Read { data, types, maps: catalogue, campaigns, compatibility, paint, took } = reading.0.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        let waited = t0.elapsed();
        // (Read before the card was open, for the most layers the game asks a card for: made
        // again for one whose arrays hold fewer, which no desktop card's do.)
        let layers = renderer.gpu.device.limits().max_texture_array_layers;
        let paint = if paint.suits(layers) {
            paint
        } else {
            log::info!("model textures: made again for texture arrays of {layers} layers");
            crate::scene::model_paint(&vfs, &data.palette, layers)
        };
        renderer.init_models_with_paint(paint, skin, enemy_skin);
        let selectable_maps = MapEntry::enabled_of(&vfs, &catalogue, maps);
        let data_hash = compatibility.global();
        log::info!(
            "assets loaded in {:.0} ms, their data read in {:.0} ms meanwhile ({:.0} ms of it waited for): {} unit types, {} skirmish maps, {} campaigns",
            t0.elapsed().as_secs_f64() * 1000.0,
            took.as_secs_f64() * 1000.0,
            waited.as_secs_f64() * 1000.0,
            types.types.len(),
            catalogue.len(),
            campaigns.len()
        );
        Ok(Assets { vfs, data, types, maps: catalogue, selectable_maps, campaigns, data_hash, compatibility, mods })
    }
}

/// What of the assets needs no graphics, being read ([`Assets::begin`]).
pub struct Reading(std::thread::JoinHandle<Read>);

/// Puts the calling thread below the normal priority (Windows; elsewhere it stays as it is).
fn below_normal_priority() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
        // SAFETY: the calling thread's pseudo handle, good for the call.
        if let Err(e) = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) } {
            log::debug!("assets reader: priority not lowered: {e}");
        }
    }
}

struct Read {
    data: Arc<GameData>,
    types: Arc<UnitTypes>,
    maps: Vec<MapEntry>,
    campaigns: Vec<ta_data::mission::Campaign>,
    compatibility: ta_data::Compatibility,
    paint: ta_render::model::TexturePaint,
    took: std::time::Duration,
}

/// A side a player can pick: the key a setup keeps, and what the player reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideChoice {
    pub key: String,
    pub label: String,
}

/// The sides of the game data (a mod's third race, Total Battletech's Inner Sphere and
/// Clans...), in its order. A name several sides share (The Secret Forces' armies all go by
/// ARM) is the first's key; the others get keys of their own (`ARM#2`), labelled with their
/// Commander.
pub fn side_choices(data: &ta_data::GameData) -> Vec<SideChoice> {
    let mut out: Vec<SideChoice> = Vec::new();
    // A side whose Commander is no unit of the data (a mod's army whose units are in another mod,
    // off) is not offered: a player on it would start with nothing and lose at once. (Unless no
    // side has its Commander: then the data is not TA's kind, and they are all offered.)
    let playable = |s: &ta_data::SideDef| !s.name.is_empty() && !s.commander.is_empty() && data.unit(&s.commander).is_some();
    let any_playable = data.sides.iter().any(playable);
    for (i, s) in data.sides.iter().enumerate() {
        if s.name.is_empty() || s.commander.is_empty() || any_playable && !playable(s) {
            continue;
        }
        // (The name alone only for the data's first side of that name, offered or not: that is
        // the side `resolve_side` finds by the name.)
        if data.sides.iter().position(|o| o.name == s.name) != Some(i) {
            let commander = data.unit(&s.commander).map_or(s.commander.clone(), |u| td(&u.display_name).to_string());
            out.push(SideChoice { key: format!("{}#{i}", s.name), label: format!("{} ({commander})", td(&s.name)) });
        } else {
            out.push(SideChoice { key: s.name.clone(), label: td(&s.name).to_string() });
        }
    }
    if out.is_empty() {
        out = ["ARM", "CORE"].iter().map(|s| SideChoice { key: s.to_string(), label: s.to_string() }).collect();
    }
    out
}

/// A side's name (what players see) and its entry in the data, from its key.
pub fn resolve_side<'a>(data: &'a ta_data::GameData, key: &'a str) -> (&'a str, Option<&'a ta_data::SideDef>) {
    match key.split_once('#') {
        Some((name, index)) => (name, index.parse::<usize>().ok().and_then(|i| data.sides.get(i)).filter(|s| s.name == name)),
        None => (key, data.sides.iter().find(|s| s.name == key)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Controller {
    Human,
    /// A computer player: its difficulty, its persona (how it plays; `Persona::Random` is drawn
    /// from the game's seed as the battle starts, the same on every machine) and its bonus (its
    /// income and build power so much more; a skirmish's alone, see [`GameSetup::bonus_of`]).
    Ai(ta_ai::Difficulty, ta_ai::Persona, ta_sim::AiBonus),
    /// A computer player a mod brings (record version 50; skirmishes and multiplayer battles).
    ModAi(ModComputer),
}

/// A computer player of a mod's (its `mod.toml`'s `[[computer_player]]`), as a battle's setup
/// names it. Its module is the mod's own file: the mods a battle is played with are recorded with
/// it, with their content digests (a record opened with other mods asks first), and the players of
/// a multiplayer battle play with the same mods (their data hashes are the same), so every computer
/// of a battle runs the same module.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ModComputer {
    /// The mod's id.
    pub mod_id: String,
    /// The computer player's id among the mod's.
    pub id: String,
    /// Its name as the mod gave it (in English, cut to [`ModComputer::TEXT_MAX`] bytes; shown
    /// through `td`): what a record shows of it read without the mod.
    pub name: String,
    /// The choices made for its options, by the option's id (each option of its own, in its
    /// order, when the battle starts; at most `ComputerPlayer::OPTIONS_MAX`).
    #[serde(deserialize_with = "ta_sim::serde_limits::vector::<_, _, 8>")]
    pub options: Vec<(String, String)>,
    /// Its bonus, as a computer player of TA Reborn's has it.
    pub bonus: ta_sim::AiBonus,
}

impl ModComputer {
    /// The longest mod id, computer player id, name, option id and choice id a setup carries, in
    /// bytes (a mod's id is up to 64 letters of any script, four bytes at most each; the others
    /// are a manifest's, a name cut to fit: [`ModComputer::cut`]). As `ta_net::MOD_AI_TEXT_MAX`.
    pub const TEXT_MAX: usize = 256;

    /// `text` cut to [`ModComputer::TEXT_MAX`] bytes, at a letter's edge (a name: ids are within it).
    pub fn cut(text: &str) -> String {
        let mut end = text.len().min(Self::TEXT_MAX);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text[..end].to_string()
    }

    /// Whether its parts are within what a setup may carry.
    pub fn sound(&self) -> bool {
        let short = |text: &str| text.len() <= Self::TEXT_MAX;
        !self.mod_id.is_empty() && !self.id.is_empty() && short(&self.mod_id) && short(&self.id) && short(&self.name)
            && self.options.len() <= ta_vfs::mods::ComputerPlayer::OPTIONS_MAX && self.options.iter().all(|(option, choice)| short(option) && short(choice))
    }

    /// The mod's computer player it names, among the mods in play, when it is there and the
    /// game may offer it.
    pub fn find<'a>(&self, mods: &'a [ta_vfs::mods::ModInfo]) -> Option<(&'a ta_vfs::mods::ModInfo, &'a ta_vfs::mods::ComputerPlayer)> {
        let info = mods.iter().find(|m| m.manifest.id == self.mod_id)?;
        let player = info.manifest.computer_players.iter().find(|p| p.id == self.id && p.complete())?;
        Some((info, player))
    }
}

impl Controller {
    /// A computer player of a difficulty, balanced, without a bonus (missions, Conquest,
    /// scenarios).
    pub fn ai(difficulty: ta_ai::Difficulty) -> Controller {
        Controller::Ai(difficulty, ta_ai::Persona::Balanced, ta_sim::AiBonus::Off)
    }

    /// Its bonus as set up (off for a person).
    pub fn bonus(&self) -> ta_sim::AiBonus {
        match self {
            Controller::Ai(_, _, bonus) => *bonus,
            Controller::ModAi(m) => m.bonus,
            Controller::Human => ta_sim::AiBonus::Off,
        }
    }

    /// A computer player, TA Reborn's or a mod's.
    pub fn is_computer(&self) -> bool {
        !matches!(self, Controller::Human)
    }
}

/// A difficulty's name as the interface gives it (through `t`).
pub fn difficulty_name(difficulty: ta_ai::Difficulty) -> &'static str {
    match difficulty {
        ta_ai::Difficulty::Easy => n("Easy"),
        ta_ai::Difficulty::Normal => n("Normal"),
        ta_ai::Difficulty::Hard => n("Hard"),
    }
}

/// What the difficulties mean, for the tooltip of the control choosing one (through `t`).
pub const DIFFICULTY_HINT: &str = n("How well this computer player plays. Easy: slow to build up, gentle attacks, for learning. Normal: a fair fight. Hard: builds up fast, attacks in force and climbs the tech tree.");

/// A persona's name as the interface gives it (through `t`).
pub fn persona_name(persona: ta_ai::Persona) -> &'static str {
    match persona {
        ta_ai::Persona::Balanced => n("Balanced"),
        ta_ai::Persona::Rush => n("Rush"),
        ta_ai::Persona::Turtle => n("Turtle"),
        ta_ai::Persona::Tech => n("Tech"),
        ta_ai::Persona::Air => n("Air"),
        ta_ai::Persona::Naval => n("Naval"),
        ta_ai::Persona::Random => n("Random"),
    }
}

/// How a persona plays, for its tooltip (through `t`).
pub fn persona_hint(persona: ta_ai::Persona) -> &'static str {
    match persona {
        ta_ai::Persona::Balanced => n("A bit of everything: its economy, an army and defences, up the tech tree in turn."),
        ta_ai::Persona::Rush => n("Attacks early and often with its first units: more factories, few defences, the tech tree late."),
        ta_ai::Persona::Turtle => n("Digs in: towers, heavy defences, anti-nuclear cover and long-range guns. Attacks late, in force."),
        ta_ai::Persona::Tech => n("Races up the tech tree: advanced units, nuclear missiles and experimentals as soon as it can."),
        ta_ai::Persona::Air => n("Takes to the air: an aircraft plant early, then bombers and gunships."),
        ta_ai::Persona::Naval => n("Takes to the sea where the sea reaches its enemies: shipyards early, a large fleet. On dry land it plays Balanced."),
        ta_ai::Persona::Random => n("One of the others, drawn as the battle starts."),
    }
}

/// What a persona is, for the tooltip of the control choosing one (through `t`).
pub const PERSONA_HINT: &str = n("How this computer player plays: what it builds, and when it attacks.");

/// A bonus as the interface gives it (through `t`): OFF (as its control says it), or how much
/// more.
pub fn bonus_name(bonus: ta_sim::AiBonus) -> &'static str {
    match bonus {
        ta_sim::AiBonus::Off => n("OFF"),
        ta_sim::AiBonus::Plus25 => n("+25%"),
        ta_sim::AiBonus::Plus50 => n("+50%"),
        ta_sim::AiBonus::Plus100 => n("+100%"),
    }
}

/// TA Reborn's own computer player's name, as the seats offer it beside the mods' ("TA42 AI"...)
/// and the battle names its players ("Reborn AI (Hard)"; through `t`).
pub const REBORN_AI: &str = n("Reborn AI");

/// What the seats say of TA Reborn's own computer player under the pointer (through `t`).
pub const REBORN_AI_HINT: &str = n("TA Reborn's own computer player, built into the game: choose how hard it plays and how. Computer players from mods are listed after it.");

/// A computer player's level as the interface shows it, its bonus after its difficulty where it
/// has one: "Hard", "Hard +50%".
pub fn level_words(difficulty: ta_ai::Difficulty, bonus: ta_sim::AiBonus) -> String {
    let level = ta_ui::i18n::t(difficulty_name(difficulty));
    if bonus.any() { ta_ui::i18n::tf("{level} {bonus}", &[("level", &level), ("bonus", &ta_ui::i18n::t(bonus_name(bonus)))]) } else { level.to_string() }
}

/// What a bonus does, for the tooltip of the control choosing one (through `t`).
pub const BONUS_HINT: &str = n("Extra income and build power for this computer player, for a harder fight: it makes this much more metal and energy, from its buildings and from what it reclaims, and its builders and factories build this much faster, at the same prices. Its storage and its units' health, speed and weapons are unchanged. A bonus is shown with the battle's results and statistics and in its saved games and replays.");

/// [`Controller`] as saved games and replays before record version 47 laid it out: a computer
/// player without a persona (it played as Balanced does).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ControllerV46 {
    Human,
    Ai(ta_ai::Difficulty),
}

impl From<ControllerV46> for Controller {
    fn from(old: ControllerV46) -> Controller {
        match old {
            ControllerV46::Human => Controller::Human,
            ControllerV46::Ai(d) => Controller::ai(d),
        }
    }
}

impl From<&Controller> for ControllerV46 {
    fn from(c: &Controller) -> ControllerV46 {
        match c {
            Controller::Human => ControllerV46::Human,
            Controller::Ai(d, _, _) => ControllerV46::Ai(*d),
            // (A record of version 46 or before has none: it is only ever written back as it was.)
            Controller::ModAi(_) => ControllerV46::Ai(ta_ai::Difficulty::Normal),
        }
    }
}

/// [`Controller`] as record version 47 laid it out: a computer player with its persona but
/// without a bonus (it had none).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ControllerV47 {
    Human,
    Ai(ta_ai::Difficulty, ta_ai::Persona),
}

impl From<ControllerV47> for Controller {
    fn from(old: ControllerV47) -> Controller {
        match old {
            ControllerV47::Human => Controller::Human,
            ControllerV47::Ai(d, persona) => Controller::Ai(d, persona, ta_sim::AiBonus::Off),
        }
    }
}

impl From<&Controller> for ControllerV47 {
    fn from(c: &Controller) -> ControllerV47 {
        match c {
            Controller::Human => ControllerV47::Human,
            Controller::Ai(d, persona, _) => ControllerV47::Ai(*d, *persona),
            // (A record of version 47 has none: it is only ever written back as it was.)
            Controller::ModAi(_) => ControllerV47::Ai(ta_ai::Difficulty::Normal, ta_ai::Persona::Balanced),
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SlotSetup {
    pub side: String,
    pub color: u8,
    pub controller: Controller,
    /// Index into the map's start positions.
    pub start: usize,
    /// Alliance (players on one team share vision and win together).
    pub team: u8,
    /// The person's name in multiplayer ("" for the local player and computers).
    pub name: String,
}

/// [`SlotSetup`] as records before version 47 laid it out (its controller without a persona).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SlotSetupV46 {
    pub side: String,
    pub color: u8,
    pub controller: ControllerV46,
    pub start: usize,
    pub team: u8,
    pub name: String,
}

impl From<SlotSetupV46> for SlotSetup {
    fn from(old: SlotSetupV46) -> SlotSetup {
        SlotSetup { side: old.side, color: old.color, controller: old.controller.into(), start: old.start, team: old.team, name: old.name }
    }
}

impl From<&SlotSetup> for SlotSetupV46 {
    fn from(s: &SlotSetup) -> SlotSetupV46 {
        SlotSetupV46 { side: s.side.clone(), color: s.color, controller: (&s.controller).into(), start: s.start, team: s.team, name: s.name.clone() }
    }
}

/// [`SlotSetup`] as record version 47 laid it out (its controller without a bonus).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SlotSetupV47 {
    pub side: String,
    pub color: u8,
    pub controller: ControllerV47,
    pub start: usize,
    pub team: u8,
    pub name: String,
}

impl From<SlotSetupV47> for SlotSetup {
    fn from(old: SlotSetupV47) -> SlotSetup {
        SlotSetup { side: old.side, color: old.color, controller: old.controller.into(), start: old.start, team: old.team, name: old.name }
    }
}

impl From<&SlotSetup> for SlotSetupV47 {
    fn from(s: &SlotSetup) -> SlotSetupV47 {
        SlotSetupV47 { side: s.side.clone(), color: s.color, controller: (&s.controller).into(), start: s.start, team: s.team, name: s.name.clone() }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GameSetup {
    pub map: String,
    #[serde(deserialize_with = "ta_sim::serde_limits::vector::<_, _, 64>")]
    pub players: Vec<SlotSetup>,
    /// The player this client controls; `None` spectates (attract mode).
    pub local_player: Option<u8>,
    pub seed: u64,
    /// A campaign mission instead of a skirmish.
    pub mission: Option<MissionStart>,
    /// Skirmish options (missions bring their own).
    pub rules: ta_sim::GameRules,
    /// A Conquest battle: what the player brings along (see `conquest.rs`).
    pub conquest: Option<ConquestStart>,
    /// A scenario (see `scenario.rs`).
    pub scenario: Option<ScenarioStart>,
}

/// A scenario: which, on what difficulty, and its whole file (so saved games and replays of
/// it play out the same whatever becomes of the file).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ScenarioStart {
    pub id: String,
    pub difficulty: ta_ai::Difficulty,
    pub source: String,
}

/// What a Conquest battle starts with beyond a skirmish's, applied as the game is made (so
/// saved games and replays of it play out the same).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ConquestStart {
    /// The conquest (its seed) and the battle's number in it, for the result.
    pub seed: u64,
    pub battle: u32,
    /// The system fought over.
    pub system: usize,
    /// Extra starting metal and energy for the player (the systems held).
    pub metal: u64,
    pub energy: u64,
    pub commander_xp: ta_sim::Fx,
    /// Veterans deployed beside the Commander: unit type and experience.
    #[serde(deserialize_with = "ta_sim::serde_limits::command_list")]
    pub veterans: Vec<(String, ta_sim::Fx)>,
    /// Fresh units beside them, from the systems' tank plants and airfields.
    #[serde(default, deserialize_with = "ta_sim::serde_limits::command_list")]
    pub reinforcements: Vec<String>,
    /// Fought at a system of ours to beat off a counter-attack (else an attack).
    #[serde(default)]
    pub defence: bool,
    /// The Commander's perks, by name, applied as the battle is made (unknown names are
    /// passed over).
    #[serde(default, deserialize_with = "ta_sim::serde_limits::command_list")]
    pub perks: Vec<String>,
    /// The second the aircraft among the veterans and reinforcements fly in: none take off with the
    /// Commander (a gunship sent straight at the enemy's had won battles before anything could
    /// answer it). 0, with the rest: records before version 49.
    #[serde(default)]
    pub aircraft_at: u32,
}

/// [`ConquestStart`] as record versions 42 to 48 laid it out: its aircraft came with the rest.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ConquestStartV48 {
    pub seed: u64,
    pub battle: u32,
    pub system: usize,
    pub metal: u64,
    pub energy: u64,
    pub commander_xp: ta_sim::Fx,
    #[serde(deserialize_with = "ta_sim::serde_limits::command_list")]
    pub veterans: Vec<(String, ta_sim::Fx)>,
    #[serde(default, deserialize_with = "ta_sim::serde_limits::command_list")]
    pub reinforcements: Vec<String>,
    #[serde(default)]
    pub defence: bool,
    #[serde(default, deserialize_with = "ta_sim::serde_limits::command_list")]
    pub perks: Vec<String>,
}

impl From<ConquestStartV48> for ConquestStart {
    fn from(old: ConquestStartV48) -> ConquestStart {
        let ConquestStartV48 { seed, battle, system, metal, energy, commander_xp, veterans, reinforcements, defence, perks } = old;
        ConquestStart { seed, battle, system, metal, energy, commander_xp, veterans, reinforcements, defence, perks, aircraft_at: 0 }
    }
}

impl From<&ConquestStart> for ConquestStartV48 {
    fn from(c: &ConquestStart) -> ConquestStartV48 {
        ConquestStartV48 {
            seed: c.seed,
            battle: c.battle,
            system: c.system,
            metal: c.metal,
            energy: c.energy,
            commander_xp: c.commander_xp,
            veterans: c.veterans.clone(),
            reinforcements: c.reinforcements.clone(),
            defence: c.defence,
            perks: c.perks.clone(),
        }
    }
}

/// [`GameSetup`] as saved games and replays before record version 42 laid it out, its
/// Conquest battle without reinforcements, defence or perks (and its rules without mutators,
/// its computer players without personas): read from those and brought up to date, and written
/// so again when such a record is (it never had either).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct LegacySetup {
    pub map: String,
    #[serde(deserialize_with = "ta_sim::serde_limits::vector::<_, _, 64>")]
    pub players: Vec<SlotSetupV46>,
    pub local_player: Option<u8>,
    pub seed: u64,
    pub mission: Option<MissionStart>,
    pub rules: LegacyRules,
    pub conquest: Option<LegacyConquestStart>,
    pub scenario: Option<ScenarioStart>,
}

/// [`GameSetup`] as record version 42 laid it out: the rules without mutators (the computer
/// players without personas).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SetupV42 {
    pub map: String,
    #[serde(deserialize_with = "ta_sim::serde_limits::vector::<_, _, 64>")]
    pub players: Vec<SlotSetupV46>,
    pub local_player: Option<u8>,
    pub seed: u64,
    pub mission: Option<MissionStart>,
    pub rules: LegacyRules,
    pub conquest: Option<ConquestStartV48>,
    pub scenario: Option<ScenarioStart>,
}

/// [`ta_sim::GameRules`] as records before version 43 laid them out: without the mutators
/// (which they never had).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct LegacyRules {
    pub start_metal: u64,
    pub start_energy: u64,
    pub fog_of_war: bool,
    pub mapped: bool,
    pub commander_ends_game: bool,
    pub unit_limit: u32,
    pub random_starts: bool,
    pub give_way: bool,
    #[serde(default)]
    pub true_sight: bool,
}

impl From<LegacyRules> for ta_sim::GameRules {
    fn from(old: LegacyRules) -> ta_sim::GameRules {
        ta_sim::GameRules {
            start_metal: old.start_metal,
            start_energy: old.start_energy,
            fog_of_war: old.fog_of_war,
            mapped: old.mapped,
            commander_ends_game: old.commander_ends_game,
            unit_limit: old.unit_limit,
            random_starts: old.random_starts,
            give_way: old.give_way,
            true_sight: old.true_sight,
            mutators: ta_sim::Mutators::default(),
        }
    }
}

impl From<&ta_sim::GameRules> for LegacyRules {
    fn from(rules: &ta_sim::GameRules) -> LegacyRules {
        LegacyRules {
            start_metal: rules.start_metal,
            start_energy: rules.start_energy,
            fog_of_war: rules.fog_of_war,
            mapped: rules.mapped,
            commander_ends_game: rules.commander_ends_game,
            unit_limit: rules.unit_limit,
            random_starts: rules.random_starts,
            give_way: rules.give_way,
            true_sight: rules.true_sight,
        }
    }
}

impl From<SetupV42> for GameSetup {
    fn from(old: SetupV42) -> GameSetup {
        GameSetup { map: old.map, players: old.players.into_iter().map(SlotSetup::from).collect(), local_player: old.local_player, seed: old.seed, mission: old.mission, rules: old.rules.into(), conquest: old.conquest.map(ConquestStart::from), scenario: old.scenario }
    }
}

impl From<&GameSetup> for SetupV42 {
    fn from(setup: &GameSetup) -> SetupV42 {
        SetupV42 {
            map: setup.map.clone(),
            players: setup.players.iter().map(SlotSetupV46::from).collect(),
            local_player: setup.local_player,
            seed: setup.seed,
            mission: setup.mission.clone(),
            rules: LegacyRules::from(&setup.rules),
            conquest: setup.conquest.as_ref().map(ConquestStartV48::from),
            scenario: setup.scenario.clone(),
        }
    }
}

/// [`ConquestStart`] before record version 42.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct LegacyConquestStart {
    pub seed: u64,
    pub battle: u32,
    pub system: usize,
    pub metal: u64,
    pub energy: u64,
    pub commander_xp: ta_sim::Fx,
    #[serde(deserialize_with = "ta_sim::serde_limits::command_list")]
    pub veterans: Vec<(String, ta_sim::Fx)>,
}

impl From<LegacySetup> for GameSetup {
    fn from(old: LegacySetup) -> GameSetup {
        let conquest = old.conquest.map(|c| ConquestStart {
            seed: c.seed,
            battle: c.battle,
            system: c.system,
            metal: c.metal,
            energy: c.energy,
            commander_xp: c.commander_xp,
            veterans: c.veterans,
            reinforcements: Vec::new(),
            defence: false,
            perks: Vec::new(),
            aircraft_at: 0,
        });
        GameSetup { map: old.map, players: old.players.into_iter().map(SlotSetup::from).collect(), local_player: old.local_player, seed: old.seed, mission: old.mission, rules: old.rules.into(), conquest, scenario: old.scenario }
    }
}

/// [`GameSetup`] as record versions 43 to 46 laid it out: its computer players without personas.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SetupV46 {
    pub map: String,
    #[serde(deserialize_with = "ta_sim::serde_limits::vector::<_, _, 64>")]
    pub players: Vec<SlotSetupV46>,
    pub local_player: Option<u8>,
    pub seed: u64,
    pub mission: Option<MissionStart>,
    pub rules: ta_sim::GameRules,
    pub conquest: Option<ConquestStartV48>,
    pub scenario: Option<ScenarioStart>,
}

impl From<SetupV46> for GameSetup {
    fn from(old: SetupV46) -> GameSetup {
        GameSetup { map: old.map, players: old.players.into_iter().map(SlotSetup::from).collect(), local_player: old.local_player, seed: old.seed, mission: old.mission, rules: old.rules, conquest: old.conquest.map(ConquestStart::from), scenario: old.scenario }
    }
}

impl From<&GameSetup> for SetupV46 {
    fn from(setup: &GameSetup) -> SetupV46 {
        SetupV46 {
            map: setup.map.clone(),
            players: setup.players.iter().map(SlotSetupV46::from).collect(),
            local_player: setup.local_player,
            seed: setup.seed,
            mission: setup.mission.clone(),
            rules: setup.rules.clone(),
            conquest: setup.conquest.as_ref().map(ConquestStartV48::from),
            scenario: setup.scenario.clone(),
        }
    }
}

/// [`GameSetup`] as record version 47 laid it out: its computer players without bonuses.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SetupV47 {
    pub map: String,
    #[serde(deserialize_with = "ta_sim::serde_limits::vector::<_, _, 64>")]
    pub players: Vec<SlotSetupV47>,
    pub local_player: Option<u8>,
    pub seed: u64,
    pub mission: Option<MissionStart>,
    pub rules: ta_sim::GameRules,
    pub conquest: Option<ConquestStartV48>,
    pub scenario: Option<ScenarioStart>,
}

impl From<SetupV47> for GameSetup {
    fn from(old: SetupV47) -> GameSetup {
        GameSetup { map: old.map, players: old.players.into_iter().map(SlotSetup::from).collect(), local_player: old.local_player, seed: old.seed, mission: old.mission, rules: old.rules, conquest: old.conquest.map(ConquestStart::from), scenario: old.scenario }
    }
}

impl From<&GameSetup> for SetupV47 {
    fn from(setup: &GameSetup) -> SetupV47 {
        SetupV47 {
            map: setup.map.clone(),
            players: setup.players.iter().map(SlotSetupV47::from).collect(),
            local_player: setup.local_player,
            seed: setup.seed,
            mission: setup.mission.clone(),
            rules: setup.rules.clone(),
            conquest: setup.conquest.as_ref().map(ConquestStartV48::from),
            scenario: setup.scenario.clone(),
        }
    }
}

/// [`GameSetup`] as record version 48 laid it out: its Conquest battle's aircraft with the rest.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SetupV48 {
    pub map: String,
    #[serde(deserialize_with = "ta_sim::serde_limits::vector::<_, _, 64>")]
    pub players: Vec<SlotSetup>,
    pub local_player: Option<u8>,
    pub seed: u64,
    pub mission: Option<MissionStart>,
    pub rules: ta_sim::GameRules,
    pub conquest: Option<ConquestStartV48>,
    pub scenario: Option<ScenarioStart>,
}

impl From<SetupV48> for GameSetup {
    fn from(old: SetupV48) -> GameSetup {
        GameSetup { map: old.map, players: old.players, local_player: old.local_player, seed: old.seed, mission: old.mission, rules: old.rules, conquest: old.conquest.map(ConquestStart::from), scenario: old.scenario }
    }
}

impl From<&GameSetup> for SetupV48 {
    fn from(setup: &GameSetup) -> SetupV48 {
        SetupV48 {
            map: setup.map.clone(),
            players: setup.players.clone(),
            local_player: setup.local_player,
            seed: setup.seed,
            mission: setup.mission.clone(),
            rules: setup.rules.clone(),
            conquest: setup.conquest.as_ref().map(ConquestStartV48::from),
            scenario: setup.scenario.clone(),
        }
    }
}

impl From<&GameSetup> for LegacySetup {
    fn from(setup: &GameSetup) -> LegacySetup {
        let conquest = setup.conquest.as_ref().map(|c| LegacyConquestStart {
            seed: c.seed,
            battle: c.battle,
            system: c.system,
            metal: c.metal,
            energy: c.energy,
            commander_xp: c.commander_xp,
            veterans: c.veterans.clone(),
        });
        LegacySetup {
            map: setup.map.clone(),
            players: setup.players.iter().map(SlotSetupV46::from).collect(),
            local_player: setup.local_player,
            seed: setup.seed,
            mission: setup.mission.clone(),
            rules: LegacyRules::from(&setup.rules),
            conquest,
            scenario: setup.scenario.clone(),
        }
    }
}

/// Which campaign mission to play.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MissionStart {
    /// Campaign file stem (progress key).
    pub campaign: String,
    pub index: usize,
    /// Mission OTA file.
    pub file: String,
    /// "Easy", "Medium" or "Hard".
    pub difficulty: String,
}

impl GameSetup {
    /// Validate setup fields before they can index simulation state. Replays and remote
    /// hosts supply these fields too, bypassing the local setup controls.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!((1..=ta_sim::unit::MAX_PLAYERS).contains(&self.players.len()), "invalid player count");
        anyhow::ensure!(self.local_player.is_none_or(|p| (p as usize) < self.players.len()), "invalid local player");
        anyhow::ensure!(self.players.iter().all(|p| !matches!(&p.controller, Controller::ModAi(m) if !m.sound())), "invalid computer player of a mod's");
        Ok(())
    }

    /// A skirmish (or a multiplayer battle): not a campaign mission, a scenario or a Conquest
    /// battle, which bring their own computer players.
    pub fn is_skirmish(&self) -> bool {
        self.mission.is_none() && self.scenario.is_none() && self.conquest.is_none()
    }

    /// The mods whose computer players the battle seats (`Controller::ModAi`), each once, in the
    /// order of their ids: those a mod that counts only where it is seated counts in
    /// (`record_mods::InPlay`).
    pub fn seated_mods(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self.players.iter().filter_map(|p| match &p.controller {
            Controller::ModAi(m) => Some(m.mod_id.as_str()),
            _ => None,
        }).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The bonus `player` plays with: its computer player's, in a skirmish; off for a person,
    /// and in any other kind of battle (whatever a record says).
    pub fn bonus_of(&self, player: usize) -> ta_sim::AiBonus {
        match self.players.get(player) {
            Some(p) if self.is_skirmish() => p.controller.bonus(),
            _ => ta_sim::AiBonus::Off,
        }
    }

    /// `player` as the interface names them: "You" (the player `me`), their multiplayer name, a
    /// computer player's kind and level ("Reborn AI (Hard +50%, Rush)", a mod's by its own name:
    /// "TA42 AI +50%"), or "Player 3".
    pub fn player_name(&self, player: usize, me: Option<usize>) -> String {
        use ta_ui::i18n::tf;
        match self.players.get(player) {
            _ if me == Some(player) => t("You").to_string(),
            Some(s) if !s.name.is_empty() => s.name.clone(),
            Some(SlotSetup { controller: Controller::Ai(d, persona, _), .. }) => {
                let level = level_words(*d, self.bonus_of(player));
                if *persona == ta_ai::Persona::Balanced {
                    tf("Reborn AI ({level})", &[("level", &level)])
                } else {
                    tf("Reborn AI ({level}, {persona})", &[("level", &level), ("persona", &t(persona_name(*persona)))])
                }
            }
            Some(SlotSetup { controller: Controller::ModAi(m), .. }) => crate::mod_ai::level_words(m, self.bonus_of(player)),
            _ => tf("Player {n}", &[("n", &(player + 1))]),
        }
    }

    /// The computer players playing with a bonus, as the interface lists them: each one's
    /// difficulty (a mod's computer player: its name) and bonus in seat order, those alike counted
    /// once ("Hard +50% ×2, Normal +25%"); None when none has one.
    pub fn bonus_words(&self) -> Option<String> {
        let mut alike: Vec<(String, usize)> = Vec::new();
        for (i, p) in self.players.iter().enumerate() {
            let bonus = self.bonus_of(i);
            if !bonus.any() {
                continue;
            }
            let level = match &p.controller {
                Controller::Ai(difficulty, _, _) => level_words(*difficulty, bonus),
                Controller::ModAi(m) => crate::mod_ai::level_words(m, bonus),
                Controller::Human => continue,
            };
            match alike.iter_mut().find(|(words, _)| *words == level) {
                Some((_, count)) => *count += 1,
                None => alike.push((level, 1)),
            }
        }
        let words: Vec<String> = alike
            .into_iter()
            .map(|(level, count)| if count > 1 { ta_ui::i18n::tf("{level} ×{n}", &[("level", &level), ("n", &count)]) } else { level })
            .collect();
        (!words.is_empty()).then(|| words.join(", "))
    }

    /// A campaign mission: the human (TA player 1) on the campaign's side against the
    /// computer players the mission places.
    pub fn mission(assets: &Assets, campaign: &ta_data::mission::Campaign, index: usize, difficulty: &str) -> Option<GameSetup> {
        let entry = campaign.missions.get(index)?;
        let mission = ta_data::mission::Mission::load(&assets.vfs, &entry.file)?;
        let schema = mission.schema(difficulty)?;
        let computers = (schema.units.iter().map(|u| u.player).max().unwrap_or(2).max(2) as usize).min(ta_sim::unit::MAX_PLAYERS);
        let own = if campaign.side.eq_ignore_ascii_case("CORE") { "CORE" } else { "ARM" };
        let other = if own == "ARM" { "CORE" } else { "ARM" };
        let ai = match difficulty.to_ascii_lowercase().as_str() {
            "easy" => ta_ai::Difficulty::Easy,
            "hard" => ta_ai::Difficulty::Hard,
            _ => ta_ai::Difficulty::Normal,
        };
        let players = (0..computers)
            .map(|i| {
                let side = if i == 0 { own } else { other };
                SlotSetup {
                    side: side.into(),
                    color: if side == "ARM" { 0 } else { 1 + (i as u8).saturating_sub(1) * 2 },
                    controller: if i == 0 { Controller::Human } else { Controller::ai(ai) },
                    start: i,
                    // The computer players of a mission are all against the human.
                    team: (i > 0) as u8,
                    name: String::new(),
                }
            })
            .collect();
        let map = mission.map_path().trim_start_matches("maps/").trim_end_matches(".tnt").to_string();
        Some(GameSetup {
            map,
            players,
            local_player: Some(0),
            seed: 0x7A5EED ^ index as u64,
            rules: Default::default(),
            mission: Some(MissionStart { campaign: campaign.id.clone(), index, file: entry.file.clone(), difficulty: difficulty.to_string() }),
            conquest: None,
            scenario: None,
        })
    }
}

impl GameSetup {
    /// Human (Arm) against one AI (Core) on `map`.
    pub fn duel(map: &str) -> GameSetup {
        GameSetup {
            map: map.to_string(),
            players: vec![
                SlotSetup { side: "ARM".into(), color: 0, controller: Controller::Human, start: 0, team: 0, name: String::new() },
                SlotSetup { side: "CORE".into(), color: 1, controller: Controller::ai(ta_ai::Difficulty::Normal), start: 1, team: 1, name: String::new() },
            ],
            local_player: Some(0),
            seed: 0xC0FFEE,
            mission: None,
            rules: Default::default(),
            conquest: None,
            scenario: None,
        }
    }
}

/// The rules a new battle begins with: TA Reborn's own, with the unit limit and the movement the player's settings have. (A
/// skirmish's, Conquest's, a game's that is hosted: the campaigns' missions and the scenarios play with TA's movement.)
pub fn new_rules(gameplay: &ta_config::Gameplay) -> ta_sim::GameRules {
    ta_sim::GameRules { unit_limit: gameplay.unit_limit, give_way: gameplay.movement == ta_config::Movement::Modern, ..Default::default() }
}

/// The rules a game hosted here begins with: [`new_rules`], but armies no larger than TA Reborn's own (the host may raise
/// them in the lobby): what the host's computer keeps up with, a guest's may not.
pub fn hosted_rules(gameplay: &ta_config::Gameplay) -> ta_sim::GameRules {
    let rules = new_rules(gameplay);
    ta_sim::GameRules { unit_limit: rules.unit_limit.min(ta_sim::GameRules::default().unit_limit), ..rules }
}

/// The launcher's QUICK BATTLE (`--map` with `--side`, `--opponents`, `--difficulty`, `--bonus`,
/// `--seed`): the player on their commander's side against computer players allied on another,
/// starting where the seed puts them. Chosen once, as the battle is set up: the battle itself
/// plays as any other, the same on every replay.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickBattle {
    /// The player's side, a key of [`side_choices`] (another key, or none, is the first side).
    pub side: String,
    pub opponents: usize,
    pub difficulty: ta_ai::Difficulty,
    /// Every opponent's bonus.
    pub bonus: ta_sim::AiBonus,
    pub seed: u64,
}

impl QuickBattle {
    /// What the command line asks for: a duel against a Normal computer player on Arm's side
    /// unless it says otherwise (the seed the duel's, unless one is given).
    pub fn from_args(args: &crate::Args) -> QuickBattle {
        let difficulty = match args.difficulty.as_deref() {
            Some("easy") => ta_ai::Difficulty::Easy,
            Some("hard") => ta_ai::Difficulty::Hard,
            _ => ta_ai::Difficulty::Normal,
        };
        // (No bonus unless one is asked for: `--bonus` takes 0, 25, 50 or 100.)
        let bonus = args.bonus.and_then(ta_sim::AiBonus::from_percent).unwrap_or_default();
        QuickBattle { side: args.side.clone().unwrap_or_else(|| "ARM".into()), opponents: args.opponents.unwrap_or(1), difficulty, bonus, seed: args.seed.unwrap_or(0xC0FFEE) }
    }

    /// The battle on `map`, whose `available` start positions are at `spots`; `sides` are the
    /// game data's ([`side_choices`]). The player is first, in their side's colour (the first
    /// side's blue, the others' red); the computer players, as many as the map has room for (one
    /// at least, nine at most), on the first other side, each in a colour of its own, all one
    /// team; everyone's start drawn from the seed (allies side by side where the spots are known).
    pub fn setup(&self, map: &str, sides: &[SideChoice], available: usize, spots: &[(f32, f32)]) -> GameSetup {
        let own = sides.iter().position(|s| s.key.eq_ignore_ascii_case(self.side.trim())).unwrap_or(0);
        let other = if own == 0 { 1.min(sides.len().saturating_sub(1)) } else { 0 };
        let key = |at: usize| sides.get(at).map_or_else(|| if at == 0 { "ARM".to_string() } else { "CORE".to_string() }, |s| s.key.clone());
        let colour = |at: usize| at.min(1) as u8;
        let mut colours = std::iter::once(colour(other)).chain(2..10).filter(|&c| c != colour(own));
        let opponents = self.opponents.clamp(1, available.saturating_sub(1).clamp(1, 9));
        let mut players = vec![SlotSetup { side: key(own), color: colour(own), controller: Controller::Human, start: 0, team: 0, name: String::new() }];
        for start in 1..=opponents {
            let color = colours.next().unwrap_or(start as u8);
            players.push(SlotSetup { side: key(other), color, controller: Controller::Ai(self.difficulty, ta_ai::Persona::Balanced, self.bonus), start, team: 1, name: String::new() });
        }
        assign_starts(&mut players, available, self.seed, true, spots);
        GameSetup {
            map: map.to_string(),
            players,
            local_player: Some(0),
            seed: self.seed,
            mission: None,
            rules: ta_sim::GameRules { random_starts: true, ..Default::default() },
            conquest: None,
            scenario: None,
        }
    }
}

/// Deals out start positions: in slot order, or with random starts `players` of the map's
/// `available` positions drawn from `seed` (every peer draws the same). In a team game, where
/// the map's start `spots` are known, allies take neighbouring spots, each team a stretch of its
/// own round the map, with a share of the free spots after it (from the first spot, in slot
/// order; random, from a turn and an order of the teams drawn from the seed).
pub fn assign_starts(players: &mut [SlotSetup], available: usize, seed: u64, random: bool, spots: &[(f32, f32)]) {
    let total = available.max(players.len());
    let mut teams: Vec<u8> = Vec::new();
    for p in players.iter() {
        if !teams.contains(&p.team) {
            teams.push(p.team);
        }
    }
    let spots = &spots[..spots.len().min(total)];
    if teams.len() > 1 && teams.len() < players.len() && spots.len() >= players.len() {
        let order = angular_order(spots);
        let n = order.len();
        let mut x = seed ^ 0xA11E_5EED_0000_0001;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut turn = 0;
        if random {
            for i in (1..teams.len()).rev() {
                teams.swap(i, (next() % (i as u64 + 1)) as usize);
            }
            turn = (next() % n as u64) as usize;
        }
        // (As there are at least as many spots as players, no stretch reaches into the next.)
        let (all, mut before) = (players.len(), 0);
        for team in teams {
            let first = turn + before * n / all;
            for (k, p) in players.iter_mut().filter(|p| p.team == team).enumerate() {
                p.start = order[(first + k) % n];
                before += 1;
            }
        }
        return;
    }
    let mut starts: Vec<usize> = (0..total).collect();
    if random {
        // Fisher-Yates with xorshift64.
        let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
        for i in (1..starts.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            starts.swap(i, (x % (i as u64 + 1)) as usize);
        }
    }
    for (p, s) in players.iter_mut().zip(starts) {
        p.start = s;
    }
}

/// The starts the player chose (`pins`, a player's own by its place in `players`: the skirmish
/// page's, a click on the map) put over those [`assign_starts`] dealt: each chosen start taken by
/// its player (the first to choose it, where two did; none past the map's `available`), and a
/// player who did not choose keeps the start dealt to it where nobody chose that one, else takes
/// the free start nearest to it (by the map's `spots`, where they are known; else the first
/// free). Everyone ends with a start of their own.
pub fn pin_starts(players: &mut [SlotSetup], pins: &[Option<usize>], available: usize, spots: &[(f32, f32)]) {
    let total = available.max(players.len());
    let mut taken = vec![false; total];
    let mut pinned = vec![false; players.len()];
    for (i, pin) in pins.iter().enumerate().take(players.len()) {
        if let Some(start) = pin.filter(|&s| s < total && !taken[s]) {
            players[i].start = start;
            taken[start] = true;
            pinned[i] = true;
        }
    }
    // (Those whose dealt start is free keep it, before any who must move takes one.)
    let mut moving = Vec::new();
    for i in (0..players.len()).filter(|&i| !pinned[i]) {
        let start = players[i].start;
        if start < total && !taken[start] {
            taken[start] = true;
        } else {
            moving.push(i);
        }
    }
    for i in moving {
        let from = players[i].start;
        let nearest = (0..total).filter(|&s| !taken[s]).min_by(|&a, &b| apart(spots, from, a).total_cmp(&apart(spots, from, b)).then(a.cmp(&b)));
        if let Some(start) = nearest {
            players[i].start = start;
            taken[start] = true;
        }
    }
}

/// How far starts `a` and `b` lie apart, to compare (the distance squared; none where the map's `spots` are not known).
fn apart(spots: &[(f32, f32)], a: usize, b: usize) -> f32 {
    match (spots.get(a), spots.get(b)) {
        (Some(&(ax, az)), Some(&(bx, bz))) => (ax - bx) * (ax - bx) + (az - bz) * (az - bz),
        _ => 0.0,
    }
}

/// A player of a battle being set up: their team, and where they start (none: nowhere yet).
pub type Seated = (u8, Option<Start>);

/// Where everyone starts on a map with `available` starts, at `spots`: as they have it. A start once given stays its
/// player's, whatever teams are set; only who has none is given one: the free start nearest to an ally's, or, with no
/// ally there yet, the one farthest from everybody. (Where nobody has one yet, on a map just chosen, all are dealt:
/// [`deal_starts`].)
pub fn settle_starts(seats: &mut [Seated], available: usize, spots: &[(f32, f32)]) {
    let total = available.max(seats.len());
    let mut taken = vec![false; total];
    // (One past the map's, or someone else's already, is none. Those chosen come before those dealt.)
    for chosen in [true, false] {
        for (_, start) in seats.iter_mut() {
            let Some(own) = start.filter(|s| s.chosen == chosen) else { continue };
            match taken.get_mut(usize::from(own.at)) {
                Some(taken) if !*taken => *taken = true,
                _ => *start = None,
            }
        }
    }
    if seats.iter().all(|(_, start)| start.is_none()) {
        return deal_starts(seats, available, spots);
    }
    for i in 0..seats.len() {
        let (team, None) = seats[i] else { continue };
        let of = |team: Option<u8>| -> Vec<usize> {
            seats.iter().filter(|(other, _)| team.is_none_or(|team| *other == team)).filter_map(|(_, start)| start.map(|s| usize::from(s.at))).collect()
        };
        let allies = of(Some(team));
        let (others, alone) = if allies.is_empty() { (of(None), true) } else { (allies, false) };
        let to_them = |at: usize| others.iter().map(|&other| apart(spots, other, at)).fold(f32::INFINITY, f32::min);
        // (Of two as good, the first of the map's.)
        let best = (0..total).filter(|&s| !taken[s]).min_by(|&a, &b| {
            let nearer = to_them(a).total_cmp(&to_them(b));
            if alone { nearer.reverse() } else { nearer }.then(a.cmp(&b))
        });
        if let Some(at) = best {
            taken[at] = true;
            seats[i].1 = Some(Start { at: at as u8, chosen: false });
        }
    }
}

/// Deals the starts of `seats` as [`assign_starts`] does, allies side by side; those chosen stay where they are.
pub fn deal_starts(seats: &mut [Seated], available: usize, spots: &[(f32, f32)]) {
    let pins: Vec<Option<usize>> = seats.iter().map(|(_, start)| start.filter(|s| s.chosen).map(|s| usize::from(s.at))).collect();
    let mut players: Vec<SlotSetup> =
        seats.iter().map(|(team, _)| SlotSetup { side: String::new(), color: 0, controller: Controller::Human, start: 0, team: *team, name: String::new() }).collect();
    assign_starts(&mut players, available, 0, false, spots);
    pin_starts(&mut players, &pins, available, spots);
    for ((_, start), (player, pin)) in seats.iter_mut().zip(players.iter().zip(pins)) {
        *start = Some(Start { at: player.start as u8, chosen: pin == Some(player.start) });
    }
}

/// The starts of `seats` once a match-up has set their teams: as they are ([`settle_starts`]), but dealt anew where
/// allies lie apart.
pub fn bring_allies_together(seats: &mut [Seated], available: usize, spots: &[(f32, f32)]) {
    settle_starts(seats, available, spots);
    if allies_apart(seats, spots) {
        deal_starts(seats, available, spots);
    }
}

/// Whether allies lie apart: going round the map, some team's starts have another's between them.
pub fn allies_apart(seats: &[Seated], spots: &[(f32, f32)]) -> bool {
    let of = |at: usize| seats.iter().find(|(_, start)| start.is_some_and(|s| usize::from(s.at) == at)).map(|(team, _)| *team);
    let round: Vec<u8> = angular_order(spots).into_iter().filter_map(of).collect();
    let teams: std::collections::BTreeSet<u8> = round.iter().copied().collect();
    let turns = (0..round.len()).filter(|&i| round[i] != round[(i + 1) % round.len()]).count();
    turns > teams.len().max(1)
}

/// The spots' indices round their middle, one way round from one place: with integer
/// arithmetic only, so every machine of a multiplayer game deals the same.
fn angular_order(spots: &[(f32, f32)]) -> Vec<usize> {
    let points: Vec<(i64, i64)> = spots.iter().map(|&(x, z)| (x.round() as i64, z.round() as i64)).collect();
    let n = (points.len() as i64).max(1);
    let middle = (points.iter().map(|p| p.0).sum::<i64>() / n, points.iter().map(|p| p.1).sum::<i64>() / n);
    let half = |(x, z): (i64, i64)| u8::from(!(z < 0 || z == 0 && x >= 0));
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&a, &b| {
        let pa = (points[a].0 - middle.0, points[a].1 - middle.1);
        let pb = (points[b].0 - middle.0, points[b].1 - middle.1);
        half(pa)
            .cmp(&half(pb))
            .then_with(|| (pa.0 * pb.1 - pa.1 * pb.0).cmp(&0).reverse())
            .then_with(|| (pa.0 * pa.0 + pa.1 * pa.1).cmp(&(pb.0 * pb.0 + pb.1 * pb.1)))
            .then(a.cmp(&b))
    });
    order
}

/// Where the players of a battle start on a map of `size` pixels, by start position: the positions of
/// its `schema`, and where it has fewer than `players` (single-player maps) the spot farthest from
/// everyone placed so far for each of the others, never a shared one.
pub fn start_places(schema: &ta_data::map::MapSchema, players: usize, size: (i64, i64)) -> Vec<ta_sim::FxVec3> {
    use ta_sim::{Fx, FxVec3};
    let mut starts: Vec<FxVec3> = schema.start_positions.iter().map(|&(_, x, z)| FxVec3::new(Fx::from_f32(x), Fx::ZERO, Fx::from_f32(z))).collect();
    let (w, h) = size;
    let spots: Vec<FxVec3> = [(1, 1), (3, 3), (3, 1), (1, 3), (2, 1), (2, 3), (1, 2), (3, 2), (2, 2)]
        .iter()
        .map(|&(a, b)| FxVec3::from_ints(w * a / 4, 0, h * b / 4))
        .collect();
    while starts.len() < players.max(1) {
        let far = spots
            .iter()
            .copied()
            .max_by_key(|s| starts.iter().map(|t| (*s - *t).xz().length_sq_raw()).min().unwrap_or(i128::MAX))
            .unwrap_or(FxVec3::ZERO);
        starts.push(far);
    }
    starts
}

/// Where a map's players start (its first schema's positions), by slot.
pub fn start_spots(assets: &Assets, map: &str) -> Vec<(f32, f32)> {
    assets.maps.iter().find(|m| m.name == map).and_then(|m| m.info.schemas.first()).map(|sc| sc.start_positions.iter().map(|&(_, x, z)| (x, z)).collect()).unwrap_or_default()
}

/// A map offered for skirmish.
#[derive(Clone, Debug)]
pub struct MapEntry {
    /// File stem (`maps/<name>.tnt`).
    pub name: String,
    pub title: String,
    pub description: String,
    pub planet: String,
    pub size: String,
    pub start_positions: usize,
    /// Where it comes from (TA's own, an expansion's, TA Reborn's, Supreme Commander's, a mod's).
    pub origin: Origin,
    pub info: MapInfo,
    /// One of the player's favourites (starred in the launcher's map library): the battles' map
    /// lists put them first. Only in [`MapEntry::enabled_of`]'s.
    pub favourite: bool,
}

impl MapEntry {
    #[cfg(test)]
    fn enabled_catalogue(vfs: &Vfs, preferences: &ta_config::maps::Maps) -> Vec<MapEntry> {
        Self::enabled_of(vfs, &Self::catalogue(vfs), preferences)
    }

    /// The maps of a [`MapEntry::catalogue`] new battles may be set on: a profile can hide a
    /// particular source's map from new battle choices without deleting data needed by
    /// campaigns, existing saves, or editing a copy. Its favourites are marked.
    pub fn enabled_of(vfs: &Vfs, catalogue: &[MapEntry], preferences: &ta_config::maps::Maps) -> Vec<MapEntry> {
        catalogue
            .iter()
            .filter(|entry| {
                vfs.origin(&format!("maps/{}.tnt", entry.name))
                    .is_none_or(|source| preferences.is_enabled(&source.layer, &entry.name))
            })
            .map(|entry| MapEntry { favourite: preferences.is_favourite(&entry.name), ..entry.clone() })
            .collect()
    }

    /// Maps with at least two start positions, sorted by name. Campaign missions (which
    /// have scripted objectives) are excluded by their `ac*/cc*/bt*`-style numbering.
    pub fn catalogue(vfs: &Vfs) -> Vec<MapEntry> {
        let mut out = Vec::new();
        for ta_data::map::SkirmishMap { stem, title, info, starts } in ta_data::map::skirmish_maps(vfs) {
            // (Where it comes from: the terrain's source, and its OTA for one made from Supreme
            // Commander's.)
            let origin = vfs.origin(&format!("maps/{stem}.tnt")).map_or(Origin::Mod, |source| Origin::of(&source.layer, &source.path, &info));
            out.push(MapEntry {
                title,
                description: ta_data::map::blurb(&info.description),
                planet: info.planet.clone(),
                size: info.size.clone(),
                start_positions: starts,
                name: stem,
                origin,
                info,
                favourite: false,
            });
        }
        out.sort_by_key(|m| m.title.to_ascii_lowercase());
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// New battles have the unit limit and the movement the player's settings have, and TA Reborn's own rules for the rest;
    /// a hosted one no larger armies than TA Reborn's, whatever the host's settings allow.
    #[test]
    fn new_battles_go_by_the_settings() {
        let own = ta_sim::GameRules::default();
        assert_eq!(new_rules(&Default::default()), own);
        let classic = ta_config::Gameplay { movement: ta_config::Movement::Classic, unit_limit: 250, ..Default::default() };
        let theirs = ta_sim::GameRules { give_way: false, unit_limit: 250, ..own.clone() };
        assert_eq!((new_rules(&classic), hosted_rules(&classic)), (theirs.clone(), theirs));
        let large = ta_config::Gameplay { unit_limit: 5000, ..Default::default() };
        assert_eq!((new_rules(&large).unit_limit, hosted_rules(&large).unit_limit), (5000, own.unit_limit));
    }

    /// A mod's computer player's seat holds to what the wire and the records carry: the same most
    /// bytes and options as `ta_net`'s and the manifest's, a mod's id of the most letters within
    /// them, a long name cut at a letter's edge; its bonus said after its name.
    #[test]
    fn a_mods_computer_player_fits_what_setups_carry() {
        assert_eq!(ModComputer::TEXT_MAX, ta_net::MOD_AI_TEXT_MAX);
        assert_eq!(ta_vfs::mods::ComputerPlayer::OPTIONS_MAX, ta_net::MOD_AI_OPTIONS_MAX);
        assert_eq!(ta_vfs::mods::ComputerPlayer::OPTIONS_MAX, 8, "a setup's options are read with a limit of 8 (`serde_limits::vector::<_, _, 8>`)");
        assert!(ta_vfs::mods::MOST_ID_LETTERS * 4 <= ModComputer::TEXT_MAX);
        assert!(ta_vfs::mods::ComputerPlayer::ID_MAX <= ModComputer::TEXT_MAX);
        let name = "\u{20ac}".repeat(100);
        let cut = ModComputer::cut(&name);
        assert_eq!(cut.len(), 255, "three bytes a letter: 85 of them");
        assert!(name.starts_with(&cut));
        let m = ModComputer { mod_id: "ta42ai".into(), id: "ta42".into(), name: cut, options: Vec::new(), bonus: ta_sim::AiBonus::Plus50 };
        assert!(m.sound());
        assert!(!ModComputer { mod_id: String::new(), ..m.clone() }.sound());
        assert!(!ModComputer { name: "n".repeat(ModComputer::TEXT_MAX + 1), ..m.clone() }.sound());
        let mut setup = GameSetup::duel("bonus words");
        setup.players[1].controller = Controller::ModAi(ModComputer { name: "TA42".into(), ..m });
        assert_eq!(setup.bonus_words().as_deref(), Some("TA42 +50%"));
    }

    /// QUICK BATTLE: the player on their commander's side, in its colour; the opponents asked for
    /// (as many as the map has room for) on the other side, allied, each in a colour of its own,
    /// at the difficulty and with the bonus asked for; everyone's start drawn from the seed, the
    /// same seed the same battle, another seed elsewhere.
    #[test]
    fn a_quick_battle_puts_the_commander_against_the_opponents_asked_for() {
        let sides = ["ARM", "CORE"].map(|key| SideChoice { key: key.into(), label: key.into() });
        let spots = [(100.0, 100.0), (900.0, 100.0), (900.0, 900.0), (100.0, 900.0)];
        let quick = QuickBattle { side: "core".into(), opponents: 2, difficulty: ta_ai::Difficulty::Hard, bonus: ta_sim::AiBonus::Plus50, seed: 77 };
        let setup = quick.setup("Twin Lakes", &sides, 4, &spots);
        let me = &setup.players[0];
        assert_eq!((me.side.as_str(), me.color, me.controller.clone(), me.team), ("CORE", 1, Controller::Human, 0));
        assert_eq!(setup.local_player, Some(0));
        assert_eq!(setup.players.len(), 3);
        for them in &setup.players[1..] {
            assert_eq!((them.side.as_str(), them.controller.clone(), them.team), ("ARM", Controller::Ai(ta_ai::Difficulty::Hard, ta_ai::Persona::Balanced, ta_sim::AiBonus::Plus50), 1));
            assert_ne!(them.color, me.color);
        }
        // (Every opponent's bonus, none for the player.)
        assert_eq!((0..3).map(|p| setup.bonus_of(p)).collect::<Vec<_>>(), [ta_sim::AiBonus::Off, ta_sim::AiBonus::Plus50, ta_sim::AiBonus::Plus50]);
        assert!(setup.bonus_words().is_some());
        assert!(QuickBattle { bonus: ta_sim::AiBonus::Off, ..quick.clone() }.setup("Twin Lakes", &sides, 4, &spots).bonus_words().is_none(), "none asked for, none given");
        assert_ne!(setup.players[1].color, setup.players[2].color);
        let mut starts: Vec<usize> = setup.players.iter().map(|p| p.start).collect();
        starts.sort_unstable();
        starts.dedup();
        assert!(starts.len() == 3 && starts.iter().all(|&s| s < 4), "{starts:?}");
        assert_eq!(setup.seed, 77);
        assert!(setup.rules.random_starts);
        let seats = |setup: &GameSetup| setup.players.iter().map(|p| (p.side.clone(), p.color, p.start, p.team)).collect::<Vec<_>>();
        assert_eq!(seats(&quick.setup("Twin Lakes", &sides, 4, &spots)), seats(&setup), "the same seed, the same battle");
        let places: std::collections::BTreeSet<Vec<usize>> = (0..16).map(|seed| QuickBattle { seed, ..quick.clone() }.setup("Twin Lakes", &sides, 4, &spots).players.iter().map(|p| p.start).collect()).collect();
        assert!(places.len() > 1, "a new seed, new starts");
        // As many as the map has room for, one at least; an Arm commander (or an unknown side)
        // against Core, in blue.
        let crowded = QuickBattle { side: "ARM".into(), opponents: 7, difficulty: ta_ai::Difficulty::Easy, bonus: ta_sim::AiBonus::Off, seed: 1 }.setup("Duel", &sides, 2, &spots[..2]);
        assert_eq!(crowded.players.iter().map(|p| (p.side.as_str(), p.color)).collect::<Vec<_>>(), [("ARM", 0), ("CORE", 1)]);
        let none = QuickBattle { side: "TAL".into(), opponents: 0, difficulty: ta_ai::Difficulty::Normal, bonus: ta_sim::AiBonus::Off, seed: 1 }.setup("Duel", &sides, 2, &[]);
        assert_eq!(none.players.iter().map(|p| p.side.as_str()).collect::<Vec<_>>(), ["ARM", "CORE"]);
    }

    /// A computer player's bonus is a skirmish's alone: a person has none, and a campaign
    /// mission, a scenario or a Conquest battle plays without one whatever its record says.
    #[test]
    fn a_bonus_is_a_skirmishs_alone() {
        let mut setup = GameSetup::duel("Coast To Coast");
        assert!(setup.is_skirmish() && setup.bonus_words().is_none(), "the duel: none");
        setup.players[1].controller = Controller::Ai(ta_ai::Difficulty::Hard, ta_ai::Persona::Rush, ta_sim::AiBonus::Plus100);
        assert_eq!((setup.bonus_of(0), setup.bonus_of(1), setup.bonus_of(7)), (ta_sim::AiBonus::Off, ta_sim::AiBonus::Plus100, ta_sim::AiBonus::Off));
        assert_eq!(Controller::Human.bonus(), ta_sim::AiBonus::Off);
        assert_eq!(Controller::ai(ta_ai::Difficulty::Hard).bonus(), ta_sim::AiBonus::Off, "missions, scenarios and Conquest set theirs up without");
        let mission = GameSetup { mission: Some(MissionStart { campaign: "arm campaign".into(), index: 0, file: "x.ota".into(), difficulty: "Hard".into() }), ..setup.clone() };
        let scenario = GameSetup { scenario: Some(ScenarioStart { id: "last-stand".into(), difficulty: ta_ai::Difficulty::Hard, source: String::new() }), ..setup.clone() };
        let conquest = ConquestStart { seed: 1, battle: 0, system: 0, metal: 0, energy: 0, commander_xp: ta_sim::Fx::ZERO, veterans: Vec::new(), reinforcements: Vec::new(), defence: false, perks: Vec::new(), aircraft_at: 0 };
        let conquest = GameSetup { conquest: Some(conquest), ..setup.clone() };
        for other in [mission, scenario, conquest] {
            assert!(!other.is_skirmish());
            assert_eq!(other.bonus_of(1), ta_sim::AiBonus::Off);
            assert_eq!(other.bonus_words(), None);
        }
        // (Its words: the difficulty, with the bonus after it where there is one; those with
        // one listed, alike counted once.)
        assert_eq!(level_words(ta_ai::Difficulty::Hard, ta_sim::AiBonus::Plus50), "Hard +50%");
        assert_eq!(level_words(ta_ai::Difficulty::Easy, ta_sim::AiBonus::Off), "Easy");
        assert_eq!(setup.bonus_words().as_deref(), Some("Hard +100%"));
        let mut crowd = setup.clone();
        for controller in [Controller::Ai(ta_ai::Difficulty::Normal, ta_ai::Persona::Turtle, ta_sim::AiBonus::Plus25), Controller::ai(ta_ai::Difficulty::Easy), Controller::Ai(ta_ai::Difficulty::Hard, ta_ai::Persona::Balanced, ta_sim::AiBonus::Plus100)] {
            crowd.players.push(SlotSetup { controller, ..crowd.players[1].clone() });
        }
        assert_eq!(crowd.bonus_words().as_deref(), Some("Hard +100% ×2, Normal +25%"));
        assert_eq!(GameSetup::duel("Coast To Coast").bonus_words(), None);
    }

    #[test]
    fn disabled_source_maps_leave_saved_game_and_editor_data_available() {
        let root = std::env::temp_dir().join(format!("ta-map-filter-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let original = root.join("original"); let changed = root.join("changed");
        for dir in [&original, &changed] {
            std::fs::create_dir_all(dir.join("maps")).unwrap();
            std::fs::write(dir.join("maps/moon.tnt"), b"terrain is still mounted").unwrap();
            std::fs::write(dir.join("maps/moon.ota"), b"[GlobalHeader]{missionname=Moon;numplayers=2;[Schema 0]{[specials]{[special0]{specialwhat=StartPos1;}[special1]{specialwhat=StartPos2;}}}}").unwrap();
        }
        let mut preferences = ta_config::maps::Maps::default();
        preferences.set_enabled("changed", "moon", false);
        let mut vfs = Vfs::new(); vfs.mount_mod_dir(&original, "base").unwrap();
        assert_eq!(MapEntry::enabled_catalogue(&vfs, &preferences).len(), 1, "the original version keeps its own preference");
        vfs.mount_mod_dir(&changed, "changed").unwrap();
        assert!(MapEntry::enabled_catalogue(&vfs, &preferences).is_empty());
        assert_eq!(MapEntry::catalogue(&vfs).len(), 1, "unfiltered metadata remains accessible");
        assert_eq!(vfs.read("maps/moon.tnt").unwrap(), b"terrain is still mounted", "saved games and editing retain terrain");
        preferences.set_enabled("changed", "moon", true);
        assert_eq!(MapEntry::enabled_catalogue(&vfs, &preferences).len(), 1);
        // (A map starred in the launcher is one of the battles' favourites, whatever its source.)
        assert!(!MapEntry::enabled_catalogue(&vfs, &preferences)[0].favourite);
        preferences.set_favourite("Moon", true);
        assert!(MapEntry::enabled_catalogue(&vfs, &preferences)[0].favourite);
        assert!(!MapEntry::catalogue(&vfs)[0].favourite, "the authoritative list is everyone's");
        drop(vfs); std::fs::remove_dir_all(root).unwrap();
    }


    /// A side whose Commander is not a unit of the data is not offered: a player on it would
    /// start with nothing and be defeated at the first tick.
    #[test]
    fn a_side_without_its_commander_is_not_offered() {
        let root = std::env::temp_dir().join(format!("ta-sides-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        for (path, text) in [
            ("gamedata/sidedata.tdf", "[SIDE0]{name=ARM;commander=ARMCOM;} [SIDE1]{name=TAL;commander=TALCOM;} [SIDE2]{name=CORE;commander=CORCOM;}"),
            ("units/armcom.fbi", "[UNITINFO]{UnitName=ARMCOM;}"),
            ("units/corcom.fbi", "[UNITINFO]{UnitName=CORCOM;}"),
        ] {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), text).unwrap();
        }
        let keys = |root: &std::path::Path| {
            let mut vfs = Vfs::new();
            vfs.mount_mod_dir(root, "base").unwrap();
            side_choices(&GameData::load(&vfs)).into_iter().map(|s| s.key).collect::<Vec<_>>()
        };
        assert_eq!(keys(&root), ["ARM", "CORE"], "TAL's Commander is in no unit file");
        std::fs::write(root.join("units/talcom.fbi"), "[UNITINFO]{UnitName=TALCOM;}").unwrap();
        assert_eq!(keys(&root), ["ARM", "TAL", "CORE"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Each side offered resolves to itself, also where sides share a name and the first of
    /// them is not offered (its Commander missing): the next is not given the name alone, which
    /// would find the first again (Codex's review of #64).
    #[test]
    fn every_side_offered_resolves_to_itself() {
        let root = std::env::temp_dir().join(format!("ta-side-keys-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        for (path, text) in [
            ("gamedata/sidedata.tdf", "[SIDE0]{name=ARM;commander=MISSING;} [SIDE1]{name=ARM;commander=ARMCOM;} [SIDE2]{name=ARM;commander=ARMCOM2;} [SIDE3]{name=CORE;commander=CORCOM;}"),
            ("units/armcom.fbi", "[UNITINFO]{UnitName=ARMCOM;}"),
            ("units/armcom2.fbi", "[UNITINFO]{UnitName=ARMCOM2;}"),
            ("units/corcom.fbi", "[UNITINFO]{UnitName=CORCOM;}"),
        ] {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), text).unwrap();
        }
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&root, "base").unwrap();
        let data = GameData::load(&vfs);
        let choices = side_choices(&data);
        assert_eq!(choices.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["ARM#1", "ARM#2", "CORE"]);
        for choice in &choices {
            let side = resolve_side(&data, &choice.key).1.unwrap_or_else(|| panic!("{} resolves", choice.key));
            assert!(data.unit(&side.commander).is_some(), "{} resolves to a side with its Commander, not {}", choice.key, side.commander);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A save or replay of a campaign battle made from version 45 is checked against the units its
    /// mission allows (`camps/useonly`, named in its OTA); one made before, against what it was
    /// made with. A skirmish's hash is the same either way.
    #[test]
    fn records_from_version_45_cover_the_units_a_mission_allows() {
        let root = std::env::temp_dir().join(format!("ta-record-useonly-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        for (path, text) in [
            ("maps/battle.tnt", "terrain"),
            ("maps/battle.ota", "[GlobalHeader]{missionname=Battle;}"),
            ("maps/mission.ota", "[GlobalHeader]{missionname=Mission;useonlyunits=Only Arm.tdf;}"),
            ("camps/useonly/only arm.tdf", "[ARMCOM]{}"),
        ] {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), text).unwrap();
        }
        let assets = |root: &std::path::Path| {
            let mut vfs = Vfs::new();
            vfs.mount_mod_dir(root, "base").unwrap();
            let data = Arc::new(GameData::load(&vfs));
            let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
            let compatibility = ta_data::Compatibility::load(&vfs);
            Assets { vfs: Arc::new(vfs), data, types, maps: Vec::new(), selectable_maps: Vec::new(), campaigns: Vec::new(), data_hash: compatibility.global(), compatibility, mods: Default::default() }
        };
        let mut campaign = GameSetup::duel("battle");
        campaign.mission = Some(MissionStart { campaign: "test".into(), index: 0, file: "mission.ota".into(), difficulty: "Easy".into() });
        let skirmish = GameSetup::duel("battle");
        let before = assets(&root);
        let made = before.record_data_hash(&campaign);
        assert_eq!(made, before.expected_record_hash(ta_config::RECORD_VERSION, &campaign));
        assert_eq!(before.expected_record_hash(45, &skirmish), before.expected_record_hash(44, &skirmish), "a skirmish: the same");
        // A mod changes the units the mission allows.
        std::fs::write(root.join("camps/useonly/only arm.tdf"), "[ARMCOM]{} [ARMPW]{}").unwrap();
        let after = assets(&root);
        assert_ne!(after.expected_record_hash(45, &campaign), made, "the battle is not the one saved");
        assert_eq!(after.expected_record_hash(44, &campaign), before.expected_record_hash(44, &campaign), "a record made before keeps its own check");
        std::fs::remove_dir_all(root).unwrap();
    }

    fn players(n: usize) -> Vec<SlotSetup> {
        (0..n).map(|i| SlotSetup { side: "ARM".into(), color: i as u8, controller: Controller::Human, start: 99, team: i as u8, name: String::new() }).collect()
    }

    #[test]
    fn allies_start_next_to_each_other_and_teams_apart() {
        // Four corners, two teams sitting in turn: allies take corners side by side.
        let corners = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)];
        let mut ps = players(4);
        for (i, p) in ps.iter_mut().enumerate() {
            p.team = (i % 2) as u8;
        }
        let neighbours = |a: usize, b: usize| corners[a].0 == corners[b].0 || corners[a].1 == corners[b].1;
        for (seed, random) in [(1, false), (2, true), (3, true), (4, true)] {
            assign_starts(&mut ps, 4, seed, random, &corners);
            assert!(neighbours(ps[0].start, ps[2].start) && neighbours(ps[1].start, ps[3].start), "allies side by side: {:?}", ps.iter().map(|p| p.start).collect::<Vec<_>>());
            let mut all: Vec<usize> = ps.iter().map(|p| p.start).collect();
            all.sort_unstable();
            assert_eq!(all, [0, 1, 2, 3], "every player a spot of their own");
        }
        // Everyone on a team of their own: as before, slot order.
        let mut ffa = players(4);
        assign_starts(&mut ffa, 4, 1, false, &corners);
        assert_eq!(ffa.iter().map(|p| p.start).collect::<Vec<_>>(), [0, 1, 2, 3]);
    }

    /// Starts round a circle, so many of them.
    pub(crate) fn circle(n: usize) -> Vec<(f32, f32)> {
        (0..n).map(|i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| (5000.0 + (4000.0 * s).round(), 5000.0 - (4000.0 * c).round())).collect()
    }

    /// What a map says of itself whose starts lie so.
    pub(crate) fn map_with_starts(spots: &[(f32, f32)]) -> ta_data::MapInfo {
        let start_positions = spots.iter().enumerate().map(|(i, &(x, z))| (i as u32, x, z)).collect();
        ta_data::MapInfo { schemas: vec![ta_data::map::MapSchema { start_positions, ..Default::default() }], ..Default::default() }
    }

    fn given(seats: &[Seated]) -> Vec<Option<u8>> {
        seats.iter().map(|(_, start)| start.map(|s| s.at)).collect()
    }

    /// However strong each team is, and wherever the dealing begins, allies are side by side.
    #[test]
    fn teams_of_any_size_are_dealt_side_by_side() {
        for starts in 2..=10 {
            let spots = circle(starts);
            // (Every way to put so many players on up to four teams, the first on the first.)
            for count in 2..=starts.min(7) {
                for way in 0..4usize.pow(count as u32 - 1) {
                    let mut ps = players(count);
                    for (i, p) in ps.iter_mut().enumerate() {
                        p.team = if i == 0 { 0 } else { (way / 4usize.pow(i as u32 - 1) % 4) as u8 };
                    }
                    let teams: std::collections::BTreeSet<u8> = ps.iter().map(|p| p.team).collect();
                    for (seed, random) in [(0, false), (way as u64 * 31 + 7, true)] {
                        assign_starts(&mut ps, starts, seed, random, &spots);
                        let seats: Vec<Seated> = ps.iter().map(|p| (p.team, Some(Start { at: p.start as u8, chosen: false }))).collect();
                        let all: std::collections::BTreeSet<usize> = ps.iter().map(|p| p.start).collect();
                        assert_eq!(all.len(), count, "a start each");
                        // (Everyone alone: as the map numbers them.)
                        if teams.len() < count {
                            assert!(!allies_apart(&seats, &spots), "{seats:?} of {starts}");
                        }
                    }
                }
            }
        }
    }

    /// Teams set one after another, in every way there is, move nobody.
    #[test]
    fn a_start_stays_its_players_whatever_teams_are_set() {
        let spots = circle(6);
        let mut seats: Vec<Seated> = (0..4).map(|team| (team, None)).collect();
        settle_starts(&mut seats, 6, &spots);
        let first = given(&seats);
        assert_eq!(first, [Some(0), Some(1), Some(2), Some(3)], "everyone alone: as the map numbers its starts");
        for way in 0..4usize.pow(4) {
            seats[way % 4].0 = (way / 4 % 4) as u8;
            settle_starts(&mut seats, 6, &spots);
            assert_eq!(given(&seats), first, "{seats:?}");
        }
        // One goes: nobody takes their place.
        seats.remove(1);
        settle_starts(&mut seats, 6, &spots);
        assert_eq!(given(&seats), [Some(0), Some(2), Some(3)]);
    }

    /// Who comes to a battle being set up starts beside their allies, or as far from everybody as can be where they have
    /// none there yet; a map just chosen deals everyone's, allies side by side.
    #[test]
    fn newcomers_start_beside_their_allies() {
        let spots = circle(8);
        let dealt = |at| Some(Start { at, chosen: false });
        let mut seats: Vec<Seated> = vec![(0, dealt(0)), (1, dealt(4)), (1, None), (2, None), (0, None)];
        settle_starts(&mut seats, 8, &spots);
        assert_eq!(given(&seats), [Some(0), Some(4), Some(3), Some(6), Some(1)], "beside 4, far from all three, beside 0");
        // So a battle of two teams fills as people come, in whatever order: each team a side of the map.
        for teams in [[0, 0, 1, 1], [0, 1, 0, 1], [0, 1, 1, 0]] {
            let mut seats: Vec<Seated> = vec![];
            for team in teams {
                seats.push((team, None));
                settle_starts(&mut seats, 8, &spots);
            }
            assert!(!allies_apart(&seats, &spots), "{seats:?}");
            let far = |a: usize, b: usize| apart(&spots, usize::from(seats[a].1.unwrap().at), usize::from(seats[b].1.unwrap().at)).sqrt();
            for (a, b) in (0..4).flat_map(|a| (0..a).map(move |b| (a, b))) {
                // (Next to each other on that circle: some 3,060.)
                assert_eq!(far(a, b) < 4000.0, teams[a] == teams[b], "{seats:?}");
            }
        }
        let mut seats: Vec<Seated> = [0, 1, 0, 1].map(|team| (team, None)).to_vec();
        settle_starts(&mut seats, 8, &spots);
        assert!(!allies_apart(&seats, &spots), "{seats:?}");
        // What cannot be is put right: past the map's starts, or two at one (the one who chose it has it).
        let mut seats: Vec<Seated> = vec![(0, dealt(2)), (1, Some(Start { at: 2, chosen: true })), (2, dealt(9))];
        settle_starts(&mut seats, 4, &circle(4));
        assert_eq!(given(&seats), [Some(0), Some(2), Some(1)]);
        // A map whose starts are not known: in turn.
        let mut seats: Vec<Seated> = vec![(0, None), (0, None), (1, None)];
        settle_starts(&mut seats, 4, &[]);
        assert_eq!(given(&seats), [Some(0), Some(1), Some(2)]);
        assert!(!allies_apart(&seats, &[]));
    }

    /// A match-up at a click moves nobody while allies are side by side; else it deals anew, round those who chose theirs.
    #[test]
    fn a_match_up_deals_only_where_allies_are_apart() {
        let spots = circle(8);
        let at = |at, chosen| Some(Start { at, chosen });
        let together: Vec<Seated> = vec![(0, at(6, false)), (0, at(7, false)), (1, at(2, false)), (1, at(4, false))];
        let mut seats = together.clone();
        bring_allies_together(&mut seats, 8, &spots);
        assert_eq!(seats, together, "side by side already, a free start between two of them");
        let mut seats: Vec<Seated> = vec![(0, at(0, false)), (1, at(1, false)), (0, at(2, false)), (1, at(3, true))];
        assert!(allies_apart(&seats, &spots));
        bring_allies_together(&mut seats, 8, &spots);
        assert_eq!(seats[3].1, at(3, true), "the start chosen");
        assert_eq!(given(&seats).into_iter().collect::<std::collections::BTreeSet<_>>().len(), 4, "a start each");
        seats[3].1 = None;
        deal_starts(&mut seats, 8, &spots);
        assert!(!allies_apart(&seats, &spots));
    }

    #[test]
    fn chosen_starts_are_kept_and_the_others_move_to_the_nearest_free_one() {
        // Four corners, two teams sitting in turn: dealt 0 and 1 to team 0's, 2 and 3 to team 1's.
        let corners = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)];
        let dealt = || {
            let mut ps = players(4);
            for (i, p) in ps.iter_mut().enumerate() {
                p.team = (i % 2) as u8;
            }
            assign_starts(&mut ps, 4, 0, false, &corners);
            ps
        };
        let starts = |ps: &[SlotSetup]| ps.iter().map(|p| p.start).collect::<Vec<_>>();
        let before = starts(&dealt());
        // Nothing chosen: as dealt.
        let mut ps = dealt();
        pin_starts(&mut ps, &[None; 4], 4, &corners);
        assert_eq!(starts(&ps), before);
        // The player chose the start player 3 was dealt: they swap places, nobody else moves.
        let mut ps = dealt();
        let theirs = before[3];
        pin_starts(&mut ps, &[Some(theirs), None, None, None], 4, &corners);
        assert_eq!(ps[0].start, theirs, "the start chosen");
        assert_eq!(ps[3].start, before[0], "the one moved takes the start left free");
        assert_eq!((ps[1].start, ps[2].start), (before[1], before[2]), "the others keep theirs");
        // Two chose one start: the first to choose has it; a choice past the map's starts is none.
        let mut ps = dealt();
        pin_starts(&mut ps, &[Some(2), Some(2), Some(9), None], 4, &corners);
        assert_eq!(ps[0].start, 2);
        let mut all = starts(&ps);
        all.sort_unstable();
        assert_eq!(all, [0, 1, 2, 3], "every player a start of their own");
        // On a map with more starts than players, the one moved goes to the nearest free start.
        let line = [(0.0, 0.0), (100.0, 0.0), (150.0, 0.0), (900.0, 0.0)];
        let mut two = players(2);
        assign_starts(&mut two, 4, 0, false, &line);
        assert_eq!(starts(&two), [0, 1]);
        pin_starts(&mut two, &[Some(1), None], 4, &line);
        assert_eq!(starts(&two), [1, 2], "player 2, put out of the second start, goes to the free one nearest it: the third, not the first or the last");
    }

    #[test]
    fn random_starts_are_distinct_drawn_from_the_seed_and_shared() {
        let mut fixed = players(3);
        assign_starts(&mut fixed, 10, 42, false, &[]);
        assert_eq!(fixed.iter().map(|p| p.start).collect::<Vec<_>>(), [0, 1, 2], "slot order");
        let draw = |seed| {
            let mut ps = players(4);
            assign_starts(&mut ps, 10, seed, true, &[]);
            ps.iter().map(|p| p.start).collect::<Vec<_>>()
        };
        let a = draw(7);
        assert_eq!(a, draw(7), "every peer draws the same from the seed");
        let mut sorted = a.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 4, "no two players share a position");
        assert!(a.iter().all(|&s| s < 10));
        assert!((0..20).any(|seed| draw(seed) != draw(seed + 1)), "different seeds, different draws");
        assert!((0..20).any(|seed| draw(seed).iter().any(|&s| s >= 4)), "any of the map's positions, not just the first few");
    }
}

/// Whether a map's file stem is one of the campaigns' ("cc5", "ac12", "exp1ac3"...): Skirmish
/// doesn't list those.
pub use ta_data::map::campaign_stem;
