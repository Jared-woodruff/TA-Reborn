//! Watching a battle rather than playing it (a replay, spectating, a beaten player watching on):
//! whose eyes the view has and whose figures the HUD shows, and what of the battle is told to its
//! history for someone watching (the companion screen's EVENTS, the battle's event history).
//!
//! A beaten player who keeps watching a team game sees what their team sees while it fights on
//! (the team shares one sight, `Sim::vision_slot`), and of the players' figures only the team's,
//! as the HUD's allies rules have it ([`Game::may_inspect`]); once the team is out or the battle is
//! over, everything. What they see is the view's alone: nothing they could order or the battle
//! could hear changes.

use std::collections::VecDeque;

use glam::Vec3;
use ta_sim::{Seen, UnitId};

use super::{Game, KillNote, Link, Tone};
use crate::battle_history::Topic;

/// How long (seconds of battle) a player's units, or their Commander, under attack are not told
/// again near the place last told; how far off (world units) is another fight.
const QUIET: f32 = 30.0;
const ELSEWHERE: f32 = 700.0;
/// The notable kills kept for the companion screen's kill feed.
const KILLS_KEPT: usize = 24;

/// Whose eyes the view has and whose figures the HUD shows, watching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eyes {
    /// Whose fog of war the battle is seen through (none: no fog, everything).
    pub vision: Option<u8>,
    /// Whose economy, forces and production the HUD shows.
    pub figures: u8,
}

/// [`Eyes`] from what decides them: the player chosen to watch (`view_as`; none: everyone), and
/// for a beaten player watching their team fight on, `team`: their seat and their allies still in
/// (a bit each). They see what their team sees whoever they chose, and the figures of the one of
/// their team they chose: of the first ally still in when they chose none, or an enemy.
pub fn eyes(view_as: Option<u8>, team: Option<(u8, u64)>) -> Eyes {
    match team {
        Some((me, allies)) => {
            let on_team = |p: u8| p == me || p < 64 && allies & 1 << p != 0;
            let first = (0..64u8).find(|&p| allies & 1 << p != 0).unwrap_or(me);
            Eyes { vision: Some(me), figures: view_as.filter(|&p| on_team(p)).unwrap_or(first) }
        }
        None => Eyes { vision: view_as, figures: view_as.unwrap_or(0) },
    }
}

/// Names as watching gives them (`labels`, by player): a name another player has too (computer
/// players of one difficulty, four "Reborn AI (Hard)") with the player's number after it.
pub fn numbered(labels: &[String]) -> Vec<String> {
    labels
        .iter()
        .enumerate()
        .map(|(i, label)| if labels.iter().filter(|other| *other == label).count() > 1 { ta_ui::i18n::tf("{name} {n}", &[("name", label), ("n", &(i + 1))]) } else { label.clone() })
        .collect()
}

/// Whether a fight at `at` (seconds into the battle: `now`) is news to the history, the last one
/// told being `last`: not when one was told lately and near it. Keeps it when it is.
fn news(last: &mut Option<(Vec3, f32)>, at: Vec3, now: f32) -> bool {
    let news = last.is_none_or(|(place, told)| now - told > QUIET || place.distance(at) > ELSEWHERE);
    if news {
        *last = Some((at, now));
    }
    news
}

/// Whether a kill is told to someone watching: one of the team's own losses (`ours`; everyone's
/// to a spectator), or another's where the watcher's eyes saw it fall (`in_sight`).
fn told_kill(ours: bool, in_sight: bool) -> bool {
    ours || in_sight
}

/// Whether a kill told to someone watching says who made it: always to a spectator
/// (`team_bound`: a beaten player watching their team fight on); to the beaten player, one of
/// their team's (`killer_on_team`) always, another's only while the team sees it (`killer_seen`).
fn names_killer(team_bound: bool, killer_on_team: bool, killer_seen: bool) -> bool {
    !team_bound || killer_on_team || killer_seen
}

