//! Shots drawn from their muzzles as drawn (for the eye alone).
//!
//! The scene poses units as the game never has them: an aircraft tipped towards where it goes and
//! banked into its turns on springs, a walker's legs in step with the ground it covers, a
//! building's work clips, a gun's kick drawn as far as it runs clear, and everything drawn
//! between the last tick and this one. The game fires each shot from its muzzle as it has the
//! unit, which may be tens of pixels from the muzzle drawn: on Forged Alliance's big aircraft
//! turning, its walkers in mid-stride. So each shot is set off at the frame that first shows it,
//! from its muzzle where that frame draws it (`Scene::drawn_muzzle`): its flash, its light, its
//! sparks and smoke there, the flash riding along with the unit; the shot itself drawn that far
//! from its way at first and brought onto it over a tenth of a second or so ([`Anchor`]): longer
//! where it would swerve faster than it flies, and on its way by halfway to its target (where its
//! hit is). Where a shot goes, what it hits and when stay the game's; a shot whose muzzle the game
//! fires from as drawn (TA's units standing, as most do) is drawn as it always was.

use glam::Vec3;
use ta_sim::{Fx, Trajectory, UnitId, WeaponType};

/// The least time (seconds) a shot drawn from its muzzle takes to come onto its way, and the
/// most.
pub(crate) const EASE: f32 = 0.1;
pub(crate) const EASE_MOST: f32 = 0.3;
/// Gaps (px) too small to see between a muzzle drawn and the game's.
const LEAST: f32 = 0.05;

/// A shot fired at a tick, waiting for the frame that first shows it (`Effects::set_off_shots`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fired {
    pub unit: UnitId,
    /// The model piece it left from (none: the unit's middle).
    pub piece: Option<usize>,
    pub weapon: usize,
    /// Where the game fired it from, and at.
    pub pos: Vec3,
    pub target: Vec3,
    pub projectile: u32,
    /// The tick it was fired at, and that moment (game seconds).
    pub tick: u64,
    pub now: f32,
}

/// A shot drawn from its muzzle as drawn: how far that was from where the game fired it, when
/// (the game seconds of the frame that first showed it) and over how long its drawing comes onto
/// its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Anchor {
    offset: Vec3,
    from: f32,
    ease: f32,
}

impl Anchor {
    /// A shot the game fired from `fired`, its muzzle drawn at `drawn` by the frame at `now` (game
    /// seconds) that first shows it; `speed` px a tick as it sets off, `reach` px from its target.
    /// None where the two are as one.
    pub(crate) fn new(drawn: Vec3, fired: Vec3, now: f32, speed: f32, reach: f32) -> Option<Anchor> {
        let offset = drawn - fired;
        let gap = offset.length();
        // (A gap that is no number, none.)
        (gap >= LEAST && gap.is_finite()).then(|| Anchor { offset, from: now, ease: ease_time(gap, speed, reach) })
    }

    /// How far from its way the shot is drawn at `now`: all the way to its muzzle as it sets off,
    /// eased out to none.
    pub(crate) fn shift(&self, now: f32) -> Vec3 {
        let x = ((now - self.from) / self.ease).clamp(0.0, 1.0);
        self.offset * (1.0 - x * x * (3.0 - 2.0 * x))
    }

    /// Whether the shot is on its way at `now`.
    pub(crate) fn done(&self, now: f32) -> bool {
        now - self.from >= self.ease
    }
}

/// How long (seconds) a shot drawn `gap` px from its way takes to come onto it, setting off at
/// `speed` px a tick, `reach` px from its target: [`EASE`]; longer where it would swerve faster
/// than it flies (eased in and out, it crosses at 1.5 times its gap over the time at its fastest),
/// up to [`EASE_MOST`]; shorter to be on it halfway to its target.
pub(crate) fn ease_time(gap: f32, speed: f32, reach: f32) -> f32 {
    let speed = speed.max(0.5) * 30.0;
    let wanted = (1.5 * gap / speed).clamp(EASE, EASE_MOST);
    wanted.min(0.5 * reach / speed).max(1.0 / 120.0)
}

/// How fast (px a tick) a shot of `w` sets off, as the game fires it (`Sim::fire`): a guided
/// missile at its start speed, one launched upright at the speed it climbs from.
pub(crate) fn launch_speed(w: &WeaponType) -> f32 {
    let speed = if w.trajectory == Trajectory::Guided && w.start_velocity > Fx::ZERO { w.start_velocity } else { w.velocity };
    let speed = if w.vlaunch && (w.acceleration > Fx::ZERO || !w.start_velocity.is_zero()) { w.start_velocity } else { speed };
    speed.to_f32().abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shot drawn from a muzzle 20 px from the game's sets off there and comes onto its way over
    /// a tenth of a second, smoothly; one fired from where its muzzle is drawn has no anchor.
    #[test]
    fn a_shot_sets_off_from_the_muzzle_drawn_and_comes_onto_its_way() {
        let (drawn, fired) = (Vec3::new(120.0, 50.0, 100.0), Vec3::new(100.0, 50.0, 100.0));
        let a = Anchor::new(drawn, fired, 10.0, 20.0, 600.0).unwrap();
        assert_eq!(fired + a.shift(10.0), drawn, "it sets off from the muzzle drawn");
        assert!((a.shift(10.05) - Vec3::new(10.0, 0.0, 0.0)).length() < 1e-3, "halfway on: half the gap");
        assert_eq!(a.shift(10.1), Vec3::ZERO);
        assert!(a.done(10.1) && !a.done(10.09));
        // (Eased: it leaves the muzzle and meets its way at no speed of its own.)
        assert!(a.shift(10.0).distance(a.shift(10.002)) < 0.05 && a.shift(10.098).length() < 0.05);
        assert!(Anchor::new(fired, fired, 10.0, 20.0, 600.0).is_none());
        assert!(Anchor::new(Vec3::NAN, fired, 10.0, 20.0, 600.0).is_none());
    }

    /// A slow shot far from its way takes longer to come onto it (no swerving faster than it
    /// flies), never longer than [`EASE_MOST`]; a short one is on its way by halfway there.
    #[test]
    fn the_ease_suits_the_shot() {
        assert_eq!(ease_time(4.0, 20.0, 600.0), EASE, "a fast shot near its way: a tenth of a second");
        // (60 px from its way at 10 px a tick: 0.3 s, crossing at 1.5 times 60 px over 0.3 s,
        // its own speed.)
        assert!((ease_time(60.0, 10.0, 2000.0) - 0.3).abs() < 1e-4);
        assert_eq!(ease_time(200.0, 2.0, 2000.0), EASE_MOST);
        // (40 px from its target at 20 px a tick: on its way after one tick's flight.)
        assert!((ease_time(4.0, 20.0, 40.0) - 1.0 / 30.0).abs() < 1e-4);
    }
}
