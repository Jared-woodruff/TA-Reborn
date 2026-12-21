//! `ta-tools ai`: computer players of a mod's own (docs/MODDING.md, "Computer players of a mod's
//! own"). `ai new <folder>` makes a project that builds one, from the kit's example or from the
//! starter kit (the game's own computer player), with the mod it plays in; `ai build <folder>`
//! builds it for WebAssembly, makes the module a component of the computer players' contract,
//! loads it as the game would and writes it into the mod.
//!
//! The kit is in `ta-tools` itself (`build.rs`), so a project builds with nothing but Rust and its
//! WebAssembly target: its crates are the project's own copies, in `kit/`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

include!(concat!(env!("OUT_DIR"), "/kit.rs"));

/// What a new computer player starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Start {
    /// The kit's example: a small, complete computer player (extractors, power, a factory, waves
    /// at the enemy), to read and grow. MIT OR Apache-2.0, as the kit.
    Example,
    /// The starter kit: the game's own computer player, playing move for move as the game's own
    /// does, to change as you like. GPL-3.0-or-later, as the game.
    Starter,
}

/// The kit's crates, by name: where each is in a project.
const KIT_CRATES: [(&str, &str); 4] = [("ta-reborn-ai", "kit/ta-reborn-ai"), ("ta_ai_api", "kit/ta_ai_api"), ("ta_fixed", "kit/ta_fixed"), ("ta_ai", "kit/ta_ai")];

/// The kit's file at `place` (`build.rs` puts every one the projects need in it).
fn kit(place: &str) -> &'static [u8] {
    KIT.iter().find(|(p, _)| *p == place).map(|(_, bytes)| *bytes).unwrap_or_else(|| panic!("{place} is not in the kit"))
}

fn kit_text(place: &str) -> &'static str {
    std::str::from_utf8(kit(place)).unwrap_or_else(|e| panic!("{place}: {e}"))
}

/// Makes the project `dir` (new, or empty) for a computer player starting from `start`, its mod
/// `id` (made from the name by default), named `name` (its folder's name by default).
pub fn new(dir: &Path, start: Start, id: Option<String>, name: Option<String>) -> Result<()> {
    if dir.exists() && std::fs::read_dir(dir).with_context(|| dir.display().to_string())?.next().is_some() {
        anyhow::bail!("{} is not empty: give a new folder for the computer player", dir.display());
    }
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "My Computer Player".into());
    let name = name.unwrap_or(folder);
    let id = id.unwrap_or_else(|| crate::mod_new::id_of(&name)).to_lowercase();
    anyhow::ensure!(ta_vfs::mods::valid_id(&id), "the id {id:?} is not one a mod may have: 1 to 64 characters that can name a folder on every system (no control characters, none of < > : \" / \\ | ? *, not ending in a dot or a space, not a name Windows keeps for a device such as CON, NUL or COM1), other than base and reborn (give one with --id)");
    let player = player_id(&id);
    let crate_name = crate_name(&player);
    for (path, bytes) in project(start, &id, &name, &player, &crate_name)? {
        let path = path.split('/').fold(dir.to_path_buf(), |at, part| at.join(part));
        std::fs::create_dir_all(path.parent().unwrap_or(dir)).with_context(|| dir.display().to_string())?;
        std::fs::write(&path, bytes).with_context(|| path.display().to_string())?;
    }
    // (Its mod reads as the game reads it, its computer player one the game would offer once built.)
    let read = ta_vfs::mods::read_mod(&dir.join("mod")).map_err(|e| anyhow::anyhow!("{e}"))?.context("the new mod does not read")?;
    anyhow::ensure!(read.manifest.computer_players.iter().all(ta_vfs::mods::ComputerPlayer::complete), "the new mod's computer player is not one the game would offer");
    println!("Made {} ({}) in {}, from the kit's {}.", read.manifest.name, read.manifest.id, dir.display(), match start { Start::Example => "example", Start::Starter => "starter kit" });
    println!("Build it into its mod: ta-tools ai build \"{}\"", dir.display());
    println!("(It needs Rust and its WebAssembly target: rustup target add wasm32-unknown-unknown.) Its README.md tells the rest.");
    Ok(())
}

/// A computer player's id made from its mod's: its letters, digits, `-` and `_`, the first 32.
fn player_id(mod_id: &str) -> String {
    let id: String = mod_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(ta_vfs::mods::ComputerPlayer::ID_MAX).collect();
    if id.is_empty() { "computer".into() } else { id }
}

