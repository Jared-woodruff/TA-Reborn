//! Which button does what on the minimap, by the button the player gives orders with
//! (`ta_config::OrderButton`), as TA's two mouse interfaces have it. TA's manual (The Game
//! Interface, Choosing the Mouse Interface; The Mini-Map): with the right-click interface the
//! left button works the Mini-Map and the right one gives orders; with the left-click interface
//! the left button selects and gives orders, on the Mini-Map as on the battlefield, and the right
//! one deselects and finds a place on the Mini-Map (a click jumps there, holding the button
//! scrolls).

use egui::PointerButton::{self, Middle, Primary, Secondary};
use ta_config::OrderButton;

use super::MapStyle;

/// What the pointer did on the map in a frame, as egui tells it (a frame may hold several).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Gestures {
    /// A click with the left button.
    pub left_click: bool,
    /// Alt held for the left button's click or its drag let go of (a ping, as on the
    /// battlefield, unless an armed command takes the click).
    pub alt: bool,
    /// The left button held and moving.
    pub left_drag: bool,
    /// The left button let go of after a drag.
    pub left_let_go: bool,
    /// A click with the right button.
    pub right_click: bool,
    /// The right button held and moving.
    pub right_drag: bool,
    /// The middle button held and moving.
    pub middle_drag: bool,
}

impl Gestures {
    /// The gestures `response` tells of (`alt`: the left button's modifiers have Alt).
    pub fn of(response: &egui::Response, alt: bool) -> Self {
        Self {
            left_click: response.clicked(),
            alt,
            left_drag: response.dragged_by(Primary),
            left_let_go: response.drag_stopped_by(Primary),
            right_click: response.secondary_clicked(),
            right_drag: response.dragged_by(Secondary),
            middle_drag: response.dragged_by(Middle),
        }
    }
}

/// What the map does with a frame's gestures: looks there (the battle's view goes there), and
/// gives the selection an order there, with the modifiers of the button that gave it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Taken {
    pub look: bool,
    pub order: Option<PointerButton>,
}

