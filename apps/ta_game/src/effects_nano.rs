//! The nanolathe, as TA's looks: small squares in a few greens spraying out of a builder's nozzle in
//! a cone, straight and all as fast, into whatever it is building, repairing, capturing or
//! resurrecting (and back into the nozzle from what it reclaims), and from a repair pad to the
//! aircraft it mends on its deck.
//!
//! Presentation only; the emitter is found by piece name (TA models call it `nanospray`,
//! `beam`, `nano1`...), so no unit script is run for it.

use glam::Vec3;
use ta_render::sprites::SpriteInstance;
use ta_sim::{Order, Sim, Unit, UnitId};

use super::Effects;

/// One square of the spray, on its way from `from` to `to`.
pub(super) struct Nano {
    from: Vec3,
    to: Vec3,
    born: f32,
    life: f32,
    /// Which of [`GREENS`] it is.
    green: u8,
}

/// The most squares in the air at once, with High effects: when the builders in view would have more,
/// each thins its spray by as much.
const NANO_MAX: f32 = 12_000.0;
/// Squares a second from a builder of TA's typical 100 worker time.
const NANO_RATE: f32 = 170.0;
/// How far they fly in a second, world units: four a tick in TA. (Far work, a mod's nano turret's, takes
/// them no longer than [`LONGEST`].)
const NANO_SPEED: f32 = 120.0;
const LONGEST: f32 = 1.3;
/// A square's side, world units: two of TA's pixels.
const SQUARE: f32 = 2.0;
/// None is drawn smaller than so many of the screen's pixels: seen from high above there are fewer of
/// them instead.
const LEAST_PIXELS: f32 = 1.6;
/// Nor larger than this share of how far it is from the eye (in the cockpit beside a nozzle).
const NEAR: f32 = 0.016;
/// How wide the cone opens at most: its end's radius for its length.
const CONE: f32 = 0.36;
/// The greens, as light: pale, bright, leaf and deep. Not the ground's nor the plants' own.
const GREENS: [[f32; 3]; 4] = [[0.62, 1.1, 0.34], [0.26, 0.82, 0.1], [0.13, 0.5, 0.055], [0.055, 0.27, 0.03]];

/// What a builder is at work on: the middle of it, how far it reaches to the sides and up and down, and
/// whether the squares come back from it to the builder.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Work {
    at: Vec3,
    reach: f32,
    half: f32,
    back: bool,
}

impl Work {
    /// Where in it a square from (or back to) `nozzle` is bound, `by` three chances of 0 to 1: on a
    /// disc across the way there, as wide as the work but for the cone's own width, and somewhat
    /// before or beyond it.
    fn spot(&self, nozzle: Vec3, by: [f32; 3]) -> Vec3 {
        let way = self.at - nozzle;
        let far = way.length();
        let ahead = way.normalize_or(Vec3::Y);
        let side = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        let reach = self.reach.min(far * CONE);
        let (sin, cos) = (by[0] * std::f32::consts::TAU).sin_cos();
        let out = by[1].sqrt() * reach;
        self.at + side * (cos * out) + side.cross(ahead) * (sin * out * (self.half / reach.max(0.01)).min(1.0)) + ahead * ((by[2] - 0.5) * reach)
    }
}

/// How long a square flies `far`.
fn flight(far: f32) -> f32 {
    (far / NANO_SPEED).clamp(0.1, LONGEST)
}

/// Emitter pieces by preference.
fn emitter_rank(name: &str) -> Option<u8> {
    let n = name.to_ascii_lowercase();
    if n == "nanospray" || n.starts_with("nanospray") {
        Some(0)
    } else if n == "nanogun" || n == "nano" || n == "nano1" || n == "beam" || n == "beam1" {
        Some(1)
    } else if n.starts_with("nano") || n.starts_with("beam") {
        Some(2)
    } else if n.starts_with("flare") {
        Some(3)
    } else {
        None
    }
}

