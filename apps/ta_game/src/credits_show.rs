//! The credits' film: a night in 1997, and the war as it is today. In a dark room Total
//! Annihilation is on; its own credits (`credits.rs`) go by on the tube, and as the band comes in
//! we fall through the glass into the battle. There the names of everyone who made it stand on the
//! battlefield in letters of steel, blown apart and put together again on the beat
//! (`steel_letters.rs`), act after act, each in a world of its own, till the armies stop fighting
//! and say TA's own last word themselves; and it is morning in the room.
//!
//! The film is cut to its song (`credits_song.rs`): the song's cue sheet has its parts, the cuts
//! between their shots, and when steel doors shut between one act and the next. An act is a staged
//! scene (`stage.rs`; `credits/*.toml`, written by `tools/credits/acts.py`) with a `[[shot]]` for
//! every cut of its part; the roll is dealt out to all of them (`credits_show/cards.rs`), a card a
//! shot, however long or short it is.
//!
//! [`Show`] is where the film is: a moment of the song, and what that asks for: which act's world
//! must be there (made while the doors are shut, when nothing on the screen moves), how far shut the doors are,
//! what the picture is of: the room with the battle on its tube (`credits_show/room.rs`), the battle itself, or the
//! world from orbit, over the song's one long note. The app plays it (`app/credits_play.rs`), and the credits' page
//! draws what lies over the picture (`credits_show/page.rs`). An act whose world cannot be made is told on the doors:
//! they stay shut for it, its cards on them one after the other ([`Show::lose`]).

use anyhow::{Context, Result};
use ta_ui::i18n::n;

use crate::credits::Section;
use crate::credits_song::{Part, Sheet};
use crate::stage::{ActSpec, ShotSpec, Stage};
use crate::steel_letters::Spec;
use cards::Card;

pub mod cards;
pub mod page;
pub mod room;

/// The acts' scenes, one after the other.
const SCENES: [&str; 7] = [
    include_str!("../credits/one.toml"),
    include_str!("../credits/two.toml"),
    include_str!("../credits/three.toml"),
    include_str!("../credits/four.toml"),
    include_str!("../credits/five.toml"),
    include_str!("../credits/six.toml"),
    include_str!("../credits/finale.toml"),
];
/// What the doors say of each, as its scene has it: here to be translated.
#[cfg_attr(not(test), allow(dead_code))]
const TITLES: [&str; 7] = [n("First light"), n("Battle stations"), n("The night shift"), n("No man's land"), n("A new day"), n("High noon"), n("Cease fire")];
/// The part of the song played over the world from orbit, and its scene's file (`space.rs`).
const SPACE: &str = "space";

/// An act: its scene, its part of the song, and the card each of its shots shows (none: the battle alone).
pub struct Act {
    pub stage: Stage,
    pub spec: ActSpec,
    pub part: Part,
    pub cards: Vec<Option<Card>>,
    /// Its world could not be made: the doors tell its cards.
    pub lost: bool,
}

impl Act {
    /// The song's moment its battle begins at.
    pub fn begins(&self) -> f64 {
        self.part.start() - self.spec.lead as f64
    }

    pub fn world(&self) -> &str {
        self.stage.map.as_deref().unwrap_or_default()
    }

    /// Its signs: each shot's with its card on it. `ground`: the height of the ground, or the sea.
    /// `still` (reduced motion): they stand there, and stay.
    pub fn signs(&self, sheet: &Sheet, still: bool, ground: &dyn Fn(f32, f32) -> f32) -> Vec<Spec> {
        let sign = |(shot, card): (&ShotSpec, &Option<Card>)| {
            let beat = sheet.beat_at(self.begins() + shot.t as f64) as f32;
            let mut spec = shot.sign(cards::arrangements(card.as_ref()?), beat, ground);
            if still { spec.stand_still(); }
            Some(spec)
        };
        self.stage.shots.iter().zip(&self.cards).filter_map(sign).collect()
    }
}

