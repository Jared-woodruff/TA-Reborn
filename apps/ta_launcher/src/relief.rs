//! The launcher's maps in relief: a map laid on the war room's table (`ta_render::sand_table`), its
//! ground lit and its water moving, as the game's menus and its loading screen have it. The launcher's
//! own interface is drawn by other means, so a worker draws the table on a graphics device of its own
//! (`ta_render::table_studio`) and hands each picture back.
//!
//! A page asks every frame for its picture as it would have it ([`Reliefs::show`]) and draws the last one
//! made. One picture a place is under way at a time, and the next is drawn as the page wants it by then:
//! a slow card draws fewer of them, never late ones, then smaller ones, and one too slow for that has them
//! stand still ([`Pace`]). The device is opened when the first is wanted, and let go once none has been for a
//! while ([`IDLE`]) or a game starts ([`Reliefs::rest`]).
//!
//! Where the card or its driver will have none of it a page keeps its flat picture. A driver that takes
//! the whole launcher down with it is found out at the next start ([`Latch`]), not tried at every one.
//! `TA_SAND_TABLE_OFF=1`, as in the game: the flat pictures, to compare.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2, vec2};
use ta_data::GameData;
use ta_formats::image::Palette;
use ta_render::sand_table::{FROM_ABOVE, Gathering, Ground, Pose, Shot, Sight, Start};
use ta_render::table_studio::{TablePicture, TableStudio};
use ta_vfs::Vfs;
use ta_vfs::mods::ModInfo;

use crate::fields::Files;

/// The device is let go after this long with nothing to draw.
const IDLE: Duration = Duration::from_secs(20);
/// How many maps' lands are kept, the last shown.
const LANDS: usize = 3;
/// The most a relief is drawn at (pixels): a larger one, on a dense screen, is drawn smaller and shown
/// enlarged.
const MOST: f32 = 1_500_000.0;
/// How long closing the launcher waits for a picture under way.
const PARTING: Duration = Duration::from_millis(1500);
/// The two sides' colours (linear): the Arm's blue, the Core's red.
const SIDES: [[f32; 3]; 2] = [[0.05, 0.17, 1.0], [1.0, 0.09, 0.03]];

/// How much (a share) of the card's time a relief that moves by itself may take.
const CARDS_SHARE: f64 = 0.25;
/// The steps it goes down by on a card that does not keep up: how many pictures a second, and the most pixels
/// of one. Past the last it stands still.
const STEPS: [(f64, f32); 4] = [(30.0, MOST), (20.0, MOST), (15.0, 1_000_000.0), (12.0, 650_000.0)];
/// From which of them on pictures that come in two kinds are the coarser one.
const COARSE: usize = 2;
/// How long pictures are too slow for their step (seconds), and at least how many of them running, before they
/// go down; and quick enough for the one above it before they go up again. (Another program, or the launcher's
/// other pictures, may have the card for a moment.)
const GIVES_WAY: (f64, u32) = (1.0, 6);
const COMES_BACK: (f64, u32) = (4.0, 30);
/// A picture that takes longer than this (seconds) is none that moves: two of them running are enough.
const FAR_TOO_SLOW: f64 = 0.25;
/// How many pictures running of what stands still but where the player moves it, quick enough for the last step,
/// have it move by itself again. What nobody moves is tried once more after so long (seconds), each time after
/// twice as long.
const MOVES_AGAIN: u32 = 6;
const TRIED_AGAIN: f64 = 30.0;

/// How the pictures of something that moves go on the card there is: how many a second, how large, or that they
/// stand still. By steps ([`STEPS`]), and slowly from one to the next: one that took a little longer than the
/// last changes nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    step: usize,
    /// The pictures running that were too slow for their step, or quick enough for the one above it: since
    /// when, how many, and the quickest of them (seconds).
    slow: Option<(f64, u32, f64)>,
    quick: Option<(f64, u32)>,
    /// How often it has come to stand still, and since when (none while it stands: for good).
    stood: (u32, Option<f64>),
    /// How many pixels its pictures would have.
    wanted: f32,
}

impl Pace {
    /// How many pictures a second what is left to itself moves at.
    pub fn rate(&self) -> f64 {
        STEPS[self.step.min(STEPS.len() - 1)].0
    }

    /// Whether it stands still: the card is too slow for it, or there is none and the processor draws.
    pub fn stands(&self) -> bool {
        self.step >= STEPS.len()
    }

    /// Whether those that move are to be coarser than they might be, for what has but the two kinds.
    pub fn coarse(&self) -> bool {
        self.step >= COARSE
    }

    /// How large the next picture is for `points` of the page at `scale` pixels a point. (One that stands still
    /// is as sharp as it can be.)
    pub fn pixels(&mut self, points: Vec2, scale: f32) -> [usize; 2] {
        self.wanted = points.x.max(1.0) * points.y.max(1.0) * scale * scale;
        at_most(points * scale, STEPS.get(self.step).map_or(MOST, |step| step.1))
    }

    /// What has stood still for long enough is tried once more (`now`: egui's time).
    pub fn try_again(&mut self, now: f64) {
        let (times, since) = self.stood;
        if self.stands() && since.is_some_and(|since| now - since >= TRIED_AGAIN * f64::from(1u32 << times.saturating_sub(1).min(8))) {
            (self.step, self.slow, self.quick) = (STEPS.len() - 1, None, None);
        }
    }

    /// A picture came (`now`: egui's time) that took so long to draw, of something the card had already. How
    /// large they are at each step is the reliefs' own ([`Self::pixels`]).
    pub fn saw(&mut self, now: f64, took: Duration) {
        let wanted = self.wanted;
        self.judge(now, took, |step| wanted.min(STEPS.get(step).map_or(MOST, |step| step.1)));
    }

    /// [`Self::saw`], of a picture that comes in two kinds, the finer with `times` the pixels: as its step has it.
    pub fn saw_one_of_two(&mut self, now: f64, took: Duration, times: f32) {
        self.judge(now, took, |step| if step >= COARSE { 1.0 } else { times });
    }

    /// `work`: how much of it a picture is at each step (standing still, at the one past the last).
    fn judge(&mut self, now: f64, took: Duration, work: impl Fn(usize) -> f32) {
        if !ATTENDED.load(Ordering::Relaxed) {
            return;
        }
        let took = took.as_secs_f64();
        let room = |step: usize| CARDS_SHARE / STEPS[step].0;
        // (How long one that took `took` here would take there; as long, where nobody has told how large they are.)
        let here = work(self.step);
        let there = |took: f64, step: usize| if here > 0.0 { took * f64::from(work(step) / here) } else { took };
        if self.stands() {
            let last = STEPS.len() - 1;
            let (since, times) = self.quick.unwrap_or((now, 0));
            self.quick = (there(took, last) <= room(last) * 0.7).then_some((since, times + 1));
            if times + 1 >= MOVES_AGAIN && self.quick.is_some() && self.stood.1.is_some() {
                (self.step, self.quick) = (last, None);
            }
        } else if took > room(self.step) {
            self.quick = None;
            let (since, times, quickest) = self.slow.map_or((now, 1, took), |(since, times, quickest)| (since, times + 1, quickest.min(took)));
            self.slow = Some((since, times, quickest));
            if quickest > FAR_TOO_SLOW && times >= 2 || now - since >= GIVES_WAY.0 && times >= GIVES_WAY.1 {
                let step = (self.step + 1..STEPS.len()).find(|&step| there(quickest, step) <= room(step));
                (self.step, self.slow) = (step.unwrap_or(STEPS.len()), None);
                if self.stands() {
                    self.stood = (self.stood.0 + 1, Some(now));
                }
            }
        } else {
            self.slow = None;
            if self.step == 0 || there(took, self.step - 1) > room(self.step - 1) * 0.7 {
                self.quick = None;
                return;
            }
            let (since, times) = self.quick.map_or((now, 1), |(since, times)| (since, times + 1));
            self.quick = Some((since, times));
            if now - since >= COMES_BACK.0 && times >= COMES_BACK.1 {
                (self.step, self.quick, self.stood) = (self.step - 1, None, (0, None));
            }
        }
    }

    /// There is no card: what it would have shown moving stands still, for good.
    pub fn no_card(&mut self) {
        (self.step, self.stood.1) = (STEPS.len(), None);
    }
}

/// Where a relief shows: each place has a picture of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The Play page's banner.
    Banner,
    /// The Maps page's details.
    Details,
    /// The Profile page's plate.
    Plate,
    /// None: what is only kept on disk ([`Reliefs::keep`]).
    Kept,
}

const PLACES: usize = 4;

/// A map's land, and where its players start (world pixels).
#[derive(Clone)]
pub struct Land {
    pub ground: Arc<Ground>,
    pub starts: Arc<[(f32, f32)]>,
    /// It is a mod's, not the game's own or one of TA Reborn's.
    pub modded: bool,
}

/// The game's data that lands' trees and rocks are known by, kept from one land to the next: the game as it
/// is with no mod on, and as a battle's mods made it (the banner's, the battles'); and as it is with those on
/// (the map library's).
#[derive(Default)]
pub struct Store {
    /// The last two games', the last used at the end.
    data: Vec<(String, Arc<GameData>)>,
    with_mods: Option<(Weak<Vfs>, Arc<GameData>)>,
}

impl Store {
    /// The data of the game `vfs` holds, known as `key`.
    pub fn data(&mut self, key: &str, vfs: &Vfs) -> Arc<GameData> {
        let known = match self.data.iter().position(|(known, _)| known == key) {
            Some(at) => self.data.remove(at),
            None => (key.to_string(), Arc::new(GameData::load(vfs))),
        };
        self.data.drain(..self.data.len().saturating_sub(1));
        self.data.push(known);
        self.data[self.data.len() - 1].1.clone()
    }

    /// The data of the game `mounted` has.
    fn data_of(&mut self, mounted: &Arc<Vfs>) -> Arc<GameData> {
        // (Kept, though let go of, its place in memory is no other's: the same place is the same game.)
        if let Some((known, data)) = &self.with_mods && std::ptr::eq(known.as_ptr(), Arc::as_ptr(mounted)) {
            return data.clone();
        }
        let data = Arc::new(GameData::load(mounted));
        self.with_mods = Some((Arc::downgrade(mounted), data.clone()));
        data
    }
}

