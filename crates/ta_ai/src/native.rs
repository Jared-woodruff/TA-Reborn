//! The computer players over the game's own simulation: a [`Battle`] read from a `ta_sim::Sim`
//! (the catalogue made once for each computer player, the snapshot taken on its turn alone, the
//! simulation answering the [`Queries`]), and the public face that takes a `Sim` and gives the
//! simulation's `Command`s (`SkirmishAi::think`, the duty officer's).
//!
//! The battle read so is the simulation's as the computer player's side sees it, through the fog
//! of war (`take_snapshot`), in the simulation's order: a computer player decides as it did
//! reading the `Sim` itself, which it read so (by `Sim::seen_by`) all along.

use std::sync::Arc;

use ta_ai_api::{
    Abilities, Adjacency, AdjacencyBonus, Aura, Battle, Boost, Catalogue, CategorySet, Command, Contact, Economy, Enhancement, EnhancementDef, EnhancementFit, FeatureDef, GameData, Hit,
    Launch, Lists, MapFigures, MoveSpec, Occupant, PlacementError, Player, Queries, Region, RemoteView, Seen, SelfJob, Shield, Snapshot, Target, Toggle, Unit, UnitDef,
    UnitFlows, UnitId, UnitType, UnitTypes, WeaponDef, WeaponState, WeaponType, WeaponTypes,
};
use ta_ai_api::{Fx, FxVec3};
use ta_sim::Sim;
use ta_sim::world::MoveSpecExt;

use crate::{Difficulty, DutyOfficer, Persona, SkirmishAi};

// The figures the computer players' kit repeats are the simulation's.
const _: () = assert!(ta_ai_api::MAX_WEAPONS == ta_data::unit::MAX_WEAPONS);
const _: () = assert!(ta_ai_api::STRATEGIC_CLASS == ta_data::STRATEGIC_CLASS);
const _: () = assert!(ta_ai_api::MAX_STOCKPILE == ta_sim::combat::MAX_STOCKPILE);
const _: () = assert!(ta_ai_api::ADJACENCY_AFFECTS == ta_sim::unit::ADJACENCY_AFFECTS);

/// A computer player's view of the simulation: the catalogue, and the snapshot's buffers kept from
/// turn to turn (so a turn's snapshot allocates little). The game's computer players read the
/// battle through it, and so do those made as mods (`ta_ai_host`): the same battle either way.
#[derive(Default)]
pub struct Window {
    /// The simulation's tables the catalogue was made from (held, so a table put in their place is
    /// never taken for them: a test's types changed, say).
    made_from: Option<(Arc<ta_sim::UnitTypes>, Arc<ta_sim::WeaponTypes>, Arc<ta_data::GameData>, Arc<ta_ai_api::MapKeys>)>,
    catalogue: Arc<Catalogue>,
    snapshot: Snapshot,
}

impl Clone for Window {
    /// The catalogue (shared), not the last turn's snapshot: the next turn takes its own.
    fn clone(&self) -> Window {
        Window { made_from: self.made_from.clone(), catalogue: self.catalogue.clone(), snapshot: Snapshot::default() }
    }
}

impl Window {
    /// Takes the battle as `sim` has it now, as player `eyes` sees it (none: the whole battle, for
    /// a test's look inside); the catalogue made again if its tables are others.
    pub fn take(&mut self, sim: &Sim, eyes: Option<u8>) {
        let fresh = self.made_from.as_ref().is_some_and(|(t, w, d, k)| {
            Arc::ptr_eq(t, &sim.types) && Arc::ptr_eq(w, &sim.weapon_types) && Arc::ptr_eq(d, &sim.data) && Arc::ptr_eq(k, &sim.map_keys)
        });
        if !fresh {
            let mut made = catalogue(&sim.types, &sim.weapon_types, &sim.data);
            made.map_keys = (*sim.map_keys).clone();
            self.catalogue = Arc::new(made);
            self.made_from = Some((sim.types.clone(), sim.weapon_types.clone(), sim.data.clone(), sim.map_keys.clone()));
        }
        take_snapshot(&mut self.snapshot, sim, eyes);
    }

    /// The battle last taken from `sim`, its queries answered by `queries`.
    pub fn battle<'s>(&'s self, sim: &'s Sim, queries: &'s dyn Queries) -> Battle<'s> {
        let lists = Lists { features: &sim.features, start_spots: &sim.start_spots, priority_targets: sim.priority_targets() };
        Battle::new(&self.catalogue, &self.snapshot, lists, queries)
    }

    /// The catalogue last made (empty before the first [`Window::take`]).
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }

    /// The snapshot last taken. (The battle's lists, its features, start spots and priority
    /// targets, are `sim`'s own: [`Window::battle`] borrows them.)
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }
}

/// The simulation answering a computer player's questions, as player `eyes`'s side may ask them
/// (none: everything, for a test's look inside): about units, what a player sees of those in sight
/// (its own side's and the enemy's: [`SimQueries::known`]), what only their owners know about its
/// own side's ([`SimQueries::ours`]), a mission's rules about those it sees or senses on radar or
/// sonar ([`SimQueries::sensed`]); about sight, its own side's alone. Asked after anything else, it
/// answers as for nothing there.
pub struct SimQueries<'a> {
    pub sim: &'a Sim,
    pub eyes: Option<u8>,
}

