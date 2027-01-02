//! What a battle's loading screen tells of it, worked out from its setup before anything of it is
//! loaded: what kind of battle it is and where, who fights it, and who starts where on its map.
//!
//! It tells nothing the battle would not: starts drawn at random are the map's, not anybody's (but
//! the player's own and their allies'), and a mission shows where its player begins and no more.

use egui::Color32;
use ta_data::MapInfo;
use ta_data::map::MapSchema;
use ta_ui::i18n::{n, t, td, tf, upper};
use ta_ui::loading::battle::{BattleCard, Side};

use crate::setup::{Assets, GameSetup, SlotSetup};

/// What the battle is loaded for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Showing {
    /// To be fought at this computer: begun, or gone on with from a saved game.
    Fought,
    /// Over the network.
    Network,
    /// The tutorial's lesson so-and-so.
    Lesson(usize),
    /// To be watched: a replay, or the battle's highlights.
    Replay,
    Highlights,
}

/// A battle, as its loading screen tells of it.
#[derive(Clone, Debug)]
pub struct Told {
    pub card: BattleCard,
    /// The side of the player whose interface the battle opens with (`Game::hud_player`): of the one at this computer, or,
    /// where they watch, of the first.
    pub side: Option<String>,
    starts: Starts,
}

/// A place on the map where somebody starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// World pixels.
    pub at: (f32, f32),
    /// Whose it is: their colour and their name; none where that is not told (the map's own start
    /// positions, one of which is somebody's).
    pub whose: Option<(Color32, String)>,
    /// The player's at this computer.
    pub own: bool,
}

/// Who starts where, as far as it is known before the map's size is.
#[derive(Clone, Debug)]
enum Starts {
    /// The player's own place alone (a mission's), where it has one.
    Own(Option<(f32, f32)>, Color32),
    Players { schema: MapSchema, scenario: Option<Box<crate::scenario::Scenario>>, seats: Vec<Seat> },
}

/// A player's seat: which of the start positions is theirs, and what is told of it.
#[derive(Clone, Debug)]
struct Seat {
    start: usize,
    colour: Color32,
    name: String,
    own: bool,
    /// Where they start is told (else only that somebody starts at one of the map's).
    told: bool,
}

