//! The battle's units heard as they go about it (TA Reborn's sound keys, `ta_audio::SoundEvent`):
//! setting off and coming to a stop, aircraft leaving the ground and setting down, the loops of
//! their moves, of their work (building, reclaiming, capturing) and of their buildings at work,
//! opening up and closing, their weapons' loops (a beam's hum, a gatling's barrels), the D-gun's
//! ball tearing along the ground, the D-gun of the Commander the player drives charging, and the
//! unit the player sent somewhere arriving. Each frame the units are looked at as the simulation has
//! them (nothing of it changes): a unit whose sound category gives none of these keys (TA's own)
//! costs a look at its type. Loops play for the nearest units alone, at a low priority, so that a
//! battle of many units leaves the voices to its guns and blasts; each stops as its unit dies,
//! goes out of sight or out of earshot, and with the scene.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ta_audio::{PlayParams, Priority, SoundEvent, SoundHandle, SoundKind};
use ta_sim::{Fx, FxVec3, Locomotion, Order, Sim, Unit, UnitId};

use super::GameAudio;

/// Loops of each kind heard at once: the nearest units' (the others' silent).
const MOVE_LOOPS: usize = 8;
const WORK_LOOPS: usize = 6;
const ACTIVE_LOOPS: usize = 6;
/// A unit's loop keeps its place against another's until the other is this much nearer (a share
/// of the distance): units passing each other do not swap their loops every frame.
const KEEP: f32 = 0.8;
/// Seconds a loop fades out over as it stops, where its sound set says none.
const LOOP_FADE: f32 = 0.25;
/// Ticks past a weapon's reload and burst its loop waits for the next shot before it stops.
const SHOT_MARGIN: u64 = 10;
/// Ticks between the blasts heard of a shot that runs on along the ground (`noexplode`: the D-gun).
const SLIDE_EVERY: u64 = 4;
/// The sound of a driven Commander's D-gun charging: the steady middle of the hum of TA's energy
/// storage, round and round ([`hum`]), kept in the bank under a name of its own; how loud from the
/// charge's start to its end, how high, and the seconds it fades out over, let go.
const CHARGE_SOUND: &str = "storngy2";
pub(super) const CHARGE_LOOP: &str = "__charge";
const CHARGE_VOLUME: [f32; 2] = [0.4, 0.75];
const CHARGE_PITCH: [f32; 2] = [0.75, 1.3];
/// Heard as a driven Commander's D-gun comes ready (`Audio::dgun_ready`): TA's own short beep, and
/// how loud.
pub(super) const READY_SOUND: &str = "beep1";
pub(super) const READY_VOLUME: f32 = 0.7;
const CHARGE_FADE: f32 = 0.12;
/// Ticks the unit ordered is waited for to set off on its move (an order's way through the
/// network), and how near its goal it is heard to arrive.
const ORDER_WAIT: u64 = 90;
const ARRIVED_WITHIN: i64 = 96;

/// Which of the keys followed here a unit type's sound category gives.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Kinds {
    moves: bool,
    takeoff: bool,
    work: bool,
    active: bool,
    /// Which loops it has (a unit with only the transitions, `startmove` and no `moveloop`,
    /// takes no loop's place).
    move_loop: bool,
    build_loop: bool,
    reclaim_loop: bool,
    capture_loop: bool,
    active_loop: bool,
    /// How much farther than an ordinary sound its farthest-reaching of these is heard (its sound
    /// sets' `radius`, at least 1): how far round the listener its unit is listened to.
    reach: f32,
}

impl Kinds {
    fn none(self) -> bool {
        !(self.moves || self.takeoff || self.work || self.active)
    }

    /// Whether it has the loop of `work`.
    fn work_loop(self, work: Work) -> bool {
        match work {
            Work::Build => self.build_loop,
            Work::Reclaim => self.reclaim_loop,
            Work::Capture => self.capture_loop,
        }
    }
}

/// What a builder is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Work {
    Build,
    Reclaim,
    Capture,
}

impl Work {
    fn looped(self) -> SoundEvent {
        match self {
            Work::Build => SoundEvent::BuildLoop,
            Work::Reclaim => SoundEvent::ReclaimLoop,
            Work::Capture => SoundEvent::CaptureLoop,
        }
    }

    fn stop(self) -> SoundEvent {
        match self {
            Work::Build => SoundEvent::BuildStop,
            Work::Reclaim => SoundEvent::ReclaimStop,
            Work::Capture => SoundEvent::CaptureStop,
        }
    }
}

