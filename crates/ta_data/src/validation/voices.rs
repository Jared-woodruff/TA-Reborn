//! The mod check of how a mod's computer players speak (docs/MODDING.md): their names and lines
//! (`chatter/*.toml`, `ta_data::chatter`), how a side's transmissions look (`[TRANSMISSION]` in its side
//! data, `ta_data::transmission`) and the pictures a scenario's messages come with. What the game would
//! pass over, or show otherwise than meant, is told with the file and, where it can be, the line; what
//! the mod brings is told among how TA Reborn plays it (`engine.voices`, `engine.transmissions`).

use ta_formats::tdf::TdfSection;

use super::*;
use crate::{chatter, scenario, transmission};

/// What the mod brings of them: the sides that speak so (or the files for any side's), and the sides with
/// a card of their own.
#[derive(Default)]
pub(super) struct VoiceUses {
    speakers: Vec<String>,
    cards: Vec<String>,
}

/// What to do with a picture a card cannot show.
const PICTURE_FORMAT: &str = en("Give a PNG, a JPEG, a GIF or a PCX of at most 16 MB and 2048 pixels a side, by its path from the top of the mod (bitmaps/chief.png).");

impl Scan<'_> {
    /// The mod's ways of speaking (`chatter/*.toml` of its own): each read, its moments, blanks and
    /// manner those the game has, its lines no longer than a card has room for; sides the game data has
    /// not.
    pub(super) fn voices(&mut self, target: &str, progress: &mut dyn FnMut(Progress<'_>) -> bool) {
        let mut sides: Option<Vec<String>> = None;
        for path in self.vfs.layer_list(target, "chatter", Some("toml")) {
            if !self.going_on(progress, &path) {
                return;
            }
            let Some(text) = self.layer_text(target, &path) else { continue };
            let read = chatter::Manner::read(&text);
            self.count_content(read.is_ok());
            let (manner, faults) = match read {
                Ok(read) => read,
                Err(fault) => {
                    let words = enf("The game cannot read these computer players' names and lines, so nobody speaks so: {error}", [("error", Words::raw(fault.message).into())]);
                    self.content_issue(Severity::Error, "chatter.unread", &path, fault.line, words, en("Correct the file as docs/MODDING.md describes computer players' names and words."));
                    if self.halted { return; }
                    continue;
                }
            };
            for fault in &faults {
                use chatter::Fault;
                let moments = en("Use the moments and the blanks docs/MODDING.md lists.");
                let (line, words, suggestion) = match fault {
                    Fault::Like(like) => (chatter::key_line(&text, "like"),
                        enf("The file's like is {like}, no manner of TA Reborn's: for the lines it does not give, {taken} is taken.", [("like", Fill::name(like)), ("taken", Fill::name(chatter::LIKE_WITHOUT))]),
                        en("Use proud, cold or brash, or none for silence at the moments the file leaves out.")),
                    Fault::Moment(moment) => (chatter::moment_line(&text, moment),
                        enf("The file gives lines for {moment}, no moment a computer player speaks at: they are never said.", [("moment", Fill::name(moment))]), moments),
                    Fault::NotWords(moment) => (chatter::moment_line(&text, moment),
                        enf("The lines for {moment} are neither words nor a list of them: the game passes them over.", [("moment", Fill::name(moment))]),
                        en("Give one line in quotes, or a list of them.")),
                    Fault::Blank { moment, blank } => (chatter::moment_line(&text, moment),
                        enf("A line for {moment} has the blank {blank}, which the game does not fill there: it is said as it is written.", [("moment", Fill::name(moment)), ("blank", Fill::name(blank))]), moments),
                    Fault::Long { moment, characters } => (chatter::moment_line(&text, moment),
                        enf("A line for {moment} is {characters} characters long, more than the {most} a transmission's card has room for.", [("moment", Fill::name(moment)), ("characters", Fill::number(characters)), ("most", Fill::number(chatter::LONGEST))]),
                        en("Say it in fewer words, or make two lines of it.")),
                };
                self.content_issue(Severity::Warning, "chatter.line", &path, line, words, suggestion);
                if self.halted { return; }
            }
            if !manner.sides.is_empty() {
                let known = sides.get_or_insert_with(|| crate::GameData::load(self.vfs).sides.iter().map(|s| s.name.to_ascii_uppercase()).collect());
                let missing: Vec<&String> = manner.sides.iter().filter(|s| !known.contains(s)).collect();
                if !missing.is_empty() {
                    let words = enf("These names and lines are for sides the game data has not with the mod: {sides}. They are used only beside a mod that has them.", [("sides", Fill::List(missing.iter().map(|s| Fill::name(s.as_str())).collect()))]);
                    self.content_issue(Severity::Info, "chatter.sides", &path, chatter::key_line(&text, "sides"), words, en("Nothing to do if they are meant for another mod's sides; else name sides as the side data does."));
                    if self.halted { return; }
                }
            }
            let speakers = if manner.sides.is_empty() { vec![path.clone()] } else { manner.sides };
            for speaker in speakers {
                if !self.engine.voices.speakers.contains(&speaker) { self.engine.voices.speakers.push(speaker); }
            }
        }
    }

    /// How the transmissions of the side `name` look (`[TRANSMISSION]` in its section `side` of `path`):
    /// its pictures there and read as its card reads them, its light a colour.
    pub(super) fn side_transmission(&mut self, path: &str, side: &TdfSection, name: &str, refs: &mut Vec<Reference>) {
        let Some(section) = transmission::section(side) else { return };
        let own = self.own(path);
        for (key, words) in [("Picture", en("{name} transmission picture")), ("Frame", en("{name} transmission frame"))] {
            let wanted = section.get(key).unwrap_or("").trim();
            if wanted.is_empty() { continue; }
            if key == "Picture" && !transmission::is_file(wanted) {
                refs.push(Reference::new("unit", wanted, part(words, name), Severity::Warning));
                continue;
            }
            let file = ta_vfs::normalize(wanted);
            refs.push(Reference::new("file", &file, part(words, name), Severity::Warning));
            if own && let Some(words) = self.unreadable_picture(&file) {
                self.issue(Severity::Warning, "side.transmission", path, words, PICTURE_FORMAT);
            }
        }
        if let Some(color) = section.get("Color").map(str::trim).filter(|c| !c.is_empty())
            && crate::weapon::rgb(color).is_none()
        {
            let words = enf("{name}'s transmissions' Color={value} is not three numbers, red, green and blue: they are lit in the player's colour.", [("name", Fill::name(name)), ("value", Fill::name(color))]);
            self.issue(Severity::Warning, "side.transmission", path, words, en("Write a colour as red, green and blue from 0 to 1: Color=1 0.5 0;"));
        }
        if transmission::TransmissionDef::of(side).is_none() {
            self.issue(Severity::Warning, "side.transmission", path, enf("{name}'s [TRANSMISSION] gives nothing the game reads: its transmissions look as any side's.", [("name", Fill::name(name))]), en("Give it a Picture, a Frame, a Color or a Heading, or leave it out."));
        } else if own && !self.engine.voices.cards.iter().any(|n| n.eq_ignore_ascii_case(name.trim())) {
            self.engine.voices.cards.push(name.trim().to_ascii_uppercase());
        }
    }

    /// A picture `file` of the game's files that a card cannot show: what is wrong with it (none: it
    /// reads, or is not there, which is told as what is missing is).
    fn unreadable_picture(&self, file: &str) -> Option<Words> {
        let bytes = self.vfs.exists(file).then(|| self.vfs.read(file).ok()).flatten()?;
        let error = transmission::decode(file, bytes).err()?;
        Some(enf("The picture {path} does not read as a transmission's: {error}. The card goes without it.", [("path", Fill::name(file)), ("error", Words::raw(error).into())]))
    }

    /// The pictures the messages of a scenario (`text`, the file `path`) come with: each one of the game's
    /// files that reads, or a unit's.
    pub(super) fn message_pictures(&mut self, path: &str, text: &str, s: &scenario::Scenario, data: &crate::GameData) {
        let mut told: Vec<&str> = Vec::new();
        for picture in s.messages.iter().map(|m| m.picture.trim()).filter(|p| !p.is_empty()) {
            if told.contains(&picture) { continue; }
            told.push(picture);
            let (words, suggestion) = if transmission::is_file(picture) {
                let file = ta_vfs::normalize(picture);
                if !self.vfs.exists(&file) {
                    (enf("A message comes with the picture {path}, which is not there: its card shows the speaker's Commander.", [("path", Fill::name(picture))]), PICTURE_FORMAT)
                } else if let Some(words) = self.unreadable_picture(&file) {
                    (words, PICTURE_FORMAT)
                } else {
                    continue;
                }
            } else if data.unit(picture).is_none() {
                (enf("A message comes with the picture of {unit}, no unit the game data has: its card shows the speaker's Commander.", [("unit", Fill::name(picture))]),
                    en("Name a unit by its UnitName, or a picture by its path with its ending."))
            } else {
                continue;
            };
            self.content_issue(Severity::Warning, "scenario.picture", path, scenario::line_naming(text, picture), words, suggestion);
            if self.halted { return; }
        }
    }

    /// What the mod brings of them, among how TA Reborn plays it (`add`: `engine_uses`').
    pub(super) fn voice_uses(uses: &VoiceUses, add: &mut dyn FnMut(&str, Support, Words, &str), named: &dyn Fn(&[String]) -> Fill) {
        if !uses.speakers.is_empty() {
            add("engine.voices", Support::Played, enf("Names and lines of its own for computer players: {names}.", [("names", named(&uses.speakers))]),
                en("TA Reborn's computer players of these sides, or of any where a file names none, go by these names and say these lines, in the player's language where the mod translates them. It changes nothing in how they play."));
        }
        if !uses.cards.is_empty() {
            add("engine.transmissions", Support::Played, enf("Transmission cards of their own for the sides {names}.", [("names", named(&uses.cards))]),
                en("What a computer player of the side says comes in on a card with this picture, light, frame and heading."));
        }
    }
}
