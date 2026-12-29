//! The film's tests: its scenes are cut to its song, its clock keeps to what is heard, its worlds are made where nobody
//! sees it, and what the page draws of all that.

use super::*;
use crate::credits::Block;

const DT: f32 = 1.0 / 60.0;

/// A roll about as long as an install's: a title with nobody under it, then three teams.
fn roll() -> Vec<Section> {
    let block = |role: &str, names: usize| Block::new(role, (0..names).map(|k| format!("{role} NAME {k}")).collect());
    let team = |title: &str, roles: &[usize]| Section { title: title.into(), source: "its team".into(), blocks: roles.iter().enumerate().map(|(k, n)| block(&format!("ROLE {k}"), *n)).collect() };
    vec![
        Section { title: "TOTAL ANNIHILATION".into(), source: "Copyright 1997".into(), blocks: Vec::new() },
        team("TOTAL ANNIHILATION: THE CORE CONTINGENCY", &[1, 1, 2, 9, 4, 3, 7, 1, 1, 6, 14, 5, 3, 1, 2, 1, 4, 3, 12, 2, 1, 6, 4, 5]),
        team("TOTAL ANNIHILATION: BATTLE TACTICS", &[1, 2, 4, 3, 5, 6, 2, 1, 3]),
        team("THE TOTAL ANNIHILATION EDITOR", &[3, 4, 6]),
    ]
}

/// The film, its room up and its orbit there.
fn show() -> Show {
    let mut show = Show::new(&roll(), 0.0).expect("the film");
    (show.room, show.space) = (Room::Up, true);
    show
}

/// A frame of it on its own clock, the worlds it wants made at once.
fn frame(s: &mut Show) {
    s.follow(None, DT, true);
    if let Some(k) = s.wants() { s.made(k, None); }
    s.clock = s.battle_clock();
    s.music_due(true);
}

/// The film playing, at that second of its song.
fn playing(at: f64) -> Show {
    let mut s = show();
    s.take_up(at);
    while s.between() { frame(&mut s); }
    s
}

fn hidden(now: &Showing) -> bool {
    now.dark >= 1.0 || now.white >= 1.0 || now.doors.as_ref().is_some_and(|d| d.shut >= 1.0)
}

/// Act by act a shot from every cut of its part of the song to the next, its letters whole for long enough to be read; a
/// last act without any whose camera goes on past the song's end; a card of TA Reborn's for every shot after the long
/// note.
#[test]
fn the_acts_are_cut_to_their_song() {
    let sheet = Sheet::load().unwrap();
    let scenes = scenes().expect("the scenes read");
    let parts: Vec<&str> = scenes.iter().map(|s| s.0.part.as_str()).collect();
    assert_eq!(parts, ["one", "two", "three", "four", "five", "six", "finale"]);
    let titles: Vec<&str> = scenes.iter().map(|s| s.0.title.as_str()).collect();
    assert_eq!(titles, TITLES, "what the doors say, to be translated");
    let mut worlds: Vec<&str> = scenes.iter().map(|s| s.1.map.as_deref().expect("a world")).collect();
    // (Two in a row are never the same.)
    assert!(worlds.windows(2).all(|w| w[0] != w[1]), "{worlds:?}");
    worlds.sort();
    worlds.dedup();
    assert_eq!(worlds.len(), 6);
    for (act, stage) in &scenes {
        let part = sheet.part(&act.part).expect("a part of the song");
        let song = |t: f32| part.start() - act.lead as f64 + t as f64;
        assert!(stage.time.is_some() && stage.players.iter().all(|p| p.invulnerable), "{}", act.part);
        if act.part == "finale" {
            assert!(stage.shots.is_empty());
            let keys = &stage.camera.keys;
            assert!(song(keys[0].t) <= part.start() && song(keys[keys.len() - 1].t) > sheet.moments.stop + 10.0);
            continue;
        }
        assert_eq!(stage.shots.len(), part.shots(), "{}", act.part);
        for (k, shot) in stage.shots.iter().enumerate() {
            let what = format!("{} {k}", act.part);
            assert!((song(shot.t) - part.cuts[k]).abs() < 0.002 && (song(shot.until) - part.cuts[k + 1]).abs() < 0.002, "{what}: {:.3} to {:.3}", song(shot.t), song(shot.until));
            let (whole, leave) = (shot.whole.unwrap_or(shot.t + 1.0), shot.leave.unwrap_or(shot.until));
            assert!(whole >= shot.t && leave <= shot.until + 0.6 && leave - whole > 1.2, "{what}: whole from {whole:.2} to {leave:.2} of {:.2} to {:.2}", shot.t, shot.until);
            // The camera has somewhere to be all through it.
            assert!(shot.keys.len() >= 2 && shot.keys[0].t <= shot.t + 0.01 && shot.keys[shot.keys.len() - 1].t >= shot.until - 0.01, "{what}");
        }
    }
    let after: usize = scenes.iter().filter(|(act, _)| sheet.part(&act.part).unwrap().start() > sheet.moments.held).map(|(_, stage)| stage.shots.len()).sum();
    assert_eq!(cards::reborn().len(), after, "TA Reborn's cards for the shots after the long note");
}

