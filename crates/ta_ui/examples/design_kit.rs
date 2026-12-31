//! The pictures the design system (`design/`) is made of, painted by the interface itself: each part of the steelwork by
//! itself and on nothing, at the four pixels a point it was rendered at; the wall and the hall; the logo, whole, flat and
//! as it is rebuilt. `python tools/design/build.py` runs this and makes its files of them:
//!
//!     cargo run --release -p ta_ui --example design_kit -- <folder> [part of a name...]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Painter, Rect, Ui, pos2, vec2};
use ta_ui::logo::{self, Built};
use ta_ui::steel::{self, Lamp, Piece, Way, Works};
use ta_ui::{hall, raster, title};

/// The pixels a point the steelwork was rendered at.
const FINE: f32 = 4.0;

/// How long the logo takes to be rebuilt in its film, how long it stands then, and the pictures a second.
const BUILDING: f32 = 2.8;
const STANDING: f32 = 1.7;
const PICTURES: f32 = 60.0;

struct Kit {
    out: PathBuf,
    only: Vec<String>,
}

impl Kit {
    fn wants(&self, name: &str) -> bool {
        self.only.is_empty() || self.only.iter().any(|part| name.contains(part.as_str()))
    }

    /// `add` on a page of `size` points at `scale`, on nothing, as the picture `name`.
    fn part(&self, name: &str, size: [f32; 2], scale: f32, add: impl FnMut(&mut Ui)) {
        if self.wants(name) {
            save(&self.out.join(format!("{name}.png")), &raster::page_over(Color32::TRANSPARENT, size.into(), scale, None, add));
        }
    }

    /// The steelwork that `put` puts up, of the full weight.
    fn steel(&self, name: &str, size: [f32; 2], put: impl Fn(&mut Works)) {
        self.part(name, size, FINE, |ui| {
            let mut works = Works::new(ui.ctx(), 1.0);
            put(&mut works);
            ui.painter().add(works.done());
        });
    }

    /// `add` over a whole page, nothing seen through it, as a photograph (`name.png`: `build.py` makes JPEGs of them).
    fn ground(&self, name: &str, size: [f32; 2], scale: f32, add: impl FnMut(&mut Ui)) {
        if self.wants(name) {
            save(&self.out.join(format!("{name}.png")), &raster::page(size.into(), scale, None, add));
        }
    }
}

/// Writes `picture` as a PNG, its colours no longer multiplied by their cover. (Light that covers nothing covers as much
/// as it is bright.)
fn save(path: &Path, picture: &ColorImage) {
    let bytes: Vec<u8> = picture.pixels.iter().flat_map(|p| {
        let [r, g, b, a] = p.to_array();
        let cover = a.max(r).max(g).max(b);
        let whole = |v: u8| if cover == 0 { 0 } else { ((u32::from(v) * 255 + u32::from(cover) / 2) / u32::from(cover)) as u8 };
        [whole(r), whole(g), whole(b), cover]
    }).collect();
    let [w, h] = picture.size.map(|side| side as u32);
    image::save_buffer(path, &bytes, w, h, image::ExtendedColorType::Rgba8).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    println!("{} ({w} × {h})", path.display());
}