/// A unit as last looked at (by its slot).
#[derive(Clone, Copy, Debug)]
struct Was {
    id: UnitId,
    moving: bool,
    airborne: bool,
    work: Option<Work>,
    active: bool,
}

/// A loop playing: its handle, its key, the level and rate its sound set gave it (what the game
/// lays on as its unit goes is on top), and how long it fades out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Loop {
    handle: SoundHandle,
    event: SoundEvent,
    volume: f32,
    pitch: f32,
    fade: f32,
}

/// A weapon's loop: the last tick it fired and how long it waits for the next.
#[derive(Clone, Copy, Debug)]
pub(super) struct Firing {
    handle: SoundHandle,
    fade: f32,
    last: u64,
    wait: u64,
}

/// The unit the player last gave an order (its "ok" said), heard to arrive where it was sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Arrival {
    /// Its order on its way (since that tick).
    Ordered { unit: UnitId, since: u64 },
    Moving { unit: UnitId, to: FxVec3 },
    /// An aircraft there, still in the air (at that height when last looked at): heard as it
    /// starts down to land.
    Hovering { unit: UnitId, y: Fx },
}

/// A unit heard this frame, for a loop of one kind.
struct Candidate {
    distance: f32,
    unit: UnitId,
    type_id: usize,
    pos: [f32; 3],
    event: SoundEvent,
    level: f32,
    rate: f32,
}

/// What is to be heard of a unit this frame ([`look_at`]).
struct Heard<'a> {
    u: &'a Unit,
    pos: [f32; 3],
    /// What changed since it was last looked at, in order: each the sounds that tell of it, the
    /// first its category gives.
    due: [[Option<SoundEvent>; 2]; 3],
    /// Its moves', its work's and its running's loops.
    loops: [Option<Candidate>; 3],
}

/// Looks at `u`, a unit whose category gives sounds of `kinds`, as last seen `was` (as it is now,
/// after): `listener` the camera's ear, which hears an ordinary sound up to `reach` away; `seen`
/// whether the viewer sees a place. What is to be heard of it, if anything is.
fn look_at<'a>(sim: &Sim, u: &'a Unit, kinds: Kinds, was: &mut Option<Was>, listener: &ta_audio::Listener, reach: f32, seen: &(dyn Fn(FxVec3) -> bool + Sync)) -> Option<Heard<'a>> {
    let t = sim.unit_type(u);
    let plane = t.is_plane();
    let airborne = plane && !u.landed && u.carried_by.is_none() && u.is_complete();
    let moving = if plane { airborne } else { u.moving && u.is_complete() };
    // (Not a factory's that holds its build: one that builds only standing, on the move.)
    // (Nor taking apart or capturing before it sprays, its arm still unfolding.)
    let work = u.build.as_ref().filter(|j| j.started && u.build_hold.is_none()).and_then(|_| match u.orders.front() {
        Some(Order::Reclaim(_) | Order::ReclaimUnit(_)) => u.in_build_stance.then_some(Work::Reclaim),
        Some(Order::Capture(_)) => u.in_build_stance.then_some(Work::Capture),
        _ => Some(Work::Build),
    });
    let active = u.activated && u.is_complete() && u.upkeep_paid;
    let pos = u.pos.to_f32();
    let l = listener.position;
    let distance = ((pos[0] - l[0]).powi(2) + (pos[1] - l[1]).powi(2) + (pos[2] - l[2]).powi(2)).sqrt();
    // (Within earshot of its farthest-reaching sound: a sound set's `radius` carries it.)
    let heard = !u.dead && u.carried_by.is_none() && distance < reach * kinds.reach && seen(u.pos);
    let before = was.replace(Was { id: u.id, moving, airborne, work, active }).filter(|w| w.id == u.id);
    if !heard {
        return None;
    }
    // What changed since the last look (nothing the first time it is looked at).
    let mut due = [[None; 2]; 3];
    if let Some(was) = before {
        if plane && (kinds.takeoff || kinds.moves) {
            if !was.airborne && airborne {
                due[0] = [Some(SoundEvent::TakeOff), Some(SoundEvent::StartMove)];
            } else if was.airborne && !airborne {
                due[0] = [Some(SoundEvent::Landing), Some(SoundEvent::StopMove)];
            }
        } else if kinds.moves && was.moving != moving {
            due[0] = [Some(if moving { SoundEvent::StartMove } else { SoundEvent::StopMove }), None];
        }
        if kinds.work && was.work != work {
            due[1] = [was.work.map(Work::stop), None];
        }
        if kinds.active && was.active != active {
            due[2] = [Some(if active { SoundEvent::Open } else { SoundEvent::Close }), None];
        }
    }
    let one = |event: SoundEvent, level: f32, rate: f32| Candidate { distance, unit: u.id, type_id: u.type_id, pos, event, level, rate };
    let loops = [
        // (Louder and higher the faster it goes.)
        (kinds.move_loop && moving).then(|| {
            let speed = (u.speed.to_f32() / t.max_speed.to_f32().max(0.01)).clamp(0.0, 1.0);
            one(SoundEvent::MoveLoop, 0.45 + 0.55 * speed, 0.88 + 0.2 * speed)
        }),
        work.filter(|w| kinds.work_loop(*w)).map(|w| one(w.looped(), 1.0, 1.0)),
        (kinds.active_loop && active).then(|| one(SoundEvent::ActiveLoop, 1.0, 1.0)),
    ];
    (due.iter().any(|d| d[0].is_some()) || loops.iter().any(Option::is_some)).then_some(Heard { u, pos, due, loops })
}

