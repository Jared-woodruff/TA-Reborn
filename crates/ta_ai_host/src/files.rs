//! The files under `ai/` a battle's modules may read (the contract's `files`): the battle's content,
//! as the game reads it (its install, TA Reborn's own files, the mods turned on: of a file several
//! have, the one the game reads), and so the same on every computer of a battle, which checks the
//! files under `ai/` alike before it starts. Their paths and sizes are listed as the battle starts;
//! a file's bytes are read when a module first asks for it, and kept for the battle. A module may
//! read [`MAX_READ`] of them in all ([`Reading`]): the game keeps no more for it than that, outside
//! the memory its own allowance holds.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// The largest file a call reads (larger ones are refused): what a call may carry.
pub const MAX_FILE: usize = crate::HOSTCALL_BYTES;
/// The most a module may read of the battle's files in all, each file counted once however often
/// it reads it.
pub const MAX_READ: usize = 32 << 20;

/// Why a file was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// No file there (or it would not read as listed).
    Missing,
    /// Larger than a call carries ([`MAX_FILE`]).
    TooLarge,
    /// It would take what the module has read past [`MAX_READ`].
    TooMuch,
}

/// The files under `ai/` of a battle, shared by its modules.
pub struct AiFiles {
    /// In order, as the game names its files (`ai/default.txt`), each with its size.
    files: Vec<(String, u64)>,
    read: Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>,
    /// What was read, file by file: its bytes, or [`Unread::Missing`].
    kept: Mutex<BTreeMap<String, Result<Arc<[u8]>, Unread>>>,
}

impl AiFiles {
    /// The files listed in `files` (each under `ai/`, as the game names its files, with its size),
    /// read by `read` when first asked for.
    pub fn new(files: Vec<(String, u64)>, read: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) -> Arc<AiFiles> {
        let mut files: Vec<(String, u64)> = files.into_iter().filter(|(p, _)| under_ai(p).as_deref() == Some(p.as_str())).collect();
        files.sort();
        files.dedup_by(|a, b| a.0 == b.0);
        Arc::new(AiFiles { files, read: Box::new(read), kept: Mutex::new(BTreeMap::new()) })
    }

    /// No files (a battle made up for a test, a tool's).
    pub fn none() -> Arc<AiFiles> {
        AiFiles::new(Vec::new(), |_| None)
    }

    /// These files, with these bytes.
    pub fn of(files: Vec<(String, Vec<u8>)>) -> Arc<AiFiles> {
        let listed = files.iter().map(|(p, b)| (p.clone(), b.len() as u64)).collect();
        let files: BTreeMap<String, Vec<u8>> = files.into_iter().collect();
        AiFiles::new(listed, move |p| files.get(p).cloned())
    }

    /// Every file, in order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(p, _)| p.as_str())
    }

    /// The file at `path` (as [`under_ai`] names it), if there is one, it reads as listed, a call
    /// carries it, and it is no larger than `room` (bytes): nothing is read of one refused.
    pub fn read(&self, path: &str, room: usize) -> Result<Arc<[u8]>, Unread> {
        let i = self.files.binary_search_by(|(p, _)| p.as_str().cmp(path)).map_err(|_| Unread::Missing)?;
        let size = self.files[i].1;
        if size > MAX_FILE as u64 {
            return Err(Unread::TooLarge);
        }
        if size > room as u64 {
            return Err(Unread::TooMuch);
        }
        let mut kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.entry(path.to_string())
            .or_insert_with(|| match (self.read)(path) {
                // (One changed since the battle started is as good as gone: what every computer
                // listed is what they read.)
                Some(bytes) if bytes.len() as u64 == size => Ok(Arc::from(bytes)),
                _ => Err(Unread::Missing),
            })
            .clone()
    }
}

/// What a module has read of a battle's files: each file counted once, at most [`MAX_READ`] in all.
#[derive(Debug, Default)]
pub struct Reading {
    read: BTreeSet<String>,
    bytes: usize,
}

impl Reading {
    /// The file at `path` from `files`, counted (once) against what the module may read.
    pub fn read(&mut self, files: &AiFiles, path: &str) -> Result<Arc<[u8]>, Unread> {
        let room = if self.read.contains(path) { usize::MAX } else { MAX_READ - self.bytes };
        let bytes = files.read(path, room)?;
        if self.read.insert(path.to_string()) {
            self.bytes += bytes.len();
        }
        Ok(bytes)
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
        let listed = [("ai/b.txt", 8), ("ai/a.txt", 8), ("units/x.fbi", 11), ("ai/broken.txt", 13), ("ai/huge.bin", MAX_FILE as u64 + 1), ("ai/grown.txt", 3)];
        let files = AiFiles::new(listed.iter().map(|&(p, n)| (p.to_string(), n)).collect(), move |p| {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            match p {
                "ai/broken.txt" => None,
                "ai/huge.bin" => unreachable!("not read: its size refuses it"),
                _ => Some(p.as_bytes().to_vec()),
            }
        });
        assert_eq!(files.paths().collect::<Vec<_>>(), ["ai/a.txt", "ai/b.txt", "ai/broken.txt", "ai/grown.txt", "ai/huge.bin"], "in order, under ai/ alone");
        for _ in 0..2 {
            assert_eq!(files.read("ai/a.txt", usize::MAX).as_deref(), Ok(&b"ai/a.txt"[..]));
            assert_eq!(files.read("ai/broken.txt", usize::MAX), Err(Unread::Missing));
            assert_eq!(files.read("ai/huge.bin", usize::MAX), Err(Unread::TooLarge), "too large: not read");
            assert_eq!(files.read("ai/grown.txt", usize::MAX), Err(Unread::Missing), "not as listed");
            assert_eq!(files.read("ai/b.txt", 7), Err(Unread::TooMuch), "past the room given: not read");
        }
        assert_eq!(files.read("ai/c.txt", usize::MAX), Err(Unread::Missing), "not listed: not read");
        assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), 3, "each listed file read once, none refused");
    }

    /// A module reads up to its allowance, each file counted once, and the game keeps no more for
    /// it; another module has an allowance of its own.
    #[test]
    fn a_modules_reading_is_held_to_its_allowance() {
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = reads.clone();
        const TWELVE: usize = 12 << 20;
        let listed = ["ai/a.bin", "ai/b.bin", "ai/c.bin"].map(|p| (p.to_string(), TWELVE as u64));
        let files = AiFiles::new(listed.to_vec(), move |_| {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Some(vec![7; TWELVE])
        });
        let mut one = Reading::default();
        assert!(one.read(&files, "ai/a.bin").is_ok());
        assert!(one.read(&files, "ai/b.bin").is_ok());
        assert_eq!(one.read(&files, "ai/c.bin").err(), Some(Unread::TooMuch), "36 MiB of {MAX_READ}");
        assert!(one.read(&files, "ai/a.bin").is_ok(), "read before: counted once");
        assert_eq!(one.read(&files, "ai/c.bin").err(), Some(Unread::TooMuch));
        assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), 2, "nothing read past the allowance");
        let mut another = Reading::default();
        assert!(another.read(&files, "ai/c.bin").is_ok(), "an allowance of its own");
        assert!(another.read(&files, "ai/a.bin").is_ok());
        assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), 3, "a file kept is shared");
    }
}