/// How a land is read: on the worker, and again only once it has been let go. (No archive is left open
/// after it: a mod's could not be updated.)
pub type Read = Arc<dyn Fn(&mut Store) -> anyhow::Result<Land> + Send + Sync>;

/// A map's files were let go of before its land was read (a mod is being replaced): it can be asked for
/// again, by whoever has them anew.
#[derive(Debug)]
struct LetGo;

impl std::fmt::Display for LetGo {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("its files have been let go of")
    }
}

impl std::error::Error for LetGo {}

/// A map to show: what its land is known by, and how it is read.
#[derive(Clone)]
pub struct Source {
    pub key: String,
    pub read: Read,
}

impl Source {
    /// A map of the install at `root`, or of TA Reborn's own (`builtin`), as the game has it with no
    /// mod on; or, where they have none of that name, of one of the mods `packs`, with those on.
    pub fn installed(root: &Path, builtin: Option<PathBuf>, map: &str, packs: Vec<ModInfo>) -> Source {
        let game = format!("{}|{builtin:?}", root.display());
        let modded = format!("{game}|{}", packs.iter().map(|pack| format!("{}@{}", pack.manifest.id, pack.manifest.version)).collect::<Vec<_>>().join("+"));
        let key = format!("{}|{}", if packs.is_empty() { &game } else { &modded }, map.to_lowercase());
        let (root, map) = (root.to_path_buf(), map.to_string());
        let read = move |store: &mut Store| {
            let land = Files::new(&root, builtin.clone()).read(&map, &packs, |files, of_mods| {
                let data = store.data(if of_mods { &modded } else { &game }, files);
                let starts = files.read_opt(&format!("maps/{map}.ota")).map(|bytes| ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&bytes)))
                    .and_then(|info| info.schemas.into_iter().next())
                    .map_or_else(Vec::new, |schema| schema.start_positions.into_iter().map(|(_, x, z)| (x, z)).collect());
                let ground = ta_relief::read(files, &data, &map, None)?;
                Some(Land { ground: Arc::new(ground), starts: starts.into(), modded: of_mods })
            })?;
            land.flatten().with_context(|| format!("the map {map}"))
        };
        Source { key, read: Arc::new(read) }
    }

    /// The map `stem` of the map library's, known as `key`: from the `files` of what it comes with, painted
    /// in `palette`, what grows on it as the `game` has it. (Neither is held open for it: a mod's archive
    /// could not be replaced.)
    pub fn listed(key: String, stem: &str, files: &Arc<Vfs>, palette: &Arc<Palette>, game: &Arc<Vfs>, starts: &[(f32, f32)]) -> Source {
        let (files, game, palette, stem, starts) = (Arc::downgrade(files), Arc::downgrade(game), palette.clone(), stem.to_string(), Arc::<[(f32, f32)]>::from(starts));
        let read = move |store: &mut Store| {
            let (files, game) = files.upgrade().zip(game.upgrade()).ok_or(LetGo)?;
            let data = store.data_of(&game);
            let ground = ta_relief::read_from(&files, &palette, &game, &data, &stem, None).with_context(|| format!("the map {stem}"))?;
            Ok(Land { ground: Arc::new(ground), starts: starts.clone(), modded: false })
        };
        Source { key, read: Arc::new(read) }
    }
}

/// How a land is looked at. (Worked out where it is drawn: only the worker has the ground.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// Low over it, as a banner has it: so far into its slow drift (seconds), so far on the way in to it (`near`, 0..1),
    /// and so far on the way up from there to where TA looked down from (`above`, 0..1): straight over it, north up.
    Low { drift: f32, near: f32, above: f32 },
    /// Whole, on its plate: turned, tipped and risen as `pose` has it, with `margin` (pixels) kept
    /// clear round it.
    Whole { pose: Pose, margin: f32 },
}

/// A picture as a page wants it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub view: View,
    /// How far the ground has risen out of its flat picture (0..1).
    pub rise: f32,
    /// How long its water has moved for (seconds).
    pub time: f32,
    pub war: War,
}

impl Look {
    /// As a battlefield stands while its armies stand by: seen from low over it at dusk, the ground still in
    /// its colours, a column of light at each start.
    pub const STANDING: Look = Look {
        view: View::Low { drift: 0.0, near: 0.0, above: 0.0 },
        rise: 1.0,
        time: 3.0,
        war: War { night: 0.45, columns: 1.0, lit: 0.0, wave: 0.0 },
    };

    /// A land whole, a model on its plate at the same dusk: turned and tipped so far (radians) from how it
    /// stands, in a picture of this `size`.
    pub fn model(turned: f32, tipped: f32, size: [usize; 2]) -> Look {
        const TURN: f32 = -0.45;
        const TIP: f32 = 0.42;
        Look {
            view: View::Whole { pose: Pose { turn: TURN + turned, framed: TURN, tip: TIP + tipped, ..Pose::default() }, margin: size[1] as f32 * 0.022 },
            war: War { night: 0.35, ..Self::STANDING.war },
            ..Self::STANDING
        }
    }
}

/// How the player has the game show its battlefields, and so a land on the Play page: TA's way of each, or TA Reborn's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Way {
    /// Seen from straight above, north up; else from low over it.
    pub above: bool,
    /// As TA painted it: from above it lies flat, with nothing standing on it.
    pub painted: bool,
    /// In TA's own light, the day's; else at dusk, a column of light at each start.
    pub day: bool,
}

impl Way {
    /// As the settings have it.
    pub fn of(config: &ta_config::Config) -> Way {
        use ta_config::Part;
        Way { above: Part::Camera.leans_classic(config), painted: Part::Worlds.leans_classic(config), day: Part::Effects.leans_classic(config) }
    }

    /// Whether the land lies flat so.
    pub fn flat(self) -> bool {
        self.above && self.painted
    }

    /// A battlefield standing by, shown so ([`Look::STANDING`]).
    pub fn standing(self) -> Look {
        let as_it_comes = Look::STANDING;
        Look {
            view: View::Low { drift: 0.0, near: 0.0, above: if self.above { 1.0 } else { 0.0 } },
            rise: if self.flat() { 0.0 } else { 1.0 },
            war: if self.day { War::default() } else { as_it_comes.war },
            ..as_it_comes
        }
    }

    /// What a picture of it so is known by.
    pub fn key(self) -> String {
        [(self.above, "above"), (self.painted, "painted"), (self.day, "day")].iter().filter(|(on, _)| *on).map(|(_, name)| format!("|{name}")).collect()
    }
}

/// A battle gathering on the land, the sides by turns at its starts ([`Gathering`]): how far night has
/// come down on it, how strongly the starts' columns of light stand, how far the light has gone out from
/// them, and the wave that crosses the land at the end (each 0..1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct War {
    pub night: f32,
    pub columns: f32,
    pub lit: f32,
    pub wave: f32,
}

/// The look of the pictures kept on disk ([`Reliefs::keep`], [`Still`]): raised when they are drawn
/// otherwise.
pub const LOOKS: u32 = 4;

/// A picture of a land to draw once and no more ([`Reliefs::draw_still`]): the land has been read, so that
/// the worker is not kept from the pages' own.
pub struct Still {
    /// What it is of, for whoever asked.
    pub of: String,
    pub land: Land,
    pub look: Look,
    pub size: [usize; 2],
    /// Where it is kept.
    pub file: PathBuf,
}

/// A relief as it was last drawn.
#[derive(Clone)]
pub struct Shown {
    /// Its land's ([`Source::key`]).
    pub key: String,
    pub texture: TextureHandle,
    /// Where the picture shows the land's places, in the pixels of its `size`.
    pub sight: Sight,
    pub size: [usize; 2],
    /// How it is looked at.
    #[cfg_attr(not(test), allow(dead_code, reason = "what the tests tell one picture from the next by"))]
    pub look: Look,
    /// When its land first showed (egui's time).
    pub since: f64,
}

/// How large a relief is drawn for `points` of the page at `scale` pixels a point, where the card keeps up.
pub fn pixels(points: Vec2, scale: f32) -> [usize; 2] {
    at_most(points * scale, MOST)
}

/// `size` in whole pixels, made smaller where that is more than `most` of them.
fn at_most(size: Vec2, most: f32) -> [usize; 2] {
    let size = size.max(vec2(1.0, 1.0));
    let over = (size.x * size.y / most).max(1.0).sqrt();
    [(size.x / over).round() as usize, (size.y / over).round() as usize].map(|side| side.max(1))
}

/// Low over a land from its near side, the longer way across the picture: its far edge a little under
/// the picture's top, its near one below the foot whatever its shape, so that land fills it from side to
/// side.
#[derive(Clone, Copy, Debug)]
struct Low {
    /// The place looked at, from the land's middle (table units).
    at: Vec2,
    /// How far the map is turned, and how far it swings to either side of that; how steeply the camera
    /// looks down on it (all in degrees); how much of it is seen (table units), and how far up the picture
    /// it stands.
    turn: f32,
    swing: f32,
    tip: f32,
    tall: f32,
    up: f32,
}