impl<'a> SimQueries<'a> {
    /// The unit, if `eyes`'s side sees it (its own and its allies' always).
    fn known(&self, unit: UnitId) -> Option<&'a ta_sim::Unit> {
        let u = self.sim.unit(unit)?;
        self.eyes.is_none_or(|me| self.sim.seen_by(u, me) == Seen::Visible).then_some(u)
    }

    /// The unit, if `eyes`'s side sees it or has it on radar or sonar.
    fn sensed(&self, unit: UnitId) -> Option<&'a ta_sim::Unit> {
        let u = self.sim.unit(unit)?;
        self.eyes.is_none_or(|me| self.sim.seen_by(u, me) != Seen::Hidden).then_some(u)
    }

    /// The unit, if it is of `eyes`'s side (its own or an ally's).
    fn ours(&self, unit: UnitId) -> Option<&'a ta_sim::Unit> {
        let u = self.sim.unit(unit)?;
        self.eyes.is_none_or(|me| self.sim.allied(me, u.owner)).then_some(u)
    }

    /// Whether `player` is of `eyes`'s side (whose sight it may ask after).
    fn our_side(&self, player: u8) -> bool {
        self.eyes.is_none_or(|me| self.sim.allied(me, player))
    }

    /// Where a shot at `target` goes, if `eyes`'s side may ask after it: a unit it sees, or a
    /// place (not a projectile).
    fn aimed_at(&self, target: Target) -> Option<FxVec3> {
        match target {
            Target::Unit(id) => self.known(id).map(|u| u.pos),
            Target::Ground(p) => Some(p),
            Target::Projectile(_) => None,
        }
    }

    /// The ground [`Queries::clear_shot`] looks at, for a sandbox to charge: a look every 16 px of
    /// the way from `unit` to `target`, for each of its weapons; nothing where it is not its side's
    /// to ask (the answer is false at once).
    pub fn clear_shot_work(&self, unit: UnitId, target: Target) -> u64 {
        let (Some(u), Some(to)) = (self.ours(unit), self.aimed_at(target)) else { return 0 };
        let weapons = u.weapon_slots(self.sim.types.get(u.type_id)).iter().flatten().count() as u64;
        let looks = (u.pos.distance_xz(to) / Fx::from_int(16)).to_int().max(0) as u64 + 1;
        weapons * looks
    }
}

impl SkirmishAi {
    pub fn new(player: u8, sim: &Sim, difficulty: Difficulty) -> SkirmishAi {
        SkirmishAi::with_persona(player, sim, difficulty, Persona::Balanced)
    }

    /// A computer player of a persona ([`Persona::Random`]: one drawn from the game's seed).
    pub fn with_persona(player: u8, sim: &Sim, difficulty: Difficulty, persona: Persona) -> SkirmishAi {
        let mut window = Window::default();
        let queries = SimQueries { sim, eyes: Some(player) };
        window.take(sim, Some(player));
        let mut ai = SkirmishAi::start(player, &window.battle(sim, &queries), difficulty, persona);
        ai.window = Some(window);
        ai
    }

    /// Returns this tick's commands (none but on its turn: the battle is read then alone).
    pub fn think(&mut self, sim: &Sim) -> Vec<ta_sim::Command> {
        self.think_when(sim, crate::Schedule::Staggered)
    }

    /// Returns this tick's commands, its turns as `schedule` has them (as the game thinks a
    /// module's of that schedule; the game's own think on [`Schedule::Staggered`]'s).
    ///
    /// [`Schedule::Staggered`]: crate::Schedule::Staggered
    pub fn think_when(&mut self, sim: &Sim, schedule: crate::Schedule) -> Vec<ta_sim::Command> {
        let defeated = sim.players.get(self.player as usize).is_none_or(|p| p.defeated);
        if !schedule.turn(self.player, sim.tick, sim.players.len(), defeated) {
            return Vec::new();
        }
        let mut window = self.window.take().unwrap_or_default();
        let queries = SimQueries { sim, eyes: Some(self.player) };
        window.take(sim, Some(self.player));
        let out = self.think_on(&window.battle(sim, &queries));
        self.window = Some(window);
        out.into_iter().map(to_sim).collect()
    }
}

impl DutyOfficer {
    /// An officer for `player`, with nobody on duty yet.
    pub fn new(player: u8, sim: &Sim) -> DutyOfficer {
        let mut window = Window::default();
        let queries = SimQueries { sim, eyes: Some(player) };
        window.take(sim, Some(player));
        let mut officer = DutyOfficer::start(player, &window.battle(sim, &queries));
        officer.ai.window = Some(window);
        officer
    }

    /// Whether a unit can take a duty: a constructor that moves (factories and nano towers
    /// cannot). (`DutyOfficer::serves` on the simulation's own unit.)
    pub fn can_serve(sim: &Sim, unit: &ta_sim::Unit) -> bool {
        let t = sim.unit_type(unit);
        t.is_builder && t.locomotion != ta_sim::Locomotion::Static
    }

    /// Puts back the duties [`DutyOfficer::export`] wrote, on the units of ours that are still there,
    /// finished and able to serve; how many were put back.
    pub fn import(&mut self, sim: &Sim, bytes: &[u8]) -> usize {
        let mut window = self.ai.window.take().unwrap_or_default();
        let queries = SimQueries { sim, eyes: Some(self.player()) };
        window.take(sim, Some(self.player()));
        let put = self.import_on(&window.battle(sim, &queries), bytes);
        self.ai.window = Some(window);
        put
    }

    /// This tick's orders for the units on duty (and for no one else): the battle is read on its
    /// turn alone, and only with someone on duty.
    pub fn think(&mut self, sim: &Sim) -> Vec<ta_sim::Command> {
        if !SkirmishAi::turn(self.player(), sim.tick, sim.players.len(), false) {
            return Vec::new();
        }
        if self.is_empty() {
            // (As `think_on` does with nobody on duty.)
            self.keep_to_duties();
            return Vec::new();
        }
        let mut window = self.ai.window.take().unwrap_or_default();
        let queries = SimQueries { sim, eyes: Some(self.player()) };
        window.take(sim, Some(self.player()));
        let out = self.think_on(&window.battle(sim, &queries));
        self.ai.window = Some(window);
        out.into_iter().map(to_sim).collect()
    }
}