impl Effects {
    /// Model piece of a unit type's nano emitter, looked up once per type.
    fn nano_piece(&mut self, sim: &Sim, type_id: usize) -> Option<usize> {
        if let Some(&p) = self.nano_pieces.get(&type_id) {
            return p;
        }
        let t = sim.types.get(type_id);
        let p = t.model.pieces.iter().enumerate().filter_map(|(i, p)| emitter_rank(&p.name).map(|r| (r, i))).min().map(|(_, i)| i);
        self.nano_pieces.insert(type_id, p);
        p
    }

    fn unit_centre(sim: &Sim, u: &Unit) -> Vec3 {
        Vec3::from_array(u.pos.to_f32()) + Vec3::Y * (sim.unit_type(u).model.height.to_f32() * 0.5)
    }

    /// Whether a unit sprays: a builder in its build stance, or a repair pad mending an aircraft
    /// on its deck (`Unit::mending`) from a piece its script names (`Unit::nano_piece`: its
    /// script takes no stance, but TA's pads' scripts name their beams; its carriers' name no
    /// piece, and they spray nothing).
    pub(super) fn sprays(u: &Unit) -> bool {
        !u.dead && (u.in_build_stance || u.mending.is_some() && u.nano_piece.is_some())
    }

    /// What a builder is working on.
    fn nano_target(sim: &Sim, u: &Unit) -> Option<Work> {
        if u.dead { return None; }
        let unit = |t: &Unit, back: bool| {
            let kind = sim.unit_type(t);
            Work { at: Self::unit_centre(sim, t), reach: kind.radius.to_f32() * 0.8, half: kind.model.height.to_f32() * 0.5, back }
        };
        // A repair pad: the aircraft it mends.
        if let Some(patient) = u.mending {
            return sim.unit(patient).filter(|p| !p.dead).map(|p| unit(p, false));
        }
        // Scripts can leave IN_BUILD_STANCE set while a constructor travels to its
        // next job. A pose alone must never draw a beam across the map.
        if !u.in_build_stance { return None; }
        let unit_target = |id: UnitId, back: bool| sim.unit(id)
            .filter(|t| !t.dead && (t.factory == Some(u.id) || sim.in_build_range(u, t.pos, sim.unit_type(t).footprint)))
            .map(|t| unit(t, back));
        let feature = |i: usize, back: bool| {
            sim.features.get(i).filter(|f| f.alive && {
                let def = &sim.data.features[f.def];
                sim.in_build_range(u, f.pos, (def.footprint_x, def.footprint_z))
            }).map(|f| {
                let def = &sim.data.features[f.def];
                Work { at: Vec3::from_array(f.pos.to_f32()) + Vec3::Y * 6.0, reach: def.footprint_x.max(def.footprint_z) as f32 * 6.0, half: 5.0, back }
            })
        };
        match u.orders.front() {
            Some(Order::Reclaim(f)) => feature(*f, true),
            Some(Order::Resurrect(f)) => feature(*f, false),
            Some(Order::ReclaimUnit(t)) => unit_target(*t, true),
            Some(Order::Capture(t)) => unit_target(*t, false),
            // (Not while a factory that builds only standing holds its build: `Unit::build_hold`.)
            _ => u.build.filter(|b| b.started && b.target != u.id && u.build_hold.is_none()).and_then(|b| unit_target(b.target, false)),
        }
    }

