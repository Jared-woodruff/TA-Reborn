//! The checks of the computer players a mod brings (`[[computer_player]]` in its `mod.toml`;
//! docs/MODDING.md, "Computer players of a mod's own"): what the game would not offer, and why (an
//! id it cannot use, two of one id, a module that is not one of the mod's files in its `ai`
//! folder, or larger than the game runs, or no component of the computer players' contract;
//! options it cannot offer), and what it reads otherwise than written (a default that is none of
//! its option's choices). A module's form is checked here ([`inspect`]): that it is WebAssembly
//! the game's engine runs, and imports and exports what the contract has. The engine compiles it
//! as a battle starts (TA Reborn's own computer player standing in for one that cannot start), and
//! `ta-tools ai build` and `ta-tools soak --ai` run it.

use ta_ai_api::voice::{BLANK_NAME_MAX, BLANKS_MAX, KEY_MAX, blanks, is_key};
use ta_vfs::Vfs;
use ta_vfs::mods::{ComputerPlayer, ModManifest};
use wasmparser::{ComponentExternalKind, ComponentTypeRef, Parser, Payload, TypeBounds, Validator, WasmFeatures};

use crate::validation::{EngineUse, Issue, Own, Report, Severity, Support};
use crate::words::{Fill, Words, en, enf};

/// The contract's package, as a component's imports name its interfaces
/// (`ta-reborn:computer-player/battle@1.2.0`), and the version of it this TA Reborn runs: it runs
/// modules made for that version and every earlier one of the same major version ([`runs`]).
pub const CONTRACT: &str = "ta-reborn:computer-player";
pub const CONTRACT_VERSION: &str = ta_ai_api::CONTRACT_VERSION;
/// The contract's interfaces a computer player may import (none it does not use), and the
/// functions it exports.
pub const INTERFACES: [&str; 8] = ["battle", "queries", "allowances", "files", "debug", "voice", "log", "types"];
pub const EXPORTS: [&str; 2] = ["init", "think"];
/// The longest name a battle's seat carries, in bytes (`ta_net::MOD_AI_TEXT_MAX`): a longer one is
/// cut there.
pub const NAME_MAX: usize = 256;

/// What is wrong with a module, as [`inspect`] finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Not WebAssembly.
    NotWasm,
    /// A WebAssembly module as a compiler leaves it, not a component.
    Module,
    /// WebAssembly the game's engine does not run (the validator's words).
    Invalid(String),
    /// It imports something the contract does not have (its name).
    Imports(String),
    /// It was made for another version of the contract (that version).
    Version(String),
    /// It does not export one of the contract's functions (its name).
    Exports(&'static str),
    /// A core module of it has a start function, which would run as it is instantiated: the game
    /// runs a computer player's code from its `init` on (`ta_ai_host`'s `stack::NO_START`).
    Start,
}

/// The WebAssembly the game's engine runs (`ta_ai_host`'s, wasmtime as the game builds it):
/// WebAssembly 3.0 without garbage collection, exceptions, threads, relaxed SIMD or 64-bit
/// memories, and the component model without its asynchronous parts.
pub fn features() -> WasmFeatures {
    let mut features = WasmFeatures::WASM3;
    features.remove(WasmFeatures::GC_TYPES | WasmFeatures::EXCEPTIONS | WasmFeatures::THREADS | WasmFeatures::RELAXED_SIMD | WasmFeatures::MEMORY64);
    features.insert(WasmFeatures::COMPONENT_MODEL);
    features.remove(WasmFeatures::CM_ASYNC);
    features
}

