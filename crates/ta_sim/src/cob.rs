//! COB script virtual machine.
//!
//! Every TA unit carries a compiled BOS script (`scripts/<object>.cob`) that animates its
//! pieces and answers engine queries (aim a weapon, where to fire from, where to build).
//! The engine calls named functions (`Create`, `StartMoving`, `AimPrimary(heading, pitch)`,
//! `QueryPrimary(piece)`, ...), each running as a cooperative thread that can sleep, wait for
//! animations, start other threads and kill them with signals.
//!
//! Semantics, verified against the shipped bytecode:
//! * `turn`/`move` pop the target (top of stack) then the speed; `spin` pops the speed
//!   (top) then the acceleration; speeds are per second. Turns go the short way round.
//! * Parameters are pushed by the caller; the callee's leading `create-local`s claim them
//!   instead of pushing zeros. Query functions return values through their parameters.
//! * `get` pops four arguments and then the value id.
//! * Linear values are 16.16 model units (1.0 = one map pixel); angles are 65536 per turn.
//! * Pieces keep the values as the script gives them. Our frame is the 3DO's with z
//!   negated; there, moves along x and turns about z apply negated and the rest as they are
//!   (`unit::piece_world_position` and the renderer's piece matrices; docs/FORMATS.md).

use std::collections::BTreeMap;
use std::sync::Arc;

use rustc_hash::FxHashMap;
use ta_formats::cob::{CobScript, op, operand_count};

use crate::fetch::fetch_list;
use crate::fixed::wrap_angle;

/// Instructions a single thread may execute per tick before being forcibly yielded. (TA's own scripts
/// need a few hundred. The mods' need up to 44,000: TA: Escalation's walkers find each foot's place by
/// halving a step 24 times, eight feet in a tick, and its scripts named `Detect` more. Others wait for
/// something in a loop without a sleep, as Total Mayhem has one: those use all of it, tick after tick.)
const INSTRUCTION_BUDGET: u32 = 50_000;
// Bound both sleeping threads and same-tick START_SCRIPT chains. Dead slots count until
// the run ends, so a script cannot evade the limit by spawning a child then returning.
const MAX_THREADS: usize = 256;
const RUN_INSTRUCTION_BUDGET: u32 = 100_000;
const MAX_STACK: usize = 1024;
const MAX_CALL_DEPTH: usize = 64;
pub const TICKS_PER_SECOND: i64 = 30;

/// The machine's own instruction, in no script: push the highest id a unit may have
/// (`host::value::MAX_ID`) as it is by now. One operand, the variable it is read for
/// ([`with_the_latest_id`]).
const PUSH_HIGHEST_ID: u32 = 0x1002_10FF;

/// A loaded script plus lookup tables, shared by all units of a type.
#[derive(Debug)]
pub struct CobProgram {
    pub script: CobScript,
    functions: FxHashMap<String, usize>,
    /// COB piece index → model piece index.
    pub piece_map: Vec<Option<usize>>,
    /// The code as the machine runs it, where that is not the script's own
    /// ([`with_the_latest_id`]).
    latest: Option<Vec<u32>>,
}

/// The script's code with every reading of a variable that keeps the highest id (`MAX_ID`) made to
/// read it afresh ([`PUSH_HIGHEST_ID`]). None where the script keeps none.
///
/// The mods' scripts that go through every unit ask for the highest id once, as their unit is made,
/// and go up to it from then on: 266 of TA: Escalation's 574 keep it so, its shielded towers and
/// its transports among them, 8 of Total Mayhem's. In TA it was the most units the battle could
/// ever have. Here it is as many as there are places for units so far, which grows with the battle
/// (going through thousands of places that nobody has would cost each of those scripts dear), so
/// that a script knew nobody made after its own unit: an Atlas loaded no kbot built later than
/// itself, and a tower stayed bare beside an Aegis built after it.
///
/// Such a variable is one of a function's own set once in it, to that, before it is ever read, or
/// one of the script's set to it once and never otherwise; and no jump goes past where it is set.
fn with_the_latest_id(script: &CobScript) -> Option<Vec<u32>> {
    /// How often a variable is set, how often to the highest id, and where it is read.
    #[derive(Default)]
    struct Kept {
        set: u32,
        to_the_highest: u32,
        read: Vec<usize>,
        read_first: bool,
        jumped_over: bool,
    }
    let keeps = |k: &Kept| k.set == 1 && k.to_the_highest == 1 && !k.jumped_over;
    let code = &script.code;
    // (The functions lie one after another.)
    let mut starts: Vec<usize> = script.functions.iter().map(|f| f.offset as usize).filter(|&at| at < code.len()).collect();
    starts.push(code.len());
    starts.sort_unstable();
    starts.dedup();
    let mut statics: BTreeMap<u32, Kept> = BTreeMap::new();
    let mut readings: Vec<usize> = Vec::new();
    // Every function read through: else one of the script's variables may be set out of sight.
    let mut all_read = true;
    for span in starts.windows(2) {
        let Some(at) = instructions_between(code, span[0], span[1]) else {
            all_read = false;
            continue;
        };
        let mut own: BTreeMap<u32, Kept> = BTreeMap::new();
        // The farthest any jump so far goes.
        let mut farthest = 0;
        for (k, &pc) in at.iter().enumerate() {
            if matches!(code[pc], op::JUMP | op::JUMP_IF_FALSE) {
                farthest = farthest.max(code[pc + 1] as usize);
            }
            let variables = match code[pc] {
                op::POP_LOCAL | op::PUSH_LOCAL => &mut own,
                op::POP_STATIC | op::PUSH_STATIC => &mut statics,
                _ => continue,
            };
            let kept = variables.entry(code[pc + 1]).or_default();
            if matches!(code[pc], op::POP_LOCAL | op::POP_STATIC) {
                kept.set += 1;
                kept.to_the_highest += asks_for_the_highest_id(code, &at[..k]) as u32;
                kept.jumped_over |= farthest > pc;
            } else {
                kept.read_first |= kept.set == 0;
                kept.read.push(pc);
            }
        }
        readings.extend(own.into_values().filter(|k| keeps(k) && !k.read_first).flat_map(|k| k.read));
    }
    if all_read {
        readings.extend(statics.into_values().filter(keeps).flat_map(|k| k.read));
    }
    if readings.is_empty() {
        return None;
    }
    let mut latest = code.clone();
    for pc in readings {
        latest[pc] = PUSH_HIGHEST_ID;
    }
    Some(latest)
}

/// Where the instructions of the code from `start` to `end` lie: one function's, whole. None where
/// something in it is no instruction, or it jumps out of itself.
fn instructions_between(code: &[u32], start: usize, end: usize) -> Option<Vec<usize>> {
    let mut at = Vec::new();
    let mut pc = start;
    while pc < end {
        let next = pc + 1 + operand_count(code[pc])?;
        if next > end || matches!(code[pc], op::JUMP | op::JUMP_IF_FALSE) && !(start..end).contains(&(code[pc + 1] as usize)) {
            return None;
        }
        at.push(pc);
        pc = next;
    }
    Some(at)
}

/// Whether the last of the instructions `before` ask for the highest id a unit may have
/// (`get MAX_ID`, with four arguments or none), leaving it on the stack.
fn asks_for_the_highest_id(code: &[u32], before: &[usize]) -> bool {
    let pushes = |pc: &usize| matches!(code[*pc], op::PUSH_CONSTANT | op::PUSH_LOCAL | op::PUSH_STATIC);
    let the_id = |pc: &usize| code[*pc] == op::PUSH_CONSTANT && code[*pc + 1] as i32 == crate::host::value::MAX_ID;
    match before {
        [.., id, get] if code[*get] == op::GET_UNIT_VALUE => the_id(id),
        [.., id, a, b, c, d, get] if code[*get] == op::GET => the_id(id) && [a, b, c, d].into_iter().all(pushes),
        _ => false,
    }
}

impl CobProgram {
    pub fn new(script: CobScript, model_piece_names: &[String]) -> CobProgram {
        let functions = script.functions.iter().enumerate().map(|(i, f)| (f.name.to_ascii_lowercase(), i)).collect();
        let piece_map = script
            .pieces
            .iter()
            .map(|p| model_piece_names.iter().position(|m| m.eq_ignore_ascii_case(p)))
            .collect();
        let latest = with_the_latest_id(&script);
        CobProgram { script, functions, piece_map, latest }
    }

    /// The code the machine runs.
    fn code(&self) -> &[u32] {
        self.latest.as_deref().unwrap_or(&self.script.code)
    }

    /// Whether the script takes units aboard its own (`attach-unit`), for an order or by itself.
    pub fn takes_units_on(&self) -> bool {
        let code = &self.script.code;
        let mut pc = 0;
        while pc < code.len() && code[pc] != op::ATTACH_UNIT {
            pc += 1 + operand_count(code[pc]).unwrap_or(0);
        }
        pc < code.len()
    }

