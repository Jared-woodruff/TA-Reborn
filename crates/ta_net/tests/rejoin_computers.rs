//! A player coming back to a battle in progress must have the mods its seated computer players
//! come with, as the host has them (mods of computer players alone count only in a battle that
//! seats one, so the data a connection is let in on does not cover them): without one, or with
//! another version of it, they are turned away and the battle goes on, their army waiting; with
//! the host's copies they come back as before.

use std::time::{Duration, Instant};

use ta_net::{Client, Host, HostEvent, LobbySlot, Msg, Notice, Refusal, Session, SlotKind, StartInfo};

mod common;
use common::{PATIENCE, until};

/// A host and a guest it has welcomed (data hash 7).
fn joined() -> (Host, Client, u8) {
    let mut host = Host::bind(0, 7).unwrap();
    let mut client = Client::connect(([127, 0, 0, 1], host.port).into(), "Guest", 7).unwrap();
    let mut id = None;
    until(|| {
        for event in host.poll() {
            if let HostEvent::Joined(peer, _) = event {
                id = Some(peer);
            }
        }
        client.poll();
        id.is_some() && client.peer.is_some()
    });
    (host, client, id.unwrap())
}

/// The host and the guest against a mod's computer player.
fn start(peer: u8) -> StartInfo {
    let slot = |peer, name: &str, color| LobbySlot { kind: SlotKind::Human { peer, name: name.into() }, side: "ARM".into(), color, team: color, ready: true, start: None };
    let computer = LobbySlot {
        kind: SlotKind::ModAi { mod_id: "ta42".into(), id: "ta42".into(), name: "TA42 AI".into(), options: Vec::new(), bonus: ta_sim::AiBonus::Off },
        side: "CORE".into(),
        color: 2,
        team: 2,
        ready: true,
        start: None,
    };
    StartInfo { map: "pack map".into(), seed: 1, slots: vec![slot(0, "Host", 0), slot(peer, "Guest", 1), computer], rules: Default::default(), spectators: Vec::new() }
}

const DIGEST: [u8; 16] = [4; 16];

/// The guest comes back on a new connection with its credential and tells the mods of computer
/// players it has (as its lobby does on the welcome, when `mods` is some); what the host answers,
/// the host's session polled meanwhile. (Let straight back in, as where no mod is checked, the
/// battle so far comes with the welcome.)
fn come_back(session: &mut Session, address: std::net::SocketAddr, token: Option<ta_net::ReconnectToken>, mods: Option<Vec<(String, [u8; 16])>>) -> (Client, bool) {
    let mut back = Client::connect_with_token(address, "Guest", 7, token, None).unwrap();
    let mut resumed = false;
    let resume = |back: &mut Client| back.poll().iter().any(|m| matches!(m, Msg::Resume { player: 1, .. }));
    until(|| {
        session.poll();
        resumed |= resume(&mut back);
        back.peer.is_some() || back.rejected.is_some()
    });
    if let Some(mods) = mods {
        back.send(&Msg::ComputerPlayers(mods));
    }
    until(|| {
        session.poll();
        resumed |= resume(&mut back);
        resumed || back.rejected.is_some()
    });
    (back, resumed)
}

#[test]
fn a_player_back_without_a_seated_computer_players_mod_is_turned_away_and_the_battle_goes_on() {
    let (host, client, peer) = joined();
    let address = ([127, 0, 0, 1], host.port).into();
    let token = client.reconnect_token();
    let mut session = Session::host(host, &start(peer)).with_computer_mods(vec![("TA42".into(), "TA42 AI".into(), DIGEST)]);
    session.abandon_after = PATIENCE * 10;
    drop(client);
    until(|| {
        session.poll();
        !session.departed.is_empty()
    });
    for _ in 0..3 {
        session.produce_tick();
    }
    let departed = session.departed.clone();
    // Without the mod, with another version of it, saying nothing of it (after a while).
    for (mods, other) in [(Some(vec![("other".to_string(), DIGEST)]), false), (Some(vec![("ta42".to_string(), [5; 16])]), true), (None, false)] {
        // (One who tells them is not to be late on a busy machine; one who does not is not waited for long.)
        session.arrival_wait = if mods.is_some() { PATIENCE } else { Duration::from_millis(200) };
        let (back, resumed) = come_back(&mut session, address, token, mods);
        assert!(!resumed);
        assert_eq!(back.rejected, Some(Refusal::ComputerPlayer { name: "TA42 AI".into(), other }));
        // The battle goes on as it was: nobody waited for, the player still away, nobody told
        // they came back or left again.
        drop(back);
        let settle = Instant::now();
        while settle.elapsed() < Duration::from_millis(150) {
            session.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(session.can_produce(), "the battle does not wait for them");
        session.produce_tick();
        assert_eq!(session.departed, departed, "no second departure");
        assert!(!session.notices.iter().any(|n| matches!(n, Notice::Back(_))), "{:?}", session.notices);
        assert!(session.away.iter().any(|(player, _)| *player == 1), "their army waits for them: {:?}", session.away);
    }
    // With the host's copy (its id in any case): back in, the battle so far sent.
    session.arrival_wait = PATIENCE;
    let (back, resumed) = come_back(&mut session, address, token, Some(vec![("Ta42".to_string(), DIGEST)]));
    assert!(resumed && back.is_connected());
    assert!(session.notices.iter().any(|n| matches!(n, Notice::Back(name) if name == "Guest")));
}

/// A battle that seats no mod's computer player checks none: a returning player is let straight
/// back in, whatever mods of computer players they have.
#[test]
fn a_battle_seating_no_mods_computer_player_lets_them_straight_back() {
    let (host, client, peer) = joined();
    let address = ([127, 0, 0, 1], host.port).into();
    let token = client.reconnect_token();
    let mut session = Session::host(host, &start(peer)).with_computer_mods(Vec::new());
    drop(client);
    until(|| {
        session.poll();
        !session.departed.is_empty()
    });
    let (back, resumed) = come_back(&mut session, address, token, None);
    assert!(resumed && back.is_connected(), "{:?}", back.rejected);
}
