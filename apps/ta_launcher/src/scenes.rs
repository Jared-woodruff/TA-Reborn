//! The battles on the Play page: still pictures of staged battles, in the look the player has chosen, taken by the
//! player's own game of the player's own copy of TA, whose units may not come with TA Reborn (`ta_config::pictures`; the
//! game's `app/launcher_pictures.rs`). The game is started for that unseen, when nothing else goes on: once for each look,
//! and again where what the pictures show has changed, or the version. Until they are there the page has what it had: the
//! land last fought on, and the posters that come with the launcher; so it has where the player would rather have none
//! made (Settings, LAUNCHER, BATTLE PICTURES), and where the game twice came back without them.
//!
//! The pictures of both experiences are made in one go, so that the switch between them goes over from one to the other
//! at once: the same battle, the way it is in each.
//!
//! None are made in captures, films and tests (those there are, are shown), but with `TA_SCENES=take`, which has a
//! capture or a film wait for them; `TA_SCENES=live` has a film show how they come, as before a player, and
//! `TA_SCENES=0` shows and makes none.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};
use ta_config::pictures::{self, Look, Shot, Subject, Taken};
use ta_config::{Config, Graphics};
use ta_ui::motion;

/// How long a picture takes to come in over the one before it (seconds).
const COMES: f32 = 0.6;
/// How often a run is looked in on, and how long one may take: a game that hangs is ended.
const EVERY: Duration = Duration::from_millis(100);
const LONGEST: Duration = Duration::from_secs(240);
/// How long the launcher waits, as it closes, for a run it ended to be over.
const LEAVES: Duration = Duration::from_millis(1500);
/// How many runs may come to nothing before a set is given up (until the next version, or until the player asks again).
const TRIES: u32 = 2;
/// How many sets are kept besides those shown now: a look gone back to has its pictures still.
const KEPT: usize = 3;

/// A run of the game for pictures: what it is started with, and which it is to take.
#[derive(Clone, Debug)]
pub struct Order {
    pub exe: PathBuf,
    pub game_dir: PathBuf,
    pub profile_root: PathBuf,
    pub profile_id: Option<String>,
    pub folder: PathBuf,
    pub shots: Vec<Shot>,
}

/// The game while it takes them.
pub trait Game: Send {
    /// Whether it has ended, and if so whether it said all went well.
    fn ended(&mut self) -> Option<bool>;
    /// Ends it, and is back once it has.
    fn end(&mut self);
}

impl Game for std::process::Child {
    fn ended(&mut self) -> Option<bool> {
        match self.try_wait() {
            Ok(status) => status.map(|status| status.success()),
            Err(error) => {
                log::warn!("the battle pictures: lost track of the game: {error}");
                Some(false)
            }
        }
    }

    fn end(&mut self) {
        let _ = self.kill();
        let _ = self.wait();
    }
}

/// How the game is started for them: the real one, or what stands for it in a test.
pub type Start = Arc<dyn Fn(&Order) -> io::Result<Box<dyn Game>> + Send + Sync>;

/// One look's pictures.
struct Set {
    name: String,
    taken: Taken,
    /// Those of them there are; and those there were when the look was chosen, or the launcher opened.
    there: Vec<Subject>,
    kept: Vec<Subject>,
    /// The game came back without them too often.
    given_up: bool,
}

/// What the sets go by.
#[derive(Clone, PartialEq)]
struct Of {
    look: Look,
    graphics: Graphics,
    colour_blind: bool,
    /// The editions of the skins the units wear.
    skins: [u64; 2],
}

/// One picture's place: what is shown there, of which set and since when (egui's time), and what was before it, until it
/// has come in.
struct View {
    set: String,
    picture: TextureHandle,
    since: f64,
    before: Option<TextureHandle>,
    alone: bool,
}

/// A picture as it is to be drawn: how far it has come in (0 to 1), over the one `before` it, or over what its place shows
/// without; `alone`, over nothing (its place was kept for it).
#[derive(Clone, Copy)]
pub struct Seen<'a> {
    pub picture: &'a TextureHandle,
    pub come: f32,
    pub before: Option<&'a TextureHandle>,
    pub alone: bool,
}

/// What a run has to tell while it goes on.
enum News {
    Made(Shot),
    Over(End),
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// All its pictures are there.
    Well,
    Badly,
    /// The launcher ended it: something else wanted the computer.
    Stopped,
}

