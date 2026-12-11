//! Soundtracks beside TA's own music: a mod's folder of `music/` with a list of its tracks,
//! `music/<folder>/soundtrack.toml`, each track by the part it plays in the game (the launcher's
//! import of Forged Alliance's music is one: `music/supcom/`). The list names the soundtrack, may
//! name the sides it belongs to (SOUNDTRACK's BY SIDE plays it for them) and may say it plays in
//! TA's place (`replaces_ta`):
//!
//! ```toml
//! name = "Ashes of the Core"
//! sides = ["CORE"]
//! replaces_ta = false
//!
//! [[track]]
//! file = "music/ashes/battle_1.ogg"
//! part = "battle"
//! number = 1
//! ```
//!
//! The game makes its playlists of them (`apps/ta_game/src/audio.rs`), the jukebox lists each as
//! a section of its own, and the mod check reads the lists as the game does ([`read`]).

use serde::Deserialize;

use crate::scenario::Unread;

/// A soundtrack's list, in its folder of `music/`.
pub const LIST: &str = "soundtrack.toml";

/// The parts a track may play (the game's playlists): the menus' and the briefings' music (`menu`,
/// `briefing`), at peace (`building`), in battle (`battle`), a battle won and lost (`victory`,
/// `defeat`), and the films' (`film`: kept for them, never in a playlist).
pub const PARTS: [&str; 7] = ["menu", "briefing", "building", "battle", "victory", "defeat", "film"];

/// The kinds of file the game plays music from, by extension: Ogg Vorbis, FLAC, WAV, MP3 and
/// M4A (AAC), as `ta_audio`'s music decoder reads them (its own music too).
pub const FORMATS: [&str; 5] = ["ogg", "flac", "wav", "mp3", "m4a"];

/// Whether a file's first bytes are those of a kind of sound the music decoder reads, whatever
/// it is named: Ogg, FLAC, a RIFF WAVE, MP3 (an ID3 tag or a frame's sync), MP4 (M4A).
pub fn decodable(bytes: &[u8]) -> bool {
    // (An ID3 tag may come before a FLAC's mark as before an MP3's frames.)
    let after_id3 = if bytes.starts_with(b"ID3") && bytes.len() >= 10 {
        let size = bytes[6..10].iter().fold(0usize, |n, &b| (n << 7) | usize::from(b & 0x7f));
        bytes.get(10 + size..).unwrap_or_default()
    } else {
        bytes
    };
    bytes.starts_with(b"OggS")
        || after_id3.starts_with(b"fLaC")
        || bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WAVE"
        || bytes.starts_with(b"ID3")
        || after_id3.len() >= 2 && after_id3[0] == 0xff && after_id3[1] & 0xe0 == 0xe0
        || bytes.len() >= 8 && &bytes[4..8] == b"ftyp"
}

/// Soundtracks whose lists were made before lists had names (the launcher's import of Forged
/// Alliance's music, by its folder): the name and sides such a list is taken to have.
const NAMELESS: [(&str, &str, &[&str]); 1] = [("supcom", "Forged Alliance", &["UEF", "CYBRAN", "AEON", "SERAPHIM"])];

/// A track of a soundtrack: its file (as the game's files name it, normalised: a name alone is
/// the soundtrack's folder's file of that name), the part it plays ([`PARTS`]) and its number in
/// that part (from 1; 0 where the list gives none).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Track {
    pub file: String,
    pub part: String,
    #[serde(default)]
    pub number: usize,
}

/// A soundtrack as its list gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Soundtrack {
    /// Its folder in `music/` (lower case): what tells it from another.
    pub folder: String,
    /// Its name as the list gives it (in English), for the jukebox and SOUNDTRACK: the folder's
    /// where it gives none.
    pub name: String,
    /// The sides it belongs to (upper case): BY SIDE plays it where the player commands one.
    pub sides: Vec<String>,
    /// It plays in TA's place: its parts are TA's in the game's playlists (TA's own where it has
    /// none of a part), whatever SOUNDTRACK says; else it is one of the others SOUNDTRACK offers
    /// beside TA's.
    pub replaces_ta: bool,
    pub tracks: Vec<Track>,
}

#[derive(Deserialize)]
struct List {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    sides: Option<Vec<String>>,
    #[serde(default)]
    replaces_ta: bool,
    #[serde(default)]
    track: Vec<Track>,
}

/// The keys a list has, and its tracks' (others the game does not read).
pub const KEYS: [&str; 4] = ["name", "sides", "replaces_ta", "track"];
pub const TRACK_KEYS: [&str; 4] = ["file", "part", "number", "seconds"];

/// The path of the list of the soundtrack in `music/<folder>/`.
pub fn list_path(folder: &str) -> String {
    format!("music/{}/{LIST}", folder.to_ascii_lowercase())
}

