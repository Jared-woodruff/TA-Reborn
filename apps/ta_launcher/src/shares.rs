//! Which of the mods on hold the same files, for the load order's rows: how many each two of
//! them share, counted from each mod's own files, read once and kept until the mods are looked
//! through again. The order they load in does not come into it (it says whose copy is played):
//! a mod moved turns the rows' words over at once, with nothing to work out.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
use std::thread::JoinHandle;

use ta_vfs::mods::ModInfo;

use crate::modlist::ModList;

/// Which of the other mods on a mod shares files with, as far as it is known.
#[derive(Clone, Debug, PartialEq)]
pub enum Shared {
    /// Being worked out.
    Working,
    /// It could not be worked out (the mod could not be read).
    Unknown,
    /// The mods before it whose files it replaces, and those after it replacing its own, by id,
    /// with how many, the most first. (Each counted whether or not its copy is the one played: of
    /// three mods holding one file, the last goes over the first's copy as well as the middle one's.)
    Known { over: Vec<(String, usize)>, under: Vec<(String, usize)> },
}

/// What is known from one look through the mods folders.
#[derive(Clone, Default)]
struct Known {
    /// The look ([`ModList::look`]).
    look: u64,
    /// The mods whose files are read: whether they could be, and the files, each a number made of
    /// its path.
    files: BTreeMap<String, Option<Arc<[u64]>>>,
    /// How many files a mod holds that another holds too, by the other's id (said of both).
    pairs: BTreeMap<String, BTreeMap<String, usize>>,
}

/// The mods' shared files, worked out on a worker as the mods on change.
#[derive(Default)]
pub struct Shares {
    known: Arc<Known>,
    /// The look and the mods on last asked about: known, or being worked out.
    asked: Option<(u64, BTreeSet<String>)>,
    running: Option<(mpsc::Receiver<Known>, JoinHandle<()>)>,
    stop: Arc<AtomicBool>,
    /// How many mods the worker was given to read, one look after another.
    #[cfg(test)]
    pub read: usize,
}

impl Shares {
    /// Works out what is not known of the mods `on` (one question at a time: what changes
    /// meanwhile is asked after it). What was known stays to be shown until it is.
    pub fn ask(&mut self, ctx: &egui::Context, mods: &ModList, on: &[String]) {
        if self.running.is_some() { return; }
        if self.asked.as_ref().is_some_and(|(look, asked)| *look == mods.look && asked.len() == on.len() && on.iter().all(|id| asked.contains(id))) { return; }
        self.asked = Some((mods.look, on.iter().cloned().collect()));
        let before = self.known.clone();
        let anew = before.look != mods.look;
        let read: Vec<ModInfo> = on.iter().filter(|id| anew || !before.files.contains_key(*id)).filter_map(|id| mods.get(id)).map(|entry| entry.info.clone()).collect();
        if read.is_empty() { return; }
        #[cfg(test)]
        { self.read += read.len(); }
        let (send, receive) = mpsc::channel();
        let (look, ctx, stop) = (mods.look, ctx.clone(), self.stop.clone());
        let worker = std::thread::Builder::new().name("shared files".into()).spawn(move || {
            let mut known = if anew { Known { look, ..Default::default() } } else { (*before).clone() };
            let mut index = known.index();
            for info in read {
                if stop.load(Ordering::Relaxed) { return; }
                let files = std::panic::catch_unwind(|| files_of(&info)).unwrap_or(None);
                known.add(&info.manifest.id, files, &mut index);
            }
            let _ = send.send(known);
            ctx.request_repaint();
        });
        match worker {
            Ok(worker) => self.running = Some((receive, worker)),
            Err(error) => log::warn!("the mods' shared files could not be worked out: {error}"),
        }
    }

    /// Takes in an answer.
    pub fn poll(&mut self) {
        let Some((receive, _)) = &self.running else { return };
        let answer = receive.try_recv();
        if matches!(answer, Err(mpsc::TryRecvError::Empty)) { return; }
        if let Some((_, worker)) = self.running.take() { let _ = worker.join(); }
        if let Ok(known) = answer { self.known = Arc::new(known); }
    }

