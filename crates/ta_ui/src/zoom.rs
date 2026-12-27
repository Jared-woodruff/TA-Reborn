//! The interface's scale changing under a page that is up: the pointer stays where it is
//! ([`keep_pointer`]), and the page is where it belongs from the first frame ([`settle`]). It changes
//! by INTERFACE SCALE alone ([`settings_only`]).

use egui::{Context, Event, Id, RawInput, Ui, pos2};
use std::sync::Arc;

/// Takes egui's own zoom keys (Ctrl with +, - or 0) from `ctx`: its scale is INTERFACE SCALE's, set
/// anew each frame, and a step of theirs showed for a frame before it was put back, everything on the
/// screen jumping. (For the theme, as it is installed.)
pub(crate) fn settings_only(ctx: &Context) {
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
}

/// Has `ctx` lay the first frame of a new scale out twice, and show the second. What is up is placed by
/// what it measured the frame before, in the old scale's points: for that one frame a page stood off
/// the middle, cut by the window's edge, its veil short of the sides. (For the theme, as it is
/// installed; once for a context.)
pub(crate) fn settle(ctx: &Context) {
    let id = Id::new("ta_ui::zoom::settle");
    let zoom = ctx.zoom_factor();
    if ctx.data_mut(|d| d.get_temp::<f32>(id).is_some()) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id, zoom));
    ctx.on_begin_pass(
        "ta_ui::zoom::settle",
        Arc::new(move |ui: &mut Ui| {
            let ctx = ui.ctx();
            let zoom = ctx.zoom_factor();
            if ctx.data(|d| d.get_temp::<f32>(id)) != Some(zoom) {
                ctx.data_mut(|d| d.insert_temp(id, zoom));
                ctx.request_discard("the interface is laid out in its new scale before it is shown");
            }
        }),
    );
}

// (egui keeps the pointer where it was in the old scale's points until the mouse next moves, and so
// does its window's half, egui-winit, which says where a button was pressed: letting go of INTERFACE
// SCALE lit up a row the pointer was not on, and a click before the next move went to it.)