/// The project's crate's name, from its computer player's id: Cargo's rules (no leading digit, no
/// name of Rust's own crates), `-` as `_` (as the module's file is named).
fn crate_name(player: &str) -> String {
    let name = player.replace('-', "_");
    let taken = ["core", "std", "alloc", "test", "proc_macro", "self", "crate", "super"];
    if name.starts_with(|c: char| c.is_ascii_digit()) || taken.contains(&name.as_str()) { format!("ai_{name}") } else { name }
}

/// The project's files, by their paths in it.
fn project(start: Start, id: &str, name: &str, player: &str, crate_name: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let workspaces = Workspaces::read()?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |path: &str, bytes: Vec<u8>| files.push((path.to_string(), bytes));
    let from = match start {
        Start::Example => "examples/simple",
        Start::Starter => "examples/starter",
    };
    // (Its kit: the crates it builds on, each made whole for a project of its own, and the contract.)
    let crates: &[&str] = match start {
        Start::Example => &["kit/ta-reborn-ai", "kit/ta_ai_api", "kit/ta_fixed"],
        Start::Starter => &["kit/ta-reborn-ai", "kit/ta_ai_api", "kit/ta_fixed", "kit/ta_ai"],
    };
    for (place, bytes) in KIT {
        let wanted = crates.iter().any(|c| place.starts_with(&format!("{c}/")))
            || place.starts_with("kit/wit/")
            || place.starts_with("kit/LICENSE-")
            || matches!(*place, "Cargo.lock" | ".cargo/config.toml");
        if !wanted || place.ends_with("/Cargo.toml") {
            continue;
        }
        add(place, bytes.to_vec());
    }
    for place in crates {
        add(&format!("{place}/Cargo.toml"), kit_manifest(place, &workspaces)?.into_bytes());
    }
    // (Its own crate, at the top: the example's or the starter's source as it is.)
    add("Cargo.toml", player_manifest(from, crate_name, name, start, &workspaces)?.into_bytes());
    for (place, bytes) in KIT.iter().filter(|(p, _)| p.starts_with(&format!("{from}/src/"))) {
        add(&place[from.len() + 1..], bytes.to_vec());
    }
    add(".gitignore", b"/target\n".to_vec());
    add("README.md", readme(name, player, crate_name, start).into_bytes());
    add("mod/mod.toml", mod_manifest(id, name, player, crate_name, start).into_bytes());
    Ok(files)
}

/// The kit's two workspaces' manifests: the game's (`Cargo.toml`) and the kit's (`sdk/`), whose
/// shared settings and dependencies its crates take up.
struct Workspaces {
    game: toml::Table,
    sdk: toml::Table,
}

impl Workspaces {
    fn read() -> Result<Workspaces> {
        let parse = |place: &str| kit_text(place).parse::<toml::Table>().with_context(|| format!("the kit's {place}"));
        Ok(Workspaces { game: parse("workspace/game.toml")?, sdk: parse("workspace/sdk.toml")? })
    }

    /// The workspace a crate of the kit was made in: the kit's (`sdk/`) or the game's.
    fn of(&self, place: &str) -> &toml::Table {
        if place == "kit/ta-reborn-ai" || place.starts_with("examples/") { &self.sdk } else { &self.game }
    }

    /// A key of a workspace's `[workspace.package]`, or of its `[workspace.dependencies]`.
    fn get<'a>(table: &'a toml::Table, part: &str, key: &str) -> Option<&'a toml::Value> {
        table.get("workspace")?.get(part)?.get(key)
    }
}

/// A dependency of a crate of the kit made whole: a crate of the kit by its path from `here` (its
/// project's place for it), one of its workspace's by the workspace's version and features (its
/// own added), else as it is; none where it is optional (the game's own computer player's parts
/// over the simulation).
fn dependency(name: &str, spec: &toml::Value, workspace: &toml::Table, here: &str) -> Option<toml::Value> {
    if spec.get("optional").and_then(toml::Value::as_bool) == Some(true) {
        return None;
    }
    if let Some((_, place)) = KIT_CRATES.iter().find(|(n, _)| *n == name) {
        let depth = here.split('/').filter(|p| !p.is_empty()).count();
        let path = format!("{}{place}", "../".repeat(depth));
        let mut table = toml::Table::new();
        table.insert("path".into(), toml::Value::String(path));
        return Some(toml::Value::Table(table));
    }
    if spec.get("workspace").and_then(toml::Value::as_bool) != Some(true) {
        return Some(spec.clone());
    }
    let mut table = match Workspaces::get(workspace, "dependencies", name)? {
        toml::Value::String(version) => toml::Table::from_iter([("version".to_string(), toml::Value::String(version.clone()))]),
        toml::Value::Table(table) => table.clone(),
        _ => return None,
    };
    if let Some(own) = spec.get("features").and_then(toml::Value::as_array) {
        let features = table.entry("features").or_insert_with(|| toml::Value::Array(Vec::new()));
        if let Some(features) = features.as_array_mut() {
            for f in own {
                if !features.contains(f) {
                    features.push(f.clone());
                }
            }
        }
    }
    Some(toml::Value::Table(table))
}