/// Whether `bytes` are a component of the computer players' contract: WebAssembly the game's
/// engine runs, a component, importing none but the contract's interfaces of this version, and
/// exporting its functions. (Its functions' types are the engine's to check, as it starts it.)
pub fn inspect(bytes: &[u8]) -> Result<(), Problem> {
    if bytes.len() < 8 || !bytes.starts_with(b"\0asm") {
        return Err(Problem::NotWasm);
    }
    if bytes[4..8] == [1, 0, 0, 0] {
        return Err(Problem::Module);
    }
    Validator::new_with_features(features()).validate_all(bytes).map_err(|e| Problem::Invalid(e.to_string()))?;
    // (The component's own imports and exports: those of the modules and components inside it
    // are theirs.)
    let mut depth = 0usize;
    let mut exports: Vec<&str> = Vec::new();
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(|e| Problem::Invalid(e.to_string()))? {
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::StartSection { .. } => return Err(Problem::Start),
            Payload::End(_) => depth = depth.saturating_sub(1),
            Payload::ComponentImportSection(reader) if depth == 0 => {
                for import in reader {
                    let import = import.map_err(|e| Problem::Invalid(e.to_string()))?;
                    // (A type the world takes from the contract by its name, as its `use
                    // types.{setup, command}` imports it: an alias, which does nothing.)
                    if matches!(import.ty, ComponentTypeRef::Type(TypeBounds::Eq(_))) {
                        continue;
                    }
                    let name = import.name.name;
                    let (interface, version) = name.strip_prefix(CONTRACT).and_then(|rest| rest.strip_prefix('/')).and_then(|rest| rest.split_once('@')).ok_or_else(|| Problem::Imports(name.to_string()))?;
                    if !INTERFACES.contains(&interface) {
                        return Err(Problem::Imports(name.to_string()));
                    }
                    if !runs(version) {
                        return Err(Problem::Version(version.to_string()));
                    }
                }
            }
            Payload::ComponentExportSection(reader) if depth == 0 => {
                for export in reader {
                    let export = export.map_err(|e| Problem::Invalid(e.to_string()))?;
                    if export.kind == ComponentExternalKind::Func {
                        exports.push(export.name.name);
                    }
                }
            }
            _ => {}
        }
    }
    match EXPORTS.into_iter().find(|wanted| !exports.contains(wanted)) {
        Some(missing) => Err(Problem::Exports(missing)),
        None => Ok(()),
    }
}

/// Whether this TA Reborn runs a module made for version `version` of the contract: one of the
/// same major version as its own ([`CONTRACT_VERSION`]), and no later (a later one may call what
/// this one does not have; an earlier one calls only what this one has too, a later version adding
/// to what an earlier has and changing none of it). The engine's linker gives a module's imports
/// of an earlier version this one's, as semantic versioning has it.
pub fn runs(version: &str) -> bool {
    fn parts(v: &str) -> Option<(u64, u64, u64)> {
        let mut it = v.split('.').map(|p| p.parse::<u64>().ok());
        let parts = (it.next()??, it.next()??, it.next()??);
        it.next().is_none().then_some(parts)
    }
    match (parts(version), parts(CONTRACT_VERSION)) {
        (Some(theirs), Some(ours)) => theirs.0 == ours.0 && theirs.0 > 0 && theirs <= ours,
        _ => false,
    }
}

/// What a finding says of `problem`, `path`'s, and what to do about it.
pub fn problem_words(path: &str, problem: &Problem) -> (Words, &'static str) {
    let at = || Fill::name(path);
    match problem {
        Problem::NotWasm => (enf("{path} is not WebAssembly: the game cannot run it.", [("path", at())]),
            en("Build it with ta-tools ai build, which writes the module into the mod's ai folder.")),
        Problem::Module => (enf("{path} is a WebAssembly module as the compiler leaves it, not a component of the computer players' contract: the game cannot run it.", [("path", at())]),
            en("Build it with ta-tools ai build, which makes the component, or make it one with wit-component.")),
        Problem::Invalid(why) => (enf("{path} is WebAssembly the game's engine does not run: {why}.", [("path", at()), ("why", Fill::name(why.as_str()))]),
            en("Build it for wasm32-unknown-unknown without threads, relaxed SIMD or 64-bit memories (ta-tools ai build does).")),
        Problem::Imports(name) => (enf("{path} imports {name}, which the computer players' contract does not have: the game cannot start it.", [("path", at()), ("name", Fill::name(name.as_str()))]),
            en("Build it against the contract alone (the kit's wit folder), without WASI or any other import.")),
        Problem::Version(version) => (enf("{path} was made for version {version} of the computer players' contract; this TA Reborn runs version {ours}.", [("path", at()), ("version", Fill::name(version.as_str())), ("ours", Fill::name(CONTRACT_VERSION))]),
            en("Build it against the kit of this TA Reborn's version, or update TA Reborn.")),
        Problem::Exports(name) => (enf("{path} does not export the contract's function {name}: the game cannot start it.", [("path", at()), ("name", Fill::name(*name))]),
            en("Export the computer player with the kit's export_computer_player! macro.")),
        Problem::Start => (enf("{path} has a start function, which would run as it is instantiated: the game runs a computer player's code from its init on, and cannot start it.", [("path", at())]),
            en("Take the start function out (do that work in init); ta-tools ai build makes modules without one.")),
    }
}

