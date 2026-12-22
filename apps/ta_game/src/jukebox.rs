//! The jukebox (J; the title screen's footer): a record turning on its deck as the music plays, the
//! arm over it as far in as the track is, the volume's fader beside it; the track's name and its
//! sound as a spectrum, how far in (a click or a drag along it goes elsewhere in the track); back,
//! stop or play (as a click on the record does), next; shuffle, repeat; TA's soundtrack,
//! each track by its part in the music (the battle themes, the peace themes, victory, defeat,
//! the briefing's), each soundtrack beside it under its name (Forged Alliance's, a mod's), and
//! the player's own music by its tags, each with its length, found by name; a click plays one.
//! How the player's music plays with TA's, and where it is kept.

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use egui::{Align2, Color32, Key, Painter, Pos2, Rect, RichText, Sense, Slider, Stroke, pos2, vec2};
use ta_config::UserMusic;
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::widgets::{self as w, ActionButton};
use ta_ui::{metal, motion, scroll};

use crate::theme::*;

/// What the jukebox asks of the music.
pub enum JukeboxRequest {
    /// Play this track now (a VFS path, or `file:` and a path on disk).
    Play(String),
    Previous,
    Next,
    Stop,
    Start,
    /// The track playing, from this far in (seconds).
    Seek(f64),
    /// The music's volume (0..1); `done` once the slider is let go (then it is kept).
    Volume { level: f32, done: bool },
    /// The next track at random (the settings change).
    Shuffle(bool),
    /// Each track again once it ends (the settings change).
    Repeat(bool),
    /// The player's music plays so with TA's (the settings change).
    Mode(UserMusic),
    /// Look for the player's music again.
    Rescan,
}

/// The music as the jukebox shows it.
pub struct Music<'a> {
    /// The track playing (a VFS path, or `file:` and a path on disk), and whether music is on.
    pub track: Option<&'a str>,
    pub on: bool,
    /// How far into the track (seconds).
    pub position: Option<f64>,
    /// How loud it is in each of [`BANDS`] bands of pitch (0..1), as it sounds now.
    pub bands: &'a [f32],
}

/// The spectrum's bands.
pub const BANDS: usize = 40;
/// Where its panel's top is, and how high a window has to be for it to stand under the title's
/// commander's card: in a lower one the card gives way to it, its corner the panel's.
pub const TOP: f32 = 60.0;
pub const WITH_CARD: f32 = 700.0;
/// The panel's width (its content's).
const WIDTH: f32 = 460.0;
/// On a short screen, two columns (the player, and its tracks beside it), each as wide as the
/// room beside the title menu gives them up to this, at least the player's buttons' row, and the
/// gap between them: one column leaves its list too little room under the player.
const COLUMN: f32 = 280.0;
const MIN_COLUMN: f32 = 248.0;
const COLUMN_GAP: f32 = 12.0;
/// The room for the panel under which one column leaves its list too little.
const ONE_COLUMN_ROOM: f32 = 760.0;
/// The panel's frame round its content, both sides together (its pipes and their gap).
const FRAME_WIDTH: f32 = 68.0;
/// How high the deck stands (in two columns as high as the rest of the player's leaves it, between
/// these), and that rest: the track's name and list, how far in it is, the buttons, and the
/// spectrum at its least and its most.
const DECK: (f32, f32) = (108.0, 176.0);
const PLAYER: f32 = 122.0;
const SPECTRUM: (f32, f32) = (28.0, 150.0);
/// How far a press of the arrow keys goes through the track, in seconds.
const STEP: f64 = 5.0;
/// The deck beside its record: the arm's room, and the fader's.
const ARM_ROOM: f32 = 52.0;
const FADER_ROOM: f32 = 40.0;
/// How far from the record's middle the arm's head is, in the record's radius: as a track begins,
/// as it ends, and at rest beside the record.
const ARM: (f32, f32) = (0.93, 0.44);
const ARM_AT_REST: f32 = 1.42;

#[derive(Default)]
pub struct Jukebox {
    pub open: bool,
    /// The player's tracks and their titles (read when the jukebox opens, or on a rescan).
    tracks: Option<Vec<(PathBuf, String)>>,
    /// The track the list last scrolled to (it scrolls to the one playing when that changes,
    /// and when the jukebox opens).
    revealed: Option<String>,
    /// How long each track plays, by its path as `Play` takes it (`None`: it cannot be told),
    /// read with the titles on a worker thread as the list first shows them.
    lengths: HashMap<String, Option<f64>>,
    /// The tracks being read, and the worker's word.
    reading: HashSet<String>,
    read: Option<mpsc::Receiver<TrackMetadata>>,
    /// The spectrum as drawn: each band's bar (risen quickly, fallen slowly), and the mark
    /// over it of its last peak with how long that has held.
    bars: Vec<f32>,
    peaks: Vec<(f32, f32)>,
    /// How far the record has turned (radians), and how far from its middle the arm's head is
    /// ([`ARM`]; none before the deck is first drawn).
    spin: f32,
    arm: Option<f32>,
    /// Finding a track by name.
    search: String,
    /// Where along the track the progress bar is being dragged to (a fraction), until let go.
    scrub: Option<f32>,
}

struct TrackMetadata {
    path: String,
    length: Option<f64>,
    title: Option<String>,
}

/// A track of Forged Alliance's soundtrack by its part ("music/supcom/building_2.flac" →
/// "Building theme 2"; the menus' theme's music, "music/supcom-menus/menu.flac", "Menu theme");
/// none for a file of another.
fn fa_track_name(path: &str) -> Option<String> {
    let stem = path.strip_prefix("music/supcom/").or_else(|| path.strip_prefix("music/supcom-menus/"))?.rsplit_once('.')?.0;
    let numbered = stem.rsplit_once('_').and_then(|(part, n)| Some((part, n.parse::<usize>().ok()?)));
    Some(match numbered {
        Some(("building", n)) => tf("Building theme {n}", &[("n", &n)]),
        Some(("battle", n)) => tf("Battle theme {n}", &[("n", &n)]),
        Some(("briefing", n)) => tf("Briefing {n}", &[("n", &n)]),
        _ => match stem {
            "menu" => t("Menu theme").to_string(),
            "building" => tf("Building theme {n}", &[("n", &1)]),
            "battle" => tf("Battle theme {n}", &[("n", &1)]),
            "film_intro" => t("Intro").to_string(),
            "film_outro" => t("Outro").to_string(),
            "film_epilogue" => t("Epilogue").to_string(),
            "film_timeline" => t("Timeline").to_string(),
            "film_credits" => t("Credits").to_string(),
            other => other.replace('_', " "),
        },
    })
}

/// A track of TA's by its part in the music ("music/7.mp3" → "Battle theme 6"); of Forged
/// Alliance's soundtrack, by its part in that; of another soundtrack (a mod's, in a folder of
/// `music/`), by its file's name ("music/ashes/dawn_patrol.ogg" → "dawn patrol").
pub fn ta_track_name(path: &str) -> String {
    if let Some(name) = fa_track_name(path) {
        return name;
    }
    if let Some((_, file)) = path.strip_prefix("music/").and_then(|rest| rest.split_once('/')) {
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        return stem.replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    }
    let n: Option<u32> = path.rsplit('/').next().and_then(|f| f.split('.').next()).and_then(|s| s.parse().ok());
    let Some(n) = n else { return path.to_string() };
    let lists = ta_audio::music::Playlists::default();
    let find = |list: &[ta_audio::music::TrackRef]| list.iter().position(|r| *r == ta_audio::music::TrackRef::Number(n));
    if let Some(i) = find(&lists.battle) {
        tf("Battle theme {n}", &[("n", &(i + 1))])
    } else if let Some(i) = find(&lists.peace) {
        tf("Peace theme {n}", &[("n", &(i + 1))])
    } else if find(&lists.victory).is_some() {
        t("Victory").to_string()
    } else if find(&lists.defeat).is_some() {
        t("Defeat").to_string()
    } else if find(&lists.briefing).is_some() {
        t("Briefing").to_string()
    } else {
        tf("Track {n}", &[("n", &n)])
    }
}

