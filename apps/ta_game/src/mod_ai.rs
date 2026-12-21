//! Computer players that mods bring (`[[computer_player]]` in a mod's `mod.toml`, a WebAssembly
//! module of the computer players' contract in the mod's `ai/` folder: docs/MODDING.md, "Computer
//! players of a mod's own"): those the game offers for the computer seats of skirmishes and
//! multiplayer battles, the words and controls that choose them and their options, and their
//! modules started as a battle starts, TA Reborn's own standing in, at the seat's difficulty, for
//! one that cannot start or stops (on every computer of the battle alike).

use egui::RichText;
use std::sync::Arc;

use ta_ai_host::{AiFiles, Computer, Failure};
use ta_ui::i18n::{t, td, tf};
use ta_ui::widgets as w;
use ta_vfs::mods::{ComputerPlayer, ModInfo};

use crate::setup::{Assets, ModComputer};
use crate::theme::*;

/// Whether the game shows what computer players made as mods draw for their makers, and how they
/// are doing (`TA_AI_DEBUG=1`: `hud/ai_marks.rs`, [`crate::game::Game::debugged`]).
pub fn debugging() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("TA_AI_DEBUG").is_ok_and(|v| v == "1"))
}

/// A mod's computer player the game offers: complete ([`ComputerPlayer::complete`]), its module
/// among its mod's own files.
#[derive(Clone, Debug)]
pub struct Offered {
    pub mod_id: String,
    /// The mod's name, as its manifest gives it (shown through `td`).
    pub mod_name: String,
    pub player: ComputerPlayer,
}

impl Offered {
    /// A seat for it: its options at their defaults, without a bonus.
    pub fn seat(&self) -> ModComputer {
        ModComputer { mod_id: self.mod_id.clone(), id: self.player.id.clone(), name: ModComputer::cut(&self.player.name), options: self.player.defaults(), bonus: ta_sim::AiBonus::Off }
    }

    /// Whether `m` names it.
    pub fn is(&self, m: &ModComputer) -> bool {
        m.mod_id == self.mod_id && m.id == self.player.id
    }

    /// Its name, as the seats show it (the mod's translation).
    pub fn name(&self) -> String {
        td(&self.player.name).to_string()
    }

    /// What is said of it under the pointer: what it plays like, and the mod it comes with.
    pub fn hint(&self) -> String {
        let from = tf("A computer player of the mod {name}.", &[("name", &td(&self.mod_name))]);
        if self.player.description.trim().is_empty() { from } else { format!("{}\n\n{from}", td(&self.player.description)) }
    }
}

/// The computer players the mods `mods` bring that the game may offer, in load order: complete,
/// their modules among their mods' own files in `vfs` (each mod's layer named by its id, as the
/// game mounts them; `seated_only[i]`, whether mod i counts only where seated: its files whole,
/// [`module_of`]). Of two of one id in a mod, the first.
pub fn offered(mods: &[ModInfo], seated_only: &[bool], vfs: &ta_vfs::Vfs) -> Vec<Offered> {
    let mut out: Vec<Offered> = Vec::new();
    for (m, &only) in mods.iter().zip(seated_only.iter().chain(std::iter::repeat(&false))) {
        for player in &m.manifest.computer_players {
            let Some(path) = player.module_path().filter(|_| player.complete()) else {
                log::info!("{}: the computer player {:?} is not offered: its id, module or options are not as the game needs them (the mod's check says what)", m.manifest.id, player.id);
                continue;
            };
            let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
            let listed = if only { vfs.layer_list_whole(&m.manifest.id, dir, Some("wasm")) } else { vfs.layer_list(&m.manifest.id, dir, Some("wasm")) };
            if !listed.contains(&path) {
                log::info!("{}: the computer player {:?} is not offered: its module {path} is not among the mod's files", m.manifest.id, player.id);
                continue;
            }
            // (A mod's id longer than a seat may carry: none is, by the rule ids are made by.)
            if out.iter().any(|o| o.mod_id == m.manifest.id && o.player.id == player.id) || m.manifest.id.len() > ModComputer::TEXT_MAX {
                continue;
            }
            out.push(Offered { mod_id: m.manifest.id.clone(), mod_name: m.manifest.name.clone(), player: player.clone() });
        }
    }
    out
}

