//! The words of the game's own loading screen, over the world from orbit the game draws
//! (`ta_render::orbit`): its name in the sky, built from its first letter to its last as the loading
//! goes ([`crate::lockup`]); the stage of loading along the foot over its rail, and a field note, as a
//! battle's screen has them ([`super::battle`]).

use std::time::Duration;

use egui::{Context, Rect, pos2, vec2};

use super::LoadingScreen;
use super::battle::{Page, Parts, Telling, shade};
use crate::lockup::{Light, Lockup, Rising};

/// The sky the name stands in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Where on the window the sun is (0..1 across and down), over the world's edge or under it.
    pub sun: (f32, f32),
    /// How much of its light is out (0..1).
    pub dawn: f32,
    /// How much of the name is built (0..1), and whether the title menu has it by now, on its way to
    /// its corner ([`Lockup::fly`]): then it is not drawn here.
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
        self.season(ctx, &parts.painter, screen);
        let (dark, _) = parts.part(0.0);
        dark.add(shade(Rect::from_min_max(pos2(screen.min.x, screen.max.y - screen.height() * 0.30), screen.max), vec2(0.0, 1.0), 0.78));
        self.foot(ctx, &page, &parts, telling, elapsed);

        // (The name last: over all of it.)
        if !sky.taken {
            let (painter, _) = parts.part(0.0);
            let (lockup, at) = Lockup::in_the_sky(ctx, screen);
            lockup.rise(&painter, at, &Rising { built: sky.built, time: parts.time as f32, still: parts.still, light: sky.light(screen) });
            if self.seasonal.is_some() {
                // (In season the name wears the season's hat, on its last letter, and keeps it on all
                // the way to the menu.)
                crate::seasonal::logo(&painter, lockup.hat(at));
            }
        }
        crate::motion::next_frame(ctx, Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loading::{HINT_SECONDS, LoadingKind};
    use egui::{Pos2, Shape};

    fn texts(ctx: &Context, size: egui::Vec2, time: f64, leaving: f32, taken: bool) -> Vec<(String, Rect)> {
        held_up(ctx, size, time, leaving, taken, 0.0)
    }

    fn held_up(ctx: &Context, size: egui::Vec2, time: f64, leaving: f32, taken: bool, driver: f64) -> Vec<(String, Rect)> {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
        let telling = Telling { status: "Starting TA Reborn", detail: "", come: 1.0, elapsed: time, leaving, tags: &[], hint: None, driver, brief: false };
        let sky = Sky { sun: (0.7, 0.6), dawn: 1.0, built: 1.0, taken };
        let mut out = ctx.run_ui(input, |ui| LoadingScreen::new(LoadingKind::Game).show_opening(ui.ctx(), &telling, &sky));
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

    /// The name, the stage and the note fit every window, none over another; the stage and the name are
    /// there from the first frame.
    #[test]
    fn the_openings_words_fit_every_window() {
        for size in [vec2(480.0, 300.0), vec2(940.0, 600.0), vec2(1280.0, 720.0), vec2(1600.0, 900.0), vec2(3440.0, 1440.0), vec2(1080.0, 1920.0)] {
            // (With a field note, and with the driver's, the longest there is.)
            for (time, driver) in [(2.0, 0.0), (HINT_SECONDS + 2.0, HINT_SECONDS + 2.0)] {
                let found = held_up(&context(), size, time, 0.0, false, driver);
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                assert!(found.len() >= 3, "{found:?}");
                for (k, (words, rect)) in found.iter().enumerate() {
                    assert!(screen.expand(1.0).contains_rect(*rect), "{words:?} at {rect:?} in {size:?}");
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
        let (name, stage) = ("TOTAL ANNIHILATION".to_string(), "Starting TA Reborn".to_string());
        assert!(said(0.0, false).contains(&name) && said(0.0, false).contains(&stage));
        assert_eq!(said(1.0, false), Vec::<String>::new());
        let left = said(0.2, true);
        assert!(!left.contains(&name) && left.contains(&stage), "{left:?}");
    }
}
