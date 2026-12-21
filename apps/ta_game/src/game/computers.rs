//! The battle's computer players: the game's own, or one made as a mod (`ta_ai_host`): a mod's
//! own, chosen for its seat (`crate::mod_ai`), or any module, behind a developer's switch.
//!
//! `TA_AI_MODULE=<file.wasm>[:k=v,k=v]` makes every computer player of a battle (or those
//! `TA_AI_MODULE_PLAYERS=1,2` names) the module: a component of the contract (`sdk/wit`; the
//! kit's `sdk/README.md`). Its options are those after the colon, with the slot's difficulty and
//! persona (`difficulty`, `persona`) unless they name their own: the starter kit plays as the
//! slot says. A module that cannot start, or stops, leaves its place to the game's own (at the
//! difficulty its options name: the slot's, unless they name their own) from the tick it stopped,
//! on every computer alike; the log says why. A module in a mod's
//! folder (`<mod>/ai/<name>.wasm`) speaks with the voice its `mod.toml` gives it. Every computer of a
//! multiplayer battle must set the switch alike (the battle's record does not say a module
//! played), and the battle's copies (its highlights, the benchmark's) go on without the module.

use std::path::PathBuf;
use std::sync::Arc;

use ta_ai::{Difficulty, Persona, SkirmishAi};
use ta_ai_host::{AiFiles, Computer, Engine};
use ta_sim::Sim;

/// The switch as set.
pub(super) struct ModuleSwitch {
    path: PathBuf,
    bytes: Vec<u8>,
    options: Vec<(String, String)>,
    /// The players it plays (none named: every computer player).
    players: Option<Vec<u8>>,
}

impl ModuleSwitch {
    /// The switch, if it is set and its module reads.
    pub(super) fn from_env() -> Option<ModuleSwitch> {
        let spec = std::env::var("TA_AI_MODULE").ok().filter(|s| !s.trim().is_empty())?;
        let (path, options) = split(spec.trim());
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                log::warn!("TA_AI_MODULE: {}: {e}; the game's own computer players play", path.display());
                return None;
            }
        };
        let players = std::env::var("TA_AI_MODULE_PLAYERS").ok().map(|v| v.split(',').filter_map(|p| p.trim().parse().ok()).collect());
        Some(ModuleSwitch { path, bytes, options, players })
    }

    /// Whether it plays `player`.
    pub(super) fn plays(&self, player: u8) -> bool {
        self.players.as_ref().is_none_or(|p| p.contains(&player))
    }

    /// The voice of its module, as the manifest of the mod it is in gives it (`<mod>/ai/<name>.wasm`:
    /// `<mod>/mod.toml`'s computer player of that module); none when it is in none, and it follows
    /// signals as the game's own it stands for.
    pub(super) fn voice(&self) -> Option<crate::mod_ai::Voice> {
        let ai = self.path.parent()?;
        if !ai.file_name()?.to_str()?.eq_ignore_ascii_case("ai") {
            return None;
        }
        let info = ta_vfs::mods::read_mod(ai.parent()?).ok()??;
        let module = format!("ai/{}", self.path.file_name()?.to_str()?.to_lowercase());
        let player = info.manifest.computer_players.iter().find(|p| p.module_path().as_deref() == Some(module.as_str()))?;
        log::info!("TA_AI_MODULE: the voice of {} in {} ({} lines)", player.id, info.manifest.id, player.lines.len());
        Some(crate::mod_ai::Voice::of(player))
    }

    /// Player `player`'s computer player (the slot's difficulty and persona): the module, when
    /// the switch names the player, else the game's own.
    pub(super) fn computer(switch: Option<&ModuleSwitch>, player: u8, sim: &Sim, files: &Arc<AiFiles>, difficulty: Difficulty, persona: Persona) -> Computer {
        let Some(switch) = switch.filter(|s| s.plays(player)) else {
            return Computer::BuiltIn(SkirmishAi::with_persona(player, sim, difficulty, persona));
        };
        let mut options = switch.options.clone();
        for (key, value) in [("difficulty", word(&difficulty)), ("persona", word(&persona))] {
            if !options.iter().any(|(k, _)| k == key) {
                options.push((key.into(), value));
            }
        }
        let engine = Engine::shared();
        let t0 = std::time::Instant::now();
        let (computer, failure) = Computer::module(engine, &switch.bytes, player, &options, files, sim);
        if failure.is_none() {
            log::info!("player {player}'s computer player: {} ({:?}, {options:?}), started in {:.0} ms", switch.path.display(), engine.backend(), t0.elapsed().as_secs_f64() * 1000.0);
        }
        computer
    }
}

/// A value's name as an option takes it (`Hard`: `hard`).
fn word(v: &dyn std::fmt::Debug) -> String {
    format!("{v:?}").to_lowercase()
}

/// The module's path and its options: `<file.wasm>[:k=v,k=v]` (a drive's colon is the path's).
fn split(spec: &str) -> (PathBuf, Vec<(String, String)>) {
    if let Some((path, tail)) = spec.rsplit_once(':')
        && tail.contains('=')
        && path.len() > 1
    {
        let options = tail.split(',').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, _)| !k.is_empty()).collect();
        return (PathBuf::from(path), options);
    }
    (PathBuf::from(spec), Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_reads_a_path_and_its_options() {
        assert_eq!(split(r"C:\mods\ai.wasm"), (PathBuf::from(r"C:\mods\ai.wasm"), Vec::new()));
        assert_eq!(split("ai.wasm"), (PathBuf::from("ai.wasm"), Vec::new()));
        let kv = |k: &str, v: &str| (k.to_string(), v.to_string());
        assert_eq!(split(r"C:\mods\ai.wasm:difficulty=hard, persona=rush"), (PathBuf::from(r"C:\mods\ai.wasm"), vec![kv("difficulty", "hard"), kv("persona", "rush")]));
        assert_eq!(split("/home/me/ai.wasm:wave=4"), (PathBuf::from("/home/me/ai.wasm"), vec![kv("wave", "4")]));
        assert_eq!(word(&Difficulty::Hard), "hard");
        assert_eq!(word(&Persona::Naval), "naval");
    }
}