/// The scenes read: the game's own, or those of `TA_CREDITS_DIR`.
pub fn scenes() -> Result<Vec<(ActSpec, Stage)>> {
    let mut texts: Vec<(String, String)> = Vec::new();
    match std::env::var_os("TA_CREDITS_DIR").map(std::path::PathBuf::from) {
        Some(dir) => {
            let mut files: Vec<_> = std::fs::read_dir(&dir).with_context(|| format!("{}", dir.display()))?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml") && p.file_stem().is_some_and(|n| n != "song" && n != SPACE)).collect();
            files.sort();
            for file in files { texts.push((file.display().to_string(), std::fs::read_to_string(&file)?)); }
        }
        None => texts.extend(SCENES.iter().enumerate().map(|(k, text)| (format!("act {k}"), text.to_string()))),
    }
    texts.into_iter().map(|(name, text)| {
        let stage = Stage::parse(&text).with_context(|| format!("the credits' scene {name}"))?;
        let spec = stage.act.clone().with_context(|| format!("{name} has no [act]"))?;
        Ok((spec, stage))
    }).collect()
}

/// The roll dealt out to the acts' shots: the original's own to those before the song's long held note, TA
/// Reborn's to those after it; all of it to all of them where one side has too little to say (an install
/// without its readmes), or there is no such note between them.
fn deal_out(sections: &[Section], shots: &[(usize, bool)]) -> Vec<Vec<Option<Card>>> {
    let count = |late: bool| shots.iter().filter(|s| s.1 == late).map(|s| s.0).sum::<usize>();
    let (before, after) = (count(false), count(true));
    let (theirs, ours) = (cards::deal(sections, before), cards::reborn());
    let enough = |cards: &[Card], shots: usize| cards.len() * 4 >= shots * 3 && cards.len() <= shots;
    let spread = |cards: Vec<Card>, shots: usize| {
        let mut on: Vec<Option<Card>> = vec![None; shots];
        let count = cards.len().max(1);
        for (k, card) in cards.into_iter().enumerate() { on[k * shots / count] = Some(card); }
        on
    };
    let mut on = if enough(&theirs, before) && enough(&ours, after) {
        let mut on = spread(theirs, before);
        on.extend(spread(ours, after));
        on
    } else {
        // (TA Reborn's as they are, the others' on what is left.)
        let all = before + after;
        let mut cards = cards::deal(sections, all.saturating_sub(ours.len()));
        cards.extend(ours);
        cards.truncate(all);
        spread(cards, all)
    };
    // (In the acts' own order, whichever comes first.)
    let (mut early, mut late) = { let late = on.split_off(before.min(on.len())); (on.into_iter(), late.into_iter()) };
    shots.iter().map(|&(n, after)| (0..n).map(|_| if after { late.next() } else { early.next() }.flatten()).collect()).collect()
}

// ---- The film's clock ----------------------------------------------------------------------

/// What the picture is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// Nothing yet.
    Dark,
    /// The room of 1997, the battle on its tube.
    Room,
    Battle,
    /// The world from orbit, over the song's long held note.
    Space,
}

/// How long the doors take to shut (they meet on the song's stroke) and to open, and how long they ring
/// after they met: a world is made once they stand still.
const SHUTS: f32 = 0.26;
const OPENS: f32 = 0.55;
const RINGS: f32 = 0.24;
/// How long they are shut at least after a skip.
const SHUT_LEAST: f32 = 0.95;
/// The white the film goes through in the doors' place on its way out into space: how long before the stroke it comes,
/// and how long it takes to go.
const WHITENS: f32 = 0.16;
const CLEARS: f32 = 1.7;
/// The year on the first picture, and the song's title after it: from when, till when. And the words over the world from
/// orbit: how long after it is there, and how long before it goes.
const YEAR: [f32; 2] = [1.2, 4.6];
const TITLE: [f32; 2] = [5.3, 9.2];
const LATER: [f32; 2] = [0.5, 0.5];
/// How long the film's first picture takes to come out of the dark.
const DAWNS: f32 = 2.4;
/// How long after the song's end the last page is there, and its buttons.
const LAST_PAGE: f32 = 1.2;
const BUTTONS: f32 = 3.2;
/// How long the film waits for its music to be heard before it plays on without it.
const MUSIC_WAIT: f32 = 1.0;
/// How far behind the mixer the speakers are (seconds): what was mixed is heard a little later.
const HEARD_LATER: f64 = 0.015;
/// The most a film's battle is moved on at once (seconds): the game's own update takes 8 ticks at most.
pub const CATCH_UP_STEP: f32 = 0.25;
/// A step this long past when it is shown is not heard.
const STALE: f32 = 0.15;

