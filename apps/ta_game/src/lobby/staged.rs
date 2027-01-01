//! A lobby with people in it, for captures and tests, nobody else about (`--host PORT`):
//! `TA_LOBBY_PEOPLE=<n>` people join it, real clients on this computer with pictures of their own,
//! who say a word and get ready, the last of them not yet (`"<n> ready"`: all of them; `"<n>
//! nomap"`: the last has none of our maps); `TA_LOBBY_COMPUTERS=<n>` computer players are seated
//! with them; `TA_LOBBY_TEAMS=2` seats them all in two teams; `TA_LOBBY_SEAT=guest` shows the lobby
//! as one of its guests sees it, its host on a thread, where `TA_LOBBY_MAP=?<name>` is a map of the
//! host's we have no copy of.

use std::time::Duration;

use ta_net::{Client, LobbySlot, Msg, SlotKind};

use super::{NetLobby, data, max_slots, seat_side};
use crate::setup::Assets;

/// Who joins: a name, the unit whose picture (TA's own, the player's copy's) is theirs, and what
/// they say.
const PEOPLE: [(&str, &str, &str); 8] = [
    ("Ironside", "corgol", "Evening, commanders."),
    ("Valkyrie", "armbrawl", "I'll take the high ground."),
    ("Hex", "armspid", "gl hf"),
    ("Nova", "armanni", ""),
    ("Kestrel", "armhawk", "Air to the north is mine"),
    ("Marauder", "corraid", ""),
    ("Bulldog", "armbull", ""),
    ("Tinker", "corack", "one minute, making tea"),
];
/// Who hosts the lobby we are a guest of.
const HOST: (&str, &str) = ("Overlord", "corkrog");

fn asked(name: &str) -> String {
    std::env::var(name).unwrap_or_default().trim().to_string()
}

/// How many people join.
fn people() -> usize {
    asked("TA_LOBBY_PEOPLE").split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0).min(PEOPLE.len())
}

/// Whether a lobby is staged at all: then the local network hears nothing of it.
pub(super) fn is_on() -> bool {
    people() > 0 || as_a_guest() || !asked("TA_LOBBY_COMPUTERS").is_empty()
}

/// Whether the lobby is shown from a guest's seat.
pub(super) fn as_a_guest() -> bool {
    asked("TA_LOBBY_SEAT") == "guest"
}

/// The name of the host's map, where it is one we have no copy of.
pub(super) fn wanted_map() -> Option<String> {
    Some(asked("TA_LOBBY_MAP").trim_start_matches('?').trim().to_string()).filter(|name| !name.is_empty())
}

/// The host's seats, for the people on their way and the computer players.
pub(super) fn set_up(lobby: &mut NetLobby, assets: &Assets) {
    let people = people() + usize::from(as_a_guest());
    let computers: usize = asked("TA_LOBBY_COMPUTERS").parse().unwrap_or(0);
    if people + computers == 0 {
        return;
    }
    let max = max_slots(&lobby.state, assets);
    lobby.state.slots.truncate(1);
    for kind in (0..people).map(|_| SlotKind::Open).chain((0..computers).map(|k| computer(k, assets))).take(max - 1) {
        let seat = lobby.state.slots.len();
        lobby.state.slots.push(LobbySlot { ready: kind.computer(), kind, side: seat_side(&lobby.sides, seat), color: seat as u8, team: seat as u8, start: None });
    }
    if asked("TA_LOBBY_TEAMS") == "2" {
        let half = lobby.state.slots.len().div_ceil(2);
        lobby.state.slots.iter_mut().enumerate().for_each(|(i, s)| s.team = u8::from(i >= half));
    }
    lobby.seen = lobby.state.clone();
}

/// The `k`th computer player, no two alike (every third one a mod's, where one is on offer).
fn computer(k: usize, assets: &Assets) -> SlotKind {
    let bonus = ta_sim::AiBonus::ALL[(k * 3) % ta_sim::AiBonus::ALL.len()];
    match crate::mod_ai::on_offer(assets).first().filter(|_| k % 3 == 1) {
        Some(offered) => super::page::mod_seat(offered, bonus),
        None => SlotKind::Ai { difficulty: 2 - (k % 3) as u8, persona: (k % ta_net::PERSONAS as usize) as u8, bonus },
    }
}

