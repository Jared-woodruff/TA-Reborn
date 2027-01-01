//! Room for the units (report only: run with `cargo test --release -p ta_ai --test room -- --ignored
//! --nocapture`; skipped without a TA install): a battle of computer players, its ground units
//! watched for those held up, and what holds each: a building of their own side, a wreck, another
//! unit, the ground; and its factories for those that hold a finished unit, or start nothing.
//!
//! The battle is set up as the soak test's (`TA_TEST_MAP`, `TA_TEST_MINUTES` (30), `TA_TEST_MOD`,
//! `TA_TEST_SIDES`, `TA_TEST_PLAYERS`, `TA_TEST_TEAMS=1`, `TA_TEST_SEED`, `TA_TEST_STARTS`,
//! `TA_TEST_DIFFICULTY` (hard), `TA_TEST_PERSONA`, `TA_TEST_TWEAKS`, `TA_TEST_BONUS`,
//! `TA_TEST_MUTATORS`), with modern movement, as a skirmish has it. `TA_ROOM_PICTURES=<dir>`
//! pictures each base from above every ten minutes (`TA_ROOM_AT=5,15` at those minutes), those held
//! up in magenta; `TA_ROOM_EXAMPLES=n` tells n of them, each with where it stood and what held it;
//! `TA_TEST_LOG=1` the computer players' log.
//!
//! Every quarter minute the ground and hover units out of their yards are looked at. One is held up
//! when it has kept within two cells of a place for 20 seconds though it was told all that time to go
//! somewhere well off, or was told so and gave up, neither fighting nor building; it is shut in when
//! it stands idle where the way out is closed.

use std::collections::{BTreeMap, HashMap, VecDeque};

use ta_ai::soak::{Battle, Setup, army_tier, tier};
use ta_ai::{Difficulty, Persona};
use ta_sim::world::{MoveSpec, Occupant, World};
use ta_sim::{Fx, FxVec3, Locomotion, Order, Sim, Target, Unit, UnitId};

const SECOND: u64 = 30;
const LOOK: u64 = 15 * SECOND;
/// Standing this long, within this far (px) of a place.
const HELD: u64 = 20 * SECOND;
const STAND_PX: i64 = 32;

/// Counts the computer players' log lines of interest, and prints them all with `TA_TEST_LOG`.
struct Log;

static LINES: std::sync::Mutex<BTreeMap<String, u32>> = std::sync::Mutex::new(BTreeMap::new());

impl log::Log for Log {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("ta_ai")
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = r.args().to_string();
        if std::env::var("TA_TEST_LOG").is_ok() {
            println!("[{}] {line}", r.level());
        }
        let key = if let Some(at) = line.find("found no site for ") {
            Some(format!("no site for {}", line[at + 18..].split(' ').next().unwrap_or("?")))
        } else if let Some(at) = line.find("takes a narrow site for ") {
            Some(format!("narrow site for {}", line[at + 24..].split(' ').next().unwrap_or("?")))
        } else if let Some(at) = line.find("gives up on a site for ") {
            Some(format!("gives up on {}", line[at + 23..].split(' ').next().unwrap_or("?")))
        } else if line.contains("cut off from its base") {
            Some("cut off".into())
        } else if line.contains(" refused") {
            Some("build refused".into())
        } else if line.contains("given up") {
            Some("reclaim given up".into())
        } else if line.contains("in its way at") {
            Some("feature in the way".into())
        } else if line.contains("makes room") {
            Some("makes room".into())
        } else {
            None
        };
        if let Some(key) = key {
            *LINES.lock().unwrap().entry(key).or_default() += 1;
        }
    }
    fn flush(&self) {}
}

/// A unit's place at the last looks: where it has stood, since when, the seconds of that it had
/// somewhere to go, and where that was (and how near counts as there).
#[derive(Clone, Copy)]
struct Mark {
    at: FxVec3,
    since: u64,
    told: u32,
    goal: Option<(FxVec3, i64)>,
}

/// What a movement class may stand on now: open cells, and the ways between them.
struct Ground {
    open: Vec<bool>,
    /// Each cell's connected patch (0: closed), and how many cells each has.
    patch: Vec<u32>,
    sizes: Vec<u32>,
    w: i32,
    h: i32,
}

const STEPS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

impl Ground {
    fn new(world: &World, spec: &MoveSpec) -> Ground {
        let (w, h) = (world.width as i32, world.height as i32);
        let open = world.passable_all(spec);
        let mut patch = vec![0u32; open.len()];
        let mut sizes = vec![0u32];
        let mut todo = Vec::new();
        for start in 0..open.len() {
            if !open[start] || patch[start] != 0 {
                continue;
            }
            let label = sizes.len() as u32;
            sizes.push(0);
            patch[start] = label;
            todo.push(start as i32);
            while let Some(i) = todo.pop() {
                sizes[label as usize] += 1;
                let (x, z) = (i % w, i / w);
                for (dx, dz) in STEPS {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= w || nz >= h {
                        continue;
                    }
                    let n = (nz * w + nx) as usize;
                    if !open[n] || patch[n] != 0 || dx != 0 && dz != 0 && !(open[(z * w + nx) as usize] && open[(nz * w + x) as usize]) {
                        continue;
                    }
                    patch[n] = label;
                    todo.push(n as i32);
                }
            }
        }
        Ground { open, patch, sizes, w, h }
    }