/// The game at work on the pictures.
struct Run {
    /// Those of these sets, so many of them; and how many it has made.
    sets: Vec<String>,
    asked: usize,
    made: usize,
    news: Receiver<News>,
    /// Let go of, the run ends.
    halt: Sender<()>,
    thread: JoinHandle<()>,
}

/// What the launcher is up to with them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Way {
    /// None are shown, and none made (`TA_SCENES=0`).
    pub never: bool,
    /// A capture's or a film's: they stand there as they are, not coming in (but with `TA_SCENES=live`).
    pub held: bool,
    /// Which waits until all of them have been made (`TA_SCENES=take`).
    pub waits: bool,
}

impl Way {
    /// `unattended`: a capture's launcher, or a film's.
    pub fn of(unattended: bool) -> Way {
        let said = std::env::var("TA_SCENES").unwrap_or_default();
        Way { never: said == "0", held: unattended && said != "live", waits: unattended && said == "take" }
    }

    /// Whether the game is started for them at all.
    pub fn takes(self) -> bool {
        !self.never && (!self.held || self.waits)
    }
}

pub struct Scenes {
    folder: PathBuf,
    /// None: no pictures are made.
    start: Option<Start>,
    way: Way,
    /// The player has switched them off since (Settings).
    off: bool,
    of: Option<Of>,
    /// The chosen look's first.
    sets: Vec<Set>,
    /// Since when the look has been what it is, or a run has been over (egui's time).
    since: f64,
    views: HashMap<Subject, View>,
    reading: Option<Receiver<(Shot, Option<ColorImage>)>>,
    /// Pictures that were there and could not be read: made anew once, not for ever.
    spoilt: Vec<Shot>,
    run: Option<Run>,
    /// One that was ended, until it is over.
    ending: Option<JoinHandle<()>>,
    /// Runs that came to nothing since the launcher started.
    failed: u32,
}

impl Scenes {
    /// Those of the launcher whose settings are in the folder `data`; the game started for them by `start`, where any are
    /// to be made.
    pub fn new(data: &Path, way: Way, start: Option<Start>) -> Scenes {
        Scenes {
            folder: pictures::folder(data),
            start: start.filter(|_| way.takes()),
            way,
            off: false,
            of: None,
            sets: Vec::new(),
            since: 0.0,
            views: HashMap::new(),
            reading: None,
            spoilt: Vec::new(),
            run: None,
            ending: None,
            failed: 0,
        }
    }

    /// Goes by the settings as they are now (each frame): which pictures there are to be. `edition`: which one the files
    /// of a skin are.
    pub fn follow(&mut self, ctx: &Context, config: &Config, edition: impl Fn(&str) -> u64) {
        if self.way.never || !config.launcher.battle_pictures {
            self.off = !config.launcher.battle_pictures;
            if self.of.take().is_some() {
                self.stop();
                (self.sets, self.reading) = (Vec::new(), None);
                self.views.clear();
            }
            return;
        }
        let graphics = &config.graphics;
        let (look, colour_blind, skins) = (Look::of(config), config.gameplay.colour_blind, [edition(&graphics.unit_skin), edition(graphics.enemy_skin())]);
        if self.of.as_ref().is_some_and(|of| of.look == look && of.colour_blind == colour_blind && of.skins == skins && of.graphics == *graphics) {
            return;
        }
        self.of = Some(Of { look, graphics: graphics.clone(), colour_blind, skins });
        let mut looks = vec![(Look::Reborn, Taken::with(Look::Reborn, config)), (Look::Classic, Taken::with(Look::Classic, config))];
        let own = Taken::with(Look::Own, config);
        // (A mixture of the player's own may differ from one of them in nothing that a picture shows.)
        match looks.iter().position(|(experience, taken)| if look == Look::Own { *taken == own } else { *experience == look }) {
            Some(chosen) => looks.swap(0, chosen),
            None => looks.insert(0, (Look::Own, own)),
        }
        let sets: Vec<(String, Taken)> = looks.into_iter().map(|(look, taken)| (taken.set(look, &edition), taken)).collect();
        // (Most settings are in no picture.)
        if sets.iter().map(|(name, _)| name).eq(self.sets.iter().map(|set| &set.name)) {
            return;
        }
        self.sets = sets.into_iter().map(|(name, taken)| Set { name, taken, there: Vec::new(), kept: Vec::new(), given_up: false }).collect();
        self.since = now(ctx);
        // (What is still being read is of the look before.)
        self.reading = None;
        // (The game may be at pictures nobody wants any more. It goes on where only the other experience was chosen.)
        if self.run.as_ref().is_some_and(|run| run.sets.iter().any(|name| self.sets.iter().all(|set| set.name != *name))) {
            self.stop();
        }
        if std::mem::take(&mut self.off) {
            self.try_again();
        } else {
            self.look_again();
        }
        for set in &mut self.sets {
            set.kept = set.there.clone();
        }
    }