/// The computer players the mods in play bring that the game offers (read once).
pub fn on_offer(assets: &Assets) -> &[Offered] {
    assets.mods.computer_players(&assets.vfs)
}

/// The name of the choice `choice` of `player`'s option `option`, as the seats show it: the mod's
/// (translated), or the id itself where the mod has no such choice.
fn choice_name(player: Option<&ComputerPlayer>, option: &str, choice: &str) -> String {
    player.and_then(|p| p.options.iter().find(|o| o.id == option)).and_then(|o| o.choices.iter().find(|c| c.id == choice))
        .map_or_else(|| choice.to_string(), |c| td(&c.name).to_string())
}

/// What is said under a mod's computer player's name in a seat: the choices made for its options,
/// then its bonus where it has one ("HARD · ZONES · +50%"); `player` is its manifest's, when the
/// mods in play have it.
pub fn words(m: &ModComputer, player: Option<&ComputerPlayer>) -> String {
    let mut parts: Vec<String> = m.options.iter().map(|(option, choice)| choice_name(player, option, choice).to_uppercase()).collect();
    if m.bonus.any() {
        parts.push(t(crate::setup::bonus_name(m.bonus)).to_string());
    }
    parts.join(" · ")
}

/// A mod's computer player's level as the interface shows it, its bonus after its name where it
/// has one: "TA42", "TA42 +50%" ([`crate::setup::level_words`]'s for TA Reborn's own).
pub fn level_words(m: &ModComputer, bonus: ta_sim::AiBonus) -> String {
    let name = td(&m.name);
    if bonus.any() { tf("{level} {bonus}", &[("level", &name), ("bonus", &t(crate::setup::bonus_name(bonus)))]) } else { name.to_string() }
}

/// The drop-downs choosing a mod's computer player's options, each after its name (what the
/// option means and what each choice does under the pointer), wrapping where they do not fit;
/// true when a choice changed. (The lobby's seats, where TA Reborn's own have their difficulty
/// and persona; the skirmish's lay out [`options_row`] with the bonus after it.) `options` is
/// made whole first ([`ComputerPlayer::settle`]).
pub fn options_choice(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug + Copy, player: &ComputerPlayer, options: &mut Vec<(String, String)>) -> bool {
    ui.horizontal_wrapped(|ui| options_row(ui, id, player, options)).inner
}

/// [`options_choice`]'s names and drop-downs, laid out in a wrapping row of the caller's: each
/// name and its drop-down go on to the next line together where what is left of this one does
/// not hold them, the name never broken (cut short where even a line of its own would not hold
/// it); true when a choice changed.
pub fn options_row(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug + Copy, player: &ComputerPlayer, options: &mut Vec<(String, String)>) -> bool {
    let settled = player.settle(options);
    let mut changed = settled != *options;
    *options = settled;
    for option in &player.options {
        let Some(at) = options.iter().position(|(o, _)| *o == option.id) else { continue };
        let chosen = options[at].1.clone();
        let shown = choice_name(Some(player), &option.id, &chosen);
        let names: Vec<String> = option.choices.iter().map(|c| td(&c.name).to_string()).collect();
        let width = w::combo_width(ui, names.iter().cloned(), 72.0);
        let gap = ui.spacing().item_spacing.x;
        let label = RichText::new(td(&option.name).to_uppercase()).font(strong(11.5)).color(STEEL).extra_letter_spacing(ta_ui::i18n::tracking(1.2));
        let label = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Truncate), (ui.max_rect().width() - gap - width).max(48.0), egui::TextStyle::Body);
        room_for(ui, label.size().x + gap + width);
        let cut = label.elided;
        let caption = ui.add(egui::Label::new(label));
        let combo = egui::ComboBox::from_id_salt((id, "mod_option", at)).selected_text(shown).width(width).show_ui(ui, |ui| {
            for (choice, name) in option.choices.iter().zip(&names) {
                if ui.selectable_label(choice.id == chosen, name).clicked() && choice.id != chosen {
                    options[at].1 = choice.id.clone();
                    changed = true;
                }
            }
        });
        // (What the option means under the pointer, after its whole name where it was cut short.)
        let name = if cut { td(&option.name).to_string() } else { String::new() };
        let hint = [name, td(&option.description).trim().to_string()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
        if !hint.is_empty() {
            caption.on_hover_text(&hint);
            combo.response.on_hover_text(hint);
        }
    }
    changed
}