/// `[dependencies]` made whole, as written in a manifest.
fn dependencies(manifest: &toml::Table, workspace: &toml::Table, here: &str) -> String {
    let mut out = String::from("[dependencies]\n");
    if let Some(deps) = manifest.get("dependencies").and_then(toml::Value::as_table) {
        for (name, spec) in deps {
            if let Some(spec) = dependency(name, spec, workspace, here) {
                out.push_str(&format!("{name} = {spec}\n"));
            }
        }
    }
    out
}

/// A `[package]` key as a crate of the kit has it: its own, or its workspace's where it takes
/// that.
fn package_key(manifest: &toml::Table, workspace: &toml::Table, key: &str) -> Option<toml::Value> {
    let own = manifest.get("package")?.get(key)?;
    if own.get("workspace").and_then(toml::Value::as_bool) == Some(true) { Workspaces::get(workspace, "package", key).cloned() } else { Some(own.clone()) }
}

/// The manifest of the kit's crate at `place`, made whole for a project of its own: its package's
/// settings its own, its dependencies on the kit's other crates by path, the rest by version; the
/// game's own computer player without its `native` feature (its parts over the game's simulation,
/// not in the kit).
fn kit_manifest(place: &str, workspaces: &Workspaces) -> Result<String> {
    let manifest: toml::Table = kit_text(&format!("{place}/Cargo.toml")).parse().with_context(|| format!("the kit's {place}/Cargo.toml"))?;
    let workspace = workspaces.of(place);
    let mut out = String::from("# Part of the computer players' kit for TA Reborn, as `ta-tools ai new` wrote it.\n[package]\n");
    for key in ["name", "version", "edition", "rust-version", "description", "license"] {
        if let Some(value) = package_key(&manifest, workspace, key) {
            out.push_str(&format!("{key} = {value}\n"));
        }
    }
    out.push_str("publish = false\n\n");
    out.push_str(&dependencies(&manifest, workspace, place));
    if manifest.get("features").and_then(|f| f.get("native")).is_some() {
        // (Its sources name the feature; the kit has none of what it needs.)
        out.push_str("\n[lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = ['cfg(feature, values(\"native\"))'] }\n");
    }
    Ok(out)
}

/// The project's own manifest: its crate, a `cdylib` named `crate_name`, from the example's or
/// the starter's, the kit's crates by path; a workspace of its own, its kit not part of it; and
/// the profile modules ship with.
fn player_manifest(from: &str, crate_name: &str, name: &str, start: Start, workspaces: &Workspaces) -> Result<String> {
    let manifest: toml::Table = kit_text(&format!("{from}/Cargo.toml")).parse().with_context(|| format!("the kit's {from}/Cargo.toml"))?;
    let workspace = workspaces.of(from);
    let package = |key: &str| package_key(&manifest, workspace, key).map(|v| v.to_string()).unwrap_or_default();
    let licence = match start {
        Start::Example => "# license = \"MIT OR Apache-2.0\"   # yours to choose: the kit it builds on is MIT OR Apache-2.0\n".to_string(),
        Start::Starter => "# The game's own computer player (`kit/ta_ai`), and so the game's licence.\nlicense = \"GPL-3.0-or-later\"\n".to_string(),
    };
    let quoted = |s: &str| toml::Value::String(s.to_string()).to_string();
    let mut out = format!(
        "# {name}: a computer player for TA Reborn, made as a mod. `ta-tools ai build` builds it into `mod/`.\n[package]\nname = {}\nversion = \"0.1.0\"\nedition = {}\nrust-version = {}\ndescription = {}\n{licence}publish = false\n\n[lib]\ncrate-type = [\"cdylib\"]\n\n",
        quoted(crate_name),
        package("edition"),
        package("rust-version"),
        quoted(&format!("{name}: a computer player for TA Reborn")),
    );
    out.push_str(&dependencies(&manifest, workspace, ""));
    out.push_str("\n# The kit's crates are the project's copies, not part of its workspace.\n[workspace]\nexclude = [\"kit\"]\n");
    if let Some(profile) = workspaces.sdk.get("profile").and_then(|p| p.get("release")).and_then(toml::Value::as_table) {
        out.push_str("\n# A module as it ships: small and quick, a panic stopping it (the game's own computer player takes over).\n[profile.release]\n");
        for (key, value) in profile {
            out.push_str(&format!("{key} = {value}\n"));
        }
    }
    Ok(out)
}

