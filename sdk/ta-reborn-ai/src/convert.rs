// The conversions between the game's computer-player types (`ta_ai_api`, named `api` here) and
// the WIT contract's (`wit`): one file, compiled by the kit over wit-bindgen's types (a module's
// side) and by the game over wasmtime's (`crates/ta_ai_host`), each including it where `api` and
// `wit` name its own (both generators give a WIT type the same Rust shape).
//
// Lossless both ways: ids (`usize`) travel as `u32`, fixed arrays as lists of their length (a
// shorter list is padded with nothing, a longer one cut).

/// From the contract's types to the game's.
#[allow(dead_code)]
pub mod to_api {
    use super::{api, wit};
    use api::{Fx, FxVec3};

    pub fn fx(v: wit::Fx) -> Fx {
        Fx(v)
    }

    pub fn vec3(v: wit::Vec3) -> FxVec3 {
        FxVec3 { x: Fx(v.x), y: Fx(v.y), z: Fx(v.z) }
    }

    pub fn unit_id(v: wit::UnitId) -> api::UnitId {
        api::UnitId { slot: v.slot, generation: v.generation }
    }

    pub fn unit_ids(v: Vec<wit::UnitId>) -> Vec<api::UnitId> {
        v.into_iter().map(unit_id).collect()
    }

    pub fn ids(v: Vec<u32>) -> Vec<usize> {
        v.into_iter().map(|i| i as usize).collect()
    }

    /// A fixed array from a list (padded with `T::default()`, cut at `N`).
    pub fn array<W, T: Copy + Default, const N: usize>(v: Vec<W>, f: impl Fn(W) -> T) -> [T; N] {
        let mut out = [T::default(); N];
        for (slot, w) in out.iter_mut().zip(v) {
            *slot = f(w);
        }
        out
    }

    pub fn weapon_slots(v: Vec<Option<u32>>) -> [Option<usize>; api::MAX_WEAPONS] {
        array(v, |w| w.map(|w| w as usize))
    }

    pub fn category_set(v: wit::CategorySet) -> api::CategorySet {
        let (a, b, c, d) = v.words;
        api::CategorySet::from_words([a, b, c, d])
    }

    pub fn move_spec(v: wit::MoveSpec) -> api::MoveSpec {
        api::MoveSpec { footprint: v.footprint, max_slope: v.max_slope, max_depth: v.max_depth, min_depth: v.min_depth, hover: v.hover }
    }

    pub fn locomotion(v: wit::Locomotion) -> api::Locomotion {
        match v {
            wit::Locomotion::Static => api::Locomotion::Static,
            wit::Locomotion::Ground => api::Locomotion::Ground,
            wit::Locomotion::Hover => api::Locomotion::Hover,
            wit::Locomotion::Naval => api::Locomotion::Naval,
            wit::Locomotion::Air => api::Locomotion::Air,
        }
    }

    pub fn trajectory(v: wit::Trajectory) -> api::Trajectory {
        match v {
            wit::Trajectory::Straight => api::Trajectory::Straight,
            wit::Trajectory::Ballistic => api::Trajectory::Ballistic,
            wit::Trajectory::Guided => api::Trajectory::Guided,
            wit::Trajectory::Dropped => api::Trajectory::Dropped,
        }
    }

    pub fn target(v: wit::Target) -> api::Target {
        match v {
            wit::Target::Projectile(p) => api::Target::Projectile(p),
            wit::Target::Unit(u) => api::Target::Unit(unit_id(u)),
            wit::Target::Ground(p) => api::Target::Ground(vec3(p)),
        }
    }

    pub fn order(v: wit::Order) -> api::Order {
        use api::Order as O;
        use wit::Order as W;
        match v {
            W::Move(p) => O::Move(vec3(p)),
            W::Attack(t) => O::Attack(target(t)),
            W::Fight(p) => O::Fight(vec3(p)),
            W::Reclaim(f) => O::Reclaim(f as usize),
            W::Resurrect(f) => O::Resurrect(f as usize),
            W::ReclaimUnit(u) => O::ReclaimUnit(unit_id(u)),
            W::ManualFire(t) => O::ManualFire(target(t)),
            W::Build(b) => O::Build { type_id: b.type_id as usize, pos: vec3(b.pos) },
            W::Repair(u) => O::Repair(unit_id(u)),
            W::Patrol(p) => O::Patrol(vec3(p)),
            W::Guard(u) => O::Guard(unit_id(u)),
            W::Capture(u) => O::Capture(unit_id(u)),
            W::Wait(t) => O::Wait(t),
            W::WaitAttacked(u) => O::WaitAttacked(u.map(unit_id)),
            W::AttackType(t) => O::AttackType(t as usize),
            W::SetStates(s) => O::SetStates { fire: s.fire, movement: s.movement },
            W::Load(u) => O::Load(unit_id(u)),
            W::Unload(p) => O::Unload(vec3(p)),
            W::Stop => O::Stop,
            W::Upgrade(t) => O::Upgrade(t as usize),
            W::Enhance(e) => O::Enhance { index: e.index, remove: e.remove },
            W::RemoteView(p) => O::RemoteView(vec3(p)),
            W::Teleport(p) => O::Teleport(vec3(p)),
        }
    }

    pub fn self_job(v: wit::SelfJob) -> api::SelfJob {
        match v {
            wit::SelfJob::Upgrade(t) => api::SelfJob::Upgrade(t as usize),
            wit::SelfJob::Enhance(e) => api::SelfJob::Enhance(e),
        }
    }

    pub fn signal_kind(v: wit::SignalKind) -> api::SignalKind {
        match v {
            wit::SignalKind::Look => api::SignalKind::Look,
            wit::SignalKind::Attack => api::SignalKind::Attack,
            wit::SignalKind::Defend => api::SignalKind::Defend,
            wit::SignalKind::OnMyWay => api::SignalKind::OnMyWay,
            wit::SignalKind::NeedMetal => api::SignalKind::NeedMetal,
            wit::SignalKind::NeedEnergy => api::SignalKind::NeedEnergy,
        }
    }

    pub fn signal(v: wit::Signal) -> api::Signal {
        api::Signal { player: v.player, kind: signal_kind(v.kind), at: vec3(v.at), tick: v.tick }
    }

    pub fn occupant(v: wit::Occupant) -> api::Occupant {
        match v {
            wit::Occupant::Free => api::Occupant::Free,
            wit::Occupant::Unit(u) => api::Occupant::Unit(u),
            wit::Occupant::Feature(f) => api::Occupant::Feature(f),
        }
    }