/// The loops of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    Moves,
    Work,
    Active,
}

#[derive(Default)]
pub(super) struct UnitSounds {
    /// The unit types these were worked out for (the simulation's, by where they are), and for
    /// each type which keys its category gives.
    types: usize,
    kinds: Vec<Option<Kinds>>,
    was: Vec<Option<Was>>,
    moves: BTreeMap<UnitId, Loop>,
    work: BTreeMap<UnitId, Loop>,
    active: BTreeMap<UnitId, Loop>,
    pub(super) weapons: BTreeMap<(UnitId, usize), Firing>,
    /// The shots running along the ground (by their number), and the tick each was last heard.
    slides: BTreeMap<u32, u64>,
    /// The unit whose weapon the player charges, and the sound of it.
    charging: Option<(UnitId, SoundHandle)>,
    pub(super) arrival: Option<Arrival>,
    /// The builders whose work has begun but not their spray, their arms still unfolding, and the
    /// sound of it, heard as it starts.
    sprays: BTreeMap<UnitId, SoundEvent>,
    /// The tick of the last strategic launch announced.
    pub(super) announced: Option<u64>,
}

impl UnitSounds {
    /// Everything followed forgotten (its sounds stopped with the scene's).
    pub(super) fn forget(&mut self) {
        *self = UnitSounds::default();
    }

    fn loops(&mut self, which: Which) -> &mut BTreeMap<UnitId, Loop> {
        match which {
            Which::Moves => &mut self.moves,
            Which::Work => &mut self.work,
            Which::Active => &mut self.active,
        }
    }

    #[cfg(test)]
    pub(super) fn charging(&self) -> Option<UnitId> {
        self.charging.map(|(unit, _)| unit)
    }

    /// How many loops of each kind play now (moves, work, active, weapons).
    #[cfg(test)]
    pub(super) fn playing(&self) -> [usize; 4] {
        [self.moves.len(), self.work.len(), self.active.len(), self.weapons.len()]
    }
}

