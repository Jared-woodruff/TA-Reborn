//! The room of 1997 in the credits' film (`intro_room.rs` is the room): by night at the start, the first act's battle
//! on its tube, till the band comes in and we go through the glass; in the morning at the end, out of the glass again,
//! the set switched off on the song's last strokes. This says what the room does at a moment of the song.

use super::smooth;
use crate::credits_song::Moments;
use crate::intro_room::Filmed;

/// When the set is switched on, how long its picture takes to come, and how long it swirls.
const ON: f32 = 1.3;
const WARMS: f32 = 1.1;
const DEGAUSSES: f32 = 1.4;
/// How long the camera takes to come to the seat, and how sharply it goes in at the end.
const ARRIVES: f32 = 9.4;
const PLUNGE: i32 = 3;
/// How long the way out of the glass takes in the morning; when the camera leaves the seat, and for how long.
const OUT: f32 = 3.6;
const RISES: f32 = 3.2;
const RISING: f32 = 11.0;
/// How long a stroke takes to do to the picture what it does, and what is left of it after each: a line, a dot.
const FALLS: f32 = 0.11;
const LINE: f32 = 0.35;
const DOT: f32 = 0.09;

/// Whether the film is in the room at that second of its song: before the band comes in, and from the last stroke on.
pub fn indoors(m: &Moments, song: f64) -> bool {
    song < m.band || song >= m.last
}

/// What the room does at that second of the song. `calm` (reduced motion): the camera keeps its seat.
pub fn at(m: &Moments, song: f64, calm: bool) -> Filmed {
    let time = song.max(0.0) as f32;
    if song < m.band {
        let opened = ON + WARMS * 0.55;
        let swirl = 1.0 - (time - opened) / DEGAUSSES;
        let going = ((song - m.hush) / (m.band - m.hush)).clamp(0.0, 1.0) as f32;
        return Filmed {
            time,
            power: smooth((time - ON) / WARMS),
            degauss: if time > opened { swirl.clamp(0.0, 1.0).powi(2) } else { 0.0 },
            seat: if calm { 1.0 } else { smooth(time / ARRIVES) },
            glass: if calm { 0.0 } else { going.powi(PLUNGE) },
            dawn: 0.0,
        };
    }
    let since = (song - m.last) as f32;
    let falls = |from: f64| ((song - from) as f32 / FALLS).clamp(0.0, 1.0);
    let power = 1.0 - (1.0 - LINE) * falls(m.closing) - (LINE - DOT) * falls(m.closing_second) - DOT * falls(m.stop);
    let out = 1.0 - (1.0 - (since / OUT).clamp(0.0, 1.0)).powi(3);
    Filmed {
        time,
        power: power.max(0.0),
        degauss: 0.0,
        seat: if calm { 1.0 } else { 1.0 - 0.8 * smooth((since - RISES) / RISING) },
        glass: if calm { 0.0 } else { 1.0 - out },
        dawn: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credits_song::Sheet;

    #[test]
    fn the_set_comes_on_and_we_go_through_its_glass_as_the_band_comes_in() {
        let m = Sheet::load().unwrap().moments;
        assert!(indoors(&m, 0.0) && indoors(&m, m.band - 0.01) && !indoors(&m, m.band) && !indoors(&m, m.last - 0.01) && indoors(&m, m.last) && indoors(&m, m.stop + 60.0));
        let dark = at(&m, 0.5, false);
        assert!(dark.power == 0.0 && dark.glass == 0.0 && dark.seat < 0.05 && dark.dawn == 0.0);
        let on = at(&m, 6.0, false);
        assert!(on.power == 1.0 && on.glass == 0.0 && (0.3..0.95).contains(&on.seat));
        // (Slowly at first, then all at once.)
        let half = at(&m, (m.hush + m.band) / 2.0, false);
        assert!(half.glass < 0.2 && half.seat == 1.0, "{half:?}");
        assert!(at(&m, m.band - 1e-6, false).glass > 0.999);
        // Reduced motion: it keeps its seat.
        for t in [0.0, 6.0, m.band - 0.01, m.last, m.stop] { let s = at(&m, t, true); assert!(s.glass == 0.0 && s.seat == 1.0, "{s:?}"); }
    }

    #[test]
    fn the_last_strokes_switch_it_off_by_morning() {
        let m = Sheet::load().unwrap().moments;
        let out = at(&m, m.last, false);
        assert!(out.glass > 0.999 && out.power == 1.0 && out.dawn == 1.0);
        assert!(at(&m, m.last + 4.0, false).glass == 0.0);
        assert_eq!(at(&m, m.closing, false).power, 1.0);
        assert!((at(&m, m.closing + 0.2, false).power - LINE).abs() < 1e-4);
        assert!((at(&m, m.closing_second + 0.2, false).power - DOT).abs() < 1e-4);
        assert!(at(&m, m.stop + 0.2, false).power < 1e-4);
    }
}