    pub fn placement_error(v: wit::PlacementError) -> api::PlacementError {
        use api::PlacementError as A;
        use wit::PlacementError as W;
        match v {
            W::OutOfBounds => A::OutOfBounds,
            W::Occupied => A::Occupied,
            W::Feature => A::Feature,
            W::TooDeep => A::TooDeep,
            W::NeedsWater => A::NeedsWater,
            W::TooSteep => A::TooSteep,
            W::NeedsGeothermal => A::NeedsGeothermal,
            W::NeedsMetal => A::NeedsMetal,
        }
    }

    pub fn seen(v: wit::Seen) -> api::Seen {
        match v {
            wit::Seen::Hidden => api::Seen::Hidden,
            wit::Seen::Radar => api::Seen::Radar,
            wit::Seen::Visible => api::Seen::Visible,
        }
    }

    pub fn enhancement_fit(v: wit::EnhancementFit) -> api::EnhancementFit {
        match v {
            wit::EnhancementFit::Free(replaces) => api::EnhancementFit::Free { replaces },
            wit::EnhancementFit::Installed => api::EnhancementFit::Installed,
            wit::EnhancementFit::Installing => api::EnhancementFit::Installing,
            wit::EnhancementFit::Needs(e) => api::EnhancementFit::Needs(e),
            wit::EnhancementFit::No => api::EnhancementFit::No,
        }
    }

    pub fn unit_flows(v: wit::UnitFlows) -> api::UnitFlows {
        api::UnitFlows { metal_make: Fx(v.metal_make), metal_use: Fx(v.metal_use), energy_make: Fx(v.energy_make), energy_use: Fx(v.energy_use) }
    }

    pub fn adjacency_changes(v: Vec<wit::Fx>) -> [Fx; api::ADJACENCY_AFFECTS] {
        array(v, Fx)
    }

    // ---- The catalogue ------------------------------------------------------------------

    pub fn catalogue(v: wit::Catalogue) -> api::Catalogue {
        api::Catalogue {
            types: api::UnitTypes { types: v.unit_types.into_iter().map(unit_type).collect() },
            weapon_types: api::WeaponTypes { types: v.weapon_types.into_iter().map(weapon_type).collect() },
            data: api::GameData { features: v.feature_defs.into_iter().map(feature_def).collect() },
            map_keys: api::MapKeys { header: v.map_keys.header, schema: v.map_keys.schema },
        }
    }

    pub fn unit_type(v: wit::UnitType) -> api::UnitType {
        api::UnitType {
            id: v.id as usize,
            name: v.name,
            def: api::UnitDef {
                is_commander: v.def.is_commander,
                can_reclaim: v.def.can_reclaim,
                kamikaze: v.def.kamikaze,
                floater: v.def.floater,
                min_water_depth: v.def.min_water_depth,
                category: v.def.category,
                enhancements: v.def.enhancements.into_iter().map(|e| api::EnhancementDef { id: e.id, name: e.name }).collect(),
            },
            locomotion: locomotion(v.locomotion),
            footprint: v.footprint,
            radius: Fx(v.radius),
            max_health: Fx(v.max_health),
            max_speed: Fx(v.max_speed),
            waterline: Fx(v.waterline),
            build_time: Fx(v.build_time),
            cost_metal: Fx(v.cost_metal),
            cost_energy: Fx(v.cost_energy),
            worker_rate: Fx(v.worker_rate),
            work_rate: v.work_rate,
            build_distance: Fx(v.build_distance),
            sight: Fx(v.sight),
            radar: Fx(v.radar),
            weapons: weapon_slots(v.weapons),
            stockpile: v.stockpile,
            energy_make: Fx(v.energy_make),
            metal_make: Fx(v.metal_make),
            energy_use: Fx(v.energy_use),
            extracts_metal: Fx(v.extracts_metal),
            makes_metal: Fx(v.makes_metal),
            energy_storage: Fx(v.energy_storage),
            metal_storage: Fx(v.metal_storage),
            wind_generator: Fx(v.wind_generator),
            tidal_generator: Fx(v.tidal_generator),
            build_options: ids(v.build_options),
            ai_build_options: ids(v.ai_build_options),
            is_builder: v.is_builder,
            is_factory: v.is_factory,
            needs_geo: v.needs_geo,
            category_mask: category_set(v.category_mask),
            bad_target_mask: category_set(v.bad_target_mask),
            hover_attack: v.hover_attack,
            transport_capacity: v.transport_capacity,
            transport_size: v.transport_size,
            transport_slots: v.transport_slots.into_iter().map(|s| api::Slot { piece: s.piece as usize, class: s.class, rest: vec3(s.rest), overlaps: s.overlaps }).collect(),
            transport_class: v.transport_class,
            mobile_factory: v.mobile_factory,
            build_standing: v.build_standing,
            upgrades_to: v.upgrades_to.map(|t| t as usize),
            enhancements: v.enhancements.into_iter().map(enhancement).collect(),
            adjacency: v.adjacency.into_iter().map(adjacency_bonus).collect(),
            adjacency_size: v.adjacency_size,
            abilities: abilities(v.abilities),
            move_spec: move_spec(v.move_spec),
            makes_units: v.makes_units,
            upgrade_chain: ids(v.upgrade_chain),
        }
    }

    pub fn enhancement(v: wit::Enhancement) -> api::Enhancement {
        api::Enhancement {
            slot: v.slot,
            prerequisite: v.prerequisite,
            cost_metal: Fx(v.cost_metal),
            cost_energy: Fx(v.cost_energy),
            build_work: v.build_work,
            max_health: Fx(v.max_health),
            heal_rate: Fx(v.heal_rate),
            work_rate: v.work_rate,
            worker_rate: Fx(v.worker_rate),
            sight: Fx(v.sight),
            radar: Fx(v.radar),
            sonar: Fx(v.sonar),
            build_options: ids(v.build_options),
            weapons: weapon_slots(v.weapons),
            stockpile: v.stockpile,
            abilities: abilities(v.abilities),
            metal_make: Fx(v.metal_make),
            energy_make: Fx(v.energy_make),
            upkeep: Fx(v.upkeep),
        }
    }

