//! The battle's next tick, stepped ahead of its time while the frame before it draws.
//!
//! A tick needs nothing of the frame but the players' orders, and on most ticks they give none. So
//! once a frame's ticks are done, the next one is stepped on threads of its own, on a copy of the
//! battle, with the orders known by then ([`NextTick::look_ahead`]): a replay's, a multiplayer
//! bundle's, those given so far, and the computer players' as they think them ahead (`ahead.rs`).
//! When its time comes and its orders are just those, the copy takes the battle's place
//! ([`NextTick::step`]); when they are not, the copy is let go and the battle is stepped then and
//! there. What a battle does is the same either way: as it is played, in its replay, in a saved game
//! played again from its start and on every computer of a multiplayer battle, whether its frames
//! came early or late. A frame of a battle of thousands of units used to wait for the whole tick;
//! now it draws beside it.
//!
//! The battle left behind by a tick is the memory the next copy is made in, so that a copy costs
//! little (`ta_sim`'s `copied.rs`). It is shared as an `Arc` only while it is copied: whatever
//! changes the battle between its ticks (a demo, a staged scene's events, the tutorial) waits for
//! that and makes the step under way unwanted ([`NextTick::unwanted`]; `Game::sim_mut`). A player's
//! order given once the step has begun does too, and it is begun again with it, if there is time.
//!
//! The step shares its work among threads kept for it ([`pool`]), not among those the frame shares its
//! own with: there each part of the frame's waited in line behind the step's, a third of the time a
//! frame of a great battle took.
//!
//! A computer of two processors steps its battles when their ticks come: there the frame and a step
//! beside it only slow each other down ([`pays_on`]).
//!
//! `TA_STEP_AHEAD=0` steps every tick when it comes, to compare, `=1` ahead whatever the computer;
//! `=check` steps each ahead and again when it comes, and stops the game if the two differ.
//! `TA_STEP_THREADS=<n>` steps on that many threads.

use std::panic::AssertUnwindSafe;
use std::sync::{Arc, OnceLock, mpsc};
use std::time::Instant;

use ta_sim::{Command, Sim};

/// The computer players' orders for the tick to come.
pub(crate) enum Orders {
    /// None whose turn it is, or thought already.
    Known(Vec<Command>),
    /// Being thought ahead: they come here.
    Coming(mpsc::Receiver<Vec<Command>>),
}

/// The next tick of a battle, under way or waiting for its time.
#[derive(Default)]
pub(crate) struct NextTick {
    /// The battle some ticks ago, whose memory the next copy takes.
    spare: Option<Arc<Sim>>,
    ahead: Option<Ahead>,
    worth: Worth,
    /// The speed the battle was played at as that was found.
    speed: Option<f32>,
}

/// Whether stepping ahead pays here, by what it has come to. Where the frames wait for the steps
/// about as long as a tick takes, it does not: the computer has nothing to spare for them (four
/// processors and a battle of twenty thousand units), and frame and step only hold each other up. The
/// ticks are then stepped in their frames for a while, after which it is tried again.
///
/// One step that comes late says nothing: a battle's first frames, an order given to thousands. It makes
/// those after it late as well, a dozen of them where a step takes most of the time from one tick to the
/// next, until they have caught up; so ticks are looked at for longer than that.
#[derive(Default)]
struct Worth {
    /// Milliseconds of a tick's work, and those the frame waited for it, on average of the last ones
    /// stepped ahead, `seen` of them.
    took: f32,
    waited: f32,
    seen: u32,
    /// Ticks still to be stepped in their frames.
    left: u32,
    /// How many times in a row they told against it.
    against: u32,
}

impl Worth {
    /// So many ticks tell, two seconds of battle.
    const TELL: u32 = 60;
    /// So many are stepped in their frames once they told against it, and twice as many each time they
    /// do so again, up to eight times as many (40 seconds): the trials cost a slow computer little.
    const WHILE: u32 = 150;
    const DOUBLED: u32 = 3;