/// What the battle's history has been told while watching: where and when each player's units,
/// and their Commander, were last told to be under attack, and the notable kills lately (the
/// companion screen's kill feed), with where each fell.
#[derive(Default)]
pub struct Told {
    attacks: Vec<Option<(Vec3, f32)>>,
    commanders: Vec<Option<(Vec3, f32)>>,
    pub kills: VecDeque<(KillNote, Vec3)>,
}

impl Told {
    /// Whether `player`'s units (their Commander: `commander`) under attack at `at` is news.
    fn attack_is_news(&mut self, player: u8, commander: bool, at: Vec3, now: f32) -> bool {
        let list = if commander { &mut self.commanders } else { &mut self.attacks };
        if list.len() <= player as usize {
            list.resize(player as usize + 1, None);
        }
        news(&mut list[player as usize], at, now)
    }
}

impl Game {
    /// A beaten player watching their team fight on (KEEP WATCHING in a team game): their seat.
    /// None for any other spectator, once the team is out (`watching_team` goes then) or the
    /// battle is over, and while playing.
    pub fn team_bound(&self) -> Option<u8> {
        (self.spectator && self.watching_team && self.outcome.is_none() && self.playback.is_none()).then_some(self.local_player)
    }

    /// [`Game::team_bound`]'s seat and allies still in (a bit each), for [`eyes`].
    fn team(&self) -> Option<(u8, u64)> {
        let me = self.team_bound()?;
        let allies = self.sim.players.iter().filter(|p| p.index != me && p.index < 64 && !p.defeated && self.sim.allied(p.index, me)).fold(0u64, |m, p| m | 1 << p.index);
        Some((me, allies))
    }

    /// Whose eyes and figures the view has while watching ([`eyes`]).
    pub fn watcher(&self) -> Eyes {
        eyes(self.view_as, self.team())
    }

    /// Every player's name as watching gives them ([`numbered`]: told apart where alike).
    pub fn watched_names(&self) -> Vec<String> {
        numbered(&(0..self.sim.players.len() as u8).map(|p| self.player_label(p)).collect::<Vec<_>>())
    }

    /// One player's name as watching gives them ([`Game::watched_names`]).
    fn watched_name(&self, player: u8) -> String {
        self.watched_names().into_iter().nth(player as usize).unwrap_or_else(|| self.player_label(player))
    }

    /// Watching with nothing hidden: a spectator (a replay, spectating), but not a beaten player
    /// whose team still fights ([`Game::team_bound`]).
    pub fn sees_everything(&self) -> bool {
        self.spectator && self.team_bound().is_none()
    }

    /// Whether, watching, `player`'s eyes and figures may be chosen: anyone's, but a beaten
    /// player watching their team fight on chooses among the team.
    pub fn may_watch(&self, player: u8) -> bool {
        self.team_bound().is_none_or(|me| self.sim.allied(player, me))
    }

    /// Whether a unit may be picked out (selected) watching: any, but a beaten player watching
    /// their team fight on picks only what the team sees.
    pub(super) fn may_pick_watching(&self, u: &ta_sim::Unit) -> bool {
        self.sees_everything() || self.seen(u) == Seen::Visible
    }

    /// Whether the history tells someone watching of what befell `player`: everyone's, but a
    /// beaten player watching their team fight on hears only of the team.
    fn told_of(&self, player: u8) -> bool {
        self.team_bound().is_none_or(|me| self.sim.allied(player, me))
    }

    /// Watching: `player`'s units came under attack at `at` (`unit` the one hit), `now` seconds
    /// in. Told to the history, the player named (a long fight once, not every few seconds; their
    /// Commander's apart), and kept for the alert key and LOOK. Not put up under the battle's top
    /// bar: a spectator's battle window stays as it was, clear for a broadcast. (`quietly`: in a part
    /// of the battle run through fast, `Game::tell_event`.)
    pub(super) fn watched_attack(&mut self, player: u8, at: Vec3, unit: UnitId, now: f32, quietly: bool) {
        if !self.told_of(player) {
            return;
        }
        let commander = self.sim.unit(unit).is_some_and(|u| self.sim.unit_type(u).def.is_commander);
        if !self.told.attack_is_news(player, commander, at, now) {
            return;
        }
        let who = self.watched_name(player);
        let text = if commander { ta_ui::i18n::tf("{player}: Commander under attack", &[("player", &who)]) } else { ta_ui::i18n::tf("{player}: under attack", &[("player", &who)]) };
        let tone = if commander { Tone::Trouble } else { Tone::Note };
        self.tell_watching(text, tone, at, now, quietly);
    }

