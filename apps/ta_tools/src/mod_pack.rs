//! `ta-tools mod pack <folder>`: a mod's folder as a ZIP to publish. The mod is checked first, as
//! `validate-mod` checks it, and refused when errors count against it (`--force` packs it all the
//! same). The ZIP, `<id>-<version>.zip`, holds the mod's `mod.toml` at its top and what an install
//! of the folder keeps, laid out as the folder has it: TA's folders and archives, its documents
//! and its pictures; no sources, programs or settings. It is then proved: unpacked as the launcher
//! unpacks a download (with 7-Zip or the system's tar, where there is one), planned and installed
//! by `ta_vfs::package` into a scratch folder, and what that keeps compared with what the folder's
//! own plan keeps, file by file. A package that would install otherwise is never left behind.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use sha2::Digest;
use ta_data::validation::{Severity, Status};
use ta_vfs::package::{self, Plan};

/// Packs the mod in `folder` into `out` (the current folder by default); see the module's
/// documentation.
pub fn run(folder: &Path, out: Option<&Path>, force: bool) -> Result<()> {
    let manifest = manifest_of(folder)?;
    let report = crate::check_mod(folder)?;
    println!("{}", summary(&report));
    if let Some(why) = refusal(&report) {
        if !force {
            bail!("{why}: not packed (`ta-tools validate-mod {}` tells all; --force packs it all the same)", folder.display());
        }
        println!("Packed all the same (--force): {why}.");
    }
    let out = match out { Some(out) => out.to_path_buf(), None => std::env::current_dir()? };
    let packed = pack(folder, &manifest, &out)?;
    println!("\nPacked {} {} into {}", manifest.name, manifest.version, packed.zip.display());
    print_contents(&packed);
    if !packed.left_out.is_empty() {
        println!("Left out (an install would not keep them):");
        for what in &packed.left_out {
            println!("  {what}");
        }
    }
    println!("{} files, {} ({} unpacked)", packed.files.len(), size_words(packed.size), size_words(packed.files.iter().map(|f| f.1).sum()));
    println!("SHA-256 {}", packed.sha256);
    println!("Proved: unpacked with {} and installed as the launcher installs it, it keeps the {} files the folder's own install keeps.", packed.unpacked_with, packed.files.len());
    Ok(())
}

/// What [`pack`] made.
pub struct Packed {
    pub zip: PathBuf,
    /// Each file in it, by its path there, with its size and its packed size.
    pub files: Vec<(String, u64, u64)>,
    /// What the folder holds that an install leaves out (`package::Plan::skipped`'s words).
    pub left_out: Vec<String>,
    pub size: u64,
    pub sha256: String,
    /// What unpacked it to prove it: the launcher's unpacker, or this tool's own reader.
    pub unpacked_with: &'static str,
}

/// The mod's manifest, as the game reads it, with what a package needs: a version.
fn manifest_of(folder: &Path) -> Result<ta_vfs::mods::ModManifest> {
    anyhow::ensure!(folder.is_dir(), "{} is not a folder: give the mod's folder, the one with its mod.toml", folder.display());
    anyhow::ensure!(ta_vfs::mods::manifest_path(folder).is_file(), "{} has no mod.toml: a published mod names itself in one (`ta-tools mod new` makes one; docs/MODDING.md, \"The mod.toml manifest\")", folder.display());
    let info = ta_vfs::mods::read_mod(folder).map_err(|e| anyhow::anyhow!("the game leaves this mod out: {e}"))?.context("the mod does not read")?;
    let manifest = info.manifest;
    anyhow::ensure!(!manifest.version.trim().is_empty(), "its mod.toml gives no version: a published mod needs one (version = \"1.0\"), which the launcher compares to tell an update");
    Ok(manifest)
}

/// Why the check's report keeps the mod from being packed, if it does: errors counting against it,
/// or a check left incomplete (a dependency not given with `--mod`).
fn refusal(report: &ta_data::validation::Report) -> Option<String> {
    match report.status() {
        Status::Errors => Some(format!("{} errors count against the mod", report.counted(Severity::Error))),
        Status::Incomplete => Some("the check is incomplete (give each mod it depends on with --mod)".to_string()),
        _ => None,
    }
}

