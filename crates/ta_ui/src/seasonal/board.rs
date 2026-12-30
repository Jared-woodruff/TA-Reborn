//! New Year's board: on the last day of December it counts the hours down to midnight in rows of small lamps, afterwards it
//! shows the year that has begun. Digits alone: they need no language.

use egui::{Color32, Rect, pos2, vec2};

use super::hang::Crew;
use super::parts::Hung;

/// Each sign's lamps: seven rows, the leftmost lamp the highest bit of as many as it is wide.
fn sign(sign: char) -> (u32, [u8; 7]) {
    match sign {
        '0' => (5, [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110]),
        '1' => (5, [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
        '2' => (5, [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111]),
        '3' => (5, [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110]),
        '4' => (5, [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010]),
        '5' => (5, [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110]),
        '6' => (5, [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
        '7' => (5, [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000]),
        '8' => (5, [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110]),
        '9' => (5, [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100]),
        ':' => (1, [0, 0, 1, 0, 1, 0, 0]),
        _ => (3, [0; 7]),
    }
}

/// What the board shows at a time of the player's: how long it is to midnight on the year's last day, else the year; and in
/// how many seconds it will show something else, where that is soon.
pub(super) fn says(now: super::Time) -> (String, Option<u32>) {
    if (now.month, now.day) != (12, 31) { return (now.year.to_string(), None); }
    let left = 86_400u32.saturating_sub(u32::from(now.hour) * 3600 + u32::from(now.minute) * 60 + u32::from(now.second.min(59)));
    (format!("{:02}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60), Some(1))
}

/// Shows it on the board's `glass`.
pub(super) fn show(crew: &Crew, hung: &mut Hung, glass: Rect) {
    let now = super::now();
    let (words, soon) = says(now);
    let signs: Vec<(u32, [u8; 7])> = words.chars().map(sign).collect();
    let columns = signs.iter().map(|(wide, _)| wide + 1).sum::<u32>().saturating_sub(1).max(1);
    let pitch = ((glass.width() - 6.0) / columns as f32).min((glass.height() - 6.0) / 7.0);
    let first = glass.center() - vec2(columns as f32 - 1.0, 6.0) * pitch / 2.0;
    let (lit, halo) = (Color32::from_rgb(255, 196, 96), Color32::from_rgba_premultiplied(74, 34, 6, 0));
    let out = Color32::from_rgba_unmultiplied(120, 110, 70, 26);
    let mut column = 0;
    for (wide, rows) in signs {
        for i in 0..wide {
            for (j, row) in rows.iter().enumerate() {
                let at = pos2(first.x + (column + i) as f32 * pitch, first.y + j as f32 * pitch);
                if row >> (wide - 1 - i) & 1 == 1 {
                    hung.spot(at, pitch * 1.7, halo.gamma_multiply(crew.burns(column + i)));
                    hung.spot(at, pitch * 0.72, lit);
                } else if wide > 1 {
                    hung.spot(at, pitch * 0.42, out);
                }
            }
        }
        column += wide + 1;
    }
    // (It goes on counting in a window that is otherwise at rest.)
    if let Some(soon) = soon {
        let rest = 1000u64.saturating_sub(u64::from(now.milli)).max(20) + u64::from(soon - 1) * 1000;
        crew.ctx.request_repaint_after(std::time::Duration::from_millis(rest));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seasonal::Time;

    #[test]
    fn the_board_counts_the_old_year_out() {
        let at = |year, month, day, hour, minute, second| says(Time { year, month, day, hour, minute, second, milli: 0 });
        assert_eq!(at(2026, 12, 31, 0, 0, 0), ("24:00:00".into(), Some(1)));
        assert_eq!(at(2026, 12, 31, 21, 5, 9), ("02:54:51".into(), Some(1)));
        assert_eq!(at(2026, 12, 31, 23, 59, 59), ("00:00:01".into(), Some(1)));
        // (A leap second is the last one.)
        assert_eq!(at(2026, 12, 31, 23, 59, 60).0, "00:00:01");
        assert_eq!(at(2027, 1, 1, 0, 0, 0), ("2027".into(), None));
        // (On no other day, one in December neither.)
        assert_eq!(at(2026, 7, 14, 12, 0, 0), ("2026".into(), None));
        assert_eq!(at(2026, 12, 30, 23, 59, 59), ("2026".into(), None));
    }

    /// Every digit is one of its own, seven rows high and not over its own width.
    #[test]
    fn every_digit_is_one_of_its_own() {
        let digits: Vec<_> = ('0'..='9').map(sign).collect();
        for (i, (wide, rows)) in digits.iter().enumerate() {
            assert!(rows.iter().all(|row| *row != 0 && u32::from(*row) < 1 << wide), "{i}");
            assert!(digits[i + 1..].iter().all(|other| other.1 != *rows), "{i}");
        }
    }
}
