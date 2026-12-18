//! The files under `ai/` a battle's modules may read (the contract's `files`): the battle's content,
//! as the game reads it (its install, TA Reborn's own files, the mods turned on: of a file several
//! have, the one the game reads), and so the same on every computer of a battle, which checks the
//! files under `ai/` alike before it starts. Their paths are listed as the battle starts; a file's
//! bytes are read when a module first asks for it, and kept for the battle.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The largest file a call reads (larger ones are refused): what a call may carry.
pub const MAX_FILE: usize = crate::HOSTCALL_BYTES;

/// Why a file was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// No file there (or it would not read).
    Missing,
    /// Larger than a call carries ([`MAX_FILE`]).
    TooLarge,
}

/// The files under `ai/` of a battle, shared by its modules.
pub struct AiFiles {
    /// In order, as the game names its files (`ai/default.txt`).
    paths: Vec<String>,
    read: Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>,
    /// What was read, file by file (a file too large not kept).
    kept: Mutex<BTreeMap<String, Result<Arc<[u8]>, Unread>>>,
}

impl AiFiles {
    /// The files at `paths` (each under `ai/`, as the game names its files), read by `read` when
    /// first asked for.
    pub fn new(paths: Vec<String>, read: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) -> Arc<AiFiles> {
        let mut paths: Vec<String> = paths.into_iter().filter(|p| under_ai(p).as_deref() == Some(p.as_str())).collect();
        paths.sort();
        paths.dedup();
        Arc::new(AiFiles { paths, read: Box::new(read), kept: Mutex::new(BTreeMap::new()) })
    }

    /// No files (a battle made up for a test, a tool's).
    pub fn none() -> Arc<AiFiles> {
        AiFiles::new(Vec::new(), |_| None)
    }

    /// These files, with these bytes.
    pub fn of(files: Vec<(String, Vec<u8>)>) -> Arc<AiFiles> {
        let paths = files.iter().map(|(p, _)| p.clone()).collect();
        let files: BTreeMap<String, Vec<u8>> = files.into_iter().collect();
        AiFiles::new(paths, move |p| files.get(p).cloned())
    }

    /// Every file, in order.
    pub fn paths(&self) -> &[String] {
        &self.paths
    }

    /// The file at `path` (as [`under_ai`] names it), if there is one, it reads and a call
    /// carries it.
    pub fn read(&self, path: &str) -> Result<Arc<[u8]>, Unread> {
        self.paths.binary_search_by(|p| p.as_str().cmp(path)).map_err(|_| Unread::Missing)?;
        let mut kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.entry(path.to_string())
            .or_insert_with(|| match (self.read)(path) {
                None => Err(Unread::Missing),
                Some(bytes) if bytes.len() > MAX_FILE => Err(Unread::TooLarge),
                Some(bytes) => Ok(Arc::from(bytes)),
            })
            .clone()
    }
}

/// `path` as the game names its files (in lower case, `/` between folders), if it is one under
/// `ai/`: none outside it, or with an empty, `.` or `..` part.
pub fn under_ai(path: &str) -> Option<String> {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let rest = path.strip_prefix("ai/")?;
    if rest.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        return None;
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_taken_under_ai_alone() {
        assert_eq!(under_ai("ai/default.txt").as_deref(), Some("ai/default.txt"));
        assert_eq!(under_ai(r"AI\Tables\Weights.BIN").as_deref(), Some("ai/tables/weights.bin"));
        for outside in ["default.txt", "ai/", "ai", "/ai/default.txt", "ai//default.txt", "ai/./default.txt", "ai/../units/armcom.fbi", "ai/tables/..", "units/ai/x"] {
            assert_eq!(under_ai(outside), None, "{outside}");
        }
    }

    #[test]
    fn a_file_is_read_once_and_kept() {
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = reads.clone();
        let files = AiFiles::new(vec!["ai/b.txt".into(), "ai/a.txt".into(), "units/x.fbi".into(), "ai/broken.txt".into(), "ai/huge.bin".into()], move |p| {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            match p {
                "ai/broken.txt" => None,
                "ai/huge.bin" => Some(vec![0; MAX_FILE + 1]),
                _ => Some(p.as_bytes().to_vec()),
            }
        });
        assert_eq!(files.paths(), ["ai/a.txt", "ai/b.txt", "ai/broken.txt", "ai/huge.bin"], "in order, under ai/ alone");
        for _ in 0..2 {
            assert_eq!(files.read("ai/a.txt").as_deref(), Ok(&b"ai/a.txt"[..]));
            assert_eq!(files.read("ai/broken.txt"), Err(Unread::Missing));
            assert_eq!(files.read("ai/huge.bin"), Err(Unread::TooLarge), "too large: not kept, and not read again");
        }
        assert_eq!(files.read("ai/c.txt"), Err(Unread::Missing), "not listed: not read");
        assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), 3, "each listed file read once");
    }
}
