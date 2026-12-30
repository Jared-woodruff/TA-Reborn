//! The launcher in season ([`ta_ui::seasonal`]): the hall is dressed on every page, and nothing of that is in anybody's way.

use super::driven::Driven;
use super::rest::record;
use super::{PAGES, Page};
use egui::accesskit::Role;
use egui::{Rect, Vec2, vec2};
use ta_config::SeasonalTheme;

/// The windows a page is looked at in: their pixels, and the interface's scale.
const WINDOWS: [(Vec2, f32); 8] = [
    (vec2(940.0, 600.0), 1.0), (vec2(1010.0, 640.0), 1.0), (vec2(1120.0, 720.0), 1.0), (vec2(1120.0, 720.0), 1.5), (vec2(1280.0, 800.0), 1.0), (vec2(1600.0, 900.0), 1.0), (vec2(1600.0, 900.0), 2.0),
    (vec2(2560.0, 1440.0), 1.0),
];

/// What there is on the page: every control, by its name, its place, and what of it is in sight; from the top down (they are
/// told in no order of their own).
fn controls(driven: &Driven) -> Vec<(Role, String, Rect, Rect)> {
    let mut there: Vec<_> = driven.spoken.iter().filter(|control| control.role != Role::Label && control.layer.is_some()).map(|control| (control.role, control.name.clone(), control.rect, control.seen)).collect();
    there.sort_by(|a, b| a.2.min.y.total_cmp(&b.2.min.y).then(a.2.min.x.total_cmp(&b.2.min.x)).then_with(|| a.1.cmp(&b.1)).then(a.2.max.y.total_cmp(&b.2.max.y)).then(a.2.max.x.total_cmp(&b.2.max.x)));
    there
}

/// On every page, in windows of all sizes: a season moves nothing; what hangs is there, over no word and behind none, and lies
/// on a control's upper edge at the most.
fn is_in_nobodys_way(season: SeasonalTheme) {
    use ta_config::profiles::{MatchContext, MatchCounters, MatchMode};
    let (mut driven, store, made) = Driven::new(&format!("dressed_{season:?}"), &["Commander Alder", "Kestrel"], vec2(1120.0, 720.0));
    for (at, map) in ["Metal Heck", "Coast To Coast", "Sapphire Reach"].into_iter().enumerate() {
        store.award_match(&made[0].id, &format!("battle-{at}"), &MatchCounters { kills: 260 + at as u64, units_built: 80, played_seconds: 1500, finished: true, won: at % 2 == 0, ..Default::default() },
            &MatchContext { mode: MatchMode::Skirmish, map: map.into(), ..Default::default() }).unwrap();
    }
    driven.with_a_game();
    driven.app.profiles.refresh();
    driven.app.battles.save = Some(record("saves/autosave.tasav", "Metal Heck — 3 players", 1));
    driven.app.battles.replay = Some(record("replays/a.tarep", "Metal Heck — 3 players", 2));
    let mut wrong = Vec::new();
    for page in PAGES {
        driven.app.config.launcher.seasonal_effects = false;
        driven.app.open_page(page);
        driven.settle();
        driven.until(|driven| driven.read() && !driven.app.maps.busy() && (page != Page::Profile || driven.app.profile_read()));
        for (pixels, scale) in WINDOWS {
            (driven.pixels, driven.app.config.gameplay.ui_scale) = (pixels, scale);
            let at = format!("{page:?} at {}x{} x{scale}", pixels.x, pixels.y);
            let mut looked = 0;
            let (bare, shapes) = loop {
                driven.app.config.launcher.seasonal_effects = false;
                for _ in 0..3 { driven.settle(); }
                let bare = controls(&driven);
                let shapes = driven.frame(Vec::new()).shapes;
                assert!(ta_ui::seasonal::hangs(&driven.ctx, &shapes).is_empty(), "out of season");
                driven.dress(season);
                driven.settle();
                let shapes = driven.frame(Vec::new()).shapes;
                // (The settings say on their own page which season is on.)
                let dressed = controls(&driven);
                if page == Page::Settings || dressed == bare { break (bare, shapes); }
                looked += 1;
                // (A page still being read in moves them too, in its own time: a season would every time.)
                if looked == 8 {
                    let moved = bare.iter().find(|control| !dressed.contains(control)).or_else(|| dressed.iter().find(|control| !bare.contains(control)));
                    wrong.push(format!("{at}: a season moves its controls, {} of them and {} dressed: {moved:?}", bare.len(), dressed.len()));
                    break (bare, shapes);
                }
            };
            let hung = ta_ui::seasonal::hangs(&driven.ctx, &shapes);
            // (The smallest windows have no wall: the pages' own frames alone.)
            let few = pixels.x / scale < 1000.0 || pixels.y / scale < 640.0;
            if hung.len() < if few { 0 } else { 14 } { wrong.push(format!("{at}: only {} parts hang", hung.len())); }
            wrong.extend(ta_ui::seasonal::over(&driven.ctx, &shapes).into_iter().map(|what| format!("{at}: {what}")));
            // (The Arm's sign hangs in the middle of its wreath, and makes room for the year's board.)
            let signs = ta_ui::hall::signs_up(&driven.ctx);
            for (part, place) in &hung {
                let right = match *part {
                    "wreath" => signs.iter().any(|sign| place.shrink(0.1 * place.width()).contains_rect(*sign)),
                    "board" => !signs.iter().any(|sign| sign.intersects(*place)),
                    _ => true,
                };
                if !right { wrong.push(format!("{at}: the {part} at {place:?}, the signs at {signs:?}")); }
            }
            // (PLAY wears something of the season on every page.)
            let play: Vec<_> = bare.iter().filter(|(role, name, rect, seen)| *role == Role::Button && name == "Play · GAME DATA VERIFIED" && rect == seen).collect();
            for (_, _, rect, _) in &play {
                if !few && !hung.iter().any(|(_, part)| part.intersects(rect.with_max_y(rect.min.y + 6.0).shrink2(vec2(8.0, 0.0)))) { wrong.push(format!("{at}: PLAY at {rect:?} is bare")); }
            }
            if !few && play.is_empty() { wrong.push(format!("{at}: no PLAY")); }
            for (role, name, rect, seen) in &bare {
                if !matches!(role, Role::Button | Role::Tab | Role::RadioButton | Role::CheckBox | Role::Switch | Role::TextInput | Role::ComboBox | Role::Slider) { continue; }
                let below = rect.with_min_y(rect.min.y + (0.36 * rect.height()).min(13.0)).shrink2(vec2(rect.width().min(36.0) * 0.5, 0.0)).intersect(*seen);
                if let Some((part, place)) = hung.iter().find(|(_, part)| { let both = part.intersect(below); both.width() > 1.0 && both.height() > 1.0 }) { wrong.push(format!("{at}: {part} at {place:?} over the control {name:?} at {rect:?}")); }
            }
        }
        (driven.pixels, driven.app.config.gameplay.ui_scale) = (vec2(1120.0, 720.0), 1.0);
    }
    wrong.dedup();
    assert!(wrong.is_empty(), "{season:?}: {wrong:#?}");
    driven.done();
}

#[test]
fn christmas_is_in_nobodys_way() { is_in_nobodys_way(SeasonalTheme::Christmas); }

#[test]
fn new_year_is_in_nobodys_way() { is_in_nobodys_way(SeasonalTheme::NewYear); }

#[test]
fn halloween_is_in_nobodys_way() { is_in_nobodys_way(SeasonalTheme::Halloween); }
