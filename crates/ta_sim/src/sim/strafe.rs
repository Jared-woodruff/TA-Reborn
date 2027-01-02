//! Gunships strafing. An aircraft that hovers to attack (`HoverAttack`: TA's Brawler and Rapier,
//! and mods' gunships) does not hang still in the air while it fires: it slides round what it
//! fires on, its nose kept on it, as TA's gunships hover round their targets while they attack
//! (the Spring engine's reimplementation of TA strafes its gunships the same way).
//!
//! Wherever its orders would have it hold still in the air (an attack order's target within
//! reach, an attack-move or a patrol stopped to fight, a guard beside its ward, or nothing to do
//! but fire at will), a gunship strafes instead ([`Sim::strafes`]): along legs from one point to
//! the next of a circle round what it fires on, a little inside where an attack order stops it
//! and within its sight of it ([`Sim::strafe_reach`]), each leg ending [`STRAFE_SWING`] round
//! from where it is, on round the way it was going or back the other way, as the game's random
//! numbers fall. It slides along each at its top speed, turning to keep its nose on its target
//! (`Sim::update_air`). With nothing to do and told to hold its position, it hovers where it is,
//! turning to what it fires on, as before; and so it does while it fires on at what has gone out of
//! its side's sight (`Sim::keeps_contact`), which it does not go round.

use super::*;
use crate::unit::{Strafe, Target};
use ta_data::unit::MAX_WEAPONS;

/// Each leg of a strafe ends this far round its circle from where the gunship is (65536 angle
/// units a turn: 34 to 69 degrees, 0.6 to 1.2 radians), one way or the other, either as likely.
const STRAFE_SWING: (i32, i32) = (6258, 12516);
/// Within this many px of the end of its leg, a gunship sets off along the next.
const STRAFE_REACHED: i64 = 20;
/// Its circle lies this many px inside nine tenths of its reach (where an attack order stops it,
/// `Sim::update_attack_order`).
const STRAFE_IN: i64 = 15;
/// Its legs end at least this many px inside the map's edges.
const STRAFE_MARGIN: i64 = 32;
/// It keeps this many px inside its sight of what it strafes round: a cell and a half of what its
/// side sees (`vision::VISION_CELL`, 32 px), which is looked at again every few ticks
/// (`vision::VISION_INTERVAL`), so that it never slips out of it.
const STRAFE_SIGHT_MARGIN: i64 = 48;

impl Sim {
    /// Whether gunship `u` of `t`, firing on what it holds over, strafes round it: with orders that
    /// hold it still in the air (no way of their own to go: not a mission's hold, `Unit::holding`,
    /// nor on its way to a repair pad), or with nothing to do and free to move (not told to hold
    /// its position).
    pub(super) fn strafes(u: &Unit, t: &UnitType) -> bool {
        t.hover_attack && u.path_goal.is_none() && !u.repair_trip && if u.orders.is_empty() { u.move_state != 0 } else { !u.holding() }
    }

    /// The farthest a gunship with weapons reaching `reach` and eyes seeing `sight` (none: no
    /// limit) strafes from what it fires on, and where an attack order brings it in to: nine tenths
    /// of its reach, as for any unit (`Sim::update_attack_order`), and well within its sight of it
    /// ([`STRAFE_SIGHT_MARGIN`] inside), so that it does not lose sight of it as it goes round (a
    /// Rapier reaches 450 px and sees 350: strafing 390 px out with nothing else to see by, it lost
    /// sight of what it attacked, and its attack order ended).
    pub(crate) fn strafe_reach(reach: Fx, sight: Fx) -> Fx {
        let most = reach * 9 / 10;
        if sight > Fx::ZERO { most.min((sight - Fx::from_int(STRAFE_SIGHT_MARGIN)).max(sight / 2)) } else { most }
    }

