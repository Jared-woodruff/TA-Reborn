//! What comes out of a unit as it is destroyed (a unit type's `[DEATHSPAWN]`: `ta_data::SpawnDef`):
//! the crew of a carrier, the brood of a nest; and out of one a weapon had taken over (that weapon's
//! `[CAPTURESPAWN]`, from its time on: `combat/takeover.rs`). Once all the blasts of the tick's deaths are over
//! ([`Sim::process_deaths`]), so that none goes up in the blast it came out of, its units stand
//! finished round where it fell, its side's: on the nearest free spots of one ground, aircraft in
//! flight. They go on with the way it was on (its moves, attack-moves and patrol points), and where
//! it was on none each attack-moves `Scatter` outwards, if its section gives that, else stays.
//! Nothing comes out of a unit that was not finished, that was taken apart, became another or was
//! taken off the map, that was being carried, or whose side is beaten; nor more than its side may
//! have (the destroyed one's own place is free for the first of them).

use crate::defs::Locomotion;
use crate::fixed::{Fx, FxVec3, cos, heading_of, sin};
use crate::unit::{Order, Unit, UnitId};
use crate::world::World;

use super::Sim;

/// One kind of unit that comes out of another (`ta_data::SpawnDef`), compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnSpec {
    pub unit_type: usize,
    pub count: u32,
    /// How far outwards they attack-move where the one they come out of was on no way (none: 0).
    pub scatter: Fx,
    /// Out of a unit taken over: from how many ticks after that on.
    pub after: u64,
}

/// The units a section gives (`defs`), those the data has, but for the unit itself (`parent`).
pub(crate) fn compile_spawns(defs: &[ta_data::SpawnDef], parent: &str, data: &ta_data::GameData) -> Vec<SpawnSpec> {
    defs.iter()
        .filter_map(|d| {
            let unit_type = data.unit_id(&d.unit).filter(|&k| !data.units[k].name.eq_ignore_ascii_case(parent))?;
            Some(SpawnSpec {
                unit_type,
                count: d.count.min(ta_data::spawn::MAX_SPAWN),
                scatter: Fx::from_f64(d.scatter.clamp(0.0, 1.0e5)),
                after: (d.after.clamp(0.0, 1.0e6) * crate::cob::TICKS_PER_SECOND as f64).round() as u64,
            })
        })
        .collect()
}

/// A unit destroyed that others come out of: whose they are, where, and the way it was on.
pub(crate) struct LetOut {
    pub owner: u8,
    pub at: FxVec3,
    pub heading: i32,
    pub kinds: Vec<SpawnSpec>,
    pub way: Vec<Order>,
    /// It had come with a scenario's wave: they go after the player as it did.
    pub hunts: bool,
}

/// How many spots round it are looked at for each kind (seven rings of them).
const SPOTS: i32 = 169;

impl Sim {
    /// What comes out of `id`, just destroyed (`process_deaths`).
    pub(crate) fn coming_out(&self, id: UnitId) -> Option<LetOut> {
        let u = self.unit(id)?;
        let kinds: Vec<SpawnSpec> = self.lets_out(u).filter(|&(_, after)| after == 0).map(|(k, _)| k.clone()).collect();
        if kinds.is_empty() || !u.is_complete() || u.removed || u.carried_by.is_some() {
            return None;
        }
        let way = u.orders.iter().filter(|o| matches!(o, Order::Move(_) | Order::Fight(_) | Order::Patrol(_))).cloned().collect();
        let hunts = self.mission.as_ref().is_some_and(|m| m.hunters.iter().any(|h| h.id == id));
        Some(LetOut { owner: u.owner, at: u.pos, heading: u.heading, kinds, way, hunts })
    }

