//! A computer player that misbehaves as its options say, for the game's tests of the sandbox
//! (`crates/ta_ai_host/tests`): `mode` is what it does, from tick `at` on (0: at once); until
//! then, and with `mode=echo`, it reads the battle through and orders its units to where that
//! leads (the same on every engine, or the tests say otherwise). With `mode=deep`, its calls nest
//! `depth` deep each think. With `mode=shot`, it asks whether its unit `from` has a clear shot at
//! each of `targets` ([`shots`]) and logs the answers.

use std::hint::black_box;

use ta_reborn_ai::{Battle, Command, ComputerPlayer, Fx, FxVec3, Options, Order, Target, UnitId, log};

struct Misbehave {
    player: u8,
    mode: String,
    at: u64,
    depth: u64,
    digest: u64,
    /// With `mode=shot`: its unit and the targets it asks after.
    shots: Option<(UnitId, Vec<Target>)>,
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
        let mut me = Misbehave { player, mode, at, depth, digest: 0xcbf2_9ce4_8422_2325, shots };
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