impl Low {
    /// `own`: the player's own start (world pixels), which a [`Self::strip`] is looked at toward.
    fn over(ground: &Arc<Ground>, aspect: f32, own: Option<(f32, f32)>) -> Low {
        /// How far under the picture's top the highest of the far edge stands (1 its half height), and the
        /// least of that however the view leans.
        const SKY: f32 = 0.27;
        const LEAST_SKY: f32 = 0.1;
        const LEANS: [(f32, f32); 5] = [(0.0, 0.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
        let aspect = aspect.max(0.2);
        let (across, down) = ground.shape.area;
        let half = vec2(across, down) / across.max(down).max(1.0);
        if half.max_elem() > half.min_elem() * Self::LONG {
            return Self::strip(ground, aspect, half, own);
        }
        // (A long land is turned less: more of it along the picture.)
        let lean = -20.0 * (1.6 * half.min_elem() / half.max_elem()).clamp(0.45, 1.0);
        let turn = if half.x >= half.y * 0.9 { lean } else { 90.0 + lean };
        // Where the land's outline stands within the picture's width: the highest of it, and the highest
        // its near side comes (-1 at the foot of the picture, 1 at its top).
        // (What is behind the eye, or hard by it, is well below the foot.)
        let outline = |swing: f32, nod: f32, tip: f32, tall: f32, at: Vec2| {
            const SIDE: usize = 24;
            let sight = Sight::through(ground, Low { at, turn, swing: Self::SWING, tip, tall, up: 0.0 }.leaning(swing, nod), 1.0, (aspect * 100.0, 100.0));
            let points: [Option<egui::Pos2>; 4 * SIDE] = std::array::from_fn(|k| {
                let s = (k % SIDE) as f32 / SIDE as f32;
                let (u, v) = match k / SIDE { 0 => (s, 0.0), 1 => (1.0, s), 2 => (1.0 - s, 1.0), _ => (0.0, 1.0 - s) };
                sight.ahead(u * across, v * down, 0.0).map(|(x, y)| egui::pos2(x / (aspect * 50.0) - 1.0, 1.0 - y / 50.0))
            });
            // (Walked round, an outline seen from above goes one way across the picture along its far
            // side, and comes back along its near one. Of a side that leaves the picture, what is in it.)
            let within = |a: egui::Pos2, b: egui::Pos2| {
                let (left, right) = if a.x <= b.x { (a, b) } else { (b, a) };
                let at = |x: f32| if right.x - left.x > 1e-4 { egui::lerp(left.y..=right.y, ((x - left.x) / (right.x - left.x)).clamp(0.0, 1.0)) } else { left.y.max(right.y) };
                (right.x > -1.05 && left.x < 1.05).then(|| at(-1.05).max(at(1.05)))
            };
            let sides = || (0..points.len()).filter_map(|k| points[k].zip(points[(k + 1) % points.len()])).filter_map(|(a, b)| Some((b.x < a.x, within(a, b)?)));
            let highest = |near: bool| sides().filter(|side| side.0 == near).map(|side| side.1).fold(f32::MIN, f32::max);
            (highest(false).max(highest(true)), highest(true))
        };
        let frame = |tip: f32, tall: f32, at: Vec2| {
            let seen = LEANS.map(|(swing, nod)| outline(swing, nod, tip, tall, at));
            let highest = seen.iter().map(|side| side.0).fold(f32::MIN, f32::max);
            let up = (1.0 - SKY - seen[0].0).min(1.0 - LEAST_SKY - highest);
            (Low { at, turn, swing: Self::SWING, tip, tall, up }, seen.iter().all(|side| side.1 + up < -1.04))
        };
        // From most of the land to as near as it takes to fill the picture.
        let (sin, cos) = lean.to_radians().abs().sin_cos();
        let most = 2.0 * (half.max_elem() * cos + half.min_elem() * sin) * 0.80 / aspect;
        let at_tip = |tip: f32| {
            let (whole, fills) = frame(tip, most, Vec2::ZERO);
            if fills {
                return whole;
            }
            let (mut near, mut far) = (most * 0.2, most);
            for _ in 0..12 {
                let mid = (near + far) / 2.0;
                if frame(tip, mid, Vec2::ZERO).1 { near = mid } else { far = mid }
            }
            frame(tip, near, Vec2::ZERO).0
        };
        // (From higher up a land fills more of the picture: a long one is looked down on sooner than cut
        // to a piece of itself.)
        let short = |low: &Low| (1.0 - low.tall / most) + (low.tip - Self::LOW) / 60.0;
        (0..8).map(|k| at_tip(Self::LOW + 3.0 * k as f32)).min_by(|a, b| short(a).total_cmp(&short(b))).expect("eight of them")
    }

    /// How many times as long as it is deep a land is a strip.
    const LONG: f32 = 4.0;

    /// The camera over a land so much longer than it is deep that it could fill the picture only from close
    /// by (TA's Shore to Shore, seven times as long): it lies across the picture as a strip, the dark before
    /// it as well as beyond it. Its middle may be open sea: of the places from there to the player's own
    /// start `own`, the one with most to see. `half`: half of it across and along (the longer 1).
    fn strip(ground: &Arc<Ground>, aspect: f32, half: Vec2, own: Option<(f32, f32)>) -> Low {
        const TIP: f32 = 34.0;
        /// How much of the picture's height its ground takes up; and how much of the slab there is over
        /// the height that is looked at ([`Self::leaning`]), its ground in the middle for it.
        const DEEP: f32 = 0.5;
        const SLAB: f32 = 0.05;
        let (across, down) = ground.shape.area;
        let (along, turn) = if half.x >= half.y { (vec2(1.0, 0.0), -6.0) } else { (vec2(0.0, 1.0), 84.0) };
        let tall = 2.0 * half.min_elem() * TIP.to_radians().sin() / DEEP;
        let low = Low { at: Vec2::ZERO, turn, swing: 2.5, tip: TIP, tall, up: 0.1 - 2.0 * SLAB * TIP.to_radians().cos() / tall };
        let Some(own) = own else { return low };
        let start = ((vec2(own.0 / across, own.1 / down) * 2.0 - Vec2::splat(1.0)) * half).dot(along);
        // (As far as its end is a tenth of the picture in from the side.)
        let end = (half.max_elem() - 0.8 * tall * aspect / 2.0).max(0.0);
        let looks = (0..=8).map(|k| Low { at: along * (start.clamp(-end, end) * k as f32 / 8.0), ..low });
        looks.map(|low| (low.worth(ground, own, aspect), low)).reduce(|best, next| if next.0 > best.0 + 0.01 { next } else { best }).map_or(low, |(_, best)| best)
    }

    /// How much there is to see of `ground` so, `aspect` times as wide as it is tall: dry land in up to two
    /// thirds of the picture, and the start `own`, best not at its edge.
    fn worth(self, ground: &Arc<Ground>, own: (f32, f32), aspect: f32) -> f32 {
        const SIDE: usize = 48;
        let ((across, down), wide) = (ground.shape.area, aspect * 100.0);
        let sight = Sight::through(ground, self.leaning(0.0, 0.0), 1.0, (wide, 100.0));
        let within = |x: f32, z: f32| sight.ahead(x, z, 0.0).filter(|&(x, y)| (0.0..wide).contains(&x) && (0.0..100.0).contains(&y));
        let (mut seen, mut dry) = (0, 0);
        for k in 0..SIDE * SIDE {
            let (u, v) = ((k % SIDE) as f32 / (SIDE - 1) as f32, (k / SIDE) as f32 / (SIDE - 1) as f32);
            if within(u * across, v * down).is_some() {
                seen += 1;
                dry += usize::from(ground.surface(u, v) <= ground.height(u, v) + 0.5);
            }
        }
        let land = (dry as f32 / seen.max(1) as f32 * 1.5).min(1.0);
        let start = within(own.0, own.1).map_or(0.0, |(x, _)| 1.0 - ((x / wide - 0.5).abs() * 2.0 - 0.6).clamp(0.0, 0.4));
        land + 0.6 * start
    }

    /// The lowest the camera looks over a land (degrees above the level), and how far that swings to
    /// either side.
    const LOW: f32 = 19.0;
    const SWING: f32 = 5.0;

    /// The camera `swing` of the way to one side (-1 to 1), and `nod` of the way up.
    fn leaning(self, swing: f32, nod: f32) -> Shot {
        Shot {
            turn: (self.turn + self.swing * swing).to_radians(),
            tip: (self.tip + 1.5 * nod).to_radians(),
            at: glam::Vec3::new(self.at.x, 0.10, self.at.y),
            away: self.tall * 3.0,
            tall: self.tall,
            shift: glam::Vec2::new(0.0, self.up),
        }
    }

    /// The camera `drift` seconds into its slow swing to either side, and `near` of the way in: a quarter closer, the
    /// same place in the middle.
    fn at(self, drift: f32, near: f32) -> Shot {
        let along = std::f32::consts::TAU * drift / 48.0;
        Low { tall: self.tall * (1.0 - 0.25 * near.clamp(0.0, 1.0)), ..self }.leaning(along.sin() * 0.7, (along * 0.5).sin() * 0.7)
    }
}

/// Straight over a land, north up, as TA showed its battlefields: so near that the land fills the picture (`aspect` times
/// as wide as it is tall) whatever its shape, and slowly on over it, `drift` seconds into that; `near` of the way in.
fn overhead(ground: &Ground, aspect: f32, drift: f32, near: f32) -> Shot {
    /// How much of the most that would fill the picture is seen, and how far the view goes from the middle toward the
    /// land's edges; how long it takes to come round (seconds).
    const SEEN: f32 = 0.62;
    const GOES: f32 = 0.6;
    const ROUND: f32 = 150.0;
    let (across, down) = ground.shape.area;
    let half = vec2(across, down) / across.max(down).max(1.0);
    let tall = (2.0 * half.y).min(2.0 * half.x / aspect.max(0.2)) * SEEN;
    let room = (half - vec2(tall * aspect, tall) * 0.5).max(Vec2::ZERO) * GOES;
    let along = std::f32::consts::TAU * drift / ROUND;
    let tall = tall * (1.0 - 0.25 * near.clamp(0.0, 1.0));
    Shot { turn: 0.0, tip: FROM_ABOVE, at: glam::Vec3::new(room.x * along.sin(), 0.0, room.y * (along * 2.0).sin()), away: tall * 3.0, tall, shift: glam::Vec2::ZERO }
}

// ---- What the pages have ---------------------------------------------------------------------

/// The launcher's reliefs: one worker, a picture a place.
pub struct Reliefs {
    /// How the worker opens its device; none: no reliefs here.
    open: Option<Open>,
    latch: Latch,
    worker: Option<(Arc<Shared>, JoinHandle<()>)>,
    places: [Option<Showing>; PLACES],
    paces: [Pace; PLACES],
    refused: bool,
}

/// What shows at a place.
struct Showing {
    key: String,
    shown: Option<Shown>,
    /// The picture last asked for, and whether it is still under way.
    asked: Option<(Look, [usize; 2])>,
    waiting: bool,
    /// Its land could not be read.
    unread: bool,
}

impl Reliefs {
    /// The launcher's own, its latch kept under its data folder.
    pub fn new(data: &Path) -> Reliefs {
        let off = cfg!(test) || std::env::var_os("TA_SAND_TABLE_OFF").is_some();
        Self::with((!off).then_some(open_studio as Open), Latch::at(Some(data.join("cache").join("relief.opening"))))
    }

    fn with(open: Option<Open>, latch: Latch) -> Reliefs {
        Reliefs { open, latch, worker: None, places: std::array::from_fn(|_| None), paces: Default::default(), refused: false }
    }

    /// Whether there are none here, for good: the pages show their flat pictures.
    pub fn refused(&self) -> bool {
        self.refused || self.open.is_none()
    }

    /// How the pictures at `place` go on this card.
    pub fn pace(&self, place: Place) -> Pace {
        self.paces[place as usize]
    }

    /// How large the next picture at `place` is, for `points` of the page at `scale` pixels a point: as large as
    /// the card keeps up with.
    pub fn pixels(&mut self, place: Place, points: Vec2, scale: f32) -> [usize; 2] {
        self.paces[place as usize].pixels(points, scale)
    }

    /// The relief of `source` at `place`, as it was last drawn, and the next one asked for as `look` has
    /// it, `size` pixels large. None until its first picture is there, nor where there can be none. The
    /// page is drawn again as soon as a picture is there, unless its next frame comes by itself soon
    /// enough (`paced`).
    pub fn show(&mut self, ctx: &Context, place: Place, source: &Source, look: Look, size: [usize; 2], paced: bool) -> Option<Shown> {
        let at = place as usize;
        if self.places[at].as_ref().is_none_or(|showing| showing.key != source.key) {
            self.places[at] = Some(Showing { key: source.key.clone(), shown: None, asked: None, waiting: false, unread: false });
        }
        self.take_in(ctx);
        if self.refused() {
            return None;
        }
        let showing = self.places[at].as_mut()?;
        if !showing.waiting && !showing.unread && showing.asked != Some((look, size)) {
            let wake = (!paced || showing.shown.is_none()).then(|| ctx.clone());
            let wish = Wish { source: source.clone(), look, size: (size[0] as u32, size[1] as u32), keep: None, wake };
            (showing.asked, showing.waiting) = (Some((look, size)), true);
            self.ask(place, wish);
        }
        self.places[at].as_ref()?.shown.clone()
    }

    /// The relief at `place` as it was last drawn, and no other asked for.
    pub fn last(&self, place: Place) -> Option<Shown> {
        self.places[place as usize].as_ref()?.shown.clone()
    }

    /// Whether the land at `place` could not be read (or there is none for good): its flat picture is
    /// all there will be.
    pub fn failed(&self, place: Place) -> bool {
        self.refused() || self.places[place as usize].as_ref().is_some_and(|showing| showing.unread)
    }

    /// Has the relief of `source` as `look` has it kept at `file`, to be shown at once the next time the
    /// launcher starts: `size` pixels large. Best effort, and once it has the time.
    pub fn keep(&mut self, source: &Source, look: Look, size: [usize; 2], file: PathBuf) {
        if self.refused() || self.worker.is_none() {
            return;
        }
        self.places[Place::Kept as usize] = None;
        self.ask(Place::Kept, Wish { source: source.clone(), look, size: (size[0] as u32, size[1] as u32), keep: Some(file), wake: None });
    }

    /// Has `still` drawn once the pages' own pictures leave the time for it, kept in its file and handed back
    /// by [`Self::stills_drawn`]; the page is drawn again then. (While a game has the card none is:
    /// [`Self::rest`] forgets those asked for.)
    pub fn draw_still(&mut self, ctx: &Context, still: Still) {
        if self.worker_there() && let Some((shared, _)) = &self.worker {
            shared.board().stills.push_back((still, ctx.clone()));
            shared.ready.notify_one();
        }
    }

    /// The stills drawn since, each by what it is of; none of one that could not be.
    pub fn stills_drawn(&mut self) -> Vec<(String, Option<ColorImage>)> {
        self.worker.as_ref().map(|(shared, _)| std::mem::take(&mut shared.board().drawn)).unwrap_or_default()
    }

    /// Whether every picture asked for has come (or never will): for captures.
    pub fn idle(&self) -> bool {
        self.refused() || self.places.iter().flatten().all(|showing| !showing.waiting)
    }

    /// Lets the device and the lands go: a game has started, and has the card to itself. (The pictures
    /// stay as they are; a page that asks for another has them back in a moment.)
    pub fn rest(&mut self) {
        if let Some((shared, _)) = &self.worker {
            shared.board().rest = true;
            shared.ready.notify_one();
        }
    }

    fn ask(&mut self, place: Place, wish: Wish) {
        if self.worker_there() && let Some((shared, _)) = &self.worker {
            shared.board().wishes[place as usize] = Some(wish);
            shared.ready.notify_one();
        }
    }

    /// Whether there is a worker: one is set to work the first time.
    fn worker_there(&mut self) -> bool {
        if self.worker.is_none() && !self.refused {
            let Some(open) = self.open else { return false };
            if self.latch.ended() >= Latch::TRIES {
                log::warn!("maps in relief: the launcher ended {} times running as they were begun: flat pictures until its next version", self.latch.ended());
                self.refused = true;
                return false;
            }
            let shared = Arc::new(Shared::default());
            let (theirs, latch) = (shared.clone(), self.latch.clone());
            match std::thread::Builder::new().name("map relief".into()).spawn(move || work(&theirs, open, latch)) {
                Ok(worker) => self.worker = Some((shared, worker)),
                Err(error) => {
                    log::warn!("maps in relief: {error}");
                    self.refused = true;
                }
            }
        }
        self.worker.is_some()
    }

    /// Takes in what the worker has made since.
    fn take_in(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        self.paces[Place::Banner as usize].try_again(now);
        let Some((shared, _)) = &self.worker else { return };
        let (made, refused) = {
            let mut board = shared.board();
            (std::mem::take(&mut board.made), board.refused.take())
        };
        if let Some(why) = refused {
            log::warn!("maps in relief: {why}: flat pictures instead");
            self.refused = true;
        }
        for ((at, showing), made) in self.places.iter_mut().enumerate().zip(made) {
            let (Some(showing), Some(made)) = (showing, made) else { continue };
            // (Another map's, asked for before this one.)
            if showing.key != made.key {
                continue;
            }
            showing.waiting = false;
            match made.outcome {
                Ok(drawn) => {
                    let (size, pace) = (drawn.image.size, &mut self.paces[at]);
                    match drawn.took {
                        // (The plate's turns with the pointer, and no longer: it may have the card as it does.)
                        Took::Moving(took) if at != Place::Plate as usize || took.as_secs_f64() > FAR_TOO_SLOW => pace.saw(now, took),
                        Took::Moving(_) | Took::First => {}
                        Took::NoCard => pace.no_card(),
                    }
                    log::trace!("a map in relief at {at}: {size:?} in {:?}, {pace:?}", drawn.took);
                    let (texture, since) = match showing.shown.take() {
                        Some(mut last) => {
                            last.texture.set(drawn.image, TextureOptions::LINEAR);
                            (last.texture, last.since)
                        }
                        None => (ctx.load_texture("map relief", drawn.image, TextureOptions::LINEAR), now),
                    };
                    showing.shown = Some(Shown { key: made.key, texture, sight: drawn.sight, size, look: made.look, since });
                }
                Err(Some(why)) => {
                    log::warn!("a map in relief: {why}");
                    showing.unread = true;
                }
                Err(None) => showing.asked = None,
            }
        }
    }
}

impl Drop for Reliefs {
    fn drop(&mut self) {
        let Some((shared, worker)) = self.worker.take() else { return };
        shared.board().stop = true;
        shared.ready.notify_one();
        // (A driver that has hung keeps no launcher from closing.)
        let since = Instant::now();
        while !worker.is_finished() && since.elapsed() < PARTING {
            std::thread::sleep(Duration::from_millis(4));
        }
        if worker.is_finished() {
            let _ = worker.join();
        } else {
            self.latch.over();
        }
    }
}

/// A mark on disk from just before the device is opened until its first picture is there: found at the
/// next start, the launcher went down in between, as it does where the graphics driver fails inside its
/// own code. Twice running, and this version draws no reliefs any more. (One closed by its player in
/// between leaves none, [`Latch::over`]; and a run counts once, however often it opens the device.)
#[derive(Clone)]
pub(crate) struct Latch {
    file: Option<PathBuf>,
    told: Arc<Mutex<Told>>,
}

/// Whether somebody is at this launcher ([`unattended`]).
static ATTENDED: AtomicBool = AtomicBool::new(true);

/// This launcher is only pictured or filmed. It leaves no marks, nor goes by any: several of those run side by
/// side on one profile, each of which would take another's mark for a start that went down. And its pictures
/// are a quick card's, however long they take.
pub(crate) fn unattended() {
    ATTENDED.store(false, Ordering::Relaxed);
}

/// What a latch knows by now.
struct Told {
    /// How many starts of this version before this one, running, went down so; none any more once it has
    /// gone well.
    before: u32,
    /// The launcher is closing: what is still being opened is given up, and nothing went down with it.
    over: bool,
}

impl Latch {
    pub(crate) const TRIES: u32 = 2;

    /// Kept in `file` (none: nowhere).
    pub(crate) fn at(file: Option<PathBuf>) -> Latch {
        let file = file.filter(|_| ATTENDED.load(Ordering::Relaxed));
        let text = file.as_deref().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
        let before = text.trim().strip_prefix(env!("CARGO_PKG_VERSION")).and_then(|times| times.trim().parse().ok()).unwrap_or(0);
        Latch { file, told: Arc::new(Mutex::new(Told { before, over: false })) }
    }

    fn told(&self) -> MutexGuard<'_, Told> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many starts of this version before this one, running, went down so.
    pub(crate) fn ended(&self) -> u32 {
        self.told().before
    }

    /// Just before the device is opened.
    pub(crate) fn begin(&self) {
        let told = self.told();
        if !told.over {
            self.mark(told.before + 1);
        }
    }

    /// It went well, or was refused in so many words.
    pub(crate) fn done(&self) {
        let mut told = self.told();
        told.before = 0;
        self.mark(0);
    }

    /// The launcher closes while the device is still being opened.
    pub(crate) fn over(&self) {
        let mut told = self.told();
        told.over = true;
        self.mark(told.before);
    }

    /// `times` on disk (none: no mark).
    fn mark(&self, times: u32) {
        let Some(file) = &self.file else { return };
        if times == 0 {
            let _ = std::fs::remove_file(file);
        } else if file.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok()) {
            let _ = std::fs::write(file, format!("{} {times}", env!("CARGO_PKG_VERSION")));
        }
    }
}

// ---- The worker ------------------------------------------------------------------------------

/// A picture to draw.
struct Wish {
    source: Source,
    look: Look,
    size: (u32, u32),
    /// Written there as well ([`Reliefs::keep`]).
    keep: Option<PathBuf>,
    /// The page to draw again once it is there.
    wake: Option<Context>,
}

impl Wish {
    fn done(&self) {
        if let Some(ctx) = &self.wake {
            ctx.request_repaint();
        }
    }
}

/// One drawn, or why its land could not be read (none: its files were let go of first, [`LetGo`]).
struct Made {
    key: String,
    look: Look,
    outcome: Result<Drawn, Option<String>>,
}

struct Drawn {
    image: ColorImage,
    sight: Sight,
    took: Took,
}

/// How long a picture took to draw.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Took {
    /// What it shows was laid on the card first: no measure of the next.
    First,
    Moving(Duration),
    /// The processor drew it, there being no card.
    NoCard,
}