impl Jukebox {
    /// Find the player's tracks. Their tags and lengths are read off the UI thread.
    pub fn rescan(&mut self, audio: &ta_config::Audio) -> Vec<PathBuf> {
        let files = ta_config::music_files(audio);
        self.replace_tracks(&files);
        files
    }

    fn replace_tracks(&mut self, files: &[PathBuf]) {
        // A file can have changed in place. Drop the old reader before invalidating its
        // cached lengths, so late results cannot restore the old title or duration.
        self.read = None;
        self.reading.clear();
        self.lengths.retain(|path, _| !path.starts_with("file:"));
        self.tracks = Some(files.iter().map(|p| {
            let title = p.file_stem().map(|s| s.to_string_lossy().replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
            (p.clone(), title)
        }).collect());
        self.revealed = None;
    }

    /// A track's name: TA's by its part, the player's by its title.
    fn name_of(&self, path: &str) -> String {
        match path.strip_prefix("file:") {
            Some(file) => self.tracks.as_ref().and_then(|ts| ts.iter().find(|(p, _)| p.to_string_lossy() == file)).map_or_else(
                || std::path::Path::new(file).file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
                |(_, title)| title.clone(),
            ),
            None => ta_track_name(path),
        }
    }

    /// The tracks' lengths read since last asked; those not known yet (TA's from `source`,
    /// the player's from disk) sent to be read.
    fn read_metadata(&mut self, wanted: Vec<String>, source: &Arc<dyn ta_audio::SoundSource>) {
        if let Some(read) = &self.read {
            loop {
                match read.try_recv() {
                    Ok(TrackMetadata { path, length, title }) => {
                        if let Some(title) = title
                            && let Some(file) = path.strip_prefix("file:")
                            && let Some((_, shown)) = self.tracks.as_mut().and_then(|tracks| tracks.iter_mut().find(|(p, _)| p == std::path::Path::new(file)))
                        {
                            *shown = title;
                        }
                        self.reading.remove(&path);
                        self.lengths.insert(path, length);
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        // (Not read again, and again: their lengths are unknown.)
                        for path in std::mem::take(&mut self.reading) {
                            self.lengths.insert(path, None);
                        }
                        self.read = None;
                        break;
                    }
                }
            }
        }
        if self.read.is_some() {
            return;
        }
        let wanted: Vec<String> = wanted.into_iter().filter(|p| !self.lengths.contains_key(p)).collect();
        if wanted.is_empty() {
            return;
        }
        let (send, read) = mpsc::channel();
        let source = source.clone();
        let paths = wanted.clone();
        let reader = std::thread::Builder::new().name("ta-jukebox-metadata".into()).spawn(move || {
            for path in paths {
                let (length, title) = match path.strip_prefix("file:") {
                    Some(file) => {
                        let file = std::path::Path::new(file);
                        (ta_audio::length::file_seconds(file), Some(ta_audio::tags::title_of(file)))
                    }
                    None => (source.read(&path).as_deref().and_then(ta_audio::length::seconds), None),
                };
                if send.send(TrackMetadata { path, length, title }).is_err() {
                    return;
                }
            }
        });
        match reader {
            Ok(_) => {
                self.reading.extend(wanted);
                self.read = Some(read);
            }
            Err(e) => {
                log::warn!("could not read the music's metadata: {e}");
                self.lengths.extend(wanted.into_iter().map(|p| (p, None)));
            }
        }
    }

    /// A track's length, once known.
    fn length(&self, path: &str) -> Option<f64> {
        self.lengths.get(path).copied().flatten()
    }

    /// The spectrum's bars and peaks a frame (`dt` seconds) on, towards `bands` (none while
    /// silent).
    fn ease_spectrum(&mut self, bands: &[f32], playing: bool, dt: f32) {
        self.bars.resize(BANDS, 0.0);
        self.peaks.resize(BANDS, (0.0, 0.0));
        for (i, (bar, (peak, held))) in self.bars.iter_mut().zip(self.peaks.iter_mut()).enumerate() {
            let target = if playing { bands.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0) } else { 0.0 };
            *bar = if target > *bar { *bar + (target - *bar) * (1.0 - (-dt * 28.0).exp()) } else { (*bar - dt * 1.6).max(target) };
            if *bar >= *peak {
                (*peak, *held) = (*bar, 0.0);
            } else {
                *held += dt;
                if *held > 0.45 {
                    *peak = (*peak - dt * 0.8).max(*bar);
                }
            }
        }
    }