    /// Whether the script loads and unloads its unit as its fire orders say: at 0 it takes aboard who
    /// stands round it, at 1 it sets them down, else it does neither (TA: Escalation's transports,
    /// whose button for the fire orders reads LOAD, UNLOAD and NO ORDERS). Told by what it does: it
    /// takes units on and lets them go, and compares the fire orders with both.
    pub fn loads_by_fire_orders(&self) -> bool {
        let code = &self.script.code;
        let (mut takes, mut lets_go, mut asks) = (false, false, [false; 2]);
        let mut pc = 0;
        while pc < code.len() {
            match code[pc..] {
                [op::PUSH_CONSTANT, port, op::GET_UNIT_VALUE, op::PUSH_CONSTANT, state @ (0 | 1), op::SET_EQUAL, ..] if port as i32 == crate::host::value::STANDING_FIRE_ORDERS => asks[state as usize] = true,
                [op::ATTACH_UNIT, ..] => takes = true,
                [op::DROP_UNIT, ..] => lets_go = true,
                _ => {}
            }
            pc += 1 + operand_count(code[pc]).unwrap_or(0);
        }
        takes && lets_go && asks == [true; 2]
    }

    /// Whether the script may set the unit value `port`: a `set` in it names it, or one works out
    /// which value it sets as it runs.
    pub fn may_set(&self, port: i32) -> bool {
        let code = &self.script.code;
        // (`set` takes the port pushed first, then the value: told where both are plain pushes.)
        let mut before: [Option<(u32, u32)>; 2] = [None, None];
        let mut pc = 0;
        while pc < code.len() {
            let Some(operands) = operand_count(code[pc]) else {
                pc += 1;
                continue;
            };
            if code[pc] == op::SET_VALUE {
                match before {
                    [Some((op::PUSH_CONSTANT, set)), Some((op::PUSH_CONSTANT | op::PUSH_LOCAL | op::PUSH_STATIC, _))] => {
                        if set as i32 == port {
                            return true;
                        }
                    }
                    _ => return true,
                }
            }
            before = [before[1], Some((code[pc], code.get(pc + 1).copied().unwrap_or(0)))];
            pc += 1 + operands;
        }
        false
    }

    /// Case-insensitive lookup. Called several times per unit per tick (aiming, building),
    /// so short names are lowered on the stack instead of in a new `String`.
    pub fn function(&self, name: &str) -> Option<usize> {
        let bytes = name.as_bytes();
        let mut buf = [0u8; 64];
        if bytes.len() <= buf.len() {
            for (d, s) in buf.iter_mut().zip(bytes) {
                *d = s.to_ascii_lowercase();
            }
            let key = std::str::from_utf8(&buf[..bytes.len()]).ok()?;
            return self.functions.get(key).copied();
        }
        self.functions.get(&name.to_ascii_lowercase()).copied()
    }
}

/// What a piece is doing along or about one of its axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    /// Linear move towards `target` at `speed` units/second.
    Move { target: i32, speed: i32 },
    /// Rotation towards `target` (shortest way) at `speed` angle units/second.
    Turn { target: i32, speed: i32 },
    /// Continuous rotation; `speed` ramps towards `target_speed` by `accel` per second.
    Spin { speed: i32, target_speed: i32, accel: i32 },
    /// Spin slowing to a stop.
    StopSpin { speed: i32, decel: i32 },
}

/// Where a script has one of its pieces, and how it shows. (What moves it is the script's:
/// `CobInstance::moving`. Most pieces stand still, and a battle's units are walked over many times a
/// tick, and copied whole each tick: they carry no room for motions they do not have.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceAnim {
    /// Translation from the rest position, 16.16 model units (x, y, z).
    pub offset: [i32; 3],
    /// Rotation about x, y, z in angle units.
    pub rotation: [i32; 3],
    pub visible: bool,
    /// Whether the piece's animated textures (lamps, glows) play: TA's `dont-cache`, until a
    /// `cache` holds them on their first frame, where a piece starts (see FORMATS.md). A metal
    /// maker's `Go` lets its glow play and its `Stop` holds it.
    pub textures_play: bool,
}

impl Default for PieceAnim {
    fn default() -> Self {
        PieceAnim { offset: [0; 3], rotation: [0; 3], visible: true, textures_play: false }
    }
}

/// The axes of a piece's motions: x, y and z moved along (`MOVES`), then turned about (`TURNS`).
const MOVES: usize = 0;
const TURNS: usize = 3;

/// A piece's motion under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moving {
    piece: u32,
    axis: u8,
    motion: Motion,
}

impl Moving {
    /// Takes the piece on by a tick. Whether it goes on moving.
    fn advance(&mut self, piece: &mut PieceAnim) -> bool {
        let axis = self.axis as usize;
        match self.motion {
            Motion::Move { target, speed } => {
                let offset = &mut piece.offset[axis - MOVES];
                let step = (speed as i64 / TICKS_PER_SECOND).max(1);
                let cur = *offset as i64;
                let t = target as i64;
                let next = if (t - cur).abs() <= step { t } else { cur + step * (t - cur).signum() };
                *offset = next as i32;
                next != t
            }
            Motion::Turn { target, speed } => {
                let rotation = &mut piece.rotation[axis - TURNS];
                let step = (speed as i64 / TICKS_PER_SECOND).max(1) as i32;
                let delta = wrap_angle(target.wrapping_sub(*rotation));
                if delta.abs() <= step {
                    *rotation = wrap_angle(target);
                    false
                } else {
                    *rotation = wrap_angle(*rotation + step * delta.signum());
                    true
                }
            }
            // Speeds are per second, but accelerations per frame (TA's 30 a second: an
            // extractor's arm reaches full speed in seconds, not minutes).
            Motion::Spin { speed, target_speed, accel } => {
                let speed = if accel == 0 {
                    target_speed
                } else {
                    let a = accel.saturating_abs();
                    if speed < target_speed { speed.saturating_add(a).min(target_speed) } else { speed.saturating_sub(a).max(target_speed) }
                };
                let rotation = &mut piece.rotation[axis - TURNS];
                *rotation = wrap_angle(rotation.wrapping_add(speed / TICKS_PER_SECOND as i32));
                self.motion = Motion::Spin { speed, target_speed, accel };
                true
            }
            Motion::StopSpin { speed, decel } => {
                let d = decel.saturating_abs();
                let speed = if speed > 0 { (speed - d).max(0) } else { (speed + d).min(0) };
                let rotation = &mut piece.rotation[axis - TURNS];
                *rotation = wrap_angle(rotation.wrapping_add(speed / TICKS_PER_SECOND as i32));
                self.motion = Motion::StopSpin { speed, decel };
                speed != 0
            }
        }
    }
}

/// Engine services a running script needs.
pub trait CobHost {
    /// Current simulation time in milliseconds.
    fn now_ms(&self) -> i64;
    /// Uniform random integer in `lo..=hi`.
    fn random(&mut self, lo: i32, hi: i32) -> i32;
    /// `get VALUE(a, b, c, d)`; `instance` gives access to piece state.
    fn get_value(&mut self, instance: &CobInstance, id: i32, args: [i32; 4]) -> i32;
    fn set_value(&mut self, id: i32, value: i32);
    fn explode(&mut self, instance: &CobInstance, piece: usize, flags: i32);
    fn emit_sfx(&mut self, instance: &CobInstance, piece: usize, kind: i32);
    fn play_sound(&mut self, _sound: i32) {}
    /// `attach-unit`: `ordered` where the script does it for an order the engine told it of
    /// (`TransportPickup`, and whatever that starts), not of its own accord.
    fn attach_unit(&mut self, _unit: i32, _piece: i32, _ordered: bool) {}
    /// `drop-unit`: `ordered` as above (`TransportDrop`).
    fn drop_unit(&mut self, _instance: &CobInstance, _unit: i32, _ordered: bool) {}
}

/// Engine-assigned label identifying why a thread was started, so results can be collected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThreadTag {
    #[default]
    None,
    /// `AimPrimary/Secondary/Tertiary` for weapon slot n.
    Aim(u16),
    /// An aim for weapon slot n the engine no longer waits for (its target changed, or it went
    /// unanswered too long): it runs on as the script lets it (the script's own `signal`
    /// ends it when the next aim starts), but its answer is dropped.
    OldAim(u16),
    /// `StartBuilding`.
    Build,
    /// `TransportPickup` / `TransportDrop`.
    Transport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wait {
    Ready,
    SleepUntil(i64),
    /// Until a piece (any the script has) stops turning or moving about an axis.
    Turn(u32, u8),
    Move(u32, u8),
}

#[derive(Clone, Debug)]
struct Frame {
    function: usize,
    return_pc: usize,
    base: usize,
    argc: usize,
    params_unclaimed: usize,
}

copied_in_place! {
#[derive(Debug)]
struct Thread {
    id: u32,
    pc: usize,
    stack: Vec<i32>,
    frames: Vec<Frame>,
    signal_mask: i32,
    wait: Wait,
    dead: bool,
    tag: ThreadTag,
    /// It works for an order, as does whatever it starts: a transport's script the engine told of one
    /// ([`ThreadTag::Transport`]).
    ordered: bool,
}
}

/// Result of a finished engine-started thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallResult {
    pub value: i32,
    /// Final values of the function's parameters (for `Query*` functions).
    pub params: Vec<i32>,
}