    fn at(&self, c: (i32, i32)) -> u32 {
        if c.0 < 0 || c.1 < 0 || c.0 >= self.w || c.1 >= self.h { 0 } else { self.patch[(c.1 * self.w + c.0) as usize] }
    }

    fn is_open(&self, c: (i32, i32)) -> bool {
        c.0 >= 0 && c.1 >= 0 && c.0 < self.w && c.1 < self.h && self.open[(c.1 * self.w + c.0) as usize]
    }

    /// The narrowest run of open cells through `c` (across, down, or either diagonal; 20 at most).
    fn width_at(&self, c: (i32, i32)) -> i32 {
        [(1, 0), (0, 1), (1, 1), (1, -1)]
            .iter()
            .map(|&(dx, dz)| {
                let run = |s: i32| (1..=10).take_while(|k| self.is_open((c.0 + dx * k * s, c.1 + dz * k * s))).count() as i32;
                1 + run(1) + run(-1)
            })
            .min()
            .unwrap_or(0)
    }
}

/// The patch nearest a place (an open cell of the region on the first ring round it with one), or
/// every one within reach of it.
fn patches_near(world: &World, g: &Ground, spec: &MoveSpec, region: u32, goal: (i32, i32), slack: i32, all: bool) -> Vec<u32> {
    let mut out = Vec::new();
    for r in 0..=slack {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                let c = (goal.0 + dx, goal.1 + dz);
                let p = g.at(c);
                if p != 0 && world.component(spec, c) == region && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        if !all && !out.is_empty() {
            break;
        }
    }
    out
}

/// What stands across the way from `from` to a patch of `to`, through as few closed cells as may be
/// (none: no way even so).
fn across(sim: &Sim, g: &Ground, spec: &MoveSpec, region: u32, from: (i32, i32), to: &[u32]) -> Option<(Vec<Occupant>, u32)> {
    let world = &sim.world;
    let n = g.open.len();
    let index = |c: (i32, i32)| (c.1 * g.w + c.0) as usize;
    let mut cost = vec![u32::MAX; n];
    let mut parent = vec![u32::MAX; n];
    let mut queue: VecDeque<u32> = VecDeque::new();
    if from.0 < 0 || from.1 < 0 || from.0 >= g.w || from.1 >= g.h {
        return None;
    }
    cost[index(from)] = 0;
    queue.push_back(index(from) as u32);
    let mut end = None;
    while let Some(i) = queue.pop_front() {
        let i = i as usize;
        if to.contains(&g.patch[i]) {
            end = Some(i);
            break;
        }
        let c = (i as i32 % g.w, i as i32 / g.w);
        for (dx, dz) in STEPS.into_iter().take(4) {
            let nc = (c.0 + dx, c.1 + dz);
            if nc.0 < 0 || nc.1 < 0 || nc.0 >= g.w || nc.1 >= g.h {
                continue;
            }
            let ni = index(nc);
            if world.component(spec, nc) != region {
                continue;
            }
            let more = !g.open[ni] as u32;
            if cost[i] + more < cost[ni] {
                cost[ni] = cost[i] + more;
                parent[ni] = i as u32;
                if more == 0 { queue.push_front(ni as u32) } else { queue.push_back(ni as u32) }
            }
        }
    }
    let end = end?;
    let mut found: Vec<Occupant> = Vec::new();
    let mut i = end as u32;
    while i != u32::MAX {
        let c = (i as i32 % g.w, i as i32 / g.w);
        if !g.open[i as usize] {
            let o = World::footprint_origin(c, spec.footprint);
            for z in o.1..o.1 + spec.footprint.1 as i32 {
                for x in o.0..o.0 + spec.footprint.0 as i32 {
                    let who = match world.building_at(x, z) {
                        Some(slot) => Occupant::Unit(slot),
                        None => world.occupant(x, z),
                    };
                    if who != Occupant::Free && !found.contains(&who) {
                        found.push(who);
                    }
                }
            }
        }
        i = parent[i as usize];
    }
    Some((found, cost[end]))
}

fn dist(a: FxVec3, b: FxVec3) -> i64 {
    (a - b).length_xz().to_int()
}

/// Where a unit is told to go, and how near (px) is there: none for what stands to work or fight.
fn goal_of(sim: &Sim, u: &Unit) -> Option<(FxVec3, i64)> {
    let t = sim.unit_type(u);
    let reach = t.build_distance.to_int();
    let unit = |id: UnitId| sim.unit(id).filter(|o| !o.dead).map(|o| (o.pos, sim.unit_type(o)));
    let half = |t: &ta_sim::UnitType| t.footprint.0.max(t.footprint.1) as i64 * 8;
    match u.orders.front()? {
        Order::Move(p) | Order::Fight(p) | Order::Patrol(p) => Some((*p, 0)),
        Order::Build { type_id, pos } => Some((*pos, reach + half(sim.types.get(*type_id)))),
        Order::Reclaim(f) | Order::Resurrect(f) => sim.features.get(*f).filter(|f| f.alive).map(|f| (f.pos, reach + 32)),
        Order::ReclaimUnit(id) | Order::Repair(id) | Order::Capture(id) => unit(*id).map(|(p, t)| (p, reach + half(t))),
        Order::Guard(id) => unit(*id).map(|(p, t)| (p, reach.max(200) + half(t))),
        Order::Attack(at) | Order::ManualFire(at) => {
            let p = match at {
                Target::Unit(id) => unit(*id)?.0,
                Target::Ground(p) => *p,
                Target::Projectile(_) => return None,
            };
            let range = t.weapons.iter().flatten().map(|&w| sim.weapon_types.get(w).range.to_int()).max().unwrap_or(0);
            Some((p, range))
        }
        _ => None,
    }
}