impl Told {
    pub fn of(assets: &Assets, setup: &GameSetup, showing: Showing) -> Told {
        let entry = assets.maps.iter().find(|m| m.name.eq_ignore_ascii_case(&setup.map));
        // (A campaign's map is not among the skirmish's: what its own file says of it.)
        let info = entry.map(|m| m.info.clone()).or_else(|| {
            let ota = assets.vfs.read_opt(&format!("maps/{}.ota", setup.map))?;
            Some(MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&ota)))
        });
        let mission = setup.mission.as_ref().and_then(|m| Some((m, ta_data::mission::Mission::load(&assets.vfs, &m.file)?)));
        let scenario = setup.scenario.as_ref().and_then(|s| {
            let side = setup.players.first().map_or("", |p| &p.side);
            Some(crate::scenario::Scenario::parse(&s.source).ok()?.known_as(&s.id).played_as(side, &assets.data))
        });
        let map = entry.map_or(setup.map.as_str(), |m| m.title.as_str());
        let watched = matches!(showing, Showing::Replay | Showing::Highlights) || setup.local_player.is_none();

        let land = |info: Option<&MapInfo>, planet: &str| {
            let whole = |v: f64| format!("{v:.0}");
            let mut facts = vec![upper(td(planet))];
            if let Some(i) = info {
                facts.push(upper(&i.size));
                facts.push(tf("WIND {low}–{high}", &[("low", &whole(i.min_wind / 100.0)), ("high", &whole(i.max_wind / 100.0))]));
                if i.tidal_strength > 0.0 {
                    facts.push(tf("TIDAL {n}", &[("n", &whole(i.tidal_strength))]));
                }
            }
            facts.retain(|f| !f.trim().is_empty());
            facts.join(" · ")
        };
        let planet = info.as_ref().map_or("", |i| i.planet.as_str());
        let mut card = BattleCard { kind: t(n("SKIRMISH")).to_string(), name: map.to_string(), about: land(info.as_ref(), planet), teams: Vec::new() };
        // (Where the battle has a name of its own the map's goes with what is told of the land.)
        let on_the_map = |name: String, card: &mut BattleCard| {
            card.about = [upper(map), std::mem::take(&mut card.about)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
            card.name = name;
        };
        if let Some((start, mission)) = &mission {
            let campaign = assets.campaigns.iter().find(|c| c.id == start.campaign);
            card.kind = campaign.map_or_else(|| t(n("CAMPAIGN")).to_string(), |c| crate::campaign::campaign_title(&c.title));
            let listed = campaign.and_then(|c| c.missions.get(start.index)).map(|e| e.name.as_str()).filter(|n| !n.is_empty());
            card.name = crate::campaign::mission_title(listed.unwrap_or(&mission.name));
            // (Its number among the campaign's, where a skirmish has the map's size and its weather.)
            let place = campaign.map(|c| tf("MISSION {n} OF {total}", &[("n", &(start.index + 1)), ("total", &c.missions.len())]));
            card.about = place.into_iter().chain((!mission.planet.is_empty()).then(|| upper(td(&mission.planet)))).collect::<Vec<_>>().join(" · ");
        } else if let Some(s) = &scenario {
            card.kind = upper(t("Scenario"));
            on_the_map(crate::scenario::words(&s.id, &s.title).to_string(), &mut card);
        } else if setup.conquest.is_some() {
            card.kind = t(n("CONQUEST")).to_string();
        }
        match showing {
            Showing::Fought => {}
            Showing::Network => card.kind = t(n("MULTIPLAYER")).to_string(),
            Showing::Lesson(lesson) => {
                card.kind = upper(&tf("Tutorial · lesson {n}", &[("n", &(lesson + 1))]));
                on_the_map(t(crate::tutorial::heading(lesson).0).to_string(), &mut card);
            }
            Showing::Replay => card.kind = t(n("REPLAY")).to_string(),
            Showing::Highlights => card.kind = upper(t("Highlights")),
        }

        // (A lesson's enemy is a dummy, and a mission's are its story's: neither is a list of players.)
        let alone = mission.is_some() || matches!(showing, Showing::Lesson(_));
        let me = setup.local_player.map(usize::from);
        if !alone {
            card.teams = teams(assets, setup, me);
        }
        let starts = if let Some((start, mission)) = &mission {
            let schema = mission.schemas.iter().find(|s| s.kind.eq_ignore_ascii_case(&start.difficulty)).or(mission.schemas.first());
            let own = me.and_then(|i| setup.players.get(i));
            Starts::Own(schema.and_then(|s| s.start), own.map_or(crate::theme::LIVE, |p| crate::palette::team_color(p.color)))
        } else {
            let own_team = me.and_then(|i| setup.players.get(i)).map(|p| p.team);
            let seats = setup.players.iter().enumerate().filter(|&(i, _)| !matches!(showing, Showing::Lesson(_)) || me == Some(i));
            Starts::Players {
                schema: info.as_ref().and_then(|i| i.schemas.first()).cloned().unwrap_or_default(),
                scenario: scenario.map(Box::new),
                seats: seats
                    .map(|(i, p)| Seat {
                        start: p.start,
                        colour: crate::palette::team_color(p.color),
                        name: setup.player_name(i, me),
                        own: me == Some(i),
                        told: watched || !setup.rules.random_starts || own_team == Some(p.team),
                    })
                    .collect(),
            }
        };
        let shown = me.filter(|_| !watched).unwrap_or(0);
        let side = setup.players.get(shown).map(|p| crate::setup::resolve_side(&assets.data, &p.side).0.to_string());
        Told { card, side, starts }
    }

    /// Who starts where on the map, `size` pixels large: the player's own place first, those told,
    /// and the map's start positions that may be anybody's. (Worked out as the battle does:
    /// `Game::new`.)
    pub fn places(&self, size: (i64, i64)) -> Vec<Place> {
        let (schema, scenario, seats) = match &self.starts {
            Starts::Own(at, colour) => {
                return at.iter().map(|&at| Place { at, whose: Some((*colour, t("You").to_string())), own: true }).collect();
            }
            Starts::Players { schema, scenario, seats } => (schema, scenario, seats),
        };
        let flat = |p: &ta_sim::FxVec3| (p.x.to_f32(), p.z.to_f32());
        let players = seats.iter().map(|s| s.start + 1).max().unwrap_or(0).max(seats.len());
        let mut starts: Vec<(f32, f32)> = crate::setup::start_places(schema, players, size).iter().map(flat).collect();
        if let Some(s) = scenario {
            let ground = crate::scenario::Ground { size: (size.0 as f32, size.1 as f32), starts: starts.clone() };
            match s.starts(&ground) {
                Ok(own) => starts = own,
                Err(_) => return Vec::new(),
            }
        }
        if starts.is_empty() {
            return Vec::new();
        }
        let start = |s: &Seat| s.start % starts.len();
        let mut places: Vec<Place> =
            seats.iter().filter(|s| s.told).map(|s| Place { at: starts[start(s)], whose: Some((s.colour, s.name.clone())), own: s.own }).collect();
        places.sort_by_key(|p| !p.own);
        if seats.iter().any(|s| !s.told) {
            let taken: Vec<usize> = seats.iter().filter(|s| s.told).map(start).collect();
            // (All the map's, so that how many are left tells nothing.)
            let free = (0..starts.len()).filter(|i| !taken.contains(i));
            places.extend(free.map(|i| Place { at: starts[i], whose: None, own: false }));
        }
        places
    }
}