/// The great logo on `plate`, once its pictures are made.
fn logo_on(painter: &Painter, plate: Rect, built: Built) {
    let until = Instant::now() + Duration::from_secs(120);
    while !logo::great(painter, plate, built, Color32::WHITE) {
        assert!(Instant::now() < until, "the logo's pictures never come");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// How much of the logo is built `at` seconds into its film: slowly begun, slowly ended.
fn built_at(at: f32) -> Built {
    let t = (at / BUILDING).clamp(0.0, 1.0);
    Built { share: t * t * (3.0 - 2.0 * t), time: Some(4.0 + at) }
}

fn main() {
    let mut words = std::env::args().skip(1);
    let out = PathBuf::from(words.next().expect("design_kit <folder> [part of a name...]"));
    std::fs::create_dir_all(&out).expect("the folder");
    let kit = Kit { out, only: words.collect() };

    // The frame: its conduits' middles 22 points from the picture's upper left, 32 from its lower right (the shadow), two
    // lengths of conduit along each side between its fittings: a side cut from it meets itself.
    let path = Rect::from_min_size(pos2(22.0, 22.0), vec2(490.0, 490.0));
    kit.steel("frame", [544.0; 2], |works| works.frame(path.expand(steel::reach(1.0))));
    // A divider between two bays, level and upright, a collar at each end: from 34 to 394 two lengths of its bar, which
    // meet themselves.
    kit.steel("divider-h", [424.0, 32.0], |works| works.divider_across(12.0, 10.0, 410.0));
    kit.steel("divider-v", [32.0, 424.0], |works| works.divider(12.0, 10.0, 410.0));
    // A button 180 by 48, its corner 6 in; the keeper that sits in the middle of its ends is by itself.
    kit.steel("button", [202.0, 72.0], |works| {
        for (piece, x, y) in [(Piece::ButtonTopLeft, 6.0, 6.0), (Piece::ButtonTopRight, 186.0, 6.0), (Piece::ButtonBottomLeft, 6.0, 54.0), (Piece::ButtonBottomRight, 186.0, 54.0)] { works.put(piece, pos2(x, y)); }
    });
    // A small frame 92 by 52.
    kit.steel("slim", [112.0, 74.0], |works| {
        for (piece, x, y) in [(Piece::SlimTopLeft, 6.0, 6.0), (Piece::SlimTopRight, 98.0, 6.0), (Piece::SlimBottomLeft, 6.0, 58.0), (Piece::SlimBottomRight, 98.0, 58.0)] { works.put(piece, pos2(x, y)); }
    });
    kit.steel("plate", [340.0, 72.0], |works| works.plate(Rect::from_min_size(pos2(6.0, 6.0), vec2(320.0, 56.0))));
    kit.steel("conduit-h", [440.0, 26.0], |works| works.conduit(pos2(0.0, 8.0), pos2(440.0, 8.0)));
    kit.steel("conduit-v", [26.0, 440.0], |works| works.conduit(pos2(8.0, 0.0), pos2(8.0, 440.0)));
    kit.steel("grip-v", [34.0, 120.0], |works| works.grip(Rect::from_min_size(pos2(2.0, 6.0), vec2(20.0, 100.0))));
    kit.steel("ring-right", [48.0, 40.0], |works| works.ring(pos2(4.0, 13.0), Way::Right));
    kit.steel("ring-left", [48.0, 40.0], |works| works.ring(pos2(36.0, 13.0), Way::Left));
    kit.steel("ring-down", [36.0, 72.0], |works| works.ring(pos2(12.0, 4.0), Way::Down));
    for (name, piece, size, at) in [
        ("joint", Piece::Node, [32.0, 32.0], [10.0, 10.0]),
        ("socket", Piece::Socket, [40.0, 40.0], [17.0, 17.0]),
        ("bolt", Piece::Bolt, [22.0, 22.0], [10.0, 10.0]),
        ("keeper", Piece::Keeper, [26.0, 28.0], [10.0, 11.0]),
        ("collar-h", Piece::CollarH, [26.0, 26.0], [8.0, 8.0]),
        ("collar-v", Piece::CollarV, [26.0, 27.0], [8.0, 8.0]),
        ("sleeve-h", Piece::SleeveH, [30.0, 30.0], [9.0, 9.0]),
        ("sleeve-v", Piece::SleeveV, [30.0, 31.0], [9.0, 9.0]),
        ("corner-tl", Piece::TopLeft, [52.0, 52.0], [21.0, 21.0]),
        ("corner-tr", Piece::TopRight, [52.0, 52.0], [21.0, 21.0]),
        ("corner-bl", Piece::BottomLeft, [52.0, 52.0], [21.0, 21.0]),
        ("corner-br", Piece::BottomRight, [52.0, 52.0], [21.0, 21.0]),
    ] {
        kit.steel(name, size, |works| works.put(piece, at.into()));
    }
    // Lamps: three in a row alight and out, and a rail of lights.
    let row = Rect::from_min_size(pos2(8.0, 8.0), vec2(19.0, 17.0));
    for (name, light, lit) in [("lamps-green", Lamp::Green, 3.0), ("lamps-amber", Lamp::Amber, 3.0), ("lamps-red", Lamp::Red, 3.0), ("lamps-out", Lamp::Green, 0.0)] {
        kit.steel(name, [35.0, 33.0], |works| works.lamps(row, 3, lit, light));
    }

    // What everything hangs on: the wall by itself, and the hall it is seen in, with both sides' signs and without.
    let hung = |ui: &Ui, signs: f32| title::wall(ui.painter(), ui.max_rect(), signs);
    kit.ground("hall", [1920.0, 1080.0], 2.0, |ui| hung(ui, 0.0));
    kit.ground("hall-signs", [1920.0, 1080.0], 2.0, |ui| hung(ui, 1.0));
    kit.ground("hall-upright", [1080.0, 1920.0], 2.0, |ui| hall::paint(ui.painter(), ui.max_rect(), &hall::Stands::default(), &[]));

    // The logo: as it stands, on nothing and in the hall; its flat cut for headers and other small places.
    let tall = logo::plate_height(1860.0);
    kit.part("logo", [2048.0, tall + 60.0], 1.0, |ui| logo_on(ui.painter(), Rect::from_min_size(pos2(6.0, 10.0), vec2(1860.0, tall)), Built::STANDS));
    kit.part("logo-flat", [258.0, 110.0], 4.0, |ui| logo::flat(ui.painter(), pos2(6.0, 6.0), 246.0, Color32::WHITE));
    let plate = |ui: &Ui, across: f32| Rect::from_center_size(ui.max_rect().center(), vec2(across, logo::plate_height(across)));
    kit.ground("logo-hall", [1920.0, 1080.0], 2.0, |ui| {
        hung(ui, 1.0);
        logo_on(ui.painter(), plate(ui, 1010.0), Built::STANDS);
    });

    // Its film: rebuilt by the nanolathe, on nothing and in the hall. (Every picture stands by itself: its clock is its number.)
    for (name, in_the_hall) in [("film", false), ("film-hall", true)] {
        if !kit.wants(name) { continue; }
        let folder = kit.out.join(name);
        std::fs::create_dir_all(&folder).expect("the film's folder");
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        let mut textures = raster::Textures::default();
        for picture in 0..((BUILDING + STANDING) * PICTURES) as usize {
            let at = picture as f32 / PICTURES;
            let size = vec2(1920.0, 1080.0);
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(f64::from(at)), max_texture_side: Some(16384), ..Default::default() };
            let output = ctx.run_ui(raw, |ui| {
                if in_the_hall { hung(ui, 1.0); }
                logo_on(ui.painter(), plate(ui, 1010.0), built_at(at));
            });
            textures.take(output.textures_delta);
            let shapes = ctx.tessellate(output.shapes, 1.0);
            let drawn = raster::draw([1920, 1080], 1.0, &shapes, &mut textures, if in_the_hall { Color32::BLACK } else { Color32::TRANSPARENT });
            save(&folder.join(format!("f_{picture:04}.png")), &drawn);
        }
    }
}
