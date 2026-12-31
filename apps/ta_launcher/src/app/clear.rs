//! Words over other words, run under a button or cut off at a side: none on a page laid out well, whatever
//! the window, the interface's scale and the language.

use super::driven::{Driven, LANGUAGE, in_languages};
use super::{ModsTab, PAGES, Page};
use egui::accesskit::Role;
use egui::{Vec2, vec2};

/// What is not clear on the page as it stands, and what lies over it: words over others, those a button's
/// edge cuts, and those cut off at a side.
pub(crate) fn unclear(driven: &Driven) -> Vec<String> {
    let mut wrong: Vec<String> = driven.collisions().iter().map(|(a, b)| format!("{:?} over {:?} at {:?} / {:?}", a.text, b.text, a.ink, b.ink)).collect();
    let words = || driven.words.iter().filter(|word| word.ink.is_positive());
    wrong.extend(words().filter(|word| word.cut).map(|word| format!("{:?} cut off at {:?} of {:?}", word.text, word.ink, word.rect)));
    // (Of a button at the edge of a list only what the list shows of it.)
    for button in driven.spoken.iter().filter(|control| control.role == Role::Button && control.layer.is_some()) {
        for word in words().filter(|word| word.layer == button.layer && !button.rect.expand(1.5).contains_rect(word.ink) && Driven::lie_over(word.ink, button.seen)) {
            wrong.push(format!("{:?} under the button {:?} at {:?} / {:?}", word.text, button.name, word.ink, button.seen));
        }
    }
    wrong.sort();
    wrong.dedup();
    wrong
}

/// Every page is clear for a commander with a career, some mods and the maps that come with the game: in the least
/// window, in the one the launcher opens in, and with the interface at 150% and 200%; in English, and in German, whose
/// words are the longest. (The sweep under this has all the languages, the dialogs and more sizes.)
#[test]
fn every_page_is_clear() {
    in_languages("app::clear::every_page_is_clear", &["en", "de"], || {
        use ta_config::profiles::{MatchContext, MatchCounters, MatchMode};
        let (mut driven, store, made) = Driven::new("clear_pages", &["Commander Alder", "Kestrel"], vec2(1120.0, 720.0));
        for (id, name, on) in [("naval-additions", "Naval Additions", true), ("dune-war", "Dune War", false), ("balance", "Balance Overhaul", true)] {
            let folder = driven.root.join("mods").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"1.2\"\nauthors = [\"Someone\"]\ndescription = \"More of what there was already.\"\n")).unwrap();
            if on { driven.app.config.mods.enabled.push(id.into()); }
        }
        for (at, map) in ["Metal Heck", "Coast To Coast", "Sapphire Reach", "Red Triangle", "Ashap Plateau"].into_iter().enumerate() {
            store.award_match(&made[0].id, &format!("battle-{at}"), &MatchCounters { kills: 260 + at as u64, units_built: 80, played_seconds: 1500, finished: true, won: at % 2 == 0, ..Default::default() },
                &MatchContext { mode: MatchMode::Skirmish, map: map.into(), ..Default::default() }).unwrap();
        }
        driven.with_a_game();
        driven.app.refresh_mods();
        driven.app.profiles.refresh();
        let mut wrong = Vec::new();
        for page in PAGES {
            driven.app.open_page(page);
            driven.settle();
            driven.until(|driven| driven.read() && !driven.app.maps.busy() && (page != Page::Profile || driven.app.profile_read()));
            for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(1120.0, 720.0), 1.0), (vec2(1120.0, 720.0), 1.5), (vec2(1600.0, 900.0), 2.0)] {
                (driven.pixels, driven.app.config.gameplay.ui_scale) = (pixels, scale);
                for _ in 0..3 {
                    driven.settle();
                }
                wrong.extend(unclear(&driven).into_iter().map(|what| format!("{page:?} at {}x{} x{scale}: {what}", pixels.x, pixels.y)));
            }
            (driven.pixels, driven.app.config.gameplay.ui_scale) = (vec2(1120.0, 720.0), 1.0);
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        driven.done();
    });
}

