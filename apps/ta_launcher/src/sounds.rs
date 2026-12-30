//! The launcher's sounds: TA's own interface sounds from the player's install (the buttons,
//! the tabs, the big Play button, as TA's menus had them; `gamedata/allsound.tdf`), and its
//! music: TA's calmer tracks (the briefing's drone, the building music; or the player's own,
//! as the settings have it), quietly, at a share of the music volume. The music fades in as
//! the launcher opens, out while the game plays or the launcher is minimised, and back after.
//! The install's archives are opened on a thread of their own, so the launcher shows at once
//! and the sounds join a moment later; with no install, or the settings off, it stays silent.
//! A track plays on by itself: the interface is woken for the music only as it ends (its length
//! read as it starts), never drawn over and over for it.
//!
//! The sound device's stream runs only while there is something to play, or may be at any moment
//! (someone at the launcher): for as long as a program streams, silence too, the computer does not
//! go to sleep by itself. With the launcher's sounds and music both off, no device is opened.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ta_audio::{AudioEngine, AudioSettings, Bus, Mood, MusicConfig, PlayParams, Priority, SoundBank, SoundData, SoundHandle, SoundSource, UiSounds};
use ta_ui::settings::Volume;
use ta_vfs::Vfs;

/// Seconds the music takes to fade in or out.
const FADE: f32 = 1.6;

/// Seconds with nobody at the computer (no key, no mouse, in any window: [`last_input`]) after which
/// the music fades out, to come back once the launcher is touched: one left open does not play all
/// night.
const UNTOUCHED: f64 = 600.0;

/// Seconds the device's stream runs on after what last needed it, or a touch: the next click is
/// heard at once, and its sound has long ended when the stream stops.
const LINGER: f64 = 20.0;

/// Seconds the music plays as loud as the game plays it once MUSIC has been set ([`Sounds::hear`]).
const HEARD: f64 = 4.0;

/// When the computer was last touched, whatever window it was for, as the system counts its time
/// (Windows); None elsewhere, where only the launcher's own input tells of anyone, and in tests.
fn last_input() -> Option<u32> {
    #[cfg(all(windows, not(test)))]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if unsafe { GetLastInputInfo(&mut last) }.as_bool() {
            return Some(last.dwTime);
        }
    }
    None
}

/// The launcher's music: TA's calmer tracks, the briefing's drone and the building music,
/// shuffled, coming and going slowly.
fn playlist() -> MusicConfig {
    let mut config = MusicConfig { crossfade: 4.0, fade_in: 4.0, gap: 4.0, shuffle: true, ..Default::default() };
    config.playlists.briefing = [17, 11, 12, 13, 14, 15, 16].into_iter().map(ta_audio::music::TrackRef::Number).collect();
    config
}

/// How loud the music is now (a share of what it is set to), eased toward where it should be.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MusicFade {
    pub level: f32,
}

impl MusicFade {
    /// `dt` seconds on toward `target`, over [`FADE`] seconds for the whole way.
    pub fn step(&mut self, target: f32, dt: f32) {
        let step = (dt.max(0.0) / FADE).min(1.0);
        self.level += (target - self.level).clamp(-step, step);
    }
}

/// The install's archives, opened, and its interface sounds.
type Opened = Option<(Arc<Vfs>, UiSounds)>;

/// When the music next needs the engine looked at, if it does (`None`: it plays on by itself
/// until something else asks for a frame). Fading in or out: smoothly. A track playing: once it
/// is due to end (`playing`: the seconds left; `None` within it: not known), a second at a time
/// once it is (its end may come a little late), and now and then meanwhile (a track that fails
/// mid-way, a device gone), more often when how long it has left is not known. None playing
/// (`silent_for` so long): a second at a time, as the gap between two tracks runs out (the
/// engine takes at most a second of its clock a look); seldom once it has gone on (no device,
/// no track that reads).
fn music_wake(fading: bool, on: bool, playing: Option<Option<f64>>, silent_for: Duration) -> Option<Duration> {
    if fading {
        return Some(Duration::from_millis(50));
    }
    if !on {
        return None;
    }
    let seconds = match playing {
        Some(Some(left)) => (left + 0.25).clamp(1.0, 30.0),
        Some(None) => 5.0,
        None if silent_for < Duration::from_secs(15) => 1.0,
        None => 5.0,
    };
    Some(Duration::from_secs_f64(seconds))
}

/// How long a track plays (seconds), from its file: a VFS path from `source`, or `file:` and a
/// path (the player's own music). `None` when it cannot be told.
fn track_seconds(source: &dyn SoundSource, track: &str) -> Option<f64> {
    match track.strip_prefix("file:") {
        Some(file) => ta_audio::length::file_seconds(Path::new(file)),
        None => source.read(track).as_deref().and_then(ta_audio::length::seconds),
    }
}

/// The length of the track playing, read on a thread of its own as it starts (a track is read
/// whole to tell it): the music is looked at again as it ends.
#[derive(Default)]
struct TrackLength {
    /// The track measured, and its length (`None`: it cannot be told).
    known: Option<(String, Option<f64>)>,
    /// The track being measured.
    measuring: Option<(String, Receiver<Option<f64>>)>,
}