/// In a wrapping row, before what is `width` wide and kept together: on to the next line where
/// what is left of this one does not hold it. (egui's drop-downs do not wrap on their own: they
/// run on past the row's edge, and a seat's card grows with them.)
pub fn room_for(ui: &mut egui::Ui, width: f32) {
    if ui.available_size_before_wrap().x < width && ui.cursor().min.x > ui.max_rect().min.x + 1.0 {
        ui.end_row();
    }
}

/// What the players are told when the mod's computer player playing `player` (as the battle
/// names them: "TA42 AI") stops, or cannot start.
pub fn stopped_words(player: &str, failure: &Failure) -> String {
    let why = match failure {
        // (Never there: the mods in play have it not.)
        Failure::Missing => return tf("{player} could not start: its mod is turned off, not installed, or no longer has it. Reborn AI plays in its place.", &[("player", &player)]),
        Failure::Load(_) => t("its module is not one the game can run"),
        Failure::Start(_) => t("it could not start"),
        Failure::OutOfFuel => t("it thought for too long"),
        Failure::OverWork => t("it asked the game for too much"),
        Failure::OverMemory => t("it wanted too much memory"),
        Failure::TooDeep => t("it nested its calls too deep"),
        Failure::NoSuch(_) => t("it named something the battle does not have"),
        Failure::BadOrders(_) => t("it gave orders it may not give"),
        Failure::Trap(_) => t("it broke down"),
    };
    tf("{player} stopped: {why}. Reborn AI plays on in its place.", &[("player", &player), ("why", &why)])
}

/// The files under `ai/` the battle `setup`'s computer players made as mods may read: the game's
/// files as they are mounted (the install, TA Reborn's own, the mods in play), but those of the
/// mods that count only where seated that it does not seat, theirs beneath the others'
/// (`ta_vfs::mods::BattleAiFiles`), listed now with their sizes and read as its first module
/// starts, kept for the battle. Every computer of a multiplayer battle has the same: its check of
/// the game's files covers them, and the lobby's of the mods it seats.
pub fn ai_files(assets: &Assets, setup: &crate::setup::GameSetup) -> Arc<AiFiles> {
    let seated = setup.seated_mods().into_iter().map(String::from).collect();
    let battle = ta_vfs::mods::BattleAiFiles::new(&assets.vfs, &assets.mods.seated_only(), &seated);
    let read = assets.vfs.clone();
    AiFiles::new(battle.listed.clone(), move |path| battle.read(&read, path))
}

/// The module at `path` of the mod `id`, as the game mounts it: from its own files, and for a mod
/// that counts only where seated (`seat_only`), whatever a mod after it replaces `ai/` with (its
/// files are not the game's data, and a lobby checks them seat by seat: the module every computer
/// of a battle starts, whichever order its mods are on in).
pub fn module_of(vfs: &ta_vfs::Vfs, id: &str, path: &str, seat_only: bool) -> ta_vfs::Result<Vec<u8>> {
    if seat_only { vfs.read_layer_whole(id, path) } else { vfs.read_layer(id, path) }
}

/// Player `player`'s mod's computer player `m`, as the battle starts on `sim`: its module from its
/// mod's own files, given the choices made for its options (each of its options, in its order) and
/// the battle's `files`; TA Reborn's own in its place when it cannot be (at the seat's difficulty:
/// `ta_ai_host::stand_in_difficulty`), and why (its mod not in play or without it, its module
/// missing or no component of the contract, its start refused): the same on every computer of a
/// battle, which plays with the same mods.
pub fn start(assets: &Assets, m: &ModComputer, player: u8, files: &Arc<AiFiles>, sim: &ta_sim::Sim) -> (Computer, Result<(), Failure>) {
    let stand_in = || Computer::BuiltIn(ta_ai::SkirmishAi::new(player, sim, ta_ai_host::stand_in_difficulty(&m.options)));
    let Some((info, own)) = m.find(assets.mods.mods()) else {
        log::warn!("player {player}'s computer player {}/{} is not among the mods in play: TA Reborn's own plays in its place", m.mod_id, m.id);
        return (stand_in(), Err(Failure::Missing));
    };
    let Some(path) = own.module_path() else { return (stand_in(), Err(Failure::Load("no module".into()))) };
    let bytes = match module_of(&assets.vfs, &info.manifest.id, &path, assets.mods.counts_only_where_seated(&info.manifest.id)) {
        Ok(bytes) => bytes,
        Err(e) => {
            log::warn!("player {player}'s computer player {}/{}: {path}: {e}; TA Reborn's own plays in its place", m.mod_id, m.id);
            return (stand_in(), Err(Failure::Load(format!("{path}: {e}"))));
        }
    };
    let options = own.settle(&m.options);
    let engine = ta_ai_host::Engine::shared();
    let started = std::time::Instant::now();
    let (computer, failure) = Computer::module(engine, &bytes, player, &options, files, sim);
    match failure {
        None => {
            log::info!("player {player}'s computer player: {} of {} ({path}, {:?}, {options:?}), started in {:.0} ms", m.id, m.mod_id, engine.backend(), started.elapsed().as_secs_f64() * 1000.0);
            (computer, Ok(()))
        }
        Some(f) => (computer, Err(f)),
    }
}

