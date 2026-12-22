use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use ta_formats::hpi::HpiArchive;

mod brand;
mod i18n;
mod inspect;
mod mapgen;
mod mod_new;
mod mod_pack;
mod notices;
mod soak;
mod sprites;
mod supcom;
mod supcom_menus;
mod supcom_music;
mod supcom_units;
mod zip;
mod ai;

#[derive(Parser)]
#[command(
    name = "ta-tools",
    version,
    about = "TA Reborn's tools for mod makers: make, check, try and pack mods, and read Total Annihilation's data as the game reads it",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
    /// Mounts a mod (its folder with a mod.toml, or a TA archive) over the game; repeatable,
    /// in load order.
    #[arg(long = "mod", global = true)]
    mods: Vec<PathBuf>,
    /// The launcher's settings, to find the game folder chosen in it (only read), as the
    /// launcher's own `--config`: this file and its folder's profiles, in place of
    /// `%APPDATA%\TA Reborn\config.toml` (`~/.config/ta-reborn/` on Linux and macOS).
    #[arg(long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,
}

/// The commands, the modders' first (as `--help` lists them); TA Reborn's own development
/// commands ([`DEVELOPMENT`]) are listed after them, under a heading of their own.
#[derive(Subcommand)]
enum Cmd {
    /// Check a mod as the launcher does (its MOD INFO)
    ///
    /// Its content over the original game, Reborn's own and the `--mod`s (its dependencies),
    /// compared with the same without it, so what it breaks in inherited files counts and what was
    /// broken before does not. Prints what counts (`--inherited`: everything), or the report as
    /// JSON; exits 1 when a finding of `--fail-on`'s severity or worse counts against it.
    ValidateMod {
        /// The mod's folder (with or without a mod.toml) or a TA archive.
        path: PathBuf,
        #[arg(long)]
        json: bool,
        /// error (the default), warning, or never.
        #[arg(long, default_value = "error")]
        fail_on: String,
        /// Also list findings there without the mod (the original game's, a dependency's).
        #[arg(long)]
        inherited: bool,
    },
    /// Make a new mod (`mod new`), or pack one for publishing (`mod pack`)
    Mod {
        #[command(subcommand)]
        cmd: ModCmd,
    },
    /// Make a computer player of a mod's own (`ai new`), or build one into its mod (`ai build`)
    Ai {
        #[command(subcommand)]
        cmd: AiCmd,
    },
    /// Play computer players against each other with mods on, and tell how the battle went
    ///
    /// A battle of two computer players on the game's data, played as fast as the computer
    /// goes, with the `--mod`s mounted as the game mounts them (each mod it depends on given with
    /// `--mod` too, loaded first). It tells who won, each side's income, army, the units it built
    /// and those its menus offer that it never built, its factories' idle time, its shortages of
    /// metal and energy, and what the game logged (script faults among it).
    ///
    /// A mod's own computer player may play (`--ai`, `--against`): in its sandbox, as the game
    /// runs it, its thinks timed and what they use of their allowances (fuel, the game's work,
    /// memory) told; the battle is then played twice, to prove it plays the same each time, as
    /// multiplayer needs (`--once`: played once).
    ///
    /// Exits 0 when the battle played to its end; 1 when it could not start (no TA install, a
    /// mod that does not read, mods the game would not load together, no such map or side, a
    /// mod's computer player that does not start); 2 when it played but something went wrong (a
    /// side never finished a factory in a battle of three minutes or more, scripts the
    /// simulation had to stop, a unit destroyed or finished twice, a mod's computer player that
    /// stopped, a battle played otherwise the second time); 3 when the simulation or a computer
    /// player crashed.
    Soak {
        /// The map, by name (default: Mossvale, one of TA Reborn's own maps).
        #[arg(long, default_value = "Mossvale")]
        map: String,
        /// How long the battle lasts, in minutes of battle.
        #[arg(long, default_value_t = 12)]
        minutes: u64,
        /// The two sides that play, by name, comma-separated: P0 plays the first, P1 the second
        /// (`ARM,ARM`: a side against itself). Default: ARM and CORE, else the data's first two.
        #[arg(long, value_delimiter = ',')]
        sides: Vec<String>,
        /// The computer players' difficulty.
        #[arg(long, value_enum, default_value_t = Level::Normal)]
        difficulty: Level,
        /// The game's random seed: another plays another battle.
        #[arg(long, default_value_t = 7)]
        seed: u64,
        /// The report as JSON.
        #[arg(long)]
        json: bool,
        /// Also print the battle as it goes, as the soak test does (for tuning), and where a mod's
        /// computer player's thinks' time went, by the contract's import.
        #[arg(long)]
        details: bool,
        /// A mod's computer player plays P0 (and P2...): its id in its mod's mod.toml, or
        /// `<mod id>/<id>`, with its options after a colon (`ta42:difficulty=hard,zones=on`).
        #[arg(long, value_name = "ID[:OPTION=CHOICE,...]")]
        ai: Option<String>,
        /// Who plays P1 (and P3...): `easy`, `normal` or `hard` (the game's own), or a mod's
        /// computer player as `--ai` names one. Default: the game's own at `--difficulty`.
        #[arg(long, value_name = "LEVEL|ID[:OPTION=CHOICE,...]")]
        against: Option<String>,
        /// How many players, 2 to 10 (the map must have as many start positions): the sides,
        /// and `--ai` and `--against`, take turns round them.
        #[arg(long, default_value_t = 2)]
        players: usize,
        /// The start positions by their number in the map's list (from 0), comma-separated, one
        /// for each player in turn: `2,0` plays P0 from the map's third and P1 from its first.
        /// Default: the map's first ones, in its order.
        #[arg(long, value_delimiter = ',', value_name = "N,N...")]
        starts: Vec<usize>,
        /// Play the battle once, though a mod's computer player plays.
        #[arg(long)]
        once: bool,
        /// A player that loses its Commander is beaten and the battle ends with one side left, as a
        /// skirmish does by default (else it plays on, and the report says when a Commander fell).
        #[arg(long)]
        commander: bool,
    },
    /// Install a downloaded mod package (zip, rar, 7z) into a mods folder, as the launcher does
    ///
    /// Unpacks it, picks out the TA content, and writes the mod's folder and its mod.toml.
    ModInstall {
        package: PathBuf,
        mods_dir: PathBuf,
        /// The mod's id (default: the package's name).
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        name: Option<String>,
    },
    /// Load the game's data and cross-check it (weapons, models, scripts, menus)
    Data {
        /// Print one unit's parsed definition and build menu.
        #[arg(long)]
        unit: Option<String>,
        /// Print every builder's build menu, one builder a line.
        #[arg(long)]
        menus: bool,
    },
    /// List the game's files under a folder, each with the archive or folder it comes from
    Find {
        dir: String,
        #[arg(long)]
        ext: Option<String>,
        #[arg(long, short)]
        recursive: bool,
    },
    /// Print a game file (TDF, FBI, GUI, OTA...) as the game reads it, or save a binary one
    Cat {
        path: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Decode every GAF, 3DO, COB, TNT, PCX and TDF file the game reads, and report failures
    ///
    /// Exits 1 when a file a `--mod` brings does not read (a few of the original game's never did).
    Validate,
    /// Disassemble a unit script (COB)
    Cob { path: String },
    /// Print the pieces of a 3DO model (`--obj <dir>`: also write it as OBJ)
    ///
    /// With `--obj`, its materials and textures are written there too, as MTL and PNG, to look
    /// at in a 3D program.
    Model {
        path: String,
        #[arg(long)]
        obj: Option<PathBuf>,
    },
    /// Show the TA install found, its folders, and the mods in TA's folder left out of it
    Info,
    /// List the files inside a TA archive (HPI, UFO, CCX, GP3...)
    Ls { archive: PathBuf },
    /// Extract a TA archive (or the files matching a substring) into a folder
    Extract {
        archive: PathBuf,
        out: PathBuf,
        #[arg(long)]
        filter: Option<String>,
    },
    /// Decompress every file of every archive in a folder, reporting failures
    ///
    /// Exits 1 when an archive does not open, or a file in one does not read.
    Verify { dir: PathBuf },
    /// Show the files that more than one archive of a game folder holds
    Overlaps { dir: PathBuf },
    /// Write every frame of a GAF to PNG files
    Gaf { path: String, out: PathBuf },
    /// Draw a map (by name, e.g. "Green Hills") as PNGs, with its features counted
    Map { name: String, out: PathBuf },
    /// List the campaigns and check every mission: goals, placed units, scripts, unit names
    Missions,
    /// Write a unit and texture reference for skin makers (no original art), mods included
    SkinCatalogue { out: PathBuf },
    /// The first name of `mod new`, kept: makes a new mod's folder
    #[command(hide = true)]
    ModNew {
        folder: PathBuf,
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        name: Option<String>,
    },
    /// Make one of TA Reborn's own maps (or `all`) into a folder holding `maps/`
    ///
    /// The game's built-in maps are `assets/reborn`; pictures of each go in `--preview`.
    Mapgen {
        id: String,
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
    },
    /// Make Supreme Commander: Forged Alliance's maps into TA maps, as the launcher does
    ///
    /// Its skirmish maps, or those `--only` names (by folder or name), into a folder holding
    /// `maps/`, with pictures of each beside the game's own preview in `--preview`.
    Supcom {
        out: PathBuf,
        #[arg(long)]
        only: Option<String>,
        /// The game's folder (default: the copy found, GOG's or Steam's).
        #[arg(long)]
        game: Option<PathBuf>,
        #[arg(long)]
        preview: Option<PathBuf>,
        /// The most tiles a map's art may have (1 to 65,536).
        #[arg(long, default_value_t = 28_000)]
        budget: usize,
        /// The most cells a side of a map may have.
        #[arg(long, default_value_t = 1024)]
        max_cells: usize,
    },
    /// Make Supreme Commander: Forged Alliance's units into TA units, a mod to mount
    ///
    /// Those a player may make, or those `--only` names by id, or of one `--faction`, with sheets
    /// of their build pictures in `--preview`.
    SupcomUnits {
        out: PathBuf,
        #[arg(long)]
        only: Option<String>,
        /// uef, cybran, aeon or seraphim.
        #[arg(long)]
        faction: Option<String>,
        /// The game's folder (default: the copy found, GOG's or Steam's).
        #[arg(long)]
        game: Option<PathBuf>,
        #[arg(long)]
        preview: Option<PathBuf>,
    },
    /// Make Supreme Commander: Forged Alliance's look for TA Reborn's menus, a mod to mount
    ///
    /// Its interface's colours, its menus' pictures, its panel art, its interface sounds and its
    /// menu music: the theme the game's MENU THEME reads.
    SupcomMenus {
        out: PathBuf,
        #[arg(long)]
        game: Option<PathBuf>,
    },
    /// Make Supreme Commander: Forged Alliance's soundtrack into TA Reborn's music, a mod to mount
    ///
    /// Its menus', building and battle music, its briefings' and films': a FLAC file a track.
    SupcomMusic {
        out: PathBuf,
        #[arg(long)]
        game: Option<PathBuf>,
    },
    /// Pack paintings into a GAF in TA's palette: TA Reborn's own feature art
    ///
    /// RGBA PNGs, listed in a `manifest.json` as tools/features/sprites.py writes it.
    GafPack { manifest: PathBuf, out: PathBuf },
    /// Draw TA Reborn's own art (the icon, the installer's pictures) into a folder
    ///
    /// From the emblem tools/branding/emblem.py draws.
    Brand { out: PathBuf },
    /// Collect the interface's translatable text and add new strings to the languages
    ///
    /// Into <dir>/template.toml, and the languages there (run from the repository root).
    /// `i18n mod <folder>`: a mod's text of the game's data (its units' names and descriptions,
    /// its weapons', its campaigns'...) into <folder>/lang/template.toml as the game shows it,
    /// and new texts added to the mod's languages there (`--mod` mounts the mods it needs under
    /// it).
    I18n {
        dir: PathBuf,
        /// With `mod`: the mod's folder.
        folder: Option<PathBuf>,
        /// With `mod`: every text the game shows with the mod, the original game's too (for a
        /// mod that translates the game itself), not only those of the mod's own files.
        #[arg(long)]
        all: bool,
    },
    /// Write the notices of the third-party libraries in TA Reborn's programs
    ///
    /// The game's, the launcher's and ta-tools', with their licence texts (run from the
    /// repository root).
    Notices {
        out: PathBuf,
        /// Target triple the programs are built for.
        #[arg(long, default_value = "x86_64-pc-windows-msvc")]
        target: String,
    },
}

/// What `ta-tools ai` does.
#[derive(Subcommand)]
enum AiCmd {
    /// Make a new computer player's project, with the mod it plays in
    ///
    /// A Rust crate (`src/lib.rs`) on the computer players' kit (`kit/`, in the project: the
    /// contract and the crates it builds on), from the kit's example, a small and complete
    /// computer player, or from the starter kit, TA Reborn's own computer player; and its mod
    /// (`mod/mod.toml`), naming it and its options. The folder must be new, or empty.
    New {
        folder: PathBuf,
        /// What it starts from: the kit's example (MIT OR Apache-2.0, as the kit), or the starter
        /// kit (the game's own computer player: GPL-3.0-or-later, as the game).
        #[arg(long, value_enum, default_value_t = ai::Start::Example)]
        from: ai::Start,
        /// Its mod's id (default: made from its name); its computer player's id is made from it.
        #[arg(long)]
        id: Option<String>,
        /// Its name (default: the folder's).
        #[arg(long)]
        name: Option<String>,
    },
    /// Build a computer player's project into its mod
    ///
    /// Builds the crate for WebAssembly (`cargo build --release`: Rust and its target,
    /// `rustup target add wasm32-unknown-unknown`), makes the module a component of the
    /// computer players' contract, loads it as the game does, and writes it where the mod's
    /// mod.toml names it (`mod/ai/<name>.wasm`). With `--mod <folder>`, into that mod instead of
    /// the project's `mod/` (TA42 AI's, which comes with the game: `ai build sdk/ta42 --mod
    /// assets/mods/ta42`).
    Build {
        /// The project's folder, as `ai new` made it.
        folder: PathBuf,
    },
}

/// What `ta-tools mod` does.
#[derive(Subcommand)]
enum ModCmd {
    /// Make a new mod's folder, one that plays at once
    ///
    /// Its mod.toml (every other key a mod may have written out, commented), a read-me, and an
    /// example unit of the mod's own: the Sprinter, a fast laser kbot on the Arm Kbot Lab's menu,
    /// using the Peewee's model and script from the player's own copy of the game. The folder
    /// must be new, or empty.
    New {
        folder: PathBuf,
        /// The mod's id (default: made from its name).
        #[arg(long)]
        id: Option<String>,
        /// Its name (default: the folder's).
        #[arg(long)]
        name: Option<String>,
    },
    /// Pack a mod's folder into a ZIP to publish, as the launcher installs it
    ///
    /// Checks the mod first, as `validate-mod` does (with the `--mod`s it depends on), and
    /// refuses when errors count against it (`--force` packs it all the same). The ZIP,
    /// `<id>-<version>.zip`, holds the mod.toml at its top and what an install keeps (TA's
    /// folders, archives, documents, the launcher's pictures): no sources, no programs. The
    /// package is installed in a scratch folder, as the launcher installs it, to prove it holds
    /// what the folder does.
    Pack {
        /// The mod's folder, with its mod.toml.
        folder: PathBuf,
        /// Where the ZIP goes (default: the current folder).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Pack it though errors count against it.
        #[arg(long)]
        force: bool,
    },
}

/// The computer players' difficulty (`soak`).
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum Level {
    Easy,
    Normal,
    Hard,
}

impl Level {
    fn difficulty(self) -> ta_ai::Difficulty {
        match self {
            Level::Easy => ta_ai::Difficulty::Easy,
            Level::Normal => ta_ai::Difficulty::Normal,
            Level::Hard => ta_ai::Difficulty::Hard,
        }
    }
}

/// TA Reborn's own development commands: `--help` lists them after the modders', under a heading
/// of their own.
const DEVELOPMENT: [&str; 9] = ["mapgen", "supcom", "supcom-units", "supcom-menus", "supcom-music", "gaf-pack", "brand", "i18n", "notices"];

/// The command line as `--help` shows it: the modders' commands, then TA Reborn's own development
/// commands under a heading of their own (clap lists every command under one), then where making
/// mods is told.
fn command() -> clap::Command {
    use clap::CommandFactory;
    use std::fmt::Write as _;
    let mut command = Cli::command();
    let styles = command.get_styles().clone();
    let (header, literal) = (styles.get_header(), styles.get_literal());
    let mut text = clap::builder::StyledStr::new();
    let _ = writeln!(text, "{header}Development commands{header:#} (TA Reborn's own, run from its source tree):");
    let width = DEVELOPMENT.iter().map(|name| name.len()).max().unwrap_or(0);
    for name in DEVELOPMENT {
        let about = command.find_subcommand(name).and_then(|c| c.get_about()).map(|a| a.to_string()).unwrap_or_default();
        let _ = writeln!(text, "  {literal}{name:width$}{literal:#}  {about}");
        command = command.mut_subcommand(name, |c| c.hide(true));
    }
    let _ = write!(text, "\nMaking mods: https://github.com/Jared-woodruff/TA-Reborn/blob/main/docs/MODDING.md");
    command.after_help(text)
}

/// Mods to mount over the game (`--mod`), set once from the command line.
static MODS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();

/// The launcher's settings file (`--config`), set once from the command line.
static SETTINGS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The player's copy of Total Annihilation, found as the game and the launcher find it: the
/// folder chosen in the launcher (in the settings of the player chosen there, only read;
/// `--config` names other settings), else `TA_REBORN_GAME_DIR`, the registry, Steam and the usual
/// folders.
pub(crate) fn find_install() -> Result<ta_vfs::install::TaInstall> {
    install_for(&SETTINGS.get().cloned().unwrap_or_else(ta_config::config_path))
}

/// The copy the launcher's settings `shared` choose, or the one found without them (see
/// [`find_install`]). A folder chosen there is the one played, or none, as the game plays it.
fn install_for(shared: &Path) -> Result<ta_vfs::install::TaInstall> {
    let settings = ta_config::profiles::active_config_path(shared);
    let chosen = ta_config::Config::load_from(&settings).game_dir;
    ta_vfs::install::discover(chosen.as_deref()).map_err(|e| match chosen {
        Some(_) => anyhow::anyhow!("{e}: it is the game folder chosen in the launcher ({}); choose your copy again there, on its PLAY page (CHANGE…)", settings.display()),
        None => anyhow::anyhow!("{e}: choose your copy in the launcher, on its PLAY page, or set {} to its folder", ta_vfs::install::ENV_GAME_DIR),
    })
}

/// Discovers the install and mounts it, Reborn's own content and the mods asked for (`--mod`, in
/// the order given, each read as the game reads it from a mods folder), as the game mounts them:
/// what the mods replace of the install left out.
fn open_vfs() -> Result<(ta_vfs::install::TaInstall, ta_vfs::Vfs)> {
    let install = find_install()?;
    let mods = given_mods()?;
    // (Each mod's layer named after its folder or archive.)
    let layer = |m: &ta_vfs::mods::ModInfo| m.path.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string());
    let mounted = ta_vfs::mods::mount(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &mods.iter().collect::<Vec<_>>(), &layer);
    mounted.install?;
    if let Err(e) = mounted.builtin { eprintln!("built-in content: {e}"); }
    mounted.mods.map_err(|e| anyhow::anyhow!("{e}"))?;
    if !mounted.replaced.is_empty() {
        eprintln!("the mods replace the install's {}", mounted.replaced.join(", "));
    }
    Ok((install, mounted.vfs))
}

