//! A small, complete computer player for TA Reborn, to read before writing one's own.
//!
//! Its Commander and constructors put up two extractors on the deposits nearest home, then a
//! factory, then more extractors, and power whenever energy runs short (steady power before wind,
//! which comes and goes); the factory turns out a constructor or two, then armed units;
//! once enough stand ready, they fight their way to the farthest start spot, and the next wave
//! gathers. Every order goes through the battle's own rules: the simulation refuses what a unit
//! cannot do, so a computer player need not be sure, only sensible.
//!
//! It also marks for its maker what it is about, as the game shows with `TA_AI_DEBUG=1` ([`marks`]).
//!
//! It plays with its allies: an ally's signal to attack somewhere sends its next wave there, and it
//! answers as the game's own computer players do ("Understood: my next attack goes there."), the
//! game wording it in the ally's language. It greets them, and tells them of its waves, in lines
//! of its own, which its mod's `mod.toml` gives (`[computer_player.lines]`: `ready`, `wave`).
//!
//! Options: `wave` (armed units in a wave, 8 if not chosen).

use ta_reborn_ai::mark::colours;
use ta_reborn_ai::{Answer, Audience, Battle, Blank, Command, ComputerPlayer, Fx, FxVec3, Locomotion, Mark, Options, Order, SignalKind, Unit, UnitId, UnitType, log};

struct Simple {
    player: u8,
    home: FxVec3,
    /// Deposits by distance from home.
    deposits: Vec<FxVec3>,
    wave: usize,
    waves: u32,
    /// Where the last wave went.
    target: Option<FxVec3>,
    /// An ally's call to attack somewhere (the ally, the place), for the next wave; the first tick
    /// of the signals not yet heard; whether its allies have been greeted.
    called: Option<(u8, FxVec3)>,
    heard_from: u64,
    greeted: bool,
}

/// What a unit type is good for, as this computer player sees it.
fn extractor(t: &UnitType) -> bool {
    t.extracts_metal > Fx::ZERO && t.locomotion == Locomotion::Static
}

/// The energy it makes a tick whatever the wind, less what it uses (TA writes a solar collector's
/// as a use below nothing, and a radar tower uses what it makes).
fn steady_energy(t: &UnitType) -> Fx {
    t.energy_make - t.energy_use
}

fn power(t: &UnitType) -> bool {
    (steady_energy(t) > Fx::ZERO || t.wind_generator > Fx::ZERO) && t.locomotion == Locomotion::Static && t.weapons.iter().all(Option::is_none)
}

fn steady_power(t: &UnitType) -> bool {
    power(t) && steady_energy(t) > Fx::ZERO
}

fn factory(t: &UnitType) -> bool {
    t.locomotion == Locomotion::Static && t.is_factory
}

fn constructor(t: &UnitType) -> bool {
    t.locomotion != Locomotion::Static && t.is_builder && !t.ai_build_options.is_empty()
}

fn armed(t: &UnitType) -> bool {
    matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover) && t.weapons.iter().any(Option::is_some) && !t.is_builder
}

impl ComputerPlayer for Simple {
    fn new(player: u8, options: &Options, battle: &Battle) -> Result<Self, String> {
        let wave = options.get("wave").map_or(Ok(8), str::parse).map_err(|e| format!("wave: {e}"))?;
        let home = battle.units().find(|u| u.owner == player && battle.unit_type(u).def.is_commander).map_or(battle.players[player as usize].start, |u| u.pos);
        let mut deposits: Vec<FxVec3> = battle.features.iter().filter(|f| f.alive && battle.data.features[f.def].is_metal_deposit()).map(|f| f.pos).collect();
        deposits.sort_by_key(|p| ((*p - home).xz().length_sq_raw(), p.x.0, p.z.0));
        log::info!("simple: player {player}, {} deposits known", deposits.len());
        Ok(Simple { player, home, deposits, wave, waves: 0, target: None, called: None, heard_from: 0, greeted: false })
    }