/// A mod's computer player's voice, as its manifest gives it: its lines, each one's words in
/// English by its key (the mod's `lang/` translate them), and whether it follows its allies'
/// signals (the game greets its allies for it then, and tells them how to signal it, as it does for
/// its own). The game's own computer players have none: they follow signals, and their words are
/// the game's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Voice {
    pub lines: std::collections::BTreeMap<String, String>,
    pub follows_signals: bool,
}

impl Voice {
    pub fn of(player: &ComputerPlayer) -> Voice {
        Voice { lines: player.lines.clone(), follows_signals: player.follows_signals }
    }
}

/// The voice of the mod's computer player `m`, when the mods in play have it.
pub fn voice(assets: &Assets, m: &ModComputer) -> Option<Voice> {
    m.find(assets.mods.mods()).map(|(_, own)| Voice::of(own))
}

/// Whether this computer's player hears what player `from`'s computer player said to `to`: `me` the
/// local player (none for someone watching, who hears whatever reaches anyone), `allied` whether
/// two players are allies, `enemies_heard` whether enemies are heard speaking to everyone (the
/// ENEMY TRANSMISSIONS setting). Said to one ally, only that ally hears it (and someone watching);
/// said to a player who is no ally, nobody.
pub fn hears(to: ta_ai_api::Audience, from: u8, me: Option<u8>, allied: impl Fn(u8, u8) -> bool, enemies_heard: bool) -> bool {
    use ta_ai_api::Audience;
    match (to, me) {
        (Audience::Ally(p), None) => p != from && allied(p, from),
        (Audience::Ally(p), Some(me)) => p == me && me != from && allied(me, from),
        (Audience::Allies, None) | (Audience::Everyone, None) => true,
        (Audience::Allies, Some(me)) => me != from && allied(me, from),
        (Audience::Everyone, Some(me)) => me != from && (allied(me, from) || enemies_heard),
    }
}

