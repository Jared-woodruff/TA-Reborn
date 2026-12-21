//! A computer player that misbehaves as its options say, for the game's tests of the sandbox
//! (`crates/ta_ai_host/tests`): `mode` is what it does, from tick `at` on (0: at once); until
//! then, and with `mode=echo`, it reads the battle through and orders its units to where that
//! leads (the same on every engine, or the tests say otherwise). With `mode=deep`, its calls nest
//! `depth` deep each think. With `mode=shot`, it asks whether its unit `from` has a clear shot at
//! each of `targets` ([`shots`]) and logs the answers. With `mode=careful`, it asks small questions
//! for as long as its think's allowance of the game's work lasts, a little to spare, and logs what
//! it was told of its allowances (its lines marked with `tag`). With `mode=data`, it logs at its
//! start what it is told of the map's keys and of the battle's files under `ai/` ([`data`]). With
//! `mode=marks`, it draws marks for its maker ([`marks`]): words as it starts, then on every other
//! think `marks` dots after words too long to show whole (`raw=1`: handed straight to the game,
//! past the kit's own limit). With `mode=voice`, it speaks ([`voice`]): an answer and a line as it
//! starts, then `said` lines every think; on its first think, `bad` too: a line its voice cannot
//! say (`key`), or one naming a unit type (`unit`) or a player (`player`) the battle has not, or an
//! answer to such a player (`ally`). With `mode=told`, it logs on every think what it was told
//! (contract 1.1, [`told`]): the units with kills or experience, its units hit since its last think,
//! and a digest of the ground's regions, read cell by cell, for its units' movement classes and one
//! the battle has not (its lines marked with `tag`). With `mode=veterans-cost`, it logs on every
//! think what one look at its veterans cost of the game's work (`battle.veterans`, asked of the
//! game itself, between two looks at its allowance; its lines marked with `tag`).

use std::hint::black_box;

use ta_reborn_ai::{Answer, Audience, Battle, Blank, Command, ComputerPlayer, Fx, FxVec3, Mark, Options, Order, Target, UnitId, log};

struct Misbehave {
    player: u8,
    mode: String,
    at: u64,
    depth: u64,
    digest: u64,
    /// With `mode=shot`: its unit and the targets it asks after.
    shots: Option<(UnitId, Vec<Target>)>,
    /// What its lines are marked with.
    tag: String,
    /// With `mode=marks`: how many dots a think, whether handed straight to the game, and its
    /// thinks so far.
    marks: (usize, bool, u64),
    /// With `mode=voice`: lines a think, what it says wrong on its first, and its thinks so far.
    voice: (usize, String, u64),
}

impl ComputerPlayer for Misbehave {
    fn new(player: u8, options: &Options, battle: &Battle) -> Result<Self, String> {
        let mode = options.get("mode").unwrap_or("echo").to_string();
        let at = options.get("at").map_or(Ok(0), str::parse).map_err(|e| format!("at: {e}"))?;
        let depth = options.get("depth").map_or(Ok(u64::MAX), str::parse).map_err(|e| format!("depth: {e}"))?;
        if mode == "refuse" {
            return Err("refused to start, as asked".into());
        }
        if mode == "init-endless" {
            endless();
        }
        let shots = if mode == "shot" { Some(shots(options, battle)?) } else { None };
        let tag = options.get("tag").unwrap_or_default().to_string();
        if mode == "data" {
            data(battle);
        }
        let marks = (options.get("marks").map_or(Ok(3), str::parse).map_err(|e| format!("marks: {e}"))?, options.get("raw") == Some("1"), 0);
        if mode == "marks" {
            battle.mark(Mark::label(FxVec3::from_ints(16, 0, 16), "start", 0xFF_FF_FF));
        }
        let voice = (options.get("said").map_or(Ok(3), str::parse).map_err(|e| format!("said: {e}"))?, options.get("bad").unwrap_or_default().to_string(), 0);
        if mode == "voice" {
            battle.answer(Answer::Defending { to: 1 });
            battle.say(Audience::Everyone, "start", &[("n", Blank::Number(-7)), ("unit", Blank::UnitType(0)), ("who", Blank::Player(1))]);
        }
        if mode == "enemy-centre" {
            log::info!("enemy centre at the start: {:?}", battle.enemy_centre(player, false));
        }
        if mode == "careful" {
            let a = battle.allowance().ok_or("no allowance in a module")?;
            log::info!("allowance {tag} start: {} {} {} {}", a.fuel, a.fuel_left, a.work, a.work_left);
        }
        let mut me = Misbehave { player, mode, at, depth, digest: 0xcbf2_9ce4_8422_2325, shots, tag, marks, voice };
        me.read(battle);
        Ok(me)
    }

