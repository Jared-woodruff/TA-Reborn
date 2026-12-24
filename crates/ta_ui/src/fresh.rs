//! What has only just come up takes no click. A question in the place of the button that asks it
//! (RESTORE DEFAULTS, RESIGN), a dialog over the page, a list whose rows turn into others: the second
//! click of a double click was meant for what stood there before, and so was a key still held down.
//! Taken, it answered a question nobody had read: every key of the player's own gone, a battle
//! given up.

use egui::response::Flags;
use egui::{Context, Event, Id, Key, Response};

/// How long it takes none, in seconds: as far apart as two clicks are one double click to Windows, as
/// it comes (egui, which goes by 0.3 s, would call the second of them a click of its own).
pub const FRESH: f64 = 0.5;

/// What is drawn under an id, for as long as every frame draws it.
#[derive(Clone, Copy)]
struct Up {
    pass: u64,
    since: f64,
    /// A button of the mouse went down on the screen while it was fresh, and is down still: the
    /// click it makes is as early, however late it is let go of.
    pressed: bool,
}

/// What the caller draws as `id`: whether it comes up with this pass, whether it is fresh, and since when
/// it has been up.
fn up(ctx: &Context, id: Id) -> (bool, bool, f64) {
    let (now, down) = ctx.input(|i| (i.time, i.pointer.any_down() || i.pointer.any_released()));
    let pass = ctx.cumulative_pass_nr();
    let key = id.with("ta_ui::fresh");
    ctx.data_mut(|d| {
        let last = d.get_temp::<Up>(key).filter(|up| up.pass + 1 >= pass);
        let since = last.map_or(now, |up| up.since);
        let fresh = now - since < FRESH || (down && last.is_some_and(|up| up.pressed));
        d.insert_temp(key, Up { pass, since, pressed: fresh && down });
        (last.is_none(), fresh, since)
    })
}

/// Whether what the caller draws as `id` has only just come up, less than [`FRESH`] ago. Asked in every
/// frame that draws it: what a frame has left out comes up anew.
pub fn just_up(ctx: &Context, id: Id) -> bool {
    up(ctx, id).1
}

/// Whether what the caller draws as `id` has only just come up in a `place` that was there before it: rows
/// that have turned into others under the pointer, not the page they came with.
pub fn turned(ctx: &Context, place: Id, id: Id) -> bool {
    let ((_, _, before), (_, fresh, since)) = (up(ctx, place), up(ctx, id));
    fresh && since > before
}

/// Whether what the caller draws as `id` comes up with this frame, the last not having drawn it: a page
/// come back to, whose questions are asked anew. (Asked once a frame.)
pub fn anew(ctx: &Context, id: Id) -> bool {
    up(ctx, id).0
}