/// What passes between the pages and the worker.
#[derive(Default)]
struct Board {
    wishes: [Option<Wish>; PLACES],
    made: [Option<Made>; PLACES],
    /// The stills to draw, each with the page to draw again once it is there; and those drawn.
    stills: std::collections::VecDeque<(Still, Context)>,
    drawn: Vec<(String, Option<ColorImage>)>,
    rest: bool,
    stop: bool,
    /// Why there will be no more.
    refused: Option<String>,
}

#[derive(Default)]
struct Shared {
    board: Mutex<Board>,
    ready: Condvar,
}

enum Next {
    Draw(usize, Box<Wish>),
    Still(Box<Still>, Context),
    Rest,
    Stop,
}

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for the next thing to do; `holds`: the worker has a device to let go of.
    fn next(&self, holds: bool) -> Next {
        let mut board = self.board();
        loop {
            if board.stop {
                return Next::Stop;
            }
            if std::mem::take(&mut board.rest) {
                board.stills.clear();
                if holds {
                    return Next::Rest;
                }
            }
            if let Some((place, wish)) = board.wishes.iter_mut().enumerate().find_map(|(place, wish)| Some((place, wish.take()?))) {
                return Next::Draw(place, Box::new(wish));
            }
            if let Some((still, ctx)) = board.stills.pop_front() {
                return Next::Still(Box::new(still), ctx);
            }
            if holds {
                let (back, waited) = self.ready.wait_timeout(board, IDLE).unwrap_or_else(PoisonError::into_inner);
                board = back;
                board.rest |= waited.timed_out() && board.wishes.iter().all(Option::is_none);
            } else {
                board = self.ready.wait(board).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
}

/// What draws a table: a graphics card's studio (in tests, a colour).
trait Draws {
    fn draw(&mut self, ground: &Arc<Ground>, sight: &Sight, gathering: &Gathering, size: (u32, u32), time: f32) -> anyhow::Result<TablePicture>;

    /// Whether it has `ground` already, and lays none for its picture.
    fn has(&self, _ground: &Arc<Ground>) -> bool {
        true
    }

    /// Whether it is the processor that draws.
    fn no_card(&self) -> bool {
        false
    }
}

impl Draws for TableStudio {
    fn draw(&mut self, ground: &Arc<Ground>, sight: &Sight, gathering: &Gathering, size: (u32, u32), time: f32) -> anyhow::Result<TablePicture> {
        TableStudio::draw(self, ground, sight, Some(gathering), size, time)
    }

    fn has(&self, ground: &Arc<Ground>) -> bool {
        TableStudio::has(self, ground)
    }

    fn no_card(&self) -> bool {
        TableStudio::no_card(self)
    }
}

type Open = fn() -> anyhow::Result<Box<dyn Draws>>;

fn open_studio() -> anyhow::Result<Box<dyn Draws>> {
    let since = Instant::now();
    let studio = TableStudio::new()?;
    log::info!("maps in relief: the graphics card opened in {:.0?}", since.elapsed());
    Ok(Box::new(studio))
}

/// What the worker holds.
struct Bench {
    open: Open,
    latch: Latch,
    studio: Option<Box<dyn Draws>>,
    /// The lands last shown, by their maps, the last of them at the end.
    lands: Vec<(String, Land)>,
    /// The banner's view of the land it last had, and the shape of its picture.
    low: Option<(String, f32, Low)>,
    store: Store,
}

/// One picture of `land`, on a device of its own that is let go of after it: for a worker that has other
/// things to draw (the mods' faces, `crate::mod_faces`).
pub(crate) fn alone(land: &Land, look: &Look, size: [usize; 2]) -> anyhow::Result<ColorImage> {
    let mut bench = Bench { open: open_studio, latch: Latch::at(None), studio: None, lands: Vec::new(), low: None, store: Store::default() };
    match bench.picture(land, None, look, (size[0] as u32, size[1] as u32)) {
        Ok(drawn) => Ok(drawn.image),
        Err(Failure::Land(why)) => Err(anyhow::anyhow!(why.unwrap_or_default())),
        Err(Failure::Card(why)) => Err(anyhow::anyhow!(why)),
    }
}

/// Why a picture was not made.
enum Failure {
    /// This land: it could not be read; none: its files were let go of first ([`LetGo`]).
    Land(Option<String>),
    /// The card, or its driver: there will be no other picture either.
    Card(String),
}

fn work(shared: &Shared, open: Open, latch: Latch) {
    let mut bench = Bench { open, latch, studio: None, lands: Vec::new(), low: None, store: Store::default() };
    loop {
        let (place, wish) = match shared.next(bench.studio.is_some()) {
            Next::Stop => return,
            Next::Rest => {
                (bench.studio, bench.store) = (None, Store::default());
                bench.lands.clear();
                continue;
            }
            Next::Still(still, ctx) => {
                let (land, look, size) = (&still.land, &still.look, (still.size[0] as u32, still.size[1] as u32));
                let drawn = bench.alive(|bench| bench.picture(land, None, look, size));
                let image = match drawn {
                    Ok(drawn) => {
                        crate::library::write_cached(&still.file, &drawn.image);
                        Some(drawn.image)
                    }
                    Err(Failure::Land(_)) => None,
                    Err(Failure::Card(why)) => {
                        shared.board().refused = Some(why);
                        ctx.request_repaint();
                        return;
                    }
                };
                shared.board().drawn.push((still.of.clone(), image));
                ctx.request_repaint();
                continue;
            }
            Next::Draw(place, wish) => (place, wish),
        };
        let outcome = bench.alive(|bench| bench.draw(&wish));
        let mut board = shared.board();
        let outcome = match outcome {
            Ok(drawn) => match &wish.keep {
                Some(file) => {
                    drop(board);
                    crate::library::write_cached(file, &drawn.image);
                    continue;
                }
                None => Ok(drawn),
            },
            Err(Failure::Land(_)) if wish.keep.is_some() => continue,
            Err(Failure::Land(why)) => Err(why),
            Err(Failure::Card(why)) => {
                board.refused = Some(why);
                drop(board);
                wish.done();
                return;
            }
        };
        board.made[place] = Some(Made { key: wish.source.key.clone(), look: wish.look, outcome });
        drop(board);
        wish.done();
    }
}

impl Bench {
    /// `work`, a driver that fails as it does it (a panic of its own) told as any other failure. However it
    /// ends, nothing has gone down with it: the latch's mark goes.
    fn alive(&mut self, work: impl FnOnce(&mut Bench) -> Result<Drawn, Failure>) -> Result<Drawn, Failure> {
        let first = self.studio.is_none();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(self)))
            .unwrap_or_else(|_| Err(Failure::Card("the graphics driver failed as it drew".into())));
        if first && (self.studio.is_some() || matches!(done, Err(Failure::Card(_)))) {
            self.latch.done();
        }
        done
    }

    fn draw(&mut self, wish: &Wish) -> Result<Drawn, Failure> {
        // (A fault in reading a map is that map's, not the card's.)
        let land = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.land(&wish.source))).unwrap_or_else(|_| Err(anyhow::anyhow!("a fault as it was read")))
            .map_err(|error| Failure::Land((!error.is::<LetGo>()).then(|| format!("{error:#}"))))?;
        self.picture(&land, Some(&wish.source.key), &wish.look, wish.size)
    }

    /// `land` as `look` has it, `size` pixels large; `key`: what it is known by, for one that is drawn over
    /// and over.
    fn picture(&mut self, land: &Land, key: Option<&str>, look: &Look, size: (u32, u32)) -> Result<Drawn, Failure> {
        if self.studio.is_none() {
            self.latch.begin();
            self.studio = Some((self.open)().map_err(|error| Failure::Card(format!("{error:#}")))?);
        }
        let Some(studio) = &mut self.studio else { unreachable!("made above") };
        let shape = (size.0 as f32, size.1 as f32);
        let sight = match look.view {
            View::Low { drift, near, above } => {
                let (aspect, own) = (shape.0 / shape.1, land.starts.first().copied());
                let low = match (&self.low, key) {
                    (Some((known, of, low)), Some(key)) if known == key && *of == aspect => *low,
                    (_, Some(key)) => self.low.insert((key.to_string(), aspect, Low::over(&land.ground, aspect, own))).2,
                    (_, None) => Low::over(&land.ground, aspect, own),
                };
                let shot = low.at(drift, near);
                let shot = if above > 0.0 { shot.toward(overhead(&land.ground, aspect, drift, near), above.min(1.0)) } else { shot };
                Sight::through(&land.ground, shot, look.rise, shape)
            }
            View::Whole { pose, margin } => Sight::of(&land.ground, Pose { rise: look.rise, ..pose }, shape, margin),
        };
        let starts: Vec<Start> = land.starts.iter().enumerate().map(|(k, &at)| Start { at, colour: SIDES[k % 2], bright: 1.0 }).collect();
        let mut gathering = Gathering::new(&land.ground, &starts);
        (gathering.night, gathering.columns, gathering.lit, gathering.wave) = (look.war.night, look.war.columns, look.war.lit, look.war.wave);
        let (had, since) = (studio.has(&land.ground), Instant::now());
        let picture = studio.draw(&land.ground, &sight, &gathering, size, look.time).map_err(|error| Failure::Card(format!("{error:#}")))?;
        let took = match had {
            _ if studio.no_card() => Took::NoCard,
            true => Took::Moving(since.elapsed()),
            false => Took::First,
        };
        Ok(Drawn { image: ColorImage::from_rgba_premultiplied(picture.size, &picture.rgba), sight, took })
    }

    /// `source`'s land, the last of those kept: read, unless it is among them.
    fn land(&mut self, source: &Source) -> anyhow::Result<Land> {
        if let Some(at) = self.lands.iter().position(|(key, _)| *key == source.key) {
            let (key, land) = self.lands.remove(at);
            self.lands.push((key, land.clone()));
            return Ok(land);
        }
        let since = Instant::now();
        let land = (source.read)(&mut self.store)?;
        log::debug!("a map in relief: read in {:.0?}", since.elapsed());
        self.lands.drain(..self.lands.len().saturating_sub(LANDS - 1));
        self.lands.push((source.key.clone(), land.clone()));
        Ok(land)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    /// A device that paints a picture in one colour: how long the look's water has moved for.
    struct Paint;

    impl Draws for Paint {
        fn draw(&mut self, _: &Arc<Ground>, _: &Sight, _: &Gathering, size: (u32, u32), time: f32) -> anyhow::Result<TablePicture> {
            let pixels = (size.0 * size.1) as usize;
            Ok(TablePicture { size: [size.0 as usize, size.1 as usize], rgba: [time as u8, 0, 0, 255].repeat(pixels) })
        }
    }

    fn paint() -> anyhow::Result<Box<dyn Draws>> {
        Ok(Box::new(Paint))
    }

    /// How many pictures [`counting`]'s device has drawn (the stills' test's alone).
    pub(crate) static STILLS_DRAWN: AtomicU32 = AtomicU32::new(0);

    struct Counts;

    impl Draws for Counts {
        fn draw(&mut self, ground: &Arc<Ground>, sight: &Sight, gathering: &Gathering, size: (u32, u32), time: f32) -> anyhow::Result<TablePicture> {
            STILLS_DRAWN.fetch_add(1, Ordering::Relaxed);
            Paint.draw(ground, sight, gathering, size, time)
        }
    }

    /// Reliefs that count what is drawn ([`STILLS_DRAWN`]).
    pub(crate) fn counting() -> Reliefs {
        Reliefs::with(Some(|| Ok(Box::new(Counts))), Latch::at(None))
    }

    fn look(time: f32) -> Look {
        Look { view: View::Low { drift: 0.0, near: 0.0, above: 0.0 }, rise: 1.0, time, war: War::default() }
    }

    /// A small land of grass and a lake, `reads` counting how often it is read.
    fn meadow(key: &str, reads: &Arc<AtomicU32>) -> Source {
        let reads = reads.clone();
        Source { key: key.into(), read: Arc::new(move |_| {
            reads.fetch_add(1, Ordering::Relaxed);
            let map = ta_formats::tnt::TntMap::parse(&crate::maps::tests::terrain())?;
            let ground = Ground::read(&map, &ta_formats::image::Palette::default(), |fluid| fluid, &[]);
            Ok(Land { ground: Arc::new(ground), starts: vec![(8.0, 8.0), (24.0, 24.0)].into(), modded: false })
        }) }
    }

    /// Frames until `done`, or five seconds have gone by.
    pub(crate) fn until(what: &str, mut done: impl FnMut() -> bool) {
        let since = Instant::now();
        while !done() {
            assert!(since.elapsed() < Duration::from_secs(5), "{what}: never");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ta-relief-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// A page has nothing to show until its first picture is there, then the last one made: each asked
    /// for as it wants it by then, and none while nothing about it changes.
    #[test]
    fn a_page_shows_the_last_picture_made() {
        let (ctx, reads) = (Context::default(), Arc::default());
        let mut reliefs = Reliefs::with(Some(paint), Latch::at(None));
        let source = meadow("meadow", &reads);
        assert!(reliefs.show(&ctx, Place::Banner, &source, look(1.0), [64, 32], false).is_none() && !reliefs.idle());
        until("the first picture", || reliefs.show(&ctx, Place::Banner, &source, look(1.0), [64, 32], false).is_some());
        let shown = reliefs.show(&ctx, Place::Banner, &source, look(1.0), [64, 32], false).unwrap();
        assert_eq!((shown.size, shown.look.time), ([64, 32], 1.0));
        assert!(reliefs.idle(), "nothing more is asked for while nothing changes");
        until("the next picture", || reliefs.show(&ctx, Place::Banner, &source, look(7.0), [64, 32], false).is_some_and(|shown| shown.look.time == 7.0));
        // (Another place's, of another map, beside it; back to the first, whose land is still there.)
        let other = meadow("other", &reads);
        until("the other place's", || reliefs.show(&ctx, Place::Details, &other, look(2.0), [16, 16], false).is_some());
        assert!(reliefs.show(&ctx, Place::Banner, &source, look(7.0), [64, 32], false).is_some());
        assert_eq!(reads.load(Ordering::Relaxed), 2, "each land is read once");
        // Another map at the first place: its own picture or none, never the last map's.
        assert!(reliefs.show(&ctx, Place::Banner, &other, look(7.0), [64, 32], false).is_none());
        until("the new map's", || reliefs.show(&ctx, Place::Banner, &other, look(7.0), [64, 32], false).is_some());
        assert_eq!(reads.load(Ordering::Relaxed), 2);
    }

    /// Resting lets go of the device and the lands: what shows stays, and what is wanted next opens
    /// them again.
    #[test]
    fn a_rest_lets_the_device_go() {
        static OPENED: AtomicU32 = AtomicU32::new(0);
        fn counted() -> anyhow::Result<Box<dyn Draws>> {
            OPENED.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(Paint))
        }
        let (ctx, reads) = (Context::default(), Arc::default());
        let mut reliefs = Reliefs::with(Some(counted), Latch::at(None));
        let source = meadow("meadow", &reads);
        until("a picture", || reliefs.show(&ctx, Place::Banner, &source, look(1.0), [8, 8], false).is_some());
        reliefs.rest();
        assert!(reliefs.show(&ctx, Place::Banner, &source, look(1.0), [8, 8], false).is_some(), "what shows stays");
        until("the rest", || !reliefs.worker.as_ref().unwrap().0.board().rest);
        until("the next", || reliefs.show(&ctx, Place::Banner, &source, look(2.0), [8, 8], false).is_some_and(|shown| shown.look.time == 2.0));
        assert_eq!((OPENED.load(Ordering::Relaxed), reads.load(Ordering::Relaxed)), (2, 2));
    }

    /// A map that cannot be read has no relief, and the others have theirs; a card that will not have
    /// it, or a driver failing as it draws, ends them all, and the pages are told.
    #[test]
    fn what_fails_leaves_the_flat_picture() {
        let (ctx, reads) = (Context::default(), Arc::default());
        let mut reliefs = Reliefs::with(Some(paint), Latch::at(None));
        let broken = Source { key: "broken".into(), read: Arc::new(|_| anyhow::bail!("it is empty")) };
        until("the failure", || { assert!(reliefs.show(&ctx, Place::Details, &broken, look(1.0), [8, 8], false).is_none()); reliefs.failed(Place::Details) });
        assert!(!reliefs.refused() && reliefs.idle());
        let source = meadow("meadow", &reads);
        until("another map's", || reliefs.show(&ctx, Place::Details, &source, look(1.0), [8, 8], false).is_some());
        assert!(!reliefs.failed(Place::Details));

        fn none() -> anyhow::Result<Box<dyn Draws>> {
            anyhow::bail!("no graphics card")
        }
        fn failing() -> anyhow::Result<Box<dyn Draws>> {
            panic!("inside the driver")
        }
        for open in [none as Open, failing as Open] {
            let mut reliefs = Reliefs::with(Some(open), Latch::at(None));
            until("the refusal", || { assert!(reliefs.show(&ctx, Place::Banner, &source, look(1.0), [8, 8], false).is_none()); reliefs.refused() });
            assert!(reliefs.idle() && reliefs.failed(Place::Banner));
        }
    }

    /// How a relief of `wanted` million pixels goes for so many `seconds` on a card that takes `fixed` seconds a
    /// picture and `each` more for a million pixels of it, by a clock of the test's own: its step after each.
    fn paced(pace: &mut Pace, wanted: f32, (fixed, each): (f64, f64), seconds: f64) -> Vec<(f64, usize)> {
        let (mut now, mut k, mut steps) = (0.0, 0u32, Vec::new());
        while now < seconds {
            if pace.stands() {
                now += 0.05;
                pace.try_again(now);
            } else {
                let [w, h] = pace.pixels(vec2(1000.0 * wanted, 1000.0), 1.0);
                // (Never twice the same: a third more or less, and a hiccup now and then.)
                k = k.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let uneven = 0.67 + 0.66 * f64::from(k >> 16 & 0x7fff) / f64::from(0x7fff);
                let took = if k >> 8 & 0xff == 0 { 0.3 } else { (fixed + each * (w * h) as f64 / 1e6) * uneven };
                now += took.max(1.0 / pace.rate());
                pace.saw(now, Duration::from_secs_f64(took));
            }
            steps.push((now, pace.step));
        }
        steps
    }

    /// A card that keeps up shows it as it is meant to be, whatever hiccups there are. A slower one has fewer
    /// pictures of it, then smaller ones, or it stands still; it comes to that within a few seconds and stays
    /// there, and none has more than its share of the card, or not for long.
    #[test]
    fn a_slow_card_has_less_to_draw_and_is_left_alone() {
        for card in [(0.0004, 0.0027), (0.001, 0.004)] {
            let mut pace = Pace::default();
            assert!(paced(&mut pace, 1.0, card, 120.0).iter().all(|&(_, step)| step == 0), "{card:?}");
        }
        let (mut moving, mut standing) = (0, 0);
        for fixed in [0.0005, 0.002, 0.006, 0.02, 0.06, 0.5] {
            for each in [0.004, 0.012, 0.02, 0.035, 0.08, 0.3] {
                let mut pace = Pace::default();
                let steps = paced(&mut pace, 1.4, (fixed, each), 200.0);
                let after = |from: f64| steps.iter().filter(move |(now, _)| *now >= from).map(|&(_, step)| step);
                let changes = steps.windows(2).filter(|pair| pair[1].0 > 6.0 && pair[0].1 != pair[1].1).count();
                if after(6.0).all(|step| step < STEPS.len()) {
                    moving += 1;
                    let [w, h] = pace.pixels(vec2(1400.0, 1000.0), 1.0);
                    let took = fixed + each * (w * h) as f64 / 1e6;
                    assert!(took * pace.rate() < CARDS_SHARE * 1.35, "{fixed} and {each}: {pace:?} takes {took}");
                    // (On the edge between two steps the odd one is the other.)
                    assert!(changes <= 4, "{fixed} and {each}: to and fro {changes} times");
                } else {
                    standing += 1;
                    let times = steps.windows(2).filter(|pair| pair[0].1 == STEPS.len() && pair[1].1 < STEPS.len()).count();
                    assert!(times <= 3, "{fixed} and {each}: tried again {times} times in 200 seconds");
                    let tried = after(6.0).filter(|&step| step < STEPS.len()).count() as f64 / after(6.0).count() as f64;
                    // (A card that all but keeps up with the last step may be on it for longer.)
                    let (least, pixels) = STEPS[STEPS.len() - 1];
                    let edge = (fixed + each * f64::from(pixels) / 1e6) * least <= CARDS_SHARE * 1.35;
                    assert!(tried < 0.05 || edge, "{fixed} and {each}: {tried} of the time");
                }
            }
        }
        assert!(moving >= 8 && standing >= 20, "{moving} moved, {standing} stood");
    }

    /// What stands still is moved by the player alone; it moves by itself again once pictures of that come quickly
    /// enough. Where there is no card it never does. A picture under way as another program has the card for a
    /// moment changes nothing.
    #[test]
    fn what_stands_still_moves_again_once_the_card_is_free() {
        let quick = |pace: &mut Pace, from: f64, times: u32, took: u64| for k in 0..times { pace.saw(from + f64::from(k) * 0.1, Duration::from_millis(took)) };
        let mut pace = Pace::default();
        let full = pace.pixels(vec2(1600.0, 900.0), 1.0);
        quick(&mut pace, 0.0, 1, 400);
        quick(&mut pace, 0.5, 3, 5);
        quick(&mut pace, 1.0, 1, 400);
        assert_eq!(pace.step, 0, "a hiccup");
        quick(&mut pace, 2.0, 2, 400);
        assert!(pace.stands() && pace.pixels(vec2(1600.0, 900.0), 1.0) == full, "as sharp as it can be, once it stands");
        quick(&mut pace, 3.0, 20, 60);
        assert!(pace.stands());
        quick(&mut pace, 9.0, 6, 8);
        assert_eq!(pace.step, STEPS.len() - 1);
        assert!(pace.pixels(vec2(1600.0, 900.0), 1.0)[0] < full[0] && pace.coarse());
        quick(&mut pace, 10.0, 200, 2);
        assert_eq!((pace.step, pace.rate()), (0, STEPS[0].0), "and all of it, after a while");
        pace.no_card();
        quick(&mut pace, 40.0, 100, 1);
        pace.try_again(1e6);
        assert!(pace.stands(), "the processor has other things to do");
        // (Of a picture that comes in two kinds the coarser one, on the way down.)
        let mut pace = Pace::default();
        for k in 0..12 { pace.saw_one_of_two(f64::from(k) * 0.2, Duration::from_millis(if pace.coarse() { 10 } else { 40 }), 4.0); }
        assert!(pace.coarse() && !pace.stands(), "{pace:?}");
    }

    /// A card that takes a quarter of a second and more for each picture has none that move, and one that is none
    /// at all never has: the picture there is stays, as large as it can be.
    #[test]
    fn a_relief_far_too_slow_comes_to_stand() {
        struct Slow(bool);
        impl Draws for Slow {
            fn draw(&mut self, ground: &Arc<Ground>, sight: &Sight, gathering: &Gathering, size: (u32, u32), time: f32) -> anyhow::Result<TablePicture> {
                if !self.0 { std::thread::sleep(Duration::from_millis(260)); }
                Paint.draw(ground, sight, gathering, size, time)
            }

            fn no_card(&self) -> bool {
                self.0
            }
        }
        let (ctx, reads) = (Context::default(), Arc::default());
        for (open, pictures) in [((|| Ok(Box::new(Slow(false)) as Box<dyn Draws>)) as Open, 2), ((|| Ok(Box::new(Slow(true)) as Box<dyn Draws>)) as Open, 1)] {
            let mut reliefs = Reliefs::with(Some(open), Latch::at(None));
            let source = meadow("meadow", &reads);
            let mut drawn = Vec::new();
            until("it stands", || {
                if let Some(shown) = reliefs.show(&ctx, Place::Banner, &source, look(drawn.len() as f32), [8, 8], false) && drawn.last() != Some(&shown.look.time) {
                    drawn.push(shown.look.time);
                }
                reliefs.pace(Place::Banner).stands()
            });
            assert!(drawn.len() <= pictures + 1, "{drawn:?}");
            assert!(!reliefs.refused() && !reliefs.pace(Place::Details).stands() && reliefs.last(Place::Banner).is_some());
        }
    }

    /// A fault in reading a map is that map's: the card is not taken for broken by it, nor the driver for one that
    /// takes the launcher down.
    #[test]
    fn a_fault_in_reading_a_map_is_that_maps_alone() {
        let folder = folder("fault");
        let latch = || Latch::at(Some(folder.join("relief.opening")));
        let (ctx, reads) = (Context::default(), Arc::default());
        let mut reliefs = Reliefs::with(Some(paint), latch());
        let broken = Source { key: "broken".into(), read: Arc::new(|_| panic!("a table past its end (a test's)")) };
        until("the failure", || { assert!(reliefs.show(&ctx, Place::Details, &broken, look(1.0), [8, 8], false).is_none()); reliefs.failed(Place::Details) });
        assert!(!reliefs.refused());
        let source = meadow("meadow", &reads);
        until("another map's", || reliefs.show(&ctx, Place::Details, &source, look(1.0), [8, 8], false).is_some());
        assert_eq!(latch().ended(), 0);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A map whose files were let go of before its land was read, a mod being replaced, is no map that
    /// cannot be shown: it is asked for again, and is there once they are back.
    #[test]
    fn a_map_whose_files_were_let_go_of_comes_back() {
        let (ctx, reads, asked) = (Context::default(), Arc::default(), Arc::new(AtomicU32::new(0)));
        let mut reliefs = Reliefs::with(Some(paint), Latch::at(None));
        let files = Arc::new(Mutex::new(None::<Arc<()>>));
        let read = {
            let (read, files, asked) = (meadow("meadow", &reads).read, files.clone(), asked.clone());
            Arc::new(move |store: &mut Store| {
                asked.fetch_add(1, Ordering::Relaxed);
                let _open = files.lock().unwrap().clone().ok_or(LetGo)?;
                read(store)
            })
        };
        let source = Source { key: "meadow".into(), read };
        until("asked for once more", || {
            assert!(reliefs.show(&ctx, Place::Details, &source, look(1.0), [8, 8], false).is_none() && !reliefs.failed(Place::Details));
            asked.load(Ordering::Relaxed) >= 2
        });
        *files.lock().unwrap() = Some(Arc::new(()));
        until("the map", || reliefs.show(&ctx, Place::Details, &source, look(1.0), [8, 8], false).is_some());
        assert!(!reliefs.failed(Place::Details));
    }

    /// The launcher ending as the device opens is found out at the next start: tried once more, then
    /// left alone, until another version. A first picture made, or a card that says no, leaves no mark.
    #[test]
    fn a_driver_that_takes_the_launcher_down_is_not_tried_for_ever() {
        let folder = folder("latch");
        let latch = || Latch::at(Some(folder.join("cache").join("relief.opening")));
        let (ctx, reads) = (Context::default(), Arc::default());
        let source = meadow("meadow", &reads);
        latch().begin();
        assert_eq!(latch().ended(), 1);
        let mut reliefs = Reliefs::with(Some(paint), latch());
        until("tried again", || reliefs.show(&ctx, Place::Banner, &source, look(1.0), [8, 8], false).is_some());
        assert_eq!(latch().ended(), 0, "it went well: forgotten");
        let this = latch();
        this.begin();
        this.begin();
        assert_eq!(latch().ended(), 1, "a run counts once, however often it opens the device");
        // Closed by its player as it opens: not a fault of the driver's, and those before it still count.
        let closed = latch();
        closed.begin();
        assert_eq!(latch().ended(), 2);
        closed.over();
        assert_eq!(latch().ended(), 1);
        closed.begin();
        assert_eq!(latch().ended(), 1, "nor what its worker still comes to");
        latch().begin();
        let mut reliefs = Reliefs::with(Some(paint), latch());
        assert!(reliefs.show(&ctx, Place::Banner, &source, look(1.0), [8, 8], false).is_none() && reliefs.refused(), "not a third time");
        std::fs::write(folder.join("cache").join("relief.opening"), "0.9.9 2").unwrap();
        assert_eq!(latch().ended(), 0, "another version's");
        fn none() -> anyhow::Result<Box<dyn Draws>> {
            anyhow::bail!("no graphics card")
        }
        fn fails() -> anyhow::Result<Box<dyn Draws>> {
            struct Fails(bool);
            impl Draws for Fails {
                fn draw(&mut self, _: &Arc<Ground>, _: &Sight, _: &Gathering, _: (u32, u32), _: f32) -> anyhow::Result<TablePicture> {
                    assert!(!self.0, "the driver's own fault (a test's)");
                    anyhow::bail!("the card was lost")
                }
            }
            static TIMES: AtomicU32 = AtomicU32::new(0);
            Ok(Box::new(Fails(TIMES.fetch_add(1, Ordering::Relaxed) == 0)))
        }
        // (Refused as it is opened, or failing at the first picture, in its own way or in ours.)
        for open in [none as Open, fails, fails] {
            let mut reliefs = Reliefs::with(Some(open), latch());
            until("the refusal", || { reliefs.show(&ctx, Place::Banner, &source, look(1.0), [8, 8], false); reliefs.refused() });
            assert_eq!(latch().ended(), 0);
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A picture is drawn a pixel for a pixel, up to what a card and the way back from it do easily.
    #[test]
    fn a_dense_screens_relief_is_drawn_within_bounds() {
        assert_eq!(pixels(vec2(880.0, 300.0), 1.0), [880, 300]);
        assert_eq!(pixels(vec2(880.0, 300.0), 1.5), [1320, 450]);
        let [w, h] = pixels(vec2(1900.0, 620.0), 2.0);
        assert!((w * h) as f32 <= MOST * 1.01 && ((w as f32 / h as f32) - 1900.0 / 620.0).abs() < 0.01, "{w} × {h}");
        assert_eq!(pixels(vec2(0.0, -3.0), 1.0), [1, 1]);
    }

    /// Low over any land, wide or long, the whole of it is in the picture's width, and it swings a few
    /// degrees, coming round to where it began.
    #[test]
    fn a_banner_looks_low_over_the_whole_land() {
        // Whatever the shapes of the map and of the banner, all through its swing: some of the dark over
        // the far side, and land at the foot of the picture from side to side; of a strip (the last three)
        // some of the dark there too.
        for (cells, aspect) in [((64, 64), 3.0), ((192, 64), 3.0), ((64, 256), 3.4), ((96, 80), 1.6), ((160, 48), 4.2), ((480, 64), 3.4), ((64, 480), 3.4), ((480, 64), 1.9)] {
            let map = ta_formats::tnt::TntMap { width: cells.0, height: cells.1, tile_map: vec![0; (cells.0 * cells.1 / 4) as usize], heights: vec![0; (cells.0 * cells.1) as usize],
                features: vec![ta_formats::tnt::FEATURE_NONE; (cells.0 * cells.1) as usize], ..ta_formats::tnt::TntMap::parse(&crate::maps::tests::terrain()).unwrap() };
            let ground = Arc::new(Ground::read(&map, &ta_formats::image::Palette::default(), |fluid| fluid, &[]));
            // (Its own start near one end: a strip is looked at toward it, with it in the picture.)
            let own = (ground.shape.area.0 * 0.06, ground.shape.area.1 * 0.94);
            let low = Low::over(&ground, aspect, Some(own));
            let strip = cells.0.max(cells.1) > cells.0.min(cells.1) * 4;
            assert_eq!(low.at != Vec2::ZERO, strip, "{cells:?} at {aspect}: {low:?}");
            if strip {
                let (x, y) = Sight::through(&ground, low.at(0.0, 0.0), 1.0, (aspect * 100.0, 100.0)).ahead(own.0, own.1, 0.0).expect("before the eye");
                println!("{cells:?} at {aspect}: its start at {x}, {y}");
                assert!((0.0..aspect * 100.0).contains(&x) && y < 100.0, "{cells:?} at {aspect}: its start at {x}, {y}");
            }
            let at = |drift: f32| low.at(drift, 0.0);
            assert!((at(96.0).turn - at(0.0).turn).abs() < 1e-3 && (at(96.0).tip - at(0.0).tip).abs() < 1e-3, "round again");
            assert!(at(12.0).turn != at(0.0).turn);
            assert!(low.at(0.0, 1.0).tall < at(0.0).tall * 0.8, "nearer on the way in");
            for step in 0..12 {
                let sight = Sight::through(&ground, at(step as f32 * 8.0), 1.0, (aspect * 100.0, 100.0));
                const FINE: usize = 240;
                let (mut top, mut foot, mut seen) = (f32::MAX, [f32::NAN; 16], 0);
                for k in 0..FINE * FINE {
                    let share = |k: usize| k as f32 / (FINE - 1) as f32;
                    let Some((x, y)) = sight.ahead(share(k % FINE) * ground.shape.area.0, share(k / FINE) * ground.shape.area.1, 0.0) else { continue };
                    if (0.0..aspect * 100.0).contains(&x) { top = top.min(y); }
                    seen += usize::from((0.0..aspect * 100.0).contains(&x) && y < 100.0);
                    if let Some(foot) = foot.get_mut((x / (aspect * 100.0) * 16.0).floor() as usize).filter(|_| x >= 0.0) {
                        *foot = foot.max(y);
                    }
                }
                assert!((4.0..if strip { 45.0 } else { 30.0 }).contains(&top), "{cells:?} at {aspect}, {step}: the far side {top} down");
                println!("{cells:?} at {aspect}, {step}: {:.2} of it, {low:?}", seen as f32 / (FINE * FINE) as f32);
                if strip {
                    // (Its end may be in the picture at one side: an eighth of it at most.)
                    let there: Vec<f32> = foot.iter().copied().filter(|y| y.is_finite()).collect();
                    assert!(there.len() >= 14 && there.iter().all(|&y| (50.0..100.0).contains(&y)), "{cells:?} at {aspect}, {step}: {foot:?}");
                } else {
                    assert!(foot.iter().all(|&y| y >= 100.0), "{cells:?} at {aspect}, {step}: {foot:?}");
                }
            }
        }
    }

    /// From straight above, as TA had it, the land fills the picture whatever the shape of either, north up, and goes on
    /// filling it as the view goes over it; it comes round to where it began.
    #[test]
    fn from_above_the_land_fills_the_picture() {
        for (cells, aspect) in [((64, 64), 2.0), ((192, 64), 1.4), ((64, 256), 3.4), ((96, 80), 0.7), ((480, 64), 1.9), ((64, 480), 2.4)] {
            let map = ta_formats::tnt::TntMap { width: cells.0, height: cells.1, tile_map: vec![0; (cells.0 * cells.1 / 4) as usize], heights: vec![0; (cells.0 * cells.1) as usize],
                features: vec![ta_formats::tnt::FEATURE_NONE; (cells.0 * cells.1) as usize], ..ta_formats::tnt::TntMap::parse(&crate::maps::tests::terrain()).unwrap() };
            let ground = Arc::new(Ground::read(&map, &ta_formats::image::Palette::default(), |fluid| fluid, &[]));
            let (across, down) = ground.shape.area;
            let mut seen = Vec::new();
            for step in 0..=15 {
                let shot = overhead(&ground, aspect, step as f32 * 10.0, 0.0);
                let sight = Sight::through(&ground, shot, 0.0, (aspect * 100.0, 100.0));
                let corner = |x: f32, z: f32| sight.ahead(x, z, 0.0).expect("before the eye");
                let ((left, top), (right, foot)) = (corner(0.0, 0.0), corner(across, down));
                assert!(left <= 0.0 && top <= 0.0 && right >= aspect * 100.0 && foot >= 100.0, "{cells:?} at {aspect}, {step}: {left},{top} to {right},{foot}");
                let ((east, level), (west, same)) = (corner(across, down / 2.0), corner(0.0, down / 2.0));
                assert!(east > west && (level - same).abs() < 0.01, "north up: {cells:?} at {aspect}");
                seen.push(shot.at);
            }
            assert!((seen[0] - seen[15]).length() < 1e-3, "round again");
            assert!(seen.iter().any(|at| (*at - seen[0]).length() > 0.02), "{cells:?} at {aspect}: it goes over the land");
        }
    }

    /// Reliefs of `TA_RELIEF_MAPS=a,b` as the banner has them, into `TA_RELIEF_OUT` (`TA_RELIEF_SIZE`,
    /// `TA_RELIEF_LOOKS="drift,night,columns,lit[,wave,near,above,rise];..."`), and how long each takes.
    #[test]
    #[ignore = "requires a GPU and the locally installed original game"]
    fn installed_reliefs() {
        let var = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.into());
        let root = PathBuf::from(var("TA_REBORN_GAME_DIR", "C:/GOG Games/Total Annihilation"));
        let size = var("TA_RELIEF_SIZE", "1400x400").split_once('x').map(|(w, h)| (w.parse::<u32>().unwrap(), h.parse::<u32>().unwrap())).unwrap();
        let mut bench = Bench { open: open_studio, latch: Latch::at(None), studio: None, lands: Vec::new(), low: None, store: Store::default() };
        for map in var("TA_RELIEF_MAPS", "Sapphire Reach").split(',') {
            let source = Source::installed(&root, ta_vfs::builtin_dir(), map.trim(), Vec::new());
            for (k, look) in var("TA_RELIEF_LOOKS", "0,0.45,1,0").split(';').enumerate() {
                let v: Vec<f32> = look.split(',').map(|v| v.trim().parse().unwrap()).collect();
                let or = |k: usize| v.get(k).copied().unwrap_or(0.0);
                let look = Look { view: View::Low { drift: v[0], near: or(5), above: or(6) }, rise: v.get(7).copied().unwrap_or(1.0), time: 3.0 + v[0], war: War { night: v[1], columns: v[2], lit: v[3], wave: or(4) } };
                let since = Instant::now();
                let drawn = match bench.draw(&Wish { source: source.clone(), look, size, keep: None, wake: None }) {
                    Ok(drawn) => drawn,
                    Err(Failure::Land(why)) => panic!("{map}: {}", why.as_deref().unwrap_or("its files were let go of")),
                    Err(Failure::Card(why)) => panic!("{map}: {why}"),
                };
                println!("{map} {k}: {:.1?}", since.elapsed());
                if let Some(out) = std::env::var_os("TA_RELIEF_OUT").map(PathBuf::from) {
                    std::fs::create_dir_all(&out).unwrap();
                    let bytes: Vec<u8> = drawn.image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    image::save_buffer(out.join(format!("{}_{k}.png", map.trim().replace(' ', "_"))), &bytes, size.0, size.1, image::ExtendedColorType::Rgba8).unwrap();
                }
            }
        }
    }
}