    /// A tick stepped ahead came to this.
    fn found(&mut self, took: Took) {
        self.seen += 1;
        let new = 1.0 / self.seen.min(Self::TELL) as f32;
        self.took += (took.own - self.took) * new;
        self.waited += (took.frame - self.waited) * new;
        if self.seen < Self::TELL {
            return;
        }
        if self.took >= SOON && self.waited > 0.7 * self.took {
            *self = Worth { left: Self::WHILE << self.against.min(Self::DOUBLED), against: self.against + 1, ..Default::default() };
        } else {
            self.against = 0;
        }
    }
}

/// A step under way, or done and waiting for its tick.
struct Ahead {
    /// The tick of the battle it was made from.
    read: u64,
    /// The players' orders it was given (the computer players' come after them).
    given: Vec<Command>,
    /// The battle has been changed since, or its tick has come with other orders: only its memory
    /// is of use.
    unwanted: bool,
    /// Said once the copy is made, and the battle the game's alone again.
    copied: mpsc::Receiver<()>,
    back: mpsc::Receiver<std::thread::Result<Stepped>>,
}

struct Work {
    battle: Arc<Sim>,
    spare: Option<Arc<Sim>>,
    given: Vec<Command>,
    computers: Orders,
    copied: mpsc::SyncSender<()>,
    back: mpsc::SyncSender<std::thread::Result<Stepped>>,
}

struct Stepped {
    battle: Arc<Sim>,
    /// Every order it was stepped with; none where the computer players' never came (they failed as
    /// they thought: the game hears of it as it takes them back).
    orders: Option<Vec<Command>>,
    ms: f32,
}

/// What a tick took: milliseconds of its own work, and those the frame spent on it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Took {
    pub(crate) own: f32,
    pub(crate) frame: f32,
}

/// The stack of a thread that steps: as the computer players' (`ahead.rs`), twice the main thread's.
const STACK: usize = 32 << 20;

/// How many threads a battle is stepped ahead on: `TA_STEP_THREADS`, else what a computer that runs
/// `at_once` threads gives it ([`share`]).
fn threads() -> usize {
    let asked = std::env::var("TA_STEP_THREADS").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|&n| n > 0);
    asked.unwrap_or_else(|| share(at_once()))
}

/// How many threads this computer runs at once.
fn at_once() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Three quarters of the threads a computer runs at once, two at least and no more than sixteen. (A
/// battle growing to twenty thousand units played on 32, 8 and 4 of them: with half of eight the steps
/// came late, and past sixteen they came no sooner.)
fn share(at_once: usize) -> usize {
    (at_once - at_once / 4).clamp(2, 16)
}

/// Whether stepping ahead pays at all on a computer that runs `at_once` threads. (Battles of five and ten
/// thousand units played on two, three and four processors, those of one core and those of as many cores.
/// With two they ran slower for it, by a fifth at ten thousand units; with three they ran faster by a
/// third, their slowest frames by half.)
fn pays_on(at_once: usize) -> bool {
    at_once > 2
}

/// The threads the steps ahead run on, theirs alone (none when the system gives none: every tick is
/// stepped when it comes).
fn pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let built = rayon::ThreadPoolBuilder::new().num_threads(threads()).stack_size(STACK).thread_name(|_| "next tick".into()).build();
        built.map_err(|e| log::warn!("no threads to step the battle ahead on ({e}): every tick is stepped when it comes")).ok()
    })
    .as_ref()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Then,
    Ahead,
    Both,
}

fn way() -> Way {
    static WAY: OnceLock<Way> = OnceLock::new();
    *WAY.get_or_init(|| match std::env::var("TA_STEP_AHEAD").as_deref().map(str::trim) {
        Ok("0") => Way::Then,
        Ok("1") => Way::Ahead,
        Ok("check") => Way::Both,
        // (The tests step ahead on any computer.)
        _ if cfg!(test) || pays_on(at_once()) => Way::Ahead,
        _ => Way::Then,
    })
}

