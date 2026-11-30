//! Captures: `TA_COMPANION_MOUSE="frame:x,y[,button];..."` works the companion screen's mouse, as
//! `TA_UI_MOUSE` works the battle window's: to its window's pixels (x, y) at those frames; `+left`
//! presses a button there, `-left` lets it go, `left` clicks (pressed, let go the frame after;
//! `right` and `middle` too), `double` double-clicks with the first button, `wheel=<lines>` turns
//! the wheel (positive closer). A drag: "60:500,300,+left;62:620,380;64:700,450,-left".

use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2};

/// What is done at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Move,
    Button(PointerButton, bool),
    Wheel(f32),
}

/// The steps of a script (`TA_COMPANION_MOUSE`'s words): each at its frame, at its place in the
/// window's pixels. Those it cannot read are left out, and logged.
fn parse(script: &str) -> Vec<(u32, Pos2, Step)> {
    let mut steps = Vec::new();
    for event in script.split(';').map(str::trim).filter(|e| !e.is_empty()) {
        let parsed = event.split_once(':').and_then(|(frame, rest)| {
            let frame = frame.trim().parse::<u32>().ok()?;
            let mut parts = rest.split(',').map(str::trim);
            let at = Pos2::new(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
            let what = parts.next();
            let button = |name: &str| match name.to_ascii_lowercase().as_str() {
                "left" => Some(PointerButton::Primary),
                "right" => Some(PointerButton::Secondary),
                "middle" => Some(PointerButton::Middle),
                _ => None,
            };
            let steps: Vec<(u32, Step)> = match what {
                None => vec![(frame, Step::Move)],
                Some("double") => [0, 1, 2, 3].iter().map(|&k| (frame + k, Step::Button(PointerButton::Primary, k % 2 == 0))).collect(),
                Some(w) => {
                    if let Some(lines) = w.strip_prefix("wheel=") {
                        vec![(frame, Step::Wheel(lines.parse().ok()?))]
                    } else if let Some(name) = w.strip_prefix('+') {
                        vec![(frame, Step::Button(button(name)?, true))]
                    } else if let Some(name) = w.strip_prefix('-') {
                        vec![(frame, Step::Button(button(name)?, false))]
                    } else {
                        let b = button(w)?;
                        vec![(frame, Step::Button(b, true)), (frame + 1, Step::Button(b, false))]
                    }
                }
            };
            Some(steps.into_iter().map(move |(f, s)| (f, at, s)))
        });
        match parsed {
            Some(more) => steps.extend(more),
            None => log::warn!("TA_COMPANION_MOUSE: {event:?} is not frame:x,y[,(+|-)left|right|middle|double|wheel=<lines>]"),
        }
    }
    steps
}

/// The companion's mouse at `frame` as `TA_COMPANION_MOUSE` has it: the interface's events, in
/// points (`ppp` window pixels each). None at most frames, and without the setting.
pub fn companion_mouse(frame: u32, ppp: f32) -> Vec<Event> {
    static SCRIPT: std::sync::OnceLock<Vec<(u32, Pos2, Step)>> = std::sync::OnceLock::new();
    let script = SCRIPT.get_or_init(|| std::env::var("TA_COMPANION_MOUSE").map(|s| parse(&s)).unwrap_or_default());
    events(script, frame, ppp)
}

/// The events of `script`'s steps at `frame`.
fn events(script: &[(u32, Pos2, Step)], frame: u32, ppp: f32) -> Vec<Event> {
    let mut out = Vec::new();
    for &(_, at, step) in script.iter().filter(|(f, _, _)| *f == frame) {
        let pos = Pos2::new(at.x / ppp.max(0.1), at.y / ppp.max(0.1));
        // (The pointer there first: a button's event alone does not move it.)
        out.push(Event::PointerMoved(pos));
        match step {
            Step::Move => {}
            Step::Button(button, pressed) => out.push(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }),
            Step::Wheel(lines) => out.push(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: Vec2::new(0.0, lines), phase: TouchPhase::Move, modifiers: Modifiers::NONE }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_moves_clicks_drags_and_turns_the_wheel() {
        let script = parse("10:200,100;12:200,100,left;20:300,150,+right;22:400,150;24:400,150,-right;30:100,50,wheel=-3;40:5,5,double;oops;50:1,2,thumb");
        assert_eq!(script.len(), 11, "{script:?}");
        let at = |frame| events(&script, frame, 2.0);
        assert_eq!(at(10), [Event::PointerMoved(Pos2::new(100.0, 50.0))], "in points: two pixels each");
        assert!(matches!(at(12)[1], Event::PointerButton { button: PointerButton::Primary, pressed: true, .. }));
        assert!(matches!(at(13)[1], Event::PointerButton { button: PointerButton::Primary, pressed: false, .. }), "a click lets go the frame after");
        assert!(matches!(at(20)[1], Event::PointerButton { button: PointerButton::Secondary, pressed: true, .. }));
        assert_eq!(at(22).len(), 1, "a move alone");
        assert!(matches!(at(24)[1], Event::PointerButton { button: PointerButton::Secondary, pressed: false, .. }));
        assert!(matches!(at(30)[1], Event::MouseWheel { unit: MouseWheelUnit::Line, delta, .. } if delta.y == -3.0));
        let double: Vec<bool> = (40..44).flat_map(|f| at(f)).filter_map(|e| if let Event::PointerButton { pressed, .. } = e { Some(pressed) } else { None }).collect();
        assert_eq!(double, [true, false, true, false]);
        assert!(at(11).is_empty() && at(50).is_empty(), "nothing else, and nothing of what is not understood");
    }
}