/// A computer player's command as the simulation takes it.
pub fn to_sim(c: Command) -> ta_sim::Command {
    match c {
        Command::Order { player, units, order, queue } => ta_sim::Command::Order { player, units, order, queue },
        Command::Produce { player, factory, type_id, count } => ta_sim::Command::Produce { player, factory, type_id, count },
        Command::SetRally { player, factory, pos } => ta_sim::Command::SetRally { player, factory, pos },
        Command::SetActive { player, units, on } => ta_sim::Command::SetActive { player, units, on },
        Command::SetStates { player, units, fire, movement } => ta_sim::Command::SetStates { player, units, fire, movement },
        Command::SelfDestruct { player, units } => ta_sim::Command::SelfDestruct { player, units },
        Command::Share { player, to, metal, energy } => ta_sim::Command::Share { player, to, metal, energy },
        Command::Signal { player, kind, at } => ta_sim::Command::Signal { player, kind, at },
        Command::SetToggle { player, units, on } => ta_sim::Command::SetToggle { player, units, on },
    }
}

// ---- The catalogue ------------------------------------------------------------------------

fn catalogue(types: &ta_sim::UnitTypes, weapon_types: &ta_sim::WeaponTypes, data: &ta_data::GameData) -> Catalogue {
    Catalogue {
        types: UnitTypes { types: types.types.iter().map(|t| unit_type(t, types, data)).collect() },
        weapon_types: WeaponTypes { types: weapon_types.types.iter().map(weapon_type).collect() },
        data: GameData { features: data.features.iter().map(feature_def).collect() },
        map_keys: Default::default(),
    }
}

fn unit_type(t: &ta_sim::UnitType, types: &ta_sim::UnitTypes, data: &ta_data::GameData) -> UnitType {
    UnitType {
        id: t.id,
        name: t.name.clone(),
        def: UnitDef {
            is_commander: t.def.is_commander,
            can_reclaim: t.def.can_reclaim,
            kamikaze: t.def.kamikaze,
            floater: t.def.floater,
            min_water_depth: t.def.min_water_depth,
            category: t.def.category.clone(),
            enhancements: t.def.enhancements.iter().map(|e| EnhancementDef { id: e.id.clone(), name: e.name.clone() }).collect(),
        },
        locomotion: t.locomotion,
        footprint: t.footprint,
        radius: t.radius,
        max_health: t.max_health,
        max_speed: t.max_speed,
        waterline: t.waterline,
        build_time: t.build_time,
        cost_metal: t.cost_metal,
        cost_energy: t.cost_energy,
        worker_rate: t.worker_rate,
        work_rate: t.work_rate,
        build_distance: t.build_distance,
        sight: t.sight,
        radar: t.radar,
        weapons: t.weapons,
        stockpile: t.stockpile,
        energy_make: t.energy_make,
        metal_make: t.metal_make,
        energy_use: t.energy_use,
        extracts_metal: t.extracts_metal,
        makes_metal: t.makes_metal,
        energy_storage: t.energy_storage,
        metal_storage: t.metal_storage,
        wind_generator: t.wind_generator,
        tidal_generator: t.tidal_generator,
        build_options: t.build_options.clone(),
        ai_build_options: t.ai_build_options.clone(),
        is_builder: t.is_builder,
        is_factory: t.is_factory,
        needs_geo: t.needs_geo,
        category_mask: t.category_mask,
        bad_target_mask: t.bad_target_mask,
        hover_attack: t.hover_attack,
        transport_capacity: t.transport_capacity,
        transport_size: t.transport_size,
        transport_slots: t.transport_slots.clone(),
        transport_class: t.transport_class,
        mobile_factory: t.mobile_factory,
        build_standing: t.build_standing,
        upgrades_to: t.upgrades_to,
        enhancements: t.enhancements.iter().map(enhancement).collect(),
        adjacency: t.adjacency.iter().map(adjacency_bonus).collect(),
        adjacency_size: t.adjacency_size,
        abilities: abilities(&t.abilities),
        move_spec: MoveSpec::for_type(t, &data.move_classes),
        makes_units: types.makes_units(t),
        upgrade_chain: types.upgrade_chain(t.id),
    }
}

fn enhancement(e: &ta_sim::defs::Enhancement) -> Enhancement {
    Enhancement {
        slot: e.slot,
        prerequisite: e.prerequisite,
        cost_metal: e.cost_metal,
        cost_energy: e.cost_energy,
        build_work: e.build_work,
        max_health: e.max_health,
        heal_rate: e.heal_rate,
        work_rate: e.work_rate,
        worker_rate: e.worker_rate,
        sight: e.sight,
        radar: e.radar,
        sonar: e.sonar,
        build_options: e.build_options.clone(),
        weapons: e.weapons,
        stockpile: e.stockpile,
        abilities: abilities(&e.abilities),
        metal_make: e.metal_make,
        energy_make: e.energy_make,
        upkeep: e.upkeep,
    }
}