/// The check's verdict in a few lines: what counts against the mod, its errors and warnings one a
/// line.
fn summary(report: &ta_data::validation::Report) -> String {
    let verdict = match report.status() {
        Status::Clean => "nothing counts against it",
        Status::Empty => "it holds nothing the checks read",
        Status::Issues => "warnings count against it",
        Status::Errors => "errors count against it",
        Status::Incomplete => "the check is incomplete",
    };
    let (errors, warnings, notes) = (report.counted(Severity::Error), report.counted(Severity::Warning), report.counted(Severity::Info));
    let inherited = report.issues.iter().filter(|i| !i.affects_status).count();
    let mut text = format!("Check: {verdict} ({errors} errors, {warnings} warnings, {notes} notes; {inherited} more there without it)");
    const SHOWN: usize = 20;
    let counted: Vec<_> = report.issues.iter().filter(|i| i.affects_status && i.severity != Severity::Info).collect();
    for issue in counted.iter().take(SHOWN) {
        let level = if issue.severity == Severity::Error { "error" } else { "warning" };
        let place = if issue.path.is_empty() { String::new() } else { format!("{}: ", issue.path) };
        text.push_str(&format!("\n  {level} [{}] {place}{}", issue.code, issue.message));
    }
    if counted.len() > SHOWN {
        text.push_str(&format!("\n  ... and {} more", counted.len() - SHOWN));
    }
    text
}

/// Writes the ZIP of the mod in `folder` (its manifest `manifest`) into `out`, proves it, and
/// tells what went in.
pub fn pack(folder: &Path, manifest: &ta_vfs::mods::ModManifest, out: &Path) -> Result<Packed> {
    let plan = package::plan(folder).map_err(|e| anyhow::anyhow!("{}: {e}", folder.display()))?;
    let root = std::fs::canonicalize(folder)?;
    if std::fs::canonicalize(&plan.root)? != root {
        bail!("the mod's content is in {}, not at its folder's top: the game reads a mod's folder from its top", plan.root.display());
    }
    std::fs::create_dir_all(out).with_context(|| out.display().to_string())?;
    if std::fs::canonicalize(out)?.starts_with(&root) {
        bail!("{} is in the mod's own folder: give --out a folder outside it", out.display());
    }
    let files = kept(&plan)?;
    let zip = out.join(file_name(&manifest.id, &manifest.version));
    let partial = out.join(format!(".{}.partial", file_name(&manifest.id, &manifest.version)));
    // The manifest first, then the rest in order.
    let mut entries: Vec<crate::zip::Entry> = Vec::new();
    for (name, source) in files.iter().filter(|(name, _)| *name == "mod.toml").chain(files.iter().filter(|(name, _)| *name != "mod.toml")) {
        entries.push(crate::zip::Entry { name: name.clone(), source });
    }
    let written = crate::zip::write(&partial, &entries);
    let proved = written.and_then(|written| prove(&partial, &files, manifest, &plan.replaces).map(|with| (written, with)));
    let (written, unpacked_with) = match proved {
        Ok(done) => done,
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            return Err(error);
        }
    };
    std::fs::rename(&partial, &zip).with_context(|| zip.display().to_string())?;
    let size = std::fs::metadata(&zip)?.len();
    let sha256 = sha256(&zip)?;
    let mut left_out = plan.skipped.clone();
    left_out.sort();
    Ok(Packed { zip, files: written.files, left_out, size, sha256, unpacked_with })
}

/// The ZIP's file name: `<id>-<version>.zip`, the version's characters a file name may not hold
/// (or that would read as another folder) as hyphens.
fn file_name(id: &str, version: &str) -> String {
    let version: String = version.trim().chars().map(|c| if c.is_alphanumeric() || ".-_+".contains(c) { c } else { '-' }).collect();
    format!("{id}-{}.zip", version.trim_matches(['.', '-']))
}