/// How the map takes a frame's gestures (`buttons`: the player's order button; `orderable`: the
/// selection holds units of ours to order from this map; `armed`: a command waits for its target).
///
/// With right-button orders the left button looks, a drag with any button scrolling the battle's
/// map, and the right one orders, an armed command taking either button, as Reborn has always had
/// it. With left-button orders the left button orders, a click or a drag let go of, and the right
/// one looks, a click or holding it (a drag) scrolling; with nothing of ours selected the left
/// button looks as well. The companion's map, played, looks at a click only, its drags being its
/// own (a box with the left button, a line with the right, `Minimap::drags`), so that a drag let
/// go of there orders only an armed command; watched, it only looks.
pub(super) fn take(style: MapStyle, buttons: OrderButton, orderable: bool, armed: bool, g: Gestures) -> Taken {
    if style == (MapStyle::Companion { watching: true }) {
        return Taken { look: g.left_click || g.left_drag, order: None };
    }
    let battle = style == MapStyle::Battle;
    // (Alt with the left button pings, unless an armed command takes the click.)
    let left_order = orderable && (g.left_click || (g.left_let_go && (armed || battle))) && (armed || !g.alt);
    match buttons {
        OrderButton::Right => Taken {
            look: !armed && (g.left_click || (battle && (g.left_drag || g.right_drag || g.middle_drag))),
            order: if armed && left_order {
                Some(Primary)
            } else if orderable && g.right_click {
                Some(Secondary)
            } else {
                None
            },
        },
        OrderButton::Left => Taken {
            look: g.right_click || (battle && (g.right_drag || g.middle_drag)) || (!orderable && (g.left_click || (battle && g.left_drag))),
            order: left_order.then_some(Primary),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use OrderButton::{Left, Right};

    const BATTLE: MapStyle = MapStyle::Battle;
    const COMPANION: MapStyle = MapStyle::Companion { watching: false };
    const WATCHED: MapStyle = MapStyle::Companion { watching: true };

    fn click() -> Gestures {
        Gestures { left_click: true, ..Default::default() }
    }
    fn alt_click() -> Gestures {
        Gestures { left_click: true, alt: true, ..Default::default() }
    }
    fn drag() -> Gestures {
        Gestures { left_drag: true, ..Default::default() }
    }
    fn let_go() -> Gestures {
        Gestures { left_let_go: true, ..Default::default() }
    }
    fn right_click() -> Gestures {
        Gestures { right_click: true, ..Default::default() }
    }
    fn right_drag() -> Gestures {
        Gestures { right_drag: true, ..Default::default() }
    }
    fn middle_drag() -> Gestures {
        Gestures { middle_drag: true, ..Default::default() }
    }
    const LOOK: Taken = Taken { look: true, order: None };
    const NOTHING: Taken = Taken { look: false, order: None };
    const LEFT_ORDER: Taken = Taken { look: false, order: Some(Primary) };
    const RIGHT_ORDER: Taken = Taken { look: false, order: Some(Secondary) };

    /// With right-button orders (TA's right-click interface) the battle's map is as it always
    /// was: the left button looks (a drag with any button scrolls), the right one orders, an
    /// armed command takes either button.
    #[test]
    fn right_button_orders_leave_the_battles_map_as_it_was() {
        let take = |orderable, armed, g| take(BATTLE, Right, orderable, armed, g);
        assert_eq!(take(true, false, click()), LOOK);
        assert_eq!(take(true, false, alt_click()), LOOK, "Alt pings and looks");
        assert_eq!(take(true, false, drag()), LOOK);
        assert_eq!(take(true, false, let_go()), NOTHING);
        assert_eq!(take(true, false, right_click()), RIGHT_ORDER);
        assert_eq!(take(true, false, right_drag()), LOOK);
        assert_eq!(take(true, false, middle_drag()), LOOK);
        assert_eq!(take(false, false, right_click()), NOTHING, "nothing of ours to order");
        assert_eq!(take(false, false, click()), LOOK);
        // Armed: either button orders, nothing looks.
        assert_eq!(take(true, true, click()), LEFT_ORDER);
        assert_eq!(take(true, true, alt_click()), LEFT_ORDER, "the armed command takes the click");
        assert_eq!(take(true, true, let_go()), LEFT_ORDER);
        assert_eq!(take(true, true, right_click()), RIGHT_ORDER);
        assert_eq!(take(true, true, drag()), NOTHING);
    }

    /// With left-button orders (TA's left-click interface, the issue's case): the left button
    /// orders the selection on the battle's map, as on the battlefield, a click or a drag let go
    /// of; the right button looks, a click jumping there and holding it scrolling; with nothing
    /// of ours selected the left button looks too.
    #[test]
    fn left_button_orders_take_the_left_button_on_the_battles_map() {
        let take = |orderable, armed, g| take(BATTLE, Left, orderable, armed, g);
        assert_eq!(take(true, false, click()), LEFT_ORDER, "a left click orders the selection there");
        assert_eq!(take(true, false, let_go()), LEFT_ORDER, "a sloppy click, let go of where the order goes");
        assert_eq!(take(true, false, drag()), NOTHING, "holding the order button does not scroll");
        assert_eq!(take(true, false, alt_click()), NOTHING, "Alt+click pings, as on the battlefield");
        assert_eq!(take(true, false, right_click()), LOOK, "the right button finds the place");
        assert_eq!(take(true, false, right_drag()), LOOK, "holding it scrolls");
        assert_eq!(take(true, false, middle_drag()), LOOK);
        // Nothing of ours selected (or spectating): both buttons look.
        assert_eq!(take(false, false, click()), LOOK);
        assert_eq!(take(false, false, drag()), LOOK);
        assert_eq!(take(false, false, let_go()), NOTHING);
        assert_eq!(take(false, false, right_click()), LOOK);
        // Armed: the left button gives the command, even with Alt; the right one still looks.
        assert_eq!(take(true, true, click()), LEFT_ORDER);
        assert_eq!(take(true, true, alt_click()), LEFT_ORDER);
        assert_eq!(take(true, true, let_go()), LEFT_ORDER);
        assert_eq!(take(true, true, right_click()), LOOK);
    }

    /// The companion's map follows the order button with its clicks; its drags are its own (a box
    /// with the left button, a line with the right), so a drag let go of orders only an armed
    /// command, and no drag scrolls the battle's view. Watched, it only looks.
    #[test]
    fn the_companions_map_follows_the_order_button_with_its_clicks() {
        // Right-button orders, as it was.
        assert_eq!(take(COMPANION, Right, true, false, click()), LOOK);
        assert_eq!(take(COMPANION, Right, true, false, right_click()), RIGHT_ORDER);
        assert_eq!(take(COMPANION, Right, true, false, drag()), NOTHING, "a box");
        assert_eq!(take(COMPANION, Right, true, false, let_go()), NOTHING, "the box's end");
        assert_eq!(take(COMPANION, Right, true, false, right_drag()), NOTHING, "a line");
        assert_eq!(take(COMPANION, Right, true, true, let_go()), LEFT_ORDER);
        // Left-button orders: the left click orders, the right one looks.
        assert_eq!(take(COMPANION, Left, true, false, click()), LEFT_ORDER);
        assert_eq!(take(COMPANION, Left, true, false, right_click()), LOOK);
        assert_eq!(take(COMPANION, Left, true, false, alt_click()), NOTHING, "a ping");
        assert_eq!(take(COMPANION, Left, true, false, let_go()), NOTHING, "the box's end orders nothing");
        assert_eq!(take(COMPANION, Left, true, false, right_drag()), NOTHING, "a line");
        assert_eq!(take(COMPANION, Left, false, false, click()), LOOK);
        assert_eq!(take(COMPANION, Left, true, true, let_go()), LEFT_ORDER);
        assert_eq!(take(COMPANION, Left, true, true, right_click()), LOOK);
        // Watched: a click or a drag with the left button looks, whatever the order button.
        for buttons in [Left, Right] {
            assert_eq!(take(WATCHED, buttons, false, false, click()), LOOK);
            assert_eq!(take(WATCHED, buttons, false, false, drag()), LOOK);
            assert_eq!(take(WATCHED, buttons, false, false, right_click()), NOTHING);
        }
    }

    /// The gestures as egui tells them from a real press and release over the map: a click, a
    /// drag and its end, with each button (the input `Minimap::draw` reads).
    #[test]
    fn gestures_are_read_from_the_pointer_as_egui_tells_it() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
        let map = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(200.0, 150.0));
        let frame = |events: Vec<egui::Event>| {
            let mut seen = Gestures::default();
            ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                let response = ui.interact(map, ui.id().with("map"), egui::Sense::click_and_drag());
                seen = Gestures::of(&response, ta_ui::widgets::click_modifiers(&response, Primary).alt);
            })
            .drop_without_applying_deltas();
            seen
        };
        let at = |x: f32| egui::pos2(x, 80.0);
        let button = |x: f32, button, pressed, modifiers| egui::Event::PointerButton { pos: at(x), button, pressed, modifiers };
        let none = egui::Modifiers::NONE;
        // (Over it a frame first: a press finds what the frame before laid out.)
        frame(vec![egui::Event::PointerMoved(at(100.0))]);
        frame(vec![button(100.0, Primary, true, none)]);
        assert_eq!(frame(vec![button(100.0, Primary, false, none)]), click());
        frame(vec![button(100.0, Primary, true, egui::Modifiers::ALT)]);
        assert_eq!(frame(vec![button(100.0, Primary, false, egui::Modifiers::ALT)]), alt_click());
        frame(vec![button(100.0, Secondary, true, none)]);
        assert_eq!(frame(vec![button(100.0, Secondary, false, none)]), right_click());
        // A drag with the left button, then let go of.
        frame(vec![button(100.0, Primary, true, none)]);
        assert_eq!(frame(vec![egui::Event::PointerMoved(at(140.0))]), drag());
        assert_eq!(frame(vec![egui::Event::PointerMoved(at(160.0)), button(160.0, Primary, false, none)]), let_go());
        // Holding the right button and the middle one, moving.
        frame(vec![egui::Event::PointerMoved(at(100.0))]);
        frame(vec![button(100.0, Secondary, true, none)]);
        assert_eq!(frame(vec![egui::Event::PointerMoved(at(140.0))]), right_drag());
        frame(vec![button(140.0, Secondary, false, none)]);
        frame(vec![button(140.0, Middle, true, none)]);
        assert_eq!(frame(vec![egui::Event::PointerMoved(at(180.0))]), middle_drag());
        frame(vec![button(180.0, Middle, false, none)]);
    }
}