/// The act's battle as [`Show::catch_up`] moves it on.
pub trait Battle {
    /// Moves the battle on by `dt` seconds, its own sounds of them not heard when `quiet` (long past by the time
    /// the step is shown); its clock after (the scene's seconds).
    fn step(&mut self, dt: f32, quiet: bool) -> f32;
}

/// The film taken up out of the song's turn: at its start, over again, or skipped on.
#[derive(Clone, Copy, Debug)]
struct Cut {
    /// Where it goes on: the song's seconds.
    from: f64,
    /// How long ago (seconds).
    since: f32,
    /// Out of the dark, not between doors.
    dark: bool,
}

/// The room of 1997, as far as it is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    /// It is being made.
    #[default]
    Coming,
    Up,
    /// It cannot be shown: the film has its battles alone.
    Missing,
}

/// The film playing.
pub struct Show {
    pub acts: Vec<Act>,
    pub sheet: Sheet,
    /// Where it is: seconds of its song, running on when that is over.
    pub song: f64,
    /// The music is the film's: its clock runs (with the music, or on its own when it cannot).
    pub scored: bool,
    /// The music asked for and not heard yet: the clock waits (seconds waited so far).
    waiting: Option<f32>,
    cut: Option<Cut>,
    /// When it was asked for so (for the log: how long its worlds took).
    pub asked: std::time::Instant,
    /// The act whose world is there.
    pub world: Option<usize>,
    pub room: Room,
    /// Whether there is a world to see from orbit.
    pub space: bool,
    /// When the doors opened last, or when they do, if that is not when the cue sheet says (the song's seconds).
    opened: f64,
    /// The act the film was skipped on to: doors open on it, whatever the cue sheet has before it.
    skipped: Option<usize>,
    /// Frames drawn since the picture stands still (the doors shut, or all dark).
    still: u32,
    /// The act's scene playing, and its clock.
    pub run: Option<crate::stage::StageRun>,
    pub clock: f32,
    pub frames: u32,
    /// The units the scene has selected (its `select` events), and since when: the scene's seconds.
    pub picked: rustc_hash::FxHashMap<ta_sim::UnitId, f32>,
    /// Reduced motion: nothing slides, flies or glides.
    pub calm: bool,
}

/// What the credits' page draws over the picture.
#[derive(Clone, Debug, Default)]
pub struct Showing {
    /// How dark it is (0 not at all, 1 black).
    pub dark: f32,
    pub doors: Option<Doors>,
    /// How white it is (0..1), in the doors' place.
    pub white: f32,
    /// How far in the year is, the song's own title, and the words over the world from orbit.
    pub year: f32,
    pub title: f32,
    pub later: f32,
    /// How far in the last page is, and whether its buttons are there.
    pub last: f32,
    pub buttons: bool,
    /// How far in the hint on leaving is.
    pub hint: f32,
    /// How far the film has got (0..1).
    pub progress: f32,
}