/// The whole film at 60 frames a second: every world is made where nobody sees it and is there when its picture is; the
/// doors meet on their strokes and open on theirs; white in their place on the way out into space; the room first and
/// last; then the last page, and its buttons.
#[test]
fn the_film_plays_through() {
    let mut s = show();
    let sheet = Sheet::load().unwrap();
    let (mut pictures, mut met, mut opened, mut whites) = (Vec::new(), Vec::new(), Vec::new(), 0);
    let (mut before, mut world) = (Showing { dark: 1.0, ..Default::default() }, None);
    while s.song < s.sheet.moments.stop + 6.0 {
        frame(&mut s);
        let now = s.showing();
        if s.world != world {
            assert!(hidden(&before) && hidden(&now), "act {:?} made in sight at {:.2}", s.world, s.song);
            world = s.world;
        }
        if !hidden(&now) { assert_eq!(s.world, Some(s.act()), "at {:.2}", s.song); }
        if pictures.last() != Some(&s.picture()) { pictures.push(s.picture()); }
        let shut = |w: &Showing| w.doors.as_ref().map_or(0.0, |d| d.shut);
        if shut(&now) >= 1.0 && shut(&before) < 1.0 { met.push(s.song); }
        // Their lamps come on one after the other, a beat each, the last of them as they open.
        if let Some(d) = &now.doors {
            assert!((4..=7).contains(&d.lamps) && d.lit <= d.lamps as f32);
            if d.shut >= 1.0 && d.met > 0.1 { assert!(d.lit >= 1.0 && d.lit <= d.lamps as f32 - 0.5, "{} of {} lit at {:.2}", d.lit, d.lamps, s.song); }
            if d.shut < 0.6 && d.met > 1.0 { assert_eq!(d.lit, d.lamps as f32, "at {:.2}", s.song); }
        }
        if shut(&now) <= 0.0 && shut(&before) > 0.0 { opened.push(s.song); }
        if now.white >= 1.0 && before.white < 1.0 { whites += 1; }
        let after = s.song - s.sheet.moments.stop;
        assert!(after > LAST_PAGE as f64 || now.last == 0.0);
        assert_eq!(now.buttons, after as f32 > BUTTONS, "{after}");
        before = now;
    }
    assert_eq!(pictures, [Picture::Dark, Picture::Room, Picture::Battle, Picture::Space, Picture::Battle, Picture::Room]);
    assert_eq!((s.world, before.last, before.dark), (Some(6), 1.0, 0.0));
    let doors: Vec<[f64; 2]> = sheet.parts.iter().filter(|p| p.id != "four").filter_map(|p| p.doors).collect();
    assert_eq!((met.len(), opened.len(), whites), (doors.len(), doors.len(), 1));
    for (k, [shut, open]) in doors.iter().enumerate() {
        assert!((met[k] - shut).abs() < 0.02, "the doors after part {k} meet at {:.3}, their stroke is at {shut:.3}", met[k]);
        assert!((opened[k] - open - OPENS as f64).abs() < 0.04, "and are open at {:.3}, from {open:.3} on", opened[k]);
    }
}

