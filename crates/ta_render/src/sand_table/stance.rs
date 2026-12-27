//! How a table stands under a player's hand, for the pages that show one (the game's menus, the
//! launcher's Maps page): it sways slowly by itself, dragging turns and tips it, it turns on a while
//! once let go, a double click sets it straight again, and it holds still under the pointer, so that
//! what a page puts on the map can be caught.

use glam::{Vec2, vec2};

use super::{FROM_ABOVE, Pose, TIP, TIPS, sway};

/// A whole sway, out to both sides and back (seconds).
const WHOLE_SWAY: f64 = 26.0;
/// How far a point's drag turns the table and tips it (radians).
const TURNS: f32 = 0.0085;
const TIPS_BY: f32 = 0.0055;

/// How a table stands: how the player has turned and tipped it, and its sway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    turn: f32,
    tip: f32,
    /// Turning and tipping on after it was let go (points a second, as a drag's).
    spin: Vec2,
    /// Being set straight (a double click).
    straightening: bool,
    /// How far its sway has eased to a stop (1: it holds still), and the sway's own time.
    calm: f32,
    sway: f64,
    /// The time its water has moved for (seconds).
    pub clock: f64,
}

/// What the pointer did to a table this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch {
    /// Dragged this far (points across and down), or held still.
    pub drag: Option<(f32, f32)>,
    /// Let go, moving so fast (points a second).
    pub let_go: Option<(f32, f32)>,
    /// The pointer rests on it, or on something the page put on it.
    pub over: bool,
    /// Set it straight again.
    pub straighten: bool,
}

impl Default for Stance {
    fn default() -> Self {
        Stance { turn: 0.0, tip: TIP, spin: Vec2::ZERO, straightening: false, calm: 0.0, sway: 0.0, clock: 0.0 }
    }
}