#[derive(Default)]
struct Tally {
    looks: u64,
    /// Unit-looks: all the ground units, those held up, and those of them shut in or given up.
    units: u64,
    held: u64,
    shut_in: u64,
    by_cause: BTreeMap<String, u64>,
    by_print: BTreeMap<(u32, u32), [u64; 2]>,
    by_tier: BTreeMap<String, [u64; 2]>,
    by_type: BTreeMap<String, u64>,
    by_kind: BTreeMap<&'static str, [u64; 2]>,
    blockers: BTreeMap<String, u64>,
    width: BTreeMap<i32, u64>,
    by_time: Vec<[u64; 2]>,
    /// Distinct units held up, and the longest each was.
    spells: HashMap<UnitId, (u64, String, String)>,
    examples: Vec<String>,
    /// Factory-looks: finished factories, and those of them holding a finished unit, starting nothing
    /// though asked to, at a stand for want of metal or power, idle.
    factories: u64,
    holding: BTreeMap<String, u64>,
    not_starting: BTreeMap<String, u64>,
    starved: u64,
    idle: u64,
    working: u64,
}

fn kind(sim: &Sim, u: &Unit) -> &'static str {
    let t = sim.unit_type(u);
    if t.def.is_commander {
        "commander"
    } else if t.is_builder && army_tier(sim, u.type_id) != Some(3) {
        "constructor"
    } else {
        "army"
    }
}

fn rank(sim: &Sim, type_id: usize) -> String {
    match army_tier(sim, type_id) {
        Some(3) => "experimental".into(),
        _ => format!("T{}", tier(sim.types.get(type_id))),
    }
}

fn persona(var: &str) -> Option<Persona> {
    Persona::from_key(&std::env::var(var).ok()?)
}