/// The findings on the computer players `manifest` names, on `layer` (`mod:<id>`), their modules
/// read from `vfs` (the game with the mod mounted) as the mod's own files; and what the report
/// tells of them: the mod's computer players under how TA Reborn plays what the mod uses, and the
/// mod no longer one with nothing to check where it is one of them.
pub fn check(report: &mut Report, manifest: &ModManifest, layer: &str, vfs: &Vfs) {
    let players = &manifest.computer_players;
    let mut issues = Vec::new();
    let mut find = |severity: Severity, code: &str, path: &str, words: Words, suggestion: &'static str| {
        issues.push(Issue { severity, code: code.into(), path: path.into(), layer: layer.into(), message: words.english(), words, suggestion: suggestion.into(), ..Issue::default() });
    };
    let mut ids: Vec<&str> = Vec::new();
    let mut modules: Vec<String> = Vec::new();
    for (i, player) in players.iter().enumerate() {
        let shown = if player.id.trim().is_empty() { format!("#{}", i + 1) } else { player.id.clone() };
        let id = || Fill::name(shown.as_str());
        if !ComputerPlayer::valid_id(&player.id) {
            find(Severity::Error, "computer_player.id", "mod.toml", enf("mod.toml's computer player {id} has an id the game cannot use: it is not offered.", [("id", id())]),
                en("Give it an id of 1 to 32 letters (a to z), digits, hyphens and underscores, one no other computer player of the mod has: battles' records name it by it."));
        } else if ids.contains(&player.id.as_str()) {
            find(Severity::Error, "computer_player.duplicate", "mod.toml", enf("mod.toml names two computer players {id}: the second is not offered.", [("id", id())]),
                en("Give each computer player an id of its own."));
        }
        ids.push(&player.id);
        if player.name.len() > NAME_MAX {
            find(Severity::Info, "computer_player.long_name", "mod.toml", enf("The computer player {id}'s name is longer than a battle's seat carries ({most} bytes): the seats show it cut there.", [("id", id()), ("most", Fill::number(NAME_MAX))]),
                en("Give it a shorter name, and say more in its description."));
        }
        match player.module_path() {
            None => find(Severity::Error, "computer_player.module_place", "mod.toml",
                enf("The computer player {id}'s module, {module}, is not a .wasm file of the mod's ai folder: it is not offered.", [("id", id()), ("module", Fill::name(player.module.as_str()))]),
                en("Put its module in the mod's ai folder and name it from the mod's folder: module = \"ai/<name>.wasm\".")),
            Some(path) => {
                modules.push(path.clone());
                match vfs.read_layer(layer, &path) {
                    Err(_) => find(Severity::Error, "computer_player.module_missing", "mod.toml",
                        enf("The computer player {id}'s module, {path}, is not among the mod's files: it is not offered.", [("id", id()), ("path", Fill::name(path.as_str()))]),
                        en("Build it into the mod's ai folder (ta-tools ai build), or correct its path in mod.toml.")),
                    Ok(bytes) if bytes.len() as u64 > ComputerPlayer::MODULE_MAX => find(Severity::Error, "computer_player.module_too_large", &path,
                        enf("{path} weighs {size}: the game runs modules of up to {most} only.", [("path", Fill::name(path.as_str())), ("size", Fill::name(megabytes(bytes.len() as u64))), ("most", Fill::name(megabytes(ComputerPlayer::MODULE_MAX)))]),
                        en("Build it for release (ta-tools ai build does), and leave out what it does not need.")),
                    Ok(bytes) => {
                        if let Err(problem) = inspect(&bytes) {
                            let (words, suggestion) = problem_words(&path, &problem);
                            find(Severity::Error, "computer_player.module", &path, words, suggestion);
                        }
                    }
                }
            }
        }
        if player.options.len() > ComputerPlayer::OPTIONS_MAX {
            find(Severity::Error, "computer_player.options", "mod.toml", enf("The computer player {id} has {n} options: the game offers computer players of up to {most} only.", [("id", id()), ("n", Fill::number(player.options.len())), ("most", Fill::number(ComputerPlayer::OPTIONS_MAX))]),
                en("Give it fewer options: one with more choices can stand for two."));
        }
        let mut options: Vec<&str> = Vec::new();
        for option in &player.options {
            let named = || Fill::name(if option.id.trim().is_empty() { "\"\"" } else { option.id.as_str() });
            if !ComputerPlayer::valid_id(&option.id) {
                find(Severity::Error, "computer_player.option_id", "mod.toml", enf("The computer player {id}'s option {option} has an id the game cannot use: the computer player is not offered.", [("id", id()), ("option", named())]),
                    en("Give it an id of 1 to 32 letters (a to z), digits, hyphens and underscores: the module is told the choice made by it."));
            } else if options.contains(&option.id.as_str()) {
                find(Severity::Error, "computer_player.option_duplicate", "mod.toml", enf("The computer player {id} has two options {option}: it is not offered.", [("id", id()), ("option", named())]),
                    en("Give each option an id of its own."));
            }
            options.push(&option.id);
            if option.choices.is_empty() || option.choices.len() > ComputerPlayer::CHOICES_MAX {
                find(Severity::Error, "computer_player.choices", "mod.toml", enf("The computer player {id}'s option {option} has {n} choices: the game offers options of 1 to {most} choices only, and does not offer the computer player.", [("id", id()), ("option", named()), ("n", Fill::number(option.choices.len())), ("most", Fill::number(ComputerPlayer::CHOICES_MAX))]),
                    en("Give the option its choices: choices = [\"easy\", \"normal\", \"hard\"]."));
            }
            let mut choices: Vec<&str> = Vec::new();
            for choice in &option.choices {
                let choice_named = || Fill::name(if choice.id.trim().is_empty() { "\"\"" } else { choice.id.as_str() });
                if !ComputerPlayer::valid_id(&choice.id) {
                    find(Severity::Error, "computer_player.choice_id", "mod.toml", enf("The computer player {id}'s option {option} has a choice, {choice}, of an id the game cannot use: the computer player is not offered.", [("id", id()), ("option", named()), ("choice", choice_named())]),
                        en("Give it an id of 1 to 32 letters (a to z), digits, hyphens and underscores, and a name to show."));
                } else if choices.contains(&choice.id.as_str()) {
                    find(Severity::Error, "computer_player.choice_duplicate", "mod.toml", enf("The computer player {id}'s option {option} has two choices {choice}: the computer player is not offered.", [("id", id()), ("option", named()), ("choice", choice_named())]),
                        en("Give each choice an id of its own."));
                }
                choices.push(&choice.id);
            }
            if !option.default.is_empty() && !option.choices.iter().any(|c| c.id == option.default)
                && let Some(first) = option.choices.first()
            {
                find(Severity::Warning, "computer_player.default", "mod.toml",
                    enf("The computer player {id}'s option {option} has the default {default}, which is none of its choices: the seats start on its first, {first}.", [("id", id()), ("option", named()), ("default", Fill::name(option.default.as_str())), ("first", Fill::name(first.id.as_str()))]),
                    en("Make its default one of its choices' ids."));
            }
        }
        // (Its lines: each a key its module says it by, words, their blanks well made.)
        for (key, words) in &player.lines {
            let line = || Fill::name(key.as_str());
            if !is_key(key, KEY_MAX) {
                find(Severity::Warning, "computer_player.line_key", "mod.toml", enf("The computer player {id} has a line keyed {line}, a key its module cannot say it by: nobody hears it.", [("id", id()), ("line", line())]),
                    en("Key each line with 1 to 64 letters (a to z), digits, hyphens and underscores: its module says it by its key."));
                continue;
            }
            if words.trim().is_empty() {
                find(Severity::Warning, "computer_player.line_empty", "mod.toml", enf("The computer player {id}'s line {line} has no words: nobody hears it.", [("id", id()), ("line", line())]),
                    en("Give the line its words, or leave it out."));
                continue;
            }
            let (names, whole) = blanks(words);
            if !whole {
                find(Severity::Warning, "computer_player.line_braces", "mod.toml", enf("The computer player {id}'s line {line} has braces that make no blank: they are shown as written.", [("id", id()), ("line", line())]),
                    en("Write each blank as its name in braces, the name of 1 to 32 letters (a to z), digits, hyphens and underscores, with no other braces in the line."));
            }
            if names.len() > BLANKS_MAX {
                find(Severity::Warning, "computer_player.line_blanks", "mod.toml", enf("The computer player {id}'s line {line} has {n} blanks: its module fills {most} at most, and the rest are shown as written.", [("id", id()), ("line", line()), ("n", Fill::number(names.len())), ("most", Fill::number(BLANKS_MAX))]),
                    en("Say it with fewer blanks, or in two lines."));
            }
            debug_assert!(names.iter().all(|n| n.len() <= BLANK_NAME_MAX));
            let length = words.trim().chars().count();
            if length > ComputerPlayer::LINE_MAX {
                find(Severity::Info, "computer_player.line_long", "mod.toml", enf("The computer player {id}'s line {line} is {n} characters long: the chat shows {most} of a line, and cuts the rest.", [("id", id()), ("line", line()), ("n", Fill::number(length)), ("most", Fill::number(ComputerPlayer::LINE_MAX))]),
                    en("Say it in fewer words, or in two lines."));
            }
        }
    }
    // (Modules no computer player names: the game never runs them.)
    for path in vfs.layer_list(layer, "ai", Some("wasm")) {
        if !modules.contains(&path) {
            find(Severity::Info, "computer_player.unused_module", &path, enf("{path} is a module no computer player of mod.toml names: the game does not run it.", [("path", Fill::name(path.as_str()))]),
                en("Name it in a [[computer_player]] of mod.toml, or leave it out of the mod."));
        }
    }
    report.issues.extend(issues);
    if players.is_empty() {
        return;
    }
    // (A mod of computer players alone, their words translated or not, has something to check,
    // and it was checked.)
    report.empty = false;
    report.counts.own.get_or_insert_with(Own::default).computer_players = players.len() as u64;
    report.issues.retain(|i| !matches!(i.code.as_str(), "validation.nothing" | "validation.manifest_only" | "validation.translations_only"));
    let names: Vec<Fill> = players.iter().take(3).map(|p| Fill::name(if p.name.trim().is_empty() { p.id.as_str() } else { p.name.as_str() })).collect();
    let mut named = names;
    if players.len() > 3 {
        named.push(enf("{n} more", [("n", Fill::number(players.len() - 3))]).into());
    }
    let words = enf("Computer players of its own: {names}.", [("names", Fill::List(named))]);
    let told = EngineUse {
        code: "engine.computer_players".into(), support: Support::Played, message: words.english(), words,
        how: en("Offered for the computer seats of skirmishes and multiplayer battles, after TA Reborn's own, each in its sandbox: it sees what its side sees, as TA Reborn's do. One that stops is replaced by TA Reborn's own, on every computer alike.").into(),
    };
    // (Before its files under ai/ beside the modules.)
    let at = report.engine.iter().position(|e| e.code == "engine.ai_profiles").unwrap_or(report.engine.len());
    report.engine.insert(at, told);
    // (Those files are its computer players' to read, as they ask for them: no files of TA's own
    // computer players the game leaves unused.)
    if let Some(at) = report.engine.iter().position(|e| e.code == "engine.ai_profiles") {
        let files = vfs.list("ai", None, true).into_iter().filter(|p| !p.ends_with(".wasm") && vfs.origin(p).is_some_and(|o| o.layer == layer)).count();
        if files > 0 {
            let words = enf("Files its computer players may read (ai/): {n}.", [("n", Fill::number(files))]);
            report.engine[at] = EngineUse {
                code: "engine.ai_files".into(), support: Support::Played, message: words.english(), words,
                how: en("Its computer players read them as they ask for them, as other mods' computer players may: the same files on every computer of a battle. TA Reborn's own computer players do not use them.").into(),
            };
        }
    }
    report.sort();
}