/// How many ticks a battle may lag behind its clock by before a frame steps one itself.
const LAG: f32 = 2.0;
/// A tick of fewer milliseconds than these is soon stepped in the frame that owes it.
const SOON: f32 = 3.0;

/// Whether another of the `due` ticks a frame owes, one having been taken, is left to the next frame,
/// where ticks are stepped ahead: that finds it done, where this one would have to step it itself.
///
/// A frame steps one ahead, not two: once a long frame owed two ticks the second made the next as
/// long, and so it went on, a battle of twenty thousand units at two ticks a frame where the computer
/// had time for a frame a tick. So another waits where a tick is dear (`tick`, its milliseconds), where
/// a frame a tick would keep up (`rest`, what a frame takes beside its ticks, is less than the time
/// from one to the next, `between`), and where the battle is not far behind.
fn may_wait(due: f32, rest: f32, tick: f32, between: f32) -> bool {
    due < 1.0 + LAG && tick >= SOON && rest < between
}

fn ms(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000.0
}

impl Work {
    /// The copy made, the battle let go of, and the copy stepped.
    fn done(self) {
        let Work { battle, spare, given, computers, copied, back } = self;
        let stepped = std::panic::catch_unwind(AssertUnwindSafe(move || {
            let over = spare.and_then(|mut spare| {
                Arc::get_mut(&mut spare)?.clone_from(&battle);
                Some(spare)
            });
            let mut copy = over.unwrap_or_else(|| Arc::new(Sim::clone(&battle)));
            drop(battle);
            let _ = copied.send(());
            let theirs = match computers {
                Orders::Known(orders) => Some(orders),
                Orders::Coming(orders) => orders.recv().ok(),
            };
            let orders = theirs.map(|theirs| [given, theirs].concat());
            let start = Instant::now();
            if let Some(orders) = &orders {
                Arc::make_mut(&mut copy).step(orders);
            }
            Stepped { battle: copy, orders, ms: ms(start) }
        }));
        let _ = back.send(stepped);
    }
}

impl NextTick {
    /// The battle goes at this speed. At another than before, whether stepping ahead pays is found out
    /// anew: at three times the speed a great battle's frames wait for every step, at TA's own for few.
    pub(crate) fn at_speed(&mut self, speed: f32) {
        if self.speed.replace(speed) != Some(speed) {
            self.worth = Worth::default();
        }
    }

    /// Whether ticks are stepped ahead now: as a rule, where it pays.
    pub(crate) fn pays(&self) -> bool {
        way() != Way::Then && self.worth.left == 0
    }

    /// Whether another of the `due` ticks a frame owes is left to the next one ([`may_wait`]).
    pub(crate) fn leaves(&self, due: f32, rest: f32, tick: f32, between: f32) -> bool {
        self.pays() && may_wait(due, rest, tick, between)
    }

    /// Whether the tick after `battle` is under way, or waits for its time, with these orders of the
    /// players'.
    pub(crate) fn is_ahead(&self, battle: &Sim, given: &[Command]) -> bool {
        self.ahead.as_ref().is_some_and(|a| !a.unwanted && a.read == battle.tick && a.given == given)
    }

    /// Begins the tick after `battle` on the threads that step, with the players' orders `given` and the
    /// computer players'. Not while a step that is no longer wanted still runs: a later frame begins it.
    pub(crate) fn look_ahead(&mut self, battle: &Arc<Sim>, given: Vec<Command>, computers: Orders) {
        if !self.is_free() {
            return;
        }
        let Some(pool) = pool() else { return };
        let (copied, was_copied) = mpsc::sync_channel(1);
        let (back, comes_back) = mpsc::sync_channel(1);
        self.ahead = Some(Ahead { read: battle.tick, given: given.clone(), unwanted: false, copied: was_copied, back: comes_back });
        let work = Work { battle: Arc::clone(battle), spare: self.spare.take(), given, computers, copied, back };
        pool.spawn(move || work.done());
    }