/// Acts whose worlds cannot be made (a map that is not there, a graphics card out of memory): the doors stay shut for them
/// and tell their cards, each for as long as its shot; the room, the world from orbit and the other acts are seen as ever.
#[test]
fn an_act_that_cannot_be_shown_is_told_on_the_doors() {
    for lost in [vec![0], vec![1, 2], vec![3], vec![4], vec![6], (0..7).collect::<Vec<usize>>()] {
        for (room, space) in [(Room::Up, true), (Room::Missing, false)] {
            let mut s = show();
            (s.room, s.space) = (room, space);
            let (mut told, mut pictures): (Vec<(Card, f32)>, Vec<Picture>) = Default::default();
            while s.song < s.sheet.moments.stop + 6.0 {
                s.follow(None, DT, true);
                match s.wants() {
                    Some(k) if lost.contains(&k) => s.lose(k),
                    Some(k) => s.made(k, None),
                    None => {}
                }
                s.clock = s.battle_clock();
                s.music_due(true);
                let now = s.showing();
                if !hidden(&now) {
                    assert!(s.picture() != Picture::Battle || !s.acts[s.world.unwrap()].lost, "{lost:?}: no battle to see at {:.2}", s.song);
                    if pictures.last() != Some(&s.picture()) { pictures.push(s.picture()); }
                }
                if let Some((card, come)) = now.doors.and_then(|d| d.card) {
                    if told.last().is_none_or(|t| t.0 != card) { told.push((card, 0.0)); }
                    if come > 0.9 { told.last_mut().unwrap().1 += DT; }
                }
            }
            let mut wanted: Vec<Card> = lost.iter().flat_map(|&k| s.acts[k].cards.iter().flatten().cloned()).collect();
            if lost.contains(&6) { wanted.push(cards::last_word()); }
            assert_eq!(told.iter().map(|t| &t.0).collect::<Vec<_>>(), wanted.iter().collect::<Vec<_>>(), "{lost:?}");
            assert!(told.iter().all(|t| t.1 > 1.2), "{lost:?}: {:?}", told.iter().map(|t| t.1).collect::<Vec<_>>());
            let battles = lost.len() < 7;
            let seen: Vec<Picture> = if room == Room::Up {
                [Some(Picture::Room), battles.then_some(Picture::Battle), Some(Picture::Space), battles.then_some(Picture::Battle), Some(Picture::Room)].into_iter().flatten().collect()
            } else {
                battles.then_some(Picture::Battle).into_iter().collect()
            };
            assert_eq!(pictures, seen, "{lost:?}");
        }
    }
    // Skipped on from one: they stay shut on the way. And tried again from the top.
    let mut s = playing(95.0);
    s.lose(3);
    for _ in 0..30 { frame(&mut s); }
    assert!(s.showing().doors.is_some_and(|d| d.shut >= 1.0 && d.card.is_some()));
    assert!(s.skip());
    while s.between() {
        frame(&mut s);
        assert!(hidden(&s.showing()));
    }
    assert_eq!(s.world, Some(4));
    s.take_up(95.0);
    while s.between() { frame(&mut s); }
    assert!(!s.acts[3].lost && s.showing().doors.is_none());
}

/// A world that is late: its doors stay shut, and open as soon as it is there.
#[test]
fn doors_wait_for_a_late_world() {
    let mut s = playing(30.0);
    let [shut, open] = s.acts[0].part.doors.unwrap();
    let mut wanted = None;
    while s.song < open + 2.0 {
        s.follow(None, DT, true);
        if let Some(k) = s.wants() {
            wanted.get_or_insert(s.song);
            assert_eq!(k, 1);
        }
        if s.song > shut { assert!(hidden(&s.showing()), "at {:.2}", s.song); }
    }
    assert!(wanted.is_some_and(|at| at - shut < 0.4), "asked for as soon as they stand still: {wanted:?}");
    s.made(1, None);
    let late = s.song;
    let mut at = Vec::new();
    while s.song < late + 1.0 {
        s.follow(None, DT, true);
        at.push(s.showing().doors.map_or(0.0, |d| d.shut));
    }
    assert!(at[0] < 1.0 && at.windows(2).all(|w| w[1] <= w[0]) && at[(OPENS / DT) as usize + 2] == 0.0, "{at:?}");
    assert!((s.battle_clock() as f64 - (s.song - s.acts[1].begins())).abs() < 1e-4, "its battle where the song is");
}

/// Skipping ahead: the doors shut at once, and open on the next act with its part of the song; from the room into the
/// first act; after the last act, to the end.
#[test]
fn skipping_goes_on_with_the_next_act() {
    for (at, to) in [(6.0, 0), (21.0, 1), (100.0, 4), (134.0, 4), (160.0, 6)] {
        let mut s = playing(at);
        assert!(s.skip(), "the music is let go");
        assert!(!s.skip(), "not twice");
        let from = s.acts[to].part.start();
        let mut frames = 0;
        while s.between() {
            frame(&mut s);
            frames += 1;
            if frames as f32 * DT > SHUTS + DT { assert!(hidden(&s.showing()) && s.showing().white == 0.0, "from {at}"); }
        }
        assert!((SHUT_LEAST - DT..SHUT_LEAST + 0.2).contains(&(frames as f32 * DT)), "{frames} frames");
        assert_eq!((s.world, s.song), (Some(to), from), "from {at}");
        for _ in 0..60 { frame(&mut s); }
        assert!(s.showing().doors.is_none() && s.song > from + 0.9);
    }
    let mut s = playing(185.0);
    assert!(s.skip());
    assert_eq!(s.song, s.sheet.moments.stop);
    for _ in 0..300 { frame(&mut s); }
    assert!(s.showing().buttons && !s.skip());
    // And over again, out of the dark.
    s.take_up(0.0);
    assert!(s.showing().dark >= 1.0 && !s.showing().buttons);
    while s.between() { frame(&mut s); }
    assert_eq!((s.world, s.picture()), (Some(0), Picture::Room));
}