impl TrackLength {
    /// `track`'s length: `None` while it is being measured (a frame is asked for once it is),
    /// `Some(None)` when it cannot be told.
    fn of(&mut self, track: &str, source: &Arc<dyn SoundSource>, ctx: &egui::Context) -> Option<Option<f64>> {
        if let Some((measured, rx)) = &self.measuring {
            // (A measure that went wrong cannot tell it.)
            let length = match rx.try_recv() {
                Ok(length) => Some(length),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
            };
            if let Some(length) = length {
                self.known = Some((measured.clone(), length));
                self.measuring = None;
            }
        }
        if let Some((measured, length)) = &self.known
            && measured == track
        {
            return Some(*length);
        }
        if self.measuring.as_ref().is_none_or(|(measured, _)| measured != track) {
            let (tx, rx) = channel();
            let (source, path, ctx) = (source.clone(), track.to_string(), ctx.clone());
            let spawned = std::thread::Builder::new().name("music length".into()).spawn(move || {
                let _ = tx.send(track_seconds(source.as_ref(), &path));
                ctx.request_repaint();
            });
            match spawned {
                Ok(_) => self.measuring = Some((track.to_string(), rx)),
                Err(e) => {
                    log::warn!("launcher music: {e}");
                    self.known = Some((track.to_string(), None));
                    return Some(None);
                }
            }
        }
        None
    }
}

/// A piece of music listened to: once the launcher's own has faded out, playing since when (the sounds' clock).
struct Listening {
    name: String,
    playing: Option<(SoundHandle, f64)>,
}

/// How much quicker than otherwise the launcher's own music fades out for it.
const MAKES_WAY: f32 = 3.0;

pub struct Sounds {
    /// The install's archives being opened, and its interface sounds read.
    loading: Option<JoinHandle<Opened>>,
    playing: Option<(AudioEngine, UiSounds)>,
    /// `--film`: the sounds are named for the film's sound log, never played.
    filming: bool,
    named: Option<UiSounds>,
    /// When the sounds began, and how many seconds ago as of this frame: the clock they go by.
    /// It goes on while nothing is drawn (the window minimised), when egui's stands still.
    began: Instant,
    now: f64,
    /// The volumes last applied, and the share of the music's that was.
    applied: Option<(ta_config::Audio, f32)>,
    /// The music: how loud it is now, whether a playlist is asked for, a track skip asked for.
    music: MusicFade,
    music_on: bool,
    skip: bool,
    /// Until when the music plays as loud as in the game, its volume just set.
    heard_until: f64,
    /// A piece of music listened to in place of the launcher's own ([`Sounds::listen`]), and whether its sound is held.
    listening: Option<Listening>,
    listened_to: bool,
    /// The track playing (a VFS path, or `file:` and a path), and whether the install has
    /// music at all.
    playing_track: Option<String>,
    has_music: bool,
    /// How long the track playing is, and since when none has played (between two tracks).
    length: TrackLength,
    silent_since: Option<Instant>,
    /// When the launcher was last touched, when the computer was last known to be, and when the
    /// device last had something to play; the computer's last input, as last seen, and egui's
    /// time of the last frame drawn whose events were looked at.
    touched: f64,
    present: f64,
    needed: f64,
    last_input: Option<u32>,
    seen: f64,
}

impl Sounds {
    /// Opens the install at `root` (when there is one) for its sounds; `filming`: names them
    /// for the film instead of playing them.
    pub fn start(root: Option<PathBuf>, filming: bool) -> Sounds {
        let loading = root.map(|root| {
            std::thread::spawn(move || {
                let mut vfs = Vfs::new();
                if let Err(e) = vfs.mount_game_dir(&root, "base") {
                    log::warn!("launcher sounds: {e}");
                    return None;
                }
                let ui = UiSounds::load(&vfs).ok()?;
                Some((Arc::new(vfs), ui))
            })
        });
        Sounds { loading, playing: None, filming, named: None, began: Instant::now(), now: 0.0, applied: None, music: MusicFade::default(), music_on: false, skip: false, heard_until: f64::NEG_INFINITY, listening: None, listened_to: false, playing_track: None, has_music: false, length: TrackLength::default(), silent_since: None, touched: 0.0, present: 0.0, needed: f64::NEG_INFINITY, last_input: None, seen: f64::NEG_INFINITY }
    }

    /// The install's sounds are known (or there is no install to know them from).
    pub fn ready(&self) -> bool {
        self.loading.is_none()
    }

    /// `--film`: the sound the interface asked for this frame, by its path in the game's files.
    pub fn take_named(&self, ctx: &egui::Context) -> Option<String> {
        let sound = ta_ui::sound::take(ctx)?;
        self.named.as_ref()?.get(sound.event()).map(ta_audio::sound_path)
    }

