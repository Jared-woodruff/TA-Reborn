//! What a module's computer player said (the contract's `voice`), kept until the game takes it:
//! answers to its allies' signals and lines of its own, within the voice's allowances
//! ([`SAID_A_CALL`] in a call, [`SAID_A_MINUTE`] in a minute of battle, counted in ticks: the same
//! on every computer). What the game does not take (a battle played without anyone to hear it)
//! is kept to the last [`PENDING_MAX`].

use std::collections::VecDeque;

use ta_ai_api::voice::{SAID_A_CALL, SAID_A_MINUTE};
use ta_ai_api::{Answer, Line};

/// A minute of battle, in ticks.
const MINUTE: u64 = 60 * 30;
/// Answers, and lines, kept for the game at most.
pub const PENDING_MAX: usize = 64;

#[derive(Debug, Default)]
pub(crate) struct Voice {
    /// Things said in the call under way, and the ticks of those said in the last minute.
    this_call: usize,
    said_at: VecDeque<u64>,
    answers: VecDeque<Answer>,
    lines: VecDeque<Line>,
    /// Things said past the allowances in the call under way, and all told.
    not_heard_now: usize,
    not_heard: u64,
}

impl Voice {
    /// A call begins.
    pub(crate) fn begin(&mut self) {
        self.this_call = 0;
        self.not_heard_now = 0;
    }

    /// Whether something said at `tick` is within the allowances (counted if it is, and if not).
    fn room(&mut self, tick: u64) -> bool {
        while self.said_at.front().is_some_and(|&t| t + MINUTE <= tick) {
            self.said_at.pop_front();
        }
        if self.this_call >= SAID_A_CALL || self.said_at.len() >= SAID_A_MINUTE {
            self.not_heard_now += 1;
            self.not_heard += 1;
            return false;
        }
        self.this_call += 1;
        self.said_at.push_back(tick);
        true
    }

    pub(crate) fn answer(&mut self, tick: u64, answer: Answer) {
        if self.room(tick) {
            keep(&mut self.answers, answer);
        }
    }

    pub(crate) fn say(&mut self, tick: u64, line: Line) {
        if self.room(tick) {
            keep(&mut self.lines, line);
        }
    }

    pub(crate) fn take_answers(&mut self) -> Vec<Answer> {
        self.answers.drain(..).collect()
    }

    pub(crate) fn take_lines(&mut self) -> Vec<Line> {
        self.lines.drain(..).collect()
    }

    /// Things said past the allowances in the call under way.
    pub(crate) fn not_heard_now(&self) -> usize {
        self.not_heard_now
    }

    /// Things said past the allowances all told.
    pub(crate) fn not_heard(&self) -> u64 {
        self.not_heard
    }
}

fn keep<T>(kept: &mut VecDeque<T>, item: T) {
    if kept.len() == PENDING_MAX {
        kept.pop_front();
    }
    kept.push_back(item);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_ai_api::Audience;

    fn line(key: &str) -> Line {
        Line { to: Audience::Allies, key: key.to_string(), blanks: Vec::new() }
    }

    #[test]
    fn a_call_says_four_things_and_a_minute_twelve() {
        let mut voice = Voice::default();
        // (The start, at tick 0: an answer and five lines, of which four are heard.)
        voice.begin();
        voice.answer(0, Answer::Attacking { to: 1 });
        for k in 0..5 {
            voice.say(0, line(&format!("start{k}")));
        }
        assert_eq!((voice.not_heard_now(), voice.take_answers().len(), voice.take_lines().len()), (2, 1, 3));
        // (Thinks every 15 ticks, six lines each: four heard while the minute has room, eight more.)
        let mut heard = Vec::new();
        for think in 1..=4u64 {
            voice.begin();
            for k in 0..6 {
                voice.say(think * 15, line(&format!("t{think}k{k}")));
            }
            heard.push(voice.take_lines().len());
        }
        assert_eq!(heard, [4, 4, 0, 0]);
        assert_eq!(voice.not_heard(), 2 + 2 + 2 + 6 + 6);
        // (A minute after the start, its four have left the minute: four more.)
        voice.begin();
        for k in 0..6 {
            voice.say(MINUTE, line(&format!("later{k}")));
        }
        assert_eq!(voice.take_lines().len(), 4);
        // (And one tick before the first think's leave it, nothing.)
        voice.begin();
        voice.say(MINUTE + 14, line("early"));
        assert!(voice.take_lines().is_empty());
        voice.begin();
        voice.say(MINUTE + 15, line("on time"));
        assert_eq!(voice.take_lines()[0].key, "on time");
    }

    #[test]
    fn what_the_game_does_not_take_is_kept_to_the_last_64() {
        let mut voice = Voice::default();
        for k in 0..100u64 {
            voice.begin();
            voice.say(k * MINUTE, line(&k.to_string()));
        }
        let lines = voice.take_lines();
        assert_eq!(lines.len(), PENDING_MAX);
        assert_eq!((lines[0].key.as_str(), lines[63].key.as_str()), ("36", "99"));
        assert!(voice.take_lines().is_empty());
    }
}
