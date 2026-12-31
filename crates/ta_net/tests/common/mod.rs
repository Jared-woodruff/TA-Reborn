//! What the network's tests share: how long they wait, and for what.
#![allow(dead_code)] // (Each test program uses its part.)

use std::time::{Duration, Instant};

/// The longest a test waits for another thread or a socket: a release's test machines run a
/// thousand tests on four cores, where five seconds were at times too few. Every wait ends as
/// soon as what it is for has happened, so nothing is slower for it.
pub const PATIENCE: Duration = Duration::from_secs(120);

/// Waits until `done`, asking again every millisecond.
#[track_caller]
pub fn until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "what the test waits for never came");
        std::thread::sleep(Duration::from_millis(1));
    }
}