    /// Before drawing widgets: finish loading and let them request sounds for this frame.
    pub fn begin_frame(&mut self, ctx: &egui::Context, audio: &ta_config::Audio) {
        if self.loading.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if self.filming {
            if self.loading.as_ref().is_some_and(|l| l.is_finished()) {
                self.named = self.loading.take().and_then(|l| l.join().ok()).flatten().map(|(_, ui)| ui);
            }
            ta_ui::sound::enable(ctx, audio.launcher_sounds && self.named.is_some());
            return;
        }
        if self.loading.as_ref().is_some_and(|l| l.is_finished())
            && let Some(Ok(Some((vfs, ui)))) = self.loading.take().map(|l| l.join())
        {
            let bank = Arc::new(SoundBank::from_vfs(vfs));
            // (Silent to begin with: the music fades in, and the device is opened once there is
            // something to play, see `music`.)
            let quiet = ta_config::Audio { music: 0.0, ..audio.clone() };
            let mut engine = AudioEngine::new_suspended(AudioSettings::from(&quiet), bank);
            engine.set_music_config(playlist());
            engine.music_mut().set_user_tracks(&ta_config::music_files(audio), audio.user_music);
            self.has_music = !engine.music().playlist(Mood::Briefing).is_empty();
            self.playing = Some((engine, ui));
        }
        let on = audio.launcher_sounds && self.playing.is_some();
        ta_ui::sound::enable(ctx, on);
    }

    /// The track playing, if any (a VFS path, or `file:` and a path).
    pub fn now_playing(&self) -> Option<&str> {
        self.playing_track.as_deref()
    }

    /// The install has music the launcher can play.
    pub fn has_music(&self) -> bool {
        self.has_music
    }

    /// Captures (`--show music`): as if `track` played (they are silent).
    pub fn preview_music(&mut self, track: &str) {
        self.has_music = true;
        self.playing_track = Some(track.to_string());
    }

    /// On to the next track.
    pub fn skip_track(&mut self) {
        self.skip = true;
    }

    /// After drawing widgets: this frame's interface sound, played at once.
    pub fn update(&mut self, ctx: &egui::Context, audio: &ta_config::Audio) {
        if self.filming {
            if !audio.launcher_sounds {
                let _ = ta_ui::sound::take(ctx);
            }
            return;
        }
        let sound = ta_ui::sound::take(ctx);
        let Some((engine, ui)) = self.playing.as_mut() else { return };
        if let Some(sound) = sound
            && audio.launcher_sounds
            && let Some(name) = ui.get(sound.event())
        {
            engine.resume();
            engine.play_ui(name, 0.8);
            // (One that came by itself, a notice's: a frame once the device may rest again.)
            self.needed = self.now;
            ctx.request_repaint_after(Duration::from_secs_f64(LINGER));
        }
    }

    /// A volume just set, heard where the launcher has its sounds on: MASTER VOLUME and SOUND EFFECTS on a
    /// shot, UNIT VOICES on a unit's answer; MUSIC on the launcher's own, where it plays, as loud for a moment
    /// as the game plays it. (LAUNCHER MUSIC VOLUME is heard on it as it is.)
    pub fn hear(&mut self, ctx: &egui::Context, audio: &ta_config::Audio, volume: Volume) {
        let Some((engine, _)) = self.playing.as_mut() else { return };
        let bus = match volume {
            Volume::Master | Volume::Effects => Bus::Effects,
            Volume::Voices => Bus::Voice,
            Volume::Music => {
                self.heard_until = self.now + HEARD;
                ctx.request_repaint();
                return;
            }
            Volume::Launcher => return,
        };
        if audio.launcher_sounds {
            engine.resume();
            engine.hear(bus);
            self.needed = self.now;
        }
    }

    /// Whether a piece of music can be listened to: there is a sound device's engine, and the music is not turned down to
    /// nothing.
    pub fn can_listen(&self, audio: &ta_config::Audio) -> bool {
        self.playing.is_some() && audio.master > 0.0 && audio.music > 0.0
    }

    /// Plays the music `name` from its beginning, as loud as the game plays its own, once the launcher's has faded out: that
    /// comes back after it. `sound`: it, where it was not listened to since [`Sounds::forget_listened`].
    pub fn listen(&mut self, ctx: &egui::Context, name: &str, sound: Option<SoundData>) {
        self.stop_listening();
        let Some((engine, _)) = self.playing.as_mut() else { return };
        if let Some(sound) = sound {
            engine.bank().insert(name, sound);
            self.listened_to = true;
        }
        self.listening = Some(Listening { name: name.to_string(), playing: None });
        ctx.request_repaint();
    }

    /// How far into the music listened to it is (seconds); none while none is, 0 until it begins.
    pub fn listened(&self) -> Option<f64> {
        self.listening.as_ref().map(|listening| listening.playing.map_or(0.0, |(_, since)| self.now - since))
    }

    pub fn stop_listening(&mut self) {
        if let (Some(Listening { playing: Some((handle, _)), .. }), Some((engine, _))) = (self.listening.take(), self.playing.as_mut()) {
            engine.stop_with_fade(handle, 0.4);
        }
    }

    /// What was listened to is let go of (it is large), playing or not.
    pub fn forget_listened(&mut self) {
        if !std::mem::take(&mut self.listened_to) {
            return;
        }
        self.stop_listening();
        if let Some((engine, _)) = &self.playing {
            engine.bank().clear();
        }
    }

    /// Every frame, from `logic` (which runs minimised too, when nothing is drawn): the music
    /// follows the settings, keeps `quiet` (the game playing, the launcher minimised) fading in
    /// and out, and goes on to its next track, a frame asked for when that is due ([`music_wake`]);
    /// the device rests once it has had nothing to play for a while ([`LINGER`]).
    pub fn music(&mut self, ctx: &egui::Context, audio: &ta_config::Audio, quiet: bool) {
        self.music_at(self.began.elapsed().as_secs_f64(), ctx, audio, quiet);
    }