    pub fn abilities(v: wit::Abilities) -> api::Abilities {
        api::Abilities {
            toggle: v.toggle.map(|t| api::Toggle { weapons: array(t.weapons, |w| w.map(|w| w.map(|w| w as usize))), stockpile: t.stockpile, speed: t.speed.map(Fx) }),
            radar_jam: v.radar_jam,
            sonar_jam: v.sonar_jam,
            radar_field: v.radar_field,
            sonar_field: v.sonar_field,
            remote_view: v.remote_view.map(|r| api::RemoteView { radius: Fx(r.radius), energy: Fx(r.energy) }),
            aura: v.aura.map(|a| api::Aura { radius: Fx(a.radius), rate: Fx(a.rate), share: Fx(a.share) }),
            shield: v.shield.map(|s| api::Shield {
                health: Fx(s.health),
                regen: Fx(s.regen),
                regen_delay: s.regen_delay,
                recharge: s.recharge,
                radius: Fx(s.radius),
                height: Fx(s.height),
                energy: Fx(s.energy),
            }),
        }
    }

    pub fn adjacency_affect(v: wit::AdjacencyAffect) -> api::AdjacencyAffect {
        use api::AdjacencyAffect as A;
        use wit::AdjacencyAffect as W;
        match v {
            W::BuildEnergy => A::BuildEnergy,
            W::BuildMetal => A::BuildMetal,
            W::EnergyUse => A::EnergyUse,
            W::EnergyPerShot => A::EnergyPerShot,
            W::ReloadTime => A::ReloadTime,
            W::EnergyMake => A::EnergyMake,
            W::MetalMake => A::MetalMake,
        }
    }

    pub fn adjacency_bonus(v: wit::AdjacencyBonus) -> api::AdjacencyBonus {
        api::AdjacencyBonus { affect: adjacency_affect(v.affect), add: Fx(v.add), size: v.size, category: v.category.map(category_set) }
    }

    pub fn weapon_type(v: wit::WeaponType) -> api::WeaponType {
        api::WeaponType {
            id: v.id as usize,
            name: v.name,
            range: Fx(v.range),
            reload_ticks: v.reload_ticks,
            velocity: Fx(v.velocity),
            aoe_radius: Fx(v.aoe_radius),
            edge_effectiveness: Fx(v.edge_effectiveness),
            default_damage: Fx(v.default_damage),
            burst: v.burst,
            burst_ticks: v.burst_ticks,
            trajectory: trajectory(v.trajectory),
            energy_per_shot: Fx(v.energy_per_shot),
            metal_per_shot: Fx(v.metal_per_shot),
            to_air: v.to_air,
            hits_air: v.hits_air,
            hits_ground: v.hits_ground,
            water: v.water,
            torpedo: v.torpedo,
            command_fire: v.command_fire,
            vlaunch: v.vlaunch,
            paralyzer: v.paralyzer,
            line_of_sight: v.line_of_sight,
            min_range: Fx(v.min_range),
            def: api::WeaponDef {
                name: v.def.name,
                stockpile: v.def.stockpile,
                command_fire: v.def.command_fire,
                interceptor: v.def.interceptor,
                targetable: v.def.targetable,
                fire_submersed: v.def.fire_submersed,
                intercepts: v.def.intercepts,
                targetable_by: v.def.targetable_by,
            },
            coverage: Fx(v.coverage),
            nuclear: v.nuclear,
        }
    }

    pub fn feature_def(v: wit::FeatureDef) -> api::FeatureDef {
        api::FeatureDef {
            name: v.name,
            footprint_x: v.footprint_x,
            footprint_z: v.footprint_z,
            blocking: v.blocking,
            indestructible: v.indestructible,
            reclaimable: v.reclaimable,
            auto_reclaimable: v.auto_reclaimable,
            metal: v.metal,
            energy: v.energy,
            geothermal: v.geothermal,
            metal_deposit: v.metal_deposit,
        }
    }

    // ---- A turn -------------------------------------------------------------------------

    pub fn unit(v: wit::Unit) -> api::Unit {
        api::Unit {
            direct_control: v.direct_control,
            id: unit_id(v.id),
            type_id: v.type_id as usize,
            owner: v.owner,
            pos: vec3(v.pos),
            heading: v.heading,
            speed: Fx(v.speed),
            health: Fx(v.health),
            build_progress: Fx(v.build_progress),
            activated: v.activated,
            fire_state: v.fire_state,
            move_state: v.move_state,
            orders: v.orders.into_iter().map(order).collect(),
            path_goal: v.path_goal.map(vec3),
            move_request: v.move_request.map(vec3),
            path_partial: v.path_partial,
            landed: v.landed,
            stockpile: v.stockpile,
            stockpile_progress: Fx(v.stockpile_progress),
            carried_by: v.carried_by.map(unit_id),
            cargo: unit_ids(v.cargo),
            build: v.build.map(|b| api::BuildJob { target: unit_id(b.target), started: b.started }),
            self_work: v.self_work.map(|w| api::SelfWork { job: self_job(w.job), work: w.work, metal_saved: Fx(w.metal_saved) }),
            enhancements: v.enhancements,
            boost: v.boost.map(|b| {
                Box::new(api::Boost {
                    max_health: Fx(b.max_health),
                    work_rate: b.work_rate,
                    worker_rate: Fx(b.worker_rate),
                    weapons: weapon_slots(b.weapons),
                    stockpile: b.stockpile,
                    build_options: ids(b.build_options),
                    ai_build_options: ids(b.ai_build_options),
                })
            }),
            adjacency: v.adjacency.map(|a| Box::new(api::Adjacency { change: adjacency_changes(a.change), from: a.from.into_iter().map(|(u, bits)| (unit_id(u), bits)).collect() })),
            factory_queue: v.factory_queue.into_iter().map(|t| t as usize).collect(),
            rally: v.rally.into_iter().map(order).collect(),
            factory: v.factory.map(unit_id),
            yard: unit_ids(v.yard),
            weapons: array(v.weapons, |t| api::WeaponState { target: t.map(target) }),
            dead: v.dead,
            self_destruct_at: v.self_destruct_at,
            toggled: v.toggled,
            drone_of: v.drone_of.map(unit_id),
            // (Not in the contract's unit, which 1.0 fixed: `take_veterans` gives them.)
            kills: 0,
            xp: Fx::ZERO,
        }
    }

    pub fn economy(v: wit::Economy) -> api::Economy {
        api::Economy {
            metal: Fx(v.metal),
            energy: Fx(v.energy),
            metal_capacity: Fx(v.metal_capacity),
            energy_capacity: Fx(v.energy_capacity),
            metal_income: Fx(v.metal_income),
            energy_income: Fx(v.energy_income),
            metal_expense: Fx(v.metal_expense),
            energy_expense: Fx(v.energy_expense),
            build_factor: Fx(v.build_factor),
            metal_wanted: Fx(v.metal_wanted),
            energy_wanted: Fx(v.energy_wanted),
        }
    }