    fn think(&mut self, battle: &Battle) -> Vec<Command> {
        let mine: Vec<UnitId> = battle.units().filter(|u| u.owner == self.player && !u.dead).map(|u| u.id).collect();
        if battle.tick < self.at || self.mode == "echo" {
            self.read(battle);
            return self.orders(mine);
        }
        match self.mode.as_str() {
            "endless" => endless(),
            "marks" => {
                self.marks.2 += 1;
                if self.marks.2 % 2 == 1 {
                    marks(battle, self.marks.0, self.marks.1, self.marks.2);
                }
                Vec::new()
            }
            "voice" => {
                self.voice.2 += 1;
                let think = self.voice.2;
                if think == 1 {
                    match self.voice.1.as_str() {
                        "key" => battle.say(Audience::Allies, "two words", &[]),
                        "unit" => battle.say(Audience::Allies, "unit", &[("t", Blank::UnitType(1_000_000))]),
                        "player" => battle.say(Audience::Ally(200), "player", &[]),
                        "ally" => battle.answer(Answer::Attacking { to: 200 }),
                        _ => {}
                    }
                }
                for i in 0..self.voice.0 {
                    battle.say(Audience::Allies, &format!("t{think}_{i}"), &[("i", Blank::Number(i as i64))]);
                }
                Vec::new()
            }
            "hog" => {
                let mut hog: Vec<Vec<u8>> = Vec::new();
                loop {
                    hog.push(vec![black_box(1u8); 16 << 20]);
                    self.digest ^= hog.len() as u64;
                }
            }
            "flood" => loop {
                self.digest ^= battle.world.height_at(ta_reborn_ai::Fx::ZERO, ta_reborn_ai::Fx::ZERO).0 as u64;
            },
            "far-search" => {
                // (A search as far as a think's allowance lets it look, every think: for its first
                // unit's ground from 3,000 cells off the map, found in the last rings.)
                let first = battle.units().find(|u| u.owner == self.player && !u.dead).expect("a unit");
                let spec = battle.unit_type(first).move_spec;
                let region = battle.world.component(&spec, ta_reborn_ai::World::cell_of(first.pos));
                let found = battle.world.nearest_in_component(&spec, region, (-3000, -3000), 3100).expect("its ground, on the map");
                self.digest ^= found.0 as u64;
                self.orders(mine)
            }
            "deep" => {
                self.digest ^= deep(black_box(self.depth));
                self.orders(mine)
            }
            "search" => {
                // (A search for the nearest cell as far as the map reaches, again and again.)
                let spec = battle.types.types.iter().find(|t| t.max_speed.0 > 0).map(|t| t.move_spec).unwrap_or(ta_reborn_ai::MoveSpec { footprint: (1, 1), max_slope: 255, max_depth: 255, min_depth: 0, hover: false });
                loop {
                    self.digest ^= battle.world.nearest_in_component(&spec, u32::MAX, (-1_000_000, -1_000_000), i32::MAX).map_or(0, |c| c.0 as u64);
                }
            }
            "careful" => {
                // (Small questions, again and again, as "flood" asks them, but only while the
                // think's allowance of the game's work lasts with some to spare.)
                let before = ta_reborn_ai::allowance();
                let mut asked = 0u64;
                while ta_reborn_ai::allowance().work_left > 1_000 {
                    self.digest ^= battle.world.height_at(Fx::ZERO, Fx::ZERO).0 as u64;
                    asked += 1;
                }
                let after = battle.allowance().expect("its allowance");
                let tag = &self.tag;
                log::info!("allowance {tag} before: {} {} {} {}", before.fuel, before.fuel_left, before.work, before.work_left);
                log::info!("allowance {tag} after: {} {} {} {} ({asked} asked)", after.fuel, after.fuel_left, after.work, after.work_left);
                self.orders(mine)
            }
            "data" => Vec::new(),
            "enemy-centre" => {
                log::info!("enemy centre on a think: {:?}", battle.enemy_centre(self.player, false));
                Vec::new()
            }
            "veterans-cost" => {
                let before = ta_reborn_ai::allowance().work_left;
                let told = ta_reborn_ai::bindings::ta_reborn::computer_player::battle::veterans().len();
                let after = ta_reborn_ai::allowance().work_left;
                log::info!("veterans {}: cost {} for {told}", self.tag, before - after);
                Vec::new()
            }
            "told" => {
                told(self.player, &self.tag, battle);
                Vec::new()
            }
            "shot" => {
                let (from, targets) = self.shots.as_ref().expect("its shots");
                match battle.units().find(|u| u.id == *from) {
                    Some(u) => {
                        for (k, &target) in targets.iter().enumerate() {
                            log::info!("clear shot {k}: {}", battle.clear_shot(u, target));
                        }
                    }
                    None => log::info!("clear shot: no unit {}.{} of its own", from.slot, from.generation),
                }
                Vec::new()
            }
            "other-player" => vec![Command::Order { player: self.player ^ 1, units: mine, order: Order::Stop, queue: false }],
            "bad-type" => vec![Command::Order { player: self.player, units: mine, order: Order::Build { type_id: 1_000_000, pos: FxVec3::ZERO }, queue: false }],
            "bad-query" => {
                self.digest ^= battle.can_place(1_000_000, FxVec3::ZERO) as u64;
                Vec::new()
            }
            "too-many" => (0..100_000).map(|_| Command::Order { player: self.player, units: Vec::new(), order: Order::Stop, queue: false }).collect(),
            "panic" => panic!("misbehaving at tick {}, as asked", battle.tick),
            "chatty" => {
                for k in 0..10_000 {
                    log::info!("line {k} of tick {}", battle.tick);
                }
                Vec::new()
            }
            other => panic!("no such mode: {other}"),
        }
    }
}

