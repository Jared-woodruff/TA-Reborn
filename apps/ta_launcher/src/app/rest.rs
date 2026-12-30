//! What a launcher left alone draws: next to nothing, whatever page it stands on. (Something that asks for
//! the next frame each time it is drawn costs a core of the processor for as long as the window is open, and
//! nobody sees it. `TA_REPAINT_CAUSES=1` tells of a real window's.)

use super::driven::{Driven, on_its_own};
use super::{ModsTab, PAGES, Page};
use crate::battles::Record;
use egui::vec2;
use std::time::{Duration, Instant, SystemTime};

pub(super) fn record(path: &str, title: &str, hours: u64) -> Record {
    Record { path: path.into(), title: title.into(), length: 754, when: SystemTime::now() - Duration::from_secs(3600 * hours), autosave: path.contains("autosave"), playable: true, current: true, mods: None }
}

/// How long until the next frame, once nobody has touched the page for more than a minute. (What works
/// behind it, the maps looked through and the settings saved, goes by the real clock: it is waited for.)
fn next_frame(driven: &mut Driven) -> Duration {
    // (On the year's last day New Year's board counts the seconds down: a frame each, and no more. What else asks for one
    // before a second is over is seen in the other seasons.)
    let counts = |driven: &Driven| driven.ctx.repaint_causes().iter().any(|cause| cause.file.ends_with("board.rs"));
    driven.settle();
    driven.until(|driven| !driven.app.working() && driven.app.maps.thumbs.idle() && driven.app.maps.details.idle());
    driven.wait(super::SETTLE + 5.0);
    let began = Instant::now();
    loop {
        let next = driven.frame(Vec::new()).viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        if next >= Duration::from_secs(1) || began.elapsed() > Duration::from_secs(4) {
            return next;
        }
        if next >= Duration::from_millis(20) && counts(driven) { return Duration::from_secs(1); }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn every_page_left_alone_comes_to_rest() {
    on_its_own("app::rest::every_page_left_alone_comes_to_rest", all_come_to_rest);
}

/// In season as well: what falls and what burns stands still then with the rest.
#[test]
fn a_dressed_launcher_left_alone_comes_to_rest() {
    on_its_own("app::rest::a_dressed_launcher_left_alone_comes_to_rest", || {
        for season in [ta_config::SeasonalTheme::Christmas, ta_config::SeasonalTheme::NewYear, ta_config::SeasonalTheme::Halloween] {
            for (width, height) in [(940.0, 600.0), (1600.0, 900.0)] {
                let (mut driven, _store, _) = Driven::new(&format!("rest_{season:?}_{width}"), &["Kestrel"], vec2(width, height));
                driven.app.config.gameplay.reduced_motion = false;
                driven.dress(season);
                for page in PAGES {
                    driven.app.open_page(page);
                    // (It moves while somebody is there, thirty times a second and no more.)
                    driven.settle();
                    let next = driven.frame(Vec::new()).viewport_output[&egui::ViewportId::ROOT].repaint_delay;
                    assert!(next <= Duration::from_millis(40), "{season:?}, {page:?} at {width}x{height}: it stands still");
                    let next = next_frame(&mut driven);
                    assert!(next >= Duration::from_secs(1), "{season:?}, {page:?} at {width}x{height}: the next frame after {next:?}, asked for by {:?}", driven.ctx.repaint_causes());
                }
                driven.done();
            }
        }
    });
}

fn all_come_to_rest() {
    for (width, height, scale) in [(940.0, 600.0, 1.0), (1120.0, 720.0, 1.0), (1283.0, 800.0, 1.0), (1600.0, 900.0, 1.0), (1600.0, 900.0, 1.5), (2560.0, 1440.0, 1.25)] {
        let (mut driven, _store, _) = Driven::new(&format!("rest_{width}_{scale}"), &["Kestrel"], vec2(width, height));
        driven.app.config.gameplay.ui_scale = scale;
        for moving in [false, true] {
            driven.app.config.gameplay.reduced_motion = !moving;
            for page in PAGES {
                let tabs: &[ModsTab] = if page == Page::Mods { &[ModsTab::Library, ModsTab::LoadOrder] } else { &[ModsTab::Library] };
                for &tab in tabs {
                    (driven.app.page, driven.app.mods_tab) = (page, tab);
                    let battles = &mut driven.app.battles;
                    (battles.save, battles.older_saves) = (Some(record("saves/autosave.tasav", "Metal Heck — 3 players", 1)), vec![record("saves/older.tasav", "Coast To Coast — 2 players", 30)]);
                    (battles.replay, battles.older_replays) = (Some(record("replays/a.tarep", "Metal Heck — 3 players", 2)), vec![record("replays/b.tarep", "Gods of War — 4 players", 50)]);
                    let next = next_frame(&mut driven);
                    assert!(next >= Duration::from_secs(1), "{page:?} ({tab:?}) at {width}x{height}, scale {scale}, moving {moving}: the next frame after {next:?}, asked for by {:?}", driven.ctx.repaint_causes());
                }
            }
        }
        driven.done();
    }
}