    pub fn player(v: wit::Player) -> api::Player {
        api::Player { index: v.index, team: v.team, start: vec3(v.start), economy: economy(v.economy), defeated: v.defeated }
    }

    pub fn contact(v: wit::Contact) -> api::Contact {
        api::Contact { id: unit_id(v.id), owner: v.owner, pos: vec3(v.pos), carried: v.carried }
    }

    pub fn launch(v: wit::Launch) -> api::Launch {
        api::Launch { owner_player: v.owner_player, weapon: v.weapon as usize, pos: vec3(v.pos) }
    }

    pub fn hit(v: wit::Hit) -> api::Hit {
        api::Hit { unit: unit_id(v.unit), tick: v.tick, weapon: v.weapon.map(|w| w as usize), attacker: v.attacker.map(unit_id) }
    }

    pub fn map_figures(v: wit::MapFigures) -> api::MapFigures {
        api::MapFigures { width: v.width, height: v.height, sea_level: Fx(v.sea_level), metal_world: v.metal_world }
    }

    pub fn feature(v: wit::Feature) -> api::Feature {
        api::Feature {
            def: v.def as usize,
            origin: v.origin,
            pos: vec3(v.pos),
            alive: v.alive,
            heading: v.heading,
            health: Fx(v.health),
            reclaimed: Fx(v.reclaimed),
            reclaim_work: v.reclaim_work,
            resurrected: Fx(v.resurrected),
            resurrect_work: v.resurrect_work,
            burn_until: v.burn_until,
            next_spark: v.next_spark,
        }
    }

    /// What a turn tells, kept from turn to turn (the features changed since the last one).
    #[derive(Default)]
    pub struct Kept {
        pub snapshot: api::Snapshot,
        pub features: Vec<api::Feature>,
        pub start_spots: Vec<FxVec3>,
        pub priority_targets: Vec<api::UnitId>,
    }

    /// The kills and experience of a turn's own units into its units ([`take_turn`]'s first), each
    /// to the unit of its slot it names.
    pub fn take_veterans(v: Vec<wit::Veteran>, kept: &mut Kept) {
        for vet in v {
            let id = unit_id(vet.unit);
            if let Some(Some(u)) = kept.snapshot.units.get_mut(id.slot as usize)
                && u.id == id
            {
                u.kills = vet.kills;
                u.xp = Fx(vet.xp);
            }
        }
    }

    /// Takes a turn into what was kept from the last.
    pub fn take_turn(v: wit::Turn, kept: &mut Kept) {
        let s = &mut kept.snapshot;
        s.tick = v.tick;
        s.seed = v.seed;
        s.wind = Fx(v.wind);
        s.group_formations = v.group_formations;
        s.ceasefire_left = v.ceasefire_left;
        s.tidal_strength = Fx(v.tidal_strength);
        s.map = map_figures(v.map);
        s.players = v.players.into_iter().map(player).collect();
        s.units.clear();
        s.units.resize_with(v.slot_count as usize, || None);
        for u in v.units {
            let slot = u.id.slot as usize;
            if let Some(at) = s.units.get_mut(slot) {
                *at = Some(unit(u));
            }
        }
        s.contacts = v.contacts.into_iter().map(contact).collect();
        s.signals = v.signals.into_iter().map(signal).collect();
        s.launches = v.launches.into_iter().map(launch).collect();
        kept.start_spots = v.start_spots.into_iter().map(vec3).collect();
        kept.priority_targets = unit_ids(v.priority_targets);
        let count = v.feature_count as usize;
        kept.features.truncate(count);
        for (index, f) in v.features_changed {
            let (index, f) = (index as usize, feature(f));
            if index >= count {
                continue;
            }
            if index >= kept.features.len() {
                // (Features come in order: one past those kept follows them; a gap is filled
                // with what the next turns bring.)
                kept.features.resize_with(index, || api::Feature::new(0, (0, 0), FxVec3::ZERO, 0, Fx::ZERO));
                kept.features.push(f);
            } else {
                kept.features[index] = f;
            }
        }
    }

    pub fn command(v: wit::Command) -> api::Command {
        use wit::Command as W;
        match v {
            W::Order(c) => api::Command::Order { player: c.player, units: unit_ids(c.units), order: order(c.order), queue: c.queue },
            W::Produce(c) => api::Command::Produce { player: c.player, factory: unit_id(c.factory), type_id: c.type_id as usize, count: c.count },
            W::SetRally(c) => api::Command::SetRally { player: c.player, factory: unit_id(c.factory), pos: vec3(c.pos) },
            W::SetActive(c) => api::Command::SetActive { player: c.player, units: unit_ids(c.units), on: c.on },
            W::SetStates(c) => api::Command::SetStates { player: c.player, units: unit_ids(c.units), fire: c.fire, movement: c.movement },
            W::SelfDestruct(c) => api::Command::SelfDestruct { player: c.player, units: unit_ids(c.units) },
            W::Share(c) => api::Command::Share { player: c.player, to: c.to, metal: Fx(c.metal), energy: Fx(c.energy) },
            W::Signal(c) => api::Command::Signal { player: c.player, kind: signal_kind(c.kind), at: vec3(c.at) },
            W::SetToggle(c) => api::Command::SetToggle { player: c.player, units: unit_ids(c.units), on: c.on },
        }
    }

    pub fn mark(v: wit::Mark) -> api::Mark {
        let shape = match v.shape {
            wit::MarkShape::Point(at) => api::MarkShape::Point(vec3(at)),
            wit::MarkShape::Line((from, to)) => api::MarkShape::Line(vec3(from), vec3(to)),
            wit::MarkShape::Circle((at, radius)) => api::MarkShape::Circle(vec3(at), fx(radius)),
            wit::MarkShape::Label((at, words)) => api::MarkShape::Label(vec3(at), words),
        };
        api::Mark { shape, colour: v.colour }
    }

    /// An answer to ally `to`'s signal.
    pub fn answer(to: u8, v: wit::Answer) -> api::Answer {
        match v {
            wit::Answer::Defending => api::Answer::Defending { to },
            wit::Answer::CannotDefend => api::Answer::CannotDefend { to },
            wit::Answer::CannotReach => api::Answer::CannotReach { to },
            wit::Answer::WillAttack => api::Answer::WillAttack { to },
            wit::Answer::Attacking => api::Answer::Attacking { to },
            wit::Answer::Sent((metal, energy)) => api::Answer::Sent { to, metal, energy },
            wit::Answer::NothingToSpare => api::Answer::NothingToSpare { to },
        }
    }