#[test]
#[ignore]
fn room_for_the_units() {
    let var = |k: &str| std::env::var(k).ok();
    if log::set_logger(&Log).is_ok() {
        log::set_max_level(log::LevelFilter::Debug);
    }
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let module = var("TA_TEST_MOD").map(|dir| ta_vfs::mods::read_mod(std::path::Path::new(&dir)).expect("a valid mod.toml").expect("a mod's folder"));
    let mounted = ta_vfs::mods::mount(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    mounted.mods.unwrap();
    let level = match var("TA_TEST_DIFFICULTY").as_deref() {
        Some("easy") => Difficulty::Easy,
        Some("normal") => Difficulty::Normal,
        _ => Difficulty::Hard,
    };
    let tweaks: Vec<(String, i64)> = var("TA_TEST_TWEAKS").unwrap_or_default().split(',').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().parse().expect("TA_TEST_TWEAKS: a number"))).collect();
    let setup = Setup {
        map: var("TA_TEST_MAP").unwrap_or_else(|| "Sherwood".into()),
        minutes: var("TA_TEST_MINUTES").map_or(30, |v| v.parse().unwrap()),
        sides: var("TA_TEST_SIDES").map(|s| s.split(',').map(|x| x.trim().to_ascii_uppercase()).collect()).unwrap_or_default(),
        players: var("TA_TEST_PLAYERS").map_or(2, |v| v.parse().unwrap()),
        teams: var("TA_TEST_TEAMS").is_some(),
        starts: var("TA_TEST_STARTS").map(|s| s.split(',').map(|x| x.trim().parse().unwrap()).collect()).unwrap_or_default(),
        seed: var("TA_TEST_SEED").map_or(7, |v| v.parse().unwrap()),
        difficulty: [level; 2],
        persona: [persona("TA_TEST_PERSONA").unwrap_or_default(); 2],
        tweaks,
        bonus: [ta_sim::AiBonus::from_percent(var("TA_TEST_BONUS").map_or(0, |v| v.parse().unwrap())).expect("TA_TEST_BONUS: 0, 25, 50 or 100"); 2],
        mutators: var("TA_TEST_MUTATORS"),
        give_way: true,
        ..Default::default()
    };
    let players = setup.players;
    let game = module.as_ref().map_or("ta".to_string(), |m| m.manifest.id.clone());
    let bonus = var("TA_TEST_BONUS").map_or(String::new(), |b| format!(" +{b}%"));
    let tweaks = if setup.tweaks.is_empty() { String::new() } else { format!(" {:?}", setup.tweaks) };
    let title = format!("{} seed {} {players}p {}min {game}{bonus}{tweaks}", setup.map, setup.seed, setup.minutes);
    let mut print = |line: &str| println!("{line}");
    let mut battle = Battle::new(&mounted.vfs, setup, &mut print).unwrap_or_else(|e| panic!("{e}"));
    let pictures = var("TA_ROOM_PICTURES");
    let at: Option<Vec<u64>> = var("TA_ROOM_AT").map(|s| s.split(',').map(|m| m.trim().parse().unwrap()).collect());
    let most_examples: usize = var("TA_ROOM_EXAMPLES").map_or(12, |v| v.parse().unwrap());

    let mut marks: BTreeMap<UnitId, Mark> = BTreeMap::new();
    // Finished units still tied to their factory's yard: since when; and each factory's state: its
    // build's target and progress, and since when it has not moved on.
    let mut in_yard: BTreeMap<UnitId, u64> = BTreeMap::new();
    let mut lines: BTreeMap<UnitId, (Option<UnitId>, Fx, u64)> = BTreeMap::new();
    let mut tally: Vec<Tally> = (0..players).map(|_| Tally::default()).collect();
    let mut made: Vec<BTreeMap<String, [u32; 2]>> = vec![BTreeMap::new(); players];
    let mut seen_done: std::collections::HashSet<UnitId> = Default::default();
    while battle.tick(&mut print) {
        let now = battle.now();
        if now % SECOND != 0 {
            continue;
        }
        let sim = battle.sim();
        // Where every ground unit stands, and whether it is told to go anywhere.
        let mut next: BTreeMap<UnitId, Mark> = BTreeMap::new();
        for u in sim.units().filter(|u| !u.dead && u.is_complete()) {
            let t = sim.unit_type(u);
            if t.locomotion != Locomotion::Static && t.locomotion != Locomotion::Air && seen_done.insert(u.id) && let Some(m) = made.get_mut(u.owner as usize) {
                m.entry(format!("{} {}x{}", rank(sim, u.type_id), t.footprint.0, t.footprint.1)).or_default()[0] += 1;
            }
            if u.factory.is_some() && t.locomotion != Locomotion::Static && t.locomotion != Locomotion::Air {
                in_yard.entry(u.id).or_insert(now);
                continue;
            }
            if !matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover) || u.carried_by.is_some() || t.max_speed == Fx::ZERO {
                continue;
            }
            let mut m = marks.get(&u.id).copied().filter(|m| m.at.within_xz(u.pos, Fx::from_int(STAND_PX))).unwrap_or(Mark { at: u.pos, since: now, told: 0, goal: None });
            let fighting = u.weapons.iter().any(|w| matches!(w.target, Some(Target::Unit(_))));
            // (At its place in a formation still forming up, it waits for the others.)
            let forming = u.path_goal.is_none() && !u.formations.is_empty() && matches!(u.orders.front(), Some(Order::Move(_) | Order::Fight(_)));
            // (At work, fighting, dug in: it stands because it means to.)
            if u.build.is_some() || fighting || forming || u.immobile || u.paralyzed_until > now || u.direct_control().is_some() || u.self_work().is_some() {
                m = Mark { at: u.pos, since: now, told: 0, goal: None };
            } else if let Some((g, near)) = goal_of(sim, u).filter(|&(g, near)| dist(g, u.pos) > near + 96.max(t.radius.to_int() * 3)) {
                m.told += 1;
                m.goal = Some((g, near));
            }
            next.insert(u.id, m);
        }
        marks = next;
        in_yard.retain(|id, _| sim.unit(*id).is_some_and(|u| !u.dead && u.factory.is_some()));
        let mut going: BTreeMap<UnitId, (Option<UnitId>, Fx, u64)> = BTreeMap::new();
        for f in sim.units().filter(|u| !u.dead && u.is_complete() && sim.unit_type(u).locomotion == Locomotion::Static && sim.types.makes_units(sim.unit_type(u))) {
            let target = f.build.map(|b| b.target);
            let progress = target.and_then(|t| sim.unit(t)).map_or(Fx::ZERO, |u| u.build_progress);
            let since = lines.get(&f.id).filter(|l| l.0 == target && l.1 == progress && (target.is_some() || !f.factory_queue.is_empty())).map_or(now, |l| l.2);
            going.insert(f.id, (target, progress, since));
        }
        lines = going;
        if now % LOOK != 0 || now == 0 {
            continue;
        }

        // ---- The look ----
        let minute = now / 1800;
        let mut grounds: HashMap<MoveSpec, Ground> = HashMap::new();
        let mut ways: HashMap<(MoveSpec, u32, u32), Option<(Vec<Occupant>, u32)>> = HashMap::new();
        let mut held_now: Vec<UnitId> = Vec::new();
        for t in &mut tally {
            t.looks += 1;
            if t.by_time.len() <= (minute / 5) as usize {
                t.by_time.resize((minute / 5) as usize + 1, [0; 2]);
            }
        }
        for (&id, m) in &marks {
            let Some(u) = sim.unit(id) else { continue };
            let t = sim.unit_type(u);
            let Some(tl) = tally.get_mut(u.owner as usize) else { continue };
            let (print, tr, kd) = (t.footprint, rank(sim, u.type_id), kind(sim, u));
            tl.units += 1;
            tl.by_print.entry(print).or_default()[0] += 1;
            tl.by_tier.entry(tr.clone()).or_default()[0] += 1;
            tl.by_kind.entry(kd).or_default()[0] += 1;
            tl.by_time[(minute / 5) as usize][0] += 1;
            if now < m.since + HELD {
                continue;
            }
            let spec = sim.move_spec(u.type_id);
            let g = grounds.entry(spec).or_insert_with(|| Ground::new(&sim.world, &spec));
            let here = World::pos_to_anchor(u.pos, print);
            // (The region it stands in: round it, where it stands on no open ground.)
            let region = (0..=4i32).find_map(|r| (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (dx, dz))).map(|(dx, dz)| sim.world.component(&spec, (here.0 + dx, here.1 + dz))).find(|&c| c != 0)).unwrap_or(0);
            let patch = g.at(here);
            // Told to go all that time, or told and given up; or idle where the way out is closed.
            // (Given up a few cells short is as good as there: round a rally point others stand.)
            let given_up = m.told > 0 && u.orders.is_empty() && u.path_goal.is_none() && m.goal.is_some_and(|(g, near)| dist(g, u.pos) > near + 320);
            let told = m.told as u64 * SECOND >= HELD || given_up;
            if m.told > 0 && !told {
                continue;
            }
            let (targets, goal) = match m.goal.filter(|_| told) {
                Some((goal, near)) => {
                    let a = World::pos_to_anchor(goal, print);
                    let a = if near == 0 && sim.world.component(&spec, a) != region { sim.world.nearest_in_component(&spec, region, a, 96).unwrap_or(a) } else { a };
                    (patches_near(&sim.world, g, &spec, region, a, if near == 0 { 12 } else { near as i32 / 16 + 1 }, near != 0), Some(goal))
                }
                None => {
                    // (The region's biggest open patch.)
                    if patch != 0 && g.sizes[patch as usize] > 1500 {
                        continue;
                    }
                    let mut most: HashMap<u32, u32> = HashMap::new();
                    for z in (0..g.h).step_by(4) {
                        for x in (0..g.w).step_by(4) {
                            let p = g.at((x, z));
                            if p != 0 && sim.world.component(&spec, (x, z)) == region {
                                *most.entry(p).or_default() += 1;
                            }
                        }
                    }
                    let main = most.into_iter().max_by_key(|&(p, n)| (n, p)).map(|(p, _)| p);
                    if main.is_none() || main == Some(patch) {
                        continue;
                    }
                    (main.into_iter().collect(), None)
                }
            };
            let mut told_what = String::new();
            let cause: String = if region == 0 {
                "the ground: stands where nothing of its kind can".into()
            } else if targets.is_empty() {
                "the ground: nothing open of its region near where it is sent".into()
            } else if !targets.contains(&patch) {
                // The way is closed: by what?
                let key = (spec, if patch == 0 { u32::MAX - (here.1 * g.w + here.0) as u32 } else { patch }, targets[0]);
                let way = ways.entry(key).or_insert_with(|| across(sim, g, &spec, region, here, &targets));
                match way {
                    None => "the ground: no way".into(),
                    Some((what, _)) => {
                        let (mut own, mut other, mut wreck, mut tree) = (false, false, false, false);
                        for o in what.iter() {
                            match *o {
                                Occupant::Unit(slot) => {
                                    let Some(b) = sim.unit_slots()[slot as usize].as_ref() else { continue };
                                    let name = &sim.unit_type(b).name;
                                    if b.owner == u.owner { own = true } else { other = true }
                                    told_what += &format!(" {name}@{},{}", b.pos.x.to_int() / 16, b.pos.z.to_int() / 16);
                                    *tl.blockers.entry(name.clone()).or_default() += 1;
                                }
                                Occupant::Feature(f) => {
                                    let def = sim.features[f as usize].def;
                                    if sim.is_wreckage(def) { wreck = true } else { tree = true }
                                    told_what += &format!(" {}@{},{}", sim.data.features[def].name, sim.features[f as usize].pos.x.to_int() / 16, sim.features[f as usize].pos.z.to_int() / 16);
                                    *tl.blockers.entry(sim.data.features[def].name.clone()).or_default() += 1;
                                }
                                Occupant::Free => {}
                            }
                        }
                        let mut parts = Vec::new();
                        if own {
                            parts.push("own building");
                        }
                        if other {
                            parts.push("other's building");
                        }
                        if wreck {
                            parts.push("wreck");
                        }
                        if tree {
                            parts.push("tree or rock");
                        }
                        format!("closed: {}{}", if parts.is_empty() { "?".into() } else { parts.join(" + ") }, if patch == 0 { " (stands in it)" } else { "" })
                    }
                }
            } else if u.path_goal.is_none() {
                // The way is open, but it has none: its order done, or given up, or put off.
                match u.orders.front() {
                    None => "open: told, and stands with no order".into(),
                    Some(o) => format!("open: no way planned ({})", format!("{o:?}").split(['(', ' ', '{']).next().unwrap_or("?")),
                }
            } else {
                // On its way and not moving: units ahead of it?
                let to = u.path.first().filter(|_| u.path.len() > 1).map_or(u.path_goal.unwrap(), |&c| {
                    let (x, z) = ((c.0 - print.0 as i32 / 2) as i64 * 16 + print.0 as i64 * 8, (c.1 - print.1 as i32 / 2) as i64 * 16 + print.1 as i64 * 8);
                    FxVec3::from_ints(x, 0, z)
                });
                let ahead = (to - u.pos).xz();
                let (mut stand, mut go, mut enemy, mut work) = (0, 0, 0, 0);
                for o in sim.units().filter(|o| !o.dead && o.is_complete() && o.id != u.id && o.carried_by.is_none()) {
                    let ot = sim.unit_type(o);
                    if matches!(ot.locomotion, Locomotion::Static | Locomotion::Air) || !o.pos.within_xz(u.pos, (t.radius + ot.radius) * 4 / 5 + Fx::from_int(12)) {
                        continue;
                    }
                    if (o.pos - u.pos).xz().dot(ahead) <= Fx::ZERO {
                        continue;
                    }
                    if o.owner != u.owner {
                        enemy += 1;
                    } else if o.build.is_some() {
                        work += 1;
                    } else if o.path_goal.is_some() {
                        go += 1;
                    } else {
                        stand += 1;
                    }
                }
                *tl.width.entry(g.width_at(here).min(12)).or_default() += 1;
                told_what = format!(" stand {stand} go {go} other's {enemy} work {work}, way {} wide, stuck {} speed {:.2}", g.width_at(here), u.stuck_ticks, u.speed.to_f32());
                if stand + go + enemy + work == 0 {
                    "open: on its way, nobody ahead".into()
                } else if work > 0 {
                    "unit: a constructor at work".into()
                } else if stand > 0 {
                    "unit: one of its side standing".into()
                } else if go > 0 {
                    "unit: ones of its side on their way".into()
                } else {
                    "unit: another player's".into()
                }
            };
            if told {
                tl.held += 1;
                tl.by_print.entry(print).or_default()[1] += 1;
                tl.by_tier.entry(tr.clone()).or_default()[1] += 1;
                tl.by_kind.entry(kd).or_default()[1] += 1;
                tl.by_time[(minute / 5) as usize][1] += 1;
            } else {
                tl.shut_in += 1;
            }
            held_now.push(id);
            *tl.by_type.entry(format!("{} {tr} {}x{}", t.name, print.0, print.1)).or_default() += 1;
            let cause = if told { cause } else { format!("idle, {cause}") };
            *tl.by_cause.entry(cause.clone()).or_default() += 1;
            let spell = now - m.since;
            let first = !tl.spells.contains_key(&id);
            let s = tl.spells.entry(id).or_insert((0, t.name.clone(), String::new()));
            if spell > s.0 {
                *s = (spell, t.name.clone(), cause.clone());
            }
            if first && tl.examples.len() < most_examples * 40 {
                tl.examples.push(format!(
                    "{:5.1} min P{} {} {}x{} at {},{} for {} s, told {} s, orders {:?}, goal {:?}: {cause}{told_what}",
                    now as f64 / 1800.0,
                    u.owner,
                    t.name,
                    print.0,
                    print.1,
                    here.0,
                    here.1,
                    spell / 30,
                    m.told,
                    u.orders.front(),
                    goal.map(|g| (g.x.to_int() / 16, g.z.to_int() / 16))
                ));
            }
        }
        // The factories.
        for (&id, &(target, _, since)) in &lines {
            let Some(f) = sim.unit(id) else { continue };
            let t = sim.unit_type(f);
            let Some(tl) = tally.get_mut(f.owner as usize) else { continue };
            tl.factories += 1;
            let kept = in_yard.iter().filter(|&(_, &s)| now >= s + HELD).find(|&(u, _)| sim.unit(*u).is_some_and(|u| u.factory == Some(id)));
            let still = now >= since + 45 * SECOND;
            if let Some((&u, &s)) = kept {
                let u = sim.unit(u).unwrap();
                let spec = sim.move_spec(u.type_id);
                let forward = t.footprint.1 as i64 * 8 + 48;
                let exit = f.pos + FxVec3::from_ints(0, 0, forward);
                let free = sim.world.passable(&spec, World::pos_to_anchor(exit, spec.footprint), Some(id.slot));
                *tl.holding.entry(format!("{} holds {} ({}x{}, way out {})", t.name, sim.unit_type(u).name, spec.footprint.0, spec.footprint.1, if free { "open" } else { "closed" })).or_default() += 1;
                if tl.examples.len() < most_examples * 40 && now < s + HELD + LOOK {
                    let (x, z, way) = (f.pos.x.to_int() / 16, f.pos.z.to_int() / 16, if free { "open" } else { "closed" });
                    let held = format!("{} {}x{}, way out {way}, orders {:?}, path goal {:?}", sim.unit_type(u).name, spec.footprint.0, spec.footprint.1, u.orders.front(), u.path_goal);
                    tl.examples.push(format!("{:5.1} min P{} {} at {x},{z} holds a finished {held}", now as f64 / 1800.0, f.owner, t.name));
                }
            } else if target.is_none() && f.factory_queue.is_empty() {
                tl.idle += 1;
            } else if target.is_none() && still {
                *tl.not_starting.entry(format!("{} ({}, {})", t.name, if f.activated { "open" } else { "shut" }, if f.in_build_stance { "ready" } else { "not ready" })).or_default() += 1;
            } else if still {
                tl.starved += 1;
            } else {
                tl.working += 1;
            }
        }
        if let Some(dir) = &pictures
            && now % 1800 == 0
            && at.as_ref().map_or(minute % 10 == 0, |a| a.contains(&minute))
        {
            for p in 0..players {
                picture(sim, p as u8, &held_now, &format!("{dir}/{}_{}m_p{p}.ppm", title.replace([' ', '"', '(', ')', '[', ']', ','], "_"), minute));
            }
        }
    }
    let report = battle.finish(&mut print);
    println!("==== ROOM {title}");
    let pct = |a: u64, b: u64| a as f64 * 100.0 / b.max(1) as f64;
    for (p, tl) in tally.iter().enumerate() {
        let (side, all) = (&report.players[p].side, made[p].values().map(|m| m[0]).sum::<u32>());
        let (held, share) = (tl.held, pct(tl.held, tl.units));
        println!(
            "ROOM P{p} ({side}): ground units {} (unit-looks, {} looks); held up {held} ({share:.1}%), shut in idle {}; {} units ever held up of {all} made",
            tl.units,
            tl.looks,
            tl.shut_in,
            tl.spells.len()
        );
        let mut causes: Vec<_> = tl.by_cause.iter().collect();
        causes.sort_by_key(|c| std::cmp::Reverse(*c.1));
        for (c, n) in causes {
            println!("  {n:5} {c}");
        }
        println!("  by footprint: {}", tl.by_print.iter().map(|(k, v)| format!("{}x{} {}/{} ({:.1}%)", k.0, k.1, v[1], v[0], pct(v[1], v[0]))).collect::<Vec<_>>().join(", "));
        println!("  by tier: {}", tl.by_tier.iter().map(|(k, v)| format!("{k} {}/{} ({:.1}%)", v[1], v[0], pct(v[1], v[0]))).collect::<Vec<_>>().join(", "));
        println!("  by kind: {}", tl.by_kind.iter().map(|(k, v)| format!("{k} {}/{} ({:.1}%)", v[1], v[0], pct(v[1], v[0]))).collect::<Vec<_>>().join(", "));
        println!("  by five minutes: {}", tl.by_time.iter().map(|v| format!("{}/{}", v[1], v[0])).collect::<Vec<_>>().join(", "));
        println!("  way's width where units hold each other up: {:?}", tl.width);
        let top = |m: &BTreeMap<String, u64>, n: usize| {
            let mut v: Vec<_> = m.iter().collect();
            v.sort_by_key(|c| std::cmp::Reverse(*c.1));
            v.iter().take(n).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
        };
        println!("  types held up: {}", top(&tl.by_type, 16));
        println!("  what closes ways: {}", top(&tl.blockers, 16));
        println!("  made: {}", made[p].iter().map(|(k, v)| format!("{k}: {}", v[0])).collect::<Vec<_>>().join(", "));
        let (hold, stop): (u64, u64) = (tl.holding.values().sum(), tl.not_starting.values().sum());
        println!("  factories {} (factory-looks): working {}, idle {}, short {}, holding a finished unit {hold}, starting nothing {stop}", tl.factories, tl.working, tl.idle, tl.starved);
        println!("    holding: {}", top(&tl.holding, 8));
        println!("    starting nothing: {}", top(&tl.not_starting, 8));
        let mut spells: Vec<_> = tl.spells.values().collect();
        spells.sort_by_key(|s| std::cmp::Reverse(s.0));
        println!("  longest: {}", spells.iter().take(8).map(|s| format!("{} {} s ({})", s.1, s.0 / 30, s.2)).collect::<Vec<_>>().join("; "));
        let step = (tl.examples.len() / most_examples.max(1)).max(1);
        for e in tl.examples.iter().step_by(step).take(most_examples) {
            println!("  e.g. {e}");
        }
    }
    let (units, held, shut) = tally.iter().fold((0, 0, 0), |a, t| (a.0 + t.units, a.1 + t.held, a.2 + t.shut_in));
    let closed: u64 = tally.iter().flat_map(|t| &t.by_cause).filter(|c| c.0.contains("closed: own building")).map(|c| *c.1).sum();
    let of = |what: fn(&ta_ai::soak::PlayerReport) -> String| report.players.iter().map(what).collect::<Vec<_>>().join(", ");
    let made = format!("finished [{}] army [{}] kills [{}]", of(|p| p.finished.to_string()), of(|p| format!("{:?}", p.army_finished)), of(|p| p.kills.to_string()));
    let end = format!("checksum {:?} outcome {:?} ai {:.1}s of {:.1}s", report.checksum, report.outcome, report.ai_seconds, report.seconds);
    println!("ROOMSUM {title} | units {units} held {held} ({:.2}%) shut {shut} own-building {closed} | {made} | log {:?} | {end}", pct(held, units), LINES.lock().unwrap());
}