    /// Whether a step can begin: none under way, or one that is over and was not wanted (or not with
    /// the orders there are now), whose memory is taken back for the next.
    pub(crate) fn is_free(&mut self) -> bool {
        let Some(ahead) = &self.ahead else { return true };
        match ahead.back.try_recv() {
            Ok(stepped) => {
                self.ahead = None;
                self.take_back(stepped);
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.ahead = None;
                true
            }
        }
    }

    /// Steps the battle on by a tick with `orders`, the last `computers` of them the computer
    /// players': the copy stepped ahead with just those put in its place, else the battle stepped now.
    pub(crate) fn step(&mut self, battle: &mut Arc<Sim>, orders: &[Command], computers: usize) -> Took {
        let start = Instant::now();
        if self.is_ahead(battle, &orders[..orders.len() - computers])
            && let Some(stepped) = self.finished(orders)
        {
            let took = Took { own: stepped.ms, frame: ms(start) };
            if way() == Way::Both {
                compare(battle, orders, &stepped.battle);
            } else {
                self.worth.found(took);
            }
            self.spare = Some(std::mem::replace(battle, stepped.battle));
            return took;
        }
        self.unwanted();
        self.worth.left = self.worth.left.saturating_sub(1);
        let start = Instant::now();
        Arc::make_mut(battle).step(orders);
        Took { own: ms(start), frame: ms(start) }
    }

    /// The step under way, waited for, if it was with these orders.
    fn finished(&mut self, orders: &[Command]) -> Option<Stepped> {
        let stepped = self.ahead.take()?.back.recv().ok()?;
        match stepped {
            Ok(stepped) if stepped.orders.as_deref() == Some(orders) => Some(stepped),
            // (A step that panicked panics here, as it would have in the frame.)
            Err(panic) => std::panic::resume_unwind(panic),
            other => {
                self.take_back(other);
                None
            }
        }
    }

    /// The battle is about to change otherwise than by its next tick, or to be left: the step under way
    /// is not wanted, and has let go of the battle once this returns.
    pub(crate) fn unwanted(&mut self) {
        if let Some(ahead) = self.ahead.as_mut().filter(|a| !a.unwanted) {
            // (An error: the copying itself failed, which let go of it too.)
            let _ = ahead.copied.recv();
            ahead.unwanted = true;
        }
    }

    /// The memory of a step nobody waits for any more. (Had it failed, the battle was never to do what
    /// it did there: the log has it.)
    fn take_back(&mut self, stepped: std::thread::Result<Stepped>) {
        if let Ok(stepped) = stepped {
            self.spare = Some(stepped.battle);
        }
    }
}

impl Drop for NextTick {
    /// A step under way let finish: nothing of the battle outlives it.
    fn drop(&mut self) {
        if let Some(ahead) = self.ahead.take() {
            let _ = ahead.back.recv();
        }
    }
}