/// What an install of the planned content keeps, by each file's path in it (from the plan's root,
/// `/` between folders): the manifest, the archives, every file of the TA folders (but the
/// operating systems' own leavings, `Thumbs.db` and the like, which the game never reads), the
/// documents and the pictures; and the empty placeholders beside them, which blank the original
/// game's archives of their names as the game mounts the folder (an install names those in the
/// mod's manifest, `replaces`, in their place).
fn kept(plan: &Plan) -> Result<BTreeMap<String, PathBuf>> {
    let mut files = BTreeMap::new();
    let mut keep = |path: &Path| -> Result<()> {
        let relative = path.strip_prefix(&plan.root).with_context(|| path.display().to_string())?;
        let name = relative.components().map(|c| c.as_os_str().to_str().map(str::to_string).with_context(|| format!("{}: a name that is not Unicode", path.display()))).collect::<Result<Vec<_>>>()?.join("/");
        files.insert(name, path.to_path_buf());
        Ok(())
    };
    let manifest = ta_vfs::mods::manifest_path(&plan.root);
    if manifest.is_file() {
        keep(&manifest)?;
    }
    for path in plan.archives.iter().chain(&plan.placeholders).chain(&plan.docs).chain(plan.media.iter().map(|(path, _)| path)) {
        keep(path)?;
    }
    for folder in &plan.folders {
        for path in files_in(folder)? {
            keep(&path)?;
        }
    }
    Ok(files)
}

/// Every file in `folder` and its folders, in order (links are refused by the plan before).
fn files_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).with_context(|| dir.display().to_string())? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if !path.file_name().is_some_and(|n| ["thumbs.db", "desktop.ini", ".ds_store"].contains(&n.to_string_lossy().to_lowercase().as_str())) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Proves the ZIP at `zip`: unpacked (as the launcher unpacks downloads where it can), its content
/// planned as an install plans it must keep what the folder's plan keeps (`files`), file for file,
/// and it must install as the mod (`manifest`'s id and version), replacing the original game's
/// archives the folder does (those its manifest names, and those its empty placeholders blank,
/// `placeholders`). What unpacked it.
fn prove(zip: &Path, files: &BTreeMap<String, PathBuf>, manifest: &ta_vfs::mods::ModManifest, placeholders: &[String]) -> Result<&'static str> {
    let scratch = Scratch::new()?;
    let unpacked = scratch.0.join("unpacked");
    let with = match package::Unpacker::find() {
        Some(unpacker) => {
            unpacker.unpack(zip, &unpacked).map_err(|e| anyhow::anyhow!("the package does not unpack: {e}"))?;
            unpacker.name()
        }
        None => {
            std::fs::create_dir_all(&unpacked)?;
            crate::zip::extract(zip, &unpacked)?;
            "ta-tools' own reader (no 7-Zip or bsdtar found)"
        }
    };
    let plan = package::plan(&unpacked).map_err(|e| anyhow::anyhow!("the package would not install: {e}"))?;
    if std::fs::canonicalize(&plan.root)? != std::fs::canonicalize(&unpacked)? {
        bail!("an install would take the package's content from {}, not its top", plan.root.strip_prefix(&unpacked).unwrap_or(&plan.root).display());
    }
    let installs = kept(&plan)?;
    let missing: Vec<&String> = files.keys().filter(|name| !installs.contains_key(*name)).collect();
    let extra: Vec<&String> = installs.keys().filter(|name| !files.contains_key(*name)).collect();
    if !missing.is_empty() || !extra.is_empty() {
        bail!("an install of the package would keep other files than the folder's: {}{}", list("missing", &missing), list("added", &extra));
    }
    for (name, source) in files {
        if !same_contents(source, &installs[name])? {
            bail!("{name} is not in the package as it is in the folder");
        }
    }
    // (Installed, as `mod-install` and the launcher install it: it names the mod it is.)
    let own = plan.authored.clone().context("the package's mod.toml does not read")?;
    let installed = package::install(&plan, &own, &scratch.0.join("mods")).map_err(|e| anyhow::anyhow!("the package would not install: {e}"))?;
    let read = ta_vfs::mods::read_mod(&installed).map_err(|e| anyhow::anyhow!("{e}"))?.context("the installed mod does not read")?;
    if (read.manifest.id.as_str(), read.manifest.version.as_str()) != (manifest.id.as_str(), manifest.version.as_str()) {
        bail!("installed, the package is {} {}, not {} {}", read.manifest.id, read.manifest.version, manifest.id, manifest.version);
    }
    let names = |list: &mut dyn Iterator<Item = &String>| -> Vec<String> {
        let mut names: Vec<String> = list.map(|name| name.to_lowercase()).collect();
        names.sort();
        names.dedup();
        names
    };
    let (wanted, got) = (names(&mut manifest.replaces.iter().chain(placeholders)), names(&mut read.manifest.replaces.iter()));
    if wanted != got {
        let said = |names: &[String]| if names.is_empty() { "none".to_string() } else { names.join(", ") };
        bail!("installed, the package replaces {} of the original game's archives, where the folder replaces {}", said(&got), said(&wanted));
    }
    Ok(with)
}