/// The mods given with `--mod`, read as the game reads them from a mods folder: one whose
/// manifest does not read is refused, as the game leaves it out.
fn given_mods() -> Result<Vec<ta_vfs::mods::ModInfo>> {
    MODS.get().into_iter().flatten().map(|p| {
        ta_vfs::mods::read_mod(p).map_err(|e| anyhow::anyhow!("--mod {}: the game leaves this mod out: {e}", p.display()))?
            .with_context(|| format!("--mod {} is neither a folder nor a TA archive", p.display()))
    }).collect()
}

/// What `validate-mod` mounts with the mod: the mods given with `--mod` and the mod, in the order
/// the game would mount them together.
#[derive(Debug)]
struct ModPlan {
    order: Vec<ta_vfs::mods::ModInfo>,
    /// What the mod needs, however indirectly (what its dependencies need too), not given.
    missing: Vec<String>,
    /// Why the game would not load them together, all being given (a cycle, nesting too deep, a
    /// given mod lacking one of its own, a conflict, a newer TA Reborn needed).
    problem: Option<ta_vfs::mods::ModError>,
}

fn mod_plan(target: &ta_vfs::mods::ModInfo, given: &[ta_vfs::mods::ModInfo]) -> ModPlan {
    use std::collections::{BTreeMap, BTreeSet};
    let mut mods: Vec<ta_vfs::mods::ModInfo> = given.iter().filter(|m| m.manifest.id != target.manifest.id).cloned().collect();
    let by_id: BTreeMap<&str, &ta_vfs::mods::ModInfo> = mods.iter().map(|m| (m.manifest.id.as_str(), m)).collect();
    let (mut seen, mut missing) = (BTreeSet::new(), BTreeSet::new());
    let mut pending: Vec<String> = target.manifest.depends.clone();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) { continue; }
        match by_id.get(id.as_str()) {
            Some(m) => pending.extend(m.manifest.depends.iter().cloned()),
            // (Needing the mod itself is a cycle: the order says so.)
            None if id == target.manifest.id => {}
            None => { missing.insert(id); }
        }
    }
    mods.push(target.clone());
    if !missing.is_empty() {
        // (Mounted as given, the check incomplete.)
        return ModPlan { order: mods, missing: missing.into_iter().collect(), problem: None };
    }
    let enabled: Vec<String> = mods.iter().map(|m| m.manifest.id.clone()).collect();
    match ta_vfs::mods::resolve_load_order(&enabled, &mods) {
        Ok(order) => ModPlan { order: order.into_iter().cloned().collect(), missing: Vec::new(), problem: None },
        Err(error) => ModPlan { order: mods, missing: Vec::new(), problem: Some(error) },
    }
}

