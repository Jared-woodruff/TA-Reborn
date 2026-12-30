//! The look seen from a test: the steelwork, the materials and the widgets drawn on sheets of their own, without
//! a window, at any scale. For judging them, and for the pictures in the docs:
//! `TA_LOOK_OUT=<folder> cargo test -p ta_ui --lib specimen -- --ignored` (`TA_LOOK_SCALE=1.5` at that scale).

// (Said here as well for `ta-tools i18n`: its sample words are nobody's to translate.)
#![cfg(test)]

use egui::{Color32, ColorImage, Pos2, Rect, RichText, Ui, UiBuilder, pos2, vec2};

use crate::metal::{self, Slab};
use crate::panel::{self, Exit, Panel};
use crate::raster;
use crate::steel::{self, Lamp, Piece, Way, Works};
use crate::theme::{self, *};
use crate::widgets::{self, ActionButton, ListLook};

/// What `add` lays out on a page of `size` points at `scale` pixels a point, a few frames on (what fades in is there).
pub(crate) fn page(size: [f32; 2], scale: f32, add: impl FnMut(&mut Ui)) -> ColorImage { page_pointed(size, scale, None, add) }

/// [`page`] with the pointer at `pointer`.
fn page_pointed(size: [f32; 2], scale: f32, pointer: Option<Pos2>, add: impl FnMut(&mut Ui)) -> ColorImage {
    raster::page(vec2(size[0], size[1]), scale, pointer, add)
}