impl Misbehave {
    /// Reads the battle through (units, features, a few questions), into the digest.
    fn read(&mut self, battle: &Battle) {
        let mut h = self.digest;
        let mut mix = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01b3);
        mix(battle.tick);
        for u in battle.units() {
            mix(u.id.slot as u64);
            mix(u.pos.x.0 as u64 ^ (u.pos.z.0 as u64) << 1);
            mix(u.health.0 as u64);
            mix(u.orders.len() as u64);
        }
        for f in battle.features {
            mix(f.def as u64 ^ f.alive as u64);
        }
        for p in battle.players {
            mix(p.economy.metal.0 as u64);
        }
        if let Some(u) = battle.units().find(|u| u.owner == self.player) {
            mix(battle.world.height_at(u.pos.x, u.pos.z).0 as u64);
            mix(battle.in_sight(self.player, u.pos) as u64);
            let t = battle.unit_type(u);
            mix(battle.world.component(&t.move_spec, ta_reborn_ai::World::cell_of(u.pos)) as u64);
        }
        self.digest = h;
    }

    /// Its units sent to where the digest leads.
    fn orders(&self, mine: Vec<UnitId>) -> Vec<Command> {
        if mine.is_empty() {
            return Vec::new();
        }
        let to = FxVec3::from_ints((self.digest % 1024) as i64, 0, (self.digest >> 32) as i64 % 1024);
        vec![Command::Order { player: self.player, units: mine, order: Order::Move(to), queue: false }]
    }
}

