//! The words of the game's own loading screen, over the world from orbit the game draws
//! (`ta_render::orbit`): its name in the sky, on its plate, rebuilt from its first letter to its last as
//! the loading goes ([`crate::logo`]); the stage of loading along the foot over its rail, and a field
//! note, as a battle's screen has them ([`super::battle`]).

use std::time::Duration;

use egui::{Color32, Context, Id, Rect, pos2, vec2};

use super::LoadingScreen;
use super::battle::{Page, Parts, Telling, shade};
use crate::logo::{self, Built};
use crate::motion::smooth;
use crate::title::{self, Light};
use crate::widgets;

/// The sky the name stands in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Where on the window the sun is (0..1 across and down), over the world's edge or under it.
    pub sun: (f32, f32),
    /// How much of its light is out (0..1).
    pub dawn: f32,
    /// How much of the name is built (0..1), and whether the title menu has it by now, on its way to
    /// its place there ([`title::between`]): then it is not drawn here.
    pub built: f32,
    pub taken: bool,
}

impl Sky {
    /// The light the name stands in, over a window of `screen` (points).
    pub fn light(&self, screen: Rect) -> Light {
        Light { sun: screen.lerp_inside(vec2(self.sun.0, self.sun.1)), dawn: self.dawn.clamp(0.0, 1.0) }
    }
}

impl LoadingScreen {
    /// The game's own loading screen over the picture the caller has drawn over the whole window.
    /// Like [`Self::show_battle`] it only paints, and asks for the next frame.
    pub fn show_opening(&self, ctx: &Context, telling: &Telling, sky: &Sky) {
        let screen = ctx.viewport_rect();
        if !screen.is_finite() || !screen.is_positive() {
            return;
        }
        let elapsed = if telling.elapsed.is_finite() { telling.elapsed.max(0.0) } else { 0.0 };
        let page = Page::new(screen);
        let parts = Parts::new(ctx, &page, elapsed, telling.leaving);
        // (Out here there is no weather.)
        self.season(ctx, &parts.painter, None);
        let (dark, _) = parts.part(0.0);
        dark.add(shade(Rect::from_min_max(pos2(screen.min.x, screen.max.y - screen.height() * 0.30), screen.max), vec2(0.0, 1.0), 0.78));
        self.foot(ctx, &page, &parts, telling, elapsed);

        // (The name last: over all of it.)
        if !sky.taken {
            self.name(ctx, &parts, screen, sky, elapsed);
        }
        crate::motion::next_frame(ctx, Duration::from_millis(16));
    }

    /// The name on its plate in the sky, built so far, and the light of what is being built round it: in the pictures it
    /// has on the title too. It comes up out of the night once they are made.
    fn name(&self, ctx: &Context, parts: &Parts, screen: Rect, sky: &Sky, elapsed: f64) {
        let (plate, made_for) = (title::in_the_sky(screen), title::made_for(screen));
        if !plate.is_positive() || !logo::great_ready(ctx, made_for) { return; }
        let since = ctx.data_mut(|d| {
            let since = d.get_temp_mut_or_insert_with(Id::new("ta_ui::loading::opening::name"), || elapsed);
            // (A clock gone back: a new screen on this context.)
            *since = since.min(elapsed);
            (elapsed - *since) as f32
        });
        let (mut painter, _) = parts.part(0.0);
        painter.multiply_opacity(if parts.still { 1.0 } else { smooth(since / COMES_UP) });
        let built = if parts.still { Built::STANDS } else { Built { share: sky.built.clamp(0.0, 1.0), time: Some(parts.time.rem_euclid(3_600.0) as f32) } };
        let light = (built.share * std::f32::consts::PI).sin() * 30.0;
        if light >= 1.0 {
            let at = pos2(egui::lerp(plate.x_range(), logo::front(built.share)), plate.center().y);
            widgets::soft_glow(&painter, at, 0.0, plate.width() * 0.44, Color32::from_rgba_unmultiplied(84, 255, 92, light as u8));
        }
        title::skyborne(&painter, plate, made_for, built, sky.light(screen), 1.0);
        if self.seasonal.is_some() {
            // (In season it wears the season's dress, and keeps it on all the way to the menu.)
            crate::seasonal::logo_great(&painter, plate, made_for, built.share);
        }
    }
}