/// The great logo from none of it built to all of it, as `TA_LOOK_OUT` wants it (`TA_LOOK_SCALE` pixels a point).
#[test]
#[ignore = "writes a picture (TA_LOOK_OUT)"]
fn the_great_logo_being_rebuilt() {
    use crate::logo::{self, Built};
    const ACROSS: f32 = 560.0;
    let tall = logo::plate_height(ACROSS);
    for scale in scales() {
        let picture = page([1280.0, 4.0 * (tall + 36.0) + 20.0], scale, |ui| {
            let painter = ui.painter().clone();
            painter.add(crate::steel::wall(ui.ctx(), ui.max_rect(), crate::theme::BG));
            for (k, share) in [0.0, 0.12, 0.3, 0.5, 0.7, 0.88, 0.96, 1.0].into_iter().enumerate() {
                let plate = Rect::from_min_size(pos2(24.0 + (k % 2) as f32 * 636.0, 24.0 + (k / 2) as f32 * (tall + 36.0)), vec2(ACROSS, tall));
                let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                while !logo::great(&painter, plate, Built { share, time: Some(11.3 + 0.37 * k as f32) }, Color32::WHITE) {
                    assert!(std::time::Instant::now() < until, "its pictures never come");
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });
        save("logo", scale, &picture);
    }
}

/// The loading screen in windows of all shapes, as far as `TA_LOOK_COME` (0 to 1; 0.62) says, in the season `TA_LOOK_SEASON`
/// names; its first frame with `TA_LOOK_FIRST=1`.
#[test]
#[ignore = "writes pictures to TA_LOOK_OUT"]
fn the_loading_screen() {
    use crate::loading::{LoadingKind, LoadingScreen};
    let come = std::env::var("TA_LOOK_COME").ok().and_then(|word| word.parse().ok()).unwrap_or(0.62);
    let season = std::env::var("TA_LOOK_SEASON").ok().map(|word| match word.as_str() {
        "newyear" => ta_config::SeasonalTheme::NewYear,
        "halloween" => ta_config::SeasonalTheme::Halloween,
        _ => ta_config::SeasonalTheme::Christmas,
    });
    let sizes = [[1600.0, 900.0], [1280.0, 720.0], [1024.0, 768.0], [640.0, 480.0], [320.0, 240.0], [900.0, 1600.0], [2580.0, 1080.0], [1280.0, 800.0]];
    for scale in scales() {
        for (k, size) in sizes.into_iter().enumerate() {
            let mut screen = LoadingScreen::new(if k % 2 == 0 { LoadingKind::Game } else { LoadingKind::Benchmark });
            if let Some(seasonal_theme) = season { screen.set_seasonal(&ta_config::Launcher { seasonal_theme, ..Default::default() }, false); }
            let mut frame = 0;
            let picture = page(size, scale, |ui| {
                // (The logo's pictures are made meanwhile.)
                if frame > 0 { std::thread::sleep(std::time::Duration::from_millis(500)); }
                frame += 1;
                let time = if std::env::var("TA_LOOK_FIRST").is_ok() { 0.0 } else { ui.input(|i| i.time) };
                screen.show_leaving(ui.ctx(), "Loading units and textures", "Highland Rift", Some(come), time, 0.0);
            });
            save(&format!("loading_{}x{}", size[0], size[1]), scale, &picture);
        }
    }
}

/// The title menu's page in windows of all shapes: on the wall, and over a picture (`TA_LOOK_BEHIND=<file>`, else a grey
/// one); and the name in the sky it comes out of, `TA_LOOK_COME` of it built, and half way from there.
#[test]
#[ignore = "writes pictures to TA_LOOK_OUT"]
fn the_title() {
    use crate::logo::{self, Built};
    use crate::title::{self, Ground, Lamps, Layout, Light};
    let come: f32 = std::env::var("TA_LOOK_COME").ok().and_then(|word| word.parse().ok()).unwrap_or(1.0);
    let behind = std::env::var("TA_LOOK_BEHIND").ok().map(|path| image::open(path).expect("TA_LOOK_BEHIND").into_rgb8());
    let entries = [("SINGLE PLAYER", Lamps::None), ("CONTINUE", Lamps::Lit), ("EXTRAS", Lamps::None), ("MULTIPLAYER", Lamps::None), ("QUIT", Lamps::None), ("OPTIONS", Lamps::None)];
    let lessons = [("SKIRMISH", Lamps::None), ("CAMPAIGN", Lamps::None), ("CONQUEST", Lamps::None), ("SCENARIOS", Lamps::None), ("TUTORIAL", Lamps::Beacon), ("LOAD GAME", Lamps::None)];
    let sizes = [[1600.0, 900.0], [1280.0, 720.0], [1024.0, 768.0], [640.0, 480.0], [1080.0, 1920.0], [2580.0, 1080.0]];
    for scale in scales() {
        for size in sizes {
            for (what, ground) in [("wall", Ground::Wall), ("list", Ground::Wall), ("over", Ground::Picture), ("sky", Ground::Wall), ("way", Ground::Wall)] {
                let mut texture = None;
                let picture = page(size, scale, |ui| {
                    let (ctx, painter, screen) = (ui.ctx().clone(), ui.painter().clone(), ui.max_rect());
                    let layout = Layout::new(screen, ground);
                    let paint_behind = |painter: &egui::Painter, texture: &mut Option<egui::TextureHandle>| {
                        painter.rect_filled(screen, 0.0, Color32::from_gray(if what == "over" { 96 } else { 12 }));
                        if let Some(behind) = &behind {
                            let texture = texture.get_or_insert_with(|| {
                                let image = ColorImage::from_rgb([behind.width() as usize, behind.height() as usize], behind.as_raw());
                                ctx.load_texture("behind", image, egui::TextureOptions::LINEAR)
                            });
                            painter.image(texture.id(), screen, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                    };
                    let made_for = if ground == Ground::Wall { title::made_for(screen) } else { layout.plate.width() };
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                    while !logo::great_ready(&ctx, made_for) {
                        assert!(std::time::Instant::now() < until, "its pictures never come");
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    let built = Built { share: come, time: Some(12.3) };
                    if what == "sky" || what == "way" {
                        paint_behind(&painter, &mut texture);
                        let light = Light { sun: screen.lerp_inside(vec2(0.70, 0.60)), dawn: come };
                        let (since, night) = if what == "sky" { (0.0, 1.0) } else { (title::FLIGHT * 0.5, 0.5) };
                        title::skyborne(&painter, title::between(screen, layout.plate, since), made_for, built, light, night);
                        return;
                    }
                    if ground == Ground::Wall { title::wall(&painter, screen, 1.0); } else { paint_behind(&painter, &mut texture); title::shade(&painter, screen, &layout, 1.0); }
                    title::steelwork(&painter, screen, &layout);
                    logo::great(&painter, layout.plate, built, Color32::WHITE);
                    let list = if what == "list" { &lessons } else { &entries };
                    for (k, (label, lamps)) in list.iter().enumerate() { title::entry(ui, k, layout.entries[k], label, true, *lamps); }
                    if what == "list" {
                        title::back(ui, layout.foot, layout.scale);
                        title::say(ui, &painter, &layout, "SCENARIOS", "12 battles with a goal of their own · 3 done");
                    } else {
                        title::say(ui, &painter, &layout, "THE WAR FOR CORE PRIME", "Arm campaign, mission 4 of 25: The Pass at Darkrock");
                    }
                });
                save(&format!("title_{what}_{}x{}", size[0], size[1]), scale, &picture);
            }
        }
    }
}

fn save(name: &str, scale: f32, picture: &ColorImage) {
    let Ok(folder) = std::env::var("TA_LOOK_OUT") else { return };
    let bytes: Vec<u8> = picture.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    let path = std::path::Path::new(&folder).join(format!("{name}_{scale}.png"));
    image::save_buffer(&path, &bytes, picture.size[0] as u32, picture.size[1] as u32, image::ExtendedColorType::Rgb8).unwrap();
    println!("{}", path.display());
}

fn scales() -> Vec<f32> {
    std::env::var("TA_LOOK_SCALE").map_or(vec![1.0, 1.5, 2.0], |words| words.split(',').filter_map(|word| word.trim().parse().ok()).collect())
}

/// The steelwork by itself on the wall: every part of it, frames and buttons at each weight.
#[test]
#[ignore = "writes pictures to TA_LOOK_OUT"]
fn the_steelwork() {
    let glass = Color32::from_rgb(5, 11, 2);
    for scale in scales() {
        let picture = page([1280.0, 860.0], scale, |ui| {
            let (ctx, painter) = (ui.ctx().clone(), ui.painter().clone());
            painter.add(steel::wall(&ctx, ui.max_rect(), theme::BG));
            painter.add(steel::sign(&ctx, Rect::from_min_size(pos2(20.0, 560.0), vec2(280.0, 280.0)), true, 1.0));
            painter.add(steel::sign(&ctx, Rect::from_min_size(pos2(960.0, 560.0), vec2(280.0, 280.0)), false, 1.0));
            // The list of pages: buttons, each on a conduit of its own.
            let mut works = Works::new(&ctx, 1.0);
            for k in 0..5 {
                let y = 60.0 + 60.0 * k as f32;
                let x = 100.0 - 13.4 * k as f32;
                works.conduit(pos2(x, -10.0), pos2(x, y - 20.0));
                works.conduit(pos2(x + 20.0, y), pos2(136.0, y));
                works.put(Piece::BottomLeft, pos2(x, y));
                let button = Rect::from_min_size(pos2(136.0, y - 21.0), vec2(206.0, 42.0));
                let inside = works.glass_of(button);
                works.glass(inside, if k == 1 { Color32::from_rgb(28, 58, 16) } else { glass });
                if k == 1 { works.lamps(Rect::from_min_size(pos2(button.max.x - 42.0, y - 8.5), vec2(19.0, 17.0)), 3, 3.0, Lamp::Green); }
                works.put(Piece::SleeveH, pos2(133.0, y));
                works.button(button);
                works.ring(pos2(button.max.x, y), Way::Right);
            }
            painter.add(works.done());
            // Frames at each weight, dividers and lamps in them.
            let mut x = 420.0;
            for weight in [1.0, 0.86, 0.74, 0.62] {
                let mut works = Works::new(&ctx, weight);
                let frame = Rect::from_min_size(pos2(x, 30.0), vec2(190.0, 150.0));
                let path = steel::frame_path(frame, weight);
                works.glass(path, glass);
                works.divider(path.center().x, path.min.y, path.max.y);
                works.frame(frame);
                painter.add(works.done());
                x += 205.0;
            }
            let mut works = Works::new(&ctx, 1.0);
            let frame = Rect::from_min_size(pos2(420.0, 200.0), vec2(810.0, 130.0));
            let path = steel::frame_path(frame, 1.0);
            works.glass(path, glass);
            for k in 1..4 { works.divider(path.min.x + path.width() * k as f32 / 4.0, path.min.y, path.max.y); }
            works.frame(frame);
            for k in 0..4 { works.ring(pos2(460.0 + 20.0 * k as f32, frame.max.y - 10.0), Way::Down); }
            painter.add(works.done());
            // Buttons of every height, and wide ones.
            let mut y = 390.0;
            for height in [22.0, 26.0, 30.0, 34.0, 38.0, 46.0, 58.0] {
                let mut works = Works::new(&ctx, steel::button_weight(height));
                for (x, width) in [(420.0, 90.0), (530.0, 180.0), (730.0, 330.0)] {
                    let button = Rect::from_min_size(pos2(x, y), vec2(width, height));
                    let inside = works.glass_of(button);
                    works.glass(inside, glass);
                    works.button(button);
                }
                painter.add(works.done());
                y += height + 12.0;
            }
            // Plates, small frames, grips, lamps.
            let mut works = Works::new(&ctx, 0.74);
            for (k, (w, h)) in [(60.0, 24.0), (92.0, 30.0), (150.0, 36.0)].into_iter().enumerate() {
                let plate = Rect::from_min_size(pos2(1090.0, 390.0 + 44.0 * k as f32), vec2(w, h));
                works.plate(plate);
                works.lamps(Rect::from_min_size(pos2(plate.max.x - 26.0, plate.center().y - 6.0), vec2(16.0, 12.0)), 3, k as f32 + 1.0, if k == 0 { Lamp::Red } else { Lamp::Green });
            }
            for (k, (w, h)) in [(60.0, 24.0), (140.0, 30.0), (150.0, 64.0)].into_iter().enumerate() {
                let slim = Rect::from_min_size(pos2(1090.0, 530.0 + 40.0 * k as f32), vec2(w, h));
                works.glass(slim.shrink(3.0), glass);
                works.slim(slim);
            }
            works.conduit(pos2(1250.0, 380.0), pos2(1250.0, 640.0));
            works.grip(Rect::from_min_size(pos2(1240.0, 440.0), vec2(20.0, 90.0)));
            painter.add(works.done());
            let mut works = Works::new(&ctx, 1.0);
            works.plate(Rect::from_min_size(pos2(420.0, 790.0), vec2(320.0, 56.0)));
            works.plate(Rect::from_min_size(pos2(760.0, 740.0), vec2(470.0, 104.0)));
            works.lamps(Rect::from_min_size(pos2(420.0, 760.0), vec2(320.0, 14.0)), 40, 25.5, Lamp::Green);
            for (k, piece) in [Piece::Node, Piece::Keeper, Piece::Socket, Piece::Bolt, Piece::CollarH, Piece::SleeveV].into_iter().enumerate() { works.put(piece, pos2(1080.0 + 28.0 * k as f32, 700.0)); }
            painter.add(works.done());
        });
        save("steelwork", scale, &picture);
    }
}

/// The widgets, each in the states it has, on the wall.
#[test]
#[ignore = "writes pictures to TA_LOOK_OUT"]
fn the_widgets() {
    // What `add` lays out from `at`, `width` wide.
    fn put<R>(ui: &mut Ui, x: f32, y: f32, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
        let mut part = ui.new_child(UiBuilder::new().id_salt((x as i32, y as i32)).max_rect(Rect::from_min_size(pos2(x, y), vec2(width, 900.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        add(&mut part)
    }
    fn note(ui: &mut Ui, x: f32, y: f32, words: &str) {
        ui.painter().text(pos2(x, y), egui::Align2::LEFT_CENTER, words, strong(12.0), CREAM_DIM);
    }
    let (mut on, mut off, mut speed, mut level, mut three, mut volume) = (true, false, 1, 2, 0, 0.55f32);
    let (mut name, mut words) = ("Highland".to_string(), String::new());
    let (mut checked, mut unchecked) = (true, false);
    for scale in scales() {
        let picture = page_pointed([1440.0, 900.0], scale, Some(pos2(330.0, 118.0)), |ui| {
            let (ctx, painter) = (ui.ctx().clone(), ui.painter().clone());
            painter.add(steel::wall(&ctx, ui.max_rect(), theme::BG));
            let title = widgets::galley(ui, RichText::new("THE PARTS").font(display(44.0)));
            metal::embossed(&painter, pos2(54.0, 26.0), title, CREAM_BRIGHT);
            painter.text(pos2(260.0, 52.0), egui::Align2::LEFT_CENTER, "Steel, glass, worn plate and light. No gold, no glow without a reason, no round corner.", strong(14.5), CREAM);
            // Buttons.
            put(ui, 54.0, 98.0, 170.0, |ui| ui.add(ActionButton::secondary("AT REST").size(166.0, 40.0)));
            put(ui, 240.0, 98.0, 170.0, |ui| ui.add(ActionButton::secondary("POINTED AT").size(166.0, 40.0)));
            let pressed = Rect::from_min_size(pos2(426.0, 98.0), vec2(166.0, 40.0));
            painter.add(metal::slab(&ctx, pressed, Slab::Plain, 1.0, true));
            let words_down = widgets::galley(ui, RichText::new("PRESSED").font(strong(15.5)));
            metal::slab_text(&painter, pressed.center(), words_down, ON_LIVE, true);
            put(ui, 612.0, 98.0, 170.0, |ui| ui.add(ActionButton::secondary("KEYBOARD").size(166.0, 40.0)).request_focus());
            put(ui, 798.0, 98.0, 170.0, |ui| ui.add_enabled(false, ActionButton::secondary("NOT NOW").size(166.0, 40.0)));
            note(ui, 54.0, 154.0, "Buttons");
            put(ui, 54.0, 172.0, 240.0, |ui| ui.horizontal(|ui| {
                ui.add(ActionButton::primary("SAVE").height(30.0));
                ui.add(ActionButton::danger("REMOVE").height(30.0));
                ui.add(ActionButton::secondary("OPEN FOLDER").height(26.0));
            }));
            put(ui, 380.0, 168.0, 260.0, |ui| widgets::play_button(ui, widgets::PlayState::Ready, vec2(250.0, 52.0)));
            put(ui, 660.0, 168.0, 260.0, |ui| ui.horizontal(|ui| {
                for glyph in [widgets::Glyph::Close, widgets::Glyph::Undo, widgets::Glyph::Folder] { widgets::icon_button(ui, glyph, true); }
                widgets::mark_button(ui, widgets::Glyph::Close, 24.0, "Leave it");
                panel::back_button(ui, "BACK");
            }));
            // Switches, choices, sliders.
            put(ui, 54.0, 238.0, 460.0, |ui| ui.horizontal(|ui| {
                widgets::toggle(ui, &mut on);
                widgets::toggle(ui, &mut off);
                widgets::segmented(ui, &mut speed, &[(0, "SLOW"), (1, "NORMAL"), (2, "FAST")]);
            }));
            put(ui, 54.0, 276.0, 470.0, |ui| widgets::segmented_fill(ui, &mut level, &[(0, "LOW"), (1, "MEDIUM"), (2, "HIGH"), (3, "ULTRA")]));
            put(ui, 560.0, 238.0, 400.0, |ui| widgets::value_slider(ui, egui::Slider::new(&mut volume, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)), 56.0));
            put(ui, 560.0, 276.0, 400.0, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(330.0, 20.0), egui::Sense::hover());
                crate::progress::paint(ui, rect, Some(0.4), true);
            });
            put(ui, 560.0, 304.0, 400.0, |ui| {
                for (high, share) in [(12.0, Some(0.7)), (8.0, Some(0.35)), (5.0, None)] {
                    let (rect, _) = ui.allocate_exact_size(vec2(330.0, high), egui::Sense::hover());
                    crate::progress::paint(ui, rect, share, true);
                }
            });
            note(ui, 54.0, 318.0, "Switches: a light for each setting they have");
            // Fields.
            put(ui, 54.0, 344.0, 280.0, |ui| widgets::field(ui, egui::TextEdit::singleline(&mut name).desired_width(280.0).margin(egui::Margin::symmetric(10, 6)).min_size(vec2(0.0, 32.0))));
            put(ui, 354.0, 344.0, 280.0, |ui| egui::ComboBox::from_id_salt("list").width(270.0).selected_text("Reborn AI, Hard").show_list(ui, |ui| ui.label("One")));
            put(ui, 654.0, 344.0, 300.0, |ui| widgets::search_field(ui, &mut words, "Search maps", 290.0, None));
            note(ui, 54.0, 392.0, "Field, list and search");
            put(ui, 54.0, 410.0, 900.0, |ui| ui.horizontal(|ui| {
                widgets::check_box(ui, &mut checked);
                widgets::check_box(ui, &mut unchecked);
                for mark in [widgets::Mark::Ok, widgets::Mark::Absent, widgets::Mark::Error] { widgets::status_mark(ui, mark); }
                widgets::pill(ui, "READY", GREEN);
                widgets::pill(ui, "2 PROBLEMS", RED);
                widgets::chip(ui, "WATER", true);
                widgets::chip(ui, "METAL", false);
                widgets::tag(ui, "FOR CORE", CREAM);
                widgets::tag(ui, "MISSING", RED);
                panel::keycap(ui, "Ctrl");
                panel::keycap(ui, "K");
                widgets::key_binding(ui, "Ctrl+Shift+R", None, 130.0, 180.0);
                widgets::key_binding(ui, "F", Some(""), 130.0, 180.0);
            }));
            // Pages.
            put(ui, 54.0, 456.0, 206.0, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                widgets::nav_item(ui, "PLAY", None, true);
                widgets::nav_item(ui, "MODS", Some(("3".into(), WARN)), false);
                widgets::nav_item(ui, "BARRIEREFREIHEIT", None, false);
                widgets::nav_item_counted(ui, "GRAPHICS", Some(("4".into(), "4 changed".into())), false, 34.0);
                widgets::nav_item_counted(ui, "ACCESSIBILITY", Some(("12".into(), "12 changed".into())), true, 34.0);
            });
            put(ui, 276.0, 456.0, 46.0, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, icon) in [widgets::NavIcon::Play, widgets::NavIcon::Mods, widgets::NavIcon::Settings, widgets::NavIcon::Profile].into_iter().enumerate() {
                    widgets::nav_icon_item(ui, icon, "PLAY", (k == 1).then(|| ("3".into(), WARN)), k == 0, 46.0, None);
                }
            });
            // A card with a list in it, that scrolls.
            put(ui, 340.0, 460.0, 290.0, |ui| widgets::card(ui, |ui| {
                widgets::card_title(ui, "MAPS");
                panel::well(ui, |ui| {
                    let area = egui::ScrollArea::vertical().max_height(140.0).auto_shrink([false, true]);
                    crate::scroll::show(ui, area, crate::scroll::Behind::Plate, |ui| {
                        for (k, map) in ["Coast To Coast", "The Great Void", "Highland Rift", "Metal Heck", "Red River", "Shore to Shore", "Two Continents"].into_iter().enumerate() {
                            panel::list_row(ui, k == 2, k != 4, RichText::new(map), Some(RichText::new("16 × 16")));
                        }
                    });
                });
            }));
            put(ui, 340.0, 706.0, 290.0, |ui| widgets::card_accent(ui, Some(LIVE), |ui| {
                widgets::card_title(ui, "NO PROBLEMS FOUND");
                ui.label("Its 214 files are all there, and every unit in it can be built.");
            }));
            // A question, and a menu.
            put(ui, 652.0, 456.0, 330.0, |ui| Panel::new("REMOVE SHIP HULLS?").width(270.0).exit(Exit::Close).show(ui, |ui| {
                ui.label(RichText::new("Its folder goes to the Recycle Bin. Two saved games were played with it: they stay, and ask for it when you load them.").font(body(15.0)));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.add(ActionButton::danger("REMOVE").size(124.0, 38.0));
                    ui.add(ActionButton::primary("KEEP IT").size(124.0, 38.0));
                });
            }));
            put(ui, 652.0, 744.0, 330.0, |ui| widgets::segmented_fill(ui, &mut three, &[(0, "ARM"), (1, "CORE")]));
            put(ui, 652.0, 786.0, 340.0, |ui| panel::hero_button(ui, "START BATTLE", vec2(320.0, 54.0), true));
            // Letters.
            let screen = Rect::from_min_size(pos2(1024.0, 60.0), vec2(390.0, 520.0));
            painter.add(metal::screen(&ctx, screen, 6.5, PANEL, &[]));
            put(ui, 1056.0, 84.0, 330.0, |ui| {
                let title = widgets::galley(ui, RichText::new("BATTLE STATIONS").font(display(40.0)));
                metal::embossed_galley(ui, title, CREAM_BRIGHT);
                ui.label(RichText::new("Titles: Sofia Sans Extra Condensed, in worn cream metal").font(body(13.0)).color(STEEL));
                ui.add_space(8.0);
                let title = widgets::galley(ui, RichText::new("THE GREAT VOID").font(display(27.0)));
                metal::embossed_galley(ui, title, CREAM_BRIGHT);
                ui.label(RichText::new("THE GREAT VOID").font(strong(21.0)).color(CREAM));
                ui.label(RichText::new("Names and buttons: the same, painted").font(body(13.0)).color(STEEL));
                ui.add_space(8.0);
                ui.label(RichText::new("A metal world with four ways in and one way out.").font(body(15.5)).color(TEXT));
                ui.label(RichText::new("Sentences: Sofia Sans Semi Condensed, 1,024 × 1,024").font(body(13.0)).color(STEEL));
                ui.label(widgets::caption("WIND 0-3,000 · TIDE 20"));
                ui.label(RichText::new("186    124    66%    253 h").font(value(18.0)).color(TEXT_BRIGHT));
                ui.add_space(6.0);
                panel::setting(ui, "UNIT LIMIT", Some("How many units each player may have at once."), |ui| { ui.label("1,000"); });
                panel::switch_row(ui, "FIRE AT WILL", "Units shoot at what they see.", &mut on);
                panel::section(ui, "SOUND");
                panel::rule(ui);
            });
        });
        save("widgets", scale, &picture);
    }
}