/// The footprints of the ground units a side may build, by tier and what they are: a list to judge
/// the room a base must leave (`TA_TEST_MOD` as above).
#[test]
#[ignore]
fn the_footprints_of_the_ground_units() {
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let module = std::env::var("TA_TEST_MOD").ok().map(|dir| ta_vfs::mods::read_mod(std::path::Path::new(&dir)).expect("a valid mod.toml").expect("a mod's folder"));
    let mounted = ta_vfs::mods::mount(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    mounted.mods.unwrap();
    let mut quiet = |_: &str| {};
    let battle = Battle::new(&mounted.vfs, Setup { minutes: 1, ..Default::default() }, &mut quiet).unwrap_or_else(|e| panic!("{e}"));
    let sim = battle.sim();
    let mut prints: BTreeMap<(String, String, (u32, u32)), Vec<String>> = BTreeMap::new();
    let mut makers: BTreeMap<(u32, u32), Vec<String>> = BTreeMap::new();
    for (i, t) in sim.types.types.iter().enumerate() {
        let made = sim.types.types.iter().any(|b| b.build_options.contains(&i));
        if t.locomotion == Locomotion::Static && sim.types.makes_units(t) {
            let widest = t.build_options.iter().map(|&o| sim.types.get(o)).filter(|o| matches!(o.locomotion, Locomotion::Ground | Locomotion::Hover)).map(|o| o.footprint).max_by_key(|f| f.0 * f.1);
            if let Some(w) = widest.filter(|_| made) {
                makers.entry(w).or_default().push(format!("{} {}x{}", t.name, t.footprint.0, t.footprint.1));
            }
        }
        if !made || !matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover) {
            continue;
        }
        let what = if t.is_builder { "constructor" } else { "army" };
        prints.entry((rank(sim, i), what.into(), t.footprint)).or_default().push(t.name.clone());
    }
    for ((tier, what, print), names) in prints {
        println!("{tier} {what} {}x{}: {} ({})", print.0, print.1, names.len(), names.iter().take(24).cloned().collect::<Vec<_>>().join(" "));
    }
    // The movement classes of those wider than three cells, by footprint.
    let mut classes: BTreeMap<(u32, u32), BTreeMap<(i32, i32, i32, bool), Vec<String>>> = BTreeMap::new();
    for (i, t) in sim.types.types.iter().enumerate() {
        if t.footprint.0.max(t.footprint.1) > 3 && matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover) && sim.types.types.iter().any(|b| b.build_options.contains(&i)) {
            let sp = sim.move_spec(i);
            classes.entry(sp.footprint).or_default().entry((sp.max_slope, sp.max_depth, sp.min_depth, sp.hover)).or_default().push(t.name.clone());
        }
    }
    for (print, by) in classes {
        for ((slope, depth, least, hover), names) in by {
            println!("class {}x{} slope {slope} depth {least}..{depth}{}: {}", print.0, print.1, if hover { " hover" } else { "" }, names.join(" "));
        }
    }
    for (print, names) in makers {
        println!("factories whose biggest is {}x{}: {}", print.0, print.1, names.join(", "));
    }
}