/// The film waits for its room; without one, or without a world to see from orbit, its battles are all there is to see.
#[test]
fn without_its_room_the_film_has_its_battles() {
    let mut s = show();
    s.room = Room::Coming;
    for _ in 0..120 { frame(&mut s); }
    assert!(s.between() && s.showing().dark >= 1.0);
    s.room = Room::Missing;
    s.space = false;
    let mut pictures = vec![s.picture()];
    while s.song < s.sheet.moments.stop + 6.0 {
        frame(&mut s);
        if pictures.last() != Some(&s.picture()) { pictures.push(s.picture()); }
    }
    assert_eq!(pictures, [Picture::Dark, Picture::Battle]);
}

/// The film keeps to its song's clock as the mixer plays it: its position moves on in the mixer's steps (10 ms blocks
/// here, frames at 60 a second), and the film's clock stays within a frame of what is heard; it waits for the song to be
/// heard at first, and after a frame that took long (a world made, the frame's own time cut short) it is where the music
/// is at once. With no music to follow (a capture's clock, no sound) it keeps its own time.
#[test]
fn the_film_follows_its_songs_clock() {
    let begun = |free: bool| {
        let mut s = show();
        while s.between() {
            s.follow(None, DT, free);
            if let Some(k) = s.wants() { s.made(k, None); }
            s.clock = s.battle_clock();
            s.music_due(free);
        }
        s
    };
    let mut s = begun(false);
    // The mixer: 10 ms blocks; it starts (primed) 0.12 s after the song is asked for.
    let mut wall = 0.0f64;
    let mixer = |wall: f64| if wall < 0.12 { Some(0.0) } else { Some(((wall - 0.12) / 0.01).floor() * 0.01) };
    let mut worst = 0.0f64;
    for k in 0..600 {
        wall += DT as f64;
        s.follow(mixer(wall), DT, false);
        if wall < 0.12 {
            assert!(s.waiting.is_some() && s.song == 0.0, "frame {k}: held until the song is heard");
        } else if wall > 0.5 {
            worst = worst.max((s.song - (mixer(wall).unwrap() - HEARD_LATER)).abs());
        }
    }
    assert!(worst < 0.017, "the film is {worst:.4} s off the song");
    // A frame that took three seconds (its own time cut to a tenth): where the music is.
    wall += 3.0;
    s.follow(mixer(wall), 0.1, false);
    assert!((s.song - (mixer(wall).unwrap() - HEARD_LATER)).abs() < 1e-9, "{} against {:?}", s.song, mixer(wall));
    // The music gone (the jukebox took it): on its own time from there.
    let before = s.song;
    s.follow(None, DT, false);
    assert!((s.song - before - DT as f64).abs() < 1e-9);
    // Never heard: it plays on without it once it has waited long enough.
    let mut s = begun(false);
    for _ in 0..30 { s.follow(None, DT, false); }
    assert!(s.waiting.is_some() && s.song == 0.0);
    for _ in 0..40 { s.follow(None, DT, false); }
    assert!(s.waiting.is_none() && s.song > 0.0);
    // A capture's fixed clock: its frames' time, whatever the music says.
    let mut s = begun(true);
    for _ in 0..30 { s.follow(Some(99.0), 1.0 / 30.0, true); }
    assert!((s.song - 1.0).abs() < 1e-6);
}

/// A battle that only keeps time: its steps, heard or not.
struct Kept {
    clock: f32,
    steps: Vec<(f32, bool)>,
}

impl Battle for Kept {
    fn step(&mut self, dt: f32, quiet: bool) -> f32 {
        self.clock += dt;
        self.steps.push((dt, quiet));
        self.clock
    }
}