impl Stance {
    /// `dt` seconds on, with what the pointer did; `still`: nothing moves by itself.
    pub fn step(&mut self, dt: f32, touch: Touch, still: bool) {
        if let Some(by) = touch.drag {
            self.turn_by(by.into());
            (self.spin, self.straightening) = (Vec2::ZERO, false);
        } else if let Some(speed) = touch.let_go.filter(|_| !still) {
            // (No faster than a turn and a half a second, and not at all from a hand at rest.)
            let speed = Vec2::from(speed);
            self.spin = if speed.length() < 40.0 { Vec2::ZERO } else { speed.clamp(vec2(-1100.0, -500.0), vec2(1100.0, 500.0)) };
        }
        if touch.straighten {
            (self.spin, self.straightening) = (Vec2::ZERO, true);
        }
        if self.straightening {
            // (The short way round.)
            self.turn = (self.turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let k = if still { 1.0 } else { 1.0 - (-dt * 9.0).exp() };
            self.turn -= self.turn * k;
            self.tip += (TIP - self.tip) * k;
            if self.turn.abs() < 1e-3 && (self.tip - TIP).abs() < 1e-3 {
                (self.turn, self.tip, self.straightening) = (0.0, TIP, false);
            }
        }
        if self.spin != Vec2::ZERO {
            self.turn_by(self.spin * dt);
            self.spin *= (-dt * 4.2).exp();
            if self.spin.length() < 3.0 {
                self.spin = Vec2::ZERO;
            }
        }
        // Held still under the pointer, taken up again once it has gone.
        let calm = if touch.over || touch.drag.is_some() { 1.0 } else { 0.0 };
        self.calm += (calm - self.calm) * (1.0 - (-dt * if calm > 0.5 { 6.0 } else { 1.6 }).exp());
        if !still {
            self.sway += (dt * (1.0 - self.calm)) as f64;
            self.clock += dt as f64;
        }
    }

    fn turn_by(&mut self, by: Vec2) {
        self.turn += by.x * TURNS;
        self.tip = (self.tip + by.y * TIPS_BY).clamp(TIPS.0, TIPS.1);
    }

    /// Whether it moves by itself.
    pub fn moves(&self) -> bool {
        self.straightening || self.spin != Vec2::ZERO
    }

    /// How it stands, tipped over so far from straight above (`tipped`, 0..1), its ground risen so
    /// far.
    pub fn pose(&self, tipped: f32, rise: f32) -> Pose {
        let tip = FROM_ABOVE + (self.tip - FROM_ABOVE) * tipped;
        let sway = sway(tip) * (std::f64::consts::TAU * self.sway / WHOLE_SWAY).sin() as f32;
        // (Turned as far as it is tipped: from straight above it is its flat picture, north up.)
        let turn = self.turn * tipped;
        Pose { turn: turn + sway, framed: turn, tip, rise, near: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Dragging turns and tips it no further than it goes; let go in motion it turns on and comes
    /// to rest; a double click sets it straight, the short way round.
    #[test]
    fn the_pointer_turns_and_tips_it() {
        let mut s = Stance::default();
        s.step(DT, Touch { drag: Some((100.0, 0.0)), over: true, ..Touch::default() }, false);
        assert!((s.turn - 100.0 * TURNS).abs() < 1e-6 && s.tip == TIP);
        for _ in 0..50 {
            s.step(DT, Touch { drag: Some((0.0, 40.0)), over: true, ..Touch::default() }, false);
        }
        assert_eq!(s.tip, TIPS.1, "no further than nearly straight above");
        let at = s.turn;
        s.step(DT, Touch { let_go: Some((600.0, 0.0)), over: true, ..Touch::default() }, false);
        assert!(s.moves() && s.turn > at);
        for _ in 0..300 {
            s.step(DT, Touch::default(), false);
        }
        assert!(!s.moves() && s.turn > at + 0.5, "come to rest further round: {}", s.turn - at);
        s.turn = 3.0 * std::f32::consts::PI + 0.4;
        s.step(DT, Touch { straighten: true, ..Touch::default() }, false);
        assert!(s.turn < 0.0, "the short way: {}", s.turn);
        for _ in 0..300 {
            s.step(DT, Touch::default(), false);
        }
        assert_eq!((s.turn, s.tip, s.moves()), (0.0, TIP, false));
    }

    /// It sways by itself, comes to a stop under the pointer, and never moves by itself with
    /// reduced motion (nor turns on after a drag).
    #[test]
    fn it_holds_still_under_the_pointer_and_with_reduced_motion() {
        let mut s = Stance::default();
        for _ in 0..240 {
            s.step(DT, Touch::default(), false);
        }
        let swayed = s.pose(1.0, 1.0);
        assert!(swayed.turn != swayed.framed && (swayed.turn - swayed.framed).abs() <= sway(TIP) + 1e-6);
        for _ in 0..120 {
            s.step(DT, Touch { over: true, ..Touch::default() }, false);
        }
        let held = s.pose(1.0, 1.0).turn;
        s.step(DT, Touch { over: true, ..Touch::default() }, false);
        assert!((s.pose(1.0, 1.0).turn - held).abs() < 1e-5, "still under the pointer");
        let mut calm = Stance::default();
        for _ in 0..240 {
            calm.step(DT, Touch { let_go: Some((900.0, 0.0)), ..Touch::default() }, true);
        }
        assert_eq!((calm.pose(1.0, 1.0).turn, calm.clock, calm.moves()), (0.0, 0.0, false));
        calm.step(DT, Touch { drag: Some((10.0, 0.0)), ..Touch::default() }, true);
        assert!(calm.turn > 0.0, "it can still be turned by hand");
        calm.step(DT, Touch { straighten: true, ..Touch::default() }, true);
        assert_eq!(calm.turn, 0.0, "straight at once");
    }

    /// Before it is tipped it is the flat picture's own view: north up, from straight above,
    /// whatever the player had turned it to and however long it has swayed.
    #[test]
    fn it_begins_as_the_flat_picture() {
        let s = Stance { turn: 1.0, sway: 5.0, ..Stance::default() };
        assert_eq!(s.pose(0.0, 0.0), Pose { tip: FROM_ABOVE, rise: 0.0, ..Pose::default() });
        assert_eq!(s.pose(1.0, 1.0).tip, TIP);
    }
}