/// How long the name takes to come up out of the night once its pictures are made (seconds).
const COMES_UP: f32 = 0.45;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loading::{HINT_SECONDS, LoadingKind};
    use egui::{Pos2, Shape};

    fn texts(ctx: &Context, size: egui::Vec2, time: f64, leaving: f32, taken: bool) -> Vec<(String, Rect)> {
        held_up(ctx, size, time, leaving, taken, 0.0)
    }

    fn held_up(ctx: &Context, size: egui::Vec2, time: f64, leaving: f32, taken: bool, driver: f64) -> Vec<(String, Rect)> {
        let mut out = shown(ctx, size, time, leaving, driver, Sky { sun: (0.7, 0.6), dawn: 1.0, built: 1.0, taken });
        out.textures_delta.clear();
        let mut found: Vec<(String, Rect)> = Vec::new();
        for clipped in out.shapes {
            if let Shape::Text(text) = clipped.shape && text.opacity_factor > 0.02 {
                let rect = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                let words = text.galley.text().to_owned();
                match found.iter_mut().find(|(w, _)| *w == words) {
                    Some((_, r)) => *r = r.union(rect),
                    None => found.push((words, rect)),
                }
            }
        }
        found
    }

    fn shown(ctx: &Context, size: egui::Vec2, time: f64, leaving: f32, driver: f64, sky: Sky) -> egui::FullOutput {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
        let telling = Telling { status: "Starting TA Reborn", detail: "", come: 1.0, elapsed: time, leaving, tags: &[], hint: None, driver, brief: false };
        ctx.run_ui(input, |ui| LoadingScreen::new(LoadingKind::Game).show_opening(ui.ctx(), &telling, &sky))
    }

    /// Whether any of the name that stands is drawn, and any of what is still to come of it: two seconds after its
    /// pictures were made.
    fn name(leaving: f32, still: bool, sky: Sky) -> [bool; 2] {
        let (ctx, size) = (context(), vec2(1600.0, 900.0));
        crate::motion::set_reduced(&ctx, still);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !logo::great_ready(&ctx, title::made_for(Rect::from_min_size(Pos2::ZERO, size))) {
            assert!(std::time::Instant::now() < until, "its pictures never come");
            std::thread::sleep(Duration::from_millis(5));
        }
        for time in [3.0, 5.0] {
            let mut out = shown(&ctx, size, time, leaving, 0.0, sky);
            out.textures_delta.clear();
            if time == 5.0 { return logo::drawn(&ctx, &out.shapes); }
        }
        unreachable!()
    }

    fn context() -> Context {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        ctx
    }

    /// A start the graphics driver takes long over says so: with the second note, every other one from then
    /// on, to the end of one begun; and with reduced motion, where the notes do not change, all the same.
    #[test]
    fn a_start_the_driver_holds_up_says_why() {
        let size = vec2(1280.0, 720.0);
        let says = |still: bool, time: f64, driver: f64| {
            let ctx = context();
            crate::motion::set_reduced(&ctx, still);
            held_up(&ctx, size, time, 0.0, false, driver).iter().any(|(words, _)| words == crate::loading::battle::DRIVER)
        };
        assert!(!says(false, 3.0, 3.0), "most starts are over by then");
        assert!(says(false, HINT_SECONDS + 1.0, HINT_SECONDS + 1.0));
        assert!(says(false, HINT_SECONDS + 5.0, HINT_SECONDS + 1.0), "a note begun is read to its end");
        assert!(!says(false, HINT_SECONDS + 1.0, HINT_SECONDS - 1.0), "it had done by then");
        assert!(!says(false, 2.0 * HINT_SECONDS + 1.0, 2.0 * HINT_SECONDS + 1.0), "a field note between");
        assert!(says(false, 3.0 * HINT_SECONDS + 1.0, 3.0 * HINT_SECONDS + 1.0));
        assert!(!says(true, 3.0, 3.0) && says(true, HINT_SECONDS + 1.0, HINT_SECONDS + 1.0));
    }

    /// Where the driver keeps nothing of it, no quicker start is promised.
    #[test]
    fn where_every_start_is_long_it_says_so() {
        let ctx = context();
        let mut screen = LoadingScreen::new(LoadingKind::Game);
        screen.set_long_starts(true);
        let time = HINT_SECONDS + 1.0;
        let telling = Telling { status: "Preparing graphics", detail: "", come: 0.5, elapsed: time, leaving: 0.0, tags: &[], hint: None, driver: time, brief: false };
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), time: Some(time), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| screen.show_opening(ui.ctx(), &telling, &Sky { sun: (0.5, 0.5), dawn: 1.0, built: 1.0, taken: false }));
        out.textures_delta.clear();
        let says = |words: &str| out.shapes.iter().any(|c| matches!(&c.shape, Shape::Text(text) if text.galley.text() == words));
        assert!(says(crate::loading::battle::DRIVER_EVERY_TIME) && !says(crate::loading::battle::DRIVER));
    }

    /// A loading that is mostly over before a note could be read shows none, unless it takes longer.
    #[test]
    fn a_brief_loading_has_no_note_to_flash_by() {
        let notes = |brief: bool, time: f64| {
            let ctx = context();
            let screen = LoadingScreen::new(LoadingKind::Game);
            let telling = Telling { status: "Preparing command centre", detail: "", come: 0.5, elapsed: time, leaving: 0.0, tags: &[], hint: None, driver: 0.0, brief };
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| screen.show_opening(ui.ctx(), &telling, &Sky { sun: (0.5, 0.5), dawn: 1.0, built: 1.0, taken: false }));
            out.textures_delta.clear();
            out.shapes.iter().any(|c| matches!(&c.shape, Shape::Text(text) if text.galley.text() == "FIELD NOTES" && text.opacity_factor > 0.0))
        };
        assert!(notes(false, 0.9) && !notes(true, 0.9));
        assert!(notes(true, 2.0), "it takes longer than it mostly does");
    }

    /// The stage and the note fit every window, neither over the other nor over the name's plate; the stage is there
    /// from the first frame.
    #[test]
    fn the_openings_words_fit_every_window() {
        for size in [vec2(480.0, 300.0), vec2(940.0, 600.0), vec2(1280.0, 720.0), vec2(1600.0, 900.0), vec2(3440.0, 1440.0), vec2(1080.0, 1920.0)] {
            // (With a field note, and with the driver's, the longest there is.)
            for (time, driver) in [(2.0, 0.0), (HINT_SECONDS + 2.0, HINT_SECONDS + 2.0)] {
                let found = held_up(&context(), size, time, 0.0, false, driver);
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                // (No note in the smallest: not the room for it.)
                assert!(found.len() >= if size.y < 400.0 { 1 } else { 2 }, "{found:?}");
                let plate = title::in_the_sky(screen);
                for (k, (words, rect)) in found.iter().enumerate() {
                    assert!(screen.expand(1.0).contains_rect(*rect), "{words:?} at {rect:?} in {size:?}");
                    assert!(!rect.shrink(4.0).intersects(plate), "{words:?} at {rect:?} over the name at {plate:?} in {size:?}");
                    for (others, other) in &found[k + 1..] {
                        assert!(!rect.shrink(4.0).intersects(other.shrink(4.0)), "{words:?} at {rect:?} over {others:?} at {other:?} in {size:?}");
                    }
                }
            }
        }
    }

    /// Going, the words go and the name with them; the name is not here at all once the menu has it.
    #[test]
    fn the_name_goes_with_the_words_or_to_the_title_menu() {
        let said = |leaving: f32, taken: bool| texts(&context(), vec2(1600.0, 900.0), 3.0, leaving, taken).into_iter().map(|(w, _)| w).collect::<Vec<_>>();
        let stage = "Starting TA Reborn".to_string();
        assert!(said(0.0, false).contains(&stage) && said(0.2, true).contains(&stage));
        assert_eq!(said(1.0, false), Vec::<String>::new());
        let sky = |taken: bool| Sky { sun: (0.7, 0.6), dawn: 1.0, built: 1.0, taken };
        assert_eq!(name(0.0, false, sky(false)), [true, false]);
        assert_eq!(name(0.2, false, sky(true)), [false; 2], "the menu has it");
    }

    /// It is built as the loading goes: what is still to come of it beside what stands, and none of that left once it is
    /// built, or held still from the first.
    #[test]
    fn the_name_is_built_as_the_loading_goes() {
        let sky = |built: f32| Sky { sun: (0.7, 0.6), dawn: 0.4, built, taken: false };
        assert_eq!(name(0.0, false, sky(0.5)), [true, true]);
        assert_eq!(name(0.0, false, sky(1.0)), [true, false]);
        assert_eq!(name(0.0, true, sky(0.2)), [true, false]);
    }

    /// In season it wears the season's dress, as far as it is built, and the bar under it has something of it too; space has
    /// no weather, and nothing hangs over the words.
    #[test]
    fn the_name_wears_the_seasons_dress() {
        use crate::seasonal::{Cut, dressed, hangs, idle, of_a_season, over};
        let themes = crate::seasonal::tests::THEMES.map(Some).into_iter().chain([None]);
        for theme in themes {
            for size in [vec2(940.0, 600.0), vec2(1280.0, 720.0), vec2(1920.0, 1080.0), vec2(1080.0, 1920.0)] {
                let ctx = context();
                let settings = ta_config::Launcher { seasonal_effects: theme.is_some(), seasonal_theme: theme.unwrap_or_default(), ..Default::default() };
                let screen = LoadingScreen::new(LoadingKind::Game).with_seasonal(&settings, false);
                let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                let shown = |time: f64, built: f32| {
                    let telling = Telling { status: "Starting TA Reborn", detail: "", come: 1.0, elapsed: time, leaving: 0.0, tags: &[], hint: None, driver: 0.0, brief: false };
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| screen.show_opening(ui.ctx(), &telling, &Sky { sun: (0.7, 0.6), dawn: 1.0, built, taken: false }));
                    out.textures_delta.clear();
                    out.shapes
                };
                // (Its dress is asked for by the first frame that has the name itself.)
                let named = || logo::great_ready(&ctx, title::made_for(Rect::from_min_size(Pos2::ZERO, size)));
                while { let there = named(); shown(3.0, 1.0); !(there && idle(&ctx)) } {
                    assert!(std::time::Instant::now() < until, "its pictures never come");
                    std::thread::sleep(Duration::from_millis(5));
                }
                // (The name has come up by the third frame, and its dress with it.)
                shown(3.0, 1.0);
                shown(4.0, 1.0);
                let there = shown(5.0, 1.0);
                assert_eq!(dressed(&ctx, &there), if theme.is_some() { vec![Cut::Great] } else { Vec::new() }, "{theme:?} at {size:?}");
                assert_eq!(!hangs(&ctx, &there).is_empty(), theme.is_some(), "{theme:?} at {size:?}");
                assert_eq!(over(&ctx, &there), Vec::<String>::new(), "{theme:?} at {size:?}");
                for part in there.iter().filter(|clipped| of_a_season(&ctx, &clipped.shape)) {
                    let at = part.shape.visual_bounding_rect();
                    assert!(at.min.y > 0.8 * size.y, "{theme:?} at {size:?}: something in the sky at {at:?}");
                }
                assert!(dressed(&ctx, &shown(6.0, 0.0)).is_empty(), "{theme:?}: dressed before it is there");
            }
        }
    }
}