/// The soundtrack of the folder `folder` from its list's text, as the game reads it (its tracks'
/// files normalised).
pub fn parse(folder: &str, text: &str) -> Result<Soundtrack, Unread> {
    let list: List = toml::from_str(text).map_err(|e| Unread::of(&e, text))?;
    let folder = folder.to_ascii_lowercase();
    let nameless = NAMELESS.iter().find(|(f, ..)| *f == folder);
    let name = list.name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).or_else(|| nameless.map(|(_, name, _)| name.to_string())).unwrap_or_else(|| folder.clone());
    let sides = list.sides.unwrap_or_else(|| nameless.map_or_else(Vec::new, |(.., sides)| sides.iter().map(|s| s.to_string()).collect()));
    Ok(Soundtrack {
        name,
        sides: sides.iter().map(|s| s.trim().to_ascii_uppercase()).filter(|s| !s.is_empty()).collect(),
        replaces_ta: list.replaces_ta,
        tracks: list.track.into_iter().map(|t| Track { file: track_file(&folder, &t.file), ..t }).collect(),
        folder,
    })
}

/// A track's file as the game's files name it: as the list gives it (normalised), or in the
/// soundtrack's folder where the list gives a name alone.
fn track_file(folder: &str, file: &str) -> String {
    let file = ta_vfs::normalize(file);
    if file.contains('/') { file } else { format!("music/{folder}/{file}") }
}

/// Every soundtrack of the game's files: each folder of `music/` with a list, in the folders'
/// order (a list that does not read is left out, and logged).
pub fn read(vfs: &ta_vfs::Vfs) -> Vec<Soundtrack> {
    let mut out = Vec::new();
    for folder in vfs.subdirs("music") {
        let path = list_path(&folder);
        let Some(bytes) = vfs.read_opt(&path) else { continue };
        match parse(&folder, &String::from_utf8_lossy(&bytes)) {
            Ok(soundtrack) => out.push(soundtrack),
            Err(e) => log::warn!("{path}: {e}"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list read as the game reads it: its name, sides (upper case) and place; its tracks'
    /// files normalised, a track's number 0 where it gives none. Forged Alliance's lists made
    /// before lists had names keep its name and factions.
    #[test]
    fn a_soundtracks_list_is_read_with_its_name_sides_and_tracks() {
        let s = parse("Ashes", "name = \"Ashes of the Core\"\nsides = [\"core\"]\nreplaces_ta = true\n\n[[track]]\nfile = \"Music/Ashes/Battle_1.ogg\"\npart = \"battle\"\n").unwrap();
        assert_eq!((s.folder.as_str(), s.name.as_str(), s.sides.as_slice(), s.replaces_ta), ("ashes", "Ashes of the Core", &["CORE".to_string()][..], true));
        assert_eq!(s.tracks, [Track { file: "music/ashes/battle_1.ogg".into(), part: "battle".into(), number: 0 }]);
        let fa = parse("supcom", "[[track]]\nfile = \"music/supcom/battle.flac\"\npart = \"battle\"\nnumber = 1\nseconds = 120.5\n").unwrap();
        assert_eq!((fa.name.as_str(), fa.sides.len(), fa.replaces_ta), ("Forged Alliance", 4, false));
        let near = parse("score", "[[track]]\nfile = \"Dawn.ogg\"\npart = \"menu\"\n").unwrap();
        assert_eq!(near.tracks[0].file, "music/score/dawn.ogg", "a name alone: the folder's file");
        let unnamed = parse("score", "").unwrap();
        assert_eq!((unnamed.name.as_str(), unnamed.sides.len(), unnamed.tracks.len()), ("score", 0, 0), "a folder's name where the list gives none");
        let fault = parse("score", "name = \"S\"\n[[track]]\nfile = 3\n").unwrap_err();
        assert_eq!(fault.line, Some(3), "{fault:?}");
    }

    /// The kinds of sound the music decoder reads, by their first bytes, not their names.
    #[test]
    fn music_is_known_by_its_first_bytes() {
        let mut wave = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        wave.extend([0; 8]);
        for bytes in [&b"OggS\0\x02"[..], b"fLaC\0\0\0\x22", &wave, b"ID3\x04\0\0\0\0\0\0", &[0xff, 0xfb, 0x90, 0x64], b"\0\0\0\x20ftypM4A "] {
            assert!(decodable(bytes), "{bytes:?}");
        }
        assert!(decodable(b"ID3\x04\0\0\0\0\0\x02\0\0fLaC"), "a FLAC after an ID3 tag");
        for bytes in [&b""[..], b"not music at all", b"MThd\0\0\0\x06", b"RIFF\0\0\0\0AVI "] {
            assert!(!decodable(bytes), "{bytes:?}");
        }
    }
}