/// Puts the pointer's place in `raw` right after a change of `ctx`'s zoom. Each host calls it with
/// its window's input for a frame, before adding events of its own (they are in the new scale's
/// points already) and before egui reads it.
pub fn keep_pointer(ctx: &Context, raw: &mut RawInput) {
    let id = Id::new("ta_ui::zoom::pointer");
    let zoom = ctx.zoom_factor();
    // The zoom whose points the window's half last gave the pointer's place in (it goes on with
    // that place until the mouse moves), and the one egui was last told of it in.
    let Some((given, told)) = ctx.data(|d| d.get_temp::<(f32, f32)>(id)) else {
        ctx.data_mut(|d| d.insert_temp(id, (zoom, zoom)));
        return;
    };
    if given == zoom && told == zoom {
        return;
    }
    let moved = raw.events.iter().position(|event| matches!(event, Event::PointerMoved(_) | Event::PointerGone));
    let stale = moved.unwrap_or(raw.events.len());
    for event in &mut raw.events[..stale] {
        if let Event::PointerButton { pos, .. } = event {
            *pos = pos2(pos.x * given / zoom, pos.y * given / zoom);
        }
    }
    if told != zoom && moved.is_none() && let Some(at) = ctx.input(|i| i.pointer.latest_pos()) {
        raw.events.insert(0, Event::PointerMoved(pos2(at.x * told / zoom, at.y * told / zoom)));
    }
    ctx.data_mut(|d| d.insert_temp(id, (if moved.is_some() { zoom } else { given }, zoom)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::Panel;
    use egui::{Modifiers, PointerButton, Pos2, Rect, vec2};

    /// Ctrl with +, = , - or 0 leaves the scale as the settings have it, with either way of installing
    /// the theme (the launcher's, the game's), and the keys reach the interface.
    #[test]
    fn the_keyboard_does_not_change_the_scale() {
        use egui::Key;
        // (egui's own way, for the record.)
        let theirs = Context::default();
        let plus = Event::Key { key: Key::Plus, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL | Modifiers::COMMAND };
        for events in [vec![plus], Vec::new()] {
            theirs.run_ui(RawInput { events, ..Default::default() }, |_| {}).drop_without_applying_deltas();
        }
        assert!(theirs.zoom_factor() > 1.0, "egui no longer does this: `settings_only` may go");
        for install in [crate::theme::install, crate::theme::install_compact] {
            let ctx = Context::default();
            install(&ctx);
            ctx.set_zoom_factor(1.25);
            let frame = |events: Vec<Event>| {
                let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), events, ..Default::default() };
                ctx.run_ui(raw, |_| {}).drop_without_applying_deltas();
            };
            frame(Vec::new());
            for key in [Key::Plus, Key::Equals, Key::Minus, Key::Num0] {
                frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL | Modifiers::COMMAND }]);
                assert!(ctx.input(|i| i.key_pressed(key)), "{key:?} is the interface's to read");
                frame(Vec::new());
                assert_eq!(ctx.zoom_factor(), 1.25, "after Ctrl and {key:?}");
            }
        }
    }

    /// A page up as the scale changes is painted where it stays from the first frame in the new one, its
    /// veil over the whole window.
    #[test]
    fn a_page_is_in_its_place_in_the_new_scales_first_frame() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        // (Not interface text: kept out of the languages' template.)
        let title = String::from("A PAGE");
        let window = vec2(1280.0, 720.0);
        let time = std::cell::Cell::new(1.0);
        // Everything a frame paints, in the window's pixels.
        let frame = || {
            time.set(time.get() + 1.0 / 60.0);
            let raw = RawInput { time: Some(time.get()), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, window / ctx.zoom_factor())), ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| {
                crate::panel::modal(ui.ctx(), "page", Panel::new(&title).width(600.0), true, |ui| ui.allocate_space(vec2(600.0, 300.0)));
            });
            output.textures_delta.clear();
            let zoom = ctx.zoom_factor();
            output.shapes.iter().map(|s| s.shape.visual_bounding_rect().intersect(s.clip_rect) * zoom).collect::<Vec<Rect>>()
        };
        for zoom in [1.0, 2.0, 0.75, 1.6] {
            ctx.set_zoom_factor(zoom);
            let first = frame();
            let settled = (0..8).map(|_| frame()).last().unwrap();
            assert_eq!(ctx.zoom_factor(), zoom);
            assert_eq!(first.len(), settled.len(), "at {zoom}");
            // (Not the first of all: a page new to the screen is laid out unseen.)
            for (first, settled) in first.iter().zip(&settled).filter(|(_, r)| zoom != 1.0 && r.is_positive()) {
                assert!((first.min - settled.min).length() < 1.5 && (first.max - settled.max).length() < 1.5, "at {zoom}: painted at {first:?}, then at {settled:?}");
            }
        }
    }

    /// The scale doubled with the mouse still: the pointer is at the same place of the window, in the new
    /// scale's points, and a click before it moves goes there; from its next move on its places are taken
    /// as they come.
    #[test]
    fn the_pointer_stays_where_it_is_as_the_scale_changes() {
        let ctx = Context::default();
        let frame = |events: Vec<Event>| {
            let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0) / ctx.zoom_factor())), events, ..Default::default() };
            keep_pointer(&ctx, &mut raw);
            let mut pressed = None;
            ctx.run_ui(raw, |ui| {
                pressed = ui.input(|i| i.events.iter().find_map(|e| if let Event::PointerButton { pos, .. } = e { Some(*pos) } else { None }));
            })
            .drop_without_applying_deltas();
            (ctx.input(|i| i.pointer.latest_pos()), pressed)
        };
        let button = |pos| Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };
        frame(Vec::new());
        assert_eq!(frame(vec![Event::PointerMoved(pos2(400.0, 300.0))]).0, Some(pos2(400.0, 300.0)));
        ctx.set_zoom_factor(2.0);
        frame(Vec::new());
        assert_eq!(frame(Vec::new()).0, Some(pos2(200.0, 150.0)), "the same place of the window");
        assert_eq!(frame(Vec::new()).0, Some(pos2(200.0, 150.0)), "once");
        // (The window's half still gives the place it knows, in the old points.)
        assert_eq!(frame(vec![button(pos2(400.0, 300.0))]), (Some(pos2(200.0, 150.0)), Some(pos2(200.0, 150.0))));
        // The mouse moves: its places are the new scale's.
        let moved = pos2(210.0, 150.0);
        assert_eq!(frame(vec![Event::PointerMoved(moved), button(moved)]), (Some(moved), Some(moved)));
        assert_eq!(frame(vec![button(moved)]), (Some(moved), Some(moved)));
        // Back, and a move at once.
        ctx.set_zoom_factor(1.0);
        frame(Vec::new());
        assert_eq!(frame(vec![Event::PointerMoved(pos2(420.0, 300.0))]).0, Some(pos2(420.0, 300.0)));
    }
}
