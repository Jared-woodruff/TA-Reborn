//! Marks on the battlefield for a computer player's maker ([`crate::Battle::mark`]): dots, lines,
//! circles and words, drawn over the battlefield and the minimap when the game runs with
//! `TA_AI_DEBUG=1`. A module's (a computer player made as a mod): the game's own computer players
//! draw none.

use ta_fixed::{Fx, FxVec3};

/// The most marks a module's think (or its start) keeps: those past it are left out.
pub const MARKS_MAX: usize = 1024;
/// The most of a label's words shown, in bytes (cut where a character ends).
pub const LABEL_MAX: usize = 64;

/// A mark on the battlefield: its shape, and its colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub shape: MarkShape,
    /// 0xRRGGBB.
    pub colour: u32,
}

/// What a mark is. A place lower than the ground there is drawn on the ground.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkShape {
    /// A dot.
    Point(FxVec3),
    /// A line from one place to another, laid on the ground.
    Line(FxVec3, FxVec3),
    /// A circle round a place, of a radius (pixels), laid on the ground.
    Circle(FxVec3, Fx),
    /// Words at a place (their first [`LABEL_MAX`] bytes).
    Label(FxVec3, String),
}

impl Mark {
    /// A dot at `at`.
    pub fn point(at: FxVec3, colour: u32) -> Mark {
        Mark { shape: MarkShape::Point(at), colour }
    }

    /// A line from `from` to `to`.
    pub fn line(from: FxVec3, to: FxVec3, colour: u32) -> Mark {
        Mark { shape: MarkShape::Line(from, to), colour }
    }

    /// A circle of `radius` round `at`.
    pub fn circle(at: FxVec3, radius: Fx, colour: u32) -> Mark {
        Mark { shape: MarkShape::Circle(at, radius), colour }
    }

    /// `words` at `at`.
    pub fn label(at: FxVec3, words: impl Into<String>, colour: u32) -> Mark {
        Mark { shape: MarkShape::Label(at, words.into()), colour }
    }

    /// The mark as the game keeps it: a label's words cut to [`LABEL_MAX`] bytes, where a
    /// character ends.
    pub fn kept(mut self) -> Mark {
        if let MarkShape::Label(_, words) = &mut self.shape
            && words.len() > LABEL_MAX
        {
            let end = (0..=LABEL_MAX).rev().find(|&i| words.is_char_boundary(i)).unwrap_or(0);
            words.truncate(end);
        }
        self
    }
}

/// Some colours for marks.
pub mod colours {
    pub const RED: u32 = 0xE0_40_40;
    pub const ORANGE: u32 = 0xF0_90_30;
    pub const YELLOW: u32 = 0xF0_D8_40;
    pub const GREEN: u32 = 0x50_D0_60;
    pub const CYAN: u32 = 0x40_C8_E0;
    pub const BLUE: u32 = 0x50_80_F0;
    pub const PURPLE: u32 = 0xB0_60_E0;
    pub const WHITE: u32 = 0xF0_F0_F0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_labels_words_are_cut_where_a_character_ends() {
        let at = FxVec3::from_ints(1, 0, 2);
        assert_eq!(Mark::label(at, "short", 1).kept(), Mark::label(at, "short", 1));
        let long = "é".repeat(40); // 80 bytes, two a character
        match Mark::label(at, long, 1).kept().shape {
            MarkShape::Label(_, words) => assert_eq!(words, "é".repeat(32)),
            other => panic!("{other:?}"),
        }
        let odd = format!("a{}", "é".repeat(40)); // a character ends at 63, not 64
        match Mark::label(at, odd, 1).kept().shape {
            MarkShape::Label(_, words) => assert_eq!(words.len(), 63),
            other => panic!("{other:?}"),
        }
        assert_eq!(Mark::circle(at, Fx::from_int(5), 2).kept(), Mark::circle(at, Fx::from_int(5), 2));
    }
}