/// The mod the computer player plays in: its manifest, with the computer player and its options.
fn mod_manifest(id: &str, name: &str, player: &str, crate_name: &str, start: Start) -> String {
    let quoted = |s: &str| toml::Value::String(s.to_string()).to_string();
    let (description, options) = match start {
        Start::Example => (
            "Builds extractors, power and a factory, then sends its tanks at the enemy in waves.",
            r#"
[[computer_player.option]]
id = "wave"
name = "Wave"
description = "How many armed units gather before they attack."
choices = ["4", "8", "16"]
default = "8"

# What it says in the battle's chat, by the key its module says each by (`say`), in English: the
# mod's lang/ translate them, and {name} is a blank the module fills.
[computer_player.lines]
ready = "Ready. Signal me to attack somewhere (Alt+drag on the map) and my next wave goes there."
wave = "Sending a wave of {count} at the enemy."
"#,
        ),
        Start::Starter => (
            "TA Reborn's own computer player, made a mod's own.",
            r#"# It acts on its allies' signals as TA Reborn's own do: the game greets its allies for it.
follows_signals = true

[[computer_player.option]]
id = "difficulty"
name = "Difficulty"
choices = [{ id = "easy", name = "Easy" }, { id = "normal", name = "Normal" }, { id = "hard", name = "Hard" }]
default = "normal"

[[computer_player.option]]
id = "persona"
name = "Style"
description = "How it plays: its build orders and when it attacks."
choices = [
    { id = "balanced", name = "Balanced" },
    { id = "rush", name = "Rush" },
    { id = "turtle", name = "Turtle" },
    { id = "tech", name = "Tech" },
    { id = "air", name = "Air" },
    { id = "naval", name = "Naval" },
    { id = "random", name = "Random" },
]
default = "balanced"
"#,
        ),
    };
    format!(
        "# {name}: a TA Reborn mod with a computer player of its own. Every key is in docs/MODDING.md\n# (\"The mod.toml manifest\", \"Computer players of a mod's own\").\nid = {}\nname = {}\nversion = \"0.1\"                    # raise it with each release: the launcher tells an update by it\ndescription = {}\nauthors = []                       # who made it: [\"Your name\"]\nrequires_reborn = {}\n\n# Offered for every computer's seat of a skirmish or a multiplayer battle, after TA Reborn's own.\n[[computer_player]]\nid = {}\nname = {}\ndescription = {}\n# Its module, which `ta-tools ai build` writes.\nmodule = {}\n{options}",
        quoted(id),
        quoted(name),
        quoted(&format!("{name}: a computer player of its own.")),
        quoted(ta_vfs::mods::REBORN_VERSION),
        quoted(player),
        quoted(name),
        quoted(description),
        quoted(&format!("ai/{crate_name}.wasm")),
    )
}