/// `bytes` in megabytes, as the findings say them.
fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is not WebAssembly, a module as a compiler leaves it and a component that does not
    /// read are each told as such. (Components of the contract, the kit's example and starter, and
    /// modules of other imports or none of its exports: `ta_ai_host`'s tests, which build them.)
    #[test]
    fn not_webassembly_core_modules_and_broken_components_are_told_apart() {
        assert_eq!(inspect(b"MZ\x90\0\x03\0\0\0"), Err(Problem::NotWasm));
        assert_eq!(inspect(b"\0asm"), Err(Problem::NotWasm), "too short");
        assert_eq!(inspect(b"\0asm\x01\0\0\0"), Err(Problem::Module));
        assert!(matches!(inspect(b"\0asm\x0d\0\x01\0\xff"), Err(Problem::Invalid(_))), "a component's header, then nothing that reads");
        // (An empty component reads, and exports nothing of the contract.)
        assert_eq!(inspect(b"\0asm\x0d\0\x01\0"), Err(Problem::Exports("init")));
    }

    /// A component whose core module has a start function: refused, whatever it exports.
    #[test]
    fn a_start_function_is_refused() {
        let module: &[u8] = &[
            0, b'a', b's', b'm', 1, 0, 0, 0, // a core module
            1, 4, 1, 0x60, 0, 0, // a type: no parameters, no results
            3, 2, 1, 0, // a function of it
            8, 1, 0, // the start function: that one
            10, 4, 1, 2, 0, 0x0b, // its body: nothing
        ];
        let mut component = b"\0asm\x0d\0\x01\0".to_vec();
        component.extend([1, module.len() as u8]);
        component.extend(module);
        assert_eq!(inspect(&component), Err(Problem::Start));
    }

    /// The game's engine runs no threads, relaxed SIMD, 64-bit memories, garbage collection or
    /// exceptions: refused here as there; the component model is there.
    #[test]
    fn the_features_are_the_engines() {
        let features = features();
        for off in [WasmFeatures::THREADS, WasmFeatures::RELAXED_SIMD, WasmFeatures::MEMORY64, WasmFeatures::GC_TYPES, WasmFeatures::EXCEPTIONS, WasmFeatures::CM_ASYNC] {
            assert!(!features.contains(off), "{off:?}");
        }
        for on in [WasmFeatures::COMPONENT_MODEL, WasmFeatures::SIMD, WasmFeatures::BULK_MEMORY, WasmFeatures::MULTI_VALUE] {
            assert!(features.contains(on), "{on:?}");
        }
    }

    #[test]
    fn every_problem_has_its_words() {
        let problems = [Problem::NotWasm, Problem::Module, Problem::Invalid("why".into()), Problem::Imports("wasi:cli/environment@0.2.0".into()), Problem::Version("2.0.0".into()), Problem::Exports("think"), Problem::Start];
        for problem in problems {
            let (words, suggestion) = problem_words("ai/x.wasm", &problem);
            assert!(words.english().starts_with("ai/x.wasm "), "{}", words.english());
            assert!(!suggestion.is_empty());
        }
    }

    #[test]
    fn modules_of_every_earlier_version_of_the_same_major_run() {
        assert_eq!(CONTRACT_VERSION, "1.2.0", "the cases below are this version's");
        for older in ["1.0.0", "1.0.3", "1.1.0", "1.1.4", "1.2.0"] {
            assert!(runs(older), "{older}");
        }
        for not in ["1.2.1", "1.3.0", "2.0.0", "0.9.0", "0.0.1", "1.0", "1", "1.0.0.0", "1.0.0-rc1", "v1.0.0", ""] {
            assert!(!runs(not), "{not}");
        }
    }
}
