//! The arithmetic every machine of a game does alike: fixed-point numbers, table trigonometry
//! ([`fixed`]) and seeded random numbers ([`rng`]). The simulation (`ta_sim`, which re-exports
//! both modules as its own) and the computer players compute with nothing else, so a game reaches
//! the same state everywhere.
//!
//! Licensed MIT OR Apache-2.0 (the game itself is GPL-3.0-or-later): a computer player made as a
//! mod builds on it under whatever licence its author chooses.

pub mod fixed;
pub mod rng;

pub use fixed::{Fx, FxVec3};
pub use rng::Rng;