/// A guest's lobby: another's, hosted on a thread of its own on this computer, with everyone else on
/// their way there.
pub(super) fn joined_as_a_guest(port: u16, name: &str, assets: &Assets) -> std::io::Result<NetLobby> {
    let mut theirs = assets.clone();
    if asked("TA_LOBBY_MAP").starts_with('?')
        && let (Some(title), Some(like)) = (wanted_map(), theirs.selectable_maps.first().cloned())
    {
        let map = crate::setup::MapEntry { name: title.to_lowercase(), title, ..like };
        theirs.maps.push(map.clone());
        theirs.selectable_maps.push(map);
    }
    let mut host = NetLobby::hosted_now(port, HOST.0, &theirs, &Default::default())?;
    host.portrait_sent = true;
    if let Some(png) = picture(assets, HOST.1) {
        host.portraits.insert(0, png);
    }
    std::thread::Builder::new().name("staged host".into()).spawn(move || {
        while host.pump(&theirs).is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
    })?;
    let ours = NetLobby::join_now(&format!("127.0.0.1:{port}"), name, assets)?;
    people_join(port, assets);
    Ok(ours)
}

/// The people join the lobby on `port`, one after another, and stay, a thread looking after them.
pub(super) fn people_join(port: u16, assets: &Assets) {
    let n = people();
    if n == 0 {
        return;
    }
    let how = asked("TA_LOBBY_PEOPLE");
    let (hash, maps, password) = (assets.network_hash(), data::our_maps(assets), asked("TA_LOBBY_PASSWORD"));
    let mods: Vec<(String, [u8; 16])> = data::our_computer_mods(assets).into_iter().map(|(id, _, digest)| (id, digest)).collect();
    let mut people: Vec<Person> = PEOPLE
        .iter()
        .take(n)
        .enumerate()
        .map(|(k, &(name, unit, words))| Person {
            name,
            picture: picture(assets, unit),
            words,
            ready: k + 1 < n || how.contains("ready"),
            maps: if k + 1 == n && how.contains("nomap") { Vec::new() } else { maps.clone() },
            mods: mods.clone(),
            client: None,
        })
        .collect();
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let looked_after = std::thread::Builder::new().name("staged people".into()).spawn(move || {
        for person in &mut people {
            person.client = Client::connect_with_token(at, person.name, hash, None, Some(password.as_str()).filter(|p| !p.is_empty())).map_err(|e| log::warn!("{} could not join: {e}", person.name)).ok();
            std::thread::sleep(Duration::from_millis(30));
        }
        while people.iter().any(|p| p.client.is_some()) {
            people.iter_mut().for_each(Person::look);
            std::thread::sleep(Duration::from_millis(15));
        }
    });
    if let Err(e) = looked_after {
        log::warn!("nobody joins the lobby: {e}");
    }
}

/// One of the people, from their side.
struct Person {
    name: &'static str,
    picture: Option<Vec<u8>>,
    /// What they have still to say.
    words: &'static str,
    ready: bool,
    maps: Vec<(String, u64)>,
    mods: Vec<(String, [u8; 16])>,
    client: Option<Client>,
}

impl Person {
    /// They read what the host tells them, and answer.
    fn look(&mut self) {
        let Some(client) = &mut self.client else { return };
        for told in client.poll() {
            match told {
                Msg::Welcome { .. } => {
                    client.send(&Msg::Maps(std::mem::take(&mut self.maps)));
                    client.send(&Msg::ComputerPlayers(std::mem::take(&mut self.mods)));
                    if let Some(png) = self.picture.take() {
                        client.send(&Msg::Portrait(png));
                    }
                }
                Msg::Lobby(lobby) => {
                    let me = client.peer;
                    let slot = lobby.slots.iter().find(|s| matches!(&s.kind, SlotKind::Human { peer, .. } if Some(*peer) == me));
                    if let Some(slot) = slot.filter(|s| self.ready && !s.ready) {
                        client.send(&Msg::SetSlot { side: slot.side.clone(), color: slot.color, ready: true });
                    }
                    let words = std::mem::take(&mut self.words);
                    if !words.is_empty() {
                        client.send(&Msg::Chat { from: self.name.to_string(), text: words.to_string() });
                    }
                }
                _ => {}
            }
        }
        if !client.is_connected() || client.removed {
            self.client = None;
        }
    }
}

/// `unit`'s picture from the player's copy of the game, as a person's own goes over the network.
fn picture(assets: &Assets, unit: &str) -> Option<Vec<u8>> {
    let pcx = ta_formats::pcx::PcxImage::parse(&assets.vfs.read_opt(&format!("unitpics/{unit}.pcx"))?).ok()?;
    let image = image::RgbaImage::from_raw(pcx.width, pcx.height, pcx.to_rgba())?;
    let size = ta_net::PORTRAIT_SIZE;
    let small = image::imageops::resize(&image, size, size, image::imageops::FilterType::Lanczos3);
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(small).write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner()).filter(|png| png.len() <= ta_net::PORTRAIT_BYTES)
}