/// A stall of three seconds (a world made late, a frame that hung): the battle is moved on to the song a step at a time,
/// what is long past by then unheard, so that nothing sounds all at once at the end. A frame's worth as it plays is heard.
#[test]
fn a_stall_is_caught_up_step_by_step() {
    let mut s = show();
    s.clock = 10.0;
    let mut battle = Kept { clock: 10.0, steps: Vec::new() };
    s.catch_up(13.0, &mut battle);
    assert!((s.clock - 13.0).abs() < 1e-4, "where the song is");
    assert!(battle.steps.iter().all(|&(dt, _)| dt > 0.0 && dt <= CATCH_UP_STEP + 1e-6));
    let mut at = 10.0;
    for &(dt, quiet) in &battle.steps {
        at += dt;
        assert_eq!(quiet, 13.0 - at > STALE, "the step to {at}");
    }
    s.clock = 1.0;
    let mut battle = Kept { clock: 1.0, steps: Vec::new() };
    s.catch_up(1.0 + DT, &mut battle);
    assert_eq!(battle.steps.len(), 1);
    assert!(!battle.steps[0].1);
}

/// Reduced motion: the camera held where each shot's sign stands whole, and in the last act where it comes to rest; the
/// doors shut or open, never on their way; the seat in the room kept.
#[test]
fn reduced_motion_holds_still() {
    let mut s = playing(70.0);
    s.calm = true;
    let act = &s.acts[2];
    for shot in &act.stage.shots {
        let whole = shot.whole.unwrap() + 0.5;
        assert!(whole < shot.until);
        assert_eq!((s.held(shot.t + 0.01), s.held(shot.until - 0.01)), (whole, whole));
    }
    s.world = Some(6);
    let rest = s.acts[6].stage.camera.keys.iter().map(|key| key.t).fold(0.0, f32::max);
    assert_eq!(s.held(3.0), rest);
    let mut s = show();
    s.calm = true;
    while s.song < s.sheet.moments.stop + 6.0 {
        frame(&mut s);
        let shut = s.showing().doors.map_or(0.0, |d| d.shut);
        assert!(shut == 0.0 || shut == 1.0, "{shut} at {:.2}", s.song);
        if s.picture() == Picture::Room { assert!(s.filmed().seat == 1.0 && s.filmed().glass == 0.0); }
    }
}

/// Every card is shown once, in its order, whatever the install has: the original's before the long note, TA Reborn's
/// after it; with hardly any of the original's (no readmes beside the game), all of them over the whole film.
#[test]
fn every_card_is_dealt_to_a_shot() {
    let shots = [(6, false), (6, false), (8, false), (12, false), (3, true), (9, true), (0, true)];
    let ours = cards::reborn();
    for sections in [roll(), roll()[..1].to_vec(), Vec::new()] {
        let acts = deal_out(&sections, &shots);
        assert_eq!(acts.iter().map(Vec::len).collect::<Vec<_>>(), shots.map(|s| s.0));
        let dealt: Vec<&Card> = acts.iter().flatten().flatten().collect();
        assert_eq!(dealt[dealt.len() - ours.len()..].to_vec(), ours.iter().collect::<Vec<_>>(), "TA Reborn's whole, last");
        if sections.len() > 1 {
            assert_eq!(dealt.len(), 44, "a card a shot");
            assert_eq!(acts[4..].iter().flatten().flatten().count(), ours.len());
        } else {
            assert_eq!(dealt.len(), ours.len() + sections.len());
            assert!(acts[..6].iter().all(|act| act.iter().any(Option::is_some)), "none of the acts is without a name");
        }
    }
}

/// The roll of the copy of the game on this computer: a card for every shot, everybody on one, none too full to read.
#[test]
fn the_installs_roll_fills_the_film() {
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "base").unwrap();
    let sections = crate::credits::original(&vfs, Some(&install.root));
    let names: usize = sections.iter().flat_map(|s| s.blocks.iter().map(|b| b.names.len())).sum();
    let show = Show::new(&sections, 0.0).unwrap();
    let mut said = 0;
    for act in &show.acts {
        for (k, card) in act.cards.iter().enumerate() {
            let card = card.as_ref().unwrap_or_else(|| panic!("{} {k} has no card", act.part.id));
            let lines: usize = card.groups.iter().map(|g| g.lines.len()).sum();
            println!("{} {k}: {:?}, {lines} lines: {}", act.part.id, card.kind, card.groups.iter().map(|g| format!("[{}] {}", g.role, g.lines.join(", "))).collect::<Vec<_>>().join("; "));
            assert!(lines <= 7, "{} {k}: {lines} lines", act.part.id);
            if show.sheet.part(&act.part.id).unwrap().start() < show.sheet.moments.held && card.kind != cards::CardKind::Title { said += lines; }
        }
    }
    println!("{} sections, {names} names", sections.len());
    assert!(names > 50 && said >= names, "{said} of {names}");
}