fn list(what: &str, names: &[&String]) -> String {
    if names.is_empty() {
        return String::new();
    }
    let shown: Vec<&str> = names.iter().take(10).map(|n| n.as_str()).collect();
    format!("{what} {}{} ", shown.join(", "), if names.len() > 10 { ", ..." } else { "" })
}

/// A scratch folder of its own, removed however the proof ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch> {
        loop {
            let path = std::env::temp_dir().join(format!("ta-pack-{}", ta_config::profiles::new_id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Scratch(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn same_contents(a: &Path, b: &Path) -> Result<bool> {
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

fn sha256(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = sha2::Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Prints what went in: every file of a small mod; a large one's by folder.
fn print_contents(packed: &Packed) {
    const EVERY_FILE_UP_TO: usize = 40;
    if packed.files.len() <= EVERY_FILE_UP_TO {
        for (name, size, _) in &packed.files {
            println!("  {name} ({})", size_words(*size));
        }
        return;
    }
    let mut folders: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    for (name, size, _) in &packed.files {
        let top = match name.split_once('/') { Some((top, _)) => format!("{top}/"), None => name.clone() };
        let entry = folders.entry(top).or_default();
        entry.0 += 1;
        entry.1 += size;
    }
    for (top, (count, size)) in folders {
        if top.ends_with('/') {
            println!("  {top} ({count} files, {})", size_words(size));
        } else {
            println!("  {top} ({})", size_words(size));
        }
    }
}

fn size_words(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 30 => format!("{:.2} GB", b as f64 / (1u64 << 30) as f64),
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.1} KB", b as f64 / 1024.0),
        b => format!("{b} bytes"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ta_mod_pack_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn manifest(folder: &Path) -> ta_vfs::mods::ModManifest {
        manifest_of(folder).unwrap()
    }

    /// A new mod, with what a maker's folder gathers beside it (a source, a program, a scratch
    /// folder, an operating system's leavings), packs into `<id>-<version>.zip` holding its
    /// manifest at the top and what an install keeps, as the folder lays it out, and nothing else.
    #[test]
    fn a_mod_packs_into_what_an_install_keeps() {
        let root = scratch("keeps");
        let folder = root.join("Starter");
        crate::mod_new::run(&folder, Some("starter".into()), None).unwrap();
        write(&folder.join("sources/sprinter.bos"), b"piece base;");
        write(&folder.join("build.exe"), b"MZ");
        write(&folder.join("units/Thumbs.db"), b"junk");
        write(&folder.join("media/banner.png"), b"\x89PNG not really");
        write(&folder.join("CHANGES.txt"), b"0.1: the first");
        write(&folder.join("mutators/siege.toml"), b"name = \"Long Siege\"\n\n[mutators]\nresources = 8\n");
        let packed = pack(&folder, &manifest(&folder), &root.join("out")).unwrap();
        assert_eq!(packed.zip, root.join("out").join("starter-0.1.zip"));
        let names: Vec<&str> = packed.files.iter().map(|(name, _, _)| name.as_str()).collect();
        assert_eq!(names, ["mod.toml", "CHANGES.txt", "README.md", "download/sprinter.tdf", "media/banner.png", "mutators/siege.toml", "unitpics/sprinter.pcx", "units/sprinter.fbi", "weapons/sprinter.tdf"]);
        assert!(packed.left_out.iter().any(|w| w.contains("build.exe")) && packed.left_out.iter().any(|w| w.contains("sources")), "{:?}", packed.left_out);
        assert_eq!(packed.sha256.len(), 64);
        // (What is in it is the folder's, byte for byte.)
        let unpacked = root.join("unpacked");
        crate::zip::extract(&packed.zip, &unpacked).unwrap();
        assert_eq!(std::fs::read(unpacked.join("units/sprinter.fbi")).unwrap(), std::fs::read(folder.join("units/sprinter.fbi")).unwrap());
        assert!(!unpacked.join("units/Thumbs.db").exists() && !unpacked.join("sources").exists() && !unpacked.join("build.exe").exists());
        // Packed again, it replaces the first, and leaves nothing else behind.
        pack(&folder, &manifest(&folder), &root.join("out")).unwrap();
        let out: Vec<String> = std::fs::read_dir(root.join("out")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(out, ["starter-0.1.zip"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An empty placeholder beside the content blanks the original game's archive of its name, as
    /// the game mounts the folder: the package keeps it, and installs as a mod replacing that
    /// archive. A package without it, which would install another game, is refused by the proof.
    #[test]
    fn a_placeholder_is_packed_and_installs_as_what_it_blanks() {
        let root = scratch("placeholder");
        let folder = root.join("Starter");
        crate::mod_new::run(&folder, Some("starter".into()), None).unwrap();
        write(&folder.join("btdata.ccx"), b"");
        let packed = pack(&folder, &manifest(&folder), &root.join("out")).unwrap();
        assert!(packed.files.iter().any(|(name, _, _)| name == "btdata.ccx"), "{:?}", packed.files);
        let bare = root.join("Bare");
        crate::mod_new::run(&bare, Some("starter".into()), None).unwrap();
        let without = pack(&bare, &manifest(&bare), &root.join("bare_out")).unwrap();
        let blanked = package::plan(&folder).unwrap().replaces;
        assert_eq!(blanked, ["btdata.ccx"]);
        let refused = prove(&without.zip, &kept(&package::plan(&bare).unwrap()).unwrap(), &manifest(&bare), &blanked).unwrap_err().to_string();
        assert!(refused.contains("replaces none") && refused.contains("btdata.ccx"), "{refused}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A folder without a manifest, or a version, is refused; so is a ZIP written into the mod's
    /// own folder; the file is named after the version, whatever it holds.
    #[test]
    fn what_cannot_be_published_is_refused() {
        let root = scratch("refused");
        let bare = root.join("bare");
        write(&bare.join("units/x.fbi"), b"[UNITINFO]{UnitName=X;}");
        assert!(manifest_of(&bare).unwrap_err().to_string().contains("no mod.toml"));
        write(&bare.join("mod.toml"), b"id = \"bare\"\nname = \"Bare\"\n");
        assert!(manifest_of(&bare).unwrap_err().to_string().contains("no version"));
        let folder = root.join("Starter");
        crate::mod_new::run(&folder, Some("starter".into()), None).unwrap();
        let inside = pack(&folder, &manifest(&folder), &folder.join("dist")).err().unwrap().to_string();
        assert!(inside.contains("outside it"), "{inside}");
        assert_eq!(file_name("my-mod", "1.0 beta/2"), "my-mod-1.0-beta-2.zip");
        assert_eq!(file_name("my-mod", " v2 "), "my-mod-v2.zip");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The check's verdict refuses a mod when errors count against it, or when it is
    /// incomplete; warnings and notes alone do not, and those there without the mod never do.
    #[test]
    fn errors_counting_against_a_mod_keep_it_from_being_packed() {
        use ta_data::validation::{Issue, Report};
        let issue = |severity, affects_status| Issue { severity, affects_status, code: "x.y".into(), message: "words".into(), ..Default::default() };
        let report = |issues| Report { complete: true, issues, ..Default::default() };
        assert!(refusal(&report(vec![])).is_none());
        assert!(refusal(&report(vec![issue(Severity::Warning, true), issue(Severity::Info, true), issue(Severity::Error, false)])).is_none());
        assert!(refusal(&report(vec![issue(Severity::Error, true)])).unwrap().contains("1 errors"));
        assert!(refusal(&Report { complete: false, ..Default::default() }).unwrap().contains("incomplete"));
        let text = summary(&report(vec![issue(Severity::Error, true), issue(Severity::Error, false)]));
        assert!(text.contains("errors count against it") && text.contains("1 more there without it") && text.contains("error [x.y] words"), "{text}");
    }
}