/// In every language each control on every page says its name whole in the window the launcher opens in, and in one as large
/// as a small screen: the pages on the rail with the one shown among them, the tabs, the buttons, those of a skin drawn by
/// lot too. (Not the names of things: a map's, a skin's.)
#[test]
fn every_control_says_its_name_whole() {
    super::driven::in_every_language("app::clear::every_control_says_its_name_whole", || {
        let (mut driven, _, _) = Driven::new("whole_names", &["Commander Alder"], vec2(1120.0, 720.0));
        driven.with_a_game();
        let mut short = Vec::new();
        let mut look = |driven: &mut Driven, at: &str| {
            for pixels in [vec2(1280.0, 720.0), vec2(1120.0, 720.0)] {
                driven.pixels = pixels;
                driven.settle();
                driven.settle();
                let named = |words: &str| driven.spoken.iter().any(|control| matches!(control.role, Role::Button | Role::Tab | Role::RadioButton) && control.name.split(',').next() == Some(words));
                short.extend(driven.words.iter().filter(|word| word.short && word.ink.is_positive() && named(&word.text)).map(|word| format!("{at} at {}x{}: {:?} at {:?}", pixels.x, pixels.y, word.text, word.ink)));
            }
        };
        for page in PAGES {
            driven.app.open_page(page);
            driven.settle();
            driven.until(|driven| driven.read() && !driven.app.maps.busy() && (page != Page::Profile || driven.app.profile_read()));
            look(&mut driven, &format!("{page:?}"));
            if page == Page::Skins {
                driven.app.surprise_skin(crate::skins::Surprising::Throw, "Alder".into());
                look(&mut driven, "a surprise");
                assert!(driven.app.skins.browser.draft.is_some());
            }
        }
        short.dedup();
        assert!(short.is_empty(), "{short:#?}");
        driven.done();
    });
}