fn abilities(a: &ta_sim::defs::Abilities) -> Abilities {
    Abilities {
        toggle: a.toggle.as_ref().map(|t| Toggle { weapons: t.weapons, stockpile: t.stockpile, speed: t.speed }),
        radar_jam: a.radar_jam,
        sonar_jam: a.sonar_jam,
        radar_field: a.radar_field,
        sonar_field: a.sonar_field,
        remote_view: a.remote_view.map(|r| RemoteView { radius: r.radius, energy: r.energy }),
        aura: a.aura.map(|r| Aura { radius: r.radius, rate: r.rate, share: r.share }),
        shield: a.shield.map(|s| Shield { health: s.health, regen: s.regen, regen_delay: s.regen_delay, recharge: s.recharge, radius: s.radius, height: s.height, energy: s.energy }),
    }
}

fn adjacency_bonus(b: &ta_sim::defs::AdjacencyBonus) -> AdjacencyBonus {
    AdjacencyBonus { affect: adjacency_affect(b.affect), add: b.add, size: b.size, category: b.category }
}

fn adjacency_affect(a: ta_data::AdjacencyAffect) -> ta_ai_api::AdjacencyAffect {
    ta_ai_api::AdjacencyAffect::ALL[a.index()]
}

/// A weapon that uses up the unit firing it (`diesonhit`), as the computer players reckon it (ticks):
/// by what it does in ten seconds, as any other, and that is one shot of it.
const SPENT: u32 = 300;

fn weapon_type(w: &ta_sim::WeaponType) -> WeaponType {
    WeaponType {
        id: w.id,
        name: w.name.clone(),
        range: w.range,
        reload_ticks: if w.def.dies_on_hit { w.reload_ticks.max(SPENT) } else { w.reload_ticks },
        velocity: w.velocity,
        aoe_radius: w.aoe_radius,
        edge_effectiveness: w.edge_effectiveness,
        default_damage: w.default_damage,
        burst: w.burst,
        burst_ticks: w.burst_ticks,
        trajectory: w.trajectory,
        energy_per_shot: w.energy_per_shot,
        metal_per_shot: w.metal_per_shot,
        to_air: w.to_air,
        hits_air: w.hits_air,
        hits_ground: w.hits_ground,
        water: w.water,
        torpedo: w.torpedo,
        command_fire: w.command_fire,
        vlaunch: w.vlaunch,
        paralyzer: w.paralyzer,
        line_of_sight: w.line_of_sight,
        min_range: w.min_range,
        def: WeaponDef {
            name: w.def.name.clone(),
            stockpile: w.def.stockpile,
            command_fire: w.def.command_fire,
            interceptor: w.def.interceptor,
            targetable: w.def.targetable,
            fire_submersed: w.def.fire_submersed,
            intercepts: w.def.interceptor_classes(),
            targetable_by: w.def.targetable_classes(),
        },
        coverage: w.interceptor_coverage(),
        nuclear: w.nuclear_launch(),
    }
}

fn feature_def(f: &ta_data::FeatureDef) -> FeatureDef {
    FeatureDef {
        name: f.name.clone(),
        footprint_x: f.footprint_x,
        footprint_z: f.footprint_z,
        blocking: f.blocking,
        indestructible: f.indestructible,
        reclaimable: f.reclaimable,
        auto_reclaimable: f.auto_reclaimable,
        metal: f.metal,
        energy: f.energy,
        geothermal: f.geothermal,
        metal_deposit: f.is_metal_deposit(),
    }
}

// ---- The snapshot -------------------------------------------------------------------------

/// Takes what changes in `sim` into `s`, keeping its buffers: as player `eyes` sees it (its own
/// units and its allies', the enemy's in sight as a player sees them, those on radar alone as
/// contacts; its side's signals; no enemy's economy), or all of it.
fn take_snapshot(s: &mut Snapshot, sim: &Sim, eyes: Option<u8>) {
    let enemy = |owner: u8| eyes.is_some_and(|me| sim.is_enemy(me, owner));
    // (The hits since the snapshot last taken into it: its computer player's last turn.)
    let since = s.tick;
    s.tick = sim.tick;
    s.seed = sim.seed;
    s.wind = sim.wind;
    s.group_formations = sim.group_formations;
    s.ceasefire_left = sim.ceasefire_left();
    s.tidal_strength = sim.tidal_strength();
    s.map = MapFigures { width: sim.world.width, height: sim.world.height, sea_level: sim.world.sea_level, metal_world: sim.world.metal_world() };
    s.players.truncate(sim.players.len());
    for (k, p) in sim.players.iter().enumerate() {
        let economy = if enemy(p.index) { Economy::default() } else { economy(&p.economy) };
        let player = Player { index: p.index, team: p.team, start: p.start, economy, defeated: p.defeated };
        match s.players.get_mut(k) {
            Some(slot) => *slot = player,
            None => s.players.push(player),
        }
    }
    let slots = sim.unit_slots();
    s.units.truncate(slots.len());
    s.contacts.clear();
    s.hits.clear();
    for (k, slot) in slots.iter().enumerate() {
        // An enemy's: in sight, what a player sees of it; on radar alone, a contact (not once
        // dead: its blip goes); else nothing.
        let (shown, partly) = match slot {
            Some(u) if enemy(u.owner) => match sim.seen_by(u, eyes.unwrap_or_default()) {
                Seen::Visible => (Some(u), true),
                Seen::Radar => {
                    if !u.dead {
                        s.contacts.push(Contact { id: u.id, owner: u.owner, pos: u.pos, carried: u.carried_by.is_some() });
                    }
                    (None, false)
                }
                Seen::Hidden => (None, false),
            },
            u => (u.as_ref(), false),
        };
        match (s.units.get_mut(k), shown) {
            (Some(Some(mirror)), Some(u)) => fill_unit(mirror, u),
            (Some(mirror), from) => *mirror = from.map(new_unit),
            (None, from) => s.units.push(from.map(new_unit)),
        }
        // (What a factory has still to make, unit by unit: a squad's order is that many, `SquadSize`.)
        if let (Some(u), Some(Some(m))) = (shown.filter(|u| !u.factory_queue.is_empty()), s.units.get_mut(k)) {
            m.factory_queue.clear();
            m.factory_queue.extend(sim.units_to_come(u));
        }
        if partly && let Some(Some(m)) = s.units.get_mut(k) {
            hide_unseen(m);
            // (Its cargo: the units hanging from it, in sight with it, not those stowed inside.)
            let me = eyes.unwrap_or_default();
            m.cargo.retain(|&c| sim.unit(c).is_some_and(|c| sim.seen_by(c, me) == Seen::Visible));
        }
        // (Kills and experience the player's own units alone: its interface shows no other's rank.)
        if let Some(Some(m)) = s.units.get_mut(k)
            && eyes.is_some_and(|me| m.owner != me)
        {
            m.kills = 0;
            m.xp = Fx::ZERO;
        }
        if let Some(u) = slot
            && eyes.is_none_or(|me| u.owner == me)
            && u.last_hit_tick > since
        {
            // (Not itself: a fall, its own end.)
            let attacker = u.last_attacker.filter(|&a| a != u.id && known_attacker(sim, a, eyes));
            s.hits.push(Hit { unit: u.id, tick: u.last_hit_tick, weapon: u.last_weapon, attacker });
        }
    }
    // Its units gone since, destroyed or taken off the map: their last hits, which the simulation
    // keeps a while once their slots are empty (one destroyed at a blow is told the blow).
    for l in sim.lost.iter().filter(|l| eyes.is_none_or(|me| l.owner == me) && l.hit_tick > since) {
        let attacker = l.attacker.filter(|&a| a != l.id && known_attacker(sim, a, eyes));
        s.hits.push(Hit { unit: l.id, tick: l.hit_tick, weapon: l.weapon, attacker });
    }
    s.signals.clear();
    s.signals.extend(sim.signals.iter().filter(|g| !enemy(g.player)).copied());
    s.launches.clear();
    s.launches.extend(
        sim.projectiles
            .iter()
            .filter(|p| !p.dead && sim.weapon_types.get(p.weapon).nuclear_launch())
            .map(|p| Launch { owner_player: p.owner_player, weapon: p.weapon, pos: p.pos }),
    );
}