    /// Watching: a notable kill (`note`, the cast's: a Commander, a costly unit or building) at
    /// `pos`. Told to the history (whose it was and what), and kept for the companion's kill feed.
    pub(super) fn watched_kill(&mut self, note: KillNote, killer: Option<UnitId>, pos: ta_sim::FxVec3, now: f32, quietly: bool) {
        // (A beaten player watching their team: the team's losses, and the others' only where the
        // team saw them fall: a unit the team's guns destroyed out of its sight, a radar contact,
        // is no more told than the battle tells the team.)
        if !told_kill(self.told_of(note.victim_owner), self.team_bound().is_none_or(|me| self.sim.in_sight(me, pos))) {
            return;
        }
        // (And who made it only where the team sees them: an enemy's artillery out of the team's
        // sight that destroyed one of its units is not named.)
        let team_bound = self.team_bound().is_some();
        let killer_on_team = note.killer.is_some_and(|(_, owner)| self.told_of(owner));
        let killer_seen = killer.and_then(|k| self.sim.unit(k)).is_some_and(|k| self.seen(k) == Seen::Visible);
        let note = if names_killer(team_bound, killer_on_team, killer_seen) { note } else { KillNote { killer: None, ..note } };
        let at = Vec3::from_array(pos.to_f32());
        self.told.kills.push_back((note, at));
        if self.told.kills.len() > KILLS_KEPT {
            self.told.kills.pop_front();
        }
        let who = self.watched_name(note.victim_owner);
        let commander = self.sim.types.get(note.victim).def.is_commander;
        let text = if commander {
            ta_ui::i18n::tf("{player} lost their Commander", &[("player", &who)])
        } else {
            ta_ui::i18n::tf("{player}: {unit} destroyed", &[("player", &who), ("unit", &crate::chat::unit_label(&self.sim, note.victim))])
        };
        let tone = if commander { Tone::Trouble } else { Tone::Note };
        self.tell_watching(text, tone, at, now, quietly);
    }