/// The install at `install`, TA Reborn's own content and `mods` (in that order, each as the layer
/// `layer` names), as the game mounts them: what the mods replace of the install left out.
fn game_vfs(install: &Path, mods: &[&ta_vfs::mods::ModInfo], layer: &dyn Fn(&ta_vfs::mods::ModInfo) -> String) -> Result<ta_vfs::mods::Mounted> {
    let mut mounted = ta_vfs::mods::mount(Some(install), ta_vfs::builtin_dir().as_deref(), mods, layer);
    std::mem::replace(&mut mounted.install, Ok(()))?;
    if let Err(e) = std::mem::replace(&mut mounted.builtin, Ok(())) { eprintln!("built-in content: {e}"); }
    Ok(mounted)
}

/// `ta-tools validate-mod`: see [`Cmd::ValidateMod`]. Whether it failed.
fn validate_mod(path: &Path, json: bool, fail_on: &str, inherited: bool) -> Result<bool> {
    use ta_data::validation::Severity;
    let fail = match fail_on {
        "error" => Some(Severity::Error),
        "warning" => Some(Severity::Warning),
        "never" => None,
        other => anyhow::bail!("--fail-on takes error, warning or never, not {other}"),
    };
    let mut report = check_mod(path)?;
    if !inherited { report.issues.retain(|i| i.affects_status); }
    if json { println!("{}", serde_json::to_string_pretty(&report)?); } else { print!("{}", report.to_text()); }
    // (`never`: whatever it found, an incomplete check too.)
    let failed = fail.is_some_and(|worst| !report.complete || report.issues.iter().any(|i| i.affects_status && match worst {
        Severity::Warning => matches!(i.severity, Severity::Error | Severity::Warning),
        _ => i.severity == Severity::Error,
    }));
    Ok(failed)
}