/// A line's words with their blanks (`{name}`) filled by `blanks`' words; a blank not given, or
/// braces that make none, left as written; at most [`ComputerPlayer::LINE_MAX`] characters, the
/// rest cut.
pub fn fill(words: &str, blanks: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut rest = words;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let given = after.find('}').map(|j| &after[..j]).filter(|name| ta_ai_api::voice::is_key(name, ta_ai_api::voice::BLANK_NAME_MAX)).and_then(|name| blanks.iter().find(|(n, _)| n == name));
        match given {
            Some((name, value)) => {
                out.push_str(value);
                rest = &after[name.len() + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    let out = out.trim();
    match out.char_indices().nth(ComputerPlayer::LINE_MAX) {
        Some((at, _)) => format!("{}…", out[..at].trim_end()),
        None => out.to_string(),
    }
}

#[cfg(test)]
mod stand_in_tests {
    use super::*;

    /// A battle of two on an empty map, and the game's data without the install (none of it is
    /// needed: no module runs).
    fn battle() -> (Assets, ta_sim::Sim) {
        let vfs = Arc::new(ta_vfs::Vfs::new());
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let compatibility = ta_data::Compatibility::load(&vfs);
        let assets = Assets { vfs, data: data.clone(), types: types.clone(), maps: Vec::new(), selectable_maps: Vec::new(), campaigns: Vec::new(), data_hash: compatibility.global(), compatibility, mods: Default::default() };
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![0; 64 * 64], features: vec![ta_formats::tnt::FEATURE_NONE; 64 * 64], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players: Vec<_> = ["ARM", "CORE"].iter().zip(0u8..).map(|(side, i)| ta_sim::PlayerSetup { side: side.to_string(), color: i, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::ZERO, energy: ta_sim::Fx::ZERO, ai: true }).collect();
        let sim = ta_sim::Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7);
        (assets, sim)
    }

    /// A seat whose computer player's mod is not in play (turned off since the skirmish was set up,
    /// a saved game opened without it): TA Reborn's own plays it at the seat's difficulty, and the
    /// players are told why in so many words.
    #[test]
    fn a_seat_whose_mod_is_not_in_play_is_played_at_its_difficulty_and_told_so() {
        let (assets, sim) = battle();
        let seat = |difficulty: &str| ModComputer {
            mod_id: "ta42".into(),
            id: "ta42".into(),
            name: "TA42 AI".into(),
            options: vec![("difficulty".into(), difficulty.into()), ("style".into(), "naval".into())],
            bonus: ta_sim::AiBonus::Off,
        };
        for (chosen, plays) in [("hard", ta_ai::Difficulty::Hard), ("easy", ta_ai::Difficulty::Easy), ("normal", ta_ai::Difficulty::Normal)] {
            let (mut computer, started) = start(&assets, &seat(chosen), 1, &AiFiles::none(), &sim);
            assert_eq!(started, Err(Failure::Missing));
            assert_eq!(computer.built_in().map(|ai| ai.difficulty), Some(plays), "{chosen}");
        }
        let words = stopped_words("TA42 AI", &Failure::Missing);
        assert_eq!(words, "TA42 AI could not start: its mod is turned off, not installed, or no longer has it. Reborn AI plays in its place.");
        let words = stopped_words("TA42 AI", &Failure::OutOfFuel);
        assert_eq!(words, "TA42 AI stopped: it thought for too long. Reborn AI plays on in its place.");
    }
}

#[cfg(test)]
mod voice_tests {
    use super::*;
    use ta_ai_api::Audience;

    #[test]
    fn a_line_is_heard_by_whom_it_is_said_to() {
        // (Players 0 and 1 allies, 2 their enemy; 1 speaks.)
        let allied = |a: u8, b: u8| a == b || (a < 2 && b < 2);
        let heard = |to: Audience, me: Option<u8>, enemies: bool| hears(to, 1, me, allied, enemies);
        assert!(heard(Audience::Ally(0), Some(0), false) && heard(Audience::Ally(0), None, false));
        assert!(!heard(Audience::Ally(0), Some(2), true), "said to another");
        assert!(!heard(Audience::Ally(2), Some(2), true) && !heard(Audience::Ally(2), None, true), "said to an enemy: nobody");
        assert!(!heard(Audience::Ally(1), None, true), "said to itself: nobody");
        assert!(heard(Audience::Allies, Some(0), false) && heard(Audience::Allies, None, false) && !heard(Audience::Allies, Some(2), true));
        assert!(heard(Audience::Everyone, Some(0), false), "an ally, whatever the setting");
        assert!(heard(Audience::Everyone, Some(2), true) && !heard(Audience::Everyone, Some(2), false), "an enemy, as the setting says");
        assert!(heard(Audience::Everyone, None, false));
        assert!(!hears(Audience::Everyone, 0, Some(0), allied, true), "the player's own computer player is the player");
    }

    #[test]
    fn a_lines_blanks_are_filled_and_it_is_cut_to_what_the_chat_shows() {
        let blanks = [("n".to_string(), "12".to_string()), ("who".to_string(), "{n} Zed".to_string())];
        assert_eq!(fill(" Wave {n}, {who}: {n}! ", &blanks), "Wave 12, {n} Zed: 12!");
        assert_eq!(fill("{missing} {n {n}} {} {a b}", &blanks), "{missing} {n 12} {} {a b}");
        assert_eq!(fill("{", &blanks), "{");
        let long = "é".repeat(ComputerPlayer::LINE_MAX + 5);
        let cut = fill(&long, &[]);
        assert_eq!(cut.chars().count(), ComputerPlayer::LINE_MAX + 1);
        assert!(cut.ends_with("é…"));
        assert_eq!(fill(&"é".repeat(ComputerPlayer::LINE_MAX), &[]).chars().count(), ComputerPlayer::LINE_MAX);
    }
}