/// The middle of `sound` as a loop without a seam: from a quarter of the way in, past its swell, for
/// about a third of its length, evened out in loudness; as long as makes what follows its end most
/// like its start, the one then faded into the other.
pub(super) fn hum(sound: &ta_audio::SoundData) -> Option<ta_audio::SoundData> {
    let (channels, rate) = (sound.channels() as usize, sound.sample_rate());
    let mut samples = sound.samples().to_vec();
    let frames = samples.len() / channels.max(1);
    // Even: each frame against the loudness (the mean square) of a tenth of a second round it.
    let half = (rate as usize / 20).max(1);
    let mut sums = vec![0.0f64];
    for frame in samples.chunks_exact(channels) {
        sums.push(sums[sums.len() - 1] + frame.iter().map(|&v| f64::from(v * v)).sum::<f64>() / channels as f64);
    }
    let loudness = |i: usize| {
        let (from, to) = (i.saturating_sub(half), (i + half).min(frames));
        ((sums[to] - sums[from]) / (to - from).max(1) as f64).sqrt() as f32
    };
    let (start, fade) = (frames / 4, frames / 12);
    let (least, most) = (frames / 3, frames / 2);
    if fade == 0 || start + most + fade > frames {
        return None;
    }
    let whole = loudness(start + least / 2);
    if whole < 1e-4 {
        return None;
    }
    let gains: Vec<f32> = (0..frames).map(|i| (whole / loudness(i).max(whole * 0.25)).min(4.0)).collect();
    for (frame, gain) in samples.chunks_exact_mut(channels).zip(&gains) {
        frame.iter_mut().for_each(|v| *v = (*v * gain).clamp(-1.0, 1.0));
    }
    let at = |frame: usize| &samples[frame * channels..(frame + fade) * channels];
    let head = at(start);
    let alike = |length: usize| head.iter().zip(at(start + length)).map(|(a, b)| a * b).sum::<f32>();
    let length = (least..most).max_by(|&a, &b| alike(a).total_cmp(&alike(b)))?;
    let mut out = samples[start * channels..(start + length) * channels].to_vec();
    for (i, v) in out.iter_mut().take(fade * channels).enumerate() {
        let k = (i / channels) as f32 / fade as f32;
        *v = *v * k + samples[(start + length) * channels + i] * (1.0 - k);
    }
    ta_audio::SoundData::new(rate, channels as u16, out).ok()
}

impl GameAudio {
    /// Which of the keys followed here unit type `type_id`'s sound category gives.
    fn kinds(&mut self, sim: &Sim, type_id: usize) -> Kinds {
        if let Some(Some(k)) = self.units.kinds.get(type_id) {
            return *k;
        }
        let kinds = match self.categories.try_category(&sim.types.get(type_id).def.sound_category) {
            Some(c) => {
                let any = |events: &[SoundEvent]| events.iter().any(|&e| c.get(e).is_some());
                let has = |event: SoundEvent| c.get(event).is_some();
                const FOLLOWED: [SoundEvent; 14] = [
                    SoundEvent::StartMove, SoundEvent::StopMove, SoundEvent::MoveLoop, SoundEvent::TakeOff, SoundEvent::Landing, SoundEvent::BuildLoop, SoundEvent::BuildStop,
                    SoundEvent::ReclaimLoop, SoundEvent::ReclaimStop, SoundEvent::CaptureLoop, SoundEvent::CaptureStop, SoundEvent::ActiveLoop, SoundEvent::Open, SoundEvent::Close,
                ];
                // (The farthest any of them carries: a sound set's `radius`, a file's 1.)
                let sets = self.engine.sound_sets();
                let reach = FOLLOWED.iter().flat_map(|&e| c.variants(e)).map(|name| sets.get(name).map_or(1.0, |set| set.radius)).fold(1.0f32, f32::max);
                Kinds {
                    moves: any(&[SoundEvent::StartMove, SoundEvent::StopMove, SoundEvent::MoveLoop]),
                    takeoff: any(&[SoundEvent::TakeOff, SoundEvent::Landing]),
                    work: any(&[SoundEvent::BuildLoop, SoundEvent::BuildStop, SoundEvent::ReclaimLoop, SoundEvent::ReclaimStop, SoundEvent::CaptureLoop, SoundEvent::CaptureStop]),
                    active: any(&[SoundEvent::ActiveLoop, SoundEvent::Open, SoundEvent::Close]),
                    move_loop: has(SoundEvent::MoveLoop),
                    build_loop: has(SoundEvent::BuildLoop),
                    reclaim_loop: has(SoundEvent::ReclaimLoop),
                    capture_loop: has(SoundEvent::CaptureLoop),
                    active_loop: has(SoundEvent::ActiveLoop),
                    reach,
                }
            }
            None => Kinds::default(),
        };
        if self.units.kinds.len() <= type_id {
            self.units.kinds.resize(type_id + 1, None);
        }
        self.units.kinds[type_id] = Some(kinds);
        kinds
    }

    /// Unit type `type_id`'s sound for the first of `events` its category gives, played once at
    /// `pos` (none where it gives none of them).
    pub(super) fn type_sound(&mut self, sim: &Sim, type_id: usize, events: &[SoundEvent], pos: [f32; 3], volume: f32) -> SoundHandle {
        let Some(category) = self.categories.try_category(&sim.types.get(type_id).def.sound_category) else { return SoundHandle::NONE };
        let Some(&event) = events.iter().find(|&&e| category.get(e).is_some()) else { return SoundHandle::NONE };
        let category = category.clone();
        let Some(name) = self.engine.pick(&category, event) else { return SoundHandle::NONE };
        self.engine.play(&name, PlayParams::at(pos, volume))
    }