/// The doors between two acts, and what they say of the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Doors {
    /// How far shut they are (0..1), and how long ago they met (seconds).
    pub shut: f32,
    pub met: f32,
    /// Which act they open on, from nought; its world and the hour there.
    pub act: usize,
    pub world: String,
    pub title: String,
    /// A lamp for every beat till they open, and how many of them are lit.
    pub lamps: usize,
    pub lit: f32,
    /// The card told on them in place of all that, and how far in it is (0..1).
    pub card: Option<(Card, f32)>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Show {
    /// The film for these sections of the credits, taken up `from` that second of its song on.
    pub fn new(sections: &[Section], from: f64) -> Result<Show> {
        let sheet = Sheet::load()?;
        let mut scenes = scenes()?;
        let order = |spec: &ActSpec| sheet.parts.iter().position(|p| p.id == spec.part);
        scenes.retain(|(spec, _)| order(spec).is_some());
        scenes.sort_by_key(|(spec, _)| order(spec));
        anyhow::ensure!(!scenes.is_empty(), "none of the credits' scenes is played to a part of the song");
        // (TA Reborn's names come after the song's one long note.)
        let shots: Vec<(usize, bool)> = scenes.iter().map(|(spec, stage)| (stage.shots.len(), sheet.part(&spec.part).is_some_and(|p| p.start() > sheet.moments.held))).collect();
        let cards = deal_out(sections, &shots);
        let acts = scenes.into_iter().zip(cards).map(|((spec, stage), cards)| {
            let part = sheet.part(&spec.part).context("a part of the song")?.clone();
            Ok(Act { stage, spec, part, cards, lost: false })
        }).collect::<Result<Vec<Act>>>()?;
        let mut show = Show {
            acts, sheet, song: 0.0, scored: false, waiting: None, cut: None, asked: std::time::Instant::now(), world: None, room: Room::Coming, space: false, opened: f64::MIN, skipped: None, still: 0, run: None,
            clock: 0.0, frames: 0, picked: Default::default(), calm: false,
        };
        show.take_up(from);
        Ok(show)
    }

    /// The film from the start, or any other second of its song, out of the dark.
    pub fn take_up(&mut self, from: f64) {
        self.song = from.clamp(0.0, self.sheet.moments.stop);
        self.cut = Some(Cut { from: self.song, since: 0.0, dark: true });
        self.asked = std::time::Instant::now();
        self.world = None;
        self.scored = false;
        self.waiting = None;
        self.still = 0;
        self.opened = f64::MIN;
        self.skipped = None;
    }

    /// Whether the film is being taken up: its song is not playing yet.
    fn between(&self) -> bool {
        self.cut.is_some()
    }

    /// The act whose world belongs to that moment of the song: the last whose doors had shut by then.
    fn act_at(&self, song: f64) -> usize {
        (1..self.acts.len()).rev().find(|&k| song >= self.doors_before(k).map_or(self.acts[k].part.start(), |d| d[0])).unwrap_or(0)
    }

    /// When the doors shut before act `k`, and when they open (the song's seconds).
    fn doors_before(&self, k: usize) -> Option<[f64; 2]> {
        self.acts[k.checked_sub(1)?].part.doors
    }

    /// The act now playing, or being made ready.
    pub fn act(&self) -> usize {
        self.act_at(self.cut.map_or(self.song, |c| c.from))
    }

    /// Whether it is white, not doors, that hides how act `k`'s world is made: the film goes out into space before it.
    fn white_before(&self, k: usize) -> bool {
        if self.skipped == Some(k) { return false; }
        let before = k.checked_sub(1).map(|k| &self.acts[k].part.id);
        before.is_some_and(|id| self.sheet.parts.windows(2).any(|w| w[0].id == *id && w[1].id == SPACE))
    }

    /// How far shut doors are that far (0..1) on their way there, and on their way back.
    fn shutting(&self, k: f32) -> f32 {
        if self.calm { if k >= 1.0 { 1.0 } else { 0.0 } } else { k.clamp(0.0, 1.0).powi(2) }
    }

    fn opening(&self, k: f32) -> f32 {
        if self.calm { if k > 0.0 { 0.0 } else { 1.0 } } else { 1.0 - ta_ui::motion::in_out_cubic(k.clamp(0.0, 1.0)) }
    }

    /// The act the doors tell, its world not to be had: how far shut they are for it, and how long ago they met. They
    /// shut on its own start where there is something else to see before it, and open at the end on the room.
    fn told(&self) -> Option<(usize, f32, f32)> {
        let k = self.world.filter(|&k| self.acts[k].lost)?;
        let up = self.room == Room::Up;
        let sight = if k == 0 { up } else { self.space && self.white_before(k) };
        let from = if sight { self.acts[k].part.start() } else { self.doors_before(k).map_or(0.0, |d| d[0]) };
        let (met, back) = ((self.song - from) as f32, (self.song - self.sheet.moments.last) as f32);
        if met <= -SHUTS || up && back >= OPENS { return None; }
        let shut = if met < 0.0 { self.shutting(1.0 + met / SHUTS) } else if up && back >= 0.0 { self.opening(back / OPENS) } else { 1.0 };
        Some((k, shut, met))
    }

    /// The card of act `k` the doors tell now, for as long as its shot would be, and how far in it is; the armies' last
    /// word for them, where it is their act.
    fn card_told(&self, k: usize) -> Option<(Card, f32)> {
        const COMES: f32 = 0.18;
        let act = &self.acts[k];
        let shot = act.part.cuts.windows(2).rposition(|cut| self.song >= cut[0])?;
        let card = if act.cards.is_empty() { cards::last_word() } else { act.cards.get(shot)?.clone()? };
        let (since, left) = ((self.song - act.part.cuts[shot]) as f32, (act.part.cuts[shot + 1] - self.song) as f32);
        Some((card, if self.calm { 1.0 } else { smooth(since / COMES).min(smooth(left / COMES)) }))
    }

    /// How far shut the doors are, and how long ago they met.
    fn doors(&self) -> (f32, f32) {
        let told = self.told();
        if let Some(c) = &self.cut {
            if c.dark { return (0.0, 0.0); }
            // (Shut already on an act they tell.)
            return (self.shutting(c.since / SHUTS).max(told.map_or(0.0, |t| t.1)), c.since - SHUTS);
        }
        if let Some((_, shut, met)) = told { return (shut, met); }
        let k = self.act_at(self.song + SHUTS as f64);
        if let Some([shut, open]) = self.doors_before(k) {
            let (shuts, opens) = if self.white_before(k) { (WHITENS, CLEARS) } else { (SHUTS, OPENS) };
            let met = (self.song - shut) as f32;
            if met < 0.0 && met > -shuts { return (self.shutting(1.0 + met / shuts), met); }
            let open = open.max(self.opened);
            if met >= 0.0 && (self.world != Some(k) || self.song < open) { return (1.0, met); }
            if met >= 0.0 && self.song < open + opens as f64 { return (self.opening((self.song - open) as f32 / opens), met); }
        }
        // (After a skip into the middle of an act.)
        let since = (self.song - self.opened) as f32;
        if (0.0..OPENS).contains(&since) { return (self.opening(since / OPENS), 9.0); }
        (0.0, 0.0)
    }

    /// What the picture is of now (behind the doors, if they are shut).
    pub fn picture(&self) -> Picture {
        if self.world.is_none() || self.cut.is_some_and(|c| c.dark) { return Picture::Dark; }
        if self.room == Room::Up && room::indoors(&self.sheet.moments, self.song) { return Picture::Room; }
        if self.space && self.space_clock().is_some() { return Picture::Space; }
        Picture::Battle
    }

    /// How long the world from orbit has been there, in its part of the song.
    pub fn space_clock(&self) -> Option<f32> {
        let part = self.sheet.part(SPACE)?;
        (self.song >= part.start() && self.song < part.end()).then(|| (self.song - part.start()) as f32)
    }

    /// What the room does now.
    pub fn filmed(&self) -> crate::intro_room::Filmed {
        room::at(&self.sheet.moments, self.song, self.calm)
    }

    /// Whether the picture is of the war as it looked in 1997: on the tube, that night.
    pub fn in_1997(&self) -> bool {
        self.picture() == Picture::Room && self.song < self.sheet.moments.band
    }

    /// The act whose world is to be made now: the one that belongs here is not there, and nothing on the screen
    /// moves (it is not drawn while a world is made).
    pub fn wants(&self) -> Option<usize> {
        let to = self.act();
        let (shut, met) = self.doors();
        let still = self.cut.is_some_and(|c| c.dark) || shut >= 1.0 && met >= RINGS;
        (self.world != Some(to) && still && self.still >= 2).then_some(to)
    }

    /// The units selected now: each keeps the moment it came to be.
    pub fn pick(&mut self, selection: &[ta_sim::UnitId]) {
        if self.picked.len() == selection.len() && selection.iter().all(|id| self.picked.contains_key(id)) { return; }
        let was = std::mem::take(&mut self.picked);
        self.picked = selection.iter().map(|id| (*id, was.get(id).copied().unwrap_or(self.clock))).collect();
    }

    /// The world of act `k` cannot be made: the doors stay shut for it, and tell its cards.
    pub fn lose(&mut self, k: usize) {
        self.made(k, None);
        self.acts[k].lost = true;
    }

    /// The world of act `k` is there.
    pub fn made(&mut self, k: usize, run: Option<crate::stage::StageRun>) {
        self.acts[k].lost = false;
        self.world = Some(k);
        self.run = run;
        self.clock = 0.0;
        // (Later than the doors were to open: they open now.)
        if self.cut.is_none() { self.opened = self.song; }
    }

    /// Where the act's battle is to be: its scene's seconds.
    pub fn battle_clock(&self) -> f32 {
        let Some(k) = self.world else { return 0.0 };
        ((self.cut.map_or(self.song, |c| c.from) - self.acts[k].begins()) as f32).max(0.0)
    }

    /// The song's second its music is to be played from now, if it is time for that: the film goes on from there.
    pub fn music_due(&mut self, free: bool) -> Option<f64> {
        let c = self.cut?;
        let least = if c.dark { 0.3 } else { SHUT_LEAST };
        // (Taken up in the room, it waits for the room.)
        if self.room == Room::Coming && room::indoors(&self.sheet.moments, c.from) { return None; }
        if self.world != Some(self.act()) || c.since < least || self.battle_clock() - self.clock > 0.1 { return None; }
        self.cut = None;
        self.song = c.from;
        self.opened = if c.dark { f64::MIN } else { c.from };
        self.skipped = (!c.dark).then(|| self.act_at(c.from));
        self.scored = true;
        self.waiting = (!free).then_some(0.0);
        Some(c.from)
    }

    /// The film's clocks move on by `dt`: with the music when it is heard (`music`: its position, as far as it has
    /// been mixed), else on their own (`free`: a capture's fixed clock, or no sound).
    pub fn follow(&mut self, music: Option<f64>, dt: f32, free: bool) {
        self.frames += 1;
        let still = match &mut self.cut {
            Some(c) => { c.since += dt; c.dark || c.since > SHUTS }
            None => self.doors().0 >= 1.0,
        };
        self.still = if still { self.still + 1 } else { 0 };
        if !self.scored { return; }
        let music = music.filter(|_| !free && self.song < self.sheet.moments.stop).map(|m| m - HEARD_LATER);
        if let Some(waited) = self.waiting {
            match music {
                // (Heard: the clock with it.)
                Some(m) if m > self.song => { self.waiting = None; self.song = m; }
                _ if waited + dt > MUSIC_WAIT => {
                    log::warn!("credits: the music was not heard; the film plays on without it");
                    self.waiting = None;
                }
                _ => self.waiting = Some(waited + dt),
            }
            return;
        }
        let next = self.song + dt as f64;
        self.song = match music {
            // (Its position moves on in the mixer's steps: the clock eased onto it, or put back on it when far off.)
            Some(m) if (m - next).abs() > 0.25 => m,
            Some(m) => next + (m - next) * 0.1,
            None => next,
        };
    }

    /// The song cannot be played: the film goes on in its own time.
    pub fn without_music(&mut self) {
        self.waiting = None;
    }

    /// Skips ahead to the next act, or to the end after the last. True when the music is to be let go.
    pub fn skip(&mut self) -> bool {
        if self.between() || self.song >= self.sheet.moments.stop { return false; }
        let starts = self.acts.iter().map(|a| a.part.start());
        self.asked = std::time::Instant::now();
        // (The room at the start, then act by act.)
        let next = starts.into_iter().find(|&s| s > self.song + SHUTS as f64);
        match next {
            Some(from) => self.cut = Some(Cut { from, since: 0.0, dark: false }),
            None => self.song = self.sheet.moments.stop,
        }
        self.scored = next.is_none();
        self.waiting = None;
        true
    }

    /// Brings the act's battle to `to` (its own seconds: where the song is) from where it is, a step at a time (at
    /// most [`CATCH_UP_STEP`]): a frame's worth of it as it plays, or all the seconds a world made late (or a stall)
    /// left it behind, which a frame plays at once, those long past not heard.
    pub fn catch_up(&mut self, to: f32, battle: &mut dyn Battle) {
        let mut now = self.clock;
        while to - now > 1e-4 {
            let dt = (to - now).min(CATCH_UP_STEP);
            let reached = battle.step(dt, to - (now + dt) > STALE);
            // (It went no further: paused, or its ticks behind the clock.)
            if reached <= now + 1e-6 { break; }
            now = reached;
        }
        self.clock = now;
    }

    /// The scene's clock for a camera held still (reduced motion): each shot where its sign stands whole, and where the
    /// camera of a scene without any comes to rest.
    pub fn held(&self, clock: f32) -> f32 {
        let Some(act) = self.world.map(|k| &self.acts[k]) else { return clock };
        if act.stage.shots.is_empty() { return act.stage.camera.keys.iter().fold(clock, |t, key| t.max(key.t)); }
        let shot = act.stage.shots.iter().find(|s| clock >= s.t && clock < s.until);
        shot.map_or(clock, |s| s.whole.unwrap_or(s.t + 1.0) + 0.5)
    }

    /// The whole film's progress at this moment (0..1).
    fn progress(&self) -> f32 {
        ((self.cut.map_or(self.song, |c| if c.dark { c.from } else { self.song }) / self.sheet.moments.stop.max(1.0)) as f32).clamp(0.0, 1.0)
    }

    /// The lamps on the doors before act `k`: one for each of the beats they are shut for, the last lit as they open;
    /// and how many of them are lit. (Skipped on, there are no beats to count.)
    fn lamps(&self, k: usize) -> (usize, f32) {
        const COMES: f32 = 0.09;
        if let Some(c) = &self.cut {
            return (4, ((c.since - SHUTS) / (SHUT_LEAST - SHUTS)).clamp(0.0, 1.0) * 3.0);
        }
        let Some([shut, open]) = self.doors_before(k).filter(|_| self.skipped != Some(k)) else { return (4, 4.0) };
        let beats = self.sheet.beats_in(shut - 0.05, open + 0.05);
        let lit: f32 = beats.iter().map(|beat| ((self.song - beat) as f32 / COMES).clamp(0.0, 1.0)).sum();
        let there = self.world == Some(k);
        (beats.len(), if there { lit } else { lit.min(beats.len() as f32 - 1.0) })
    }

    /// What the page draws over the picture.
    pub fn showing(&self) -> Showing {
        let (shut, met) = self.doors();
        let song = self.song as f32;
        let act = self.act_at(self.cut.map_or(self.song + SHUTS as f64, |c| c.from));
        let after = song - self.sheet.moments.stop as f32;
        // (Taken up in the middle, it comes out of the dark at once.)
        let dark = match self.cut { Some(c) if c.dark => 1.0, _ if self.world.is_none() => 1.0, _ => 1.0 - smooth(song / DAWNS) };
        let between = |from: f32, until: f32| if self.between() { 0.0 } else { smooth((song - from) / 0.8).min(1.0 - smooth((song - until) / 0.8)) };
        // (An act the doors tell stands on them till the next one's are due, or the white before that.)
        let on = self.told().map(|t| t.0).filter(|&k| self.cut.is_none() && (k == act || self.white_before(act)));
        // (A skip has doors, wherever it goes.)
        let white = self.cut.is_none() && self.white_before(act) && on.is_none();
        let night = self.picture() == Picture::Room && song < self.sheet.moments.band as f32;
        let orbit = self.sheet.part(SPACE).filter(|_| self.picture() == Picture::Space).map(|p| [p.start() as f32 + LATER[0], p.end() as f32 - LATER[1] - 0.8]);
        Showing {
            dark,
            doors: (shut > 0.0 && !white).then(|| {
                let act = on.unwrap_or(act);
                let (lamps, lit) = self.lamps(act);
                Doors { shut, met, act, world: self.acts[act].world().to_string(), title: self.acts[act].spec.title.clone(), lamps, lit, card: on.and_then(|k| self.card_told(k)) }
            }),
            white: if white { shut } else { 0.0 },
            year: if night { between(YEAR[0], YEAR[1]) } else { 0.0 },
            title: between(TITLE[0], TITLE[1]),
            later: orbit.map_or(0.0, |[from, until]| between(from, until)),
            last: smooth((after - LAST_PAGE) / 1.2),
            buttons: after > BUTTONS,
            hint: between(0.8, 6.0),
            progress: if after < 0.0 { self.progress() } else { 0.0 },
        }
    }
}

#[cfg(test)]
mod tests;