/// The mod check of `path` (a mod's folder or a TA archive), as the launcher's MOD INFO makes it:
/// over the original game, Reborn's own content and the mods given with `--mod` (its
/// dependencies), compared with the same without it. Every finding, in the order the launcher
/// lists them (those there without the mod among them, not counting against it). It tells on
/// stderr what it is checking.
fn check_mod(path: &Path) -> Result<ta_data::validation::Report> {
    use ta_data::validation::{self, Options, Severity};
    // The mod as the game reads it from a mods folder: one whose manifest does not read is left
    // out of the game, and so is refused here.
    let module = ta_vfs::mods::read_mod(path).map_err(|e| anyhow::anyhow!("the game leaves this mod out: {e}"))?
        .with_context(|| format!("{} is neither a folder nor a TA archive ({}): the game would not load it", path.display(), ta_vfs::ARCHIVE_EXTENSIONS.join(", ")))?;
    // The same layer name as the launcher's.
    let layer = format!("mod:{}", module.manifest.id);
    // The mods given with --mod, read as the game reads them, and mounted with the mod in the
    // order the game would. A dependency not given (its dependencies' too): what the mod uses of
    // it reads as missing, so the check is incomplete (as the launcher's is when one is not
    // installed).
    let given = given_mods()?;
    let plan = mod_plan(&module, &given);
    let target = |m: &ta_vfs::mods::ModInfo| m.manifest.id == module.manifest.id;
    // (Each mounted as the game mounts them, what they replace of the install left out: without
    // the mod, its dependencies' replacements alone.)
    let dependencies: Vec<&ta_vfs::mods::ModInfo> = plan.order.iter().filter(|m| !target(m)).collect();
    let install = find_install()?.root;
    // (Every mod's layer named as the launcher names it, `mod:<id>`: a dependency called `base`
    // or `reborn` is no layer of the original game's or TA Reborn's.)
    let baseline_vfs = game_vfs(&install, &dependencies, &|m| format!("mod:{}", m.manifest.id))?;
    baseline_vfs.mods.map_err(|e| anyhow::anyhow!("{e}"))?;
    eprintln!("Checking the original game without the mod…");
    let baseline = validation::validate(&baseline_vfs.vfs, &Options::default(), |_| true);
    // Archives the game would skip, as the launcher reports them: the mod's own count.
    let unreadable = |archive: &Path, error: String| validation::Issue {
        severity: Severity::Error, code: "ARCHIVE_UNREADABLE".into(), layer: layer.clone(),
        path: archive.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        message: format!("The game skips this archive because it cannot be read: {error}"),
        suggestion: "Replace the corrupt archive. Remove it only if it is an intentional empty placeholder.".into(), ..Default::default()
    };
    let mut archives = Vec::new();
    if path.is_dir() {
        // (An empty placeholder named like one of the install's archives, or one TA's releases
        // install that this install lacks, blanks that one on purpose: no archive the game fails
        // to read.)
        let replaced = ta_vfs::mods::replaced_archives(&install, &[&module]);
        let claims = ta_vfs::mods::replaced_claims(&module);
        for entry in std::fs::read_dir(path)?.flatten() {
            let file = entry.path();
            let archive = file.extension().and_then(|e| e.to_str()).is_some_and(|e| ta_vfs::ARCHIVE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
            let blank = || file.file_name().is_some_and(|n| replaced.iter().any(|r| r.eq_ignore_ascii_case(&n.to_string_lossy())) || claims.contains(&n.to_string_lossy().to_lowercase())) && ta_vfs::package::is_placeholder(&file);
            if archive && file.is_file() && let Err(error) = ta_formats::hpi::HpiArchive::open(&file) && !blank() { archives.push(unreadable(&file, error.to_string())); }
        }
    }
    let order: Vec<&ta_vfs::mods::ModInfo> = plan.order.iter().collect();
    let mounted = game_vfs(&install, &order, &|m| if target(m) { layer.clone() } else { format!("mod:{}", m.manifest.id) })?;
    let unopened = match mounted.mods {
        Ok(_) => None,
        // One archive the game cannot open: that is the whole report (the reader's own words,
        // without the folder).
        Err(ta_vfs::mods::ModError::Unreadable { id, message }) if id == module.manifest.id && module.kind == ta_vfs::mods::ModKind::Archive => {
            Some(ta_formats::hpi::HpiArchive::open(path).err().map_or(message, |e| e.to_string()))
        }
        Err(error) => anyhow::bail!("{error}"),
    };
    if !mounted.replaced.is_empty() {
        eprintln!("With it on, the install's {} are left out: it replaces them.", mounted.replaced.join(", "));
    }
    let vfs = mounted.vfs;
    let opened = unopened.is_none();
    let mut report = match unopened {
        Some(error) => validation::Report { target_layer: Some(layer.clone()), complete: true, issues: vec![unreadable(path, error)], ..Default::default() },
        None => {
            eprintln!("Checking {}…", path.display());
            validation::validate(&vfs, &Options { target_layer: Some(layer.clone()), ..Options::default() }, |_| true)
        }
    };
    // (A folder whose content is all in archives the game cannot open: those are its findings.
    // One of its manifest alone, a theme or pictures: complete, nothing of the data to check.)
    validation::content_unreadable(&mut report, &archives);
    if path.is_dir() { validation::manifest_only(&mut report, &module.manifest); }
    report.issues.extend(archives);
    for dependency in &plan.missing {
        report.complete = false;
        report.issues.push(validation::Issue {
            severity: Severity::Error, code: "DEPENDENCY".into(), layer: layer.clone(),
            message: format!("Required mod '{dependency}' was not given with --mod (this mod needs it, or a mod it needs does): what this mod uses of it reads as missing, and the check is incomplete."),
            suggestion: "Give each mod it depends on with --mod <its folder or archive>, then check again.".into(), ..Default::default()
        });
    }
    if let Some(problem) = &plan.problem {
        // (In the launcher's words: a missing mod, a circle, a conflict, a newer TA Reborn.)
        let (code, words, suggestion) = validation::load_order_failure(problem);
        report.complete = false;
        report.issues.push(validation::Issue {
            severity: Severity::Error, code: code.into(), layer: layer.clone(),
            message: words.english(), words,
            suggestion: suggestion.into(), ..Default::default()
        });
    }
    // (Told apart only from a whole check of the content without it: against part of one,
    // what the rest has would all look the mod's doing.)
    if baseline.complete { validation::compare(&mut report, &baseline); } else { eprintln!("The check without the mod did not complete: what the mod breaks in inherited content is not told apart."); }
    // (Which of the original game's archives it takes the place of, mounted: notes.)
    if opened {
        report.issues.extend(ta_vfs::mods::replaced_archives(&install, &[&module]).iter().map(|archive| validation::replaced_archive(&layer, archive)));
    }
    // (Its computer players, as the launcher checks them: in the mod's files, mounted.)
    if opened {
        validation::computers::check(&mut report, &module.manifest, &layer, &vfs);
    }
    // (How it presents itself in the launcher, its pictures and links: notes, as the launcher's.)
    if path.is_dir() {
        report.issues.extend(ta_data::presentation::check(path, &module.manifest, &layer, Some(&ta_data::side_names(&vfs))));
        // (Its translations of the game's text, against the text the game shows with it.)
        validation::translations::check(&mut report, path, &module.manifest, &layer, &vfs);
    }
    // (In the order the launcher lists them.)
    report.sort();
    Ok(report)
}

/// `ta-tools i18n mod`: see [`Cmd::I18n`]. The mod mounted as the game mounts it, over the
/// original game and the mods given with `--mod` (those it needs), and its texts read as the
/// game shows them: by the file each comes from, its manifest's words first (its name and
/// description, its computer players').
fn i18n_mod(folder: &Path, all: bool) -> Result<()> {
    let module = ta_vfs::mods::read_mod(folder).map_err(|e| anyhow::anyhow!("the game leaves this mod out: {e}"))?
        .with_context(|| format!("{} is no mod's folder", folder.display()))?;
    anyhow::ensure!(module.kind == ta_vfs::mods::ModKind::Directory, "a mod's translations are read from its folder, and {} is an archive: install it as a folder", folder.display());
    let plan = mod_plan(&module, &given_mods()?);
    if !plan.missing.is_empty() {
        eprintln!("It needs {}, not given with --mod: what it takes from them is read as missing.", plan.missing.join(", "));
    }
    let install = find_install().ok();
    if install.is_none() {
        eprintln!("TA install not found: the mod is read without the original game.");
    }
    let layer = |m: &ta_vfs::mods::ModInfo| format!("mod:{}", m.manifest.id);
    let mounted = ta_vfs::mods::mount(install.as_ref().map(|i| i.root.as_path()), ta_vfs::builtin_dir().as_deref(), &plan.order.iter().collect::<Vec<_>>(), &layer);
    mounted.mods.map_err(|e| anyhow::anyhow!("{e}"))?;
    let own = layer(&module);
    let texts = ta_data::lang::data_texts(&mounted.vfs);
    // (Its manifest's words: its name and description, and its computer players' names,
    // descriptions, options and choices, as the seats show them, and their lines; not those of no
    // letters, as a choice "8".)
    let computers = module.manifest.computer_players.iter().flat_map(|p| p.words());
    let manifest: Vec<String> = [module.manifest.name.as_str(), module.manifest.description.as_str()]
        .into_iter()
        .chain(computers)
        .map(str::trim)
        .filter(|t| t.chars().any(char::is_alphabetic))
        .map(str::to_string)
        .collect();
    let mut shown: std::collections::BTreeSet<String> = texts.iter().map(|t| t.text.clone()).collect();
    shown.extend(manifest.iter().cloned());
    // (Each text once: under the first file that has it.)
    let mut seen = std::collections::HashSet::new();
    let mut groups: Vec<(String, Vec<String>)> = vec![("mod.toml".to_string(), manifest.into_iter().filter(|t| seen.insert(t.clone())).collect())];
    for text in texts.into_iter().filter(|t| all || t.layer == own) {
        if !seen.insert(text.text.clone()) {
            continue;
        }
        match groups.last_mut() {
            Some((file, strings)) if *file == text.file => strings.push(text.text),
            _ => groups.push((text.file, vec![text.text])),
        }
    }
    groups.retain(|(_, strings)| !strings.is_empty());
    i18n::write_mod(folder, &groups, &shown)
}

/// `ta-tools mod-install`: see [`Cmd::ModInstall`].
fn mod_install(package: &Path, mods_dir: &Path, id: Option<String>, name: Option<String>) -> Result<()> {
    const INVALID_ID: &str = "mod id must be a single ordinary directory name of 1 to 64 letters, other than base and reborn";
    let stem = package.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string());
    if let Some(id) = &id { anyhow::ensure!(ta_vfs::mods::valid_id(id), INVALID_ID); }
    let unpacker = ta_vfs::package::Unpacker::find().context("no unpacker (7-Zip or tar) found")?;
    // Neither a supplied id nor an abandoned directory may choose what gets deleted.
    // Exclusively create a fresh workspace, independent of the package's filenames.
    let temp = loop {
        let path = std::env::temp_dir().join(format!("ta-mod-{}", ta_config::profiles::new_id()));
        match std::fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    };
    // (Removed however the install ends.)
    struct Workspace(PathBuf);
    impl Drop for Workspace { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    let _workspace = Workspace(temp.clone());
    let t0 = std::time::Instant::now();
    unpacker.unpack(package, &temp)?;
    println!("unpacked with {} in {:.1} s", unpacker.name(), t0.elapsed().as_secs_f32());
    let mut plan = ta_vfs::package::plan(&temp)?;
    println!("content in: {}", plan.root.strip_prefix(&temp).unwrap_or(&plan.root).display());
    for a in &plan.archives {
        println!("  archive {} ({} KB)", a.file_name().unwrap_or_default().to_string_lossy(), std::fs::metadata(a).map_or(0, |m| m.len()) / 1024);
    }
    for f in &plan.folders {
        println!("  folder  {}/", f.file_name().unwrap_or_default().to_string_lossy());
    }
    for d in &plan.docs {
        println!("  doc     {}", d.file_name().unwrap_or_default().to_string_lossy());
    }
    // (The launcher's pictures of it and its theme's files.)
    for (_, to) in &plan.media {
        println!("  media   {to}");
    }
    for (from, to) in &plan.rename {
        println!("  rename  {from}/ -> {to}/");
    }
    for name in &plan.replaces {
        println!("  replaces {name} (an empty placeholder: the original game's is left out with the mod on)");
    }
    println!("  {} units, {} maps; skipped {}: {}", plan.units, plan.maps, plan.skipped.len(), plan.skipped.join(", "));
    // A package laid out as a mod already keeps its own manifest (its id, what it needs), as the
    // launcher installs it; --id and --name still choose. One that does not read is refused, as
    // the launcher refuses it: its author meant it. (The installed copy's is written over it, its
    // comments and the keys this TA Reborn does not know kept: one at the package's top, over its
    // content's folder, too.)
    let own = match [plan.root.clone(), temp.clone()].into_iter().find(|dir| ta_vfs::mods::manifest_path(dir).is_file()) {
        Some(dir) => {
            let own = ta_vfs::mods::read_mod(&dir).map_err(|error| anyhow::anyhow!("{error}"))?.map(|m| m.manifest);
            if own.is_some() && plan.authored_text.is_none() {
                plan.authored_text = std::fs::read_to_string(ta_vfs::mods::manifest_path(&dir)).ok();
            }
            own
        }
        None => None,
    };
    let mut manifest = own.unwrap_or_else(|| ta_vfs::mods::ModManifest {
        // (As the launcher names it: the first 64 letters and digits, `-mod` after an id no mod may take.)
        id: ta_vfs::mods::package_id(&stem).unwrap_or_default(),
        name: stem.clone(),
        version: String::new(),
        description: String::new(),
        authors: Vec::new(),
        depends: Vec::new(),
        load_after: Vec::new(),
        source: String::new(),
        rename: Default::default(),
        replaces: Vec::new(), ..Default::default()
    });
    if let Some(id) = id { manifest.id = id; }
    if let Some(name) = name { manifest.name = name; }
    anyhow::ensure!(ta_vfs::mods::valid_id(&manifest.id), INVALID_ID);
    let dir = ta_vfs::package::install(&plan, &manifest, mods_dir)?;
    println!("installed: {}", dir.display());
    Ok(())
}

/// What the libraries report (`log`) on stderr beside the tools' own lines: their warnings, and
/// what the map tools tell of their tiles (`RUST_LOG` as ever; `TA_SUPCOM_TIMES=1` adds how long
/// the Supreme Commander converter's steps took).
fn logger() {
    use std::io::Write;
    let default = if std::env::var_os("TA_SUPCOM_TIMES").is_some() { "warn,ta_mapart=info,ta_supcom=debug" } else { "warn,ta_mapart=info" };
    let inner = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(default))
        .format(|buf, r| match r.level() {
            log::Level::Error | log::Level::Warn => writeln!(buf, "  {}: {}", r.level().as_str().to_ascii_lowercase(), r.args()),
            _ => writeln!(buf, "  {}", r.args()),
        })
        .build();
    // (Warnings at least, whatever `RUST_LOG` says: `soak` tells them in its report.)
    let level = inner.filter().max(log::LevelFilter::Warn);
    if log::set_boxed_logger(Box::new(Logger(inner))).is_ok() {
        log::set_max_level(level);
    }
}

