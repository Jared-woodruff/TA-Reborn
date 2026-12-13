//! A Mac's loop waits a moment after each frame, for the mouse and the keys (issue #154).
//!
//! On macOS winit runs inside AppKit's run loop and draws a frame from the loop's observer just
//! before the loop waits. With frames asked for all the time (`ControlFlow::Poll`, and a redraw
//! asked for every time round), the loop found its own wake-ups waiting whenever it came to wait
//! (its timer, set due at once, and the redraw's wake-up), and the window server's port, which
//! brings the mouse and the keys, waited behind them: a click took one to three seconds, or was
//! lost when the pointer moved on. So after each frame the loop waits a little: what comes
//! meanwhile is handled at once, and the next frame starts when the wait is over. The wait counts
//! from the end of the frame: counted from its start, a frame longer than the wait left none, and
//! the clicks were as slow as before. (The issue's reporter found and tried it.) A plain schedule,
//! here so that every platform's tests hold it.

use std::time::{Duration, Instant};

/// The longest wait: 60 Hz's, as the reporter tried it.
const LONGEST: Duration = Duration::from_millis(5);

/// The shortest, on the fastest displays.
const SHORTEST: Duration = Duration::from_millis(1);

/// The wait after a frame on a display refreshing `refresh` times a thousand seconds (`None`: not
/// known): three tenths of a refresh (5 ms at 60 Hz, 2.5 ms at 120 Hz), between 1 ms and 5 ms. A
/// frame in step with the display keeps its rate as long as its own work leaves room for the wait.
pub fn wait_for(refresh: Option<u32>) -> Duration {
    refresh.filter(|&mhz| mhz >= 1000).map_or(LONGEST, |mhz| Duration::from_nanos(300_000_000_000 / u64::from(mhz)).clamp(SHORTEST, LONGEST))
}

/// When the last frame ended, and how long the loop waits after one.
pub struct EventGap {
    done: Instant,
    wait: Duration,
}

impl EventGap {
    pub fn new(now: Instant) -> Self {
        Self { done: now, wait: LONGEST }
    }

    /// The window is on a display refreshing `refresh` times a thousand seconds.
    pub fn display(&mut self, refresh: Option<u32>) {
        self.wait = wait_for(refresh);
    }

    /// A frame was drawn, ending `now`.
    pub fn frame_done(&mut self, now: Instant) {
        self.done = now;
    }

    /// While the wait after the last frame lasts: its end, when the next frame starts. The events
    /// handled meanwhile leave it where it is.
    pub fn until(&self, now: Instant) -> Option<Instant> {
        let end = self.done + self.wait;
        (now < end).then_some(end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// A frame longer than the wait still has the whole wait after it (counted from the frame's
    /// start, as first tried, there was none, and clicks still came late).
    #[test]
    fn the_wait_counts_from_the_end_of_the_frame() {
        let start = Instant::now();
        let mut gap = EventGap::new(start);
        let end = start + 20 * MS;
        gap.frame_done(end);
        assert_eq!(gap.until(end), Some(end + 5 * MS));
        assert_eq!(gap.until(end + 5 * MS), None, "the next frame once the wait is over");
    }

    /// Each event handled in the wait wakes the loop, which asks again: the same end, so that the
    /// events do not put the next frame off, nor bring it forward.
    #[test]
    fn events_in_the_wait_leave_its_end_where_it_is() {
        let start = Instant::now();
        let mut gap = EventGap::new(start);
        gap.frame_done(start);
        for after in [0, 1, 2, 4] {
            assert_eq!(gap.until(start + after * MS), Some(start + 5 * MS), "{after} ms after the frame");
        }
        assert_eq!(gap.until(start + 6 * MS), None);
    }

    /// Faster displays wait less, so that their frames keep up with them; never less than a
    /// millisecond, nor more than five.
    #[test]
    fn faster_displays_wait_less() {
        assert_eq!(wait_for(Some(60_000)), 5 * MS);
        assert_eq!(wait_for(Some(59_940)), 5 * MS);
        assert_eq!(wait_for(Some(120_000)), Duration::from_micros(2_500));
        assert_eq!(wait_for(Some(240_000)), Duration::from_micros(1_250));
        assert_eq!(wait_for(Some(500_000)), MS);
        assert_eq!(wait_for(Some(30_000)), 5 * MS);
        assert_eq!(wait_for(None), 5 * MS);
        assert_eq!(wait_for(Some(0)), 5 * MS, "a display that gives no rate");
        // (The window moved onto a 120 Hz display: its frames wait 2.5 ms.)
        let start = Instant::now();
        let mut gap = EventGap::new(start);
        gap.display(Some(120_000));
        gap.frame_done(start);
        assert_eq!(gap.until(start), Some(start + Duration::from_micros(2_500)));
    }
}