    /// The jukebox's panel, when open. `ta_tracks`: TA's music files (read from `source`);
    /// `soundtracks`: those beside it, each its name (as shown) and its files; `music`: what
    /// plays, how far in and how it sounds; `audio`: the settings; `above` and `bottom`: the
    /// room to leave over it ([`TOP`], or under the title's commander's card) and under it (the
    /// title screen's footer's); `left`: where the room for it starts (right of the title menu's
    /// column); `lockup`: the corner of what it keeps clear of above that (the title's lockup: its
    /// right edge and its foot), where there is one.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, ctx: &egui::Context, ta_tracks: &[String], soundtracks: &[(String, Vec<String>)], music: &Music, source: &Arc<dyn ta_audio::SoundSource>, audio: &ta_config::Audio, (above, bottom): (f32, f32), left: f32, lockup: Option<egui::Pos2>) -> Vec<JukeboxRequest> {
        let mut out = Vec::new();
        if !self.open {
            self.revealed = None;
            self.scrub = None;
            self.arm = None;
            return out;
        }
        let (now, playing) = (music.track, music.on);
        let playing_now = now.filter(|_| playing).map(str::to_owned);
        let reveal = playing_now.is_some() && playing_now != self.revealed;
        self.revealed = playing_now;
        if self.tracks.is_none() {
            out.push(JukeboxRequest::Rescan);
        }
        // (TA's two short duplicates, 9 and 10, are left out. Each soundtrack beside it, where it
        // is installed, has a list of its own.)
        let in_soundtrack = |p: &str| soundtracks.iter().any(|(_, files)| files.iter().any(|f| f == p));
        let ta_list: Vec<&String> = ta_tracks.iter().filter(|p| !p.starts_with("music/supcom/") && !in_soundtrack(p) && !p.contains("/9.") && !p.contains("/10.")).collect();
        let soundtrack_files = || soundtracks.iter().flat_map(|(_, files)| files.iter());
        let user_keys: Vec<String> = self.tracks.as_deref().unwrap_or_default().iter().map(|(p, _)| format!("file:{}", p.display())).collect();
        if self.tracks.is_some() {
            // (The track playing too, of none of the lists: the menus' theme's music.)
            let playing = now.filter(|p| !p.starts_with("file:") && !ta_list.iter().any(|t| t.as_str() == *p) && !in_soundtrack(p)).map(str::to_owned);
            self.read_metadata(ta_list.iter().map(|p| (*p).clone()).chain(soundtrack_files().cloned()).chain(user_keys.iter().cloned()).chain(playing).collect(), source);
        }
        // The record turns, and the spectrum moves, while the music plays (and settles after).
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        self.ease_spectrum(music.bands, playing, dt);
        if playing {
            self.spin = (self.spin + dt * TAU * 33.3 / 60.0) % TAU;
            ctx.request_repaint();
        } else if self.bars.iter().chain(self.peaks.iter().map(|p| &p.0)).any(|&b| b > 0.001) {
            ctx.request_repaint();
        } else if !self.reading.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        // How far into the track playing, of how long it is.
        let progress = now.filter(|_| playing).map(|p| (music.position.unwrap_or(0.0), self.length(p)));
        // The arm swings over to where the track is, and back to its rest once it stops.
        let to = arm_at(progress);
        let arm = arm_swung(self.arm.filter(|_| !motion::reduced(ctx)), to, dt);
        if arm != to {
            ctx.request_repaint();
        }
        self.arm = Some(arm);
        // The track playing: its name, its list, where it is in that, and the colour of the
        // record's label (the list's).
        let card = match now.filter(|_| playing) {
            Some(path) => {
                let place = match path.strip_prefix("file:") {
                    Some(_) => user_keys.iter().position(|k| k == path).map(|i| (t("YOUR MUSIC").to_string(), i, user_keys.len(), LABELS[2])),
                    None => ta_list.iter().position(|p| p.as_str() == path).map(|i| (t("TOTAL ANNIHILATION").to_string(), i, ta_list.len(), LABELS[0]))
                        .or_else(|| soundtracks.iter().find_map(|(name, files)| files.iter().position(|p| p == path).map(|i| (name.clone(), i, files.len(), LABELS[1])))),
                };
                let name = self.name_of(path);
                match place {
                    Some((list, i, count, label)) => Card { name, list, place: tf("TRACK {n} OF {count}", &[("n", &(i + 1)), ("count", &count)]), label, on: true },
                    None => Card { name, list: t("NOW PLAYING").to_string(), place: String::new(), label: LABELS[0], on: true },
                }
            }
            None => Card { name: t("Silent").to_string(), list: t("Choose a track, or press play.").to_string(), place: String::new(), label: LABELS[0], on: false },
        };
        let mut close = false;
        // The room under the panel's top: the list as long as the rest leaves room for, and on a
        // short screen the panel's body scrolls over its buttons.
        let screen = ctx.content_rect();
        // (On a short screen, two columns where they fit beside the title menu: the player, and
        // its tracks beside it as long as the panel. Right of the title's lockup at the panel's
        // top; where there is not room for them there, under the lockup.)
        let short = screen.height() - above - bottom < ONE_COLUMN_ROOM;
        let columns = |from: f32| ((screen.max.x - 14.0 - from - FRAME_WIDTH - COLUMN_GAP) / 2.0).min(COLUMN);
        let (column, top) = match lockup {
            _ if !short => (None, above),
            Some(corner) if columns(left.max(corner.x + 12.0)) >= MIN_COLUMN => (Some(columns(left.max(corner.x + 12.0))), above),
            Some(corner) if columns(left) >= MIN_COLUMN => (Some(columns(left)), above.max(corner.y - screen.min.y + 8.0)),
            None if columns(left) >= MIN_COLUMN => (Some(columns(left)), above),
            _ => (None, above),
        };
        let wide = column.is_some();
        let width = column.map_or(WIDTH, |c| 2.0 * c + COLUMN_GAP);
        let room = screen.height() - top - bottom;
        let yours = self.tracks.as_ref().map_or(0, |t| t.len());
        let (mut open_folder, mut look_again) = (false, false);
        let mut chosen_mode = None;
        egui::Area::new(egui::Id::new("jukebox")).anchor(Align2::RIGHT_TOP, [-14.0, top]).order(egui::Order::Foreground).show(ctx, |ui| {
            ta_ui::pad::page_on(ctx, ui.layer_id());
            let page = Panel::new("JUKEBOX").width(width).exit(Exit::Close).max_height(room);
            let footer = |ui: &mut egui::Ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    // (In two columns, which music plays, here after the buttons, in the room they leave
                    // (a drop-down where the row of them does not fit), the list's column all the
                    // list's.)
                    if wide {
                        open_folder = ui.add(ActionButton::secondary("OPEN MUSIC FOLDER")).on_hover_text(t("Your music goes here, or in the folder chosen in the settings")).clicked();
                        look_again = ui.add(ActionButton::secondary("LOOK AGAIN")).clicked();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut mode = audio.user_music;
                            if w::segmented(ui, &mut mode, &[(UserMusic::Off, "THE GAME'S"), (UserMusic::Mixed, "BOTH"), (UserMusic::Only, "YOURS")]).on_hover_text(t("Which music plays: the game's, yours, or both")).changed() {
                                chosen_mode = Some(mode);
                            }
                        });
                        return;
                    }
                    open_folder = ui.add(ActionButton::secondary("OPEN MUSIC FOLDER")).on_hover_text(t("Your music goes here, or in the folder chosen in the settings")).clicked();
                    look_again = ui.add(ActionButton::secondary("LOOK AGAIN")).clicked();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(tf("{n} of your tracks", &[("n", &yours)])).font(body(11.5)).color(STEEL_DIM));
                    });
                });
            };
            let response = page.show_with_footer(ui, 44.0, |ui| {
                ui.set_width(width);
                // (The body's top and its view, for the room its list is left: wherever it is
                // scrolled to. The body scrolls in the panel, and there the room offered below is
                // boundless.)
                let body_top = ui.min_rect().top();
                let view = ui.clip_rect().height();
                // The player in a column, and its tracks under it (`beside`: none) or beside it.
                let mut body = |player: &mut egui::Ui, beside: Option<&mut egui::Ui>| {
                let ui = &mut *player;
                ui.spacing_mut().item_spacing.y = 0.0;
                // The deck, the track's name, its sound (in one column on the deck, else under the
                // name, as high as the rest leaves it), how far in it is.
                let tall = if wide { (view - PLAYER - SPECTRUM.0).clamp(DECK.0, DECK.1) } else { DECK.1 - 20.0 };
                if deck(ui, tall, &card, self.spin, arm, (!wide).then_some((&self.bars, &self.peaks)), audio.music, &mut out).clicked() {
                    out.push(if playing { JukeboxRequest::Stop } else { JukeboxRequest::Start });
                }
                ui.add_space(8.0);
                title_card(ui, &card);
                if wide {
                    ui.add_space(6.0);
                    let high = (view - tall - PLAYER).clamp(SPECTRUM.0, SPECTRUM.1);
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
                    spectrum(ui.painter(), rect, &self.bars, &self.peaks);
                }
                ui.add_space(3.0);
                if let Some(seconds) = progress_bar(ui, progress, 26.0, &mut self.scrub) {
                    out.push(JukeboxRequest::Seek(seconds));
                }
                ui.add_space(3.0);
                // A player's transport, as the replay bar's: the track before, play or stop (brass,
                // the main one), another track; the order of play. Across the column.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let order = vec2(38.0, 32.0);
                    let size = vec2(((ui.available_width() - 2.0 * order.x - 10.0 - 5.0 * 6.0) / 3.0).clamp(40.0, 72.0).floor(), 32.0);
                    let free = ui.available_width() - 3.0 * size.x - 2.0 * order.x - 10.0 - 5.0 * 6.0;
                    if free > 1.0 {
                        ui.add_space((free / 2.0).floor());
                    }
                    if w::glyph_button(ui, w::Glyph::Previous, size, w::Tone::Secondary, true).on_hover_text(t("The track before")).clicked() {
                        out.push(JukeboxRequest::Previous);
                    }
                    let (glyph, tip, request) = if playing { (w::Glyph::Stop, t("Stop"), JukeboxRequest::Stop) } else { (w::Glyph::Play, t("Play"), JukeboxRequest::Start) };
                    let play = w::glyph_button(ui, glyph, size, w::Tone::Primary, true).on_hover_text(tip);
                    ta_ui::pad::main_control(&play);
                    if play.clicked() {
                        out.push(request);
                    }
                    if w::glyph_button(ui, w::Glyph::Next, size, w::Tone::Secondary, true).on_hover_text(t("Another track")).clicked() {
                        out.push(JukeboxRequest::Next);
                    }
                    ui.add_space(10.0);
                    let toggle = |on: bool| if on { w::Tone::Primary } else { w::Tone::Secondary };
                    let shuffle_tip = if audio.music_shuffle { t("Shuffle: the next track at random") } else { t("Shuffle: off, the tracks in order") };
                    if w::glyph_button(ui, w::Glyph::Shuffle, order, toggle(audio.music_shuffle), true).on_hover_text(shuffle_tip).clicked() {
                        out.push(JukeboxRequest::Shuffle(!audio.music_shuffle));
                    }
                    let repeat_tip = if audio.music_repeat { t("Repeat: each track again when it ends") } else { t("Repeat: off") };
                    if w::glyph_button(ui, w::Glyph::Repeat, order, toggle(audio.music_repeat), true).on_hover_text(repeat_tip).clicked() {
                        out.push(JukeboxRequest::Repeat(!audio.music_repeat));
                    }
                });
                // Its tracks, under it or beside it, and which of them play (a drop-down where a
                // column is too narrow for the row of them).
                let ui: &mut egui::Ui = match beside {
                    Some(ui) => ui,
                    None => {
                        player.add_space(10.0);
                        player
                    }
                };
                if !wide {
                    let mut mode = audio.user_music;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(w::caption("PLAYS"));
                        if w::segmented(ui, &mut mode, &[(UserMusic::Off, "THE GAME'S"), (UserMusic::Mixed, "BOTH"), (UserMusic::Only, "YOURS")]).changed() {
                            out.push(JukeboxRequest::Mode(mode));
                        }
                    });
                    ui.add_space(6.0);
                }
                w::search_field(ui, &mut self.search, t("Find a track"), ui.available_width(), None);
                ui.add_space(4.0);
                let found = |name: &str, search: &str| search.is_empty() || name.to_lowercase().contains(&search.to_lowercase());
                let search = self.search.trim().to_owned();
                let name_of = |p: &str| self.name_of(p);
                // (The list as tall as the panel's body leaves it, so that it shows without the body
                // scrolling: the body scrolls in the panel, whose room is the body's view, and
                // there the room offered below is boundless.)
                let list = (view - (ui.cursor().min.y - body_top) - 12.0).clamp(100.0, if wide { 600.0 } else { 300.0 });
                let area = egui::ScrollArea::vertical().max_height(list).auto_shrink([false, true]);
                scroll::well(ui, area, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    // Numbered, each with its length; the one playing with how far it is in.
                    let detail = |path: &str, on: bool| match (on, progress) {
                        (true, Some((at, length))) => {
                            let text = match length {
                                Some(l) => format!("{} / {}", clock(at.min(l)), clock(l)),
                                None => clock(at),
                            };
                            Some(RichText::new(text).font(strong(12.0)).color(AMBER))
                        }
                        _ => self.length(path).map(|l| RichText::new(clock(l)).font(body(12.5)).color(STEEL_DIM)),
                    };
                    let mut shown = 0;
                    ui.label(section(n("TOTAL ANNIHILATION"), ta_list.iter().map(|p| self.length(p))));
                    for (i, path) in ta_list.iter().enumerate() {
                        let name = name_of(path);
                        if !found(&name, &search) {
                            continue;
                        }
                        shown += 1;
                        let on = now == Some(path.as_str()) && playing;
                        let row = panel::numbered_row(ui, on, true, i + 1, ta_list.len(), RichText::new(name), detail(path, on));
                        if on && reveal {
                            row.scroll_to_me(Some(egui::Align::Center));
                        }
                        if row.clicked() {
                            out.push(JukeboxRequest::Play((*path).clone()));
                        }
                    }
                    // Each soundtrack beside TA's, where it is installed: Forged Alliance's, a mod's.
                    for (title, files) in soundtracks {
                        ui.add_space(6.0);
                        ui.label(section_as_shown(title, files.iter().map(|p| self.length(p))));
                        for (i, path) in files.iter().enumerate() {
                            let name = name_of(path);
                            if !found(&name, &search) {
                                continue;
                            }
                            shown += 1;
                            let on = now == Some(path.as_str()) && playing;
                            let row = panel::numbered_row(ui, on, true, i + 1, files.len(), RichText::new(name), detail(path, on));
                            if on && reveal {
                                row.scroll_to_me(Some(egui::Align::Center));
                            }
                            if row.clicked() {
                                out.push(JukeboxRequest::Play(path.clone()));
                            }
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(section(n("YOUR MUSIC"), user_keys.iter().map(|k| self.length(k))));
                    match self.tracks.as_deref() {
                        Some(tracks) if !tracks.is_empty() => {
                            for (i, (path, title)) in tracks.iter().enumerate() {
                                if !found(title, &search) {
                                    continue;
                                }
                                shown += 1;
                                let key = format!("file:{}", path.display());
                                let on = now == Some(key.as_str()) && playing;
                                let row = panel::numbered_row(ui, on, true, i + 1, tracks.len(), RichText::new(title), detail(&key, on));
                                if on && reveal {
                                    row.scroll_to_me(Some(egui::Align::Center));
                                }
                                if row.on_hover_text(path.display().to_string()).clicked() {
                                    out.push(JukeboxRequest::Play(key));
                                }
                            }
                        }
                        _ => {
                            ui.add(egui::Label::new(RichText::new(t("Put MP3, Ogg, FLAC, WAV or M4A files in your music folder, then look again.")).color(STEEL)).wrap());
                        }
                    }
                    if shown == 0 && !search.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(t("No track is called that.")).color(STEEL));
                    }
                });
                };
                if wide {
                    ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                    ui.columns(2, |columns| {
                        let (player, beside) = columns.split_at_mut(1);
                        body(&mut player[0], Some(&mut beside[0]));
                    });
                } else {
                    body(ui, None);
                }
            }, footer);
            close = response.exit;
        });
        if let Some(mode) = chosen_mode {
            out.push(JukeboxRequest::Mode(mode));
        }
        if open_folder {
            let dir = ta_config::music_folders(audio).into_iter().next_back().unwrap_or_else(|| ta_config::config_dir().join("music"));
            let _ = std::fs::create_dir_all(&dir);
            crate::photo::open_folder(&dir);
        }
        if look_again {
            self.tracks = None;
        }
        if close {
            self.open = false;
        }
        out
    }
}