/// `TA_STEP_AHEAD=check`: the battle stepped with `orders` from where it stands is the one stepped
/// ahead, to its last event.
fn compare(battle: &Sim, orders: &[Command], ahead: &Sim) {
    let mut then = Sim::clone(battle);
    then.step(orders);
    assert_eq!(then.checksum(), ahead.checksum(), "tick {} stepped ahead is another", then.tick);
    let told = |sim: &Sim| format!("{:?}", Sim::clone(sim).take_events());
    assert_eq!(told(&then), told(ahead), "tick {} stepped ahead tells another story", then.tick);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ta_formats::tnt::{FEATURE_NONE, TntMap};
    use ta_sim::{Fx, FxVec3, Order, PlayerSetup, UnitId, UnitTypes};

    /// Two players' tanks and towers on open ground strewn with rocks: they drive, fight, fall and
    /// leave wrecks, so that the ground's occupants change as they do in a battle.
    pub(crate) fn battle() -> Sim {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-next-tick-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let unit = |name: &str, keys: &str| write(&format!("units/{name}.fbi"), &format!("[UNITINFO] {{ UnitName={name}; Name={name}; Objectname={name}; Side=ARM; FootprintX=2; FootprintZ=2; MaxSlope=20; SightDistance=400; BuildCostMetal=100; BuildCostEnergy=100; BuildTime=1000; Weapon1=GUN; Corpse=WRECK; {keys} }}"));
        unit("TANK", "CanMove=1; CanAttack=1; CanPatrol=1; CanStop=1; MaxVelocity=2; Acceleration=0.1; BrakeRate=0.2; TurnRate=700; MaxDamage=400;");
        unit("TOWER", "CanAttack=1; CanStop=1; MaxDamage=900;");
        write("weapons/w.tdf", "[GUN] { range=260; reloadtime=0.7; weaponvelocity=500; lineofsight=1; [DAMAGE] { default=60; } }");
        write("features/all worlds/f.tdf", "[ROCK] { footprintx=1; footprintz=1; blocking=1; reclaimable=1; metal=15; damage=300; height=12; } [WRECK] { footprintx=2; footprintz=2; blocking=1; reclaimable=1; metal=60; damage=600; height=10; }");
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "next-tick-tests").unwrap();
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(UnitTypes::compile(&data, &|_| None));
        std::fs::remove_dir_all(&dir).unwrap();
        let mut features = vec![FEATURE_NONE; 96 * 96];
        for k in 0..60 {
            features[(k * 1237 + 311) % (96 * 96)] = 0;
        }
        let map = TntMap { width: 96, height: 96, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; 96 * 96], features, feature_names: vec!["ROCK".into()], minimap: Default::default(), flags: Vec::new() };
        let players = [0u8, 1].map(|color| PlayerSetup { side: "ARM".into(), color, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false });
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &players, 7);
        let (tank, tower) = (sim.types.id("TANK").unwrap(), sim.types.id("TOWER").unwrap());
        for owner in [0u8, 1] {
            let side = |x: i64| if owner == 0 { x } else { 96 * 16 - x };
            for i in 0..24i64 {
                let at = FxVec3::from_ints(side(160 + i % 4 * 48), 60, 400 + i / 4 * 64);
                sim.spawn_unit(if i % 6 == 5 { tower } else { tank }, owner, at, 0, true);
            }
        }
        sim
    }

    fn random(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *seed >> 33
    }

    /// What reaches the battle by a tick: the players' orders and the computer players', and a change
    /// from outside (as a staged scene makes them).
    #[derive(Default, Clone)]
    struct Due {
        players: Vec<Command>,
        computers: Vec<Command>,
        hurt: Option<UnitId>,
    }

    /// `ticks` ticks' orders: none on most.
    fn orders(sim: &Sim, ticks: usize) -> Vec<Due> {
        let tanks = |owner: u8| sim.units().filter(|u| u.owner == owner && sim.unit_type(u).name == "TANK").map(|u| u.id).collect::<Vec<UnitId>>();
        let tanks = [tanks(0), tanks(1)];
        let mut seed = 5;
        let order = |player: u8, seed: &mut u64| {
            let units: Vec<UnitId> = tanks[player as usize].iter().copied().filter(|_| random(seed) % 3 == 0).collect();
            let to = FxVec3::from_ints(200 + random(seed) as i64 % 1100, 60, 200 + random(seed) as i64 % 1100);
            Command::Order { player, units, order: if random(seed) % 3 == 0 { Order::Move(to) } else { Order::Fight(to) }, queue: random(seed) % 4 == 0 }
        };
        (0..ticks)
            .map(|_| Due {
                players: (0..[0, 0, 0, 0, 0, 1, 2][random(&mut seed) as usize % 7]).map(|_| order(0, &mut seed)).collect(),
                computers: if random(&mut seed) % 5 == 0 { vec![order(1, &mut seed)] } else { Vec::new() },
                hurt: (random(&mut seed) % 40 == 0).then(|| tanks[1][random(&mut seed) as usize % tanks[1].len()]),
            })
            .collect()
    }

    fn hurt(sim: &mut Sim, unit: UnitId) {
        if let Some(health) = sim.unit(unit).map(|u| u.health) {
            sim.set_health(unit, (health * 3 / 4).max(Fx::ONE));
        }
    }

    /// Waits for the step under way to end.
    fn ends(next: &mut NextTick) -> bool {
        let since = Instant::now();
        while !next.is_free() {
            assert!(since.elapsed().as_secs() < 30, "the step never ends");
            std::thread::yield_now();
        }
        true
    }

    /// A battle's story: its checksum and events, tick by tick.
    type Story = Vec<(u64, String)>;

    fn told(sim: &mut Sim) -> (u64, String) {
        let events = format!("{:?}", sim.take_events());
        (sim.checksum(), events)
    }

    #[test]
    fn a_battle_stepped_ahead_plays_as_on_its_ticks() {
        const TICKS: usize = 1500;
        let start = battle();
        let due = orders(&start, TICKS);
        let then: Story = {
            let mut sim = start.clone();
            due.iter()
                .map(|d| {
                    if let Some(unit) = d.hurt {
                        hurt(&mut sim, unit);
                    }
                    sim.step(&[&d.players[..], &d.computers[..]].concat());
                    told(&mut sim)
                })
                .collect()
        };
        let fallen = start.unit_count() - {
            let mut sim = start.clone();
            due.iter().for_each(|d| sim.step(&[&d.players[..], &d.computers[..]].concat()));
            sim.unit_count()
        };
        assert!(fallen > 10, "{fallen} units fell: a battle");
        for frames in [3u64, 11, 40] {
            let mut seed = frames;
            let mut sim = Arc::new(start.clone());
            let mut next = NextTick::default();
            let mut story = Story::new();
            // Ticks taken as they were stepped ahead, and those stepped when they came; the places in
            // memory the battle has been at.
            let (mut ahead, mut late) = (0, 0);
            let mut places = std::collections::HashSet::new();
            while story.len() < TICKS {
                let tick = story.len();
                let d = &due[tick];
                // Frames before the tick: the orders come in one of them, or in the tick's own, and the
                // change from outside.
                let waits = random(&mut seed) % 4;
                let (comes, stirs) = (random(&mut seed) % 5, random(&mut seed) % 5);
                let mut given: Vec<Command> = Vec::new();
                let mut stirred = false;
                for frame in 0..=waits {
                    let last = frame == waits;
                    if (stirs == frame || last && !stirred) && let Some(unit) = d.hurt {
                        next.unwanted();
                        assert_eq!(Arc::strong_count(&sim), 1, "let go of");
                        hurt(Arc::get_mut(&mut sim).unwrap(), unit);
                        stirred = true;
                    }
                    if comes == frame || last {
                        given = d.players.clone();
                    }
                    if last {
                        break;
                    }
                    // (A step still running is mostly waited for: how busy the computer is says little then
                    // of how many ticks are ready for their time.)
                    if !next.is_ahead(&sim, &given) && (next.is_free() || random(&mut seed) % 4 != 0 && ends(&mut next)) {
                        let (tell, told) = mpsc::channel();
                        let computers = match random(&mut seed) % 4 {
                            0 => Orders::Known(d.computers.clone()),
                            // (Thought for longer than the frame takes.)
                            1 => {
                                let orders = d.computers.clone();
                                std::thread::spawn(move || {
                                    std::thread::sleep(std::time::Duration::from_micros(300));
                                    let _ = tell.send(orders);
                                });
                                Orders::Coming(told)
                            }
                            // (The computer players fail as they think: nothing ever comes.)
                            2 if random(&mut seed) % 8 == 0 => {
                                drop(tell);
                                Orders::Coming(told)
                            }
                            _ => {
                                tell.send(d.computers.clone()).unwrap();
                                Orders::Coming(told)
                            }
                        };
                        next.look_ahead(&sim, given.clone(), computers);
                    }
                    // (Drawn in no time, or long enough for the step to end.)
                    if random(&mut seed) % 2 == 0 {
                        std::thread::sleep(std::time::Duration::from_micros(600));
                    }
                }
                let before = Arc::as_ptr(&sim);
                let took = next.step(&mut sim, &[&given[..], &d.computers[..]].concat(), d.computers.len());
                assert!(took.own >= 0.0 && took.frame >= 0.0);
                if Arc::as_ptr(&sim) == before { late += 1 } else { ahead += 1 }
                places.insert(Arc::as_ptr(&sim));
                assert_eq!(Arc::strong_count(&sim), 1);
                story.push(told(Arc::get_mut(&mut sim).unwrap()));
            }
            let parts = story.iter().zip(&then).position(|(a, b)| a != b);
            assert_eq!(parts, None, "frames {frames}: the tick they part at");
            assert!(ahead > TICKS / 3 && late > TICKS / 10, "{ahead} ticks stepped ahead, {late} when they came");
            assert!(places.len() <= 3, "one battle and the memory of another, not {} of them", places.len());
        }
    }

    /// Orders given once the step has begun: it is begun again with them, and is ready at its tick.
    #[test]
    fn a_step_is_begun_again_with_the_orders_that_come() {
        let mut sim = Arc::new(battle());
        let mut next = NextTick::default();
        let unit = sim.units().next().unwrap().id;
        let stop = vec![Command::Order { player: 0, units: vec![unit], order: Order::Move(FxVec3::from_ints(900, 60, 900)), queue: false }];
        next.look_ahead(&sim, Vec::new(), Orders::Known(Vec::new()));
        assert!(next.is_ahead(&sim, &[]) && !next.is_ahead(&sim, &stop));
        ends(&mut next);
        next.look_ahead(&sim, stop.clone(), Orders::Known(Vec::new()));
        assert!(next.is_ahead(&sim, &stop));
        let before = Arc::as_ptr(&sim);
        next.step(&mut sim, &stop, 0);
        assert_ne!(Arc::as_ptr(&sim), before, "the copy stepped with them");
        assert_eq!(sim.tick, 1);
        assert!(sim.unit(unit).unwrap().orders.front().is_some(), "the order carried out");
        // One stepped ahead of a battle that has gone on without it is not taken for the next.
        next.look_ahead(&sim, Vec::new(), Orders::Known(Vec::new()));
        next.unwanted();
        Arc::get_mut(&mut sim).unwrap().step(&[]);
        assert!(!next.is_ahead(&sim, &[]));
        next.step(&mut sim, &[], 0);
        assert_eq!(sim.tick, 3);
    }

    /// A step made with other orders than its tick comes with, the computer players' too, is no use to
    /// it, nor to a battle that has gone on.
    #[test]
    fn a_step_is_taken_for_its_own_tick_and_orders_alone() {
        let mut sim = Arc::new(battle());
        let unit = sim.units().next().unwrap().id;
        let go = vec![Command::Order { player: 0, units: vec![unit], order: Order::Move(FxVec3::from_ints(900, 60, 900)), queue: false }];
        let mut then = Sim::clone(&sim);
        then.step(&[]);
        let mut next = NextTick::default();
        next.look_ahead(&sim, Vec::new(), Orders::Known(go));
        let before = Arc::as_ptr(&sim);
        next.step(&mut sim, &[], 0);
        assert_eq!(Arc::as_ptr(&sim), before, "stepped then and there");
        assert_eq!((sim.tick, sim.checksum()), (1, then.checksum()));
        ends(&mut next);
        next.look_ahead(&sim, Vec::new(), Orders::Known(Vec::new()));
        then.step(&[]);
        assert!(next.is_ahead(&sim, &[]) && !next.is_ahead(&then, &[]));
    }

    /// Another tick a frame owes waits for the next frame where a frame a tick keeps up with the battle's
    /// clock, the tick is dear, and the battle is not far behind.
    #[test]
    fn a_dear_tick_waits_for_the_next_frame_where_that_keeps_up() {
        let between = 1000.0 / 30.0;
        assert!(may_wait(1.1, 12.0, 20.0, between));
        assert!(may_wait(2.9, 12.0, 20.0, between));
        assert!(!may_wait(3.0, 12.0, 20.0, between), "two ticks behind: caught up with");
        assert!(!may_wait(1.1, 12.0, 1.0, between), "soon stepped");
        assert!(!may_wait(1.1, 40.0, 20.0, between), "frames too long to do with a tick each");
        assert!(!may_wait(1.1, 12.0, 20.0, between / 3.0), "at three times the speed neither");
    }

    /// Where the frames wait for the steps about as long as the ticks take, the ticks are stepped in them
    /// for a while; then it is tried again.
    #[test]
    fn stepping_ahead_rests_where_it_does_not_pay() {
        let found = |worth: &mut Worth, own: f32, frame: f32, ticks: u32| (0..ticks).for_each(|_| worth.found(Took { own, frame }));
        let mut worth = Worth::default();
        found(&mut worth, 20.0, 8.0, 500);
        found(&mut worth, 1.0, 1.0, 500);
        assert_eq!(worth.left, 0, "a part of it waited for, or ticks that are nothing much");
        // (Twenty in a row say nothing, a battle's first ones neither: one that came late made them late.)
        found(&mut worth, 20.0, 6.0, 100);
        found(&mut worth, 20.0, 18.0, 20);
        assert_eq!(worth.left, 0);
        let mut worth = Worth::default();
        found(&mut worth, 20.0, 18.0, 20);
        found(&mut worth, 20.0, 6.0, 200);
        assert_eq!(worth.left, 0);

        // The frames wait for the whole tick, seconds on end: a rest, twice as long each time it is found
        // so again; once it has paid, a short one again.
        let rest = |worth: &mut Worth| {
            let tried = (1..=200).find(|_| {
                worth.found(Took { own: 20.0, frame: 19.0 });
                worth.left > 0
            });
            (tried.expect("the frames wait for the whole tick"), std::mem::take(&mut worth.left))
        };
        let mut worth = Worth::default();
        let rests: Vec<(u32, u32)> = (0..5).map(|_| rest(&mut worth)).collect();
        assert_eq!(rests, [(60, 150), (60, 300), (60, 600), (60, 1200), (60, 1200)]);
        found(&mut worth, 20.0, 6.0, 60);
        assert_eq!(rest(&mut worth).1, 150);

        let mut sim = Arc::new(battle());
        let mut next = NextTick::default();
        next.worth.left = 3;
        let mut rested = 0;
        while !next.pays() {
            assert!(!next.leaves(1.1, 0.0, 20.0, 1000.0), "nothing steps it ahead: none waits");
            next.step(&mut sim, &[], 0);
            rested += 1;
        }
        assert_eq!((rested, sim.tick), (3, 3));
        assert!(next.leaves(1.1, 0.0, 20.0, 1000.0));

        // (What was found at one speed is nothing to another.)
        next.at_speed(3.0);
        next.worth.left = 1200;
        next.at_speed(3.0);
        assert!(!next.pays());
        next.at_speed(1.0);
        assert!(next.pays());
    }

    /// Three quarters of the threads a computer runs at once, two at least and sixteen at most; and none
    /// ahead where there are but two.
    #[test]
    fn a_step_leaves_threads_to_the_frame() {
        assert_eq!([1, 2, 3, 4, 32].map(pays_on), [false, false, true, true, true]);
        assert_eq!([1, 2, 4, 6, 8, 12, 16, 24, 32, 128].map(share), [2, 2, 3, 5, 6, 9, 12, 16, 16, 16]);
    }

    /// A battle left while its next tick is stepped takes it along.
    #[test]
    fn nothing_of_a_battle_outlives_it() {
        let sim = Arc::new(battle());
        let mut next = NextTick::default();
        next.look_ahead(&sim, Vec::new(), Orders::Known(Vec::new()));
        drop(next);
        assert_eq!(Arc::strong_count(&sim), 1);
    }
}
