//! Cutscene playback (TA's Smacker `.ZRB` movies) shown through egui.
//!
//! The audio track is decoded up front on a worker thread (a few hundred milliseconds in
//! release builds) and handed to the audio engine as one sound; video frames are then
//! decoded on demand in step with the interface's clock, the wall clock for a player (so
//! picture and sound stay in sync) and the capture's own in a capture (`TA_CAPTURE_FPS`: the
//! intro's room moves on that, and so does the film on its tube).

use std::sync::mpsc;
use std::time::Duration;

use ta_video::SmackerVideo;

pub struct MoviePlayer {
    video: SmackerVideo,
    texture: Option<egui::TextureHandle>,
    audio_rx: Option<mpsc::Receiver<Option<ta_audio::SoundData>>>,
    /// When it started, on the interface's clock (seconds).
    started: Option<f64>,
    shown_frame: usize,
    pub finished: bool,
    name: String,
    /// Frames go to the intro room's tube (see `take_frame`), not to a texture of their own.
    pub for_room: bool,
    fresh: Option<(u32, u32, Vec<u8>)>,
}

impl MoviePlayer {
    /// Opens a movie from the install's `Data` folder (loose files, not in archives).
    pub fn open(bytes: Vec<u8>, name: &str) -> Option<MoviePlayer> {
        let video = SmackerVideo::open(bytes.clone()).map_err(|e| log::warn!("movie {name}: {e}")).ok()?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(decode_audio(bytes));
        });
        Some(MoviePlayer { video, texture: None, audio_rx: Some(rx), started: None, shown_frame: usize::MAX, finished: false, name: name.to_string(), for_room: false, fresh: None })
    }

    /// Advances playback to `now` (seconds, the interface's clock); call every frame. Starts the
    /// soundtrack once decoded: a capture (`capturing`) waits for it, so that the movie starts on the
    /// same frame every time.
    pub fn update(&mut self, ctx: &egui::Context, audio: &mut crate::audio::GameAudio, now: f64, capturing: bool) {
        if self.finished {
            return;
        }
        if let Some(rx) = &self.audio_rx {
            let decoded = if capturing { rx.recv().map_err(|_| mpsc::TryRecvError::Disconnected) } else { rx.try_recv() };
            match decoded {
                Ok(Some(sound)) => audio.play_movie_audio(&self.name, sound),
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {}
                Err(mpsc::TryRecvError::Empty) => return,
            }
            self.audio_rx = None;
            self.started = Some(now);
        }
        self.show_frame_at(ctx, now);
    }

    /// The picture due at `now`, once it has started; past its last, finished.
    fn show_frame_at(&mut self, ctx: &egui::Context, now: f64) {
        let Some(start) = self.started else { return };
        let frame_time = self.video.frame_duration().max(Duration::from_millis(1));
        let target = ((now - start).max(0.0) / frame_time.as_secs_f64()) as usize;
        if target >= self.video.frame_count() {
            self.finished = true;
            return;
        }
        // Decode up to the frame due now (skipping display of late frames).
        let mut latest = None;
        while self.video.position() <= target {
            match self.video.next_frame() {
                Ok(Some(f)) => latest = Some(f),
                Ok(None) => {
                    self.finished = true;
                    break;
                }
                Err(e) => log::debug!("movie frame error: {e}"),
            }
        }
        if let Some(f) = latest {
            if self.for_room {
                self.fresh = Some((f.width, f.display_height(), f.to_rgba()));
                self.shown_frame = target;
                return;
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([f.width as usize, f.display_height() as usize], &f.to_rgba());
            match &mut self.texture {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.texture = Some(ctx.load_texture("movie", img, egui::TextureOptions::LINEAR)),
            }
            self.shown_frame = target;
        }
    }

    /// The newest frame since the last call (width, height, RGBA), when playing for the room.
    pub fn take_frame(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        self.fresh.take()
    }

    /// A picture is showing (the soundtrack has started and the movie has not ended).
    pub fn showing(&self) -> bool {
        self.started.is_some() && !self.finished && self.shown_frame != usize::MAX
    }

    /// Draws the movie letterboxed to fill the screen.
    pub fn draw(&self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
        if let Some(t) = &self.texture {
            let size = t.size_vec2();
            let scale = (rect.width() / size.x).min(rect.height() / size.y);
            let r = egui::Rect::from_center_size(rect.center(), size * scale);
            ui.painter().image(t.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
    }
}

fn decode_audio(bytes: Vec<u8>) -> Option<ta_audio::SoundData> {
    // A movie is decoded as a whole soundtrack. Per-chunk limits in ta_video alone do
    // not bound repeated, highly compressed chunks in a damaged or custom movie.
    const MAX_SAMPLES: usize = (256 << 20) / std::mem::size_of::<f32>();
    decode_audio_with_limit(bytes, MAX_SAMPLES)
}

fn decode_audio_with_limit(bytes: Vec<u8>, max_samples: usize) -> Option<ta_audio::SoundData> {
    let mut v = SmackerVideo::open(bytes).ok()?;
    let info = v.audio_tracks().first()?.clone();
    let mut samples: Vec<f32> = Vec::new();
    // (A damaged frame is passed over, its sound's place kept: silence as long as a frame lasts,
    // so that the sound after it keeps its time with the pictures, which go on at their pace.
    // The decoder goes on with the next frame. It moves on a frame each call, so the movie ends
    // within its frames; the bound is for one that did not.)
    let gap = ((v.frame_duration().as_secs_f64() * f64::from(info.sample_rate)).round() as usize).saturating_mul(usize::from(info.channels));
    for _ in 0..=v.frame_count() {
        let track = match v.next_frame() {
            Ok(Some(f)) => f.audio.into_iter().next(),
            Ok(None) => break,
            Err(e) => {
                log::debug!("movie soundtrack: {e}");
                Some(vec![0; gap])
            }
        };
        if let Some(track) = track {
            if track.len() > max_samples.saturating_sub(samples.len()) {
                log::warn!("movie soundtrack exceeds the decoded audio memory limit; playing silently");
                return None;
            }
            // Keep geometric growth within the cap and return silence if allocation fails.
            let needed = samples.len() + track.len();
            if needed > samples.capacity() {
                let capacity = needed.max(samples.capacity().saturating_mul(2)).min(max_samples);
                samples.try_reserve_exact(capacity - samples.len()).ok()?;
            }
            samples.extend(track.iter().map(|&s| s as f32 / 32768.0));
        }
    }
    ta_audio::SoundData::new(info.sample_rate, info.channels, samples).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each nine-byte chunk expands to a caller-selected number of silent 8-bit samples.
    /// Four absent video trees encode a black 4x4 picture without a video payload.
    fn silent_movie(frames: u32, samples_per_frame: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; 104];
        bytes[..4].copy_from_slice(b"SMK2");
        for (offset, value) in [(4, 4), (8, 4), (12, frames), (16, 100),
            (24, samples_per_frame), (52, 1), (72, 0xC000_5622)]
        {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        for _ in 0..frames { bytes.extend_from_slice(&12u32.to_le_bytes()); }
        bytes.extend(std::iter::repeat_n(2, frames as usize)); // audio track 0
        bytes.push(0); // absent Huffman trees
        for _ in 0..frames {
            bytes.extend_from_slice(&9u32.to_le_bytes());
            bytes.extend_from_slice(&samples_per_frame.to_le_bytes());
            bytes.extend_from_slice(&[0; 4]); // silent chunk + alignment
        }
        bytes
    }

    /// A movie's pictures keep to the clock they are given, from when it starts: the one due is
    /// shown however long the frames between took (a capture's take what they take), the rest passed
    /// over, and it ends with its last.
    #[test]
    fn a_movie_keeps_to_the_clock_it_is_given() {
        // (Four pictures, a tenth of a second each.)
        let mut movie = MoviePlayer::open(silent_movie(4, 8), "test").expect("a movie");
        movie.for_room = true;
        let ctx = egui::Context::default();
        movie.show_frame_at(&ctx, 100.0);
        assert!(!movie.showing() && movie.take_frame().is_none(), "not started");
        movie.started = Some(5.0);
        for (now, shown, fresh) in [(5.0, 0, true), (5.05, 0, false), (5.25, 2, true), (5.31, 3, true)] {
            movie.show_frame_at(&ctx, now);
            assert!(movie.showing() && !movie.finished);
            assert_eq!((movie.shown_frame, movie.take_frame().is_some()), (shown, fresh), "at {now}");
        }
        movie.show_frame_at(&ctx, 5.45);
        assert!(movie.finished && !movie.showing());
    }

    /// A damaged frame loses its own sound alone: the frames after it are heard (the first
    /// error ended the soundtrack, and the rest of the movie played silent), and at their time,
    /// the damaged frame's place kept in silence as long as a frame lasts (left out, the rest
    /// came early, by a frame's sound for every damaged frame).
    #[test]
    fn a_damaged_frame_does_not_silence_the_rest_of_a_movie() {
        let mut bytes = silent_movie(4, 8);
        // Frame 1's audio chunk claims 2 bytes, less than its own length field.
        let frames = 104 + 4 * 4 + 4 + 1;
        bytes[frames + 12..frames + 16].copy_from_slice(&2u32.to_le_bytes());
        // (100 ms a frame at 22,050 a second: 2,205 samples.)
        let gap = (SmackerVideo::open(bytes.clone()).unwrap().frame_duration().as_secs_f64() * 22_050.0).round() as usize;
        assert_eq!(gap, 2205);
        let sound = decode_audio_with_limit(bytes, 1 << 16).expect("a soundtrack");
        assert_eq!(sound.frames(), 3 * 8 + gap, "frames 0, 2 and 3 heard, frame 1's place kept");
    }

    #[test]
    fn movie_audio_limits_total_pcm_across_small_compressed_frames() {
        let bytes = silent_movie(3, 8);
        assert!(bytes.len() < 200);
        let sound = decode_audio_with_limit(bytes.clone(), 24).unwrap();
        assert_eq!((sound.frames(), sound.channels(), sound.sample_rate()), (24, 1, 22_050));
        assert!(sound.samples().iter().all(|s| *s == 0.0));
        assert!(decode_audio_with_limit(bytes.clone(), 23).is_none(),
            "the final frame must not grow the soundtrack past its aggregate limit");
        assert!(decode_audio_with_limit(bytes, 7).is_none(),
            "a single oversized chunk must not enter the accumulation buffer");
    }
}
