//! Modules as compiled, kept on disk ([`keep_in`]) so that a battle starts without compiling
//! them again: the starter kit takes Cranelift a third of a second, each time the game is started.
//!
//! A module is kept under its digest (its frames counted, as it is compiled) and the engine's
//! (wasmtime's own: its version, its settings, the processor), in a file of the module as wasmtime
//! serializes it, after a digest of that: a file cut short or changed is not loaded, but removed
//! and the module compiled again. The [`KEPT_MOST`] last used are kept.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sha2::{Digest, Sha256};
use wasmtime::component::Component;

/// The most modules kept: those last used.
pub const KEPT_MOST: usize = 16;

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Keeps the modules compiled from now on in `dir` (once: the first folder given stays).
pub fn keep_in(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// Where a module of `bytes` compiled by `engine` is kept, if modules are.
fn place(engine: &wasmtime::Engine, bytes: &[u8]) -> Option<PathBuf> {
    let dir = DIR.get()?;
    let mut hasher = std::hash::DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut hasher);
    let digest = Sha256::digest(bytes);
    let name: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
    Some(dir.join(format!("{name}-{:016x}.cwasm", hasher.finish())))
}

/// The module of `bytes` as compiled by `engine` before, when it is kept and whole.
pub(crate) fn find(engine: &wasmtime::Engine, bytes: &[u8]) -> Option<Component> {
    let path = place(engine, bytes)?;
    let file = std::fs::read(&path).ok()?;
    let whole = file.split_at_checked(32).filter(|(sum, artifact)| Sha256::digest(artifact)[..] == **sum);
    let Some((_, artifact)) = whole else {
        log::warn!("{}: not as it was kept; compiling the module again", path.display());
        let _ = std::fs::remove_file(&path);
        return None;
    };
    // SAFETY: these are the bytes `Component::serialize` gave for this module, compiled by an
    // engine of this configuration (the file's name has both digests), and whole (their own
    // digest is as it was written); wasmtime checks again that the engine is the one they were
    // made by.
    match unsafe { Component::deserialize(engine, artifact) } {
        Ok(component) => {
            // (Last used now: kept the longer.)
            let _ = std::fs::File::options().append(true).open(&path).and_then(|f| f.set_modified(std::time::SystemTime::now()));
            Some(component)
        }
        Err(e) => {
            log::warn!("{}: {e:#}; compiling the module again", path.display());
            let _ = std::fs::remove_file(&path);
            None
        }
    }
}

/// Keeps `component`, the module of `bytes` as `engine` compiled it, for the next time; those
/// used least lately past [`KEPT_MOST`] are removed.
pub(crate) fn keep(engine: &wasmtime::Engine, bytes: &[u8], component: &Component) {
    let Some(path) = place(engine, bytes) else { return };
    let artifact = match component.serialize() {
        Ok(a) => a,
        Err(e) => {
            log::warn!("a module compiled could not be kept: {e:#}");
            return;
        }
    };
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
        // (Written beside it under a name of this process's, then renamed: two games on one
        // computer, a host and a player joining, may keep the same module at once.)
        let part = path.with_extension(format!("{}.part", std::process::id()));
        let mut file = Sha256::digest(&artifact).to_vec();
        file.extend_from_slice(&artifact);
        std::fs::write(&part, &file).and_then(|()| std::fs::rename(&part, &path)).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
    });
    match written {
        Ok(()) => prune(path.parent().unwrap_or(Path::new("."))),
        Err(e) => log::warn!("{}: {e}; the module is compiled again next time", path.display()),
    }
}

/// Removes the modules kept in `dir` past the [`KEPT_MOST`] last used, and what a game that
/// stopped while writing one left (a day on).
fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let now = std::time::SystemTime::now();
    let mut kept: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else { continue };
        match path.extension().and_then(|x| x.to_str()) {
            Some("cwasm") => kept.push((modified, path)),
            Some("part") if now.duration_since(modified).is_ok_and(|age| age.as_secs() > 24 * 60 * 60) => {
                let _ = std::fs::remove_file(path);
            }
            _ => {}
        }
    }
    kept.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old) in kept.into_iter().skip(KEPT_MOST) {
        let _ = std::fs::remove_file(old);
    }
}