    /// How much of its spray a builder's work gets of what it asks of its side's stores (TA's
    /// stall: `Economy::pace`, 0 with a store it draws on empty). Building a frame (a construction, a
    /// factory's product), its stream thins with it, and stops with the work. Its other work is
    /// not paid from the stores, and its stream runs on: taking apart (reclaiming pays), a repair
    /// (free in TA, a repair pad's mending too), capturing and resurrecting.
    fn paid_share(sim: &Sim, u: &Unit) -> f32 {
        if u.mending.is_some() || matches!(u.orders.front(), Some(Order::Reclaim(_) | Order::Resurrect(_) | Order::ReclaimUnit(_) | Order::Capture(_))) {
            return 1.0;
        }
        let Some(frame) = u.build.filter(|b| b.target != u.id).and_then(|b| sim.unit(b.target)).filter(|t| !t.finished) else { return 1.0 };
        let t = sim.unit_type(frame);
        sim.players.get(u.owner as usize).map_or(1.0, |p| p.economy.pace(t.cost_metal, t.cost_energy).to_f32().clamp(0.0, 1.0))
    }

    /// Sprays the squares due and moves those in the air; draws the ones in view.
    pub(super) fn update_nano(&mut self, sim: &Sim, about: &super::About, now: f32, dt: f32) {
        let view = self.view;
        let in_view = |p: Vec3| view.is_none_or(|(lo, hi)| p.x >= lo.x - 64.0 && p.x <= hi.x + 64.0 && p.z >= lo.y - 64.0 && p.z <= hi.y + 64.0);
        // From high above, fewer squares as much larger as it takes to see one: as much green in all.
        let shown = (SQUARE * self.pixels / LEAST_PIXELS).clamp(0.05, 1.0);
        self.nano_lights.clear();
        let mut streams = Vec::new();
        for u in about.those(super::About::SPRAYING) {
            if !in_view(Vec3::from_array(u.pos.to_f32())) {
                continue;
            }
            if self.viewer.is_some_and(|pl| sim.seen_by(u, pl) != ta_sim::Seen::Visible) {
                continue;
            }
            let Some(work) = Self::nano_target(sim, u) else { continue };
            // (Its glow on the work goes out with the spray.)
            let paid = Self::paid_share(sim, u);
            if paid <= 0.0 {
                continue;
            }
            self.nano_lights.push((work.at, work.reach));
            let t = sim.unit_type(u);
            // The piece the unit's script names (factories alternate between two), else one
            // named like an emitter.
            let scripted = u.nano_piece.and_then(|p| u.cob.as_ref()?.program.piece_map.get(p as usize).copied().flatten());
            let nozzle = match scripted.or_else(|| self.nano_piece(sim, u.type_id)) {
                Some(p) => Vec3::from_array(ta_sim::unit::piece_world_position(u, t, u.cob.as_ref(), p).to_f32()),
                None => Vec3::from_array(u.pos.to_f32()) + Vec3::Y * t.model.height.to_f32(),
            };
            // More workers, a thicker spray (a Commander's 300 nearly twice a constructor's 100: three
            // times as many squares would be a solid bar), as much of it as is paid for (none in a stall).
            let worker = t.worker_rate.to_f32() * 30.0;
            streams.push((nozzle, work, NANO_RATE * (worker / 100.0).sqrt().clamp(0.7, 2.2) * paid * shown * shown));
        }
        // As many in the air as there is room for, shared out among the builders in view.
        let room = NANO_MAX * self.detail.budget.min(1.5);
        let wanted: f32 = streams.iter().map(|(nozzle, work, rate)| rate * flight(nozzle.distance(work.at))).sum();
        let share = (room / wanted.max(1.0)).min(1.0);
        for (nozzle, work, rate) in streams {
            let mut due = rate * share * dt + self.rand();
            while due >= 1.0 && (self.nano.len() as f32) < room * 1.2 {
                due -= 1.0;
                let by = [self.rand(), self.rand(), self.rand()];
                let spot = work.spot(nozzle, by);
                let jet = nozzle + self.rand_dir();
                let (from, to) = if work.back { (spot, jet) } else { (jet, spot) };
                // (Not all of a frame's at once: slow frames would send them out in shells.)
                let born = now - self.rand() * dt;
                self.spray(from, to, born, flight(from.distance(to)));
            }
        }
        self.nano.retain(|p| now - p.born < p.life);
        let side = SQUARE / shown;
        for p in &self.nano {
            // (Those of a wreck that rises come one after another: not on their way yet.)
            if p.born > now {
                continue;
            }
            let k = ((now - p.born) / p.life).clamp(0.0, 1.0);
            let pos = p.from.lerp(p.to, k);
            if !in_view(pos) {
                continue;
            }
            let near = self.eye.map_or(f32::MAX, |eye| eye.distance(pos) * NEAR);
            // (Taken in by the work, or the nozzle, over the last tenth of its way.)
            let left = ((1.0 - k) * 10.0).min(1.0);
            self.additive.push(SpriteInstance::new(pos.to_array(), self.square).scale(side.min(near) * left).tint(GREENS[p.green as usize]).solid());
        }
    }