/// Whether player `eyes` may know who fired at its unit (all may, for none: a test's look inside):
/// a unit of its side, an enemy's in sight, or one on its radar or sonar (not once dead: its blip
/// goes), as its snapshot has them.
fn known_attacker(sim: &Sim, attacker: UnitId, eyes: Option<u8>) -> bool {
    let Some(a) = sim.unit(attacker) else { return false };
    let Some(me) = eyes else { return true };
    if !sim.is_enemy(me, a.owner) {
        return true;
    }
    match sim.seen_by(a, me) {
        Seen::Visible => true,
        Seen::Radar => !a.dead,
        Seen::Hidden => false,
    }
}

/// Of an enemy's unit in sight, what a player does not see: its orders and where they lead, its
/// factory's queue and rally points, its missiles in stock, its fire and move states, its weapons'
/// aims, its self-destruct timer, whoever drives it, what its neighbours give it.
/// Takes from an enemy's unit in sight what a player cannot see of it (empty, none, zero).
fn hide_unseen(m: &mut Unit) {
    m.orders.clear();
    m.path_goal = None;
    m.move_request = None;
    m.path_partial = false;
    m.factory_queue.clear();
    m.rally.clear();
    m.stockpile = 0;
    m.stockpile_progress = Fx::ZERO;
    m.fire_state = 0;
    m.move_state = 0;
    for w in &mut m.weapons {
        w.target = None;
    }
    m.self_destruct_at = None;
    m.direct_control = None;
    m.adjacency = None;
}

fn economy(e: &ta_sim::unit::Economy) -> Economy {
    Economy {
        metal: e.metal,
        energy: e.energy,
        metal_capacity: e.metal_capacity,
        energy_capacity: e.energy_capacity,
        metal_income: e.metal_income,
        energy_income: e.energy_income,
        metal_expense: e.metal_expense,
        energy_expense: e.energy_expense,
        build_factor: e.build_factor,
        metal_wanted: e.metal_wanted,
        energy_wanted: e.energy_wanted,
    }
}

fn new_unit(u: &ta_sim::Unit) -> Unit {
    Unit {
        direct_control: u.direct_control().map(|d| d.player),
        id: u.id,
        type_id: u.type_id,
        owner: u.owner,
        pos: u.pos,
        heading: u.heading,
        speed: u.speed,
        health: u.health,
        build_progress: u.build_progress,
        activated: u.activated,
        fire_state: u.fire_state,
        move_state: u.move_state,
        orders: u.orders.clone(),
        path_goal: u.path_goal,
        move_request: u.move_request,
        path_partial: u.path_partial,
        landed: u.landed,
        stockpile: u.stockpile,
        stockpile_progress: u.stockpile_progress,
        carried_by: u.carried_by,
        cargo: u.cargo.clone(),
        build: u.build,
        self_work: u.self_work(),
        enhancements: u.enhancements.clone(),
        boost: u.boost.as_deref().map(|b| Box::new(boost(b))),
        adjacency: u.adjacency.as_deref().map(|a| Box::new(Adjacency { change: a.change, from: a.from.clone() })),
        factory_queue: u.factory_queue.clone(),
        rally: u.rally.clone(),
        factory: u.factory,
        yard: u.yard.clone(),
        weapons: std::array::from_fn(|k| WeaponState { target: u.weapons[k].target }),
        dead: u.dead,
        self_destruct_at: u.self_destruct_at,
        toggled: u.toggled,
        drone_of: u.drone_of,
        kills: u.kills.min(u64::from(u32::MAX)) as u32,
        xp: u.xp,
    }
}