/// The project's read-me: what is where, and how to build, try, check and publish it.
fn readme(name: &str, player: &str, crate_name: &str, start: Start) -> String {
    let (from, licence) = match start {
        Start::Example => (
            "the kit's example, a small and complete computer player",
            "The kit (`kit/`) is MIT OR Apache-2.0 (`kit/LICENSE-MIT`, `kit/LICENSE-APACHE`); your own code is yours to license.",
        ),
        Start::Starter => (
            "the starter kit, TA Reborn's own computer player (`kit/ta_ai`), which plays move for move as the game's own does until you change it",
            "The starter kit is TA Reborn's own computer player, under the game's licence, GPL-3.0-or-later (`kit/ta_ai/LICENSE`): what you make of it is under that licence too. The rest of the kit is MIT OR Apache-2.0.",
        ),
    };
    format!(
        r#"# {name}

A computer player for TA Reborn, made as a mod, started from {from}.

| Where | What |
|---|---|
| `src/lib.rs` | The computer player: `new` sees the battle as it starts, `think` gives each turn's orders |
| `mod/` | The mod it plays in: `mod.toml` names it (`[[computer_player]]`) and its options; `ai build` writes `mod/ai/{crate_name}.wasm` |
| `kit/` | The kit it builds on: the contract (`kit/wit`), `ta-reborn-ai` (the battle as a computer player's side sees it, the orders it gives), and what that builds on |

## Building it

Rust (https://rustup.rs) and its WebAssembly target:

```
rustup target add wasm32-unknown-unknown
ta-tools ai build "<this folder>"
```

`ai build` builds the crate for WebAssembly, makes the module a component of the computer
players' contract, loads it as the game does and writes it into `mod/ai/`.

## Trying it

- In a battle against TA Reborn's own: `ta-tools soak --mod "<this folder>/mod" --ai {player}`
  plays one as fast as the computer goes and tells how it went, how long its thinks took and how
  much of their allowances they used, and plays it again to prove it plays the same (as
  multiplayer needs). `--against hard`, `--minutes 20`, `--map "Coast To Coast"`, `--players 4`,
  `--starts 1,0` (the players' start positions, by their number in the map's list); `--details`
  tells where its thinks' time went, question by question.
- In the game: put `mod/` in one of TA Reborn's mod folders (the launcher's MODS page, MOD
  FOLDERS...), turn it on, and choose it for a computer's seat of a skirmish.
- Check the mod as the launcher does: `ta-tools validate-mod "<this folder>/mod"`.
- Pack it to publish: `ta-tools mod pack "<this folder>/mod"`.

## The rules

Everything a computer player does happens the same on every computer of a battle, in lockstep:
nothing outside the battle reaches it (no clock, no files, no randomness but the battle's seed),
and it sees only what its side sees. Each think has an allowance of work and memory; one that
runs past it, panics, or gives an order that is not its own is stopped, and the game's own
computer player plays on in its place. docs/MODDING.md in TA Reborn's repository tells it all
("Computer players of a mod's own").

{licence}
"#
    )
}

/// Builds the project `dir` (as `ai new` made it): its crate for WebAssembly, the module made a
/// component and loaded as the game loads it, written where its mod's `mod.toml` names it. The
/// mod is the project's `mod/`, or `mod_dir`.
pub fn build(dir: &Path, mod_dir: Option<&Path>) -> Result<()> {
    anyhow::ensure!(dir.join("Cargo.toml").is_file(), "{} has no Cargo.toml: give the folder `ta-tools ai new` made", dir.display());
    let mod_dir = mod_dir.map_or_else(|| dir.join("mod"), Path::to_path_buf);
    let read = ta_vfs::mods::read_mod(&mod_dir).map_err(|e| anyhow::anyhow!("{e}"))?.with_context(|| format!("{} has no mod.toml: the mod the computer player plays in", mod_dir.display()))?;
    let players = &read.manifest.computer_players;
    anyhow::ensure!(!players.is_empty(), "{}'s mod.toml names no computer player ([[computer_player]], docs/MODDING.md)", mod_dir.display());
    target_installed(dir)?;
    let built = cargo_build(dir)?;
    anyhow::ensure!(!built.is_empty(), "the build made no module: the crate's [lib] must be a cdylib (crate-type = [\"cdylib\"])");
    for wasm in built {
        let stem = wasm.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let named: Vec<&ta_vfs::mods::ComputerPlayer> = players.iter().filter(|p| p.module_path().is_some_and(|m| m.trim_end_matches(".wasm").rsplit('/').next() == Some(stem.as_str()))).collect();
        // (The one naming it, else the mod's only one.)
        let player = match (named.as_slice(), players.as_slice()) {
            ([one], _) => *one,
            ([], [one]) => one,
            ([], _) => anyhow::bail!("{stem}.wasm: no computer player of the mod names it (its module = \"ai/{stem}.wasm\")"),
            _ => anyhow::bail!("{stem}.wasm: more than one computer player of the mod names it"),
        };
        let path = player.module_path().with_context(|| format!("{}: its module is no ai/<name>.wasm", player.id))?;
        anyhow::ensure!(player.complete(), "{}: the game would not offer it (its id, or an option's or a choice's, is not sound: `ta-tools validate-mod \"{}\"` says which)", player.id, mod_dir.display());
        let core = std::fs::read(&wasm).with_context(|| wasm.display().to_string())?;
        let component = wit_component::ComponentEncoder::default()
            .module(&core)
            .and_then(|e| e.validate(true).encode())
            .map_err(|e| anyhow::anyhow!("{}: not a module of the computer players' contract (does it end in ta_reborn_ai::export_computer_player!?): {e:#}", wasm.display()))?;
        if let Err(problem) = ta_data::validation::computers::inspect(&component) {
            let (words, what_to_do) = ta_data::validation::computers::problem_words(&path, &problem);
            anyhow::bail!("{} {what_to_do}", words.english());
        }
        anyhow::ensure!(component.len() as u64 <= ta_vfs::mods::ComputerPlayer::MODULE_MAX, "{path} is {} MiB: a module may be {} MiB at most", component.len() >> 20, ta_vfs::mods::ComputerPlayer::MODULE_MAX >> 20);
        if let Err(failure) = ta_ai_host::Engine::shared().load(&component) {
            anyhow::bail!("the game would not run {path}: it {failure}");
        }
        let dest = path.split('/').fold(mod_dir.clone(), |at, part| at.join(part));
        std::fs::create_dir_all(dest.parent().unwrap_or(&mod_dir)).with_context(|| mod_dir.display().to_string())?;
        std::fs::write(&dest, &component).with_context(|| dest.display().to_string())?;
        println!("Built {} ({}): {}, {} KiB.", player.name, player.id, dest.display(), component.len().div_ceil(1024));
        println!("Try it: ta-tools soak --mod \"{}\" --ai {}", mod_dir.display(), player.id);
    }
    Ok(())
}

/// Whether Rust's WebAssembly target is installed for the toolchain `dir` builds with: an error
/// saying how to install it, if not.
fn target_installed(dir: &Path) -> Result<()> {
    let output = std::process::Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-unknown-unknown"])
        .current_dir(dir)
        .output()
        .context("rustc did not run: install Rust (https://rustup.rs)")?;
    let libdir = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    let installed = output.status.success() && std::fs::read_dir(&libdir).is_ok_and(|mut entries| entries.next().is_some());
    anyhow::ensure!(installed, "Rust's WebAssembly target is not installed: rustup target add wasm32-unknown-unknown");
    Ok(())
}

/// Builds the crate in `dir` (`cargo build --release`, for WebAssembly as its `.cargo/config.toml`
/// says), the compiler's words on the terminal: the modules it made. No path of this computer is
/// kept in them ([`path_remaps`]).
fn cargo_build(dir: &Path) -> Result<Vec<PathBuf>> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    // (Added to the project's own `target.wasm32-unknown-unknown.rustflags`: cargo joins the
    // arrays.)
    let flags: Vec<String> = path_remaps(dir).iter().map(|(from, to)| format!("--remap-path-prefix={}={to}", from.display())).collect();
    let config = format!("target.wasm32-unknown-unknown.rustflags=[{}]", flags.iter().map(|f| toml_string(f)).collect::<Vec<_>>().join(", "));
    let output = std::process::Command::new(cargo)
        .args(["build", "--release", "--target", "wasm32-unknown-unknown", "--message-format=json-render-diagnostics", "--config", &config])
        // (Flags in the environment would stand in for the project's and these, not join them:
        // the stack the kit gives a module, and its paths kept out of it.)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .current_dir(dir)
        .stderr(std::process::Stdio::inherit())
        .output()
        .context("cargo did not run: install Rust (https://rustup.rs)")?;
    anyhow::ensure!(output.status.success(), "the build failed (the compiler's words above)");
    let mut modules = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Ok(message) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let cdylib = message["target"]["kind"].as_array().is_some_and(|kinds| kinds.iter().any(|k| k == "cdylib"));
        if message["reason"] == "compiler-artifact" && cdylib {
            modules.extend(message["filenames"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).filter(|f| f.ends_with(".wasm")).map(PathBuf::from));
        }
    }
    Ok(modules)
}