    pub fn audience(v: wit::Audience) -> api::Audience {
        match v {
            wit::Audience::Ally(p) => api::Audience::Ally(p),
            wit::Audience::Allies => api::Audience::Allies,
            wit::Audience::Everyone => api::Audience::Everyone,
        }
    }

    pub fn blank(v: wit::Blank) -> api::Blank {
        match v {
            wit::Blank::Number(n) => api::Blank::Number(n),
            wit::Blank::UnitType(t) => api::Blank::UnitType(t as usize),
            wit::Blank::Player(p) => api::Blank::Player(p),
        }
    }

    /// A line said (`voice.say`'s arguments).
    pub fn line(to: wit::Audience, key: String, blanks: Vec<(String, wit::Blank)>) -> api::Line {
        api::Line { to: audience(to), key, blanks: blanks.into_iter().map(|(name, b)| (name, blank(b))).collect() }
    }
}

/// From the game's types to the contract's.
#[allow(dead_code)]
pub mod to_wit {
    use super::{api, wit};
    use api::{Fx, FxVec3};

    pub fn vec3(v: FxVec3) -> wit::Vec3 {
        wit::Vec3 { x: v.x.0, y: v.y.0, z: v.z.0 }
    }

    pub fn mark(v: &api::Mark) -> wit::Mark {
        let shape = match &v.shape {
            api::MarkShape::Point(at) => wit::MarkShape::Point(vec3(*at)),
            api::MarkShape::Line(from, to) => wit::MarkShape::Line((vec3(*from), vec3(*to))),
            api::MarkShape::Circle(at, radius) => wit::MarkShape::Circle((vec3(*at), radius.0)),
            api::MarkShape::Label(at, words) => wit::MarkShape::Label((vec3(*at), words.clone())),
        };
        wit::Mark { shape, colour: v.colour }
    }

    /// An answer, and the ally it answers.
    pub fn answer(v: &api::Answer) -> (u8, wit::Answer) {
        let answer = match *v {
            api::Answer::Defending { .. } => wit::Answer::Defending,
            api::Answer::CannotDefend { .. } => wit::Answer::CannotDefend,
            api::Answer::CannotReach { .. } => wit::Answer::CannotReach,
            api::Answer::WillAttack { .. } => wit::Answer::WillAttack,
            api::Answer::Attacking { .. } => wit::Answer::Attacking,
            api::Answer::Sent { metal, energy, .. } => wit::Answer::Sent((metal, energy)),
            api::Answer::NothingToSpare { .. } => wit::Answer::NothingToSpare,
        };
        (v.to(), answer)
    }

    pub fn audience(v: &api::Audience) -> wit::Audience {
        match *v {
            api::Audience::Ally(p) => wit::Audience::Ally(p),
            api::Audience::Allies => wit::Audience::Allies,
            api::Audience::Everyone => wit::Audience::Everyone,
        }
    }

    pub fn blank(v: &api::Blank) -> wit::Blank {
        match *v {
            api::Blank::Number(n) => wit::Blank::Number(n),
            // (A unit type past what the contract carries reads as none the battle has.)
            api::Blank::UnitType(t) => wit::Blank::UnitType(u32::try_from(t).unwrap_or(u32::MAX)),
            api::Blank::Player(p) => wit::Blank::Player(p),
        }
    }

    pub fn unit_id(v: api::UnitId) -> wit::UnitId {
        wit::UnitId { slot: v.slot, generation: v.generation }
    }

    pub fn unit_ids(v: &[api::UnitId]) -> Vec<wit::UnitId> {
        v.iter().copied().map(unit_id).collect()
    }

    pub fn ids(v: &[usize]) -> Vec<u32> {
        v.iter().map(|&i| i as u32).collect()
    }

    pub fn weapon_slots(v: &[Option<usize>]) -> Vec<Option<u32>> {
        v.iter().map(|w| w.map(|w| w as u32)).collect()
    }

    pub fn category_set(v: api::CategorySet) -> wit::CategorySet {
        let [a, b, c, d] = v.words();
        wit::CategorySet { words: (a, b, c, d) }
    }

    pub fn move_spec(v: &api::MoveSpec) -> wit::MoveSpec {
        wit::MoveSpec { footprint: v.footprint, max_slope: v.max_slope, max_depth: v.max_depth, min_depth: v.min_depth, hover: v.hover }
    }

    pub fn locomotion(v: api::Locomotion) -> wit::Locomotion {
        match v {
            api::Locomotion::Static => wit::Locomotion::Static,
            api::Locomotion::Ground => wit::Locomotion::Ground,
            api::Locomotion::Hover => wit::Locomotion::Hover,
            api::Locomotion::Naval => wit::Locomotion::Naval,
            api::Locomotion::Air => wit::Locomotion::Air,
        }
    }

    pub fn trajectory(v: api::Trajectory) -> wit::Trajectory {
        match v {
            api::Trajectory::Straight => wit::Trajectory::Straight,
            api::Trajectory::Ballistic => wit::Trajectory::Ballistic,
            api::Trajectory::Guided => wit::Trajectory::Guided,
            api::Trajectory::Dropped => wit::Trajectory::Dropped,
        }
    }

    pub fn target(v: api::Target) -> wit::Target {
        match v {
            api::Target::Projectile(p) => wit::Target::Projectile(p),
            api::Target::Unit(u) => wit::Target::Unit(unit_id(u)),
            api::Target::Ground(p) => wit::Target::Ground(vec3(p)),
        }
    }

    pub fn order(v: &api::Order) -> wit::Order {
        use api::Order as O;
        use wit::Order as W;
        match *v {
            O::Move(p) => W::Move(vec3(p)),
            O::Attack(t) => W::Attack(target(t)),
            O::Fight(p) => W::Fight(vec3(p)),
            O::Reclaim(f) => W::Reclaim(f as u32),
            O::Resurrect(f) => W::Resurrect(f as u32),
            O::ReclaimUnit(u) => W::ReclaimUnit(unit_id(u)),
            O::ManualFire(t) => W::ManualFire(target(t)),
            O::Build { type_id, pos } => W::Build(wit::BuildOrder { type_id: type_id as u32, pos: vec3(pos) }),
            O::Repair(u) => W::Repair(unit_id(u)),
            O::Patrol(p) => W::Patrol(vec3(p)),
            O::Guard(u) => W::Guard(unit_id(u)),
            O::Capture(u) => W::Capture(unit_id(u)),
            O::Wait(t) => W::Wait(t),
            O::WaitAttacked(u) => W::WaitAttacked(u.map(unit_id)),
            O::AttackType(t) => W::AttackType(t as u32),
            O::SetStates { fire, movement } => W::SetStates(wit::StatesOrder { fire, movement }),
            O::Load(u) => W::Load(unit_id(u)),
            O::Unload(p) => W::Unload(vec3(p)),
            O::Stop => W::Stop,
            O::Upgrade(t) => W::Upgrade(t as u32),
            O::Enhance { index, remove } => W::Enhance(wit::EnhanceOrder { index, remove }),
            O::RemoteView(p) => W::RemoteView(vec3(p)),
            O::Teleport(p) => W::Teleport(vec3(p)),
        }
    }