/// `response`, the control's that answers what has come up, without a click that was not meant for it: one
/// while that is `fresh` ([`just_up`]), or by Enter or Space held down since before.
pub fn answer(mut response: Response, fresh: bool) -> Response {
    let held = |event: &Event| matches!(event, Event::Key { key: Key::Enter | Key::Space, pressed: true, repeat: true, .. });
    if fresh || (response.clicked() && response.ctx.input(|i| i.events.iter().any(held))) {
        response.flags.remove(Flags::CLICKED | Flags::FAKE_PRIMARY_CLICKED);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::ActionButton;
    use egui::{Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    /// A page with a button that asks and, in its place, the answer: what is on it, and how often
    /// each was taken.
    struct Page {
        ctx: Context,
        asked: bool,
        answered: usize,
        at: Pos2,
    }

    impl Page {
        fn new() -> Page {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            let mut page = Page { ctx, asked: false, answered: 0, at: Pos2::ZERO };
            page.frame(0.0, Vec::new());
            page
        }

        fn frame(&mut self, time: f64, events: Vec<Event>) {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), time: Some(time), events, ..Default::default() };
            let ctx = self.ctx.clone();
            ctx.run_ui(input, |ui| {
                let button = if self.asked {
                    let fresh = just_up(ui.ctx(), Id::new("question"));
                    ui.add(ActionButton::danger("REALLY RESIGN?").size(180.0, 32.0).answers(fresh))
                } else {
                    ui.add(ActionButton::secondary("RESIGN").size(180.0, 32.0))
                };
                self.at = button.rect.center();
                if button.clicked() {
                    self.answered += self.asked as usize;
                    self.asked = !self.asked;
                }
            })
            .drop_without_applying_deltas();
        }

        /// The mouse's button down at `down`, up again at `up`.
        fn click(&mut self, down: f64, up: f64) {
            let button = |pressed| Event::PointerButton { pos: self.at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let (press, release) = (button(true), button(false));
            self.frame(down, vec![Event::PointerMoved(self.at), press]);
            self.frame(up, vec![release]);
            self.frame(up + 0.02, Vec::new());
        }
    }

    /// Two clicks up to half a second apart ask, and no more: the second goes for nothing even where
    /// it is let go of after that. One made once the question has been up for half a second answers it.
    #[test]
    fn a_double_click_asks_and_does_not_answer() {
        for (press, release) in [(0.2, 0.25), (0.45, 0.5), (0.4, 0.9)] {
            let mut page = Page::new();
            page.click(1.0, 1.1);
            assert!(page.asked, "the first click asks");
            page.click(1.1 + press, 1.1 + release);
            assert_eq!((page.asked, page.answered), (true, 0), "the second, {press} s after it, answers nothing and leaves the question up");
            page.click(1.1 + release + 0.6, 1.1 + release + 0.7);
            assert_eq!((page.asked, page.answered), (false, 1), "one meant for it is taken");
        }
    }

    /// A question that has gone and is asked again is as fresh as the first time.
    #[test]
    fn a_question_asked_again_is_fresh_again() {
        let mut page = Page::new();
        page.click(1.0, 1.1);
        page.click(3.0, 3.1);
        assert_eq!(page.answered, 1);
        page.click(5.0, 5.1);
        page.click(5.25, 5.3);
        assert_eq!((page.asked, page.answered), (true, 1));
    }

    /// Rows that turn into others are fresh for a moment; not as the page they are on comes up.
    #[test]
    fn rows_that_turn_into_others_are_fresh() {
        let ctx = Context::default();
        let turned_at = |time: f64, row: Option<&str>| {
            let mut fresh = false;
            ctx.run_ui(RawInput { time: Some(time), ..Default::default() }, |ui| {
                if let Some(row) = row {
                    fresh = turned(ui.ctx(), Id::new("page"), Id::new(row));
                }
            })
            .drop_without_applying_deltas();
            fresh
        };
        assert!(![1.0, 1.1].map(|time| turned_at(time, Some("first"))).contains(&true), "the page comes up with it");
        assert_eq!([1.2, 1.4, 1.8].map(|time| turned_at(time, Some("second"))), [true, true, false], "it turns, and stays");
        assert_eq!([1.9, 2.5].map(|time| turned_at(time, Some("first"))), [true, false], "and back");
        turned_at(3.0, None);
        assert!(!turned_at(3.1, Some("first")), "the page come back to");
    }

    /// With the keys: Enter held down on the button asks, and answers nothing however long it is held;
    /// let go of and pressed again, it does.
    #[test]
    fn enter_held_down_answers_nothing() {
        let mut page = Page::new();
        let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        page.frame(1.0, vec![key(Key::Tab, true)]);
        page.frame(1.1, vec![key(Key::Tab, false)]);
        // (egui tells a press that goes on by the key's being down already.)
        for step in 0..30 {
            page.frame(1.2 + step as f64 * 0.05, vec![key(Key::Enter, true)]);
        }
        assert_eq!((page.asked, page.answered), (true, 0));
        page.frame(2.8, vec![key(Key::Enter, false)]);
        page.frame(2.9, vec![key(Key::Enter, true)]);
        assert_eq!((page.asked, page.answered), (false, 1));
    }

    /// What a frame has not drawn comes up anew in the next that does, and only then.
    #[test]
    fn what_was_not_drawn_comes_up_anew() {
        let ctx = Context::default();
        let frame = |time: f64, drawn: bool| {
            let mut out = None;
            ctx.run_ui(RawInput { time: Some(time), ..Default::default() }, |ui| out = drawn.then(|| (anew(ui.ctx(), Id::new("page")), just_up(ui.ctx(), Id::new("question"))))).drop_without_applying_deltas();
            out
        };
        assert_eq!(frame(1.0, true), Some((true, true)));
        assert_eq!(frame(1.4, true), Some((false, true)));
        assert_eq!(frame(1.6, true), Some((false, false)));
        assert_eq!(frame(1.7, false), None);
        assert_eq!(frame(1.8, true), Some((true, true)));
    }
}