    /// Follows the battle's units for the sounds they make as they go about it (see the module).
    /// `viewer`: whose eyes the view uses (none: everything is seen; what they cannot see is not
    /// heard); `local`: the player at the keys (their unit sent somewhere heard arriving);
    /// `paused`: the battle stands still (its loops silent, back as it goes on).
    pub fn update_units(&mut self, sim: &Sim, viewer: Option<u8>, local: u8, paused: bool) {
        let types = Arc::as_ptr(&sim.types) as usize;
        if self.units.types != types {
            self.stop_unit_loops();
            self.units.forget();
            self.units.types = types;
        }
        if paused {
            self.stop_unit_loops();
            return;
        }
        let listener = *self.engine.listener();
        // (The hearing curve reaches two half widths of the view, and a little more.)
        let reach = listener.view_width * 1.1;
        let seen = |pos: FxVec3| viewer.is_none_or(|player| sim.in_sight(player, pos));
        let slots = sim.unit_slots();
        if self.units.was.len() < slots.len() {
            self.units.was.resize(slots.len(), None);
        }
        // (Each type's kinds, worked out once.)
        for type_id in 0..sim.types.types.len() {
            if self.units.kinds.get(type_id).is_none_or(Option::is_none) {
                self.kinds(sim, type_id);
            }
        }
        let kinds = &self.units.kinds;
        let heard = crate::many::of_pairs(&mut self.units.was, slots, |(was, u)| {
            let u = u.as_ref()?;
            look_at(sim, u, kinds[u.type_id].filter(|k| !k.none())?, was, &listener, reach, &seen)
        });
        let mut candidates: [Vec<Candidate>; 3] = Default::default();
        for h in heard {
            for events in h.due.iter().filter(|d| d[0].is_some()) {
                let events: Vec<SoundEvent> = events.iter().flatten().copied().collect();
                self.type_sound(sim, h.u.type_id, &events, h.pos, 1.0);
            }
            for (kind, candidate) in candidates.iter_mut().zip(h.loops) {
                kind.extend(candidate);
            }
        }
        let [moves, work, active] = candidates;
        self.keep_loops(sim, Which::Moves, moves, MOVE_LOOPS);
        self.keep_loops(sim, Which::Work, work, WORK_LOOPS);
        self.keep_loops(sim, Which::Active, active, ACTIVE_LOOPS);
        self.follow_weapons(sim, &seen);
        self.follow_slides(sim, &seen);
        self.follow_charge(sim, local);
        self.follow_arrival(sim, local);
        self.follow_sprays(sim, &seen);
    }

    /// `builder` begins a job, its sound `work`: heard with the spray, once the builder stands ready
    /// for it (`IN_BUILD_STANCE`, as `Effects::update_nano` draws it). A factory's at once.
    pub(super) fn begin_work(&mut self, sim: &Sim, builder: UnitId, work: SoundEvent) {
        self.units.sprays.remove(&builder);
        if sim.unit(builder).is_some_and(|u| !u.in_build_stance && !sim.unit_type(u).is_factory) {
            self.units.sprays.insert(builder, work);
        } else {
            self.nano_sound(sim, builder, work);
        }
    }

    /// The sounds of the work whose spray starts now; those of work given up before it, forgotten.
    fn follow_sprays(&mut self, sim: &Sim, seen: &dyn Fn(FxVec3) -> bool) {
        if self.units.sprays.is_empty() {
            return;
        }
        let mut begun = Vec::new();
        self.units.sprays.retain(|&id, &mut work| {
            let Some(u) = sim.unit(id).filter(|u| !u.dead && u.build.is_some()) else { return false };
            if u.in_build_stance && seen(u.pos) {
                begun.push((id, work));
            }
            !u.in_build_stance
        });
        for (id, work) in begun {
            self.nano_sound(sim, id, work);
        }
    }

