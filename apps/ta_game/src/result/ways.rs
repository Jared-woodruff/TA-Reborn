//! What next, once a battle is decided: the ways on from its result, the main one first and the way home last.

use ta_ui::i18n::n;

use super::Choice;
use crate::game::{Game, Outcome};

/// What the battle allows (worked out before the page is drawn: it has the game to itself only so).
pub(super) struct Ways {
    /// The battle's highlights, and whether they may be watched.
    pub highlights: Option<bool>,
    /// A skirmish of the player's own (a rematch).
    pub skirmish: bool,
    pub scenario: bool,
    /// A conquest's battle: what its way on says.
    pub conquest: Option<&'static str>,
    pub mission: Option<(String, usize)>,
    /// Others fight on after a defeat.
    pub watch: bool,
    pub from_editor: bool,
    /// Multiplayer: back to the lobby now (true), or once the host has gone back (false).
    pub lobby: Option<bool>,
}

/// A way on: its button's words, what it chooses, and why it is closed where it is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Way {
    pub label: &'static str,
    pub choice: Choice,
    pub closed: Option<&'static str>,
}

impl Way {
    fn to(label: &'static str, choice: Choice) -> Way {
        Way { label, choice, closed: None }
    }
}

impl Ways {
    pub fn of(game: &Game) -> Ways {
        let endless = game.scenario.as_ref().is_some_and(|s| s.kind == crate::scenario::Kind::Endless);
        let mission = game.setup.mission.as_ref().map(|m| (m.campaign.clone(), m.index));
        Ways {
            // (Not in multiplayer: watching them leaves the battle, the host's for everyone.)
            highlights: (game.tally.has_moments() && game.net.is_none()).then(|| game.highlights_available()),
            skirmish: mission.is_none() && game.scenario.is_none() && game.setup.conquest.is_none() && game.net.is_none() && !game.from_editor && game.playback.is_none(),
            scenario: game.scenario.is_some(),
            // (With its conquest over there is none to continue: the page offers a new one.)
            conquest: game.setup.conquest.as_ref().map(|_| if game.conquest_standing == crate::conquest::Standing::Gone { n("CONQUEST") } else { n("CONTINUE CONQUEST") }),
            mission,
            // (In multiplayer, while the battle goes on for others. Sides, not players: two computer players of one team
            // are no battle left to watch.)
            watch: !crate::lobby::battle_over(game) && !endless,
            from_editor: game.from_editor,
            lobby: game.net.as_ref().filter(|n| !n.host_lost).and_then(|n| match n.is_host() {
                // (The host, once the battle is over for everyone: others may still be fighting.)
                true => crate::lobby::battle_over(game).then_some(true),
                false => Some(n.rematch),
            }),
        }
    }

    /// The ways on after `outcome`, the main one first, the way home last (alone in it where there is no other).
    /// `back`: the battle menu's way out, named after the page the battle came from.
    pub fn list(&self, outcome: Outcome, back: &'static str) -> Vec<Way> {
        let beaten = outcome == Outcome::Defeat;
        let mut ways = Vec::new();
        if self.from_editor {
            ways.push(Way::to(n("BACK TO THE EDITOR"), Choice::Menu));
        }
        match (&self.mission, outcome) {
            _ if let Some(open) = self.lobby => {
                // Multiplayer: the same people again (a player waits for the host to go back), or, defeated with the
                // battle going on, watching it.
                ways.push(Way { label: n("BACK TO THE LOBBY"), choice: Choice::Lobby, closed: (!open).then_some(n("Once the host goes back to the lobby, you can follow")) });
                if beaten && self.watch {
                    ways.push(Way::to(n("KEEP WATCHING"), Choice::KeepWatching));
                }
            }
            _ if self.scenario => ways.extend([Way::to(n("PLAY AGAIN"), Choice::Again), Way::to(n("SCENARIOS"), Choice::Scenarios)]),
            _ if let Some(label) = self.conquest => ways.push(Way::to(label, Choice::Conquest)),
            (Some((campaign, _)), Outcome::Victory) => ways.push(Way::to(n("CONTINUE CAMPAIGN"), Choice::Campaign { campaign: campaign.clone(), mission: None })),
            (Some((campaign, index)), Outcome::Defeat) => {
                ways.extend([Way::to(n("RETRY MISSION"), Choice::Again), Way::to(n("BACK TO BRIEFING"), Choice::Campaign { campaign: campaign.clone(), mission: Some(*index) })]);
            }
            (None, _) => {
                // (The battle goes on without us: watched through everyone's eyes.)
                if beaten && self.watch {
                    ways.push(Way::to(n("KEEP WATCHING"), Choice::KeepWatching));
                }
                if self.skirmish {
                    ways.push(Way::to(n("REMATCH"), Choice::Again));
                }
            }
        }
        // The battle's decisive moments, replayed.
        if let Some(open) = self.highlights {
            ways.push(Way { label: n("WATCH HIGHLIGHTS"), choice: Choice::Highlights, closed: (!open).then_some(crate::replay::RECORDING_STOPPED) });
        }
        if !self.from_editor {
            match ways.iter().any(|way| way.choice != Choice::Highlights) {
                // (Alone on its row where the others before it make pairs: see the plan.)
                true => ways.push(Way::to(way_home(self.skirmish, back, ways.len() % 2 == 1), Choice::Menu)),
                false => ways.insert(0, Way::to(n("RETURN TO MAIN MENU"), Choice::Menu)),
            }
        }
        ways
    }
}

