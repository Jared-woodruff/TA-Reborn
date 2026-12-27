//! The host's choice of battlefield ([`crate::map_dialog`]), with who in the lobby is without each map. The others are
//! told of a map once it is chosen, not of every one looked at on the way.

use ta_net::MapStatus;

use super::page::{View, guests, map_tip};
use super::{NetLobby, Role};
use crate::map_dialog::{Asking, Outcome};
use crate::setup::{Assets, MapEntry};

impl NetLobby {
    /// The dialog of the maps, while it is open (not past the countdown's start, which leaves the
    /// map be): the one chosen in it is the battle's.
    pub(super) fn maps_shown(&mut self, ctx: &egui::Context, v: &mut View) {
        let Some(mut choosing) = self.choosing.take().filter(|_| v.host && !v.counting) else { return };
        let players = self.state.slots.iter().filter(|s| s.kind.plays()).count();
        let people = guests(&self.state);
        let (mut choice, mut seed) = (std::mem::take(&mut self.map_choice), self.seed);
        let outcome = choosing.show(ctx, v.assets, &mut choice, &mut seed, &Asking { id: "lobby_maps", players, lacking: &|m| self.without(&people, m) });
        (self.map_choice, self.seed) = (choice, seed);
        match outcome {
            Outcome::Open => self.choosing = Some(choosing),
            Outcome::Chosen(map) if map != self.state.map => {
                self.state.map = map;
                v.changed = true;
            }
            Outcome::Closed | Outcome::Chosen(_) => {}
        }
    }

    /// Those of `people` (the lobby's `guests`) without map `m`, or with another version of it: each
    /// told in full.
    fn without(&self, people: &[(u8, String)], m: &MapEntry) -> Vec<String> {
        let Some(Role::Host(host)) = self.role.as_ref().filter(|_| !people.is_empty()) else { return Vec::new() };
        let ours = self.own_maps.get(&m.name.to_ascii_lowercase()).copied();
        let told = |(peer, name): &(u8, String)| {
            let status = MapStatus::of(ours, host.peer_map(*peer, &m.name));
            matches!(status, MapStatus::Missing | MapStatus::Other).then(|| map_tip(name, status))
        };
        people.iter().filter_map(told).collect()
    }

    /// A map at random but `now`: of those the list shows with room for everyone who plays, else of
    /// all those with room.
    pub(super) fn random_map(&mut self, assets: &Assets, now: &str) -> Option<String> {
        let players = self.state.slots.iter().filter(|s| s.kind.plays()).count().max(2);
        let maps = &assets.selectable_maps;
        crate::map_dialog::at_random(maps, &mut self.map_choice, &mut self.seed, players, now).map(|at| maps[at].name.clone())
    }
}