    /// The loops of one kind for the nearest `most` of `candidates` (those whose category gives
    /// the key): started, moved with their units and changed as they go; the others stopped.
    fn keep_loops(&mut self, sim: &Sim, which: Which, mut candidates: Vec<Candidate>, most: usize) {
        let mut loops = std::mem::take(self.units.loops(which));
        for c in &mut candidates {
            if loops.get(&c.unit).is_some_and(|l| l.event == c.event) {
                c.distance *= KEEP;
            }
        }
        candidates.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.unit.cmp(&b.unit)));
        candidates.truncate(most);
        let kept: BTreeSet<(UnitId, SoundEvent)> = candidates.iter().map(|c| (c.unit, c.event)).collect();
        loops.retain(|unit, l| {
            let keep = kept.contains(&(*unit, l.event)) && self.engine.is_playing(l.handle);
            if !keep {
                self.engine.stop_with_fade(l.handle, l.fade);
            }
            keep
        });
        for c in candidates {
            match loops.get(&c.unit) {
                Some(l) => {
                    self.engine.set_position(l.handle, c.pos);
                    self.engine.set_sound_volume(l.handle, l.volume * c.level);
                    self.engine.set_pitch(l.handle, l.pitch * c.rate);
                }
                None => {
                    let Some(category) = self.categories.try_category(&sim.types.get(c.type_id).def.sound_category).cloned() else { continue };
                    let Some(name) = self.engine.pick(&category, c.event) else { continue };
                    let played = self.engine.play_detailed(&name, PlayParams::at(c.pos, c.level).pitch(c.rate).looping(true).priority(Priority::Low).kind(SoundKind::World));
                    if !played.handle.is_none() {
                        let fade = if played.fade_out > 0.0 { played.fade_out } else { LOOP_FADE };
                        loops.insert(c.unit, Loop { handle: played.handle, event: c.event, volume: played.volume / c.level.max(1e-3), pitch: played.pitch / c.rate.max(1e-3), fade });
                    }
                }
            }
        }
        *self.units.loops(which) = loops;
    }

    /// A weapon of `unit` (its type `weapon`) fired at `pos`: its loop (`soundloop`) on from its
    /// first shot, kept on while the shots keep coming.
    pub(super) fn weapon_loop(&mut self, sim: &Sim, unit: UnitId, weapon: usize, pos: [f32; 3]) {
        let w = sim.weapon_types.get(weapon);
        if w.def.sound_loop.trim().is_empty() {
            return;
        }
        let tick = sim.tick;
        if let Some(f) = self.units.weapons.get_mut(&(unit, weapon))
            && self.engine.is_playing(f.handle)
        {
            f.last = tick;
            return;
        }
        let played = self.engine.play_detailed(&w.def.sound_loop, PlayParams::at(pos, 0.8).looping(true).kind(SoundKind::World));
        if !played.handle.is_none() {
            let wait = w.reload_ticks as u64 + w.burst as u64 * w.burst_ticks as u64 + SHOT_MARGIN;
            let fade = if played.fade_out > 0.0 { played.fade_out } else { LOOP_FADE };
            self.units.weapons.insert((unit, weapon), Firing { handle: played.handle, fade, last: tick, wait });
        }
    }

    /// The shots that run on through what they meet (`noexplode`: the D-gun's ball), heard blasting
    /// (their `soundhit`) as they tear along the ground or the water, again and again on the way:
    /// the battle tells of no explosion there.
    fn follow_slides(&mut self, sim: &Sim, seen: &dyn Fn(FxVec3) -> bool) {
        let mut slides = std::mem::take(&mut self.units.slides);
        slides.retain(|id, _| sim.projectiles.iter().any(|p| p.id == *id && !p.dead));
        for p in sim.projectiles.iter().filter(|p| !p.dead) {
            let w = sim.weapon_types.get(p.weapon);
            if !w.no_explode || w.def.interceptor || w.trajectory != ta_sim::Trajectory::Straight || w.def.sound_hit.is_empty() {
                continue;
            }
            let surface = sim.world.height_at(p.pos.x, p.pos.z).max(sim.world.sea_level);
            let due = slides.get(&p.id).is_none_or(|&at| sim.tick >= at + SLIDE_EVERY);
            if !due || p.pos.y > surface + Fx::ONE || !seen(p.pos) {
                continue;
            }
            slides.insert(p.id, sim.tick);
            self.play_hit(&w.def, sim.world.height_at(p.pos.x, p.pos.z) < sim.world.sea_level, p.pos.to_f32(), 0.8);
        }
        self.units.slides = slides;
    }

    /// The D-gun of the Commander the player drives charging (`DirectControl::charge`): heard from
    /// the charge's start, louder and higher as it fills, for as long as it is held.
    fn follow_charge(&mut self, sim: &Sim, local: u8) {
        let charging = sim.units().find(|u| !u.dead && u.direct_control().is_some_and(|control| control.player == local && control.charge > 0));
        let share = charging.and_then(|u| u.direct_control()).map_or(0.0, |control| control.charge as f32 / ta_sim::CHARGE_TICKS as f32).min(1.0);
        let [volume, pitch] = [CHARGE_VOLUME, CHARGE_PITCH].map(|[from, to]| from + (to - from) * share);
        if let Some((unit, handle)) = self.units.charging {
            if let Some(u) = charging.filter(|u| u.id == unit) {
                self.engine.set_position(handle, u.pos.to_f32());
                self.engine.set_sound_volume(handle, volume);
                self.engine.set_pitch(handle, pitch);
                return;
            }
            self.engine.stop_with_fade(handle, CHARGE_FADE);
            self.units.charging = None;
        }
        if let Some(u) = charging {
            let bank = self.engine.bank();
            if !bank.is_cached(CHARGE_LOOP)
                && let Some(hum) = bank.get(CHARGE_SOUND).and_then(|sound| hum(&sound))
            {
                bank.insert(CHARGE_LOOP, hum);
            }
            let handle = self.engine.play(CHARGE_LOOP, PlayParams::at(u.pos.to_f32(), volume).pitch(pitch).looping(true).merge(false).kind(SoundKind::World));
            self.units.charging = Some((u.id, handle));
        }
    }

    /// The weapons' loops: moved with their units; stopped as the shots stop coming (its
    /// `soundstop` then), as the unit dies or goes out of sight.
    fn follow_weapons(&mut self, sim: &Sim, seen: &dyn Fn(FxVec3) -> bool) {
        let tick = sim.tick;
        // (Each: its unit and weapon, and where its unit is, if it is still there.)
        type Stopped = ((UnitId, usize), Option<[f32; 3]>);
        let mut stopped: Vec<Stopped> = Vec::new();
        for (&(unit, weapon), f) in &self.units.weapons {
            match sim.unit(unit).filter(|u| !u.dead && seen(u.pos)) {
                Some(u) if tick <= f.last + f.wait && self.engine.is_playing(f.handle) => self.engine.set_position(f.handle, u.pos.to_f32()),
                Some(u) => stopped.push(((unit, weapon), Some(u.pos.to_f32()))),
                None => stopped.push(((unit, weapon), None)),
            }
        }
        for (key, pos) in stopped {
            let Some(f) = self.units.weapons.remove(&key) else { continue };
            self.engine.stop_with_fade(f.handle, f.fade);
            let stop = &sim.weapon_types.get(key.1).def.sound_stop;
            if let Some(pos) = pos
                && !stop.trim().is_empty()
            {
                let stop = stop.clone();
                self.engine.play_at(&stop, pos, 0.8);
            }
        }
    }

    /// The unit the player last ordered heard arriving where its move took it (`arrived`): its
    /// order seen through to its end, near its goal (not another order in its place). An aircraft,
    /// whose `arrived` is the sound of its landing in TA, as it starts down.
    fn follow_arrival(&mut self, sim: &Sim, local: u8) {
        let next = match self.units.arrival {
            None => return,
            Some(Arrival::Ordered { unit, since }) => match sim.unit(unit).map(|u| (u.owner, u.orders.front())) {
                Some((owner, _)) if owner != local => None,
                Some((_, Some(Order::Move(to)))) => Some(Arrival::Moving { unit, to: *to }),
                Some(_) if sim.tick <= since + ORDER_WAIT => self.units.arrival,
                _ => None,
            },
            Some(Arrival::Moving { unit, to }) => match sim.unit(unit) {
                None => None,
                Some(u) => match u.orders.front() {
                    Some(Order::Move(next)) if *next == to => self.units.arrival,
                    // (The next of a queue of moves: heard at the last.)
                    Some(Order::Move(next)) => Some(Arrival::Moving { unit, to: *next }),
                    _ => {
                        let there = u.pos.within_xz(to, Fx::from_int(ARRIVED_WITHIN));
                        if there && sim.unit_type(u).locomotion == Locomotion::Air && !u.landed {
                            Some(Arrival::Hovering { unit, y: u.pos.y })
                        } else {
                            if there {
                                self.unit_voice(sim, unit, SoundEvent::Arrived);
                            }
                            None
                        }
                    }
                },
            },
            Some(Arrival::Hovering { unit, y }) => match sim.unit(unit) {
                Some(u) if u.landed || sim.may_set_down(u) && u.pos.y < y => {
                    self.unit_voice(sim, unit, SoundEvent::Arrived);
                    None
                }
                Some(u) if u.orders.is_empty() || u.holding() => Some(Arrival::Hovering { unit, y: u.pos.y }),
                _ => None,
            },
        };
        self.units.arrival = next;
    }

    /// The unit the player gave an order (its "ok" said, or left out as it queues several): heard
    /// arriving where a move takes it.
    pub fn ordered(&mut self, sim: &Sim, unit: UnitId) {
        self.units.arrival = Some(Arrival::Ordered { unit, since: sim.tick });
    }

    /// Every unit loop stopped (the scene goes on: the next look starts them again).
    pub(super) fn stop_unit_loops(&mut self) {
        let loops: Vec<(SoundHandle, f32)> = [&self.units.moves, &self.units.work, &self.units.active]
            .into_iter()
            .flat_map(|m| m.values().map(|l| (l.handle, l.fade)))
            .chain(self.units.weapons.values().map(|f| (f.handle, f.fade)))
            .chain(self.units.charging.take().map(|(_, handle)| (handle, CHARGE_FADE)))
            .collect();
        for (handle, fade) in loops {
            self.engine.stop_with_fade(handle, fade);
        }
        self.units.moves.clear();
        self.units.work.clear();
        self.units.active.clear();
        self.units.weapons.clear();
    }

    /// A unit's shield came up (`on`) or went down (`SimEvent::ShieldChanged`, `sim/shield.rs`): its
    /// `shieldon` or `shieldoff` where it is.
    pub fn shield_changed(&mut self, sim: &Sim, unit: UnitId, on: bool) {
        if let Some(u) = sim.unit(unit) {
            let (type_id, pos) = (u.type_id, u.pos.to_f32());
            self.type_sound(sim, type_id, &[if on { SoundEvent::ShieldOn } else { SoundEvent::ShieldOff }], pos, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::clicks::tests::Yard;

    /// What a unit has done since it was last looked at is told once: nothing the first time, nothing from out of
    /// earshot, and nothing of the unit that had its slot before it.
    #[test]
    fn what_changed_of_a_unit_is_told_once() {
        let all = Kinds { moves: true, takeoff: true, work: true, active: true, reach: 1.0, ..Default::default() };
        let mut yard = Yard::new();
        let (plane, builder) = (yard.put("PLANE", 0, 200, true), yard.put("CON", 0, 400, true));
        let ear = ta_audio::Listener { position: [300.0, 60.0, 300.0], ..Default::default() };
        let told = |u: &Unit, was: &mut Option<Was>, reach: f32| -> Vec<SoundEvent> {
            look_at(&yard.sim, u, all, was, &ear, reach, &|_| true).map_or_else(Vec::new, |h| h.due.iter().flatten().flatten().copied().collect())
        };
        let (mut plane, mut was) = (yard.sim.unit(plane).unwrap().clone(), None);
        plane.landed = false;
        assert_eq!(told(&plane, &mut was, 500.0), [], "the first time");
        plane.landed = true;
        assert_eq!(told(&plane, &mut was, 500.0), [SoundEvent::Landing, SoundEvent::StopMove]);
        assert_eq!(told(&plane, &mut was, 500.0), [], "once");
        plane.landed = false;
        assert_eq!(told(&plane, &mut was, 50.0), [], "too far away");
        assert_eq!(told(&plane, &mut was, 500.0), [], "long in the air by the time it is near");
        plane.landed = true;
        told(&plane, &mut was, 50.0);
        plane.landed = false;
        assert_eq!(told(&plane, &mut was, 500.0), [SoundEvent::TakeOff, SoundEvent::StartMove]);
        // A builder's work, over since: its own, not that of the unit whose slot it has.
        let (builder, mut was) = (yard.sim.unit(builder).unwrap(), None);
        told(builder, &mut was, 500.0);
        let worked = |id| was.map(|w| Was { id, work: Some(Work::Build), ..w });
        assert_eq!(told(builder, &mut worked(builder.id), 500.0), [SoundEvent::BuildStop]);
        assert_eq!(told(builder, &mut worked(plane.id), 500.0), [], "another's");
    }
}
