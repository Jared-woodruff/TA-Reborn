//! The credits' song: "The War Reborn" by Hadal Static (© Hadal Static, used with permission in
//! TA Reborn; `assets/reborn/music/NOTICE.txt`), in its second recording, which the credits' film
//! (`credits_show.rs`) plays once, whole, and is cut to. Its cue sheet, `credits/song.toml`
//! (written by `tools/credits/song.py` from the band's recording), says where every beat is, where
//! the song's moments are (the band coming in, the breaks and what comes back after them, the last
//! two strokes) and what the film makes of them: its parts, the cuts between the shots of each and
//! when the doors shut after them.

use std::sync::Arc;

use anyhow::{Context, Result};
use serde::Deserialize;

/// The cue sheet as written. All times are seconds of the song.
#[derive(Clone, Debug, Deserialize)]
pub struct Sheet {
    /// The song in the game's files.
    pub path: String,
    /// Its length.
    pub length: f64,
    /// The level it plays at against the recording (dB; the music volume on top).
    pub gain_db: f32,
    /// Every beat.
    pub beats: Vec<f64>,
    pub moments: Moments,
    /// The film's parts, in order.
    #[serde(rename = "part")]
    pub parts: Vec<Part>,
}

/// The song's moments the film lands on (its scenes' writer, `tools/credits/acts.py`, uses more of them than the game).
#[derive(Clone, Copy, Debug, Deserialize)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Moments {
    /// The first note.
    pub note: f64,
    /// The low hits begin, and end again.
    pub low: f64,
    pub hush: f64,
    /// The band comes in: the film goes through the glass.
    pub band: f64,
    /// The last stroke before the break, and all of it back at once.
    pub pause: f64,
    pub fourth: f64,
    /// The last stroke before one long note; the strokes after it.
    pub held: f64,
    pub fifth: f64,
    /// The last long note; the strokes out of it; the breath; all of it once more.
    pub last_held: f64,
    pub hits: f64,
    pub last_breath: f64,
    pub last: f64,
    /// The last two strokes, and the end.
    #[serde(rename = "final")]
    pub closing: f64,
    #[serde(rename = "final_second")]
    pub closing_second: f64,
    pub stop: f64,
}

/// A part of the film.
#[derive(Clone, Debug, Deserialize)]
pub struct Part {
    pub id: String,
    /// Where each of its shots begins; the last: where the last of them ends.
    pub cuts: Vec<f64>,
    /// When the doors shut after it and when they open on the next.
    pub doors: Option<[f64; 2]>,
}

impl Part {
    /// Where it begins.
    pub fn start(&self) -> f64 {
        self.cuts[0]
    }

    /// Where the last of its shots ends.
    pub fn end(&self) -> f64 {
        self.cuts[self.cuts.len() - 1]
    }

    /// How many shots it has.
    #[cfg(test)]
    pub fn shots(&self) -> usize {
        self.cuts.len() - 1
    }
}

/// The cue sheet built into the game.
const SHEET: &str = include_str!("../credits/song.toml");

impl Sheet {
    pub fn parse(text: &str) -> Result<Sheet> {
        let sheet: Sheet = toml::from_str(text).context("the credits' song's cue sheet")?;
        anyhow::ensure!(sheet.beats.windows(2).all(|w| w[0] < w[1]), "its beats are not in order");
        anyhow::ensure!(!sheet.parts.is_empty(), "it has no parts");
        for part in &sheet.parts {
            anyhow::ensure!(part.cuts.len() > 1 && part.cuts.windows(2).all(|w| w[0] < w[1]) && part.end() <= sheet.length, "the cuts of {} are out of order", part.id);
        }
        Ok(sheet)
    }

    /// The cue sheet: `TA_CREDITS_DIR`'s `song.toml` when there is one (no rebuild), else the
    /// game's own.
    pub fn load() -> Result<Sheet> {
        if let Some(dir) = std::env::var_os("TA_CREDITS_DIR")
            && let Ok(text) = std::fs::read_to_string(std::path::Path::new(&dir).join("song.toml"))
        {
            return Sheet::parse(&text);
        }
        Sheet::parse(SHEET)
    }