    /// How far round `target` (at `tp`) gunship `u` of `t` strafes: [`Sim::strafe_reach`] for its
    /// weapons on it (else those it fires of its own accord, else those it never fires: a mod's radar plane
    /// sent along, `Sim::comes_along_to`), less [`STRAFE_IN`] (at most half of it less).
    fn strafe_radius(&self, u: &Unit, t: &UnitType, target: Target, tp: FxVec3) -> Fx {
        let own = u.weapon_slots(t);
        let dy = tp.y - (u.model_pos(t).y + t.model.height / 2);
        let reach = |w: usize| self.weapon_reach(self.weapon_types.get(w), dy);
        let on_it = (0..MAX_WEAPONS).filter(|&s| u.weapons[s].target == Some(target)).filter_map(|s| own[s]).map(reach).max();
        let any = || own.iter().flatten().filter(|&&w| !self.weapon_types.get(w).command_fire).map(|&w| reach(w)).max();
        let most = Self::strafe_reach(on_it.or_else(any).or_else(|| self.comes_along_to(t)).unwrap_or(Fx::ZERO), u.sight(t));
        (most - Fx::from_int(STRAFE_IN)).max(most / 2)
    }

    /// Gunship `id` of `t` strafing round `target` at `tp`: the point it slides to this tick, the
    /// end of the leg it is on. A new leg begins when it begins to strafe (or turns to something
    /// else) and once it has come within [`STRAFE_REACHED`] of the end of the last: one ending
    /// [`STRAFE_SWING`] round from where it is now, one way or the other as the game's random
    /// numbers fall (the other where that would end it beyond [`STRAFE_MARGIN`] of the map's
    /// edges; at the edge where both would). Of its speed it keeps what lies along the new leg's
    /// way (turning back, none).
    pub(super) fn strafe_leg(&mut self, id: UnitId, t: &UnitType, target: Target, tp: FxVec3) -> Option<FxVec3> {
        let u = self.unit(id)?;
        let radius = self.strafe_radius(u, t, target, tp);
        let (pos, heading, old) = (u.pos, u.heading, u.strafe);
        let (w, h) = self.world.size_px();
        let margin = Fx::from_int(STRAFE_MARGIN);
        let inside = |v: Fx, size: Fx| if size > margin * 2 { v.clamp(margin, size - margin) } else { size / 2 };
        let round = |bearing: i32| tp + heading_vector(bearing).scale(radius);
        let end = |bearing: i32| {
            let p = round(bearing);
            FxVec3::new(inside(p.x, w), pos.y, inside(p.z, h))
        };
        let way_to = |point: FxVec3, otherwise: i32| {
            let to = (point - pos).xz();
            if to.length_xz() > Fx::ONE { heading_of(to) } else { otherwise }
        };
        if let Some(s) = old.filter(|s| s.target == target) {
            let point = end(s.bearing);
            if !pos.within_xz(point, Fx::from_int(STRAFE_REACHED)) {
                self.unit_mut(id)?.strafe = Some(Strafe { way: way_to(point, s.way), ..s });
                return Some(point);
            }
        }
        // (The way it was going: along its last leg, else where it faces, as it comes in.)
        let was = old.map_or(heading, |s| s.way);
        let from = (pos - tp).xz();
        let now = if from.length_xz() < Fx::ONE { wrap_angle(heading + FULL_TURN / 2) } else { heading_of(from) };
        let swing = self.rng.range_i32(STRAFE_SWING.0, STRAFE_SWING.1);
        let side = if self.rng.chance(1, 2) { 1 } else { -1 };
        let on_map = |bearing: i32| {
            let p = round(bearing);
            inside(p.x, w) == p.x && inside(p.z, h) == p.z
        };
        let bearing = [side, -side].map(|side| wrap_angle(now + side * swing)).into_iter().find(|&b| on_map(b)).unwrap_or(wrap_angle(now + side * swing));
        let point = end(bearing);
        let way = way_to(point, was);
        let u = self.unit_mut(id)?;
        u.speed = u.speed * cos(wrap_angle(way - was)).max(Fx::ZERO);
        u.strafe = Some(Strafe { target, bearing, way });
        Some(point)
    }
}
