//! No picture goes along with the pointer: moved about over one, it leaves it where it is, and as large. (Pictures that
//! leaned after it on every page were in the way of whoever looked at them.)

use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui::epaint::{Mesh, TextureId};
use egui::{Event, FullOutput, Pos2, Rect, Shape, pos2, vec2};
use ta_config::profiles::{MatchContext, MatchCounters, MatchMode};

use super::driven::{Driven, on_its_own};
use super::profiles::ProfileTab;
use super::rest::record;
use super::{LauncherApp, ModsTab, Page};

/// A picture as it is drawn: which one, the part of it, and where.
pub(crate) type Drawn = (TextureId, Rect, Rect);

fn drawn(shape: &Shape, found: &mut Vec<Drawn>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| drawn(shape, found)),
        Shape::Mesh(mesh) if mesh.texture_id != TextureId::default() && !mesh.is_empty() => found.push((mesh.texture_id, of(mesh, |v| v.uv), of(mesh, |v| v.pos))),
        Shape::Rect(rect) => found.extend(rect.brush.as_ref().map(|brush| (brush.fill_texture_id, brush.uv, rect.rect))),
        _ => {}
    }
}

fn of(mesh: &Mesh, place: impl Fn(&egui::epaint::Vertex) -> Pos2) -> Rect {
    Rect::from_points(&mesh.vertices.iter().map(place).collect::<Vec<_>>())
}

/// The pictures of a frame.
pub(crate) fn pictures(output: &FullOutput) -> Vec<Drawn> {
    let mut found = Vec::new();
    output.shapes.iter().for_each(|clipped| drawn(&clipped.shape, &mut found));
    found
}

fn apart(a: Rect, b: Rect) -> f32 {
    (a.min - b.min).abs().max_elem().max((a.max - b.max).abs().max_elem())
}

/// The pointer at `at`, and then so many tenths of a second.
fn rests_at(launcher: &mut Driven, at: Pos2, tenths: usize) -> Vec<Drawn> {
    launcher.frame(vec![Event::PointerMoved(at)]);
    let mut last = Vec::new();
    for _ in 0..tenths {
        launcher.time += 0.1;
        last = pictures(&launcher.frame(Vec::new()));
    }
    last
}

#[test]
fn no_picture_follows_the_pointer() {
    on_its_own("app::stands::no_picture_follows_the_pointer", all_stand);
}