/// A list's heading in the jukebox: its name, how many tracks, and how long they play when all
/// their lengths are known.
fn section(name: &str, lengths: impl Iterator<Item = Option<f64>>) -> RichText {
    section_as_shown(t(name), lengths)
}

/// [`section`] of a name as it is shown (a soundtrack's, as its list gives it).
fn section_as_shown(name: &str, lengths: impl Iterator<Item = Option<f64>>) -> RichText {
    let lengths: Vec<Option<f64>> = lengths.collect();
    let count = if lengths.len() == 1 { t("1 TRACK").to_string() } else { tf("{n} TRACKS", &[("n", &lengths.len())]) };
    let text = match lengths.iter().copied().sum::<Option<f64>>() {
        Some(total) if !lengths.is_empty() => format!("{name} · {count} · {}", clock(total)),
        _ => format!("{name} · {count}"),
    };
    w::caption(&text).color(AMBER)
}

/// What the deck shows of the track playing: its name, its list, where it is in it, the colour of
/// the record's label, and whether it plays.
struct Card {
    name: String,
    list: String,
    place: String,
    label: Color32,
    on: bool,
}

/// The labels of TA's records, of the soundtracks' beside it, and of the player's own.
const LABELS: [Color32; 3] = [AMBER_DIM, Color32::from_rgb(92, 128, 158), Color32::from_rgb(108, 138, 78)];