    fn think(&mut self, battle: &Battle) -> Vec<Command> {
        let me = self.player;
        let mut out = Vec::new();
        let mine: Vec<&Unit> = battle.units().filter(|u| u.owner == me && !u.dead).collect();
        let economy = &battle.players[me as usize].economy;
        let short_of_energy = economy.energy < economy.energy_capacity / 4 || economy.energy_income < economy.energy_expense;
        let has_factory = mine.iter().any(|u| factory(battle.unit_type(u)));
        let extractors = mine.iter().filter(|u| extractor(battle.unit_type(u))).count();
        self.hear_allies(battle);

        // Builders with nothing to do: power when short of it, a factory once two extractors stand
        // (or are going up), a deposit, a factory where no deposit is left, else power again.
        for u in mine.iter().filter(|u| u.is_complete() && u.orders.is_empty()) {
            let t = battle.unit_type(u);
            if !(t.def.is_commander || constructor(t)) {
                continue;
            }
            let pick = |want: fn(&UnitType) -> bool| t.ai_build_options.iter().copied().find(|&o| want(battle.types.get(o)));
            // (Power that makes energy all the time, as a solar collector does, before wind.)
            let power = || pick(steady_power).or_else(|| pick(power));
            let power_job = || power().and_then(|o| self.site(battle, o, u.pos).map(|at| (o, at)));
            let factory_job = || (!has_factory).then(|| pick(factory)).flatten().and_then(|o| self.site(battle, o, self.home).map(|at| (o, at)));
            let job = if short_of_energy { power_job() } else { None };
            let job = job
                .or_else(|| if extractors >= 2 { factory_job() } else { None })
                .or_else(|| pick(extractor).and_then(|o| self.deposit_for(battle, o).map(|at| (o, at))))
                .or_else(factory_job)
                .or_else(power_job);
            if let Some((type_id, pos)) = job {
                out.push(Command::Order { player: me, units: vec![u.id], order: Order::Build { type_id, pos }, queue: false });
            }
        }

        // Factories with nothing queued: a constructor or two first, then the army.
        let constructors = mine.iter().filter(|u| constructor(battle.unit_type(u))).count();
        for f in mine.iter().filter(|u| u.is_complete() && factory(battle.unit_type(u)) && u.factory_queue.is_empty()) {
            let options = &battle.unit_type(f).ai_build_options;
            let want = if constructors < 2 { options.iter().copied().find(|&o| constructor(battle.types.get(o))) } else { None };
            let want = want.or_else(|| options.iter().copied().filter(|&o| armed(battle.types.get(o))).max_by_key(|&o| (battle.types.get(o).cost_metal, o)));
            if let Some(type_id) = want {
                out.push(Command::Produce { player: me, factory: f.id, type_id, count: 1 });
            }
        }

        // A wave once enough stand idle: where an ally called it, else to the start spot farthest
        // from home.
        let idle: Vec<UnitId> = mine.iter().filter(|u| u.is_complete() && u.orders.is_empty() && armed(battle.unit_type(u))).map(|u| u.id).collect();
        let farthest = battle.start_spots.iter().copied().max_by_key(|p| ((*p - self.home).xz().length_sq_raw(), p.x.0, p.z.0));
        if idle.len() >= self.wave
            && let Some(target) = self.called.map(|(_, at)| at).or(farthest)
        {
            self.waves += 1;
            self.target = Some(target);
            log::info!("simple: wave {} of {} units", self.waves, idle.len());
            out.push(Command::Order { player: me, units: idle.clone(), order: Order::Fight(target), queue: false });
            match self.called.take() {
                Some((ally, _)) => battle.answer(Answer::Attacking { to: ally }),
                None => battle.say(Audience::Allies, "wave", &[("count", Blank::Number(idle.len() as i64))]),
            }
        }
        self.marks(battle, &mine, idle.len());
        out
    }
}

impl Simple {
    /// Its allies: greeted three seconds in, and their calls to attack somewhere heard (the next
    /// wave goes there), each answered.
    fn hear_allies(&mut self, battle: &Battle) {
        if !self.greeted && battle.tick >= 90 {
            self.greeted = true;
            battle.say(Audience::Allies, "ready", &[]);
        }
        // (The signals of the player and its allies, oldest first: those not heard yet.)
        for s in battle.signals.iter().filter(|s| s.tick >= self.heard_from && s.player != self.player) {
            if s.kind == SignalKind::Attack {
                self.called = Some((s.player, s.at));
                battle.answer(Answer::WillAttack { to: s.player });
            }
        }
        self.heard_from = battle.signals.iter().map(|s| s.tick + 1).max().unwrap_or(0).max(self.heard_from);
    }

    /// Marks for its maker, a think's at a time (the game shows them with `TA_AI_DEBUG=1`, until
    /// the next think; nothing changes in the battle): home, and how many stand ready for the next
    /// wave; the deposits it means to take next; each builder's way to what it builds; the last
    /// wave's way.
    fn marks(&self, battle: &Battle, mine: &[&Unit], ready: usize) {
        battle.mark(Mark::circle(self.home, Fx::from_int(160), colours::GREEN));
        battle.mark(Mark::label(self.home, format!("{ready}/{} ready", self.wave), colours::GREEN));
        for &d in self.deposits.iter().take(4) {
            battle.mark(Mark::point(d, colours::YELLOW));
        }
        for u in mine {
            if let Some(Order::Build { pos, .. }) = u.orders.front() {
                battle.mark(Mark::line(u.pos, *pos, colours::CYAN));
            }
        }
        if let Some(target) = self.target {
            battle.mark(Mark::line(self.home, target, colours::RED));
            battle.mark(Mark::label(target, format!("wave {}", self.waves), colours::RED));
        }
    }

    /// The nearest deposit home that a building of `type_id` fits on now.
    fn deposit_for(&self, battle: &Battle, type_id: usize) -> Option<FxVec3> {
        self.deposits.iter().take(12).map(|&d| battle.snap_to_grid(type_id, d)).find(|&at| battle.can_place(type_id, at))
    }

    /// A place near `near` where a building of `type_id` fits, looked for on rings round it.
    fn site(&self, battle: &Battle, type_id: usize, near: FxVec3) -> Option<FxVec3> {
        let step = 48;
        for ring in 1..6i64 {
            for k in 0..8 * ring {
                let side = k / (2 * ring);
                let along = k % (2 * ring) - ring;
                let (dx, dz) = match side {
                    0 => (along, -ring),
                    1 => (ring, along),
                    2 => (-along, ring),
                    _ => (-ring, -along),
                };
                let at = battle.snap_to_grid(type_id, near + FxVec3::from_ints(dx * step, 0, dz * step));
                if battle.can_place(type_id, at) && self.deposits.iter().all(|d| !d.within_xz(at, Fx::from_int(40))) {
                    return Some(at);
                }
            }
        }
        None
    }
}

ta_reborn_ai::export_computer_player!(Simple);