    /// Nothing is being worked out.
    pub fn idle(&self) -> bool { self.running.is_none() }

    /// The files of every mod in `on` that is installed are known: one that shares none shares none.
    pub fn whole(&self, mods: &ModList, on: &[String]) -> bool {
        on.iter().all(|id| self.known.files.contains_key(id) || mods.get(id).is_none())
    }

    /// What the mod `id` shares with the others on, each loading at its `place`; `whole`: everything
    /// that is to be known is ([`Self::whole`]).
    pub fn of(&self, id: &str, place: &BTreeMap<&str, usize>, whole: bool) -> Shared {
        let Some(at) = place.get(id) else { return Shared::Unknown };
        match self.known.files.get(id) {
            None => return Shared::Working,
            Some(None) => return Shared::Unknown,
            Some(Some(_)) => {}
        }
        let (mut over, mut under) = (Vec::new(), Vec::new());
        for (other, count) in self.known.pairs.get(id).into_iter().flatten() {
            let Some(there) = place.get(other.as_str()) else { continue };
            if there < at { &mut over } else { &mut under }.push((other.clone(), *count));
        }
        if over.is_empty() && under.is_empty() && !whole { return Shared::Working; }
        for shared in [&mut over, &mut under] { shared.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0))); }
        Shared::Known { over, under }
    }
}

impl Drop for Shares {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some((_, worker)) = self.running.take() { let _ = worker.join(); }
    }
}

impl Known {
    /// The mods holding each file, by its number.
    fn index(&self) -> HashMap<u64, Vec<String>> {
        let mut index: HashMap<u64, Vec<String>> = HashMap::new();
        for (id, files) in &self.files {
            for file in files.iter().flat_map(|files| files.iter()) { index.entry(*file).or_default().push(id.clone()); }
        }
        index
    }

    /// The mod `id` holds `files`: counted against every mod read before it.
    fn add(&mut self, id: &str, files: Option<Arc<[u64]>>, index: &mut HashMap<u64, Vec<String>>) {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for file in files.iter().flat_map(|files| files.iter()) {
            let holders = index.entry(*file).or_default();
            for other in holders.iter() { *counts.entry(other.clone()).or_default() += 1; }
            holders.push(id.to_string());
        }
        for (other, count) in counts {
            self.pairs.entry(other.clone()).or_default().insert(id.to_string(), count);
            self.pairs.entry(id.to_string()).or_default().insert(other, count);
        }
        self.files.insert(id.to_string(), files);
    }
}