/// The deck, `tall` high: the record turned `spin` round on its platter, the arm's head `arm` from
/// its middle ([`ARM`]), the music's sound on the plinth (`sound`, where the deck is wide enough for
/// it) and the volume's fader at the right. Answers for the record: a click on it plays or stops.
#[allow(clippy::too_many_arguments)]
fn deck(ui: &mut egui::Ui, tall: f32, card: &Card, spin: f32, arm: f32, sound: Option<(&Vec<f32>, &Vec<(f32, f32)>)>, volume: f32, out: &mut Vec<JukeboxRequest>) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    let r = (tall / 2.0 - 10.0).min((rect.width() - ARM_ROOM - FADER_ROOM - 24.0) / 2.0);
    let centre = pos2(rect.min.x + 13.0 + r, rect.center().y);
    // (Not a stop of the keyboard's: the play button does the same.)
    let platter = ui.interact(Rect::from_center_size(centre, egui::Vec2::splat(2.0 * r)), ui.id().with("platter"), Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if card.on { t("Stop") } else { t("Play") });
    let painter = ui.painter();
    painter.add(metal::riveted_plate(ui.ctx(), rect, Color32::from_rgb(50, 48, 42), 0.0));
    record(painter, centre, r, spin, card);
    tone_arm(painter, centre, r, pos2(centre.x + r + 29.0, rect.min.y + 27.0), arm);
    let fader = Rect::from_min_max(pos2(rect.max.x - FADER_ROOM, rect.min.y + 12.0), pos2(rect.max.x - 10.0, rect.max.y - 12.0));
    if let Some((bars, peaks)) = sound {
        spectrum(painter, Rect::from_min_max(pos2(centre.x + r + ARM_ROOM + 6.0, rect.min.y + 18.0), pos2(fader.min.x - 12.0, rect.max.y - 18.0)), bars, peaks);
    }
    volume_fader(ui, fader, volume, out);
    platter
}

/// The music's volume, a fader in `rect` with a speaker over it (`music` its level, 0 to 1).
fn volume_fader(ui: &mut egui::Ui, rect: Rect, music: f32, out: &mut Vec<JukeboxRequest>) {
    let mut level = music.clamp(0.0, 1.0);
    w::paint_glyph(ui.painter(), w::Glyph::Speaker, pos2(rect.center().x, rect.min.y + 7.0), 0.9, if level > 0.0 { STEEL } else { STEEL_DIM });
    let run = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 20.0), rect.max);
    // (Its scale: a mark each quarter, longer at the ends and in the middle.)
    for k in 0..=8 {
        let y = run.min.y + 8.0 + (run.height() - 16.0) * k as f32 / 8.0;
        let long = if k % 4 == 0 { 5.0 } else { 3.0 };
        for (x, way) in [(run.min.x + 1.0, 1.0), (run.max.x - 1.0, -1.0)] {
            ui.painter().line_segment([pos2(x, y), pos2(x + way * long, y)], Stroke::new(1.0, STEEL.gamma_multiply(0.55)));
        }
    }
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("volume").max_rect(run).layout(egui::Layout::top_down(egui::Align::Center)));
    child.spacing_mut().slider_width = run.height();
    let slider = child.add(Slider::new(&mut level, 0.0..=1.0).vertical().show_value(false));
    let slider = slider.on_hover_text(tf("Music volume: {n}%", &[("n", &((level * 100.0).round() as u32))]));
    w::name_field(&slider, "Volume");
    // (Up and down are the fader's, not the focus's to go by: `ta_ui::pad::keep_focus`.)
    if slider.has_focus() {
        ui.input_mut(|i| [Key::ArrowUp, Key::ArrowDown].map(|key| i.consume_key(egui::Modifiers::NONE, key)));
    }
    if slider.changed() || slider.drag_stopped() {
        out.push(JukeboxRequest::Volume { level, done: !slider.dragged() });
    }
}

/// The track's name, and under it its list and where it is in that: each in a place of its own, so
/// that a long name of the one cuts nothing of the other.
fn title_card(ui: &mut egui::Ui, card: &Card) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let painter = ui.painter();
    let line = |text: &str, font: egui::FontId, colour: Color32, room: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, colour);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(20.0));
        painter.layout_job(job)
    };
    painter.galley(rect.min, line(&card.name, strong(19.0), if card.on { TEXT_BRIGHT } else { STEEL }, rect.width()), TEXT_BRIGHT);
    let place = line(&card.place, strong(11.5), STEEL, rect.width());
    let list = line(&card.list, strong(11.5), if card.on { AMBER } else { STEEL_DIM }, rect.width() - place.size().x - 12.0);
    let y = rect.max.y - list.size().y;
    painter.galley(pos2(rect.max.x - place.size().x, y), place, STEEL);
    painter.galley(pos2(rect.min.x, y), list, AMBER);
}

/// A record on its platter, whose steel rim has the marks a deck's speed is read by: black vinyl in
/// grooves, the light catching it (still, as the light is), its label with a mark turning `spin`
/// round.
fn record(painter: &Painter, centre: Pos2, r: f32, spin: f32, card: &Card) {
    painter.circle_filled(centre + vec2(2.0, 3.5), r + 5.0, Color32::from_black_alpha(130));
    painter.circle(centre, r + 4.0, Color32::from_rgb(112, 110, 101), Stroke::new(1.0, metal::STEEL_EDGE));
    painter.circle_stroke(centre + vec2(-0.4, -0.5), r + 3.4, Stroke::new(0.8, Color32::from_white_alpha(90)));
    for k in 0..72 {
        let a = spin + TAU * k as f32 / 72.0;
        painter.circle_filled(centre + vec2(a.cos(), a.sin()) * (r + 2.2), 0.9, Color32::from_rgb(34, 33, 29));
    }
    painter.circle_filled(centre, r, Color32::from_rgb(17, 17, 15));
    for i in 0..12 {
        let ring = r * (0.42 + 0.0475 * i as f32);
        painter.circle_stroke(centre, ring, Stroke::new(0.8, Color32::from_white_alpha(if i % 4 == 0 { 17 } else { 8 })));
    }
    // The light on the grooves: two soft wedges, across from each other.
    for at in [-0.85f32, -0.85 + std::f32::consts::PI] {
        for (wide, alpha) in [(0.62, 6), (0.36, 7), (0.16, 8)] {
            let wedge: Vec<Pos2> = std::iter::once(centre)
                .chain((0..=8).map(|i| {
                    let a = at + (i as f32 / 8.0 - 0.5) * wide;
                    centre + vec2(a.cos(), a.sin()) * r * 0.97
                }))
                .collect();
            painter.add(egui::Shape::convex_polygon(wedge, Color32::from_white_alpha(alpha), Stroke::NONE));
        }
    }
    painter.circle_stroke(centre, r, Stroke::new(1.0, Color32::from_white_alpha(28)));
    // The label: its rings, a line of print across it and a mark, turning; the spindle.
    let label = r * 0.35;
    let ink = card.label.lerp_to_gamma(Color32::BLACK, 0.62);
    painter.circle_filled(centre, label, if card.on { card.label } else { card.label.lerp_to_gamma(Color32::BLACK, 0.35) });
    painter.circle_stroke(centre, label * 0.86, Stroke::new(1.0, ink));
    let (along, over) = (vec2(spin.cos(), spin.sin()), vec2(-spin.sin(), spin.cos()));
    painter.circle_filled(centre + along * label * 0.56, label * 0.15, ink);
    for (at, wide) in [(-0.42, 0.44), (-0.60, 0.28)] {
        let middle = centre + along * label * at;
        painter.line_segment([middle - over * label * wide, middle + over * label * wide], Stroke::new(1.2, ink));
    }
    painter.circle(centre, 2.6, metal::STEEL_BODY, Stroke::new(1.0, metal::STEEL_EDGE));
}