    /// The player asks for them again: those given up are tried once more.
    fn try_again(&mut self) {
        self.failed = 0;
        self.spoilt.clear();
        for set in &self.sets {
            note_tries(&self.folder, &set.name, 0);
        }
        self.look_again();
    }

    /// Which pictures there are, and which sets are given up, as the disk has it.
    fn look_again(&mut self) {
        for set in &mut self.sets {
            set.there = Subject::ALL.into_iter().filter(|&subject| Shot { set: set.name.clone(), subject }.file(&self.folder).is_file()).collect();
            set.given_up = tries(&self.folder, &set.name) >= TRIES;
        }
        self.let_go();
    }

    /// Lets go of the pictures of another look where this one's are not to come: the page has something else for it.
    fn let_go(&mut self) {
        let Some(set) = self.sets.first() else { return };
        if !self.to_come(set) {
            self.views.retain(|subject, view| view.set == set.name || set.there.contains(subject));
        }
    }

    /// Whether what is missing of `set` may yet be made.
    fn to_come(&self, set: &Set) -> bool {
        self.start.is_some() && !set.given_up && self.failed < TRIES
    }

    /// The pictures there are none of and may be: each battle's together (it is played once for all of them), the great
    /// screen's first, and the chosen look's before the other's.
    fn missing(&self) -> impl Iterator<Item = Shot> + '_ {
        Subject::ALL.into_iter().flat_map(move |subject| {
            self.sets.iter().filter(move |set| self.to_come(set) && !set.there.contains(&subject)).map(move |set| Shot { set: set.name.clone(), subject }).filter(|shot| self.spoilt.iter().filter(|spoilt| *spoilt == shot).count() < 2)
        })
    }

    /// Takes in what has come since the last frame: a picture read from the disk, what the run has made.
    pub fn poll(&mut self, ctx: &Context) {
        if self.ending.take_if(|ending| ending.is_finished()).is_some() {
            self.look_again();
        }
        while let Some(run) = &mut self.run {
            match run.news.try_recv() {
                Ok(News::Made(shot)) => {
                    run.made += 1;
                    if let Some(set) = self.sets.iter_mut().find(|set| set.name == shot.set && !set.there.contains(&shot.subject)) {
                        set.there.push(shot.subject);
                    }
                }
                Ok(News::Over(end)) => self.run_over(ctx, end),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.run_over(ctx, End::Badly),
            }
        }
        // (One a frame: each goes to the graphics card.)
        if let Some(reading) = &self.reading {
            match reading.try_recv() {
                Ok((shot, picture)) => {
                    self.take_in(ctx, shot, picture);
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.reading = None,
            }
        }
        // (What was there before is let go of once it is no longer seen.)
        let whole = now(ctx) - f64::from(COMES) - 0.1;
        for view in self.views.values_mut().filter(|view| view.since < whole) {
            view.before = None;
        }
        self.read(ctx);
    }

    fn run_over(&mut self, ctx: &Context, end: End) {
        self.run = None;
        self.since = now(ctx);
        self.failed += u32::from(end == End::Badly);
        self.look_again();
    }

    /// `picture`, in its place: over the one that was there.
    fn take_in(&mut self, ctx: &Context, shot: Shot, picture: Option<ColorImage>) {
        let Some(set) = self.sets.first_mut().filter(|set| set.name == shot.set) else { return };
        let Some(picture) = picture else {
            set.there.retain(|subject| *subject != shot.subject);
            self.spoilt.push(shot);
            self.let_go();
            return;
        };
        // (Mipmapped: a small window shows them at a quarter of their size.)
        let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
        let picture = ctx.load_texture(format!("scene {shot}"), picture, options);
        let alone = self.comes(shot.subject);
        let before = self.views.remove(&shot.subject).map(|view| view.picture);
        self.views.insert(shot.subject, View { set: shot.set, picture, since: now(ctx), before, alone });
    }

    /// The chosen look's pictures that are there and not shown yet.
    fn unread(&self) -> impl Iterator<Item = Shot> + '_ {
        self.sets.first().into_iter().flat_map(move |set| {
            Subject::ALL.into_iter().filter(|subject| set.there.contains(subject) && self.views.get(subject).is_none_or(|view| view.set != set.name)).map(|subject| Shot { set: set.name.clone(), subject })
        })
    }

    /// Has them read, on a thread of its own.
    fn read(&mut self, ctx: &Context) {
        if self.reading.is_some() {
            return;
        }
        let wanted: Vec<Shot> = self.unread().collect();
        if wanted.is_empty() {
            return;
        }
        let (tx, rx) = sync_channel(1);
        let (folder, ctx) = (self.folder.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("launcher scenes".into()).spawn(move || {
            for shot in wanted {
                let file = shot.file(&folder);
                let picture = crate::library::read_cached(&file);
                if picture.is_none() {
                    log::warn!("the battle pictures: {} could not be read", file.display());
                    let _ = std::fs::remove_file(&file);
                }
                if tx.send((shot, picture)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        match spawned {
            Ok(_) => self.reading = Some(rx),
            Err(error) => log::warn!("the battle pictures: {error}"),
        }
    }

    /// Has the game take those there are none of, once the look has stood as it is for so many seconds: with the order
    /// `order` makes of the folder and the pictures (None: there is no game to give it to). Called while the computer has
    /// nothing better to do.
    pub fn take(&mut self, ctx: &Context, settled: f64, order: impl FnOnce(PathBuf, Vec<Shot>) -> Option<Order>) {
        if self.run.is_some() || self.ending.is_some() || self.missing().next().is_none() {
            return;
        }
        let left = self.since + settled - now(ctx);
        if left > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(left + 0.02));
            return;
        }
        let Some(start) = self.start.clone() else { return };
        let shots: Vec<Shot> = self.missing().collect();
        let asked = shots.len();
        let sets: Vec<(String, Taken)> = self.sets.iter().filter(|set| shots.iter().any(|shot| shot.set == set.name)).map(|set| (set.name.clone(), set.taken.clone())).collect();
        let in_use: Vec<String> = self.sets.iter().map(|set| set.name.clone()).collect();
        let of: Vec<String> = sets.iter().map(|(name, _)| name.clone()).collect();
        let Some(order) = order(self.folder.clone(), shots) else {
            // (No game beside this launcher: none is looked for again.)
            log::info!("the battle pictures: there is no game to take them");
            self.start = None;
            self.let_go();
            return;
        };
        let (tx, news) = channel();
        let (halt, halted) = channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("launcher scenes' game".into()).spawn(move || {
            let tell = |news: News| {
                let _ = tx.send(news);
                ctx.request_repaint();
            };
            let end = work(&order, &sets, &start, &halted, &tell);
            if end == End::Well {
                trim(&order.folder, &in_use);
            }
            tell(News::Over(end));
        });
        match spawned {
            Ok(thread) => {
                log::info!("the battle pictures: the game takes {asked}");
                self.run = Some(Run { sets: of, asked, made: 0, news, halt, thread });
            }
            Err(error) => {
                log::warn!("the battle pictures: {error}");
                self.failed += 1;
            }
        }
    }

    /// Ends the run there is, if there is one: something else wants the computer. What it has made stays, the rest is
    /// made another time.
    pub fn stop(&mut self) {
        if let Some(run) = self.run.take() {
            log::info!("the battle pictures: put off, {} of {} taken", run.made, run.asked);
            drop(run.halt);
            self.ending = Some(run.thread);
        }
    }

    /// The same as the launcher closes: the game is not left behind.
    pub fn shutdown(&mut self) {
        self.stop();
        let Some(ending) = self.ending.take() else { return };
        let since = Instant::now();
        while !ending.is_finished() && since.elapsed() < LEAVES {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The picture of `subject` as it is seen now, once there is one.
    pub fn picture(&self, ctx: &Context, subject: Subject) -> Option<Seen<'_>> {
        let view = self.views.get(&subject)?;
        let come = if self.way.held || motion::reduced(ctx) { 1.0 } else { motion::smooth(motion::progress(now(ctx), view.since, COMES)) };
        if come < 1.0 {
            ctx.request_repaint();
        }
        Some(Seen { picture: &view.picture, come, before: view.before.as_ref().filter(|_| come < 1.0), alone: view.alone })
    }

    /// Whether the picture of `subject` is kept from before and only to be read: it is there in a moment, and its place
    /// waits for it with nothing in it. (One the game has just made comes in over what its place had.)
    pub fn comes(&self, subject: Subject) -> bool {
        !self.views.contains_key(&subject) && self.sets.first().is_some_and(|set| set.kept.contains(&subject) && set.there.contains(&subject))
    }

    /// Whether the place of `subject` is its picture's, now or in a moment.
    pub fn holds(&self, subject: Subject) -> bool {
        self.views.contains_key(&subject) || self.comes(subject)
    }

    /// Whether nothing is seen of what its place would show without it.
    pub fn covers(&self, ctx: &Context, subject: Subject) -> bool {
        self.picture(ctx, subject).map_or_else(|| self.comes(subject), |seen| seen.come >= 1.0 || seen.alone || seen.before.is_some())
    }

    /// How many pictures the game has made of those it is at.
    pub fn under_way(&self) -> Option<(usize, usize)> {
        self.run.as_ref().map(|run| (run.made, run.asked))
    }

    /// Whether some are still to come (for captures and films, which wait for them).
    pub fn loading(&self) -> bool {
        self.unread().next().is_some() || self.way.waits && (self.run.is_some() || self.ending.is_some() || self.missing().next().is_some())
    }
}

fn now(ctx: &Context) -> f64 {
    ctx.input(|i| i.time)
}

/// Beside a set's pictures, while there are not all of them: how many runs for it came to nothing. (Written as a run
/// begins: one that takes the whole computer down with it counts.)
const TRIED: &str = "tries";

fn tries(folder: &Path, set: &str) -> u32 {
    std::fs::read_to_string(folder.join(set).join(TRIED)).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
}

fn note_tries(folder: &Path, set: &str, tries: u32) {
    let file = folder.join(set).join(TRIED);
    let _ = if tries == 0 { std::fs::remove_file(file) } else { std::fs::write(file, tries.to_string()) };
}

/// A run, from its start to its end: the game started on `order`, for the sets it says, and looked in on until it is over,
/// `halted`, or has taken too long.
fn work(order: &Order, sets: &[(String, Taken)], start: &Start, halted: &Receiver<()>, tell: &dyn Fn(News)) -> End {
    let folder = &order.folder;
    let before: Vec<u32> = sets.iter().map(|(set, _)| tries(folder, set)).collect();
    for ((set, taken), before) in sets.iter().zip(&before) {
        if let Err(error) = taken.write(folder, set) {
            log::warn!("the battle pictures: {}: {error}", folder.join(set).display());
            return End::Badly;
        }
        note_tries(folder, set, before + 1);
    }
    let mut missing = order.shots.clone();
    let end = follow(order, &mut missing, start, halted, tell);
    for ((set, _), before) in sets.iter().zip(before) {
        let of = |shots: &[Shot]| shots.iter().filter(|shot| shot.set == *set).count();
        let (asked, left) = (of(&order.shots), of(&missing));
        if left == 0 {
            note_tries(folder, set, 0);
        } else if end == End::Stopped || left < asked {
            // (A slow computer gets there bit by bit.)
            note_tries(folder, set, before);
        }
    }
    end
}

/// The game on `order`, until it is over: those that come are no longer `missing`.
fn follow(order: &Order, missing: &mut Vec<Shot>, start: &Start, halted: &Receiver<()>, tell: &dyn Fn(News)) -> End {
    let since = Instant::now();
    let mut game = match start(order) {
        Ok(game) => game,
        Err(error) => {
            log::warn!("the battle pictures: the game could not be started: {error}");
            return End::Badly;
        }
    };
    loop {
        let halt = halted.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout);
        // (Asked before the pictures are looked for: the last one is there by then.)
        let ended = game.ended();
        missing.retain(|shot| {
            let there = shot.file(&order.folder).is_file();
            if there {
                tell(News::Made(shot.clone()));
            }
            !there
        });
        if let Some(well) = ended {
            if missing.is_empty() {
                log::info!("the battle pictures: taken in {:.1} s", since.elapsed().as_secs_f32());
                return End::Well;
            }
            log::warn!("the battle pictures: the game ended {} without {} of them (pictures.log tells more)", if well { "well, but" } else { "badly," }, missing.len());
            return End::Badly;
        }
        if halt || since.elapsed() > LONGEST {
            game.end();
            if !halt {
                log::warn!("the battle pictures: ended after {} s, without {} of them", LONGEST.as_secs(), missing.len());
            }
            return if halt { End::Stopped } else { End::Badly };
        }
    }
}

/// Clears away the sets of looks long gone, but for the last few: none of those `in_use`, and only what is ours.
fn trim(folder: &Path, in_use: &[String]) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut old: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()) && entry.file_name().to_str().is_some_and(|name| pictures::is_set(name) && !in_use.iter().any(|used| used == name)))
        .map(|entry| (entry.metadata().and_then(|about| about.modified()).unwrap_or(std::time::UNIX_EPOCH), entry.path()))
        .collect();
    old.sort_unstable_by(|a, b| b.cmp(a));
    for (_, set) in old.into_iter().skip(KEPT) {
        let ours = |name: &str| name == TRIED || name.starts_with("look.toml") || Subject::ALL.iter().any(|subject| name.strip_prefix(subject.id()).is_some_and(|rest| rest.starts_with(".jpg")));
        for file in std::fs::read_dir(&set).into_iter().flatten().flatten() {
            if file.file_name().to_str().is_some_and(ours) {
                let _ = std::fs::remove_file(file.path());
            }
        }
        // (Not where anything else is in it.)
        let _ = std::fs::remove_dir(&set);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use ta_config::Experience;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta_launcher_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// What stands for the game: a picture each time it is looked in on, as many as it has in it, then its end.
    struct Stand {
        shots: Vec<Shot>,
        folder: PathBuf,
        /// It ends after so many of them (as a crash does); it hangs instead of ending.
        makes: usize,
        hangs: bool,
        ended: Arc<AtomicBool>,
    }

    impl Game for Stand {
        fn ended(&mut self) -> Option<bool> {
            if self.makes == 0 || self.shots.is_empty() {
                return (!self.hangs).then_some(self.shots.is_empty());
            }
            self.makes -= 1;
            put(&self.shots.remove(0).file(&self.folder), 40);
            None
        }

        fn end(&mut self) {
            self.ended.store(true, Ordering::Relaxed);
        }
    }

    /// A picture of one grey.
    fn put(file: &Path, grey: u8) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg).encode(&[grey; 16 * 9 * 3], 16, 9, image::ExtendedColorType::Rgb8).unwrap();
        ta_config::write_atomic_bytes(file, &jpeg).unwrap();
    }

    /// A launcher's scenes with that game, its clock in the test's hands.
    struct Page {
        scenes: Scenes,
        config: Config,
        ctx: Context,
        time: f64,
        data: PathBuf,
        orders: Arc<Mutex<Vec<Vec<Shot>>>>,
        ended: Arc<AtomicBool>,
    }

    impl Page {
        fn new(name: &str, makes: usize, hangs: bool) -> Page {
            Page::over(temp_dir(name), makes, hangs)
        }

        fn over(data: PathBuf, makes: usize, hangs: bool) -> Page {
            let (orders, ended) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
            let (asked, over) = (orders.clone(), ended.clone());
            let start: Start = Arc::new(move |order: &Order| {
                asked.lock().unwrap().push(order.shots.clone());
                Ok(Box::new(Stand { shots: order.shots.clone(), folder: order.folder.clone(), makes, hangs, ended: over.clone() }))
            });
            Page { scenes: Scenes::new(&data, Way::default(), Some(start)), config: Config::default(), ctx: Context::default(), time: 0.0, data, orders, ended }
        }

        /// A frame, `dt` seconds on: the pictures followed, and asked for where there is the peace for it.
        fn frame(&mut self, dt: f64) {
            self.time += dt;
            let input = egui::RawInput { time: Some(self.time), ..Default::default() };
            let (scenes, config, data) = (&mut self.scenes, &self.config, &self.data);
            let mut output = self.ctx.run_ui(input, |ui| {
                scenes.follow(ui.ctx(), config, |_| 0);
                scenes.poll(ui.ctx());
                scenes.take(ui.ctx(), 3.0, |folder, shots| Some(Order { exe: PathBuf::new(), game_dir: PathBuf::new(), profile_root: data.clone(), profile_id: None, folder, shots }));
            });
            output.textures_delta.clear();
        }

        /// Frames until `done` (in the thread's own time: the run and the reading are).
        fn until(&mut self, what: &str, done: impl Fn(&Page) -> bool) {
            let since = Instant::now();
            while !done(self) {
                assert!(since.elapsed() < Duration::from_secs(30), "{what}");
                self.frame(0.02);
                std::thread::sleep(Duration::from_millis(2));
            }
        }

        fn quiet(&self) -> bool {
            self.scenes.run.is_none() && self.scenes.ending.is_none() && self.scenes.reading.is_none()
        }

        fn asked(&self) -> Vec<Vec<Shot>> {
            self.orders.lock().unwrap().clone()
        }

        fn seen(&self, subject: Subject) -> Option<&str> {
            self.scenes.views.get(&subject).map(|view| view.set.as_str())
        }

        fn set(&self, k: usize) -> String {
            self.scenes.sets[k].name.clone()
        }
    }

    /// Once the look has stood for a while the game is asked for all of both experiences' pictures, once; they come in one
    /// after another as it makes them, and the other experience's are there as it is chosen. The next start has them all.
    #[test]
    fn the_game_is_asked_once_for_the_pictures_of_both_experiences() {
        let mut page = Page::new("scenes_asked_once", usize::MAX, false);
        page.frame(1.0);
        page.frame(1.0);
        assert!(page.asked().is_empty() && page.scenes.picture(&page.ctx, Subject::Battle).is_none(), "the look has only just been chosen");
        page.until("the battle's picture", |page| page.seen(Subject::Battle).is_some());
        assert!(page.scenes.under_way().is_some_and(|(made, asked)| made < asked), "it comes as it is made, the others after it");
        page.until("all of the pictures", |page| page.quiet() && page.scenes.views.len() == Subject::ALL.len());
        let asked = page.asked();
        assert_eq!((asked.len(), asked[0].len()), (1, 2 * Subject::ALL.len()));
        let (reborn, classic) = (page.set(0), page.set(1));
        assert!(reborn.starts_with("reborn-") && classic.starts_with("classic-"));
        assert_eq!(asked[0][..2], [&reborn, &classic].map(|set| Shot { set: set.clone(), subject: Subject::Battle }), "each battle is played once, for both");
        assert!([&reborn, &classic].iter().all(|set| Taken::read(&page.scenes.folder, set).is_ok() && tries(&page.scenes.folder, set) == 0));

        assert!(page.config.choose_experience(Experience::Classic));
        page.until("the other's", |page| Subject::ALL.iter().all(|&subject| page.seen(subject) == Some(&classic)));
        assert!(page.scenes.views[&Subject::Battle].before.is_some(), "one comes in over the other");
        page.frame(1.0);
        page.frame(5.0);
        assert!(page.scenes.views.values().all(|view| view.before.is_none()), "which is let go of then");
        assert_eq!(page.asked().len(), 1);

        let mut again = Page::over(page.data.clone(), usize::MAX, false);
        again.frame(0.0);
        assert!(Subject::ALL.iter().all(|&subject| again.scenes.comes(subject)) && again.scenes.covers(&again.ctx, Subject::Battle), "their places wait for them");
        again.until("those kept", |page| page.scenes.views.len() == Subject::ALL.len());
        again.frame(9.0);
        assert!(again.scenes.views.values().all(|view| view.alone) && again.asked().is_empty() && !again.scenes.loading());
        std::fs::remove_dir_all(&page.data).unwrap();
    }

    /// A game that comes back without them is started once more, and then no more: the next launcher knows. Nor is one that
    /// hangs waited for. Switched off and on again in the settings, it is tried anew; the next version's pictures are others.
    #[test]
    fn a_game_that_makes_none_is_given_up() {
        let mut page = Page::new("scenes_given_up", 0, false);
        page.frame(0.0);
        for run in 1..=2 {
            page.frame(4.0);
            page.until("the run's end", |page| page.asked().len() == run && page.quiet());
        }
        assert_eq!((page.scenes.failed, tries(&page.scenes.folder, &page.set(0))), (2, 2));
        for _ in 0..5 { page.frame(4.0); }
        assert_eq!(page.asked().len(), 2);
        assert!(!page.scenes.holds(Subject::Battle));

        let mut next = Page::over(page.data.clone(), usize::MAX, false);
        for _ in 0..5 { next.frame(4.0); }
        assert!(next.asked().is_empty() && next.scenes.sets.iter().all(|set| set.given_up));
        next.config.launcher.battle_pictures = false;
        next.frame(1.0);
        assert!(next.scenes.sets.is_empty() && next.scenes.of.is_none());
        next.config.launcher.battle_pictures = true;
        next.until("all of the pictures", |page| page.quiet() && page.scenes.views.len() == Subject::ALL.len());
        std::fs::remove_dir_all(&page.data).unwrap();
    }

    /// PLAY has the game that is at the pictures ended: at once, those it has made kept, and it is not held against them.
    #[test]
    fn a_run_is_put_off_for_the_player() {
        let mut page = Page::new("scenes_put_off", 3, true);
        page.frame(0.0);
        page.frame(4.0);
        page.until("three of them", |page| page.scenes.under_way().is_some_and(|(made, _)| made == 3));
        page.scenes.stop();
        assert!(page.scenes.under_way().is_none());
        page.scenes.shutdown();
        assert!(page.ended.load(Ordering::Relaxed), "it is not left behind");
        let folder = page.scenes.folder.clone();
        assert!([0, 1].iter().all(|&k| tries(&folder, &page.set(k)) == 0) && page.scenes.failed == 0);
        page.frame(0.1);
        page.frame(4.0);
        page.until("the rest asked for", |page| page.asked().len() == 2);
        assert_eq!(page.asked()[1].len(), 2 * Subject::ALL.len() - 3);
        page.scenes.shutdown();
        std::fs::remove_dir_all(&page.data).unwrap();
    }

    /// A mixture of the player's own has pictures of its own where they would show it, and the experience's where not.
    #[test]
    fn a_mixture_has_its_own_pictures_where_it_shows() {
        let mut page = Page::new("scenes_mixture", 0, false);
        page.frame(0.0);
        let reborn = page.set(0);
        assert!(page.config.switch_part(ta_config::Part::Mouse, true, &Config::default()));
        assert_eq!(page.config.experience(), Experience::Custom);
        page.frame(0.1);
        assert_eq!((page.set(0), page.scenes.sets.len()), (reborn.clone(), 2), "the mouse is in no picture");
        assert!(page.config.switch_part(ta_config::Part::Camera, true, &Config::default()));
        page.frame(0.1);
        assert!(page.set(0).starts_with("own-") && page.scenes.sets.len() == 3 && page.set(1) == reborn);
    }

    /// A picture that cannot be read is taken again once.
    #[test]
    fn a_picture_that_cannot_be_read_is_taken_again() {
        let mut page = Page::new("scenes_spoilt", usize::MAX, false);
        page.frame(0.0);
        page.frame(4.0);
        page.until("all of the pictures", |page| page.quiet() && page.scenes.views.len() == Subject::ALL.len());
        let spoilt = Shot { set: page.set(0), subject: Subject::Conquest };
        std::fs::write(spoilt.file(&page.scenes.folder), b"no picture").unwrap();
        let mut next = Page::over(page.data.clone(), usize::MAX, false);
        next.frame(0.0);
        next.frame(4.0);
        next.until("it to be taken again", |page| page.quiet() && page.seen(Subject::Conquest).is_some());
        assert_eq!(next.asked(), [vec![spoilt]]);
        std::fs::remove_dir_all(&page.data).unwrap();
    }

    /// Looks long gone are cleared away but for a few; nothing that is not ours is.
    #[test]
    fn old_looks_are_cleared_away() {
        let folder = temp_dir("scenes_trimmed");
        let names: Vec<String> = (0..6).map(|k| format!("reborn-{k:016x}")).collect();
        for name in &names {
            put(&Shot { set: name.clone(), subject: Subject::Battle }.file(&folder), 9);
            std::fs::write(folder.join(name).join("look.toml"), "").unwrap();
            // (Before the next: a folder is as old as the last change in it.)
            if *name == names[1] { std::fs::write(folder.join(name).join("mine.txt"), "").unwrap(); }
            std::thread::sleep(Duration::from_millis(15));
        }
        for other in ["banner", "reborn-short"] { std::fs::create_dir_all(folder.join(other)).unwrap(); }
        trim(&folder, &names[..1]);
        let there = |name: &str| folder.join(name).exists();
        assert_eq!(names.iter().map(|name| there(name)).collect::<Vec<_>>(), [true, true, false, true, true, true], "in use, someone's, gone, the last three");
        assert!(folder.join(&names[1]).join("mine.txt").is_file() && !folder.join(&names[1]).join("battle.jpg").exists() && there("banner") && there("reborn-short"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