/// Where the build's sources lie on this computer, each with the name a module keeps for it
/// instead (rustc's `--remap-path-prefix`, the most particular last, as rustc takes the last that
/// matches): cargo's own folder (the crates downloaded) as `cargo`, and each crate found by path
/// (the project's own, the kit's) by its name. A panic's place then names `ta_ai/src/lib.rs`, not
/// a folder of the modder's, and a module is the same wherever it is built.
fn path_remaps(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut remaps: Vec<(PathBuf, String)> = Vec::new();
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    if let Some(cargo_home) = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| home.map(|h| h.join(".cargo"))) {
        remaps.push((cargo_home, "cargo".into()));
    }
    let project = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let name = project.file_name().map_or_else(|| "project".into(), |n| n.to_string_lossy().into_owned());
    remaps.push((project, name));
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let metadata = std::process::Command::new(cargo).args(["metadata", "--format-version", "1"]).current_dir(dir).stderr(std::process::Stdio::null()).output();
    if let Ok(output) = metadata
        && output.status.success()
        && let Ok(metadata) = serde_json::from_slice::<serde_json::Value>(&output.stdout)
    {
        for package in metadata["packages"].as_array().into_iter().flatten().filter(|p| p["source"].is_null()) {
            let (Some(name), Some(manifest)) = (package["name"].as_str(), package["manifest_path"].as_str()) else { continue };
            if let Some(root) = Path::new(manifest).parent() {
                remaps.push((root.to_path_buf(), name.to_string()));
            }
        }
    }
    remaps.sort_by_key(|(from, _)| from.components().count());
    remaps.dedup_by(|a, b| a.0 == b.0);
    remaps
}