    /// [`Sounds::music`], `now` seconds after the sounds began.
    fn music_at(&mut self, now: f64, ctx: &egui::Context, audio: &ta_config::Audio, quiet: bool) {
        if self.filming {
            return;
        }
        let dt = (now - self.now) as f32;
        self.now = now;
        // (Minimised, egui still has the events of the last frame drawn: those count once.)
        let (drawn, events) = ctx.input(|i| (i.time, i.raw.events.iter().any(|e| !matches!(e, egui::Event::Screenshot { .. }))));
        let touched = events && drawn != self.seen;
        self.seen = drawn;
        if touched {
            self.touched = now;
        }
        // (Someone at work in another window may be listening: their input counts for the music.)
        let last_input = last_input();
        if touched || last_input != self.last_input {
            self.present = now;
        }
        self.last_input = last_input;
        let Some((engine, _)) = self.playing.as_mut() else { return };
        // The player's own music turned on or off, or its folder changed: its tracks again.
        if self.applied.as_ref().is_some_and(|(applied, _)| applied.user_music != audio.user_music || applied.music_folder != audio.music_folder) {
            engine.music_mut().set_user_tracks(&ta_config::music_files(audio), audio.user_music);
            self.has_music = !engine.music().playlist(Mood::Briefing).is_empty();
        }
        // The music: faded toward its share of the music volume, or out (and stopped once
        // silent); a playlist asked for as it comes back.
        if quiet && let Some(Listening { playing: Some((handle, _)), .. }) = self.listening.take() {
            engine.stop_with_fade(handle, 0.4);
        }
        let listening = self.listening.is_some();
        let quiet = quiet || listening || now - self.present > UNTOUCHED;
        let heard = now < self.heard_until && !listening;
        let share = if heard { 1.0 } else { audio.launcher_music_volume.clamp(0.0, 1.0) };
        let target = if audio.launcher_music && !quiet && self.has_music { share } else { 0.0 };
        self.music.step(target, if heard { dt * 6.0 } else if listening { dt * MAKES_WAY } else { dt });
        if heard {
            ctx.request_repaint_after(Duration::from_secs_f64(self.heard_until - now));
        }
        if target > 0.0 && !self.music_on {
            engine.set_mood(Mood::Briefing);
            self.music_on = true;
        } else if target <= 0.0 && self.music.level <= 0.0 && self.music_on {
            engine.music_mut().stop_with_fade(0.0);
            self.music_on = false;
        }
        if std::mem::take(&mut self.skip) && self.music_on {
            engine.music_mut().skip();
        }
        // The device: awake for the music, and with the sounds on for whoever is at the launcher.
        if self.music_on || listening {
            self.needed = now;
        }
        let idle = now - if audio.launcher_sounds { self.needed.max(self.touched) } else { self.needed };
        if idle < LINGER {
            engine.resume();
        }
        // (The launcher's own out, what is listened to is as loud as the game's.)
        let share = if listening && !self.music_on { 1.0 } else { self.music.level };
        if self.applied.as_ref().is_none_or(|(applied, was)| applied != audio || *was != share) {
            engine.apply_config(&ta_config::Audio { music: audio.music * share, ..audio.clone() });
            self.applied = Some((audio.clone(), share));
        }
        // The music listened to, once the launcher's own is out; and that again once it has ended.
        if let Some(listening) = &mut self.listening
            && !self.music_on
        {
            match listening.playing {
                None => {
                    let how = PlayParams { bus: Bus::Music, priority: Priority::Critical, ..PlayParams::ui(1.0) };
                    listening.playing = Some((engine.play(&listening.name, how), now));
                }
                Some((handle, _)) if !engine.is_playing(handle) => self.listening = None,
                Some(_) => {}
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        engine.update(dt);
        if idle >= LINGER {
            engine.suspend();
        } else if !self.music_on {
            ctx.request_repaint_after(Duration::from_secs_f64(LINGER - idle));
        }
        self.playing_track = engine.music().now_playing().map(str::to_string);
        // (A track ending starts the next, though nothing else asks for a frame: one is asked for
        // as it ends, not over and over while it plays.)
        let playing = self.playing_track.as_deref().map(|track| {
            self.length.of(track, engine.bank().source(), ctx).flatten().zip(engine.music_position()).map(|(length, at)| length - at)
        });
        let silent_for = match &self.playing_track {
            None if self.music_on => self.silent_since.get_or_insert_with(Instant::now).elapsed(),
            _ => {
                self.silent_since = None;
                Duration::ZERO
            }
        };
        if let Some(after) = music_wake(self.music.level != target, self.music_on, playing, silent_for) {
            ctx.request_repaint_after(after);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn filming_respects_sound_settings_and_discards_a_muted_click() {
        let ctx = egui::Context::default();
        let mut sounds = Sounds::start(None, true);
        sounds.named = Some(UiSounds::parse(b"[SMLBUTTON] { sound=click; }"));
        let mut audio = ta_config::Audio::default();
        sounds.begin_frame(&ctx, &audio);
        ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Button);
        sounds.update(&ctx, &audio);
        assert_eq!(sounds.take_named(&ctx).as_deref(), Some("sounds/click.wav"));

        ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Button);
        audio.launcher_sounds = false;
        sounds.update(&ctx, &audio);
        assert_eq!(sounds.take_named(&ctx), None);
        sounds.begin_frame(&ctx, &audio);
        ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Button);
        assert_eq!(sounds.take_named(&ctx), None);
    }

    /// The launcher's sounds over an offline engine, its clicks a short tone and its music as many
    /// `tracks`.
    pub(crate) fn sounds_of(tracks: usize) -> Sounds {
        let mut source = ta_audio::MemorySource::new();
        for n in 0..tracks {
            source.insert(&format!("music/{}.mp3", [17, 11, 12][n]), Vec::new());
        }
        let bank = Arc::new(SoundBank::new(Arc::new(source)));
        bank.insert("click", ta_audio::SoundData::mono(11_025, (0..550).map(|i| 0.5 * (i as f32 * 0.9).sin()).collect()));
        let mut engine = AudioEngine::new_offline(AudioSettings::default(), bank, 48_000);
        engine.suspend();
        engine.set_music_config(playlist());
        let mut sounds = Sounds::start(None, false);
        sounds.has_music = !engine.music().playlist(Mood::Briefing).is_empty();
        sounds.playing = Some((engine, UiSounds::parse(b"[SMLBUTTON] { sound=click; }")));
        sounds
    }

    /// A frame drawn `at` seconds, with `events`: when the next is asked for, and whether the
    /// device's stream runs after it.
    fn frame(ctx: &egui::Context, sounds: &mut Sounds, audio: &ta_config::Audio, quiet: bool, at: f64, events: Vec<egui::Event>, click: bool) -> (Duration, bool) {
        let mut output = ctx.run_ui(egui::RawInput { time: Some(at), events, ..Default::default() }, |ui| {
            sounds.music_at(at, ui.ctx(), audio, quiet);
            sounds.begin_frame(ui.ctx(), audio);
            if click {
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
            }
            sounds.update(ui.ctx(), audio);
        });
        output.textures_delta.clear();
        (output.viewport_output[&egui::ViewportId::ROOT].repaint_delay, !sounds.playing.as_ref().unwrap().0.is_suspended())
    }

    /// The device's stream runs for whoever is at the launcher and stops once nobody has been for
    /// a while, a frame asked for then and none after it: a stream that ran on, on silence, kept
    /// the computer from ever going to sleep.
    #[test]
    fn the_sound_device_rests_while_there_is_nothing_to_play() {
        let ctx = egui::Context::default();
        let audio = ta_config::Audio { launcher_sounds: true, launcher_music: false, ..Default::default() };
        let mut sounds = sounds_of(1);
        let moved = || vec![egui::Event::PointerMoved(egui::pos2(10.0, 10.0))];
        let (next, runs) = frame(&ctx, &mut sounds, &audio, false, 1.0, vec![], false);
        assert!(runs && next <= Duration::from_secs(19), "as the launcher opens, the first click is heard at once: {next:?}");
        assert!(!frame(&ctx, &mut sounds, &audio, false, 21.0, vec![], false).1, "nobody there");
        let (next, runs) = frame(&ctx, &mut sounds, &audio, false, 22.0, vec![], false);
        assert!(!runs && next > Duration::from_secs(3600), "and no frame asked for: {next:?}");
        // The pointer over the launcher: awake before the click, which is heard.
        assert!(frame(&ctx, &mut sounds, &audio, false, 500.0, moved(), false).1);
        frame(&ctx, &mut sounds, &audio, false, 500.2, moved(), true);
        assert_eq!(sounds.playing.as_ref().unwrap().0.stats().sounds, 1);
        assert!(frame(&ctx, &mut sounds, &audio, false, 519.0, vec![], false).1);
        assert!(!frame(&ctx, &mut sounds, &audio, false, 521.0, vec![], false).1);
        // A sound that comes by itself (a notice's) is played as well, and the device rests after it.
        let (next, runs) = frame(&ctx, &mut sounds, &audio, false, 900.0, vec![], true);
        assert!(runs && next <= Duration::from_secs_f64(LINGER), "{next:?}");
        assert!(!frame(&ctx, &mut sounds, &audio, false, 921.0, vec![], false).1);
        // The sounds off too: nothing needs a device, whatever is touched.
        let audio = ta_config::Audio { launcher_sounds: false, ..audio };
        assert!(!frame(&ctx, &mut sounds, &audio, false, 1000.0, moved(), true).1);
    }

    /// A volume just set is heard: on one of TA's sounds, where the launcher's are on; MUSIC on the launcher's
    /// own, as loud as in the game for a moment and back to its share, with a frame asked for then.
    #[test]
    fn a_volume_just_set_is_heard() {
        let ctx = egui::Context::default();
        let audio = ta_config::Audio { launcher_sounds: true, launcher_music: true, launcher_music_volume: 0.4, ..Default::default() };
        let mut sounds = sounds_of(1);
        for name in ["cannhvy1", "krogsel1"] {
            sounds.playing.as_ref().unwrap().0.bank().insert(name, ta_audio::SoundData::mono(11_025, vec![0.5; 5_500]));
        }
        let mut at = 1.0;
        let mut run = |sounds: &mut Sounds, seconds: f64| {
            at += seconds;
            frame(&ctx, sounds, &audio, false, at, vec![], false).0
        };
        run(&mut sounds, 0.0);
        run(&mut sounds, 3.0);
        assert!((sounds.music.level - 0.4).abs() < 1e-6, "the launcher's share: {}", sounds.music.level);
        let playing = |sounds: &Sounds| sounds.playing.as_ref().unwrap().0.stats().sounds;
        sounds.hear(&ctx, &ta_config::Audio { launcher_sounds: false, ..audio.clone() }, Volume::Effects);
        assert_eq!(playing(&sounds), 0, "not with the launcher's sounds off");
        for (volume, heard) in [(Volume::Launcher, 0), (Volume::Effects, 1), (Volume::Voices, 1)] {
            sounds.hear(&ctx, &audio, volume);
            run(&mut sounds, 0.05);
            assert!(playing(&sounds) >= heard && (heard > 0 || playing(&sounds) == 0), "{volume:?}: {}", playing(&sounds));
        }
        sounds.hear(&ctx, &audio, Volume::Music);
        let next = run(&mut sounds, 1.0);
        assert!(sounds.music.level == 1.0 && next <= Duration::from_secs_f64(HEARD), "as loud as in the game: {} {next:?}", sounds.music.level);
        run(&mut sounds, HEARD);
        run(&mut sounds, 3.0);
        assert!((sounds.music.level - 0.4).abs() < 1e-6, "and back: {}", sounds.music.level);
    }

    /// With the launcher's sounds and music off from the start, no device is ever opened; the
    /// music is still known to be there, for its switch.
    #[test]
    fn no_device_is_opened_with_the_sounds_and_the_music_off() {
        let ctx = egui::Context::default();
        let audio = ta_config::Audio { launcher_sounds: false, launcher_music: false, ..Default::default() };
        let mut sounds = sounds_of(1);
        let bank = sounds.playing.as_ref().unwrap().0.bank().clone();
        sounds.playing.as_mut().unwrap().0 = AudioEngine::new_suspended(AudioSettings::default(), bank);
        for at in [1.0, 2.0, 700.0] {
            frame(&ctx, &mut sounds, &audio, false, at, vec![egui::Event::PointerMoved(egui::pos2(at as f32, 1.0))], true);
            // (The frames after it: egui follows one with an event by two more whatever it does.)
            frame(&ctx, &mut sounds, &audio, false, at + 0.1, vec![], false);
            frame(&ctx, &mut sounds, &audio, false, at + 0.2, vec![], false);
            let (next, runs) = frame(&ctx, &mut sounds, &audio, false, at + 0.3, vec![], false);
            assert!(!runs && sounds.playing.as_ref().unwrap().0.is_silent() && next > Duration::from_secs(3600), "at {at}: {next:?}");
        }
        assert!(sounds.has_music());
    }

    /// The music keeps the device awake for as long as it plays; nobody at the launcher for ten
    /// minutes, or the game started, it fades out and the device rests; it is back with the next
    /// touch.
    #[test]
    fn the_music_fades_out_with_nobody_there_and_comes_back() {
        let ctx = egui::Context::default();
        let audio = ta_config::Audio { launcher_sounds: true, launcher_music: true, ..Default::default() };
        let mut sounds = sounds_of(3);
        let run = |sounds: &mut Sounds, quiet: bool, at: f64, events: Vec<egui::Event>| frame(&ctx, sounds, &audio, quiet, at, events, false).1;
        assert!(run(&mut sounds, false, 1.0, vec![]) && sounds.music_on);
        assert!(run(&mut sounds, false, 590.0, vec![]) && sounds.music_on, "ten minutes are not over");
        assert!(run(&mut sounds, false, 601.0, vec![]) && !sounds.music_on, "nobody there: out, the device on for a moment yet");
        assert!(!run(&mut sounds, false, 625.0, vec![]) && !sounds.music_on);
        let touch = || vec![egui::Event::PointerMoved(egui::pos2(10.0, 10.0))];
        assert!(run(&mut sounds, false, 5000.0, touch()) && sounds.music_on, "someone back: so is the music");
        // The game started, the launcher minimised for it.
        assert!(run(&mut sounds, true, 5010.0, vec![]) && !sounds.music_on);
        assert!(!run(&mut sounds, true, 5040.0, vec![]));
    }

    /// Minimised, nothing is drawn: only the launcher's logic runs, whenever it asked to, and
    /// egui's clock and its events stand where the last frame left them. The music fades out and
    /// the device rests all the same, and then nothing more is asked for.
    #[test]
    fn the_sound_device_rests_in_a_minimised_launcher() {
        let ctx = egui::Context::default();
        let asked = Arc::new(std::sync::Mutex::new(None));
        let told = asked.clone();
        ctx.set_request_repaint_callback(move |wanted| *told.lock().unwrap() = Some(wanted.delay.as_secs_f64()));
        for launcher_music in [true, false] {
            let audio = ta_config::Audio { launcher_sounds: true, launcher_music, ..Default::default() };
            let mut sounds = sounds_of(1);
            // (Minimised with a click: the last frame drawn has events.)
            let mut at = if launcher_music { 10.0 } else { 1000.0 };
            assert!(frame(&ctx, &mut sounds, &audio, false, at, vec![egui::Event::PointerGone], false).1);
            assert_eq!(sounds.music_on, launcher_music);
            let (from, mut frames) = (at, 0);
            at += 0.1;
            loop {
                *asked.lock().unwrap() = None;
                let _ = ctx.run_logic(&egui::RawInput::default(), |ctx| sounds.music_at(at, ctx, &audio, true));
                frames += 1;
                let Some(wait) = *asked.lock().unwrap() else { break };
                // (A hidden window is woken ten times a second at most.)
                at += wait.max(0.1);
                assert!(frames < 60 && at - from < 60.0, "still woken after {:.0} s and {frames} frames", at - from);
            }
            assert!(!sounds.music_on && sounds.playing.as_ref().unwrap().0.is_suspended(), "{:.0} s and {frames} frames on", at - from);
        }
    }

    /// A piece of music listened to plays once the launcher's own has faded out, as loud as the game plays its own; that
    /// comes back once it has ended, or was stopped. Heard again, its sound is held already.
    #[test]
    fn music_listened_to_plays_in_the_launchers_musics_place() {
        const THEME: &str = "supcom/menu_theme";
        let ctx = egui::Context::default();
        let audio = ta_config::Audio { launcher_sounds: true, launcher_music: true, launcher_music_volume: 0.4, music: 0.8, ..Default::default() };
        let mut sounds = sounds_of(1);
        let mut at = 1.0;
        // (A twentieth of a second a frame, what the device would have played of it taken from the engine.)
        let mut run = |sounds: &mut Sounds, quiet: bool, seconds: f64| {
            for _ in 0..(seconds * 20.0).round() as usize {
                at += 0.05;
                frame(&ctx, sounds, &audio, quiet, at, vec![], false);
                sounds.playing.as_mut().unwrap().0.render_offline(&mut [0.0; 4_800]);
            }
        };
        let music = |sounds: &Sounds| sounds.playing.as_ref().unwrap().0.volume(Bus::Music);
        let share = |share: f32| {
            let mut engine = AudioEngine::new_offline(AudioSettings::default(), Arc::new(SoundBank::new(Arc::new(ta_audio::MemorySource::new()))), 48_000);
            engine.apply_config(&ta_config::Audio { music: audio.music * share, ..audio.clone() });
            engine.volume(Bus::Music)
        };
        run(&mut sounds, false, 4.0);
        assert!(sounds.music_on && (music(&sounds) - share(0.4)).abs() < 1e-4, "the launcher's own, at its share");
        assert!(sounds.can_listen(&audio) && sounds.listened().is_none());
        sounds.listen(&ctx, THEME, Some(SoundData::mono(11_025, vec![0.2; 22_050])));
        assert_eq!(sounds.listened(), Some(0.0));
        run(&mut sounds, false, 0.1);
        assert!(sounds.music_on && sounds.listened() == Some(0.0), "the launcher's own fades first");
        run(&mut sounds, false, 1.0);
        let into = sounds.listened().expect("it plays");
        assert!(!sounds.music_on && (0.3..1.1).contains(&into), "{into}");
        assert!((music(&sounds) - share(1.0)).abs() < 1e-4, "as loud as the game's");
        // To its end: the launcher's own is back.
        run(&mut sounds, false, 2.0);
        assert!(sounds.listened().is_none() && sounds.music_on);
        run(&mut sounds, false, 4.0);
        assert!((music(&sounds) - share(0.4)).abs() < 1e-4);
        // Again from its beginning, and stopped on its way.
        sounds.listen(&ctx, THEME, None);
        run(&mut sounds, false, 1.5);
        assert!(sounds.listened().is_some_and(|into| (0.6..1.6).contains(&into)), "{:?}", sounds.listened());
        sounds.stop_listening();
        run(&mut sounds, false, 0.5);
        assert!(sounds.listened().is_none() && sounds.music_on);
        // The game started, or the launcher put away: it ends, and does not come back by itself.
        sounds.listen(&ctx, THEME, None);
        run(&mut sounds, false, 1.5);
        run(&mut sounds, true, 0.5);
        assert!(sounds.listened().is_none());
        run(&mut sounds, false, 1.0);
        assert!(sounds.listened().is_none() && sounds.music_on);
        // Let go of, it is no longer held.
        let held = |sounds: &Sounds| sounds.playing.as_ref().unwrap().0.bank().is_cached(THEME);
        assert!(held(&sounds));
        sounds.listen(&ctx, THEME, None);
        sounds.forget_listened();
        assert!(!held(&sounds) && sounds.listened().is_none());
    }

    /// The music turned down to nothing, or no sound at all: there is nothing to listen to.
    #[test]
    fn there_is_nothing_to_listen_to_without_sound() {
        let audio = ta_config::Audio::default();
        let sounds = sounds_of(1);
        assert!(sounds.can_listen(&audio));
        assert!(!sounds.can_listen(&ta_config::Audio { music: 0.0, ..audio.clone() }) && !sounds.can_listen(&ta_config::Audio { master: 0.0, ..audio.clone() }));
        let mut none = Sounds::start(None, false);
        assert!(!none.can_listen(&audio));
        none.listen(&egui::Context::default(), "supcom/menu_theme", Some(SoundData::mono(11_025, vec![0.2; 100])));
        assert!(none.listened().is_none());
        none.forget_listened();
    }

    #[test]
    fn the_music_fades_in_and_out_over_its_time_and_never_past() {
        let mut fade = MusicFade::default();
        for _ in 0..10 {
            fade.step(0.45, 0.1);
        }
        assert!((fade.level - 0.45).abs() < 1e-6, "in by a second: {}", fade.level);
        fade.step(0.0, 0.8);
        assert!((fade.level - 0.0).abs() < 1e-6, "out over its time: {}", fade.level);
        fade.step(0.0, 1.0);
        assert_eq!(fade.level, 0.0);
        // (A long frame never overshoots.)
        fade.step(1.0, 10.0);
        assert_eq!(fade.level, 1.0);
    }

    /// The music asks for a frame only as it needs one: smoothly while it fades, as the track
    /// playing is due to end (and now and then meanwhile), a second at a time between two
    /// tracks, then seldom; never while it is off. Not four times a second as a track plays.
    #[test]
    fn the_music_wakes_the_launcher_only_as_it_needs_to() {
        let s = Duration::from_secs_f64;
        assert_eq!(music_wake(true, true, Some(Some(100.0)), Duration::ZERO), Some(Duration::from_millis(50)), "fading");
        assert_eq!(music_wake(false, false, None, Duration::ZERO), None, "off");
        assert_eq!(music_wake(false, true, Some(Some(12.0)), Duration::ZERO), Some(s(12.25)), "as the track ends");
        assert_eq!(music_wake(false, true, Some(Some(200.0)), Duration::ZERO), Some(s(30.0)), "now and then meanwhile");
        assert_eq!(music_wake(false, true, Some(Some(-3.0)), Duration::ZERO), Some(s(1.0)), "past its end: a second at a time");
        assert_eq!(music_wake(false, true, Some(None), Duration::ZERO), Some(s(5.0)), "its end not known");
        assert_eq!(music_wake(false, true, None, Duration::from_secs(2)), Some(s(1.0)), "between two tracks");
        assert_eq!(music_wake(false, true, None, Duration::from_secs(60)), Some(s(5.0)), "silent for long");
    }

    /// With the install's music playing, the launcher is woken as the track ends: once its length
    /// is known, the next frame asked for is tens of seconds away (it was a quarter of one).
    #[test]
    fn a_playing_track_wakes_the_launcher_only_as_it_ends() {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("skipping: no TA install");
            return;
        };
        let mut vfs = Vfs::new();
        if vfs.mount_game_dir(&install.root, "base").is_err() {
            return;
        }
        let bank = Arc::new(SoundBank::from_vfs(Arc::new(vfs)));
        let mut engine = AudioEngine::new_offline(AudioSettings::default(), bank, 48_000);
        engine.set_music_config(playlist());
        if engine.music().playlist(Mood::Briefing).is_empty() {
            eprintln!("skipping: no music in the install");
            return;
        }
        let mut sounds = Sounds::start(None, false);
        sounds.playing = Some((engine, UiSounds::parse(b"")));
        sounds.has_music = true;
        let audio = ta_config::Audio::default();
        // (Faded in already.)
        sounds.music.level = audio.launcher_music_volume;
        let ctx = egui::Context::default();
        let next_frame = |sounds: &mut Sounds| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| sounds.music(ui.ctx(), &audio, false));
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        let until = Instant::now() + Duration::from_secs(30);
        next_frame(&mut sounds);
        while sounds.length.known.is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            next_frame(&mut sounds);
        }
        assert!(sounds.now_playing().is_some(), "a track plays");
        assert!(matches!(&sounds.length.known, Some((_, Some(seconds))) if *seconds > 30.0), "its length: {:?}", sounds.length.known);
        // (The measure's own frame taken first.)
        std::thread::sleep(Duration::from_millis(50));
        let delays: Vec<Duration> = (0..3).map(|_| next_frame(&mut sounds)).collect();
        assert!(*delays.last().unwrap() >= Duration::from_secs(25), "woken as it ends, not every quarter second: {delays:?}");
    }

    #[test]
    fn the_launcher_plays_the_calm_tracks() {
        let tracks = playlist().playlists.briefing;
        assert_eq!(tracks.first(), Some(&ta_audio::music::TrackRef::Number(17)));
        assert!(!tracks.iter().any(|t| matches!(t, ta_audio::music::TrackRef::Number(2..=8))), "no battle music: {tracks:?}");
    }

    /// With an install: the launcher's playlist plays one of TA's calm tracks, and is heard
    /// (mixed offline: no speakers needed).
    #[test]
    fn the_calm_tracks_play_from_the_install() {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("skipping: no TA install");
            return;
        };
        let mut vfs = Vfs::new();
        if vfs.mount_game_dir(&install.root, "base").is_err() {
            return;
        }
        let bank = Arc::new(SoundBank::from_vfs(Arc::new(vfs)));
        let mut engine = AudioEngine::new_offline(AudioSettings::default(), bank, 48_000);
        engine.set_music_config(playlist());
        engine.set_mood(Mood::Briefing);
        let mut out = vec![0.0f32; 48_000 * 2 / 10];
        let mut loudest = 0.0f32;
        for _ in 0..60 {
            engine.update(0.1);
            engine.render_offline(&mut out);
            loudest = out.iter().fold(loudest, |m, v| m.max(v.abs()));
        }
        let track = engine.music().now_playing().unwrap_or_default().to_string();
        let calm: Vec<String> = [17, 11, 12, 13, 14, 15, 16].iter().map(|n| format!("music/{n}.mp3")).collect();
        assert!(calm.contains(&track), "a calm track: {track}");
        assert!(loudest > 0.001, "and heard: {loudest}");
    }
}
