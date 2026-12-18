//! TA42AI builder demand and action priorities.
//!
//! TA42AI picks building work from a priority list of actions (defence, anti-air, power,
//! production, upstream support) and demand pushed by zones. TA Reborn already has the
//! executors for every concrete job in `economy.rs`; this module supplies the per-zone demand
//! and priority signals that the existing ladder reads at its own decision points, so TA42AI
//! personas respond to the zone ledger without pre-empting the proven economy ordering.

use super::*;

/// The main demand-driven builder actions in the TA42AI-style action board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Action {
    Defend,
    AntiAir,
    Power,
    Reclaim,
}

/// What the zone ledger and economy say the TA42AI action board should consider this think.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Demand {
    /// A zone with our buildings is out-threatened by known enemies.
    pub defended: bool,
    /// Largest such enemy threat (used for urgency).
    pub defend_threat: i64,
    /// Enemy aircraft threat across zones; drives anti-air priority.
    pub enemy_air: i64,
    /// Enemy ground direct and indirect threat across zones.
    pub enemy_direct: i64,
    pub enemy_indirect: i64,
    /// Enemy surface-ship threat across zones.
    pub enemy_naval: i64,
    /// Economy states copied from the shared ledger.
    pub power_short: bool,
    pub metal_short: bool,
}

impl SkirmishAi {
    /// Collect the TA42AI demand signals from the zone ledger and economy. Pure reads.
    pub(crate) fn ta42ai_demand(&self, s: &Survey) -> Demand {
        let ledger = self.ledger(s);
        let mut d = Demand {
            power_short: ledger.e_low || ledger.e_crit,
            metal_short: ledger.metal_starved,
            ..Demand::default()
        };
        for z in self.zones.zones() {
            d.enemy_air = d.enemy_air.saturating_add(z.enemy_class(threat::Class::Air));
            d.enemy_direct = d.enemy_direct.saturating_add(z.enemy_class(threat::Class::Direct));
            d.enemy_indirect = d.enemy_indirect.saturating_add(z.enemy_class(threat::Class::Indirect));
            d.enemy_naval = d.enemy_naval.saturating_add(z.enemy_class(threat::Class::Naval));
            let threat = z.enemy_threat();
            if z.own_building_value > 0 && threat > 0 && threat * 2 > z.own_threat().max(1) {
                d.defended = true;
                d.defend_threat = d.defend_threat.max(threat);
            }
        }
        d
    }

    /// The TA42AI action order for one think. Actions with no demand are omitted; remaining
    /// actions are sorted by descending priority with the action enum as a stable tie-break.
    pub(crate) fn ta42ai_action_order(&self, d: &Demand, s: &Survey) -> Vec<Action> {
        let mut scored: Vec<(i64, Action)> = Vec::new();
        let mut add = |priority: i64, action: Action| {
            if priority > 0 {
                scored.push((priority, action));
            }
        };
        if d.defended {
            let ground = (d.enemy_direct.saturating_add(d.enemy_indirect) / 1_000).min(20);
            add(100 + d.defend_threat.min(50) + ground, Action::Defend);
        }
        if d.enemy_air > 0 || self.air_threat(s.now) {
            add(85 + d.enemy_air.min(50), Action::AntiAir);
        }
        if d.power_short {
            add(80, Action::Power);
        }
        if d.metal_short {
            add(35, Action::Reclaim);
        }
        scored.sort_by_key(|&(priority, action)| (Reverse(priority), action));
        scored.into_iter().map(|(_, a)| a).collect()
    }
}