/// Who fights, team by team, the player's own first and the player first in it.
fn teams(assets: &Assets, setup: &GameSetup, me: Option<usize>) -> Vec<Vec<Side>> {
    let side = |i: usize, p: &SlotSetup| {
        let (name, _) = crate::setup::resolve_side(&assets.data, &p.side);
        Side { colour: crate::palette::team_color(p.color), name: setup.player_name(i, me), about: td(name).to_string(), you: me == Some(i) }
    };
    let own = me.and_then(|i| setup.players.get(i)).map(|p| p.team);
    let mut order: Vec<u8> = own.into_iter().collect();
    for p in &setup.players {
        if !order.contains(&p.team) {
            order.push(p.team);
        }
    }
    order
        .into_iter()
        .map(|team| {
            let mut sides: Vec<Side> = setup.players.iter().enumerate().filter(|(_, p)| p.team == team).map(|(i, p)| side(i, p)).collect();
            sides.sort_by_key(|s| !s.you);
            sides
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::Controller;

    fn seat(start: usize, name: &str, own: bool, told: bool) -> Seat {
        Seat { start, colour: Color32::from_rgb(10, 20, 30), name: name.into(), own, told }
    }

    fn told(seats: Vec<Seat>, starts: &[(f32, f32)]) -> Told {
        let schema = MapSchema { start_positions: starts.iter().enumerate().map(|(i, &(x, z))| (i as u32 + 1, x, z)).collect(), ..Default::default() };
        Told { card: BattleCard::default(), side: None, starts: Starts::Players { schema, scenario: None, seats } }
    }

    const FOUR: [(f32, f32); 4] = [(100.0, 100.0), (900.0, 100.0), (100.0, 900.0), (900.0, 900.0)];

    #[test]
    fn everyone_told_of_stands_where_they_start_the_player_first() {
        let places = told(vec![seat(3, "Reborn AI", false, true), seat(1, "You", true, true)], &FOUR).places((1000, 1000));
        let names: Vec<_> = places.iter().map(|p| (p.at, p.whose.as_ref().map(|w| w.1.as_str()), p.own)).collect();
        assert_eq!(names, [(FOUR[1], Some("You"), true), (FOUR[3], Some("Reborn AI"), false)]);
    }

    /// Starts drawn at random are not given away: neither whose the others are, nor by how many
    /// places there are that somebody starts at one and not at another.
    #[test]
    fn starts_drawn_at_random_are_not_given_away() {
        for enemy in [0, 2, 3] {
            let places = told(vec![seat(1, "You", true, true), seat(enemy, "Reborn AI (Hard)", false, false)], &FOUR).places((1000, 1000));
            assert_eq!(places.len(), 4, "every start position of the map's is marked");
            assert!(places[0].own && places[0].at == FOUR[1]);
            assert!(places[1..].iter().all(|p| p.whose.is_none() && !p.own), "nobody named but the player: {places:?}");
            assert_eq!(places[1..].iter().map(|p| p.at).collect::<Vec<_>>(), [FOUR[0], FOUR[2], FOUR[3]], "the same wherever the enemy starts ({enemy})");
        }
    }

    /// A map with fewer start positions than players: a place for each, none shared.
    #[test]
    fn a_map_of_too_few_starts_has_a_place_for_everyone() {
        let seats = (0..4).map(|i| seat(i, "Player", i == 0, true)).collect();
        let places = told(seats, &FOUR[..1]).places((1000, 1000));
        assert_eq!(places.len(), 4);
        for (i, a) in places.iter().enumerate() {
            assert!(places[..i].iter().all(|b| b.at != a.at), "{places:?}");
        }
    }

    #[test]
    fn a_mission_shows_where_its_player_begins_and_no_more() {
        let own = Told { card: BattleCard::default(), side: None, starts: Starts::Own(Some((40.0, 60.0)), Color32::WHITE) };
        let places = own.places((1000, 1000));
        assert_eq!(places.len(), 1);
        assert!(places[0].own && places[0].at == (40.0, 60.0));
        let none = Told { starts: Starts::Own(None, Color32::WHITE), ..own };
        assert!(none.places((1000, 1000)).is_empty());
    }

    /// The installed game's maps, campaigns and sides.
    fn assets() -> Option<Assets> {
        use std::sync::Arc;
        let install = ta_vfs::install::discover(None).ok()?;
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&install.root, "base").ok()?;
        vfs.mount_builtin();
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
        let maps = crate::setup::MapEntry::catalogue(&vfs);
        let campaigns = ta_data::mission::campaigns(&vfs);
        Some(Assets { vfs: Arc::new(vfs), data, types, selectable_maps: maps.clone(), maps, campaigns, data_hash: 0, compatibility: Default::default(), mods: Default::default() })
    }

    /// With the game installed: what is told of each kind of battle, and its places where the battle
    /// itself puts its players.
    #[test]
    fn battles_of_every_kind_are_told_of() {
        let Some(assets) = assets() else { return };
        let mut setup = GameSetup::duel("Coast To Coast");
        setup.rules.random_starts = false;
        let told = Told::of(&assets, &setup, Showing::Fought);
        // (As the map itself has its name.)
        assert_eq!((told.card.kind.as_str(), told.card.name.as_str()), ("SKIRMISH", "Coast to Coast"));
        assert!(told.card.about.contains("WIND"), "{}", told.card.about);
        assert_eq!(told.card.teams.len(), 2);
        assert!(told.card.teams[0][0].you && !told.card.teams[1][0].you);
        // (Whose side the screen may be dressed in, by its name in the game's files: the player's; the first's where they
        // watch, as the battle opens with theirs.)
        assert_eq!(told.side.as_deref(), Some("ARM"));
        setup.players[1].side = format!("CORE#{}", assets.data.sides.iter().position(|side| side.name == "CORE").unwrap());
        for (me, showing, side) in [(Some(1), Showing::Fought, "CORE"), (Some(1), Showing::Replay, "ARM"), (None, Showing::Network, "ARM")] {
            setup.local_player = me;
            assert_eq!(Told::of(&assets, &setup, showing).side.as_deref(), Some(side), "{me:?}, {showing:?}");
        }
        (setup.local_player, setup.players[1].side) = (Some(0), "CORE".into());
        let map = ta_formats::tnt::TntMap::parse(&assets.vfs.read_opt("maps/Coast To Coast.tnt").unwrap()).unwrap();
        let size = (map.width_px() as i64, map.height_px() as i64);
        let places = told.places(size);
        assert_eq!(places.len(), 2);
        assert!(places.iter().all(|p| (0.0..=size.0 as f32).contains(&p.at.0) && (0.0..=size.1 as f32).contains(&p.at.1)), "{places:?}");
        // The same battle with its starts drawn, the computer's place kept back.
        setup.rules.random_starts = true;
        let drawn = Told::of(&assets, &setup, Showing::Fought).places(size);
        assert_eq!(drawn.iter().filter(|p| p.whose.is_some()).count(), 1, "{drawn:?}");
        // (Watched, everybody's is known.)
        let watched = Told::of(&assets, &setup, Showing::Replay);
        assert_eq!(watched.places(size).iter().filter(|p| p.whose.is_some()).count(), 2);
        assert_eq!(watched.card.kind, "REPLAY");
        // A battle over the network, by its people's names.
        setup.players[1].controller = Controller::Human;
        setup.players[1].name = "Ana".into();
        let network = Told::of(&assets, &setup, Showing::Network);
        assert_eq!((network.card.kind.as_str(), network.card.teams[1][0].name.as_str()), ("MULTIPLAYER", "Ana"));
        // A mission: its campaign's and its own name, its start, no list of players.
        let campaign = assets.campaigns.first().expect("a campaign");
        let mission = GameSetup::mission(&assets, campaign, 0, "Medium").expect("its first mission");
        let told = Told::of(&assets, &mission, Showing::Fought);
        assert!(!told.card.name.is_empty() && told.card.name != mission.map, "{:?}", told.card);
        assert!(told.card.teams.is_empty() && told.card.about.starts_with("MISSION 1 OF"), "{:?}", told.card);
        assert!(told.places((8192, 8192)).len() <= 1);
        // A lesson: its title, the player's place and nobody else's.
        let lesson = Told::of(&assets, &crate::tutorial::setup(0), Showing::Lesson(0));
        assert_eq!(lesson.card.name, "THE BASICS");
        assert!(lesson.card.about.contains("PAINTED DESERT") && lesson.card.teams.is_empty(), "{:?}", lesson.card);
        let places = lesson.places((4096, 4096));
        assert_eq!(places.iter().filter(|p| p.whose.is_some()).count(), 1);
    }
}
