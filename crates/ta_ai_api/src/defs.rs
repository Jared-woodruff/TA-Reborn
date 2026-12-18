//! How unit types move, how weapons fly and the category sets units and weapons are sorted by:
//! the simulation's own types (`ta_sim` re-exports them where they were).

/// How a unit type moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locomotion {
    /// Buildings and other units that never move.
    Static,
    /// Walkers and tracked/wheeled vehicles (may go underwater up to their max depth).
    Ground,
    /// Hovercraft: land and water surface.
    Hover,
    /// Ships and submarines: water only.
    Naval,
    Air,
}

/// How a projectile moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trajectory {
    /// Straight line at constant speed (lasers, plasma bolts, D-gun).
    Straight,
    /// Affected by gravity (cannons, artillery).
    Ballistic,
    /// Steers towards its target (missiles, torpedoes).
    Guided,
    /// Released from aircraft and falls (bombs).
    Dropped,
}

/// A set of `Category`-style tokens (`Category`, `BadTargetCategory`): a bit for each distinct
/// token of the game data's `Category` lines, numbered as they first appear, up to
/// [`CategorySet::CAPACITY`] of them (stock TA uses 54; mods add their own). Fixed size and
/// `Copy`, so testing a target against a unit's list costs a few instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CategorySet([u64; CategorySet::WORDS]);

impl CategorySet {
    /// Its words of 64 tokens.
    pub const WORDS: usize = 4;
    /// Distinct tokens a game's data can use.
    pub const CAPACITY: usize = CategorySet::WORDS * 64;
    pub const EMPTY: CategorySet = CategorySet([0; CategorySet::WORDS]);

    /// Adds token number `bit`; false (and nothing added) past the capacity.
    pub fn insert(&mut self, bit: usize) -> bool {
        let Some(word) = self.0.get_mut(bit / 64) else { return false };
        *word |= 1 << (bit % 64);
        true
    }

    pub fn contains(&self, bit: usize) -> bool {
        self.0.get(bit / 64).is_some_and(|w| w & 1 << (bit % 64) != 0)
    }

    /// Whether the two sets share a token.
    #[inline]
    pub fn intersects(&self, other: &CategorySet) -> bool {
        self.0.iter().zip(&other.0).fold(0, |m, (a, b)| m | a & b) != 0
    }

    /// Whether this set has every token of `other`.
    #[inline]
    pub fn contains_all(&self, other: &CategorySet) -> bool {
        self.0.iter().zip(&other.0).all(|(a, b)| a & b == *b)
    }

    pub fn is_empty(&self) -> bool {
        *self == CategorySet::EMPTY
    }

    /// The set from its words (token `n` is bit `n % 64` of word `n / 64`), as
    /// [`CategorySet::words`] gives them.
    pub const fn from_words(words: [u64; CategorySet::WORDS]) -> CategorySet {
        CategorySet(words)
    }

    /// Its words: token `n` is bit `n % 64` of word `n / 64`.
    pub const fn words(&self) -> [u64; CategorySet::WORDS] {
        self.0
    }
}