/// [`new_unit`] into a unit already there, its lists' room kept.
fn fill_unit(m: &mut Unit, u: &ta_sim::Unit) {
    let Unit {
        direct_control,
        id,
        type_id,
        owner,
        pos,
        heading,
        speed,
        health,
        build_progress,
        activated,
        fire_state,
        move_state,
        orders,
        path_goal,
        move_request,
        path_partial,
        landed,
        stockpile,
        stockpile_progress,
        carried_by,
        cargo,
        build,
        self_work,
        enhancements,
        boost: boosted,
        adjacency,
        factory_queue,
        rally,
        factory,
        yard,
        weapons,
        dead,
        self_destruct_at,
        toggled,
        drone_of,
        kills,
        xp,
    } = m;
    *direct_control = u.direct_control().map(|d| d.player);
    *id = u.id;
    *type_id = u.type_id;
    *owner = u.owner;
    *pos = u.pos;
    *heading = u.heading;
    *speed = u.speed;
    *health = u.health;
    *build_progress = u.build_progress;
    *activated = u.activated;
    *fire_state = u.fire_state;
    *move_state = u.move_state;
    orders.clone_from(&u.orders);
    *path_goal = u.path_goal;
    *move_request = u.move_request;
    *path_partial = u.path_partial;
    *landed = u.landed;
    *stockpile = u.stockpile;
    *stockpile_progress = u.stockpile_progress;
    *carried_by = u.carried_by;
    cargo.clone_from(&u.cargo);
    *build = u.build;
    *self_work = u.self_work();
    enhancements.clone_from(&u.enhancements);
    match (boosted.as_deref_mut(), u.boost.as_deref()) {
        (Some(m), Some(b)) => fill_boost(m, b),
        (_, b) => *boosted = b.map(|b| Box::new(boost(b))),
    }
    match (adjacency.as_deref_mut(), u.adjacency.as_deref()) {
        (Some(m), Some(a)) => {
            m.change = a.change;
            m.from.clone_from(&a.from);
        }
        (_, a) => *adjacency = a.map(|a| Box::new(Adjacency { change: a.change, from: a.from.clone() })),
    }
    factory_queue.clone_from(&u.factory_queue);
    rally.clone_from(&u.rally);
    *factory = u.factory;
    yard.clone_from(&u.yard);
    for (m, w) in weapons.iter_mut().zip(u.weapons.all()) {
        m.target = w.target;
    }
    *dead = u.dead;
    *self_destruct_at = u.self_destruct_at;
    *toggled = u.toggled;
    *drone_of = u.drone_of;
    *kills = u.kills.min(u64::from(u32::MAX)) as u32;
    *xp = u.xp;
}

fn boost(b: &ta_sim::Boost) -> Boost {
    Boost {
        max_health: b.max_health,
        work_rate: b.work_rate,
        worker_rate: b.worker_rate,
        weapons: b.weapons,
        stockpile: b.stockpile,
        build_options: b.build_options.clone(),
        ai_build_options: b.ai_build_options.clone(),
    }
}

fn fill_boost(m: &mut Boost, b: &ta_sim::Boost) {
    m.max_health = b.max_health;
    m.work_rate = b.work_rate;
    m.worker_rate = b.worker_rate;
    m.weapons = b.weapons;
    m.stockpile = b.stockpile;
    m.build_options.clone_from(&b.build_options);
    m.ai_build_options.clone_from(&b.ai_build_options);
}

// ---- The queries --------------------------------------------------------------------------