    /// The units that come out of `u` once it is destroyed, its type's and those of the weapon that took
    /// it over, each with the ticks left until they would.
    pub fn lets_out<'a>(&'a self, u: &'a Unit) -> impl Iterator<Item = (&'a SpawnSpec, u64)> + 'a {
        let taken = u.taken().and_then(|taken| Some((self.weapon_types.get(taken.weapon?).takeover.as_ref()?, taken.since)));
        let own = self.types.get(u.type_id).death_spawn.iter().map(|k| (k, 0));
        own.chain(taken.into_iter().flat_map(move |(take, since)| take.spawns.iter().map(move |k| (k, (since + k.after).saturating_sub(self.tick)))))
    }

    /// Lets them out, in the order the units were destroyed.
    pub(crate) fn let_out(&mut self, out: Vec<LetOut>) {
        if out.is_empty() {
            return;
        }
        // (The dead hold no places under the limit: they are counted until the tick is over.)
        let mut dead: Vec<Vec<(usize, i64)>> = vec![Vec::new(); self.players.len()];
        for u in self.units.each().filter(|u| u.dead) {
            let Some(kinds) = dead.get_mut(u.owner as usize) else { continue };
            match kinds.iter_mut().find(|(t, _)| *t == u.type_id) {
                Some((_, n)) => *n -= 1,
                None => kinds.push((u.type_id, -1)),
            }
        }
        let types = self.types.clone();
        // (Those already out, which the grid has not yet.)
        let mut fresh: Vec<(FxVec3, Fx)> = Vec::new();
        for burst in out {
            if self.players.get(burst.owner as usize).is_none_or(|p| p.defeated) {
                continue;
            }
            let mut together = Vec::new();
            for kind in &burst.kinds {
                let t = types.get(kind.unit_type);
                for at in self.spots_round(kind.unit_type, burst.at, kind.count, &fresh) {
                    let mut more = dead[burst.owner as usize].clone();
                    match more.iter_mut().find(|(t, _)| *t == kind.unit_type) {
                        Some((_, n)) => *n += 1,
                        None => more.push((kind.unit_type, 1)),
                    }
                    if self.places_with(burst.owner, &more) > self.unit_limit {
                        break;
                    }
                    let out_of_it = (at - burst.at).xz();
                    let heading = if out_of_it == FxVec3::ZERO { burst.heading } else { heading_of(out_of_it) };
                    let Some(id) = self.spawn_unit(kind.unit_type, burst.owner, at, heading, true) else { continue };
                    fresh.push((at, half_width(t)));
                    together.push(id);
                    if t.locomotion == Locomotion::Air {
                        self.put_in_flight(id, None);
                    }
                    if t.locomotion == Locomotion::Static {
                        continue;
                    }
                    if !burst.way.is_empty() {
                        for (k, order) in burst.way.iter().enumerate() {
                            self.order_unit(burst.owner, id, order, k > 0);
                        }
                    } else if kind.scatter > Fx::ZERO {
                        let (w, h) = self.world.size_px();
                        let to = at + FxVec3::new(sin(heading) * kind.scatter, Fx::ZERO, cos(heading) * kind.scatter);
                        self.order_unit(burst.owner, id, &Order::Fight(FxVec3::new(to.x.clamp(Fx::ZERO, w), to.y, to.z.clamp(Fx::ZERO, h))), false);
                    }
                    if burst.hunts && let Some(m) = &mut self.mission {
                        m.hunters.push(crate::mission::Hunter::new(id));
                    }
                }
            }
            self.form_squads(&together);
        }
    }

    /// Up to `count` free spots round `at` for units of `type_id`, the nearest first: on rings about
    /// it, clear of every unit standing there and of those of `fresh`, all on the ground of the first
    /// (a building on the nearest free site). Fewer where there is no room for more.
    fn spots_round(&self, type_id: usize, at: FxVec3, count: u32, fresh: &[(FxVec3, Fx)]) -> Vec<FxVec3> {
        let t = self.types.get(type_id);
        if t.locomotion == Locomotion::Static {
            return self.find_build_site(type_id, at, 8).into_iter().collect();
        }
        let air = t.locomotion == Locomotion::Air;
        let spec = self.move_spec(type_id);
        let own = half_width(t);
        let spacing = (own * 2 + Fx::from_int(6)).max(Fx::from_int(20));
        let (w, h) = self.world.size_px();
        let margin = Fx::from_int(32);
        let reach = spacing * 8 + Fx::from_int(128);
        let mut near = Vec::new();
        self.grid.query(at, reach, &mut near);
        let mut standing: Vec<(FxVec3, Fx)> = near
            .iter()
            .filter_map(|&slot| self.units.get(slot as usize).and_then(|u| u.as_ref()))
            .filter(|u| !u.dead && u.carried_by.is_none() && self.types.get(u.type_id).locomotion != Locomotion::Static)
            .map(|u| (u.pos, half_width(self.types.get(u.type_id))))
            .chain(fresh.iter().copied())
            .collect();
        let mut ground = None;
        let mut out = Vec::new();
        for k in 0..SPOTS {
            if out.len() as u32 >= count {
                break;
            }
            let p = crate::cheats::ring_spot(at, spacing, k);
            let inside = p.x > margin && p.z > margin && p.x < w - margin && p.z < h - margin;
            if !inside || standing.iter().any(|&(q, r)| p.within_xz(q, r + own)) {
                continue;
            }
            if !air {
                let cell = World::pos_to_anchor(p, spec.footprint);
                if !self.world.passable(&spec, cell, None) {
                    continue;
                }
                let region = self.world.component(&spec, cell);
                if *ground.get_or_insert(region) != region {
                    continue;
                }
            }
            standing.push((p, own));
            out.push(p);
        }
        out
    }
}

/// Half the width a unit of `t` takes up.
fn half_width(t: &crate::defs::UnitType) -> Fx {
    Fx::from_int(t.footprint.0.max(t.footprint.1) as i64 * 8)
}