/// A base from above (64 cells round its player's start, 8 px a cell): the ground a 2x2 unit may
/// not stand on dark, buildings by what they are, features, units (those held up in magenta).
fn picture(sim: &Sim, player: u8, held: &[UnitId], file: &str) {
    const R: i32 = 64;
    const S: i32 = 8;
    let start = sim.players[player as usize].start;
    let (cx, cz) = World::cell_of(start);
    let side = (2 * R * S) as usize;
    let mut px = vec![[0u8; 3]; side * side];
    let mut fill = |x0: i32, z0: i32, x1: i32, z1: i32, c: [u8; 3]| {
        for z in z0.max(0)..z1.min(side as i32) {
            for x in x0.max(0)..x1.min(side as i32) {
                px[z as usize * side + x as usize] = c;
            }
        }
    };
    for dz in 0..2 * R {
        for dx in 0..2 * R {
            let (x, z) = (cx - R + dx, cz - R + dz);
            let c = if x < 0 || z < 0 || x >= sim.world.width as i32 || z >= sim.world.height as i32 {
                [0, 0, 0]
            } else {
                match sim.world.occupant(x, z) {
                    Occupant::Unit(slot) => {
                        let b = sim.unit_slots()[slot as usize].as_ref().unwrap();
                        let t = sim.unit_type(b);
                        if b.owner != player {
                            [200, 40, 40]
                        } else if sim.types.makes_units(t) {
                            [240, 150, 30]
                        } else if t.extracts_metal > Fx::ZERO {
                            [60, 200, 200]
                        } else if t.weapons.iter().any(|w| w.is_some()) {
                            [90, 110, 240]
                        } else if t.energy_make > Fx::ZERO || t.wind_generator > Fx::ZERO || t.tidal_generator > Fx::ZERO || t.energy_use < Fx::ZERO {
                            [230, 220, 60]
                        } else {
                            [170, 170, 170]
                        }
                    }
                    Occupant::Feature(f) if sim.is_wreckage(sim.features[f as usize].def) => [120, 70, 30],
                    Occupant::Feature(_) => [30, 110, 40],
                    Occupant::Free if sim.world.reserved(x, z) => [150, 95, 20],
                    Occupant::Free if sim.world.depth_at(Fx::from_int(x as i64 * 16 + 8), Fx::from_int(z as i64 * 16 + 8)) > Fx::ZERO => [40, 60, 90],
                    Occupant::Free if sim.world.slope(x, z) > 16 => [45, 40, 35],
                    Occupant::Free => [85, 80, 72],
                }
            };
            fill(dx * S, dz * S, dx * S + S, dz * S + S, c);
        }
    }
    // Each building outlined, each unit a square of its footprint's size.
    for u in sim.units().filter(|u| !u.dead) {
        let t = sim.unit_type(u);
        let o = u.occupied_origin.unwrap_or_else(|| World::footprint_origin(World::pos_to_anchor(u.pos, t.footprint), t.footprint));
        let (x, z) = ((o.0 - cx + R) * S, (o.1 - cz + R) * S);
        let (w, h) = (t.footprint.0 as i32 * S, t.footprint.1 as i32 * S);
        if t.locomotion == Locomotion::Air || x > side as i32 + 200 || z > side as i32 + 200 || x < -200 || z < -200 {
            continue;
        }
        if t.locomotion == Locomotion::Static {
            for (a, b, c, d) in [(x, z, x + w, z + 1), (x, z + h - 1, x + w, z + h), (x, z, x + 1, z + h), (x + w - 1, z, x + w, z + h)] {
                fill(a, b, c, d, [20, 20, 20]);
            }
        } else {
            let c = if held.contains(&u.id) { [255, 0, 255] } else if u.owner == player { [255, 255, 255] } else { [255, 90, 90] };
            fill(x + 1, z + 1, x + w - 1, z + h - 1, c);
            if !u.is_complete() {
                fill(x + 3, z + 3, x + w - 3, z + h - 3, [90, 90, 90]);
            }
        }
    }
    let mut out = format!("P6\n{side} {side}\n255\n").into_bytes();
    out.extend(px.iter().flatten());
    if let Err(e) = std::fs::write(file, out) {
        println!("picture {file}: {e}");
    }
}