impl Queries for SimQueries<'_> {
    fn component(&self, spec: &MoveSpec, anchor: (i32, i32)) -> Region {
        self.sim.world.component(spec, anchor)
    }

    // (The row whole, as the simulation keeps it: asked cell by cell, each cell looked its spec's
    // regions up again, a million times for a sweep of the largest maps, and the turn that charted
    // a fleet's sea there took over ten milliseconds.)
    fn component_row(&self, spec: &MoveSpec, z: i32, width: u32, row: &mut Vec<Region>) {
        row.clear();
        match self.sim.world.component_row(spec, z).filter(|r| r.len() == width as usize) {
            Some(r) => row.extend_from_slice(r),
            None => row.extend((0..width as i32).map(|x| self.component(spec, (x, z)))),
        }
    }

    fn passable(&self, spec: &MoveSpec, anchor: (i32, i32), ignore: Option<u32>) -> bool {
        self.sim.world.passable(spec, anchor, ignore)
    }

    fn region_within(&self, spec: &MoveSpec, region: Region, anchor: (i32, i32), slack: i32) -> bool {
        self.sim.world.region_within(spec, region, anchor, slack)
    }

    fn nearest_in_component(&self, spec: &MoveSpec, region: Region, goal: (i32, i32), max_radius: i32) -> Option<(i32, i32)> {
        self.sim.world.nearest_in_component(spec, region, goal, max_radius)
    }

    fn occupant(&self, cx: i32, cz: i32) -> Occupant {
        self.sim.world.occupant(cx, cz)
    }

    fn building_at(&self, cx: i32, cz: i32) -> Option<u32> {
        self.sim.world.building_at(cx, cz)
    }

    fn metal_under(&self, origin: (i32, i32), fp: (u32, u32)) -> i64 {
        self.sim.world.metal_under(origin, fp)
    }

    fn ore_under(&self, origin: (i32, i32), fp: (u32, u32)) -> bool {
        self.sim.world.ore_under(origin, fp)
    }

    fn height_at(&self, x: Fx, z: Fx) -> Fx {
        self.sim.world.height_at(x, z)
    }

    fn depth_at(&self, x: Fx, z: Fx) -> Fx {
        self.sim.world.depth_at(x, z)
    }

    fn anchor_to_pos(&self, anchor: (i32, i32), fp: (u32, u32)) -> FxVec3 {
        self.sim.world.anchor_to_pos(anchor, fp)
    }

    fn way_blockers(&self, spec: &MoveSpec, from: FxVec3, to: FxVec3) -> Vec<usize> {
        self.sim.way_blockers(spec, from, to)
    }

    fn is_enemy(&self, a: u8, b: u8) -> bool {
        self.sim.is_enemy(a, b)
    }

    fn allied(&self, a: u8, b: u8) -> bool {
        self.sim.allied(a, b)
    }

    fn vision_slot(&self, player: u8) -> u8 {
        self.sim.vision_slot(player)
    }

    fn flags_at(&self, slot: u8, pos: FxVec3) -> u8 {
        if self.eyes.is_some_and(|me| self.sim.vision_slot(me) != slot) {
            return 0;
        }
        self.sim.vision.flags_at(slot, pos)
    }

    fn seen_by(&self, unit: UnitId, player: u8) -> Seen {
        if !self.our_side(player) {
            return Seen::Hidden;
        }
        self.sim.unit(unit).map_or(Seen::Hidden, |u| self.sim.seen_by(u, player))
    }

    fn in_sight(&self, player: u8, pos: FxVec3) -> bool {
        self.our_side(player) && self.sim.in_sight(player, pos)
    }

    fn enemy_centre(&self, player: u8, buildings: bool) -> Option<FxVec3> {
        if !self.our_side(player) {
            return None;
        }
        let sim = self.sim;
        let pts: Vec<FxVec3> = sim
            .units()
            .filter(|u| sim.is_enemy(player, u.owner) && !sim.ai_ignores(u.id))
            .filter(|u| !buildings || sim.unit_type(u).locomotion == ta_sim::Locomotion::Static)
            .map(|u| u.pos)
            .collect();
        (!pts.is_empty()).then(|| {
            let n = pts.len() as i64;
            let sum = pts.iter().fold(FxVec3::ZERO, |a, &p| a + p);
            FxVec3::new(sum.x / n, Fx::ZERO, sum.z / n)
        })
    }

    fn explored(&self, player: u8, pos: FxVec3) -> bool {
        self.our_side(player) && self.sim.explored(player, pos)
    }

    /// (By its own side too: `OnlySide`.)
    fn is_allowed(&self, type_id: usize) -> bool {
        self.eyes.map_or_else(|| self.sim.is_allowed(type_id), |me| self.sim.may_build(me, type_id))
    }

    fn ai_ignores(&self, unit: UnitId) -> bool {
        self.sensed(unit).is_some() && self.sim.ai_ignores(unit)
    }

    fn runs_mission_script(&self, unit: UnitId) -> bool {
        self.sensed(unit).is_some() && self.sim.runs_mission_script(unit)
    }

    fn is_priority_target(&self, unit: UnitId) -> bool {
        self.sensed(unit).is_some() && self.sim.is_priority_target(unit)
    }

    fn build_priority(&self, player: u8) -> Vec<usize> {
        if !self.our_side(player) {
            return Vec::new();
        }
        self.sim.build_priority(player).collect()
    }

    fn categories(&self, list: &str) -> CategorySet {
        self.sim.types.categories(list)
    }

    fn can_place(&self, type_id: usize, pos: FxVec3) -> bool {
        self.sim.can_place(type_id, pos)
    }

    fn snap_to_grid(&self, type_id: usize, pos: FxVec3) -> FxVec3 {
        self.sim.snap_to_grid(type_id, pos)
    }

    fn placement_error_without(&self, type_id: usize, pos: FxVec3, gone: UnitId) -> Option<PlacementError> {
        match self.ours(gone) {
            Some(_) => self.sim.placement_error_without(type_id, pos, gone),
            None => self.sim.placement_error(type_id, pos),
        }
    }

    fn reclaim_value(&self, def: usize) -> (Fx, Fx) {
        self.sim.reclaim_value(def)
    }

    fn next_upgrade(&self, unit: UnitId) -> Option<usize> {
        self.ours(unit).and_then(|u| self.sim.next_upgrade(u))
    }

    fn self_work_progress(&self, unit: UnitId) -> Option<(SelfJob, Fx)> {
        self.ours(unit).and_then(|u| self.sim.self_work_progress(u))
    }

    fn room_to_become(&self, unit: UnitId, to: usize) -> bool {
        self.ours(unit).is_some() && self.sim.room_to_become(unit, to)
    }

    fn enhancement_fit(&self, unit: UnitId, index: u16) -> EnhancementFit {
        self.ours(unit).map_or(EnhancementFit::No, |u| match self.sim.enhancement_fit(u, index) {
            ta_sim::EnhancementFit::Free { replaces } => EnhancementFit::Free { replaces },
            ta_sim::EnhancementFit::Installed => EnhancementFit::Installed,
            ta_sim::EnhancementFit::Installing => EnhancementFit::Installing,
            ta_sim::EnhancementFit::Needs(other) => EnhancementFit::Needs(other),
            ta_sim::EnhancementFit::No => EnhancementFit::No,
        })
    }

    fn adjacency_bonus(&self, giver: usize, receiver: UnitId) -> ([Fx; ta_ai_api::ADJACENCY_AFFECTS], u8) {
        self.ours(receiver).map_or(([Fx::ZERO; ta_ai_api::ADJACENCY_AFFECTS], 0), |u| self.sim.adjacency_bonus(giver, u))
    }

    fn can_toggle(&self, unit: UnitId) -> bool {
        self.ours(unit).is_some_and(|u| self.sim.can_toggle(u))
    }

    fn unit_flows(&self, unit: UnitId) -> UnitFlows {
        self.ours(unit).map_or_else(UnitFlows::default, |u| {
            let f = self.sim.unit_flows(u);
            UnitFlows { metal_make: f.metal_make, metal_use: f.metal_use, energy_make: f.energy_make, energy_use: f.energy_use }
        })
    }

    fn stands_still(&self, unit: UnitId) -> bool {
        self.known(unit).is_some_and(|u| self.sim.stands_still(u))
    }

    fn being_taken_apart(&self, unit: UnitId) -> bool {
        self.known(unit).is_some_and(|u| self.sim.being_taken_apart(u))
    }

    fn submerged(&self, unit: UnitId) -> bool {
        self.known(unit).is_some_and(|u| self.sim.submerged(u))
    }

    fn submerged_at(&self, type_id: usize, pos: FxVec3) -> bool {
        self.sim.submerged_at(type_id, pos)
    }

    fn in_water(&self, unit: UnitId) -> bool {
        self.known(unit).is_some_and(|u| self.sim.in_water(u))
    }

    fn in_water_at(&self, type_id: usize, pos: FxVec3) -> bool {
        self.sim.in_water_at(type_id, pos)
    }

    fn keeps_to_own_targets(&self, type_id: usize, slot: usize, weapon: usize, target_type: usize, owner: u8) -> bool {
        self.sim.keeps_to_own_targets(self.sim.types.get(type_id), slot, self.sim.weapon_types.get(weapon), target_type, owner)
    }

    fn clear_shot(&self, unit: UnitId, target: Target) -> bool {
        self.aimed_at(target).is_some() && self.ours(unit).is_some_and(|u| self.sim.clear_shot(u, target))
    }
}