    /// A square on its way from `from` to `to` for `life` seconds, in any of the greens.
    fn spray(&mut self, from: Vec3, to: Vec3, born: f32, life: f32) {
        let green = (self.rand() * GREENS.len() as f32) as u8;
        self.nano.push(Nano { from, to, born, life, green });
    }

    /// One of them for the letters (`effects_letters.rs`): twice as fast, for they are built in a second.
    pub(super) fn mote(&mut self, from: Vec3, to: Vec3, now: f32) {
        if (self.nano.len() as f32) < NANO_MAX {
            self.spray(from, to, now, (from.distance(to) / (NANO_SPEED * 2.2)).clamp(0.2, 1.4));
        }
    }

    /// The wreck that stood up as the unit `id`, one of a mod's having gone into it (`SimEvent::UnitRaised`):
    /// the squares fly in from all round and close over it, and the dust it lay in is pushed out.
    pub(super) fn raised(&mut self, sim: &Sim, id: UnitId, now: f32) {
        let Some(u) = sim.unit(id) else { return };
        let foot = Vec3::from_array(u.pos.to_f32());
        if !self.sees(sim, foot) || !self.in_view(foot, 64.0) {
            return;
        }
        let t = sim.unit_type(u);
        let (round, tall) = (t.radius.to_f32().max(8.0), t.model.height.to_f32().max(8.0));
        // As many as a builder of some size sprays in a second, over half a second.
        let squares = (12.0 * round * self.detail.budget.min(1.0)).min(400.0) as u32;
        for _ in 0..squares {
            if self.nano.len() as f32 >= NANO_MAX {
                break;
            }
            let (sin, cos) = (self.rand() * std::f32::consts::TAU).sin_cos();
            let way = Vec3::new(cos, 0.0, sin);
            let to = foot + way * (round * 0.7 * self.rand().sqrt()) + Vec3::Y * (tall * self.rand());
            let from = foot + way * (round * (1.8 + 0.8 * self.rand())) + Vec3::Y * (tall * 1.4 * self.rand());
            let born = now + 0.45 * self.rand();
            self.spray(from, to, born, flight(from.distance(to)).max(0.25));
        }
        if sim.world.sea_level <= u.pos.y {
            self.dust_out(foot, round, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use ta_sim::{Fx, FxVec3};

    #[test]
    fn a_stale_build_stance_never_draws_a_distant_or_unstarted_assist() {
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        for text in [
            "[UNITINFO] { UnitName=SUB; Builder=1; CanMove=1; MaxVelocity=2; BuildDistance=64; MinWaterDepth=20; Floater=1; }",
            "[UNITINFO] { UnitName=BUILDING; MaxDamage=1000; BuildTime=600; FootprintX=4; FootprintZ=4; MinWaterDepth=20; Floater=1; }",
        ] {
            data.units.push(ta_data::UnitDef::from_tdf(&ta_formats::tdf::parse(text).sections[0]).unwrap());
        }
        let data = Arc::new(data);
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 100, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![0; 4096], features: vec![ta_formats::tnt::FEATURE_NONE; 4096], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false };
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &[player], 7);
        let sub = sim.spawn_unit(0, 0, FxVec3::from_ints(100, 0, 100), 0, true).unwrap();
        let target = sim.spawn_unit(1, 0, FxVec3::from_ints(750, 0, 750), 0, false).unwrap();
        let mut builder = sim.unit(sub).unwrap().clone();
        builder.in_build_stance = true;
        builder.build = Some(ta_sim::unit::BuildJob { target, started: true });
        assert!(Effects::nano_target(&sim, &builder).is_none(), "no beam across the sea");
        let close = sim.unit(target).unwrap().pos + FxVec3::from_ints(-80, 0, 0);
        builder.pos = close;
        assert!(Effects::nano_target(&sim, &builder).is_some(), "beam starts within range");
        builder.build.as_mut().unwrap().started = false;
        assert!(Effects::nano_target(&sim, &builder).is_none(), "wait for the assist job to start");
        builder.build.as_mut().unwrap().started = true;
        sim.remove_unit(target);
        assert!(Effects::nano_target(&sim, &builder).is_none(), "no beam to a removed target");
    }

    /// A builder's stream is as thick as its work is paid for: building a frame, none in a stall
    /// (a store empty), part while the stores give part of what the builders ask. Work not paid
    /// from the stores runs on regardless: a repair (free in TA) and taking apart.
    #[test]
    fn the_spray_thins_and_stops_as_the_stores_run_dry() {
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        for text in [
            "[UNITINFO] { UnitName=CON; Builder=1; WorkerTime=100; }",
            "[UNITINFO] { UnitName=HUT; MaxDamage=1000; BuildTime=600; BuildCostMetal=100; BuildCostEnergy=100; FootprintX=2; FootprintZ=2; }",
            "[UNITINFO] { UnitName=MAKER; MaxDamage=1000; BuildTime=600; BuildCostEnergy=100; FootprintX=2; FootprintZ=2; }",
        ] {
            data.units.push(ta_data::UnitDef::from_tdf(&ta_formats::tdf::parse(text).sections[0]).unwrap());
        }
        let data = Arc::new(data);
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![20; 4096], features: vec![ta_formats::tnt::FEATURE_NONE; 4096], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false };
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &[player], 7);
        let con = sim.spawn_unit(0, 0, FxVec3::from_ints(400, 20, 400), 0, true).unwrap();
        let frame = sim.spawn_unit(1, 0, FxVec3::from_ints(440, 20, 400), 0, false).unwrap();
        let hut = sim.spawn_unit(1, 0, FxVec3::from_ints(360, 20, 400), 0, true).unwrap();
        let mut builder = sim.unit(con).unwrap().clone();
        builder.in_build_stance = true;
        builder.build = Some(ta_sim::unit::BuildJob { target: frame, started: true });
        sim.players[0].economy.metal_factor = Fx::ONE;
        assert_eq!(Effects::paid_share(&sim, &builder), 1.0, "paid in full: the whole stream");
        sim.players[0].economy.metal_factor = Fx::from_ratio(1, 4);
        assert_eq!(Effects::paid_share(&sim, &builder), 0.25, "a quarter paid: a quarter of it");
        sim.players[0].economy.metal_factor = Fx::ZERO;
        assert_eq!(Effects::paid_share(&sim, &builder), 0.0, "a stall: none");
        let maker = sim.spawn_unit(2, 0, FxVec3::from_ints(480, 20, 400), 0, false).unwrap();
        let mut thrifty = builder.clone();
        thrifty.build = Some(ta_sim::unit::BuildJob { target: maker, started: true });
        assert_eq!(Effects::paid_share(&sim, &thrifty), 1.0, "no metal in it: a shortage of metal is nothing to it");
        let mut mender = builder.clone();
        mender.build = Some(ta_sim::unit::BuildJob { target: hut, started: true });
        assert_eq!(Effects::paid_share(&sim, &mender), 1.0, "a repair is free: it runs on in a stall");
        let mut taker = builder.clone();
        taker.orders.push_front(Order::ReclaimUnit(hut));
        assert_eq!(Effects::paid_share(&sim, &taker), 1.0, "reclaiming pays: it runs on");
    }

    /// The spray is a cone: from the nozzle it opens evenly to the work's width, never wider than its own, near work
    /// or far, level or straight up, and no higher or lower than the work stands.
    #[test]
    fn the_spray_opens_in_a_cone_over_the_work() {
        let nozzle = Vec3::new(100.0, 20.0, 100.0);
        let chances = |n: usize| (0..n).flat_map(move |i| (0..n).flat_map(move |j| (0..3).map(move |k| [i as f32 / n as f32, (j as f32 + 0.5) / n as f32, k as f32 / 2.0])));
        for (at, reach, half) in [([190.0, 10.0, 130.0], 30.0, 20.0), ([112.0, 24.0, 100.0], 40.0, 6.0), ([700.0, 40.0, 100.0], 60.0, 50.0), ([100.0, 90.0, 100.0], 20.0, 20.0)] {
            let work = Work { at: Vec3::from_array(at), reach, half, back: false };
            let (way, far) = ((work.at - nozzle).normalize(), nozzle.distance(work.at));
            let widest = reach.min(far * CONE);
            let mut seen = 0.0f32;
            for by in chances(12) {
                let to = work.spot(nozzle, by) - nozzle;
                let along = to.dot(way);
                let off = (to - way * along).length();
                assert!(off <= widest + 0.01 && (along - far).abs() <= widest * 0.5 + 0.01, "{off} off its way at {along} of {far}, {widest} at most");
                seen = seen.max(off);
                if way.y.abs() < 0.3 {
                    assert!((to.y + nozzle.y - work.at.y).abs() <= half + widest * 0.5, "no higher than the work");
                }
            }
            assert!(seen > widest * 0.9, "as wide as the work, {seen} of {widest}");
        }
        assert!((flight(60.0) - 0.5).abs() < 0.001 && flight(5000.0) == LONGEST, "all as fast, far work's faster");
    }

    #[test]
    fn a_repair_pad_sprays_the_aircraft_it_mends() {
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        for text in [
            "[UNITINFO] { UnitName=PAD; Builder=1; WorkerTime=200; IsAirBase=1; FootprintX=4; FootprintZ=4; }",
            "[UNITINFO] { UnitName=PLANE; CanFly=1; CanMove=1; MaxVelocity=5; MaxDamage=1000; FootprintX=1; FootprintZ=1; }",
        ] {
            data.units.push(ta_data::UnitDef::from_tdf(&ta_formats::tdf::parse(text).sections[0]).unwrap());
        }
        let data = Arc::new(data);
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![20; 4096], features: vec![ta_formats::tnt::FEATURE_NONE; 4096], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false };
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &[player], 7);
        let pad = sim.spawn_unit(0, 0, FxVec3::from_ints(400, 20, 400), 0, true).unwrap();
        let plane = sim.spawn_unit(1, 0, FxVec3::from_ints(400, 20, 400), 0, true).unwrap();
        let mut at_work = sim.unit(pad).unwrap().clone();
        assert!(!Effects::sprays(&at_work) && Effects::nano_target(&sim, &at_work).is_none(), "nothing to mend, no spray");
        at_work.mending = Some(plane);
        assert!(!Effects::sprays(&at_work), "nor from a pad whose script names no piece to spray from (TA's carriers)");
        at_work.nano_piece = Some(1);
        let work = Effects::nano_target(&sim, &at_work).expect("a spray to the aircraft it mends");
        assert!(Effects::sprays(&at_work) && !work.back && (work.at - Effects::unit_centre(&sim, sim.unit(plane).unwrap())).length() < 0.01, "from the pad to the aircraft's middle");
        sim.remove_unit(plane);
        assert!(Effects::nano_target(&sim, &at_work).is_none(), "no spray to an aircraft gone");
    }
}