/// The tools' logger: env_logger's, on stderr, but for the game's warnings and errors while `soak`
/// plays its battle, which it collects for its report ([`soak::collect`]).
struct Logger(env_logger::Logger);

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        (soak::collecting() && metadata.level() <= log::Level::Warn) || self.0.enabled(metadata)
    }

    fn log(&self, record: &log::Record) {
        if soak::collecting() && record.level() <= log::Level::Warn {
            soak::collect(record);
        } else if self.0.matches(record) {
            self.0.log(record);
        }
    }

    fn flush(&self) {
        self.0.flush();
    }
}

fn main() -> Result<()> {
    logger();
    let cli = {
        use clap::FromArgMatches;
        Cli::from_arg_matches(&command().get_matches()).unwrap_or_else(|e| e.exit())
    };
    let _ = MODS.set(cli.mods);
    if let Some(settings) = cli.config {
        let _ = SETTINGS.set(settings);
    }
    match cli.cmd {
        Cmd::ModInstall { package, mods_dir, id, name } => mod_install(&package, &mods_dir, id, name)?,
        Cmd::Mod { cmd: ModCmd::New { folder, id, name } } | Cmd::ModNew { folder, id, name } => mod_new::run(&folder, id, name)?,
        Cmd::Mod { cmd: ModCmd::Pack { folder, out, force } } => mod_pack::run(&folder, out.as_deref(), force)?,
        Cmd::Ai { cmd: AiCmd::New { folder, from, id, name } } => ai::new(&folder, from, id, name)?,
        Cmd::Ai { cmd: AiCmd::Build { folder } } => {
            let mods = MODS.get().map_or(&[][..], Vec::as_slice);
            anyhow::ensure!(mods.len() <= 1, "ai build writes into one mod: give --mod once (or not at all, for the project's mod/)");
            ai::build(&folder, mods.first().map(PathBuf::as_path))?
        }
        Cmd::Soak { map, minutes, sides, difficulty, seed, json, details, ai, against, players, starts, once, commander } => {
            let ai = ai.as_deref().map(soak::Asked::parse).transpose()?;
            let against = against.as_deref().map(soak::Against::parse).transpose()?;
            let options = soak::Options { map, minutes, sides, difficulty: difficulty.difficulty(), seed, json, details, ai, against, players, starts, once, commander };
            // (On a thread with the stack the game's battles have, 16 MiB: a module's calls nest on
            // it, up to `ta_ai_host::stack::STACK_BYTES`; Windows gives a program's own 1 MiB.)
            let played = std::thread::Builder::new().name("soak".into()).stack_size(16 << 20).spawn(move || soak::run(&options))?.join();
            let code = played.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
            if code != 0 { std::process::exit(code); }
        }
        Cmd::Brand { out } => brand::run(&out)?,
        Cmd::Mapgen { id, out, preview } => {
            let (_, vfs) = open_vfs()?;
            let palette = inspect::palette(&vfs)?;
            let ids: Vec<&str> = if id == "all" { mapgen::IDS.to_vec() } else { vec![id.as_str()] };
            for id in ids {
                mapgen::run(id, &out, preview.as_deref(), &palette)?;
            }
        }
        Cmd::Supcom { out, only, game, preview, budget, max_cells } => supcom::run(&out, only.as_deref(), game.as_deref(), preview.as_deref(), budget, max_cells)?,
        Cmd::SupcomUnits { out, only, faction, game, preview } => supcom_units::run(&out, only.as_deref(), faction.as_deref(), game.as_deref(), preview.as_deref())?,
        Cmd::SupcomMenus { out, game } => supcom_menus::run(&out, game.as_deref())?,
        Cmd::SupcomMusic { out, game } => supcom_music::run(&out, game.as_deref())?,
        Cmd::GafPack { manifest, out } => {
            let (_, vfs) = open_vfs()?;
            sprites::pack(&manifest, &out, &inspect::palette(&vfs)?)?;
        }
        Cmd::I18n { dir, folder: None, all: false } => i18n::run(&dir)?,
        Cmd::I18n { dir, folder: Some(folder), all } if dir.as_os_str() == "mod" => i18n_mod(&folder, all)?,
        Cmd::I18n { .. } => anyhow::bail!("ta-tools i18n <languages folder> (the interface's), or ta-tools i18n mod <mod folder> [--all]"),
        Cmd::Notices { out, target } => notices::run(&out, &target)?,
        Cmd::Ls { archive } => {
            let a = HpiArchive::open(&archive)?;
            for f in a.files() {
                println!("{:>10} {:?} {}", f.size, f.compression, f.path);
            }
            eprintln!("{} files, encrypted={}", a.files().len(), a.is_encrypted());
        }
        Cmd::Extract { archive, out, filter } => {
            let a = HpiArchive::open(&archive)?;
            let filter = filter.map(|f| f.to_ascii_lowercase());
            let mut n = 0;
            for f in a.files() {
                if let Some(flt) = &filter && !f.path.to_ascii_lowercase().contains(flt.as_str()) {
                    continue;
                }
                let data = a.read(f).with_context(|| format!("reading {}", f.path))?;
                extract_file(&out, &f.path, &data)?;
                n += 1;
            }
            eprintln!("extracted {n} files");
        }
        Cmd::Verify { dir } => verify(&dir)?,
        Cmd::Overlaps { dir } => overlaps(&dir)?,
        Cmd::Info => {
            let (install, vfs) = open_vfs()?;
            println!("install: {} (via {})", install.root.display(), install.source);
            println!("store: {:?}, build {:?}", install.store, install.build);
            println!("content: {:?}", install.content);
            println!("{} files from {} sources", vfs.file_count(), vfs.sources().count());
            for d in vfs.subdirs("") {
                println!("  {d:<16} {:>6} files", vfs.list(&d, None, true).len());
            }
            // Mods their installers put in the game's folder: left out of the original game.
            for m in ta_vfs::mods::game_folder_mods(&install.root) {
                let archives: Vec<String> = m.archives.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
                let folders: Vec<String> = m.rename.iter().map(|(from, to)| format!("{from} as {to}")).collect();
                println!("mod in the game's folder, left out: {} (id {}): {}; reads {}", m.name, m.id, archives.join(", "), folders.join(", "));
            }
        }
        Cmd::Find { dir, ext, recursive } => {
            let (_, vfs) = open_vfs()?;
            for f in vfs.list(&dir, ext.as_deref(), recursive) {
                let origin = vfs.origin(&f).map(|o| o.path.file_name().unwrap_or_default().to_string_lossy().to_string());
                println!("{f}  <- {}", origin.unwrap_or_default());
            }
        }
        Cmd::Validate => inspect::validate(&open_vfs()?.1, &given_mods()?.into_iter().map(|m| m.path).collect::<Vec<_>>())?,
        Cmd::ValidateMod { path, json, fail_on, inherited } => {
            if validate_mod(&path, json, &fail_on, inherited)? { std::process::exit(1); }
        }
        Cmd::Gaf { path, out } => inspect::dump_gaf(&open_vfs()?.1, &path, &out)?,
        Cmd::Map { name, out } => inspect::dump_map(&open_vfs()?.1, &name, &out)?,
        Cmd::Model { path, obj } => {
            let vfs = open_vfs()?.1;
            inspect::dump_model(&vfs, &path)?;
            if let Some(dir) = obj {
                inspect::export_model_obj(&vfs, &path, &dir)?;
            }
        }
        Cmd::Cob { path } => inspect::dump_script(&open_vfs()?.1, &path)?,
        Cmd::Data { unit, menus } => inspect::check_data(&open_vfs()?.1, unit.as_deref(), menus)?,
        Cmd::SkinCatalogue { out } => {
            let reference = ta_data::skin_catalogue(&open_vfs()?.1);
            // Author guides must not silently replace a file the player has edited.
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&out)
                .with_context(|| format!("create {} (the destination must not exist)", out.display()))?;
            file.write_all(reference.as_bytes())?;
            println!("Skin reference: {}", out.display());
        }
        Cmd::Missions => inspect::check_missions(&open_vfs()?.1)?,
        Cmd::Cat { path, out } => {
            let (_, vfs) = open_vfs()?;
            let data = vfs.read(&path)?;
            match out {
                Some(o) => std::fs::write(o, data)?,
                None => print!("{}", data.iter().map(|&b| b as char).collect::<String>()),
            }
        }
    }
    Ok(())
}