/// The game's files in a mod, each a number made of its path; None where the mod cannot be read.
fn files_of(info: &ModInfo) -> Option<Arc<[u64]>> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let files = crate::mod_library::files_of(info).map_err(|error| log::info!("{}: {error}", info.path.display())).ok()?;
    Some(files.iter().map(|file| {
        let mut hasher = DefaultHasher::new();
        file.hash(&mut hasher);
        hasher.finish()
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modlist::ModFolder;

    fn write(root: &std::path::Path, id: &str, files: &[&str]) {
        for file in files {
            let path = root.join(id).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, id).unwrap();
        }
        std::fs::write(root.join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"Mod {id}\"\n")).unwrap();
    }

    fn ids(list: &[&str]) -> Vec<String> { list.iter().map(|id| id.to_string()).collect() }

    /// Asked as every frame asks, until the answer is in: what the mod `id` shares in the order `on`.
    fn known(shares: &mut Shares, mods: &ModList, on: &[String], id: &str) -> Shared {
        let ctx = egui::Context::default();
        for _ in 0..1000 {
            shares.poll();
            shares.ask(&ctx, mods, on);
            if shares.idle() { break; }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let place = on.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
        shares.of(id, &place, shares.whole(mods, on))
    }

    fn shares(over: &[(&str, usize)], under: &[(&str, usize)]) -> Shared {
        let list = |list: &[(&str, usize)]| list.iter().map(|(id, count)| (id.to_string(), *count)).collect();
        Shared::Known { over: list(over), under: list(under) }
    }

    /// Each two mods' files are counted once: a move, or a mod off and on again, turns the sides over
    /// and reads nothing; only a mod not read yet is; and once the mods are looked through again, one
    /// changed on disk is counted as it is now.
    #[test]
    fn mods_are_read_once_until_they_are_looked_through_again() {
        let root = std::env::temp_dir().join(format!("ta-shares-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // (A read-me and the launcher's pictures are none of the game's files.)
        write(&root, "first", &["units/armcom.fbi", "units/new.fbi", "readme.txt", "docs/a.txt", "media/banner.png"]);
        write(&root, "second", &["units/new.fbi", "units/armcom.fbi", "readme.txt", "docs/a.txt", "media/banner.png"]);
        write(&root, "third", &["Units/NEW.FBI", "maps/moon.ota"]);
        write(&root, "alone", &["maps/other.ota"]);
        let look = || ModList::scan(vec![ModFolder { label: "User folder", path: root.clone(), exists: true }], &[]);
        let mods = look();
        let mut work = Shares::default();
        let on = ids(&["first", "second", "third"]);
        assert_eq!(known(&mut work, &mods, &on, "first"), shares(&[], &[("second", 2), ("third", 1)]), "the first and the last share it too");
        assert_eq!(known(&mut work, &mods, &on, "second"), shares(&[("first", 2)], &[("third", 1)]));
        assert_eq!(work.read, 3);
        // Moved, and one off: known at once.
        assert_eq!(known(&mut work, &mods, &ids(&["third", "first", "second"]), "first"), shares(&[("third", 1)], &[("second", 2)]));
        assert_eq!(known(&mut work, &mods, &ids(&["third", "first"]), "first"), shares(&[("third", 1)], &[]));
        assert_eq!(known(&mut work, &mods, &on, "third"), shares(&[("first", 1), ("second", 1)], &[]));
        assert_eq!(work.read, 3, "nothing read again");
        // One more on: that one read. One that is nowhere keeps nothing waiting.
        assert_eq!(known(&mut work, &mods, &ids(&["first", "alone", "gone"]), "alone"), shares(&[], &[]));
        assert_eq!(work.read, 4);
        // Changed on disk: as it is now once the mods are looked through, the old kept to show until then.
        write(&root, "alone", &["units/new.fbi"]);
        let mods = look();
        let on = ids(&["first", "alone"]);
        let place = on.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
        work.ask(&egui::Context::default(), &mods, &on);
        assert_eq!(work.of("alone", &place, work.whole(&mods, &on)), shares(&[], &[]), "no \"working it out\" for what is shown already");
        assert_eq!(known(&mut work, &mods, &on, "alone"), shares(&[("first", 1)], &[]));
        assert_eq!(work.read, 6);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A mod that cannot be read says nothing, and the others all they share; one still to be read
    /// is being worked out, and so is one that shares nothing with those known so far.
    #[test]
    fn what_is_not_known_is_not_said_to_share_nothing() {
        let known = |files: &[(&str, Option<&[u64]>)]| {
            let mut known = Known::default();
            let mut index = known.index();
            for (id, files) in files { known.add(id, files.map(Arc::from), &mut index); }
            let mut shares = Shares::default();
            shares.known = Arc::new(known);
            shares
        };
        let place = [("a", 0), ("b", 1), ("c", 2)].into();
        let shares_of = known(&[("a", Some(&[1, 2])), ("b", Some(&[3]))]);
        assert_eq!(shares_of.of("c", &place, false), Shared::Working);
        assert_eq!(shares_of.of("a", &place, false), Shared::Working, "the last may share with it");
        assert_eq!(shares_of.of("a", &place, true), shares(&[], &[]));
        let shares_of = known(&[("a", Some(&[1, 2])), ("b", None), ("c", Some(&[2]))]);
        assert_eq!(shares_of.of("b", &place, true), Shared::Unknown);
        assert_eq!(shares_of.of("c", &place, true), shares(&[("a", 1)], &[]));
    }
}
