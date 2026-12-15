//! Speed by where a unit is and how it is switched: its type's `LandSpeedMultiplier` and
//! `WaterSpeedMultiplier` (Supreme Commander's: the Salem walks at half speed on land, the
//! Megalith a quarter faster on the sea bed), and its toggle's `SpeedMultiplier` while the toggle
//! is on (the Usha-Ah at three quarters of its speed in its sniper mode). TA's units have none:
//! their type's speed, as ever. Walkers, vehicles, hovercraft and ships (`Sim::ground_step`, and
//! driven, `Sim::direct_step`); aircraft fly at their own.

use crate::defs::{Locomotion, UnitType};
use crate::fixed::Fx;
use crate::unit::Unit;
use crate::world::World;

use super::Sim;

impl Sim {
    /// A unit's top speed where it is and as it is switched now ([`top_speed`]).
    pub fn top_speed(&self, u: &Unit) -> Fx {
        top_speed(u, self.types.get(u.type_id), &self.world)
    }
}

/// A unit's top speed where it is and as it is switched: its type's (`UnitType::max_speed`) by its
/// share in the water (its base at or under the surface, over water, as `Sim::in_water_at` has it:
/// a ship, a hovercraft on the water, a walker on the sea bed) or on land, and by its toggle's
/// while that is on. An aircraft's, its type's.
pub(crate) fn top_speed(u: &Unit, t: &UnitType, world: &World) -> Fx {
    if t.locomotion == Locomotion::Air {
        return t.max_speed;
    }
    let wet = u.pos.y - t.waterline <= world.sea_level && world.depth_at(u.pos.x, u.pos.z) > Fx::ZERO;
    let share = if wet { t.water_speed } else { t.land_speed };
    let mut top = if share == Fx::ONE { t.max_speed } else { t.max_speed * share };
    if u.toggled && let Some(share) = t.abilities.toggle.as_ref().and_then(|toggle| toggle.speed) {
        top = top * share;
    }
    top
}
