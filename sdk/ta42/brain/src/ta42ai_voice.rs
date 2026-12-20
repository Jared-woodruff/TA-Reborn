//! What TA42 AI tells its allies, and shows its maker.
//!
//! Its lines are the mod's own (`[computer_player.lines]` in its `mod.toml`, translated by its
//! `lang/`): the brain decides when one is worth saying and its module says it
//! ([`SkirmishAi::take_lines`]). Each is said at most once in a while, so allies hear news,
//! not a running commentary.
//!
//! Its marks are drawn over the battlefield and the minimap when the game runs with
//! `TA_AI_DEBUG=1` ([`SkirmishAi::mark_for_maker`]): the zones it charted with what it makes of
//! each, its base, and its forces with where they are going. Nobody else sees them, and they
//! change nothing in the battle.

use super::*;
use ta_ai_api::mark::colours;
use ta_ai_api::{Blank, Mark};

/// A line for TA42 AI's allies: the key of its words in the mod's manifest, and its blanks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub key: &'static str,
    pub blanks: Vec<(&'static str, Blank)>,
}

/// The most zones marked a think (the game keeps 1,024 marks a think, a zone takes up to two).
const ZONES_MARKED: usize = 400;

impl SkirmishAi {
    /// Says `key` to its allies (its module does: [`SkirmishAi::take_lines`]), unless it said it
    /// less than `quiet` ticks ago.
    pub(crate) fn tell_allies(&mut self, now: u64, quiet: u64, key: &'static str, blanks: Vec<(&'static str, Blank)>) {
        match self.said.iter_mut().find(|(k, _)| *k == key) {
            Some((_, at)) if now < at.saturating_add(quiet) => return,
            Some((_, at)) => *at = now,
            None => self.said.push((key, now)),
        }
        self.lines.push(Line { key, blanks });
    }

    /// The lines it has for its allies since it was last asked, for its module to say.
    pub fn take_lines(&mut self) -> Vec<Line> {
        std::mem::take(&mut self.lines)
    }

    /// What it charted as the battle began: the zones of land and water it divided the map
    /// into, and the metal fields among them.
    pub fn chart(&self) -> (usize, usize) {
        (self.zones.zones().len(), self.deposits.len())
    }

    /// Its marks for its maker, from what it made of the battle this think (`TA_AI_DEBUG=1`):
    ///
    /// - each zone with something in it, a circle: red where the enemy's threat there is more
    ///   than twice ours, green where ours is more than twice the enemy's and we have buildings
    ///   there, yellow between; the threat in figures beside those the enemy threatens;
    /// - its base, a white circle;
    /// - each zone force, an orange line from where its units are to the zone it goes for (a
    ///   raider's yellow).
    pub fn mark_for_maker(&self, sim: &Battle) {
        let radius = Fx::from_int(zones::ZONE_PX / 2 - 24);
        let mut marked = 0;
        for z in self.zones.zones() {
            if marked >= ZONES_MARKED {
                break;
            }
            let (enemy, own) = (z.enemy_threat(), z.own_threat());
            if enemy <= 0 && z.enemy_value <= 0 && z.own_building_value <= 0 {
                continue;
            }
            let colour = if enemy > own.saturating_mul(2) {
                colours::RED
            } else if own > enemy.saturating_mul(2) && z.own_building_value > 0 {
                colours::GREEN
            } else {
                colours::YELLOW
            };
            sim.mark(Mark::circle(z.center, radius, colour));
            if enemy > 0 {
                sim.mark(Mark::label(z.center, format!("{enemy} vs {own}"), colour));
            }
            marked += 1;
        }
        sim.mark(Mark::circle(self.base, Fx::from_int(600), colours::WHITE));
        for force in &self.ta42ai_forces {
            let Some(z) = self.zones.zone(force.zone) else { continue };
            let at: Vec<FxVec3> = force.units.iter().filter_map(|&id| sim.unit(id)).map(|u| u.pos).collect();
            let Some(first) = at.first() else { continue };
            let n = at.len() as i64;
            let (x, zz) = at.iter().fold((0i64, 0i64), |(x, zz), p| (x + p.x.to_int(), zz + p.z.to_int()));
            let from = FxVec3::from_ints(x / n, first.y.to_int(), zz / n);
            sim.mark(Mark::line(from, z.center, if force.raiding { colours::YELLOW } else { colours::ORANGE }));
        }
    }
}
