//! The nanolathe: a stream of glowing particles from a builder's nano emitter to whatever it
//! is building, repairing, capturing or resurrecting (and back from what it reclaims), and from
//! a repair pad to the aircraft it mends on its deck.
//!
//! Presentation only; the emitter is found by piece name (TA models call it `nanospray`,
//! `beam`, `nano1`...), so no unit script is run for it.

use glam::Vec3;
use ta_render::BeamInstance;
use ta_render::sprites::SpriteInstance;
use ta_sim::{Order, Sim, Unit, UnitId};

use super::Effects;

/// One nano particle, flying from `from` to `to`.
pub(super) struct Nano {
    from: Vec3,
    to: Vec3,
    born: f32,
    life: f32,
    /// Sideways wobble.
    swirl: Vec3,
}

const NANO_MAX: usize = 4_000;
/// Particles per second from a builder with TA's typical 100 worker time.
const NANO_RATE: f32 = 24.0;

/// Seconds a new frame's flare lasts.
const FRAME_FLARE: f32 = 1.2;

/// A new frame's flare `age` seconds in (0 to 1): up at once, held a moment, then fading out.
fn flare(age: f32) -> f32 {
    if !(0.0..FRAME_FLARE).contains(&age) {
        return 0.0;
    }
    let fade = ((FRAME_FLARE - age) / (FRAME_FLARE - 0.15)).min(1.0);
    fade * fade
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
    fn sprays(u: &Unit) -> bool {
        !u.dead && (u.in_build_stance || u.mending.is_some() && u.nano_piece.is_some())
    }

    /// What a builder is working on: (point, radius, towards the builder?).
    fn nano_target(sim: &Sim, u: &Unit) -> Option<(Vec3, f32, bool)> {
        if u.dead { return None; }
        // A repair pad: the aircraft it mends.
        if let Some(patient) = u.mending {
            return sim.unit(patient).filter(|p| !p.dead).map(|p| (Self::unit_centre(sim, p), sim.unit_type(p).radius.to_f32() * 0.8, false));
        }
        // Scripts can leave IN_BUILD_STANCE set while a constructor travels to its
        // next job. A pose alone must never draw a beam across the map.
        if !u.in_build_stance { return None; }
        let unit_target = |id: UnitId, reverse: bool| sim.unit(id)
            .filter(|t| !t.dead && (t.factory == Some(u.id) || sim.in_build_range(u, t.pos, sim.unit_type(t).footprint)))
            .map(|t| (Self::unit_centre(sim, t), sim.unit_type(t).radius.to_f32() * 0.8, reverse));
        let feature = |i: usize, reverse: bool| {
            sim.features.get(i).filter(|f| f.alive && {
                let def = &sim.data.features[f.def];
                sim.in_build_range(u, f.pos, (def.footprint_x, def.footprint_z))
            }).map(|f| {
                let def = &sim.data.features[f.def];
                (Vec3::from_array(f.pos.to_f32()) + Vec3::Y * 6.0, def.footprint_x.max(def.footprint_z) as f32 * 6.0, reverse)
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
    /// stall: `Economy::build_factor`, 0 with a store empty): its stream thins with it, and stops
    /// with the work. (Taking apart, reclaiming, pays: its stream runs on. A repair pad's mending
    /// is paid as building is.)
    fn paid_share(sim: &Sim, u: &Unit, reclaiming: bool) -> f32 {
        if reclaiming {
            return 1.0;
        }
        sim.players.get(u.owner as usize).map_or(1.0, |p| p.economy.build_factor.to_f32().clamp(0.0, 1.0))
    }

    /// Spawns and moves nano particles; draws the ones in view.
    pub(super) fn update_nano(&mut self, sim: &Sim, now: f32, dt: f32) {
        let view = self.view;
        let in_view = |p: Vec3| view.is_none_or(|(lo, hi)| p.x >= lo.x - 64.0 && p.x <= hi.x + 64.0 && p.z >= lo.y - 64.0 && p.z <= hi.y + 64.0);
        let mut streams = Vec::new();
        for u in sim.units() {
            if !Self::sprays(u) || !in_view(Vec3::from_array(u.pos.to_f32())) {
                continue;
            }
            if self.viewer.is_some_and(|pl| sim.seen_by(u, pl) != ta_sim::Seen::Visible) {
                continue;
            }
            let Some(target) = Self::nano_target(sim, u) else { continue };
            let t = sim.unit_type(u);
            streams.push((u.id, u.type_id, target, t.worker_rate.to_f32() * 30.0, Self::paid_share(sim, u, target.2)));
        }
        self.nano_lights.clear();
        for (id, type_id, (to, radius, reverse), worker, paid) in streams {
            // (Its glow on the work goes out with the spray.)
            if paid > 0.0 {
                self.nano_lights.push((to, radius));
            }
            let Some(u) = sim.unit(id) else { continue };
            let t = sim.unit_type(u);
            // The piece the unit's script names (factories alternate between two), else one
            // named like an emitter.
            let scripted = u.nano_piece.and_then(|p| u.cob.as_ref()?.program.piece_map.get(p as usize).copied().flatten());
            let from = match scripted.or_else(|| self.nano_piece(sim, type_id)) {
                Some(p) => Vec3::from_array(ta_sim::unit::piece_world_position(u, t, u.cob.as_ref(), p).to_f32()),
                None => Vec3::from_array(u.pos.to_f32()) + Vec3::Y * t.model.height.to_f32(),
            };
            // More workers, thicker stream (a Commander's 300 sprays three times a
            // constructor's 100), as much of it as is paid for (none in a stall).
            let rate = NANO_RATE * (worker / 100.0).clamp(0.5, 4.0) * paid;
            let mut n = rate * dt + self.rand();
            while n >= 1.0 && self.ambient_nano_len() < NANO_MAX {
                n -= 1.0;
                let spot = to + Vec3::new((self.rand() - 0.5) * 2.0, self.rand() * 0.3, (self.rand() - 0.5) * 2.0) * radius;
                let (a, b) = if reverse { (spot, from) } else { (from, spot) };
                let life = (a.distance(b) / 260.0).clamp(0.2, 1.4);
                let swirl = (Vec3::new(self.rand(), self.rand(), self.rand()) - 0.5) * 18.0;
                self.nano.push(Nano { from: a, to: b, born: now, life, swirl });
            }
        }
        self.nano.retain(|p| now - p.born < p.life);
        // Out along a gentle arc, the wobble fading as the particle arrives.
        let path = |p: &Nano, k: f32| p.from.lerp(p.to, k) + p.swirl * (k * std::f32::consts::PI).sin() + Vec3::Y * (k * (1.0 - k) * 16.0);
        for p in &self.nano {
            let k = ((now - p.born) / p.life).clamp(0.0, 1.0);
            let pos = path(p, k);
            if !in_view(pos) {
                continue;
            }
            // A fine streak of green light, a tenth of its way long, with a bright head that
            // flares as it reaches the work: a stream of sparks. (Large soft glows stacked up
            // where a Commander works close by into a white cloud hiding its arm.)
            let fade = (k * 5.0).min(1.0) * (1.0 - k * k);
            let arrive = ((k - 0.8) / 0.2).clamp(0.0, 1.0);
            let spark = arrive * (1.0 - arrive) * 4.0;
            let streak = BeamInstance::new(pos.to_array(), path(p, (k - 0.1).max(0.0)).to_array(), 2.4, [0.6 * fade, 2.4 * fade, 0.75 * fade], 1.0);
            self.beams.push(streak.core(0.2).tapered(1.2, 1.0).cover(0.4));
            self.additive.push(SpriteInstance::new(pos.to_array(), self.glow).scale(0.045 + 0.04 * spark).tint([0.35, 1.0, 0.45]).brightness(1.6 * fade + 2.2 * spark));
        }
    }

    /// A building's frame as it is laid on its site (its builder there, not yet spraying it): a
    /// bright green flare over the whole of it, fading over [`FRAME_FLARE`] seconds, that says
    /// where it has been put. (Not a factory's product, in its yard, nor one begun long ago, a
    /// saved game's.)
    pub(super) fn frames_laid(&mut self, sim: &Sim, now: f32) {
        for u in sim.units() {
            if u.dead || u.is_complete() || u.factory.is_some() || u.build_progress > ta_sim::Fx::ZERO || self.frames_laid.contains_key(&u.id) {
                continue;
            }
            if self.viewer.is_some_and(|pl| sim.seen_by(u, pl) != ta_sim::Seen::Visible) {
                continue;
            }
            self.frames_laid.insert(u.id, now);
        }
        self.frames_laid.retain(|id, born| now - *born < FRAME_FLARE && sim.unit(*id).is_some_and(|u| !u.dead));
        for (&id, &born) in &self.frames_laid {
            let Some(u) = sim.unit(id) else { continue };
            let t = sim.unit_type(u);
            let k = flare(now - born);
            if k <= 0.0 {
                continue;
            }
            let at = Self::unit_centre(sim, u);
            // (The glow sprite is 64 px across at scale 1: a wide soft halo over the footprint,
            // and a brighter heart.)
            let across = t.radius.to_f32().max(16.0) * 2.0;
            self.additive.push(SpriteInstance::new(at.to_array(), self.glow).scale(across * 1.6 / 64.0).tint([0.35, 1.0, 0.45]).brightness(3.0 * k));
            self.additive.push(SpriteInstance::new(at.to_array(), self.glow).scale(across * 0.7 / 64.0).tint([0.7, 1.0, 0.75]).brightness(5.0 * k));
            self.nano_lights.push((at, t.radius.to_f32() * k));
        }
    }

    fn ambient_nano_len(&self) -> usize {
        self.nano.len()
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

    /// A builder's stream is as thick as its work is paid for: none in a stall (a store empty),
    /// part while the stores give part of what the builders ask. Reclaiming runs on regardless.
    #[test]
    fn the_spray_thins_and_stops_as_the_stores_run_dry() {
        let mut data = ta_data::GameData::load(&ta_vfs::Vfs::new());
        data.units.push(ta_data::UnitDef::from_tdf(&ta_formats::tdf::parse("[UNITINFO] { UnitName=CON; Builder=1; WorkerTime=100; }").sections[0]).unwrap());
        let data = Arc::new(data);
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![20; 4096], features: vec![ta_formats::tnt::FEATURE_NONE; 4096], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: FxVec3::ZERO, metal: Fx::ZERO, energy: Fx::ZERO, ai: false };
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &[player], 7);
        let con = sim.spawn_unit(0, 0, FxVec3::from_ints(400, 20, 400), 0, true).unwrap();
        let share = |sim: &Sim, reclaiming| Effects::paid_share(sim, sim.unit(con).unwrap(), reclaiming);
        sim.players[0].economy.build_factor = Fx::ONE;
        assert_eq!(share(&sim, false), 1.0, "paid in full: the whole stream");
        sim.players[0].economy.build_factor = Fx::from_ratio(1, 4);
        assert_eq!(share(&sim, false), 0.25, "a quarter paid: a quarter of it");
        sim.players[0].economy.build_factor = Fx::ZERO;
        assert_eq!(share(&sim, false), 0.0, "a stall: none");
        assert_eq!(share(&sim, true), 1.0, "reclaiming pays: it runs on");
    }

    /// A frame laid flares at once, holds a moment, and fades out within its time.
    #[test]
    fn a_new_frame_flares_and_fades() {
        assert_eq!((flare(0.0), flare(0.1)), (1.0, 1.0), "at once, at its brightest");
        let (mid, late) = (flare(0.6), flare(1.1));
        assert!(mid < 1.0 && late < mid && late > 0.0, "fading: {mid} then {late}");
        assert_eq!((flare(FRAME_FLARE), flare(-0.1)), (0.0, 0.0));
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
        let (to, _, back) = Effects::nano_target(&sim, &at_work).expect("a spray to the aircraft it mends");
        assert!(Effects::sprays(&at_work) && !back && (to - Effects::unit_centre(&sim, sim.unit(plane).unwrap())).length() < 0.01, "from the pad to the aircraft's middle");
        sim.remove_unit(plane);
        assert!(Effects::nano_target(&sim, &at_work).is_none(), "no spray to an aircraft gone");
    }
}