/// The name of a result's way home, `back` the battle menu's way out (named after the page the battle came from, where
/// leaving goes: the skirmish setup, the saved games, the title menu). A skirmish's result goes back there too, and says
/// so as the battle menu does (it said MAIN MENU and went back to the skirmish setup); where it shares its row with
/// another way on (`roomy` false) there is no room for the page's name, and it says BACK, as the pages' own way out does.
/// The other battles' say MAIN MENU beside their own ways on (the campaign's, the scenarios', Conquest's).
fn way_home(skirmish: bool, back: &'static str, roomy: bool) -> &'static str {
    match (skirmish, roomy) {
        (false, _) => n("MAIN MENU"),
        (true, false) if back != n("MAIN MENU") => n("BACK"),
        (true, _) => back,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETUP: &str = "BACK TO THE SKIRMISH SETUP";

    /// A battle with nothing particular to it; `with` changes that.
    fn ways(with: impl FnOnce(&mut Ways)) -> Ways {
        let mut ways = Ways { highlights: None, skirmish: false, scenario: false, conquest: None, mission: None, watch: false, from_editor: false, lobby: None };
        with(&mut ways);
        ways
    }

    fn labels(ways: &Ways, outcome: Outcome) -> Vec<&'static str> {
        ways.list(outcome, SETUP).into_iter().map(|way| way.label).collect()
    }

    /// A skirmish's result offered MAIN MENU and went back to the page the battle came from (the skirmish setup, the
    /// saved games), as the battle menu's way out says: it says so now.
    #[test]
    fn a_skirmish_result_names_the_page_it_goes_back_to() {
        assert_eq!(way_home(true, SETUP, true), SETUP);
        assert_eq!(way_home(true, "BACK TO SAVED GAMES", true), "BACK TO SAVED GAMES", "a skirmish loaded from the saved games");
        assert_eq!(way_home(true, "MAIN MENU", true), "MAIN MENU", "begun from the title menu (Continue, --map)");
        // (Beside another way on there is no room for the page's name.)
        assert_eq!(way_home(true, SETUP, false), "BACK");
        assert_eq!(way_home(true, "MAIN MENU", false), "MAIN MENU");
        assert_eq!(way_home(false, "BACK TO THE CAMPAIGN", true), "MAIN MENU", "other battles keep theirs beside their own ways on");
    }

    /// The way that goes on with what the player was doing is the main one, in every kind of battle, won or lost; the way
    /// home is there in each, and last.
    #[test]
    fn the_way_on_comes_first_and_the_way_home_last() {
        use Outcome::{Defeat, Victory};
        let skirmish = ways(|w| (w.skirmish, w.highlights) = (true, Some(true)));
        assert_eq!(labels(&skirmish, Victory), ["REMATCH", "WATCH HIGHLIGHTS", "BACK"]);
        assert_eq!(labels(&ways(|w| w.skirmish = true), Defeat), ["REMATCH", SETUP]);
        assert_eq!(labels(&ways(|w| (w.skirmish, w.watch, w.highlights) = (true, true, Some(true))), Defeat), ["KEEP WATCHING", "REMATCH", "WATCH HIGHLIGHTS", SETUP]);
        assert_eq!(labels(&ways(|w| (w.skirmish, w.watch) = (true, true)), Victory), ["REMATCH", SETUP], "won, there is nothing to watch");
        let mission = ways(|w| (w.mission, w.highlights) = (Some(("arm".into(), 3)), Some(true)));
        assert_eq!(labels(&mission, Victory), ["CONTINUE CAMPAIGN", "WATCH HIGHLIGHTS", "MAIN MENU"]);
        assert_eq!(mission.list(Victory, SETUP)[0].choice, Choice::Campaign { campaign: "arm".into(), mission: None }, "where it goes on");
        assert_eq!(labels(&mission, Defeat), ["RETRY MISSION", "BACK TO BRIEFING", "WATCH HIGHLIGHTS", "MAIN MENU"]);
        assert_eq!(mission.list(Defeat, SETUP)[1].choice, Choice::Campaign { campaign: "arm".into(), mission: Some(3) }, "this one's briefing");
        assert_eq!(labels(&ways(|w| w.scenario = true), Defeat), ["PLAY AGAIN", "SCENARIOS", "MAIN MENU"]);
        assert_eq!(labels(&ways(|w| w.conquest = Some("CONTINUE CONQUEST")), Victory), ["CONTINUE CONQUEST", "MAIN MENU"]);
        assert_eq!(labels(&ways(|_| ()), Victory), ["RETURN TO MAIN MENU"], "a replay's");
        assert_eq!(labels(&ways(|w| w.highlights = Some(true)), Victory), ["RETURN TO MAIN MENU", "WATCH HIGHLIGHTS"]);
        assert_eq!(labels(&ways(|w| (w.from_editor, w.highlights) = (true, Some(true))), Victory), ["BACK TO THE EDITOR", "WATCH HIGHLIGHTS"]);
    }

    /// In multiplayer a guest waits for the host to go back to the lobby, and is told so; the host goes when the battle is
    /// over for everyone. Beaten with the battle going on, either may watch it.
    #[test]
    fn a_guest_follows_the_host_to_the_lobby() {
        let waiting = ways(|w| (w.lobby, w.watch) = (Some(false), true));
        let list = waiting.list(Outcome::Defeat, SETUP);
        assert_eq!(list.iter().map(|way| way.label).collect::<Vec<_>>(), ["BACK TO THE LOBBY", "KEEP WATCHING", "MAIN MENU"]);
        assert!(list[0].closed.is_some() && list[1..].iter().all(|way| way.closed.is_none()));
        assert!(ways(|w| w.lobby = Some(true)).list(Outcome::Victory, SETUP).iter().all(|way| way.closed.is_none()));
        // (The host while others fight on: beaten, there is the battle to watch.)
        assert_eq!(labels(&ways(|w| w.watch = true), Outcome::Defeat), ["KEEP WATCHING", "MAIN MENU"]);
    }

    /// Never more than four ways besides the main one: what the page is laid out for.
    #[test]
    fn there_are_no_more_ways_than_the_page_has_room_for() {
        for outcome in [Outcome::Victory, Outcome::Defeat] {
            for bits in 0..64u32 {
                let on = |bit: u32| bits >> bit & 1 == 1;
                let list = ways(|w| {
                    w.highlights = on(0).then_some(on(1));
                    (w.watch, w.skirmish) = (on(2), on(3));
                    w.mission = on(4).then(|| ("core".into(), 1));
                    w.scenario = on(5);
                })
                .list(outcome, SETUP);
                assert!((1..=5).contains(&list.len()), "{list:?}");
                assert_eq!(list.iter().filter(|way| way.choice == Choice::Menu).count(), 1, "one way home in {list:?}");
            }
        }
    }
}