/// Every page and dialog of the launcher on a copy of the profile folder `TA_SWEEP_ROOT`, at every size, in
/// the language `TA_TEST_LANGUAGE` and `TA_LANG` name: what is not clear on them, listed. With `TA_SWEEP_SEASON` (christmas,
/// newyear, halloween) as they are dressed then, and what of that is over a word.
#[test]
#[ignore]
fn what_lies_over_what() {
    let Some(from) = std::env::var_os("TA_SWEEP_ROOT").map(std::path::PathBuf::from) else { return };
    let language = std::env::var(LANGUAGE).unwrap_or("en".into());
    let only = std::env::var("TA_SWEEP_ONLY").unwrap_or_default();
    let season = std::env::var("TA_SWEEP_SEASON").ok().map(|season| match season.as_str() {
        "christmas" => ta_config::SeasonalTheme::Christmas,
        "newyear" => ta_config::SeasonalTheme::NewYear,
        "halloween" => ta_config::SeasonalTheme::Halloween,
        _ => panic!("no season: {season}"),
    });
    let root = std::env::temp_dir().join(format!("ta_launcher_sweep_{language}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy(&from, &root);
    let mut states: Vec<(Page, String)> = PAGES.iter().map(|page| (*page, String::new())).collect();
    for (page, shows) in [
        (Page::Play, &["find:coast", "find:", "crash", "update", "updating", "update-failed", "whats-new", "found:2.4", "tray:all", "tray:failed", "running", "debrief", "music", "profile-menu", "close", "shortcuts", "battle-mods", "steam-install", "experience", "experience:classic"][..]),
        (Page::Mods, &["load-order", "mods-list", "mod-details:naval-additions", "mod-details:balance-overhaul-ce", "mod-report:balance-overhaul-ce", "mod-folders", "clear-extra", "hidden:naval-additions", "mod-set", "conversion:naval-additions", "remove:naval-additions", "roll-back:naval-additions", "errors-notice:naval-additions,ship-hulls", "tray:all", "computer-players", "supcom-factions", "supcom-music", "supcom-menus"][..]),
        (Page::Maps, &["maps-list", "maps-details:Coast To Coast", "quick-battle", "supcom", "supcom-wizard:choose", "supcom-update", "search:zzz"][..]),
        (Page::Skins, &["skin-list", "skin:builtin:desert", "skin-new", "skin-customize:builtin:desert", "skin-surprise:12", "skin-save-as:builtin:desert"][..]),
        (Page::Profile, &["achievements", "achievement:battle_kills", "career-campaign", "career-history", "commanders", "profile", "profile-edit", "profile-delete:", "achievement-toast:battle_kills"][..]),
        (Page::Settings, &["category:0", "category:1", "category:2", "category:3", "category:4", "category:5", "category:6", "category:7", "search:sound"][..]),
        (Page::Benchmark, &["benchmark:ability", "benchmark:run", "benchmark:hardware", "benchmark:runs", "benchmark:runs-whole", "benchmark-share", "benchmark-running", "benchmark-running:quick", "benchmark-running:stress", "benchmark-scored"][..]),
        (Page::About, &["models"][..]),
    ] {
        states.extend(shows.iter().map(|what| (page, what.to_string())));
    }
    let sizes: [(Vec2, f32); 11] = [(vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(1120.0, 720.0), 1.0), (vec2(1120.0, 720.0), 1.25), (vec2(1120.0, 720.0), 1.5), (vec2(1280.0, 720.0), 1.0),
        (vec2(1600.0, 900.0), 1.0), (vec2(1600.0, 900.0), 2.0), (vec2(1920.0, 1080.0), 1.0), (vec2(2560.0, 1440.0), 1.0), (vec2(3440.0, 1440.0), 1.0)];
    for (page, what) in states.iter().filter(|(page, what)| format!("{page:?}/{what}").contains(&only)) {
        let mut driven = Driven::started(root.clone(), vec2(1120.0, 720.0), &[]);
        driven.app.page = *page;
        driven.app.first_run = None;
        match what.split_once(':') {
            Some(("category", n)) => driven.app.settings_view.open(ta_ui::settings::Category::ALL[n.parse::<usize>().unwrap()]),
            _ if what == "load-order" => driven.app.mods_tab = ModsTab::LoadOrder,
            _ if what.is_empty() => {}
            _ => driven.app.show(what),
        }
        let began = std::time::Instant::now();
        driven.settle();
        while (driven.app.working() || !driven.app.supcom.capture_ready() || (*page == Page::Profile && !driven.app.profile_read())) && began.elapsed() < crate::PATIENCE {
            driven.frame(Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        for (pixels, scale) in sizes {
            (driven.pixels, driven.app.config.gameplay.ui_scale) = (pixels, scale);
            for _ in 0..3 {
                driven.settle();
            }
            if let Some(season) = season {
                driven.dress(season);
            }
            let mut short: Vec<String> = driven.words.iter().filter(|word| word.short && word.ink.is_positive()).map(|word| format!("{:?} is short of room at {:?}", word.text, word.ink)).collect();
            short.dedup();
            let shapes = driven.frame(Vec::new()).shapes;
            for wrong in unclear(&driven).into_iter().chain(short).chain(ta_ui::seasonal::over(&driven.ctx, &shapes)) {
                println!("SWEEP {language} | {page:?}/{what} | {}x{} x{scale} | {wrong}", pixels.x, pixels.y);
            }
        }
        let Driven { app, .. } = driven;
        drop(app);
    }
    let _ = std::fs::remove_dir_all(&root);
}

fn copy(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (at, target) = (entry.path(), to.join(entry.file_name()));
        if at.is_dir() { copy(&at, &target) } else { std::fs::copy(&at, &target).map(|_| ()).unwrap() }
    }
}