/// `text` as a TOML string (JSON's escapes are TOML's).
fn toml_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module keeps no path of the computer it was built on: cargo's folder and each crate found
    /// by path stand for their names, the most particular taking precedence, and the flags reach
    /// cargo as TOML strings whatever the paths hold.
    #[test]
    fn a_built_module_keeps_no_path_of_this_computer() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let remaps = path_remaps(here);
        let names: Vec<&str> = remaps.iter().map(|(_, to)| to.as_str()).collect();
        // (Cargo's folder, the folder given and the workspace's crates by their names.)
        assert!(["cargo", "ta_tools", "ta_ai"].iter().all(|name| names.contains(name)), "{remaps:?}");
        // (Each after any folder holding it: rustc takes the last that matches.)
        assert!(remaps.windows(2).all(|w| w[0].0.components().count() <= w[1].0.components().count()), "{remaps:?}");
        let ai = &remaps[names.iter().position(|n| *n == "ta_ai").unwrap()].0;
        assert!(ai.ends_with(Path::new("crates").join("ta_ai")), "{remaps:?}");
        for flag in [r"--remap-path-prefix=C:\Users\x y\.cargo=cargo", r#"--remap-path-prefix=/home/o'neil/"ai"=ai"#] {
            let parsed: toml::Table = format!("flags = [{}]", toml_string(flag)).parse().unwrap();
            assert_eq!(parsed["flags"][0].as_str(), Some(flag));
        }
    }

    /// The kit holds what a project needs: the contract, each crate's manifest and sources (the
    /// game's own computer player's without its tests and its parts over the simulation), the
    /// example's and the starter's sources, the lock file and the licences.
    #[test]
    fn the_kit_holds_what_a_project_needs() {
        for place in [
            "kit/wit/computer-player.wit",
            "kit/wit/types.wit",
            "kit/ta-reborn-ai/Cargo.toml",
            "kit/ta-reborn-ai/src/lib.rs",
            "kit/ta-reborn-ai/src/convert.rs",
            "kit/ta_ai_api/src/lib.rs",
            "kit/ta_fixed/src/lib.rs",
            "kit/ta_ai/src/lib.rs",
            "kit/ta_ai/LICENSE",
            "examples/simple/src/lib.rs",
            "examples/starter/src/lib.rs",
            "Cargo.lock",
            ".cargo/config.toml",
            "kit/LICENSE-MIT",
            "kit/LICENSE-APACHE",
        ] {
            assert!(!kit(place).is_empty(), "{place}");
        }
        for (place, _) in KIT {
            assert!(!place.ends_with("tests.rs") && !place.ends_with("/native.rs") && !place.contains("/soak"), "{place} is not the kit's");
        }
        // (Every module the game's own computer player declares outside its tests and its native
        // parts is in the kit.)
        let lib = kit_text("kit/ta_ai/src/lib.rs");
        let mut lines = lib.lines().peekable();
        while let Some(line) = lines.next() {
            let declared = line.strip_prefix("mod ").or_else(|| line.strip_prefix("pub mod ")).and_then(|m| m.strip_suffix(';'));
            let gated = line.starts_with("#[cfg(");
            if gated {
                lines.next();
                continue;
            }
            if let Some(module) = declared {
                assert!(KIT.iter().any(|(p, _)| *p == format!("kit/ta_ai/src/{module}.rs") || p.starts_with(&format!("kit/ta_ai/src/{module}/"))), "{module} is not in the kit");
            }
        }
    }

    /// A project's manifests stand on their own: no setting taken from a workspace it does not
    /// have, the kit's crates by path from where each is, the rest by the versions the game's
    /// workspaces pin; the game's own computer player without its `native` feature or what that
    /// needs.
    #[test]
    fn a_projects_manifests_stand_on_their_own() {
        let workspaces = Workspaces::read().unwrap();
        for place in ["kit/ta-reborn-ai", "kit/ta_ai_api", "kit/ta_fixed", "kit/ta_ai"] {
            let text = kit_manifest(place, &workspaces).unwrap();
            let manifest: toml::Table = text.parse().unwrap_or_else(|e| panic!("{place}: {e}\n{text}"));
            assert!(!text.contains("workspace"), "{place}:\n{text}");
            let package = manifest["package"].as_table().unwrap();
            for key in ["name", "version", "edition", "rust-version", "license"] {
                assert!(package.contains_key(key), "{place} has no {key}:\n{text}");
            }
            for (name, spec) in manifest.get("dependencies").and_then(toml::Value::as_table).into_iter().flatten() {
                assert!(spec.get("path").is_some() || spec.get("version").is_some() || spec.is_str(), "{place}: {name} = {spec}");
                if let Some(path) = spec.get("path").and_then(toml::Value::as_str) {
                    assert!(path.starts_with("../../kit/"), "{place}: {name} = {path}");
                }
            }
        }
        let ai = kit_manifest("kit/ta_ai", &workspaces).unwrap();
        assert!(!ai.contains("ta_sim") && !ai.contains("[features]") && ai.contains("GPL-3.0-or-later"), "{ai}");
        let kit_crate: toml::Table = kit_manifest("kit/ta-reborn-ai", &workspaces).unwrap().parse().unwrap();
        let bindgen = &kit_crate["dependencies"]["wit-bindgen"];
        assert_eq!((bindgen["version"].as_str(), bindgen["default-features"].as_bool()), (Some("=0.60.0"), Some(false)), "{bindgen}");
        for (start, from) in [(Start::Example, "examples/simple"), (Start::Starter, "examples/starter")] {
            let text = player_manifest(from, "ta42", "TA42", start, &workspaces).unwrap();
            let manifest: toml::Table = text.parse().unwrap_or_else(|e| panic!("{from}: {e}\n{text}"));
            assert_eq!(manifest["package"]["name"].as_str(), Some("ta42"));
            assert_eq!(manifest["lib"]["crate-type"].as_array().map(Vec::len), Some(1));
            assert_eq!(manifest["dependencies"]["ta-reborn-ai"]["path"].as_str(), Some("kit/ta-reborn-ai"), "{text}");
            assert_eq!(manifest["workspace"]["exclude"].as_array().map(Vec::len), Some(1));
            assert_eq!(manifest["profile"]["release"]["panic"].as_str(), Some("abort"));
            assert_eq!(manifest["package"].get("license").is_some(), start == Start::Starter, "{text}");
        }
    }

    /// A new project's mod reads as the game reads it, its computer player one the game would
    /// offer once built, named as its module is; ids come out as Cargo and the manifest want them.
    #[test]
    fn a_new_projects_mod_offers_its_computer_player() {
        let root = std::env::temp_dir().join(format!("ta_ai_new_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (start, folder) in [(Start::Example, "example"), (Start::Starter, "starter")] {
            let dir = root.join(folder);
            new(&dir, start, Some("my-ai".into()), Some("My AI".into())).unwrap();
            let read = ta_vfs::mods::read_mod(&dir.join("mod")).unwrap().unwrap();
            let [player] = read.manifest.computer_players.as_slice() else { panic!("{:?}", read.manifest.computer_players) };
            assert_eq!((player.id.as_str(), player.module_path().as_deref()), ("my-ai", Some("ai/my_ai.wasm")));
            assert!(player.complete());
            assert_eq!(player.options.len(), if start == Start::Starter { 2 } else { 1 });
            // (The starter follows its allies' signals, as TA Reborn's own; the example speaks for
            // itself, by the keys its module says its lines by.)
            assert_eq!(player.follows_signals, start == Start::Starter);
            let keys: Vec<&str> = player.lines.keys().map(String::as_str).collect();
            assert_eq!(keys, if start == Start::Example { vec!["ready", "wave"] } else { vec![] });
            let source = std::fs::read_to_string(dir.join("src/lib.rs")).unwrap();
            assert!(keys.iter().all(|k| source.contains(&format!("\"{k}\""))), "the module says each of its lines");
            assert!(dir.join("src/lib.rs").is_file() && dir.join("kit/wit/computer-player.wit").is_file() && dir.join("Cargo.lock").is_file());
            assert_eq!(dir.join("kit/ta_ai/src/lib.rs").is_file(), start == Start::Starter);
            assert!(new(&dir, start, None, None).is_err(), "a folder already made");
        }
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(player_id("ta42ai"), "ta42ai");
        assert_eq!(player_id("über-ai"), "ber-ai");
        assert_eq!(player_id("ééé"), "computer");
        assert_eq!(player_id(&"x".repeat(64)).len(), 32);
        assert_eq!(crate_name("my-ai"), "my_ai");
        assert_eq!(crate_name("42ai"), "ai_42ai");
        assert_eq!(crate_name("core"), "ai_core");
    }
}