copied_in_place! {
/// Per-unit script state.
#[derive(Debug)]
pub struct CobInstance {
    pub program: Arc<CobProgram>,
    pub statics: Vec<i32>,
    /// Animation state indexed by COB piece.
    pub pieces: Vec<PieceAnim>,
    /// The motions under way, at most one for each axis of a piece. (Their order says nothing: each
    /// moves its own axis.)
    moving: Vec<Moving>,
    threads: Vec<Thread>,
    finished: Vec<(ThreadTag, CallResult)>,
    next_id: u32,
}
}

impl CobInstance {
    pub fn new(program: Arc<CobProgram>) -> CobInstance {
        CobInstance {
            statics: vec![0; program.script.static_var_count as usize],
            pieces: vec![PieceAnim::default(); program.script.pieces.len()],
            moving: Vec::new(),
            program,
            threads: Vec::new(),
            finished: Vec::new(),
            next_id: 1,
        }
    }

    pub fn has_function(&self, name: &str) -> bool {
        self.program.function(name).is_some()
    }

    /// Has what it holds brought near ([`crate::fetch`]).
    #[inline(always)]
    pub(crate) fn fetch_owned(&self) {
        fetch_list(&self.statics, 256);
        fetch_list(&self.pieces, 512);
        fetch_list(&self.moving, 256);
        fetch_list(&self.threads, 384);
    }

    /// A copy of its statics and pieces, without its threads, to try a function on with
    /// [`CobInstance::call`] (and a host that changes nothing: `host::TrialHost`): where the
    /// function puts the pieces, the script itself left as it is.
    pub fn trial(&self) -> CobInstance {
        CobInstance { program: self.program.clone(), statics: self.statics.clone(), pieces: self.pieces.clone(), moving: Vec::new(), threads: Vec::new(), finished: Vec::new(), next_id: 1 }
    }

    /// Starts `name(args)` as a new thread (runs on the next [`CobInstance::run`]).
    pub fn start(&mut self, name: &str, args: &[i32], tag: ThreadTag) -> bool {
        let Some(f) = self.program.function(name) else { return false };
        self.spawn(f, args.to_vec(), 0, tag, tag == ThreadTag::Transport).is_some()
    }