    pub fn orders<'a>(v: impl IntoIterator<Item = &'a api::Order>) -> Vec<wit::Order> {
        v.into_iter().map(order).collect()
    }

    pub fn self_job(v: api::SelfJob) -> wit::SelfJob {
        match v {
            api::SelfJob::Upgrade(t) => wit::SelfJob::Upgrade(t as u32),
            api::SelfJob::Enhance(e) => wit::SelfJob::Enhance(e),
        }
    }

    pub fn signal_kind(v: api::SignalKind) -> wit::SignalKind {
        match v {
            api::SignalKind::Look => wit::SignalKind::Look,
            api::SignalKind::Attack => wit::SignalKind::Attack,
            api::SignalKind::Defend => wit::SignalKind::Defend,
            api::SignalKind::OnMyWay => wit::SignalKind::OnMyWay,
            api::SignalKind::NeedMetal => wit::SignalKind::NeedMetal,
            api::SignalKind::NeedEnergy => wit::SignalKind::NeedEnergy,
        }
    }

    pub fn signal(v: &api::Signal) -> wit::Signal {
        wit::Signal { player: v.player, kind: signal_kind(v.kind), at: vec3(v.at), tick: v.tick }
    }

    pub fn occupant(v: api::Occupant) -> wit::Occupant {
        match v {
            api::Occupant::Free => wit::Occupant::Free,
            api::Occupant::Unit(u) => wit::Occupant::Unit(u),
            api::Occupant::Feature(f) => wit::Occupant::Feature(f),
        }
    }

    pub fn placement_error(v: api::PlacementError) -> wit::PlacementError {
        use api::PlacementError as A;
        use wit::PlacementError as W;
        match v {
            A::OutOfBounds => W::OutOfBounds,
            A::Occupied => W::Occupied,
            A::Feature => W::Feature,
            A::TooDeep => W::TooDeep,
            A::NeedsWater => W::NeedsWater,
            A::TooSteep => W::TooSteep,
            A::NeedsGeothermal => W::NeedsGeothermal,
            A::NeedsMetal => W::NeedsMetal,
        }
    }

    pub fn seen(v: api::Seen) -> wit::Seen {
        match v {
            api::Seen::Hidden => wit::Seen::Hidden,
            api::Seen::Radar => wit::Seen::Radar,
            api::Seen::Visible => wit::Seen::Visible,
        }
    }

    pub fn enhancement_fit(v: api::EnhancementFit) -> wit::EnhancementFit {
        match v {
            api::EnhancementFit::Free { replaces } => wit::EnhancementFit::Free(replaces),
            api::EnhancementFit::Installed => wit::EnhancementFit::Installed,
            api::EnhancementFit::Installing => wit::EnhancementFit::Installing,
            api::EnhancementFit::Needs(e) => wit::EnhancementFit::Needs(e),
            api::EnhancementFit::No => wit::EnhancementFit::No,
        }
    }

    pub fn unit_flows(v: api::UnitFlows) -> wit::UnitFlows {
        wit::UnitFlows { metal_make: v.metal_make.0, metal_use: v.metal_use.0, energy_make: v.energy_make.0, energy_use: v.energy_use.0 }
    }

    pub fn fxs(v: &[Fx]) -> Vec<wit::Fx> {
        v.iter().map(|f| f.0).collect()
    }

    // ---- The catalogue ------------------------------------------------------------------

    pub fn catalogue(v: &api::Catalogue) -> wit::Catalogue {
        wit::Catalogue {
            unit_types: v.types.types.iter().map(unit_type).collect(),
            weapon_types: v.weapon_types.types.iter().map(weapon_type).collect(),
            feature_defs: v.data.features.iter().map(feature_def).collect(),
            map_keys: wit::MapKeys { header: v.map_keys.header.clone(), schema: v.map_keys.schema.clone() },
        }
    }

    pub fn unit_type(v: &api::UnitType) -> wit::UnitType {
        wit::UnitType {
            id: v.id as u32,
            name: v.name.clone(),
            def: wit::UnitDef {
                is_commander: v.def.is_commander,
                can_reclaim: v.def.can_reclaim,
                kamikaze: v.def.kamikaze,
                floater: v.def.floater,
                min_water_depth: v.def.min_water_depth,
                category: v.def.category.clone(),
                enhancements: v.def.enhancements.iter().map(|e| wit::EnhancementDef { id: e.id.clone(), name: e.name.clone() }).collect(),
            },
            locomotion: locomotion(v.locomotion),
            footprint: v.footprint,
            radius: v.radius.0,
            max_health: v.max_health.0,
            max_speed: v.max_speed.0,
            waterline: v.waterline.0,
            build_time: v.build_time.0,
            cost_metal: v.cost_metal.0,
            cost_energy: v.cost_energy.0,
            worker_rate: v.worker_rate.0,
            work_rate: v.work_rate,
            build_distance: v.build_distance.0,
            sight: v.sight.0,
            radar: v.radar.0,
            weapons: weapon_slots(&v.weapons),
            stockpile: v.stockpile,
            energy_make: v.energy_make.0,
            metal_make: v.metal_make.0,
            energy_use: v.energy_use.0,
            extracts_metal: v.extracts_metal.0,
            makes_metal: v.makes_metal.0,
            energy_storage: v.energy_storage.0,
            metal_storage: v.metal_storage.0,
            wind_generator: v.wind_generator.0,
            tidal_generator: v.tidal_generator.0,
            build_options: ids(&v.build_options),
            ai_build_options: ids(&v.ai_build_options),
            is_builder: v.is_builder,
            is_factory: v.is_factory,
            needs_geo: v.needs_geo,
            category_mask: category_set(v.category_mask),
            bad_target_mask: category_set(v.bad_target_mask),
            hover_attack: v.hover_attack,
            transport_capacity: v.transport_capacity,
            transport_size: v.transport_size,
            transport_slots: v.transport_slots.iter().map(|s| wit::TransportSlot { piece: s.piece as u32, class: s.class, rest: vec3(s.rest), overlaps: s.overlaps.clone() }).collect(),
            transport_class: v.transport_class,
            mobile_factory: v.mobile_factory,
            build_standing: v.build_standing,
            upgrades_to: v.upgrades_to.map(|t| t as u32),
            enhancements: v.enhancements.iter().map(enhancement).collect(),
            adjacency: v.adjacency.iter().map(adjacency_bonus).collect(),
            adjacency_size: v.adjacency_size,
            abilities: abilities(&v.abilities),
            move_spec: move_spec(&v.move_spec),
            makes_units: v.makes_units,
            upgrade_chain: ids(&v.upgrade_chain),
        }
    }

    pub fn enhancement(v: &api::Enhancement) -> wit::Enhancement {
        wit::Enhancement {
            slot: v.slot,
            prerequisite: v.prerequisite,
            cost_metal: v.cost_metal.0,
            cost_energy: v.cost_energy.0,
            build_work: v.build_work,
            max_health: v.max_health.0,
            heal_rate: v.heal_rate.0,
            work_rate: v.work_rate,
            worker_rate: v.worker_rate.0,
            sight: v.sight.0,
            radar: v.radar.0,
            sonar: v.sonar.0,
            build_options: ids(&v.build_options),
            weapons: weapon_slots(&v.weapons),
            stockpile: v.stockpile,
            abilities: abilities(&v.abilities),
            metal_make: v.metal_make.0,
            energy_make: v.energy_make.0,
            upkeep: v.upkeep.0,
        }
    }

    pub fn abilities(v: &api::Abilities) -> wit::Abilities {
        wit::Abilities {
            toggle: v.toggle.as_ref().map(|t| wit::Toggle { weapons: t.weapons.iter().map(|w| w.map(|w| w.map(|w| w as u32))).collect(), stockpile: t.stockpile, speed: t.speed.map(|s| s.0) }),
            radar_jam: v.radar_jam,
            sonar_jam: v.sonar_jam,
            radar_field: v.radar_field,
            sonar_field: v.sonar_field,
            remote_view: v.remote_view.map(|r| wit::RemoteView { radius: r.radius.0, energy: r.energy.0 }),
            aura: v.aura.map(|a| wit::Aura { radius: a.radius.0, rate: a.rate.0, share: a.share.0 }),
            shield: v.shield.map(|s| wit::Shield {
                health: s.health.0,
                regen: s.regen.0,
                regen_delay: s.regen_delay,
                recharge: s.recharge,
                radius: s.radius.0,
                height: s.height.0,
                energy: s.energy.0,
            }),
        }
    }

    pub fn adjacency_affect(v: api::AdjacencyAffect) -> wit::AdjacencyAffect {
        use api::AdjacencyAffect as A;
        use wit::AdjacencyAffect as W;
        match v {
            A::BuildEnergy => W::BuildEnergy,
            A::BuildMetal => W::BuildMetal,
            A::EnergyUse => W::EnergyUse,
            A::EnergyPerShot => W::EnergyPerShot,
            A::ReloadTime => W::ReloadTime,
            A::EnergyMake => W::EnergyMake,
            A::MetalMake => W::MetalMake,
        }
    }

    pub fn adjacency_bonus(v: &api::AdjacencyBonus) -> wit::AdjacencyBonus {
        wit::AdjacencyBonus { affect: adjacency_affect(v.affect), add: v.add.0, size: v.size, category: v.category.map(category_set) }
    }

    pub fn weapon_type(v: &api::WeaponType) -> wit::WeaponType {
        wit::WeaponType {
            id: v.id as u32,
            name: v.name.clone(),
            range: v.range.0,
            reload_ticks: v.reload_ticks,
            velocity: v.velocity.0,
            aoe_radius: v.aoe_radius.0,
            edge_effectiveness: v.edge_effectiveness.0,
            default_damage: v.default_damage.0,
            burst: v.burst,
            burst_ticks: v.burst_ticks,
            trajectory: trajectory(v.trajectory),
            energy_per_shot: v.energy_per_shot.0,
            metal_per_shot: v.metal_per_shot.0,
            to_air: v.to_air,
            hits_air: v.hits_air,
            hits_ground: v.hits_ground,
            water: v.water,
            torpedo: v.torpedo,
            command_fire: v.command_fire,
            vlaunch: v.vlaunch,
            paralyzer: v.paralyzer,
            line_of_sight: v.line_of_sight,
            min_range: v.min_range.0,
            def: wit::WeaponDef {
                name: v.def.name.clone(),
                stockpile: v.def.stockpile,
                command_fire: v.def.command_fire,
                interceptor: v.def.interceptor,
                targetable: v.def.targetable,
                fire_submersed: v.def.fire_submersed,
                intercepts: v.def.intercepts,
                targetable_by: v.def.targetable_by,
            },
            coverage: v.coverage.0,
            nuclear: v.nuclear,
        }
    }

    pub fn feature_def(v: &api::FeatureDef) -> wit::FeatureDef {
        wit::FeatureDef {
            name: v.name.clone(),
            footprint_x: v.footprint_x,
            footprint_z: v.footprint_z,
            blocking: v.blocking,
            indestructible: v.indestructible,
            reclaimable: v.reclaimable,
            auto_reclaimable: v.auto_reclaimable,
            metal: v.metal,
            energy: v.energy,
            geothermal: v.geothermal,
            metal_deposit: v.metal_deposit,
        }
    }

    // ---- A turn -------------------------------------------------------------------------

    pub fn unit(v: &api::Unit) -> wit::Unit {
        wit::Unit {
            direct_control: v.direct_control,
            id: unit_id(v.id),
            type_id: v.type_id as u32,
            owner: v.owner,
            pos: vec3(v.pos),
            heading: v.heading,
            speed: v.speed.0,
            health: v.health.0,
            build_progress: v.build_progress.0,
            activated: v.activated,
            fire_state: v.fire_state,
            move_state: v.move_state,
            orders: orders(&v.orders),
            path_goal: v.path_goal.map(vec3),
            move_request: v.move_request.map(vec3),
            path_partial: v.path_partial,
            landed: v.landed,
            stockpile: v.stockpile,
            stockpile_progress: v.stockpile_progress.0,
            carried_by: v.carried_by.map(unit_id),
            cargo: unit_ids(&v.cargo),
            build: v.build.map(|b| wit::BuildJob { target: unit_id(b.target), started: b.started }),
            self_work: v.self_work.map(|w| wit::SelfWork { job: self_job(w.job), work: w.work, metal_saved: w.metal_saved.0 }),
            enhancements: v.enhancements.clone(),
            boost: v.boost.as_deref().map(|b| wit::Boost {
                max_health: b.max_health.0,
                work_rate: b.work_rate,
                worker_rate: b.worker_rate.0,
                weapons: weapon_slots(&b.weapons),
                stockpile: b.stockpile,
                build_options: ids(&b.build_options),
                ai_build_options: ids(&b.ai_build_options),
            }),
            adjacency: v.adjacency.as_deref().map(|a| wit::Adjacency { change: fxs(&a.change), from: a.from.iter().map(|&(u, bits)| (unit_id(u), bits)).collect() }),
            factory_queue: v.factory_queue.iter().map(|&t| t as u32).collect(),
            rally: orders(&v.rally),
            factory: v.factory.map(unit_id),
            yard: unit_ids(&v.yard),
            weapons: v.weapons.iter().map(|w| w.target.map(target)).collect(),
            dead: v.dead,
            self_destruct_at: v.self_destruct_at,
            toggled: v.toggled,
            drone_of: v.drone_of.map(unit_id),
        }
    }

    pub fn economy(v: &api::Economy) -> wit::Economy {
        wit::Economy {
            metal: v.metal.0,
            energy: v.energy.0,
            metal_capacity: v.metal_capacity.0,
            energy_capacity: v.energy_capacity.0,
            metal_income: v.metal_income.0,
            energy_income: v.energy_income.0,
            metal_expense: v.metal_expense.0,
            energy_expense: v.energy_expense.0,
            build_factor: v.build_factor.0,
            metal_wanted: v.metal_wanted.0,
            energy_wanted: v.energy_wanted.0,
        }
    }

    pub fn player(v: &api::Player) -> wit::Player {
        wit::Player { index: v.index, team: v.team, start: vec3(v.start), economy: economy(&v.economy), defeated: v.defeated }
    }

    pub fn contact(v: &api::Contact) -> wit::Contact {
        wit::Contact { id: unit_id(v.id), owner: v.owner, pos: vec3(v.pos), carried: v.carried }
    }

    pub fn launch(v: &api::Launch) -> wit::Launch {
        wit::Launch { owner_player: v.owner_player, weapon: v.weapon as u32, pos: vec3(v.pos) }
    }

    /// A unit's kills and experience, if it has any.
    pub fn veteran(v: &api::Unit) -> Option<wit::Veteran> {
        (v.kills > 0 || v.xp > Fx::ZERO).then(|| wit::Veteran { unit: unit_id(v.id), kills: v.kills, xp: v.xp.0 })
    }

    pub fn hit(v: &api::Hit) -> wit::Hit {
        wit::Hit { unit: unit_id(v.unit), tick: v.tick, weapon: v.weapon.map(|w| w as u32), attacker: v.attacker.map(unit_id) }
    }

    pub fn map_figures(v: api::MapFigures) -> wit::MapFigures {
        wit::MapFigures { width: v.width, height: v.height, sea_level: v.sea_level.0, metal_world: v.metal_world }
    }

    pub fn feature(v: &api::Feature) -> wit::Feature {
        wit::Feature {
            def: v.def as u32,
            origin: v.origin,
            pos: vec3(v.pos),
            alive: v.alive,
            heading: v.heading,
            health: v.health.0,
            reclaimed: v.reclaimed.0,
            reclaim_work: v.reclaim_work,
            resurrected: v.resurrected.0,
            resurrect_work: v.resurrect_work,
            burn_until: v.burn_until,
            next_spark: v.next_spark,
        }
    }

    /// A turn: the snapshot, the lists, and the features changed (`(index, feature)`, in order).
    pub fn turn(s: &api::Snapshot, start_spots: &[FxVec3], priority_targets: &[api::UnitId], feature_count: usize, features_changed: Vec<(u32, wit::Feature)>) -> wit::Turn {
        wit::Turn {
            tick: s.tick,
            seed: s.seed,
            wind: s.wind.0,
            group_formations: s.group_formations,
            ceasefire_left: s.ceasefire_left,
            tidal_strength: s.tidal_strength.0,
            map: map_figures(s.map),
            players: s.players.iter().map(player).collect(),
            slot_count: s.units.len() as u32,
            units: s.units.iter().flatten().map(unit).collect(),
            contacts: s.contacts.iter().map(contact).collect(),
            signals: s.signals.iter().map(signal).collect(),
            launches: s.launches.iter().map(launch).collect(),
            start_spots: start_spots.iter().copied().map(vec3).collect(),
            priority_targets: unit_ids(priority_targets),
            feature_count: feature_count as u32,
            features_changed,
        }
    }

    pub fn command(v: &api::Command) -> wit::Command {
        use api::Command as C;
        match v {
            C::Order { player, units, order: o, queue } => wit::Command::Order(wit::OrderCommand { player: *player, units: unit_ids(units), order: order(o), queue: *queue }),
            C::Produce { player, factory, type_id, count } => wit::Command::Produce(wit::ProduceCommand { player: *player, factory: unit_id(*factory), type_id: *type_id as u32, count: *count }),
            C::SetRally { player, factory, pos } => wit::Command::SetRally(wit::RallyCommand { player: *player, factory: unit_id(*factory), pos: vec3(*pos) }),
            C::SetActive { player, units, on } => wit::Command::SetActive(wit::ActiveCommand { player: *player, units: unit_ids(units), on: *on }),
            C::SetStates { player, units, fire, movement } => wit::Command::SetStates(wit::StatesCommand { player: *player, units: unit_ids(units), fire: *fire, movement: *movement }),
            C::SelfDestruct { player, units } => wit::Command::SelfDestruct(wit::SelfDestructCommand { player: *player, units: unit_ids(units) }),
            C::Share { player, to, metal, energy } => wit::Command::Share(wit::ShareCommand { player: *player, to: *to, metal: metal.0, energy: energy.0 }),
            C::Signal { player, kind, at } => wit::Command::Signal(wit::SignalCommand { player: *player, kind: signal_kind(*kind), at: vec3(*at) }),
            C::SetToggle { player, units, on } => wit::Command::SetToggle(wit::ToggleCommand { player: *player, units: unit_ids(units), on: *on }),
        }
    }
}