/// Where the arm's head belongs for a track so far in, of so long (`progress`, in seconds): over the
/// groove that plays ([`ARM`]), the first one while nobody can tell how long the track is; beside the
/// record with nothing playing.
fn arm_at(progress: Option<(f64, Option<f64>)>) -> f32 {
    match progress {
        Some((at, Some(length))) if length > 0.0 => ARM.0 + (ARM.1 - ARM.0) * (at / length).clamp(0.0, 1.0) as f32,
        Some(_) => ARM.0,
        None => ARM_AT_REST,
    }
}

/// The arm `dt` seconds on from where it was, on its way to `to`: quickly at first, then settling;
/// there at once where it has no place yet (the deck just opened, or nothing is to move).
fn arm_swung(from: Option<f32>, to: f32, dt: f32) -> f32 {
    let Some(from) = from else { return to };
    let arm = from + (to - from) * (1.0 - (-dt * 5.0).exp());
    if (arm - to).abs() > 0.002 { arm } else { to }
}

/// Which way the arm points from `pivot`, and how long it is, with its head `out` of the record's
/// radius `r` from its middle, on the side nearer the viewer.
fn arm_along(centre: Pos2, r: f32, pivot: Pos2, out: f32) -> (egui::Vec2, f32) {
    let (to, away) = (centre - pivot, (centre - pivot).length());
    // (A little shorter than its pivot is far from the spindle: the head comes in towards it.)
    let long = away - 0.10 * r;
    let reach = out * r;
    let turned = ((away * away + long * long - reach * reach) / (2.0 * away * long)).clamp(-1.0, 1.0).acos();
    (egui::Vec2::angled(to.angle() - turned), long)
}

/// The arm, turning about `pivot`: its head `out` of the record's radius from its middle; at rest
/// beside the record on its post.
fn tone_arm(painter: &Painter, centre: Pos2, r: f32, pivot: Pos2, out: f32) {
    let (along, long) = arm_along(centre, r, pivot, out);
    let head = pivot + along * long;
    // Its post, the shadow it throws, the weight behind its pivot, the tube, the head.
    let rest = pivot + arm_along(centre, r, pivot, ARM_AT_REST).0 * long * 0.55;
    painter.circle(rest, 3.6, metal::STEEL_SHADE, Stroke::new(1.0, metal::STEEL_EDGE));
    let shade = vec2(3.0, 4.0);
    painter.line_segment([pivot + shade, head + shade], Stroke::new(4.0, Color32::from_black_alpha(90)));
    let weight = [pivot - along * 9.0, pivot - along * 18.0];
    painter.line_segment(weight, Stroke::new(11.0, metal::STEEL_EDGE));
    painter.line_segment(weight, Stroke::new(8.6, metal::STEEL_SHADE));
    let side = vec2(along.y, -along.x);
    painter.line_segment([weight[0] + side * 2.4, weight[1] + side * 2.4], Stroke::new(1.4, metal::STEEL_BODY));
    painter.line_segment([pivot - along * 9.0, head], Stroke::new(4.6, metal::STEEL_EDGE));
    painter.line_segment([pivot - along * 9.0, head], Stroke::new(3.0, metal::STEEL_BODY));
    painter.line_segment([pivot - along * 9.0 + side * 0.7, head + side * 0.7], Stroke::new(1.0, metal::STEEL_SHINE));
    painter.circle(pivot, 10.5, metal::STEEL_SHADE, Stroke::new(1.2, metal::STEEL_EDGE));
    painter.circle_stroke(pivot, 8.0, Stroke::new(1.0, metal::STEEL_BODY));
    painter.add(metal::bolt(pivot, 4.4));
    // (The head turned in towards the groove, in brass.)
    let nose = egui::emath::Rot2::from_angle(0.42) * along;
    let flank = vec2(-nose.y, nose.x) * 3.6;
    let (back, front) = (head - nose * 3.0, head + nose * 10.0);
    painter.add(egui::Shape::convex_polygon(vec![back - flank, front - flank * 0.8, front + flank * 0.8, back + flank], AMBER_DIM, Stroke::new(1.0, metal::STEEL_EDGE)));
    painter.line_segment([back - flank * 0.5, front - flank * 0.4], Stroke::new(1.0, AMBER_BRIGHT));
}

/// The music's sound, band by band: brass bars from a dark well, each with the mark of its last
/// peak over it.
fn spectrum(painter: &Painter, rect: Rect, bars: &[f32], peaks: &[(f32, f32)]) {
    painter.rect_filled(rect, 2.0, Color32::from_black_alpha(90));
    let inner = rect.shrink2(vec2(6.0, 5.0));
    let n = bars.len().max(1);
    let gap = 2.0;
    let width = ((inner.width() - gap * (n - 1) as f32) / n as f32).max(1.0);
    for (i, (&bar, &(peak, _))) in bars.iter().zip(peaks).enumerate() {
        let x = inner.min.x + i as f32 * (width + gap);
        let height = (bar * inner.height()).max(1.0);
        let r = Rect::from_min_max(pos2(x, inner.max.y - height), pos2(x + width, inner.max.y));
        painter.add(ta_ui::metal::vgrad(r, AMBER_BRIGHT, AMBER_DEEP));
        if peak > 0.02 {
            let y = inner.max.y - peak * inner.height();
            painter.rect_filled(Rect::from_min_max(pos2(x, y - 1.5), pos2(x + width, y)), 0.0, TEXT_BRIGHT.gamma_multiply(0.75));
        }
    }
}