    /// A line told to the battle's history for someone watching, about `at` (LOOK goes there, and
    /// the alert key): the fighting's, or in trouble's tone (a Commander's) an alarm, which the
    /// companion screen puts across its top.
    fn tell_watching(&mut self, text: String, tone: Tone, at: Vec3, now: f32, quietly: bool) {
        let topic = if tone == Tone::Trouble { Topic::Alarm } else { Topic::Combat };
        if quietly {
            self.event_history.record_past(self.sim.tick, &text, tone, Some(Link::Place(at)), topic);
        } else {
            self.event_history.record(self.sim.tick, &text, tone, Some(Link::Place(at)), topic);
        }
        self.push_alert(at, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Watching a replay or spectating: through whoever's eyes are chosen (none: everyone's), the
    /// figures theirs (the first player's with everyone's eyes).
    #[test]
    fn a_spectator_watches_whoever_they_choose() {
        assert_eq!(eyes(None, None), Eyes { vision: None, figures: 0 });
        assert_eq!(eyes(Some(2), None), Eyes { vision: Some(2), figures: 2 });
    }

    /// A beaten player watching their team fight on sees what the team sees, whoever they choose,
    /// and the figures of their team only: an ally's as they choose, the first ally still in as
    /// they choose none (their own are gone) or an enemy; their own as they choose them.
    #[test]
    fn a_beaten_player_sees_what_their_team_sees() {
        // Seat 0, allies 1 and 3 still in; 2 and 4 the enemy.
        let team = Some((0, 1 << 1 | 1 << 3));
        assert_eq!(eyes(None, team), Eyes { vision: Some(0), figures: 1 });
        assert_eq!(eyes(Some(3), team), Eyes { vision: Some(0), figures: 3 });
        assert_eq!(eyes(Some(2), team), Eyes { vision: Some(0), figures: 1 }, "never an enemy's eyes or figures");
        assert_eq!(eyes(Some(4), team), Eyes { vision: Some(0), figures: 1 });
        assert_eq!(eyes(Some(0), team), Eyes { vision: Some(0), figures: 0 }, "their own, chosen");
        // Seat 5 with the last ally in at 6.
        assert_eq!(eyes(None, Some((5, 1 << 6))), Eyes { vision: Some(5), figures: 6 });
        // The team out (no allies in) between ticks: their own seat, the team's eyes still.
        assert_eq!(eyes(Some(2), Some((0, 0))), Eyes { vision: Some(0), figures: 0 });
        // The team out or the battle over: everything, as any spectator.
        assert_eq!(eyes(Some(2), None), Eyes { vision: Some(2), figures: 2 });
        assert_eq!(eyes(None, None).vision, None);
    }

    /// A beaten player watching their team hears of the team's losses wherever they are, and of
    /// the enemy's only where the team saw them fall (not one its guns destroyed on radar).
    #[test]
    fn an_enemy_loss_is_told_only_where_the_team_saw_it() {
        assert!(told_kill(true, false), "the team's own loss, out of sight");
        assert!(told_kill(false, true), "an enemy's, in the team's sight");
        assert!(!told_kill(false, false), "an enemy's, out of the team's sight");
    }

    /// A spectator hears who made every kill; a beaten player watching their team, who made one
    /// only where it is the team's or the team sees them (not an enemy's artillery out of sight).
    #[test]
    fn an_unseen_enemy_killer_is_not_named_to_the_team() {
        assert!(names_killer(false, false, false), "a spectator sees everything");
        assert!(names_killer(true, true, false), "the team's own, out of sight");
        assert!(names_killer(true, false, true), "an enemy the team sees");
        assert!(!names_killer(true, false, false), "an enemy out of the team's sight");
    }

    /// Players whose names are alike are told apart by their numbers; the rest keep their names.
    #[test]
    fn players_named_alike_are_numbered() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(numbered(&names(&["Reborn AI (Hard)", "Reborn AI (Hard)", "Kim", "Reborn AI (Easy)"])), names(&["Reborn AI (Hard) 1", "Reborn AI (Hard) 2", "Kim", "Reborn AI (Easy)"]));
        assert_eq!(numbered(&names(&["Kim", "Lee"])), names(&["Kim", "Lee"]));
        assert_eq!(numbered(&names(&["Reborn AI (Hard)", "You", "Reborn AI (Hard)"])), names(&["Reborn AI (Hard) 1", "You", "Reborn AI (Hard) 3"]), "the player's own number");
        assert!(numbered(&[]).is_empty());
    }

    /// A fight is told once: not again within half a minute near it, but at once elsewhere or
    /// after; each player's fights, and their Commander's, apart.
    #[test]
    fn a_long_fight_is_told_once() {
        let mut told = Told::default();
        let here = Vec3::new(100.0, 0.0, 100.0);
        assert!(told.attack_is_news(1, false, here, 10.0));
        assert!(!told.attack_is_news(1, false, here + Vec3::X * 200.0, 25.0), "the same fight");
        assert!(told.attack_is_news(1, false, here + Vec3::X * 900.0, 26.0), "elsewhere");
        assert!(told.attack_is_news(1, false, here + Vec3::X * 900.0, 57.0), "half a minute on");
        assert!(told.attack_is_news(3, false, here, 26.0), "another player's");
        assert!(told.attack_is_news(1, true, here, 27.0), "their Commander's");
        assert!(!told.attack_is_news(1, true, here, 40.0));
    }
}