fn all_stand() {
    let (mut launcher, store, made) = Driven::new("pictures_stand", &["First", "Second"], vec2(1600.0, 900.0));
    // Mods with pictures of their own, and battles behind the commander.
    for at in 0..6 {
        let folder = launcher.root.join("mods").join(format!("mod-{at}"));
        std::fs::create_dir_all(folder.join("media")).unwrap();
        image::RgbImage::from_fn(640, 400, |x, y| image::Rgb([x as u8, y as u8, 40 * at])).save(folder.join("media/banner.png")).unwrap();
        std::fs::write(folder.join("mod.toml"), format!("id = \"mod-{at}\"\nname = \"Mod {at}\"\n\n[media]\nbanner = \"media/banner.png\"\n")).unwrap();
        if at < 3 { launcher.app.config.mods.enabled.push(format!("mod-{at}")); }
    }
    for at in 0..12 {
        store.award_match(&made[0].id, &format!("battle-{at}"), &MatchCounters { kills: 400, played_seconds: 900 + at, finished: true, won: true, ..Default::default() },
            &MatchContext { mode: MatchMode::Skirmish, map: format!("Field {at:02}"), ..Default::default() }).unwrap();
    }
    launcher.with_a_game();
    launcher.app.config.gameplay.reduced_motion = false;
    launcher.app.refresh_mods();
    launcher.app.profiles.refresh();
    let battles = &mut launcher.app.battles;
    (battles.save, battles.older_saves) = (Some(record("saves/autosave.tasav", "Metal Heck — 3 players", 1)), vec![record("saves/older.tasav", "Coast To Coast — 2 players", 30)]);
    (battles.replay, battles.older_replays) = (Some(record("replays/a.tarep", "Metal Heck — 3 players", 2)), vec![record("replays/b.tarep", "Gods of War — 4 players", 50)]);
    let pages: [(&str, fn(&mut LauncherApp)); 12] = [
        ("play", |app| app.open_page(Page::Play)),
        ("the mods", |app| app.open_page(Page::Mods)),
        ("the mods' rows", |app| app.mod_library.view = crate::mod_library::View::List),
        ("the load order", |app| app.mods_tab = ModsTab::LoadOrder),
        ("the maps", |app| app.open_page(Page::Maps)),
        ("the skins", |app| app.open_page(Page::Skins)),
        ("the profile", |app| app.profiles.show_page(ProfileTab::Overview)),
        ("the medals", |app| app.profiles.show_page(ProfileTab::Achievements)),
        ("the campaigns", |app| app.profiles.show_page(ProfileTab::Campaign)),
        ("the battles", |app| app.profiles.show_page(ProfileTab::History)),
        ("the benchmark", |app| app.open_page(Page::Benchmark)),
        ("about", |app| app.open_page(Page::About)),
    ];
    let (mut wrong, mut seen) = (Vec::new(), 0);
    for (page, show) in pages {
        show(&mut launcher.app);
        launcher.settle();
        launcher.until(|launcher| launcher.read() && (launcher.app.page != Page::Profile || launcher.app.profile_read()));
        // (Its pictures are read behind it, by the real clock.)
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(900) {
            launcher.frame(Vec::new());
            std::thread::sleep(Duration::from_millis(10));
        }
        let window = Rect::from_min_size(Pos2::ZERO, launcher.pixels);
        let controls: Vec<(String, Rect)> = launcher.spoken.iter()
            .filter(|control| control.layer.is_some() && !matches!(control.role, Role::Label | Role::Window | Role::GenericContainer | Role::ScrollView))
            .map(|control| (control.name.clone(), control.seen.intersect(window))).filter(|(_, seen)| seen.width() > 60.0 && seen.height() > 48.0).collect();
        for (name, at) in controls {
            // (Within its corners, where the buttons over it are not.)
            let [a, b] = [(0.12, 0.2), (0.62, 0.55)].map(|(x, y)| pos2(at.min.x + at.width() * x, at.min.y + at.height() * y));
            let before = rests_at(&mut launcher, a, 14);
            let after = rests_at(&mut launcher, b, 6);
            for (picture, part, place) in &before {
                // (Not the steel they are framed in, the pointer itself, nor the logo that is built and taken apart
                // whoever looks; and what has gone since has not moved.)
                let called = launcher.ctx.tex_manager().read().meta(*picture).map(|meta| meta.name.clone()).unwrap_or_default();
                let still_there = after.iter().filter(|(other, _, at)| other == picture && (at.center() - place.center()).length() < 60.0);
                let shift = still_there.map(|(_, uv, at)| (apart(*uv, *part), apart(*at, *place))).min_by(|a, b| (a.0 * 500.0 + a.1).total_cmp(&(b.0 * 500.0 + b.1)));
                let Some((within, over)) = shift.filter(|_| !["steelwork", "pointer-", "yard"].iter().any(|own| called.starts_with(own))) else { continue };
                seen += 1;
                // (The great screen's drifts by itself, too slowly to be seen to.)
                if within > 0.004 || over > 0.6 {
                    wrong.push(format!("{page}, over {name:?}: {called:?}, {:?}, by {within} of it and {over} points", place.size()));
                }
            }
        }
        launcher.frame(vec![Event::PointerGone]);
    }
    assert!(wrong.is_empty(), "{} of {seen}: {wrong:#?}", wrong.len());
    assert!(seen > 500, "it looked at pictures: {seen}");
    launcher.done();
}