    /// The part called `id`.
    pub fn part(&self, id: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }

    /// The song as the audio engine plays it: all of it, at its level.
    pub fn score(&self) -> Arc<ta_audio::Arrangement> {
        Arc::new(ta_audio::Arrangement { spans: vec![(0.0, self.length)], crossfade: 0.0, gain: 10f32.powf(self.gain_db / 20.0) })
    }

    /// The beats from `from` to `to` (both taken in, to a hundredth of a second).
    pub fn beats_in(&self, from: f64, to: f64) -> &[f64] {
        let first = self.beats.partition_point(|&b| b < from - 0.01);
        let last = self.beats.partition_point(|&b| b <= to + 0.01);
        &self.beats[first..last.max(first)]
    }

    /// How long a beat is round `t` (seconds).
    pub fn beat_at(&self, t: f64) -> f64 {
        let i = self.beats.partition_point(|&b| b <= t);
        let (a, b) = (i.saturating_sub(2), (i + 2).min(self.beats.len() - 1));
        if b > a { (self.beats[b] - self.beats[a]) / (b - a) as f64 } else { 0.43 }
    }

    /// The beat nearest to `t`.
    #[cfg(test)]
    pub fn beat_near(&self, t: f64) -> f64 {
        let i = self.beats.partition_point(|&b| b < t);
        match (i.checked_sub(1).map(|p| self.beats[p]), self.beats.get(i)) {
            (Some(before), Some(&after)) if t - before < after - t => before,
            (Some(before), None) => before,
            (_, Some(&after)) => after,
            (None, None) => t,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cue_sheet_reads_and_its_parts_make_the_whole_film() {
        let sheet = Sheet::parse(SHEET).expect("the built-in cue sheet");
        assert_eq!(sheet.path, "music/the_war_reborn.ogg");
        assert!((sheet.length - 202.0).abs() < 0.01);
        // The beats are about as far apart all through as a tune of 136 to 143 a minute has them.
        assert!(sheet.beats.windows(2).all(|w| (0.25..0.65).contains(&(w[1] - w[0]))));
        // Part follows on part: each begins where the last one's doors opened, or where it ended.
        let ids: Vec<&str> = sheet.parts.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["prologue", "one", "two", "three", "four", "space", "five", "six", "finale"]);
        for (a, b) in sheet.parts.iter().zip(&sheet.parts[1..]) {
            let next = match a.doors {
                Some([shut, open]) => {
                    assert!((shut - a.end()).abs() < 1e-6, "{}: its doors shut on its last shot", a.id);
                    // (A world is made behind them; into space, behind the great blast's white.)
                    let long = if b.id == "space" { 0.7..1.0 } else { 1.4..2.8 };
                    assert!(long.contains(&(open - shut)), "{}: the doors {} s", a.id, open - shut);
                    open
                }
                None => a.end(),
            };
            assert!((next - b.start()).abs() < 1e-6, "{} to {}", a.id, b.id);
        }
        // A shot of an act is long enough to read and short enough to be cut to the tune; it begins on a beat.
        for part in sheet.parts.iter().filter(|p| !matches!(p.id.as_str(), "prologue" | "space" | "finale")) {
            for (k, w) in part.cuts.windows(2).enumerate() {
                assert!((2.4..5.3).contains(&(w[1] - w[0])), "{} {k}: {} s", part.id, w[1] - w[0]);
                assert!((sheet.beat_near(w[0]) - w[0]).abs() < 0.2, "{} {k} begins at {}", part.id, w[0]);
            }
        }
        let m = &sheet.moments;
        assert_eq!(sheet.part("prologue").unwrap().end(), m.band);
        assert_eq!((sheet.part("three").unwrap().end(), sheet.part("four").unwrap().start()), (m.pause, m.fourth));
        assert_eq!(sheet.part("four").unwrap().end(), m.held);
        assert_eq!(sheet.part("space").unwrap().end(), m.fifth);
        assert_eq!(sheet.part("finale").unwrap().start(), m.last_held);
        assert!(m.note < m.low && m.low < m.hush && m.hush < m.band && m.last_held < m.hits && m.hits < m.last_breath && m.last_breath < m.last);
        assert!(m.last < m.closing && m.closing < m.closing_second && m.closing_second < m.stop && m.stop < sheet.length);
        assert_eq!(sheet.beats_in(m.last, m.stop).first(), Some(&m.last));
    }

    /// The song the game ships decodes as the cue sheet has it: as long, its strokes where it says.
    #[test]
    fn the_shipped_song_is_the_cue_sheets() {
        let sheet = Sheet::parse(SHEET).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/reborn").join(&sheet.path);
        let bytes = std::fs::read(&path).expect("the song beside the game's own maps");
        let song = ta_audio::decode::decode_music(bytes, Some("ogg")).expect("it decodes");
        let rate = song.sample_rate() as f64;
        let seconds = song.frames() as f64 / rate;
        assert!((seconds - sheet.length).abs() < 0.03, "{seconds} s against {}", sheet.length);
        // The low end alone (under 130 Hz: the kick and the bass): four one-pole low-passes in turn.
        let alpha = (std::f64::consts::TAU * 130.0 / rate) as f32;
        let mut y = [0.0f32; 4];
        let low: Vec<f32> = song
            .samples()
            .chunks(2)
            .map(|f| {
                let mut x = 0.5 * (f[0] + f[1]);
                for v in &mut y {
                    *v += alpha * (x - *v);
                    x = *v;
                }
                x
            })
            .collect();
        let bass = |from: f64, to: f64| {
            let s = &low[(from * rate) as usize..(to * rate) as usize];
            (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
        };
        // Where a stroke is said to be, the low end is far louder just after than just before.
        let m = &sheet.moments;
        for (name, t) in [("low", m.low), ("band", m.band), ("fourth", m.fourth), ("fifth", m.fifth), ("hits", m.hits), ("last", m.last), ("closing", m.closing)] {
            let (before, after) = (bass(t - 0.07, t - 0.01), bass(t + 0.01, t + 0.07));
            assert!(after > 1.8 * before, "{name} at {t}: {before} before, {after} after");
        }
        let level = |from: f64, to: f64| {
            let s = &song.samples()[(from * rate) as usize * 2..(to * rate) as usize * 2];
            (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
        };
        assert!(level(m.stop + 0.25, m.stop + 0.6) < 0.15 * level(m.stop - 0.5, m.stop - 0.1), "the song stops");
    }

    /// The song played as the film's score by the audio engine's own mixer, from the middle of it:
    /// the recording's own frames, at its level.
    #[test]
    fn the_engine_plays_the_song_as_it_is() {
        let sheet = Sheet::parse(SHEET).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/reborn").join(&sheet.path);
        let bytes = std::fs::read(&path).expect("the song");
        let song = ta_audio::decode::decode_music(bytes.clone(), Some("ogg")).expect("it decodes");
        let rate = song.sample_rate();
        assert_eq!(rate, 48_000);
        let score = sheet.score();
        let mut source = ta_audio::MemorySource::new();
        source.insert(&sheet.path, bytes);
        let bank = Arc::new(ta_audio::SoundBank::new(Arc::new(source)));
        let settings = ta_audio::AudioSettings { master: 1.0, effects: 1.0, voice: 1.0, music: 1.0, ..Default::default() };
        let mut engine = ta_audio::AudioEngine::new_offline(settings, bank, rate);
        engine.music_mut().hush(0.0);
        let from = 90.0;
        assert!(engine.music_mut().play_score(&sheet.path, score.clone(), from, 0.0));
        engine.update(0.0);
        let mut out = vec![0.0f32; rate as usize * 2 * 2];
        for chunk in out.chunks_mut(1600) {
            engine.render_offline(chunk);
            engine.update(chunk.len() as f32 / 2.0 / rate as f32);
        }
        let first = (from * rate as f64).round() as usize;
        let worst = (0..out.len() / 2).map(|i| (out[i * 2] - song.samples()[(first + i) * 2] * score.gain).abs()).fold(0.0f32, f32::max);
        assert!(worst < 2e-4, "{worst} off the recording");
        assert!(out.iter().any(|v| v.abs() > 0.1), "and it plays");
    }
}