/// A time as a clock reads it: "3:07", "1:02:45".
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// How far into the track playing (`progress`: the time in, and its length where known): the
/// time, a groove filled that far in brass, the length; an empty groove while silent. Where the
/// length is known, a click or a drag along it (`scrub`: where to, while dragged) goes elsewhere
/// in the track, and with the keys left and right do, [`STEP`] seconds a press: the time to go to,
/// once let go.
fn progress_bar(ui: &mut egui::Ui, progress: Option<(f64, Option<f64>)>, height: f32, scrub: &mut Option<f32>) -> Option<f64> {
    // (Nothing to go through, nothing for the keys to stop at.)
    let seeks = matches!(progress, Some((_, Some(length))) if length > 0.0);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), if seeks { Sense::click_and_drag() } else { Sense::hover() });
    let font = strong(12.0);
    let figures = |text: String, color| ui.painter().layout_no_wrap(text, font.clone(), color);
    // (Room for the longest times either side, so the groove keeps its place as they change.)
    let (at, length) = match progress {
        Some((at, length)) => (Some(length.map_or(at, |l| at.min(l))), length),
        None => (None, None),
    };
    let room = at.into_iter().chain(length).map(|time| figures(clock(time), TEXT).size().x)
        .fold(figures("00:00".into(), TEXT).size().x, f32::max);
    let groove = Rect::from_min_max(pos2(rect.min.x + room + 10.0, rect.center().y - 3.0), pos2(rect.max.x - room - 10.0, rect.center().y + 3.0));
    // Seeking.
    let mut sought = None;
    let length = length.filter(|&l| l > 0.0 && at.is_some());
    match length {
        Some(l) => {
            let along = |x: f32| ((x - groove.min.x) / groove.width().max(1.0)).clamp(0.0, 1.0);
            if (response.dragged() || response.is_pointer_button_down_on())
                && let Some(p) = response.interact_pointer_pos()
            {
                *scrub = Some(along(p.x));
            }
            if response.drag_stopped() || response.clicked() {
                let to = scrub.take().or_else(|| response.interact_pointer_pos().map(|p| along(p.x)));
                sought = to.map(|f| f64::from(f) * l);
            }
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.has_focus() {
                ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
                let steps = ui.input(|i| i.num_presses(Key::ArrowRight) as f64 - i.num_presses(Key::ArrowLeft) as f64);
                if steps != 0.0 {
                    sought = Some((at.unwrap_or(0.0) + steps * STEP).clamp(0.0, l));
                }
            }
            response.widget_info(|| egui::WidgetInfo::slider(true, at.unwrap_or(0.0), t("Where the track is")));
            w::focus_ring(ui, &response, rect.shrink(1.0));
        }
        None => *scrub = None,
    }
    let shown = match (*scrub, length) {
        (Some(f), Some(l)) => Some(f64::from(f) * l),
        _ => at,
    };
    let painter = ui.painter();
    if let Some(at) = shown {
        let colour = if scrub.is_some() { AMBER_BRIGHT } else { TEXT_BRIGHT };
        let time = figures(clock(at), colour);
        painter.galley(pos2(rect.min.x + room - time.size().x, rect.center().y - time.size().y / 2.0), time, colour);
    }
    if let Some(l) = length {
        let total = figures(clock(l), STEEL);
        painter.galley(pos2(rect.max.x - room, rect.center().y - total.size().y / 2.0), total, STEEL);
    }
    painter.add(ta_ui::metal::well(groove, INSET));
    if let (Some(at), Some(l)) = (shown, length) {
        let x = groove.min.x + (groove.width() * (at / l) as f32).clamp(0.0, groove.width());
        let fill = Rect::from_min_max(groove.min + vec2(1.0, 1.0), pos2(x, groove.max.y - 1.0));
        if fill.width() > 0.5 {
            painter.add(ta_ui::metal::vgrad(fill, AMBER_BRIGHT, AMBER_DIM));
        }
        let knob = if response.hovered() || response.has_focus() || scrub.is_some() { 5.5 } else { 4.5 };
        painter.circle_filled(pos2(x, groove.center().y), knob + 1.0, Color32::from_black_alpha(140));
        painter.circle_filled(pos2(x, groove.center().y), knob, AMBER_BRIGHT);
    }
    sought
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_a_clock() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(64.4), "1:04");
        assert_eq!(clock(204.99), "3:24");
        assert_eq!(clock(3_765.0), "1:02:45");
    }

    /// The spectrum rises at once and falls slowly; its peaks hold, then fall; silent, all
    /// settles to nothing.
    #[test]
    fn the_spectrum_rises_quickly_and_settles_slowly() {
        let mut jukebox = Jukebox::default();
        let mut bands = [0.0f32; BANDS];
        bands[3] = 0.9;
        for _ in 0..10 {
            jukebox.ease_spectrum(&bands, true, 1.0 / 60.0);
        }
        assert!(jukebox.bars[3] > 0.85 && jukebox.bars[4] == 0.0, "{:?}", &jukebox.bars[..6]);
        jukebox.ease_spectrum(&[0.0; BANDS], true, 0.1);
        assert!(jukebox.bars[3] > 0.6 && jukebox.peaks[3].0 > 0.85, "the bar falls slowly, its peak holds");
        for _ in 0..200 {
            jukebox.ease_spectrum(&bands, false, 1.0 / 30.0);
        }
        assert!(jukebox.bars.iter().chain(jukebox.peaks.iter().map(|p| &p.0)).all(|&b| b == 0.0));
    }

    /// The arm's head is over the groove that plays: the first as the track begins, the last as it
    /// ends, never past either; beside the record while nothing plays.
    #[test]
    fn the_arm_stands_where_the_track_is() {
        assert_eq!(arm_at(None), ARM_AT_REST);
        assert_eq!(arm_at(Some((0.0, Some(200.0)))), ARM.0);
        assert_eq!(arm_at(Some((100.0, Some(200.0)))), (ARM.0 + ARM.1) / 2.0);
        assert_eq!((arm_at(Some((200.0, Some(200.0)))), arm_at(Some((260.0, Some(200.0))))), (ARM.1, ARM.1));
        // (Not known how long, or a broken file's nought: its first groove.)
        assert_eq!([None, Some(0.0)].map(|length| arm_at(Some((75.0, length)))), [ARM.0; 2]);
        // As drawn, on decks of every size the jukebox has: the head as far from the spindle, off
        // the platter at rest, always on the side nearer the viewer, and clear of the fader's room.
        for tall in [DECK.0, 140.0, DECK.1] {
            let r = tall / 2.0 - 10.0;
            let (centre, pivot) = (pos2(13.0 + r, tall / 2.0), pos2(13.0 + 2.0 * r + 29.0, 27.0));
            for out in [ARM.0, 0.7, ARM.1, ARM_AT_REST] {
                let (along, long) = arm_along(centre, r, pivot, out);
                let head = pivot + along * long;
                assert!(((head - centre).length() - out * r).abs() < 0.1, "{out} of {r}: {head:?}");
                assert!(head.y > centre.y && head.x < centre.x + r + ARM_ROOM, "{out} of {r}: {head:?}");
            }
        }
    }

    /// The keys go through the track, five seconds a press, never out of it, and the bar keeps its
    /// arrows; where nobody can tell how long the track is, or nothing plays, they do not stop at it.
    /// The fader keeps up and down for itself.
    #[test]
    fn the_track_and_the_volume_go_by_the_keys() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let press = |key: Option<Key>, progress: Option<(f64, Option<f64>)>| {
            let events = key.map(|key| [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() })).into_iter().flatten().collect();
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), events, ..Default::default() };
            let (mut sought, mut volume, mut focus) = (None, Vec::new(), "");
            ctx.run_ui(input, |ui| {
                let bar = ui.allocate_ui(vec2(300.0, 30.0), |ui| {
                    let before = ui.next_auto_id();
                    sought = progress_bar(ui, progress, 26.0, &mut None);
                    ui.memory(|m| m.has_focus(before))
                });
                let on = ui.button("Play").has_focus();
                volume_fader(ui, Rect::from_min_size(pos2(320.0, 40.0), vec2(26.0, 140.0)), 0.5, &mut volume);
                focus = if bar.inner { "bar" } else if on { "play" } else if ui.memory(|m| m.focused()).is_some() { "fader" } else { "" };
            })
            .drop_without_applying_deltas();
            (sought, volume, focus)
        };
        let playing = |at: f64| Some((at, Some(100.0)));
        press(None, playing(50.0));
        press(Some(Key::Tab), playing(50.0));
        assert_eq!(press(None, playing(50.0)).2, "bar");
        press(None, playing(50.0));
        let seek = |key: Key, at: f64| {
            let (sought, _, focus) = press(Some(key), playing(at));
            assert_eq!(focus, "bar", "its own arrows");
            sought
        };
        assert_eq!([seek(Key::ArrowRight, 50.0), seek(Key::ArrowLeft, 50.0), seek(Key::ArrowRight, 98.0), seek(Key::ArrowLeft, 2.0)], [Some(55.0), Some(45.0), Some(100.0), Some(0.0)]);
        // On to the fader, which is as good a control.
        press(Some(Key::Tab), playing(50.0));
        press(Some(Key::Tab), playing(50.0));
        assert_eq!(press(None, playing(50.0)).2, "fader");
        press(None, playing(50.0));
        for (key, louder) in [(Key::ArrowUp, true), (Key::ArrowDown, false)] {
            let (_, asked, _) = press(Some(key), playing(50.0));
            assert!(matches!(asked[..], [JukeboxRequest::Volume { level, done: true }] if (level > 0.5) == louder), "{key:?}");
            assert_eq!(press(None, playing(50.0)).2, "fader", "{key:?} is its own");
        }
        // A track nobody knows the length of, and none at all: nothing to stop at.
        for progress in [Some((75.0, None)), None] {
            ctx.memory_mut(|m| m.stop_text_input());
            press(None, progress);
            press(Some(Key::Tab), progress);
            assert_eq!(press(None, progress).2, "play");
        }
    }

    /// It swings there without going past, in about a second whatever the frame rate, and stays;
    /// with nothing to move it stands there at once. The deck as it opens has it in its place, and
    /// it goes home when the music stops.
    #[test]
    fn the_arm_swings_over_and_settles() {
        for fps in [30.0f32, 144.0] {
            let (mut arm, mut frames) = (ARM_AT_REST, 0);
            while arm != ARM.0 {
                let next = arm_swung(Some(arm), ARM.0, 1.0 / fps);
                assert!(next < arm && next >= ARM.0, "{arm} then {next}");
                (arm, frames) = (next, frames + 1);
            }
            assert!((0.8..1.6).contains(&(frames as f32 / fps)), "{frames} frames at {fps} a second");
            assert_eq!(arm_swung(Some(arm), ARM.0, 1.0 / fps), ARM.0);
        }
        assert_eq!(arm_swung(None, ARM.0, 0.016), ARM.0);

        // The jukebox itself, playing half a track, then stopped.
        let mut jukebox = Jukebox { open: true, ..Jukebox::default() };
        jukebox.replace_tracks(&[]);
        jukebox.lengths.insert("music/2.mp3".into(), Some(100.0));
        let source: Arc<dyn ta_audio::SoundSource> = Arc::new(ta_audio::MemorySource::default());
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let show = |jukebox: &mut Jukebox, on: bool, frames: usize| {
            for _ in 0..frames {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() };
                let music = Music { track: Some("music/2.mp3"), on, position: Some(50.0), bands: &[0.0; BANDS] };
                ctx.run_ui(input, |ui| {
                    jukebox.draw(ui.ctx(), &["music/2.mp3".to_string()], &[], &music, &source, &Default::default(), (60.0, 60.0), 700.0, None);
                })
                .drop_without_applying_deltas();
            }
            jukebox.arm.unwrap()
        };
        let halfway = (ARM.0 + ARM.1) / 2.0;
        assert_eq!(show(&mut jukebox, true, 1), halfway, "in its place as the deck opens");
        let leaving = show(&mut jukebox, false, 6);
        assert!(leaving > halfway && leaving < ARM_AT_REST, "on its way home: {leaving}");
        assert_eq!(show(&mut jukebox, false, 200), ARM_AT_REST);
        assert_eq!(show(&mut jukebox, true, 200), halfway);
        ta_ui::motion::set_reduced(&ctx, true);
        assert_eq!(show(&mut jukebox, false, 1), ARM_AT_REST, "at once with reduced motion");
    }

    #[test]
    fn sections_count_their_tracks_and_total_their_lengths() {
        assert_eq!(section("YOUR MUSIC", [Some(60.0), Some(125.0)].into_iter()).text(), "YOUR MUSIC · 2 TRACKS · 3:05");
        assert_eq!(section("YOUR MUSIC", [Some(60.0), None].into_iter()).text(), "YOUR MUSIC · 2 TRACKS");
        assert_eq!(section("YOUR MUSIC", [Some(61.0)].into_iter()).text(), "YOUR MUSIC · 1 TRACK · 1:01");
    }

    #[test]
    fn tas_tracks_go_by_their_parts() {
        assert_eq!(ta_track_name("music/2.mp3"), "Battle theme 1");
        assert_eq!(ta_track_name("music/11.mp3"), "Peace theme 1");
        assert_eq!(ta_track_name("music/0.mp3"), "Victory");
        assert_eq!(ta_track_name("music/17.ogg"), "Briefing");
        // Forged Alliance's soundtrack, by its parts.
        assert_eq!(ta_track_name("music/supcom/menu.flac"), "Menu theme");
        assert_eq!(ta_track_name("music/supcom-menus/menu.flac"), "Menu theme", "the menus' theme's music, by its name");
        assert_eq!(ta_track_name("music/supcom/building_2.flac"), "Building theme 2");
        assert_eq!(ta_track_name("music/supcom/battle_4.flac"), "Battle theme 4");
        assert_eq!(ta_track_name("music/supcom/briefing_6.flac"), "Briefing 6");
        assert_eq!(ta_track_name("music/supcom/film_credits.flac"), "Credits");
        // A mod's soundtrack, by its files' names.
        assert_eq!(ta_track_name("music/ashes/dawn_patrol.ogg"), "dawn patrol");
        assert_eq!(ta_track_name("music/ashes/2.ogg"), "2", "not one of TA's");
    }

    #[test]
    fn looking_again_replaces_stale_file_metadata_but_keeps_the_soundtrack_cache() {
        let file = PathBuf::from("my_track.wav");
        let key = format!("file:{}", file.display());
        let mut jukebox = Jukebox::default();
        jukebox.replace_tracks(std::slice::from_ref(&file));
        jukebox.lengths.insert(key.clone(), Some(12.0));
        jukebox.lengths.insert("music/2.mp3".into(), Some(90.0));
        let (old_send, old_read) = mpsc::channel();
        jukebox.read = Some(old_read);
        jukebox.reading.insert(key.clone());
        old_send.send(TrackMetadata { path: key.clone(), length: Some(12.0), title: Some("Old title".into()) }).unwrap();

        jukebox.replace_tracks(std::slice::from_ref(&file));
        assert!(jukebox.read.is_none());
        assert!(jukebox.reading.is_empty());
        assert_eq!(jukebox.length(&key), None);
        assert_eq!(jukebox.length("music/2.mp3"), Some(90.0));
        assert_eq!(jukebox.name_of(&key), "my track");
        assert!(old_send.send(TrackMetadata { path: key.clone(), length: Some(12.0), title: None }).is_err());

        let (send, read) = mpsc::channel();
        jukebox.read = Some(read);
        send.send(TrackMetadata { path: key.clone(), length: Some(25.0), title: Some("Updated title".into()) }).unwrap();
        drop(send);
        let source: Arc<dyn ta_audio::SoundSource> = Arc::new(ta_audio::MemorySource::default());
        jukebox.read_metadata(Vec::new(), &source);
        assert_eq!(jukebox.name_of(&key), "Updated title");
        assert_eq!(jukebox.length(&key), Some(25.0));
    }
}
