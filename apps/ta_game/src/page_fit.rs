//! Pages of the menus as tall as the screen leaves them: what a page's panel takes round its
//! content, and what stands at a column's foot, is measured as it is drawn and kept for the next
//! frame, which gives the rest its room (the frame a measure changes in is laid out again, unseen).

use egui::{Context, Id};

/// A page's room: how wide its content is, and how tall.
#[derive(Clone, Copy, Debug)]
pub struct PageFit {
    id: Id,
    pub width: f32,
    pub body: f32,
    chrome: f32,
}

impl PageFit {
    /// The page `id` on this screen, its content from `tall.0` to `tall.1` points high (a page
    /// taller than its window is shown smaller: `ta_ui::panel::page`).
    pub fn new(ctx: &Context, id: &str, tall: (f32, f32)) -> PageFit {
        PageFit::of(ctx, id, (ctx.content_rect().width() - 120.0).clamp(1100.0, 1400.0).floor(), tall)
    }

    /// The page or dialog `id`, `width` wide, a part of its content (`body`) from `tall.0` to
    /// `tall.1` points high as the rest of it leaves the screen.
    pub fn of(ctx: &Context, id: &str, width: f32, tall: (f32, f32)) -> PageFit {
        let id = Id::new(("page_fit", id));
        let chrome = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(130.0);
        PageFit { id, width, body: (ctx.content_rect().height() - 24.0 - chrome).clamp(tall.0, tall.1).floor(), chrome }
    }

    /// Once it is drawn: its panel is `panel` points high with `content` of its own in it.
    pub fn drawn(&self, ctx: &Context, panel: f32, content: f32) {
        self.settle(ctx, self.id, self.chrome, panel - content);
    }

    /// How tall the part `what` came out the last time (`first` before that).
    pub fn part(&self, ctx: &Context, what: &str, first: f32) -> f32 {
        ctx.data(|d| d.get_temp::<f32>(self.id.with(what))).unwrap_or(first)
    }

    /// The part `what` came out `tall` points high.
    pub fn measured(&self, ctx: &Context, what: &str, first: f32, tall: f32) {
        self.settle(ctx, self.id.with(what), self.part(ctx, what, first), tall);
    }

    fn settle(&self, ctx: &Context, id: Id, was: f32, tall: f32) {
        if tall >= 0.0 && (tall - was).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(id, tall));
            ctx.request_discard("a page's parts take the room they need");
        }
    }
}

/// Whether the window is so low that a tall page's panel takes a lower header ([`ta_ui::panel::Panel::low`]):
/// the less it is shown smaller to fit, the less its lettering blurs.
pub fn low(ctx: &Context) -> bool {
    ctx.content_rect().height() < 640.0
}

/// [`low`] for the pages that are all to be read or gone through (the story, the options), which take the lower header
/// on a full HD screen as well (720 points high): a line or two more of them in sight.
pub fn short(ctx: &Context) -> bool {
    ctx.content_rect().height() < 760.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The content takes what the panel leaves of the screen, from the frame after it is measured;
    /// a part is as tall as it came out the last time.
    #[test]
    fn a_page_takes_the_room_its_panel_leaves() {
        let ctx = Context::default();
        let raw = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
        let mut bodies = Vec::new();
        for _ in 0..3 {
            ctx.run_ui(raw(), |ui| {
                let ctx = ui.ctx().clone();
                let fit = PageFit::new(&ctx, "a page", (300.0, 760.0));
                fit.drawn(&ctx, fit.body + 150.0, fit.body);
                fit.measured(&ctx, "foot", 40.0, 90.0);
                fit.measured(&ctx, "gone", 40.0, 0.0);
                bodies.push((fit.width, fit.body, fit.part(&ctx, "foot", 40.0), fit.part(&ctx, "gone", 40.0)));
            })
            .drop_without_applying_deltas();
        }
        assert_eq!(*bodies.last().unwrap(), (1160.0, 546.0, 90.0, 0.0));
        let small = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0))), ..Default::default() };
        ctx.run_ui(small, |ui| assert_eq!(PageFit::new(ui.ctx(), "a page", (300.0, 760.0)).body, 300.0)).drop_without_applying_deltas();
    }
}