    fn spawn(&mut self, function: usize, args: Vec<i32>, signal_mask: i32, tag: ThreadTag, ordered: bool) -> Option<u32> {
        if self.threads.len() >= MAX_THREADS || args.len() > MAX_STACK {
            return None;
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let argc = args.len();
        let entry = self.program.script.functions[function].offset as usize;
        self.threads.push(Thread {
            id,
            pc: entry,
            stack: args,
            frames: vec![Frame { function, return_pc: usize::MAX, base: 0, argc, params_unclaimed: argc }],
            signal_mask,
            wait: Wait::Ready,
            dead: false,
            tag,
            ordered,
        });
        Some(id)
    }

    /// Runs `name(args)` immediately to completion (for queries that never block).
    /// Returns `None` if the function does not exist or the thread limit is reached; if it blocks, the thread keeps running
    /// on later ticks and its parameters as of now are returned.
    pub fn call(&mut self, host: &mut dyn CobHost, name: &str, args: &[i32]) -> Option<CallResult> {
        let f = self.program.function(name)?;
        let finished_before = self.finished.len();
        let id = self.spawn(f, args.to_vec(), 0, ThreadTag::None, false)?;
        let idx = self.threads.len() - 1;
        let mut budget = INSTRUCTION_BUDGET;
        self.run_thread(idx, host, &mut budget);
        let t = self.threads.iter().position(|t| t.id == id);
        match t {
            Some(i) if !self.threads[i].dead => {
                let th = &self.threads[i];
                let base = th.frames.first().map_or(0, |f| f.base);
                Some(CallResult { value: 0, params: th.stack[base..(base + args.len()).min(th.stack.len())].to_vec() })
            }
            pos => {
                // Prune dead threads immediately so units with no sleeping threads do not leak
                // slots until MAX_THREADS permanently bricks all scripts.
                if let Some(i) = pos {
                    self.threads.remove(i);
                }
                self.threads.retain(|t| !t.dead);
                // Only take a result pushed by this call (an abnormal abort pushes none).
                let rel = self.finished[finished_before..].iter().rposition(|(tag, _)| *tag == ThreadTag::None)?;
                Some(self.finished.remove(finished_before + rel).1)
            }
        }
    }

    /// The engine stops waiting for weapon `slot`'s aims: those still running become
    /// [`ThreadTag::OldAim`] (they run on, their answers dropped) and answers not yet taken
    /// are forgotten. The engine never kills an aim itself: a script guards some steps from
    /// its own `signal` (an unpacking Hammer sets its signal mask to 0 while it unfolds and
    /// marks itself busy), and a thread cut off there leaves the unit busy for good.
    pub fn supersede_aims(&mut self, slot: u16) {
        for t in &mut self.threads {
            if t.tag == ThreadTag::Aim(slot) {
                t.tag = ThreadTag::OldAim(slot);
            }
        }
        self.finished.retain(|(t, _)| *t != ThreadTag::Aim(slot));
    }

    pub fn is_running(&self, tag: ThreadTag) -> bool {
        self.threads.iter().any(|t| !t.dead && t.tag == tag)
    }

    /// Whether a thread that began with function `name` has not come to its end.
    pub(crate) fn runs(&self, name: &str) -> bool {
        self.program.function(name).is_some_and(|f| self.threads.iter().any(|t| !t.dead && t.frames.first().is_some_and(|frame| frame.function == f)))
    }

    pub(crate) fn waiting_for_turn(&self, tag: ThreadTag) -> bool {
        self.threads.iter().any(|thread| !thread.dead && thread.tag == tag && matches!(thread.wait, Wait::Turn(_, _)))
    }

    /// Whether the turn a thread with `tag` waits for is done this tick (the scripts run after the
    /// weapons: `Sim::run_scripts`), the thread going on then.
    pub(crate) fn turn_wait_ends(&self, tag: ThreadTag) -> bool {
        self.threads.iter().any(|thread| {
            !thread.dead && thread.tag == tag && matches!(thread.wait, Wait::Turn(piece, axis) if self.turn_ends(piece as usize, axis as usize))
        })
    }

    /// Whether a thread with `tag` has finished, its result not taken yet ([`CobInstance::take_result`]).
    pub(crate) fn has_result(&self, tag: ThreadTag) -> bool {
        self.finished.iter().any(|(t, _)| *t == tag)
    }

    /// Removes and returns the result of the most recent finished thread with `tag`.
    pub fn take_result(&mut self, tag: ThreadTag) -> Option<CallResult> {
        let pos = self.finished.iter().rposition(|(t, _)| *t == tag)?;
        let r = self.finished.remove(pos).1;
        self.finished.retain(|(t, _)| *t != tag);
        Some(r)
    }

    /// Whether any thread is alive (dead ones are dropped after every run, so running the
    /// VM with none would do nothing).
    pub fn has_threads(&self) -> bool {
        !self.threads.is_empty()
    }

    pub fn thread_count(&self) -> usize {
        self.threads.iter().filter(|t| !t.dead).count()
    }

    /// Advances piece animations by one tick.
    pub fn animate(&mut self) {
        let pieces = &mut self.pieces;
        self.moving.retain_mut(|m| pieces.get_mut(m.piece as usize).is_some_and(|piece| m.advance(piece)));
    }

    /// Where `piece`'s motion along or about `axis` ([`MOVES`], [`TURNS`]) stands in the list.
    fn place(&self, piece: usize, axis: usize) -> Option<usize> {
        self.moving.iter().position(|m| m.piece as usize == piece && m.axis as usize == axis)
    }

    fn motion(&self, piece: usize, axis: usize) -> Option<Motion> {
        self.place(piece, axis).map(|i| self.moving[i].motion)
    }

    /// Gives a piece the script has a motion of its own along or about `axis`, or none any more.
    fn set_motion(&mut self, piece: usize, axis: usize, motion: Option<Motion>) {
        match (self.place(piece, axis), motion) {
            (Some(i), Some(motion)) => self.moving[i].motion = motion,
            (Some(i), None) => {
                self.moving.swap_remove(i);
            }
            (None, Some(motion)) => self.moving.push(Moving { piece: piece as u32, axis: axis as u8, motion }),
            (None, None) => {}
        }
    }

    /// Whether `piece` is turning about `axis` (0 to 2: x, y, z).
    pub fn is_turning(&self, piece: usize, axis: usize) -> bool {
        self.place(piece, TURNS + axis).is_some()
    }

    /// Whether `piece` is moving along `axis` (0 to 2: x, y, z).
    pub fn is_moving(&self, piece: usize, axis: usize) -> bool {
        self.place(piece, MOVES + axis).is_some()
    }

    /// Whether anything of `piece` is moving or turning.
    pub fn is_animating(&self, piece: usize) -> bool {
        self.moving.iter().any(|m| m.piece as usize == piece)
    }

    /// Leaves `piece` where it is, whatever it was on its way to.
    pub fn hold_piece(&mut self, piece: usize) {
        self.moving.retain(|m| m.piece as usize != piece);
    }

    /// How fast `piece` turns to where it was told to about `axis` (0 to 2), where it does.
    pub fn turn_speed(&self, piece: usize, axis: usize) -> Option<i32> {
        match self.motion(piece, TURNS + axis)? {
            Motion::Turn { speed, .. } => Some(speed),
            _ => None,
        }
    }

    /// Whether `piece`'s turn about `axis` is done once its animation next advances (one the script
    /// does not have has none to do).
    fn turn_ends(&self, piece: usize, axis: usize) -> bool {
        let (Some(at), Some(mut m)) = (self.pieces.get(piece).copied(), self.place(piece, TURNS + axis).map(|i| self.moving[i])) else { return true };
        !m.advance(&mut { at })
    }

    /// Whether a thread would run this tick (`now` in script milliseconds): the VM host need
    /// only be set up when one would.
    pub fn any_ready(&self, now: i64) -> bool {
        self.threads.iter().any(|t| self.thread_ready(t, now))
    }

    fn thread_ready(&self, t: &Thread, now: i64) -> bool {
        !t.dead
            && match t.wait {
                Wait::Ready => true,
                Wait::SleepUntil(ms) => now >= ms,
                Wait::Turn(p, a) => !self.is_turning(p as usize, a as usize),
                Wait::Move(p, a) => !self.is_moving(p as usize, a as usize),
            }
    }

    /// Runs all threads that are ready this tick.
    pub fn run(&mut self, host: &mut dyn CobHost) {
        let now = host.now_ms();
        let mut i = 0;
        let mut budget = RUN_INSTRUCTION_BUDGET;
        // Threads started during this loop are appended and also run this tick.
        while i < self.threads.len() && budget > 0 {
            let ready = self.thread_ready(&self.threads[i], now);
            if ready {
                self.threads[i].wait = Wait::Ready;
                self.run_thread(i, host, &mut budget);
            }
            i += 1;
        }
        self.threads.retain(|t| !t.dead);
        // Keep only recent results; the engine consumes them within a tick or two.
        if self.finished.len() > 32 {
            let excess = self.finished.len() - 32;
            self.finished.drain(..excess);
        }
    }

    /// The place among its pieces of the one a script's command names, if it has it.
    fn piece(&self, piece: i32) -> Option<usize> {
        usize::try_from(piece).ok().filter(|&i| i < self.pieces.len())
    }

    fn run_thread(&mut self, idx: usize, host: &mut dyn CobHost, run_budget: &mut u32) {
        let program = self.program.clone();
        let code = program.code();
        let mut budget = INSTRUCTION_BUDGET;
        // Take the thread out so the instance (pieces, statics, other threads) stays usable.
        let mut t = std::mem::replace(
            &mut self.threads[idx],
            Thread { id: 0, pc: 0, stack: Vec::new(), frames: Vec::new(), signal_mask: 0, wait: Wait::Ready, dead: true, tag: ThreadTag::None, ordered: false },
        );

        macro_rules! pop {
            () => {
                t.stack.pop().unwrap_or(0)
            };
        }
        macro_rules! arg {
            ($n:expr) => {
                code.get(t.pc + $n).copied().unwrap_or(0) as i32
            };
        }

        loop {
            if t.dead {
                break;
            }
            if *run_budget == 0 {
                break;
            }
            if budget == 0 {
                log::warn!(
                    "COB thread in {} exceeded its instruction budget; yielding",
                    program.script.functions[t.frames[0].function].name
                );
                t.wait = Wait::SleepUntil(host.now_ms() + 1);
                break;
            }
            budget -= 1;
            *run_budget -= 1;
            let Some(&opcode) = code.get(t.pc) else {
                t.dead = true;
                break;
            };
            if t.stack.len() > MAX_STACK {
                log::warn!("COB stack overflow; killing thread");
                t.dead = true;
                break;
            }
            match opcode {
                op::MOVE | op::TURN => {
                    let (piece, axis) = (arg!(1), arg!(2));
                    let target = pop!();
                    let speed = pop!();
                    t.pc += 3;
                    if let (Some(p), Ok(a)) = (self.piece(piece), usize::try_from(axis)) && a < 3 {
                        if opcode == op::MOVE {
                            if speed == 0 {
                                self.pieces[p].offset[a] = target;
                                self.set_motion(p, MOVES + a, None);
                            } else {
                                self.set_motion(p, MOVES + a, Some(Motion::Move { target, speed: speed.saturating_abs() }));
                            }
                        } else if speed == 0 {
                            self.pieces[p].rotation[a] = wrap_angle(target);
                            self.set_motion(p, TURNS + a, None);
                        } else {
                            self.set_motion(p, TURNS + a, Some(Motion::Turn { target: wrap_angle(target), speed: speed.saturating_abs() }));
                        }
                    }
                }
                op::MOVE_NOW | op::TURN_NOW => {
                    let (piece, axis) = (arg!(1), arg!(2));
                    let target = pop!();
                    t.pc += 3;
                    if let (Some(p), Ok(a)) = (self.piece(piece), usize::try_from(axis)) && a < 3 {
                        if opcode == op::MOVE_NOW {
                            self.pieces[p].offset[a] = target;
                            self.set_motion(p, MOVES + a, None);
                        } else {
                            self.pieces[p].rotation[a] = wrap_angle(target);
                            self.set_motion(p, TURNS + a, None);
                        }
                    }
                }
                op::SPIN => {
                    let (piece, axis) = (arg!(1), arg!(2));
                    // `spin <piece> around <axis> speed <s> accelerate <a>` pushes the
                    // acceleration first: the speed is on top (radars push 0 then theirs).
                    let speed = pop!();
                    let accel = pop!();
                    // (A speed of nothing as written: `speed <0>`, pushed just before.)
                    let written_zero = speed == 0 && t.pc >= 2 && code[t.pc - 2] == op::PUSH_CONSTANT && code[t.pc - 1] == 0;
                    t.pc += 3;
                    if let (Some(p), Ok(a)) = (self.piece(piece), usize::try_from(axis)) && a < 3 {
                        let turning = self.motion(p, TURNS + a);
                        let cur = match turning {
                            Some(Motion::Spin { speed, .. } | Motion::StopSpin { speed, .. }) => speed,
                            _ => 0,
                        };
                        // `speed <0>` about an axis the piece is not turning about would change
                        // nothing; while it spins about another, that spin is what its author
                        // meant to stop: TA's radar vehicles (the Seer, the Informer) stop their
                        // dish, spinning about y, with `spin dish around z-axis speed <0>` in
                        // `Deactivate` (see FORMATS.md). A speed reckoned to 0 changes nothing.
                        let spinning = |m: &Moving| m.piece as usize == p && matches!(m.motion, Motion::Spin { speed, target_speed, .. } if speed != 0 || target_speed != 0);
                        let still = matches!(turning, None | Some(Motion::Spin { speed: 0, target_speed: 0, .. }));
                        if written_zero && still && self.moving.iter().any(spinning) {
                            for m in self.moving.iter_mut().filter(|m| m.piece as usize == p) {
                                if let Motion::Spin { speed, .. } = m.motion {
                                    m.motion = Motion::Spin { speed, target_speed: 0, accel };
                                }
                            }
                        } else {
                            self.set_motion(p, TURNS + a, Some(Motion::Spin { speed: cur, target_speed: speed, accel }));
                        }
                    }
                }
                op::STOP_SPIN => {
                    let (piece, axis) = (arg!(1), arg!(2));
                    let decel = pop!();
                    t.pc += 3;
                    if let (Some(p), Ok(a)) = (self.piece(piece), usize::try_from(axis)) && a < 3 && let Some(Motion::Spin { speed, .. }) = self.motion(p, TURNS + a) {
                        self.set_motion(p, TURNS + a, (decel != 0).then_some(Motion::StopSpin { speed, decel }));
                    }
                }
                op::SHOW | op::HIDE => {
                    let piece = arg!(1);
                    t.pc += 2;
                    if let Some(p) = self.piece(piece) {
                        self.pieces[p].visible = opcode == op::SHOW;
                    }
                }
                op::CACHE | op::DONT_CACHE => {
                    let piece = arg!(1);
                    t.pc += 2;
                    if let Some(p) = self.piece(piece) {
                        self.pieces[p].textures_play = opcode == op::DONT_CACHE;
                    }
                }
                // (TA drew a `dont-shade` piece unlit; Reborn's lights and glows shine by their
                // textures instead.)
                op::SHADE | op::DONT_SHADE => t.pc += 2,
                op::EMIT_SFX => {
                    let piece = arg!(1);
                    let kind = pop!();
                    t.pc += 2;
                    if piece >= 0 {
                        host.emit_sfx(self, piece as usize, kind);
                    }
                }
                op::EXPLODE => {
                    let piece = arg!(1);
                    let flags = pop!();
                    t.pc += 2;
                    if piece >= 0 {
                        host.explode(self, piece as usize, flags);
                    }
                }
                op::WAIT_TURN | op::WAIT_MOVE => {
                    let (piece, axis) = (arg!(1), arg!(2));
                    t.pc += 3;
                    let busy = u32::try_from(piece).ok().filter(|&p| {
                        let (p, a) = (p as usize, axis.clamp(0, 2) as usize);
                        if opcode == op::WAIT_TURN { self.is_turning(p, a) } else { self.is_moving(p, a) }
                    });
                    if let Some(piece) = busy {
                        let axis = axis.clamp(0, 2) as u8;
                        t.wait = if opcode == op::WAIT_TURN { Wait::Turn(piece, axis) } else { Wait::Move(piece, axis) };
                        break;
                    }
                }
                op::SLEEP => {
                    let ms = pop!().max(0) as i64;
                    t.pc += 1;
                    t.wait = Wait::SleepUntil(host.now_ms() + ms.max(1));
                    break;
                }
                op::PUSH_CONSTANT => {
                    t.stack.push(arg!(1));
                    t.pc += 2;
                }
                op::PUSH_LOCAL => {
                    let base = t.frames.last().map_or(0, |f| f.base);
                    let v = t.stack.get(base + arg!(1).max(0) as usize).copied().unwrap_or(0);
                    t.stack.push(v);
                    t.pc += 2;
                }
                op::PUSH_STATIC => {
                    let v = self.statics.get(arg!(1).max(0) as usize).copied().unwrap_or(0);
                    t.stack.push(v);
                    t.pc += 2;
                }
                PUSH_HIGHEST_ID => {
                    let v = host.get_value(self, crate::host::value::MAX_ID, [0; 4]);
                    t.stack.push(v);
                    t.pc += 2;
                }
                op::CREATE_LOCAL => {
                    if let Some(f) = t.frames.last_mut() {
                        if f.params_unclaimed > 0 {
                            f.params_unclaimed -= 1;
                        } else {
                            t.stack.push(0);
                        }
                    }
                    t.pc += 1;
                }
                op::POP_LOCAL => {
                    let v = pop!();
                    let base = t.frames.last().map_or(0, |f| f.base);
                    let slot = base + arg!(1).max(0) as usize;
                    if slot < t.stack.len() {
                        t.stack[slot] = v;
                    }
                    t.pc += 2;
                }
                op::POP_STATIC => {
                    let v = pop!();
                    if let Some(s) = self.statics.get_mut(arg!(1).max(0) as usize) {
                        *s = v;
                    }
                    t.pc += 2;
                }
                op::POP_STACK => {
                    pop!();
                    t.pc += 1;
                }
                op::ADD | op::SUB | op::MUL | op::DIV | op::BITWISE_AND | op::BITWISE_OR | op::BITWISE_XOR => {
                    let b = pop!();
                    let a = pop!();
                    t.stack.push(match opcode {
                        op::ADD => a.wrapping_add(b),
                        op::SUB => a.wrapping_sub(b),
                        op::MUL => a.wrapping_mul(b),
                        op::DIV => {
                            if b == 0 {
                                0
                            } else {
                                a.wrapping_div(b)
                            }
                        }
                        op::BITWISE_AND => a & b,
                        op::BITWISE_OR => a | b,
                        _ => a ^ b,
                    });
                    t.pc += 1;
                }
                op::BITWISE_NOT => {
                    let a = pop!();
                    t.stack.push(!a);
                    t.pc += 1;
                }
                op::RAND => {
                    let hi = pop!();
                    let lo = pop!();
                    let v = if hi < lo { lo } else { host.random(lo, hi) };
                    t.stack.push(v);
                    t.pc += 1;
                }
                op::GET_UNIT_VALUE => {
                    let id = pop!();
                    let v = host.get_value(self, id, [0; 4]);
                    t.stack.push(v);
                    t.pc += 1;
                }
                op::GET => {
                    let a4 = pop!();
                    let a3 = pop!();
                    let a2 = pop!();
                    let a1 = pop!();
                    let id = pop!();
                    let v = host.get_value(self, id, [a1, a2, a3, a4]);
                    t.stack.push(v);
                    t.pc += 1;
                }
                op::SET_LESS
                | op::SET_LESS_OR_EQUAL
                | op::SET_GREATER
                | op::SET_GREATER_OR_EQUAL
                | op::SET_EQUAL
                | op::SET_NOT_EQUAL
                | op::LOGICAL_AND
                | op::LOGICAL_OR
                | op::LOGICAL_XOR => {
                    let b = pop!();
                    let a = pop!();
                    let r = match opcode {
                        op::SET_LESS => a < b,
                        op::SET_LESS_OR_EQUAL => a <= b,
                        op::SET_GREATER => a > b,
                        op::SET_GREATER_OR_EQUAL => a >= b,
                        op::SET_EQUAL => a == b,
                        op::SET_NOT_EQUAL => a != b,
                        op::LOGICAL_AND => a != 0 && b != 0,
                        op::LOGICAL_OR => a != 0 || b != 0,
                        _ => (a != 0) != (b != 0),
                    };
                    t.stack.push(r as i32);
                    t.pc += 1;
                }
                op::LOGICAL_NOT => {
                    let a = pop!();
                    t.stack.push((a == 0) as i32);
                    t.pc += 1;
                }
                op::START_SCRIPT => {
                    let (func, argc) = (arg!(1), arg!(2).clamp(0, 64) as usize);
                    t.pc += 3;
                    let split = t.stack.len().saturating_sub(argc);
                    let args = t.stack.split_off(split);
                    if let Ok(f) = usize::try_from(func) && f < program.script.functions.len() {
                        self.spawn(f, args, t.signal_mask, ThreadTag::None, t.ordered);
                    }
                }
                op::CALL_SCRIPT => {
                    let (func, argc) = (arg!(1), arg!(2).clamp(0, 64) as usize);
                    let return_pc = t.pc + 3;
                    match usize::try_from(func).ok().filter(|&f| f < program.script.functions.len()) {
                        Some(f) if t.frames.len() < MAX_CALL_DEPTH => {
                            let base = t.stack.len().saturating_sub(argc);
                            t.frames.push(Frame { function: f, return_pc, base, argc, params_unclaimed: argc });
                            t.pc = program.script.functions[f].offset as usize;
                        }
                        _ => {
                            let keep = t.stack.len().saturating_sub(argc);
                            t.stack.truncate(keep);
                            t.pc = return_pc;
                        }
                    }
                }
                op::JUMP => t.pc = arg!(1).max(0) as usize,
                op::JUMP_IF_FALSE => {
                    let v = pop!();
                    t.pc = if v == 0 { arg!(1).max(0) as usize } else { t.pc + 2 };
                }
                op::RETURN => {
                    let value = pop!();
                    let frame = t.frames.pop().expect("thread always has a frame");
                    if t.frames.is_empty() {
                        // (No one waits for an aim the engine gave up on.)
                        if !matches!(t.tag, ThreadTag::OldAim(_)) {
                            let end = (frame.base + frame.argc).min(t.stack.len());
                            let params = t.stack[frame.base.min(end)..end].to_vec();
                            self.finished.push((t.tag, CallResult { value, params }));
                        }
                        t.dead = true;
                        break;
                    }
                    t.stack.truncate(frame.base);
                    t.pc = frame.return_pc;
                }
                op::SIGNAL => {
                    let mask = pop!();
                    t.pc += 1;
                    for other in &mut self.threads {
                        if other.signal_mask & mask != 0 {
                            other.dead = true;
                        }
                    }
                }
                op::SET_SIGNAL_MASK => {
                    t.signal_mask = pop!();
                    t.pc += 1;
                }
                op::PLAY_SOUND => {
                    let sound = arg!(1);
                    t.pc += 2;
                    host.play_sound(sound);
                }
                op::SET_VALUE => {
                    let value = pop!();
                    let id = pop!();
                    host.set_value(id, value);
                    t.pc += 1;
                }
                op::ATTACH_UNIT => {
                    let _c = pop!();
                    let piece = pop!();
                    let unit = pop!();
                    host.attach_unit(unit, piece, t.ordered);
                    t.pc += 1;
                }
                op::DROP_UNIT => {
                    let unit = pop!();
                    host.drop_unit(self, unit, t.ordered);
                    t.pc += 1;
                }
                other => {
                    log::warn!("unknown COB opcode {other:#010x} at {}; killing thread", t.pc);
                    t.dead = true;
                    break;
                }
            }
        }
        self.threads[idx] = t;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_formats::cob::CobFunction;

    struct TestHost {
        now: i64,
        values: Vec<(i32, i32)>,
    }

    impl CobHost for TestHost {
        fn now_ms(&self) -> i64 {
            self.now
        }
        fn random(&mut self, lo: i32, _hi: i32) -> i32 {
            lo
        }
        fn get_value(&mut self, _i: &CobInstance, id: i32, args: [i32; 4]) -> i32 {
            id * 100 + args[0]
        }
        fn set_value(&mut self, id: i32, value: i32) {
            self.values.push((id, value));
        }
        fn explode(&mut self, _i: &CobInstance, _p: usize, _f: i32) {}
        fn emit_sfx(&mut self, _i: &CobInstance, _p: usize, _k: i32) {}
    }

    fn program(functions: &[(&str, Vec<u32>)]) -> Arc<CobProgram> {
        let mut code = Vec::new();
        let mut funcs = Vec::new();
        for (name, body) in functions {
            funcs.push(CobFunction { name: name.to_string(), offset: code.len() as u32 });
            code.extend_from_slice(body);
        }
        let script = CobScript { functions: funcs, pieces: vec!["base".into(), "turret".into()], code, static_var_count: 2, sounds: Vec::new() };
        Arc::new(CobProgram::new(script, &["base".into(), "turret".into()]))
    }

    /// Which unit values a script may set is read from its code: those its `set`s name, any at all where
    /// one works out which.
    #[test]
    fn a_script_tells_which_values_it_may_set() {
        use crate::host::value::{ACTIVATION, BUSY};
        use ta_formats::cob::op;
        let sets = |body: Vec<u32>| {
            let p = program(&[("Create", body)]);
            (p.may_set(ACTIVATION), p.may_set(BUSY))
        };
        assert_eq!(sets(vec![op::PUSH_CONSTANT, ACTIVATION as u32, op::RETURN]), (false, false));
        assert_eq!(sets(vec![op::PUSH_CONSTANT, BUSY as u32, op::PUSH_CONSTANT, ACTIVATION as u32, op::SET_VALUE]), (false, true), "the value set is not the one named");
        assert_eq!(sets(vec![op::PUSH_CONSTANT, ACTIVATION as u32, op::PUSH_LOCAL, 0, op::SET_VALUE]), (true, false));
        assert_eq!(sets(vec![op::PUSH_LOCAL, 0, op::PUSH_CONSTANT, 1, op::SET_VALUE]), (true, true), "worked out as it runs");
    }

    /// A script that loads and unloads as its unit's fire orders say is told by what stands in it: it takes
    /// units on, lets them go, and compares the fire orders with 0 and with 1.
    #[test]
    fn a_script_tells_whether_it_loads_by_its_fire_orders() {
        use crate::host::value::{ACTIVATION, STANDING_FIRE_ORDERS};
        let is = |port: i32, state: u32| [op::PUSH_CONSTANT, port as u32, op::GET_UNIT_VALUE, op::PUSH_CONSTANT, state, op::SET_EQUAL];
        let (load, unload) = (is(STANDING_FIRE_ORDERS, 0), is(STANDING_FIRE_ORDERS, 1));
        let takes = [op::PUSH_CONSTANT, 2, op::PUSH_CONSTANT, u32::MAX, op::PUSH_CONSTANT, 0, op::ATTACH_UNIT];
        let lets_go = [op::PUSH_CONSTANT, 2, op::DROP_UNIT];
        let told = |parts: &[&[u32]]| {
            let p = program(&[("Track", parts.concat())]);
            (p.takes_units_on(), p.loads_by_fire_orders())
        };
        assert_eq!(told(&[&load, &takes, &unload, &lets_go]), (true, true));
        assert_eq!(told(&[&load, &takes, &unload]), (true, false), "it never lets go");
        assert_eq!(told(&[&load, &unload, &lets_go]), (false, false), "it takes nobody on");
        assert_eq!(told(&[&load, &takes, &lets_go]), (true, false), "it asks for the one alone");
        assert_eq!(told(&[&unload, &is(STANDING_FIRE_ORDERS, 2), &takes, &lets_go]), (true, false));
        assert_eq!(told(&[&is(ACTIVATION, 0), &is(ACTIVATION, 1), &takes, &lets_go]), (true, false), "another value");
    }

    /// A battle that grows: the highest id a unit may have, and what a script says it knows of it.
    struct Growing {
        now: i64,
        highest: i32,
        told: Vec<i32>,
    }

    impl CobHost for Growing {
        fn now_ms(&self) -> i64 {
            self.now
        }
        fn random(&mut self, lo: i32, _hi: i32) -> i32 {
            lo
        }
        fn get_value(&mut self, _i: &CobInstance, id: i32, _args: [i32; 4]) -> i32 {
            if id == crate::host::value::MAX_ID { self.highest } else { 0 }
        }
        fn set_value(&mut self, _id: i32, value: i32) {
            self.told.push(value);
        }
        fn explode(&mut self, _i: &CobInstance, _p: usize, _f: i32) {}
        fn emit_sfx(&mut self, _i: &CobInstance, _p: usize, _k: i32) {}
    }

    /// The highest id a unit may have, kept in a variable once and for all, is read as it is by now:
    /// TA's was the most units a battle could ever have. A variable the script sets otherwise too, reads
    /// before it is set, or may pass the setting of, is the script's own business.
    #[test]
    fn a_highest_id_kept_for_good_is_the_latest() {
        use crate::host::value::MAX_ID;
        use ta_formats::cob::{Assembler, Function};
        /// What function `Look` tells, the battle growing from 5 to 9 while it sleeps: `write` is given
        /// it, `Create` (which runs first), a variable of `Look`'s own and one of the script's.
        fn told(write: impl FnOnce(&mut Function, &mut Function, u32, u32)) -> Vec<i32> {
            let mut s = Assembler::new(vec!["base".into()]);
            let var = s.static_var();
            let (mut look, mut create) = (Function::new(0), Function::new(0));
            let own = look.local();
            write(&mut look, &mut create, own, var);
            look.ret(0);
            create.ret(0);
            s.define("Create", create);
            s.define("Look", look);
            let mut script = CobInstance::new(Arc::new(CobProgram::new(s.finish(), &["base".into()])));
            let mut host = Growing { now: 0, highest: 5, told: Vec::new() };
            script.start("Create", &[], ThreadTag::None);
            script.run(&mut host);
            script.start("Look", &[], ThreadTag::None);
            assert!(script.runs("Look") && !script.runs("Create"));
            script.run(&mut host);
            (host.now, host.highest) = (1000, 9);
            script.run(&mut host);
            assert!(!script.runs("Look"), "at its end");
            host.told
        }
        fn ask(f: &mut Function) -> &mut Function {
            f.push(MAX_ID).op(op::GET_UNIT_VALUE)
        }
        fn tell(f: &mut Function, own: u32) {
            f.push(1).push_local(own).op(op::SET_VALUE);
        }
        fn rest(f: &mut Function) {
            f.push(500).op(op::SLEEP);
        }
        let kept = told(|look, _, own, _| {
            ask(look).pop_local(own);
            tell(look, own);
            rest(look);
            tell(look, own);
        });
        assert_eq!(kept, [5, 9], "in a variable of the function's own");
        let kept = told(|look, _, own, _| {
            look.push(MAX_ID).push(0).push(0).push(0).push(0).op(op::GET).pop_local(own);
            rest(look);
            tell(look, own);
        });
        assert_eq!(kept, [9], "asked with the four arguments");
        let kept = told(|look, create, _, var| {
            ask(create).pop_static(var);
            look.push(1).push_static(var).op(op::SET_VALUE);
            rest(look);
            look.push(1).push_static(var).op(op::SET_VALUE);
        });
        assert_eq!(kept, [5, 9], "in one of the script's");

        let set_twice = told(|look, _, own, _| {
            ask(look).pop_local(own);
            rest(look);
            tell(look, own);
            look.push(3).pop_local(own);
            tell(look, own);
        });
        assert_eq!(set_twice, [5, 3]);
        let set_twice = told(|look, create, _, var| {
            ask(create).pop_static(var);
            rest(look);
            look.push(1).push_static(var).op(op::SET_VALUE).push(3).pop_static(var).push(1).push_static(var).op(op::SET_VALUE);
        });
        assert_eq!(set_twice, [5, 3], "the script's own");
        let read_before = told(|look, _, own, _| {
            tell(look, own);
            ask(look).pop_local(own);
            rest(look);
            tell(look, own);
        });
        assert_eq!(read_before, [0, 5]);
        let passed_by = told(|look, _, own, _| {
            let on = look.label();
            look.push(0).jump_if_false(on);
            ask(look).pop_local(own);
            look.mark(on);
            rest(look);
            tell(look, own);
        });
        assert_eq!(passed_by, [0]);
        let another = told(|look, _, own, _| {
            look.push(MAX_ID - 1).op(op::GET_UNIT_VALUE).pop_local(own);
            rest(look);
            tell(look, own);
        });
        assert_eq!(another, [0], "another value than the highest id");
    }

    #[test]
    fn a_spin_to_nothing_about_another_axis_stops_the_spin() {
        // The Seer's: `Activate` spins the dish about y, `Deactivate` "stops" it about z.
        let p = program(&[
            ("Activate", vec![op::PUSH_CONSTANT, 0, op::PUSH_CONSTANT, 18204, op::SPIN, 1, 1, op::PUSH_CONSTANT, 0, op::RETURN]),
            ("Deactivate", vec![op::PUSH_CONSTANT, 0, op::PUSH_CONSTANT, 0, op::SPIN, 1, 2, op::PUSH_CONSTANT, 0, op::RETURN]),
            // A spin about a second axis, with a speed, turns about both.
            ("Tumble", vec![op::PUSH_CONSTANT, 0, op::PUSH_CONSTANT, 9102, op::SPIN, 1, 0, op::PUSH_CONSTANT, 0, op::RETURN]),
            // A speed reckoned to nothing (a static at 0) about the idle axis changes nothing.
            ("Reckoned", vec![op::PUSH_CONSTANT, 0, op::PUSH_STATIC, 0, op::SPIN, 1, 2, op::PUSH_CONSTANT, 0, op::RETURN]),
        ]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        let turned = |inst: &mut CobInstance, host: &mut TestHost| {
            let before = inst.pieces[1].rotation;
            for _ in 0..10 {
                inst.run(host);
                inst.animate();
            }
            let after = inst.pieces[1].rotation;
            [0, 1, 2].map(|a| before[a] != after[a])
        };
        inst.start("Activate", &[], ThreadTag::None);
        assert_eq!(turned(&mut inst, &mut host), [false, true, false]);
        inst.start("Reckoned", &[], ThreadTag::None);
        assert_eq!(turned(&mut inst, &mut host), [false, true, false], "a reckoned 0 changes nothing");
        inst.start("Tumble", &[], ThreadTag::None);
        assert_eq!(turned(&mut inst, &mut host), [true, true, false], "spins about two axes at once stand");
        inst.start("Deactivate", &[], ThreadTag::None);
        assert_eq!(turned(&mut inst, &mut host), [false; 3], "the dish comes to rest");
        inst.start("Activate", &[], ThreadTag::None);
        assert_eq!(turned(&mut inst, &mut host), [false, true, false], "and spins again");
    }

    /// The motions under way are kept, one for each axis of a piece, and no others: one told again takes
    /// the place of the old, one done is gone, and a piece let be stays where it is.
    #[test]
    fn the_motions_under_way_are_kept_and_no_others() {
        let told = |what: u32, piece: u32, axis: u32, speed: u32, target: u32| vec![op::PUSH_CONSTANT, speed, op::PUSH_CONSTANT, target, what, piece, axis];
        let end = vec![op::PUSH_CONSTANT, 0, op::RETURN];
        let p = program(&[
            // The turret lifted in three ticks and turned in four, its base spinning; then a flag set.
            ("Go", [told(op::MOVE, 1, 1, 30_000, 3000), told(op::TURN, 1, 1, 60_000, 8000), told(op::SPIN, 0, 2, 0, 3000), vec![op::WAIT_TURN, 1, 1, op::PUSH_CONSTANT, 1, op::POP_STATIC, 0], end.clone()].concat()),
            ("Back", [told(op::TURN, 1, 1, 30_000, 0), end.clone()].concat()),
            ("Now", [vec![op::PUSH_CONSTANT, 500, op::MOVE_NOW, 1, 1], end].concat()),
        ]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        assert!(inst.start("Go", &[], ThreadTag::Aim(0)));
        inst.run(&mut host);
        assert_eq!(inst.moving.len(), 3);
        assert!(inst.is_moving(1, 1) && inst.is_turning(1, 1) && inst.is_turning(0, 2));
        assert!(!inst.is_moving(0, 2) && !inst.is_turning(1, 2) && !inst.is_moving(1, 0), "each axis its own");
        assert_eq!((inst.turn_speed(1, 1), inst.turn_speed(0, 2)), (Some(60_000), None), "a spin goes nowhere");
        for tick in 1..=4 {
            assert_eq!(inst.turn_wait_ends(ThreadTag::Aim(0)), tick == 4, "tick {tick}");
            inst.animate();
            assert_eq!((inst.pieces[1].offset[1], inst.pieces[1].rotation[1]), (1000 * tick.min(3), 2000 * tick));
            assert_eq!((inst.is_moving(1, 1), inst.is_turning(1, 1)), (tick < 3, tick < 4), "tick {tick}");
        }
        assert_eq!((inst.moving.len(), inst.is_animating(1), inst.is_animating(0)), (1, false, true), "the spin alone goes on");
        inst.run(&mut host);
        assert_eq!(inst.statics[0], 1, "the turn waited for is done");

        // Turned back, and sent on again half way there: the new turn in place of the old.
        inst.start("Back", &[], ThreadTag::None);
        inst.run(&mut host);
        inst.animate();
        assert_eq!(inst.pieces[1].rotation[1], 7000);
        inst.start("Go", &[], ThreadTag::None);
        inst.run(&mut host);
        assert_eq!((inst.moving.len(), inst.turn_speed(1, 1)), (3, Some(60_000)));
        // A piece put somewhere at once leaves what it was on its way to; one let be, everything.
        inst.start("Now", &[], ThreadTag::None);
        inst.run(&mut host);
        assert!(!inst.is_moving(1, 1) && inst.is_turning(1, 1));
        assert_eq!(inst.pieces[1].offset[1], 500);
        inst.hold_piece(1);
        inst.animate();
        assert_eq!((inst.moving.len(), inst.pieces[1].rotation[1], inst.pieces[1].offset[1]), (1, 7000, 500));
    }

    #[test]
    fn dont_cache_plays_a_pieces_textures_and_cache_holds_them() {
        // A metal maker's way: `Go` lets the glow play, `Stop` holds it; neither moves a piece.
        let p = program(&[
            ("Go", vec![op::DONT_CACHE, 1, op::PUSH_CONSTANT, 0, op::RETURN]),
            ("Stop", vec![op::CACHE, 1, op::PUSH_CONSTANT, 0, op::RETURN]),
            ("Stray", vec![op::DONT_CACHE, 7, op::CACHE, u32::MAX, op::PUSH_CONSTANT, 0, op::RETURN]),
        ]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        assert!(inst.pieces.iter().all(|p| !p.textures_play), "TA held a piece's textures until told");
        inst.start("Go", &[], ThreadTag::None);
        inst.run(&mut host);
        assert!(inst.pieces[1].textures_play && !inst.pieces[0].textures_play);
        assert!((0..inst.pieces.len()).all(|p| !inst.is_animating(p)), "nothing moves for it");
        inst.start("Stop", &[], ThreadTag::None);
        inst.run(&mut host);
        assert!(!inst.pieces[1].textures_play);
        // Pieces the script does not have are passed over.
        inst.start("Stray", &[], ThreadTag::None);
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 0);
        assert!(inst.pieces.iter().all(|p| !p.textures_play));
    }

    #[test]
    fn recursive_start_script_cannot_run_forever_in_one_tick() {
        let p = program(&[("Fork", vec![op::START_SCRIPT, 0, 0, op::PUSH_CONSTANT, 0, op::RETURN])]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        assert!(inst.start("Fork", &[], ThreadTag::None));
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 0, "the spawn chain stops at the per-run thread limit");
        assert!(inst.start("Fork", &[], ThreadTag::None), "the next run can reuse finished slots");
    }

    #[test]
    fn sleeping_threads_and_synchronous_calls_share_the_thread_limit() {
        let p = program(&[("Sleep", vec![op::PUSH_CONSTANT, 100, op::SLEEP, op::PUSH_CONSTANT, 0, op::RETURN])]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        for _ in 0..MAX_THREADS {
            assert!(inst.start("Sleep", &[], ThreadTag::None));
        }
        assert!(!inst.start("Sleep", &[], ThreadTag::None));
        assert!(inst.call(&mut host, "Sleep", &[]).is_none());
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), MAX_THREADS);
        host.now = 100;
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 0);
        assert!(inst.call(&mut host, "Sleep", &[]).is_some());
    }

    /// What TA: Escalation's scripts work out in one tick (some 44,000 instructions at most) they work
    /// out in one tick: a walker's feet are not placed half a stride late.
    #[test]
    fn a_long_search_ends_in_its_tick() {
        // Search() { i = 6000; while (i) { i = i - 1; } } : seven instructions a turn.
        let code = vec![
            op::CREATE_LOCAL, op::PUSH_CONSTANT, 6000, op::POP_LOCAL, 0,
            op::PUSH_LOCAL, 0, op::JUMP_IF_FALSE, 18, op::PUSH_LOCAL, 0, op::PUSH_CONSTANT, 1, op::SUB, op::POP_LOCAL, 0, op::JUMP, 5,
            op::PUSH_CONSTANT, 0, op::RETURN,
        ];
        let mut inst = CobInstance::new(program(&[("Search", code)]));
        let mut host = TestHost { now: 0, values: vec![] };
        assert!(inst.start("Search", &[], ThreadTag::None));
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 0, "42,000 instructions and it is through");
    }

    #[test]
    fn instruction_budget_is_shared_across_threads() {
        let p = program(&[("Loop", vec![op::JUMP, 0])]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        for _ in 0..10 {
            assert!(inst.start("Loop", &[], ThreadTag::None));
        }
        inst.run(&mut host);
        assert!(inst.threads.iter().any(|t| matches!(t.wait, Wait::Ready)), "the run stops before every thread spends a full budget");
        assert_eq!(inst.thread_count(), 10);
    }

    /// A piece's turn about the y axis over one more tick.
    fn spin_step(inst: &mut CobInstance) -> i32 {
        let before = inst.pieces[1].rotation[1];
        inst.animate();
        wrap_angle(inst.pieces[1].rotation[1].wrapping_sub(before))
    }

    #[test]
    fn spins_take_the_speed_from_the_top_and_speed_up_by_the_frame() {
        // Go() { spin turret around y-axis speed <60> accelerate <1>; }: the acceleration is
        // pushed first, the speed last.
        let p = program(&[("Go", vec![op::PUSH_CONSTANT, 182, op::PUSH_CONSTANT, 10920, op::SPIN, 1, 1, op::PUSH_CONSTANT, 0, op::RETURN])]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        inst.start("Go", &[], ThreadTag::None);
        inst.run(&mut host);
        // 182 faster every frame: 10920 a second (364 a tick) after 60 frames.
        let first = spin_step(&mut inst);
        assert!((1..=10).contains(&first), "starts slow ({first})");
        for _ in 0..70 {
            spin_step(&mut inst);
        }
        assert_eq!(spin_step(&mut inst), 364);

        // Without an acceleration, at full speed at once (radar dishes).
        let p = program(&[("Go", vec![op::PUSH_CONSTANT, 0, op::PUSH_CONSTANT, 10920, op::SPIN, 1, 1, op::PUSH_CONSTANT, 0, op::RETURN])]);
        let mut inst = CobInstance::new(p);
        inst.start("Go", &[], ThreadTag::None);
        inst.run(&mut host);
        assert_eq!(spin_step(&mut inst), 364);
    }

    #[test]
    fn query_returns_through_parameters() {
        // QueryPrimary(piece) { piece = 1; }  → create-local; push 1; pop-local 0; push 0; return
        let p = program(&[("QueryPrimary", vec![op::CREATE_LOCAL, op::PUSH_CONSTANT, 1, op::POP_LOCAL, 0, op::PUSH_CONSTANT, 0, op::RETURN])]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        let r = inst.call(&mut host, "QueryPrimary", &[0]).unwrap();
        assert_eq!(r.params, vec![1]);
    }

    #[test]
    fn turn_waits_and_completes() {
        // Aim(heading) { turn turret to y-axis heading speed <90>; wait-for-turn; return 1; }
        let p = program(&[(
            "AimPrimary",
            vec![
                op::CREATE_LOCAL,
                op::PUSH_CONSTANT,
                16384, // speed: 90°/s
                op::PUSH_LOCAL,
                0, // target
                op::TURN,
                1,
                1,
                op::WAIT_TURN,
                1,
                1,
                op::PUSH_CONSTANT,
                1,
                op::RETURN,
            ],
        )]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        inst.start("AimPrimary", &[8192], ThreadTag::Aim(0)); // 45°
        let mut ticks = 0;
        loop {
            inst.animate();
            inst.run(&mut host);
            host.now += 33;
            ticks += 1;
            if let Some(r) = inst.take_result(ThreadTag::Aim(0)) {
                assert_eq!(r.value, 1);
                break;
            }
            assert!(ticks < 100, "aim never finished");
        }
        // 45° at 90°/s ≈ 0.5 s ≈ 15 ticks.
        assert!((14..=17).contains(&ticks), "took {ticks} ticks");
        assert_eq!(inst.pieces[1].rotation[1], 8192);
    }

    #[test]
    fn signals_kill_masked_threads_and_sleep_works() {
        // Loop() { set-signal-mask 2; while(1) { sleep 100; } }  Kill() { signal 2; }
        let p = program(&[
            (
                "Loop",
                vec![op::PUSH_CONSTANT, 2, op::SET_SIGNAL_MASK, op::PUSH_CONSTANT, 100, op::SLEEP, op::JUMP, 3],
            ),
            ("Kill", vec![op::PUSH_CONSTANT, 2, op::SIGNAL, op::PUSH_CONSTANT, 0, op::RETURN]),
        ]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        inst.start("Loop", &[], ThreadTag::None);
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 1);
        host.now = 500;
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 1);
        inst.start("Kill", &[], ThreadTag::None);
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 0);
    }

    #[test]
    fn a_superseded_aim_runs_on_unanswered_until_the_scripts_own_signal_ends_it() {
        // AimPrimary() { signal 4; set-signal-mask 4; static0 = static0 + 1;
        //   set-signal-mask 0; sleep 100; set-signal-mask 4;   (a step guarded from signals)
        //   sleep 100; return static0; }
        let aim = vec![
            op::PUSH_CONSTANT,
            4,
            op::SIGNAL,
            op::PUSH_CONSTANT,
            4,
            op::SET_SIGNAL_MASK,
            op::PUSH_STATIC,
            0,
            op::PUSH_CONSTANT,
            1,
            op::ADD,
            op::POP_STATIC,
            0,
            op::PUSH_CONSTANT,
            0,
            op::SET_SIGNAL_MASK,
            op::PUSH_CONSTANT,
            100,
            op::SLEEP,
            op::PUSH_CONSTANT,
            4,
            op::SET_SIGNAL_MASK,
            op::PUSH_CONSTANT,
            100,
            op::SLEEP,
            op::PUSH_STATIC,
            0,
            op::RETURN,
        ];
        let mut inst = CobInstance::new(program(&[("AimPrimary", aim)]));
        let mut host = TestHost { now: 0, values: vec![] };
        inst.start("AimPrimary", &[], ThreadTag::Aim(0));
        inst.run(&mut host);
        // A newer aim while the first is in its guarded step: the engine kills nothing, the
        // new aim's signal passes the guarded thread by.
        inst.supersede_aims(0);
        assert!(inst.is_running(ThreadTag::OldAim(0)) && !inst.is_running(ThreadTag::Aim(0)));
        inst.start("AimPrimary", &[], ThreadTag::Aim(0));
        host.now = 50;
        inst.run(&mut host);
        assert_eq!(inst.thread_count(), 2, "the guarded step is never cut short");
        // Out of it, the old aim is ended by the next signal; only the newest answers.
        host.now = 150;
        inst.run(&mut host);
        inst.supersede_aims(0);
        inst.start("AimPrimary", &[], ThreadTag::Aim(0));
        for now in [200, 300, 400, 500, 600] {
            host.now = now;
            inst.run(&mut host);
        }
        assert_eq!(inst.thread_count(), 0);
        let answer = inst.take_result(ThreadTag::Aim(0)).expect("the newest aim answers");
        assert_eq!(answer.value, 3, "three aims started");
        assert!(inst.take_result(ThreadTag::Aim(0)).is_none() && inst.take_result(ThreadTag::OldAim(0)).is_none(), "older aims' answers are dropped");
    }

    #[test]
    fn get_pops_four_args_then_id() {
        // push 7; push 5; push 0; push 0; push 0; get; pop-static 0; push 0; return
        let p = program(&[(
            "F",
            vec![
                op::PUSH_CONSTANT,
                7,
                op::PUSH_CONSTANT,
                5,
                op::PUSH_CONSTANT,
                0,
                op::PUSH_CONSTANT,
                0,
                op::PUSH_CONSTANT,
                0,
                op::GET,
                op::POP_STATIC,
                0,
                op::PUSH_CONSTANT,
                0,
                op::RETURN,
            ],
        )]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        inst.call(&mut host, "F", &[]);
        assert_eq!(inst.statics[0], 705);
    }

    #[test]
    fn nested_call_passes_arguments() {
        // Outer() { call-script Inner(3); set 1 to static0 } Inner(x) { static0 = x * 2; }
        let p = program(&[
            (
                "Outer",
                vec![op::PUSH_CONSTANT, 3, op::CALL_SCRIPT, 1, 1, op::PUSH_CONSTANT, 0, op::RETURN],
            ),
            (
                "Inner",
                vec![
                    op::CREATE_LOCAL,
                    op::PUSH_LOCAL,
                    0,
                    op::PUSH_CONSTANT,
                    2,
                    op::MUL,
                    op::POP_STATIC,
                    0,
                    op::PUSH_CONSTANT,
                    0,
                    op::RETURN,
                ],
            ),
        ]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        inst.call(&mut host, "Outer", &[]);
        assert_eq!(inst.statics[0], 6);
    }

    #[test]
    fn repeated_synchronous_calls_prune_dead_threads_and_abort_returns_none() {
        let p = program(&[
            ("Query", vec![op::PUSH_CONSTANT, 42, op::RETURN]),
            // Terminates without RETURN (falls off end of bytecode).
            ("Abort", vec![op::PUSH_CONSTANT, 99]),
        ]);
        let mut inst = CobInstance::new(p);
        let mut host = TestHost { now: 0, values: vec![] };
        for _ in 0..(MAX_THREADS + 64) {
            let res = inst.call(&mut host, "Query", &[]);
            assert_eq!(res.map(|r| r.value), Some(42), "dead threads must not accumulate and hit MAX_THREADS");
            assert!(!inst.has_threads());
        }
        // Push an unrelated finished ThreadTag::None result, then run Abort: must NOT steal it.
        inst.finished.push((ThreadTag::None, CallResult { value: 777, params: vec![] }));
        assert!(inst.call(&mut host, "Abort", &[]).is_none());
        assert_eq!(inst.finished.len(), 1);
    }
}
