//! A computer player that misbehaves as its options say, for the game's tests of the sandbox
//! (`crates/ta_ai_host/tests`): `mode` is what it does, from tick `at` on (0: at once); until
//! then, and with `mode=echo`, it reads the battle through and orders its units to where that
//! leads (the same on every engine, or the tests say otherwise).

use std::hint::black_box;

use ta_reborn_ai::{Battle, Command, ComputerPlayer, FxVec3, Options, Order, UnitId, log};

struct Misbehave {
    player: u8,
    mode: String,
    at: u64,
    digest: u64,
}

impl ComputerPlayer for Misbehave {
    fn new(player: u8, options: &Options, battle: &Battle) -> Result<Self, String> {
        let mode = options.get("mode").unwrap_or("echo").to_string();
        let at = options.get("at").map_or(Ok(0), str::parse).map_err(|e| format!("at: {e}"))?;
        if mode == "refuse" {
            return Err("refused to start, as asked".into());
        }
        if mode == "init-endless" {
            endless();
        }
        let mut me = Misbehave { player, mode, at, digest: 0xcbf2_9ce4_8422_2325 };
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
            "search" => {
                // (A search for the nearest cell as far as the map reaches, again and again.)
                let spec = battle.types.types.iter().find(|t| t.max_speed.0 > 0).map(|t| t.move_spec).unwrap_or(ta_reborn_ai::MoveSpec { footprint: (1, 1), max_slope: 255, max_depth: 255, min_depth: 0, hover: false });
                loop {
                    self.digest ^= battle.world.nearest_in_component(&spec, u32::MAX, (-1_000_000, -1_000_000), i32::MAX).map_or(0, |c| c.0 as u64);
                }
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

fn endless() -> ! {
    let mut n = 0u64;
    loop {
        n = black_box(n).wrapping_add(1);
    }
}

ta_reborn_ai::export_computer_player!(Misbehave);