/// Never follow package-controlled links in an existing extraction tree. Replace files
/// through a new temporary inode so an existing hard link cannot overwrite its target.
fn extract_file(root: &Path, name: &str, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let normalized = name.replace('\\', "/");
    let parts: Vec<_> = normalized.split('/').collect();
    anyhow::ensure!(parts.iter().all(|p| ta_vfs::package::safe_component(p)), "unsafe archive path");
    let ordinary = |path: &Path| -> Result<()> {
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                anyhow::ensure!(meta.file_attributes() & 0x400 == 0, "linked extraction path: {}", path.display());
            }
            anyhow::ensure!(!meta.file_type().is_symlink(), "linked extraction path: {}", path.display());
        }
        Ok(())
    };
    std::fs::create_dir_all(root)?;
    ordinary(root)?;
    let mut dir = root.to_path_buf();
    for component in &parts[..parts.len() - 1] {
        dir.push(component);
        ordinary(&dir)?;
        if !dir.exists() { std::fs::create_dir(&dir)?; }
    }
    let destination = dir.join(parts.last().unwrap());
    ordinary(&destination)?;
    let temporary = dir.join(format!(".{}.{}.extracting", parts.last().unwrap(), std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let result = file.write_all(data).and_then(|()| { drop(file); std::fs::rename(&temporary, &destination) });
    if result.is_err() { let _ = std::fs::remove_file(&temporary); }
    result?;
    Ok(())
}

fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod install_tests {
    use super::*;

    /// A folder holding what makes a copy of the game (the archives, empty) under `root`.
    fn game(root: &Path, name: &str) -> PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        dir
    }

    /// The game folder chosen in the launcher is found in its settings: the chosen player's
    /// (their profile's), else the shared file's; one that is no copy of the game is refused, the
    /// settings named. Nothing is written to them.
    #[test]
    fn the_game_folder_chosen_in_the_launcher_is_found() {
        use ta_config::{Config, profiles::{Allegiance, ProfileStore}};
        let root = std::env::temp_dir().join(format!("ta_tools_install_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let settings = root.join("settings");
        std::fs::create_dir_all(&settings).unwrap();
        let shared = settings.join("config.toml");
        let first = game(&root, "first copy");
        Config { game_dir: Some(first.clone()), ..Default::default() }.save_to(&shared).unwrap();
        let written = std::fs::read(&shared).unwrap();
        assert_eq!(install_for(&shared).unwrap().root, first);
        assert_eq!(std::fs::read(&shared).unwrap(), written, "the settings only read");
        // A player chosen in the launcher: their own settings choose.
        let second = game(&root, "second copy");
        let store = ProfileStore::open(&settings).unwrap();
        store.create("Modder", Allegiance::Arm, None, &Config { game_dir: Some(second.clone()), ..Default::default() }).unwrap();
        assert_eq!(install_for(&shared).unwrap().root, second);
        // A folder chosen that holds no game: said so, with where it was chosen.
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let other = root.join("other.toml");
        Config { game_dir: Some(empty), ..Default::default() }.save_to(&other).unwrap();
        let refused = install_for(&other).unwrap_err().to_string();
        assert!(refused.contains("missing totala1.hpi") && refused.contains("chosen in the launcher") && refused.contains("other.toml"), "{refused}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod mod_plan_tests {
    use super::*;

    fn m(id: &str, depends: &[&str]) -> ta_vfs::mods::ModInfo {
        let manifest = ta_vfs::mods::ModManifest {
            id: id.into(), name: id.into(), version: String::new(), description: String::new(), authors: Vec::new(),
            depends: depends.iter().map(|d| d.to_string()).collect(), load_after: Vec::new(), source: String::new(), rename: Default::default(), replaces: Vec::new(), ..Default::default()
        };
        ta_vfs::mods::ModInfo { manifest, path: PathBuf::from(id), kind: ta_vfs::mods::ModKind::Directory }
    }

    fn ids(plan: &ModPlan) -> Vec<&str> { plan.order.iter().map(|m| m.manifest.id.as_str()).collect() }

    /// The mod needs b, which needs c: given b alone, c is missing (the game would refuse them),
    /// and given both, they are mounted in the game's order, whatever order they were given in.
    #[test]
    fn a_mod_is_checked_with_the_whole_chain_it_needs_in_the_games_order() {
        let target = m("t", &["b"]);
        let plan = mod_plan(&target, &[m("b", &["c"])]);
        assert_eq!(plan.missing, ["c"]);
        let plan = mod_plan(&target, &[m("b", &["c"]), m("c", &[])]);
        assert!(plan.missing.is_empty() && plan.problem.is_none(), "{plan:?}");
        assert_eq!(ids(&plan), ["c", "b", "t"]);
        // Mods needing each other: no order the game can make.
        let plan = mod_plan(&m("t", &["b"]), &[m("b", &["t"])]);
        assert!(matches!(plan.problem, Some(ta_vfs::mods::ModError::Cycle(_))), "{plan:?}");
        // A given mod lacking one of its own: the game would not load them together either.
        let plan = mod_plan(&m("t", &[]), &[m("x", &["y"])]);
        assert!(plan.problem.is_some(), "{plan:?}");
        // Nothing needed: the mod alone.
        assert_eq!(ids(&mod_plan(&m("t", &[]), &[])), ["t"]);
    }
}

#[cfg(test)]
mod extraction_tests {
    use super::*;

    #[test]
    fn mod_install_rejects_unsafe_ids_before_unpacking_or_touching_temp_paths() {
        for id in ["../victim", "nested/../../victim", "x:stream", "NUL", ""] {
            let result = mod_install(Path::new("nonexistent.zip"), Path::new("unused"), Some(id.into()), None);
            assert!(result.unwrap_err().to_string().contains("mod id"), "{id}");
        }
    }

    /// A package is named as the launcher names it: without a manifest of its own, by the first
    /// 64 letters and digits of its file's name, `-mod` after one no mod may take (`base.zip` is
    /// `base-mod`, not refused); with one, as that names it, whatever its file is called. The
    /// installed manifest is written over the package's own, its comments and the keys this TA
    /// Reborn does not know kept. (Where an unpacker is installed.)
    #[test]
    fn mod_install_names_a_package_as_the_launcher_does() {
        if ta_vfs::package::Unpacker::find().is_none() { return; }
        let root = std::env::temp_dir().join(format!("ta_tools_mod_install_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mods = root.join("mods");
        let unit: &[u8] = b"[UNITINFO]{UnitName=A;}";
        std::fs::write(root.join("base.zip"), ta_vfs::test_archive::zip(&[("units/a.fbi", unit)])).unwrap();
        mod_install(&root.join("base.zip"), &mods, None, None).unwrap();
        let long = format!("{}.zip", "x".repeat(80));
        std::fs::write(root.join(&long), ta_vfs::test_archive::zip(&[("units/a.fbi", unit)])).unwrap();
        mod_install(&root.join(&long), &mods, None, None).unwrap();
        let manifest: &[u8] = b"# Mine.\nid = \"own-id\"\nname = \"Own\"\nfuture_key = 1\n";
        let files: [(&str, &[u8]); 2] = [("units/a.fbi", unit), ("mod.toml", manifest)];
        std::fs::write(root.join("reborn.zip"), ta_vfs::test_archive::zip(&files)).unwrap();
        mod_install(&root.join("reborn.zip"), &mods, None, None).unwrap();
        let mut ids: Vec<String> = ta_vfs::mods::scan(&mods).0.into_iter().map(|m| m.manifest.id).collect();
        ids.sort();
        assert_eq!(ids, ["base-mod".to_string(), "own-id".to_string(), "x".repeat(64)]);
        let text = std::fs::read_to_string(mods.join("own-id").join("mod.toml")).unwrap();
        assert!(text.starts_with("# Mine.") && text.contains("future_key = 1"), "{text}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn extraction_does_not_write_through_paths_or_hardlinks() {
        let root = std::env::temp_dir().join(format!("ta_extract_security_{}", std::process::id()));
        let out = root.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let canary = root.join("canary");
        std::fs::write(&canary, b"keep").unwrap();
        for path in ["../canary", "..\\canary", "C:/canary", "NUL", "x:stream"] {
            assert!(extract_file(&out, path, b"bad").is_err());
        }
        std::fs::hard_link(&canary, out.join("linked")).unwrap();
        extract_file(&out, "linked", b"new").unwrap();
        assert_eq!(std::fs::read(&canary).unwrap(), b"keep");
        assert_eq!(std::fs::read(out.join("linked")).unwrap(), b"new");
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&root, out.join("escape"));
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(&root, out.join("escape"));
        if linked.is_ok() {
            assert!(extract_file(&out, "escape/canary", b"bad").is_err());
            assert_eq!(std::fs::read(&canary).unwrap(), b"keep");
            std::fs::remove_dir(out.join("escape")).or_else(|_| std::fs::remove_file(out.join("escape"))).unwrap();
        } else {
            eprintln!("symlink test unavailable without platform symlink permission");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// `ta-tools verify`: every file of every archive in `dir` unpacked, and what does not read listed.
/// An archive that does not open is named, and the rest are read all the same; fails when anything
/// did.
fn verify(dir: &Path) -> Result<()> {
    use rayon::prelude::*;
    let archives = archives_in(dir)?;
    let mut damaged = 0;
    for path in &archives {
        let name = path.file_name().unwrap().to_string_lossy();
        let a = match HpiArchive::open(path) {
            Ok(a) => a,
            Err(e) => {
                damaged += 1;
                println!("{name:<16} does not open: {e}");
                continue;
            }
        };
        let failures: Vec<String> = a
            .files()
            .par_iter()
            .filter_map(|f| a.read(f).err().map(|e| format!("  {}: {e}", f.path)))
            .collect();
        let total: u64 = a.files().iter().map(|f| f.size as u64).sum();
        println!(
            "{name:<16} {:>6} files {:>10} KiB  enc={:<5} failures={}",
            a.files().len(),
            total / 1024,
            a.is_encrypted(),
            failures.len()
        );
        for f in failures.iter().take(10) {
            println!("{f}");
        }
        damaged += usize::from(!failures.is_empty());
    }
    anyhow::ensure!(damaged == 0, "{damaged} of {} archives do not read whole", archives.len());
    Ok(())
}

/// `ta-tools overlaps`: the files more than one archive in `dir` holds, by the archives, and which
/// of them hold the same. What does not read is named and left out, and fails the command once the
/// rest is listed.
fn overlaps(dir: &Path) -> Result<()> {
    // file -> [(archive name, content hash)]
    let mut owners: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
    let mut unread = 0;
    for path in archives_in(dir)? {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let a = match HpiArchive::open(&path) {
            Ok(a) => a,
            Err(e) => {
                unread += 1;
                eprintln!("{name}: does not open: {e}");
                continue;
            }
        };
        for f in a.files() {
            match a.read(f) {
                Ok(data) => owners.entry(f.path.to_ascii_lowercase()).or_default().push((name.clone(), fnv1a(&data))),
                Err(e) => {
                    unread += 1;
                    eprintln!("{name}: {}: {e}", f.path);
                }
            }
        }
    }
    let mut by_combo: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    for (file, versions) in owners.iter().filter(|(_, v)| v.len() > 1) {
        let names: Vec<&str> = versions.iter().map(|(n, _)| n.as_str()).collect();
        let entry = by_combo.entry(names.join(" + ")).or_default();
        if versions.iter().all(|(_, h)| *h == versions[0].1) {
            entry.0 += 1;
        } else {
            // Group archives by identical content, e.g. "totala1.hpi=ccdata.ccx | rev31.gp3".
            let mut groups: Vec<(u64, Vec<&str>)> = Vec::new();
            for (n, h) in versions {
                match groups.iter_mut().find(|(gh, _)| gh == h) {
                    Some((_, g)) => g.push(n),
                    None => groups.push((*h, vec![n])),
                }
            }
            let desc: Vec<String> = groups.iter().map(|(_, g)| g.join("=")).collect();
            entry.1.push(format!("{file}  [{}]", desc.join(" | ")));
        }
    }
    for (combo, (identical, differing)) in by_combo {
        println!("{combo}: {identical} identical, {} differ", differing.len());
        for f in differing.iter().take(6) {
            println!("    {f}");
        }
    }
    anyhow::ensure!(unread == 0, "{unread} of the archives and their files do not read: left out of the list");
    Ok(())
}

fn archives_in(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                matches!(e.to_ascii_lowercase().as_str(), "hpi" | "ufo" | "ccx" | "gp3" | "gpf")
            })
        })
        .collect();
    v.sort();
    Ok(v)
}

#[cfg(test)]
mod command_tests {
    /// The command line holds together as clap checks it in a debug build: each flag's name once
    /// in every command, the global ones (`--mod`, `--config`) among them.
    #[test]
    fn the_command_line_is_sound() {
        super::command().debug_assert();
    }

    /// A damaged archive in a folder fails `verify` and `overlaps`, by their exit codes, and keeps
    /// neither from the archives after it; whole ones pass.
    #[test]
    fn a_damaged_archive_fails_the_command_and_hides_no_other() {
        let dir = std::env::temp_dir().join(format!("ta_tools_verify_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["a.hpi", "c.ufo"] {
            ta_vfs::test_archive::write(&dir.join(name), &[("units/tank.fbi", b"[UNITINFO]{}")]);
        }
        super::verify(&dir).unwrap();
        super::overlaps(&dir).unwrap();
        std::fs::write(dir.join("b.hpi"), b"HAPI, and nothing more").unwrap();
        assert_eq!(super::verify(&dir).unwrap_err().to_string(), "1 of 3 archives do not read whole");
        assert!(super::overlaps(&dir).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