/// The battle as `sim` has it now, for a test of the computer players' insides (its window kept
/// for good: a test's battles are small; the catalogue made once for the same tables).
#[cfg(test)]
pub(crate) fn w(sim: &Sim) -> Battle<'_> {
    thread_local! {
        static LAST: std::cell::RefCell<Window> = std::cell::RefCell::new(Window::default());
    }
    let window: &mut Window = Box::leak(Box::new(LAST.with(|last| last.borrow().clone())));
    window.take(sim, None);
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        last.made_from = window.made_from.clone();
        last.catalogue = window.catalogue.clone();
    });
    let window: &Window = window;
    let queries: &SimQueries = Box::leak(Box::new(SimQueries { sim, eyes: None }));
    window.battle(sim, queries)
}

/// A computer player's commands as the simulation takes them, for a test.
#[cfg(test)]
pub(crate) fn sim_cmds(out: &[Command]) -> Vec<ta_sim::Command> {
    out.iter().cloned().map(to_sim).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the kit works out itself of the types it mirrors (carrying, fitting passengers into
    /// slots, planes, toggled weapons, bubbles) is what the simulation does, for every type of
    /// the installed game.
    #[test]
    fn the_mirrored_rules_are_the_simulations() {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        let data = ta_data::GameData::load(&vfs);
        let types = ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p));
        let weapons = ta_sim::WeaponTypes::compile(&data);
        let cat = catalogue(&types, &weapons, &data);
        let classes: [&[u32]; 8] = [&[1], &[1, 1], &[2], &[1, 2], &[2, 1], &[3], &[2, 2], &[1, 1, 1, 1]];
        let (mut carriers, mut toggles) = (0, 0);
        for t in &types.types {
            let m = cat.types.get(t.id);
            assert_eq!(m.is_plane(), t.is_plane(), "{}", t.name);
            assert_eq!(m.has_slots(), t.has_slots(), "{}", t.name);
            for c in classes {
                assert_eq!(m.fits(c), t.fits(c), "{} {c:?}", t.name);
            }
            if t.transport_capacity > 0 {
                carriers += 1;
                for o in &types.types {
                    assert_eq!(m.can_carry(cat.types.get(o.id)), t.can_carry(o), "{} {}", t.name, o.name);
                }
            }
            let abilities = std::iter::once((&t.abilities, &m.abilities)).chain(t.enhancements.iter().zip(&m.enhancements).map(|(e, me)| (&e.abilities, &me.abilities)));
            for (a, ma) in abilities {
                if let (Some(toggle), Some(mt)) = (&a.toggle, &ma.toggle) {
                    toggles += 1;
                    let (mut sim_slots, mut kit_slots) = (t.weapons, m.weapons);
                    toggle.apply(&mut sim_slots);
                    mt.apply(&mut kit_slots);
                    assert_eq!(sim_slots, kit_slots, "{}", t.name);
                }
                assert_eq!(a.toggle.is_some(), ma.toggle.is_some(), "{}", t.name);
                assert_eq!(a.shield.as_ref().map(|s| s.bubble()), ma.shield.as_ref().map(|s| s.bubble()), "{}", t.name);
            }
        }
        eprintln!("{} types, {carriers} transports, {toggles} toggles", types.types.len());
    }

    /// The kit's adjacency affects are the game data's, in its order.
    #[test]
    fn the_adjacency_affects_are_the_game_datas() {
        assert_eq!(ta_data::AdjacencyAffect::ALL.len(), ta_ai_api::AdjacencyAffect::ALL.len());
        for (k, a) in ta_data::AdjacencyAffect::ALL.into_iter().enumerate() {
            assert_eq!(a.index(), k);
            assert_eq!(adjacency_affect(a).index(), k);
        }
    }
}