/// `mode=told`: what it was told this think, logged. The units with kills or experience (an
/// enemy's and an ally's too, which it is told none of), `<slot>:<kills>:<xp>:<rank>`; its units hit
/// since its last think, `<slot>:<tick>:<weapon>:<attacker's slot>` (`-` for none); and the regions'
/// digest: `component` of every cell of the map and a few off it, for each movement class of its
/// units in slot order, then one the battle has not (each cell's region 0, its answers the game's).
fn told(player: u8, tag: &str, battle: &Battle) {
    let veterans: Vec<String> = battle.units().filter(|u| u.kills > 0 || u.xp > Fx::ZERO).map(|u| format!("{}:{}:{}:{}", u.id.slot, u.kills, u.xp.0, u.rank())).collect();
    log::info!("told {tag} veterans: {}", veterans.join(","));
    let or_none = |v: Option<u64>| v.map_or("-".to_string(), |v| v.to_string());
    let hits: Vec<String> = battle.hits.iter().map(|h| format!("{}:{}:{}:{}", h.unit.slot, h.tick, or_none(h.weapon.map(|w| w as u64)), or_none(h.attacker.map(|a| a.slot as u64)))).collect();
    log::info!("told {tag} hits: {}", hits.join(","));
    let mut specs: Vec<ta_reborn_ai::MoveSpec> = Vec::new();
    for u in battle.units().filter(|u| u.owner == player) {
        let spec = battle.unit_type(u).move_spec;
        if !specs.contains(&spec) {
            specs.push(spec);
        }
    }
    specs.push(ta_reborn_ai::MoveSpec { footprint: (7, 3), max_slope: 1, max_depth: 1, min_depth: 0, hover: false });
    let (w, h) = (battle.world.width as i32, battle.world.height as i32);
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for spec in &specs {
        for z in -1..=h {
            for x in -1..=w {
                digest = (digest ^ battle.world.component(spec, (x, z)) as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    log::info!("told {tag} regions: {} classes, {digest:016x}", specs.len());
}

/// `mode=shot`'s questions, from its options: `from`, a unit as `<slot>.<generation>`, and
/// `targets`, split by `;`: `unit:<slot>.<generation>`, `ground:<x>,<z>` (on the ground there) or
/// `projectile:<id>`.
fn shots(options: &Options, battle: &Battle) -> Result<(UnitId, Vec<Target>), String> {
    fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
        s.parse().map_err(|_| format!("not a number: {s}"))
    }
    fn unit(s: &str) -> Result<UnitId, String> {
        let (slot, generation) = s.split_once('.').ok_or_else(|| format!("not a unit: {s}"))?;
        Ok(UnitId { slot: number(slot)?, generation: number(generation)? })
    }
    let from = unit(options.get("from").ok_or("no unit to ask from")?)?;
    let target = |t: &str| match t.split_once(':') {
        Some(("unit", u)) => unit(u).map(Target::Unit),
        Some(("ground", at)) => {
            let (x, z) = at.split_once(',').ok_or_else(|| format!("not a place: {at}"))?;
            let (x, z) = (Fx::from_int(number(x)?), Fx::from_int(number(z)?));
            Ok(Target::Ground(FxVec3::new(x, battle.world.height_at(x, z), z)))
        }
        Some(("projectile", p)) => number(p).map(Target::Projectile),
        _ => Err(format!("not a target: {t}")),
    };
    let targets = options.get("targets").unwrap_or_default().split(';').filter(|t| !t.is_empty()).map(target).collect::<Result<_, _>>()?;
    Ok((from, targets))
}

/// `mode=data`: the map's keys as it is told them, the battle's files under `ai/`, each read (and
/// some it may not read: another case, none there, outside `ai/`), logged.
fn data(battle: &Battle) {
    let keys = battle.map_keys;
    let pairs = |pairs: &[(String, String)]| pairs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";");
    log::info!("data header: {}", pairs(&keys.header));
    log::info!("data schema: {}", pairs(&keys.schema));
    log::info!("data profile: {:?} {:?} {:?}", keys.ai_profile(), keys.ai_profile_file(), keys.get("ComputerMetal"));
    let paths = battle.ai_files();
    log::info!("data files: {}", paths.join(";"));
    let mut asked = paths;
    asked.extend(["AI\\SeaBattle.TXT", "ai/missing.txt", "units/armcom.fbi", "ai/../units/armcom.fbi"].map(String::from));
    for path in &asked {
        match battle.read_ai_file(path) {
            Ok(bytes) => {
                let digest = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
                log::info!("data read {path}: {} bytes, {digest:016x}", bytes.len());
            }
            Err(e) => log::info!("data read {path}: {e:?}"),
        }
    }
}

/// `mode=marks`: words too long to show whole, then `n` dots, on think `think`: through the kit
/// ([`Battle::mark`]), or with `raw` handed straight to the game in a call.
fn marks(battle: &Battle, n: usize, raw: bool, think: u64) {
    let words = Mark::label(FxVec3::from_ints(0, 0, 0), "é".repeat(40), 0x12_34_56);
    let dots = (0..n).map(|i| Mark::point(FxVec3::from_ints(i as i64, 0, think as i64), i as u32));
    if raw {
        use ta_reborn_ai::bindings::ta_reborn::computer_player::{debug, types as wit};
        let wit_of = |m: Mark| match m.shape {
            ta_reborn_ai::MarkShape::Point(at) => wit::Mark { shape: wit::MarkShape::Point(wit::Vec3 { x: at.x.0, y: at.y.0, z: at.z.0 }), colour: m.colour },
            ta_reborn_ai::MarkShape::Label(at, words) => wit::Mark { shape: wit::MarkShape::Label((wit::Vec3 { x: at.x.0, y: at.y.0, z: at.z.0 }, words)), colour: m.colour },
            _ => unreachable!(),
        };
        let all: Vec<wit::Mark> = std::iter::once(words).chain(dots).map(wit_of).collect();
        debug::draw(&all);
    } else {
        battle.mark(words);
        for dot in dots {
            battle.mark(dot);
        }
    }
}

/// Calls nested `n` deep, each keeping a little across the call (so that none can be made a loop).
#[inline(never)]
fn deep(n: u64) -> u64 {
    if n == 0 {
        return black_box(1);
    }
    let keep = black_box([n, n ^ 0x55, n.rotate_left(7), !n]);
    let below = deep(black_box(n - 1));
    below.wrapping_mul(31).rotate_left(3) ^ keep[0] ^ keep[3].wrapping_add(keep[1])
}

fn endless() -> ! {
    let mut n = 0u64;
    loop {
        n = black_box(n).wrapping_add(1);
    }
}

ta_reborn_ai::export_computer_player!(Misbehave);
