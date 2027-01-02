//! The mod check of what a mod brings for setting battles up and for their music
//! (docs/MODDING.md): scenarios (`scenarios/*.toml`), soundtracks (`music/<folder>/soundtrack.toml`)
//! and mutator presets (`mutators/*.toml`). Each file is read as the game reads it, and what the
//! game would refuse or pass over is told with the file and, where it can be, the line; what the
//! mod brings of them is told among how TA Reborn plays it (`engine.scenarios`,
//! `engine.soundtracks`, `engine.presets`).

use super::*;
use crate::{mutators, scenario, soundtrack};

/// What the mod brings of them: its scenarios' titles, its soundtracks' names (and how many play
/// in TA's place), its presets' names.
#[derive(Default)]
pub(super) struct ContentUses {
    scenarios: Vec<String>,
    soundtracks: Vec<String>,
    replacing: usize,
    presets: Vec<String>,
}

/// Whether `own` (the mod's files) holds any of them, or its computer players' words (`chatter/*.toml`,
/// `validation/voices.rs`): a mod of them alone is not one the checks have nothing to read in.
pub(super) fn any(own: &[&str]) -> bool {
    own.iter().any(|p| ["scenarios", "mutators", "chatter"].iter().any(|folder| direct(p, folder, "toml")) || soundtrack_folder(p).is_some())
}

/// The folder of a soundtrack's list, where `path` is one (`music/<folder>/soundtrack.toml`).
fn soundtrack_folder(path: &str) -> Option<&str> {
    let (folder, file) = path.strip_prefix("music/")?.split_once('/')?;
    (file == soundtrack::LIST && !folder.is_empty()).then_some(folder)
}

/// Whether `path` is a file of a soundtrack's folder (`music/<folder>/...`, the folder with a
/// list): the game finds it there through the list.
pub(super) fn in_soundtrack(vfs: &Vfs, path: &str) -> bool {
    path.strip_prefix("music/").and_then(|rest| rest.split_once('/')).is_some_and(|(folder, file)| !file.contains('/') && vfs.exists(&soundtrack::list_path(folder)))
}

/// What to do with a scenario that does not read.
const SCENARIO_FORMAT: &str = en("Correct it as docs/MODDING.md describes scenarios (TA Reborn's own, in its apps/ta_game/scenarios, show every key).");

impl Scan<'_> {
    /// The mod's scenarios, soundtracks, mutator presets and computer players' words (the target's; none
    /// where the check is of no mod), `progress` told of each file before it is read: returning false cancels the
    /// check there, as it does among the game data's files.
    pub(super) fn content(&mut self, progress: &mut dyn FnMut(Progress<'_>) -> bool) {
        let Some(target) = self.options.target_layer.clone() else { return };
        self.scenarios(&target, progress);
        if self.halted { return; }
        self.soundtracks(&target, progress);
        if self.halted { return; }
        self.presets(&target, progress);
        if self.halted { return; }
        self.voices(&target, progress);
    }

    /// Whether the check goes on to `path`: not once it has stopped, nor where `progress` cancels
    /// it (told as among the game data's files: `validation.cancelled`).
    pub(super) fn going_on(&mut self, progress: &mut dyn FnMut(Progress<'_>) -> bool, path: &str) -> bool {
        if self.halted {
            return false;
        }
        if progress(Progress { checked: self.report.counts.files_checked, total: self.report.counts.files_total, path }) {
            return true;
        }
        self.stop("validation.cancelled", path, en("Validation was cancelled; remaining files and references were not checked."), en("Run validation again to obtain a complete report."));
        false
    }

    /// A finding about a file of the mod's (`line` from 1, where known): the mod's, whatever a
    /// later layer's file of the same name does.
    pub(super) fn content_issue(&mut self, severity: Severity, code: &str, path: &str, line: Option<usize>, words: Words, suggestion: &str) {
        let before = self.report.issues.len();
        self.issue_at(severity, code, path, line.and_then(|l| u32::try_from(l).ok()), words, suggestion);
        if self.report.issues.len() > before && let (Some(issue), Some(target)) = (self.report.issues.last_mut(), &self.options.target_layer) {
            issue.layer = target.clone();
        }
    }

    /// A file of the layer `layer`, as text; none, told and counted, where it does not read.
    pub(super) fn layer_text(&mut self, layer: &str, path: &str) -> Option<String> {
        match self.vfs.read_layer(layer, path) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e) => {
                self.content_issue(Severity::Error, "file.read", path, None, enf("This file cannot be read: {error}", [("error", Words::raw(e.to_string()).into())]), en("Reinstall the package and check that its archives are intact and readable."));
                self.count_content(false);
                None
            }
        }
    }

    /// One of the mod's files of them checked (`read`: whether it reads as the game reads it):
    /// counted among the files checked and the mod's own, as the files the game's data is read
    /// from are.
    pub(super) fn count_content(&mut self, read: bool) {
        let counts = &mut self.report.counts;
        counts.files_total += 1;
        counts.files_checked += 1;
        counts.files_failed += u64::from(!read);
        if let Some(own) = &mut counts.own {
            own.files += 1;
            own.failed += u64::from(!read);
        }
    }

    /// The mod's scenarios (`scenarios/*.toml` of its own, as the game lists them, whatever a
    /// later mod's file of the same name): each read, its id its own among the mod's, its map
    /// among those Skirmish offers, its sides, units and position words in the game data and on
    /// the map (as the Scenarios page checks them before it starts one), on each side it offers
    /// the player; units of a side that changes that nothing stands for; waves out of units their
    /// force never has; and its `[mutators]`' names.
    fn scenarios(&mut self, target: &str, progress: &mut dyn FnMut(Progress<'_>) -> bool) {
        let files = self.vfs.layer_list(target, "scenarios", Some("toml"));
        let Some(first) = files.first() else { return };
        // (The game data and the maps as the game reads them with the mod: a scenario is played
        // on them. Read once the check is to go on.)
        if !self.going_on(progress, first) {
            return;
        }
        let data = crate::GameData::load(self.vfs);
        let maps = crate::map::skirmish_maps(self.vfs);
        let mut ids: Vec<(String, String)> = Vec::new();
        for path in files {
            if !self.going_on(progress, &path) {
                return;
            }
            let Some(text) = self.layer_text(target, &path) else { continue };
            let parsed = scenario::Scenario::parse(&text);
            self.count_content(parsed.is_ok());
            let s = match parsed {
                Ok(s) => s,
                Err(fault) => {
                    let words = enf("The game cannot read this scenario, so the Scenarios page leaves it out: {error}", [("error", Words::raw(fault.message).into())]);
                    self.content_issue(Severity::Error, "scenario.unread", &path, fault.line, words, SCENARIO_FORMAT);
                    if self.halted { return; }
                    continue;
                }
            };
            if let Some((_, first)) = ids.iter().find(|(id, _)| id.eq_ignore_ascii_case(&s.id)) {
                let words = enf("Another of the mod's scenarios, {other}, has this one's id, {id}: the Scenarios page lists the first alone.", [("other", Fill::name(first.as_str())), ("id", Fill::name(&s.id))]);
                self.content_issue(Severity::Warning, "scenario.duplicate", &path, scenario::line_naming(&text, &s.id), words, en("Give each of the mod's scenarios an id of its own."));
                if self.halted { return; }
                continue;
            }
            ids.push((s.id.clone(), path.clone()));
            let map = maps.iter().find(|m| m.stem.eq_ignore_ascii_case(&s.map) || m.title.eq_ignore_ascii_case(&s.map));
            if map.is_none() {
                let words = enf("The scenario is set on the map {map}, none of those Skirmish offers with the mod: the Scenarios page lists it, but it cannot be started.", [("map", Fill::name(&s.map))]);
                self.content_issue(Severity::Error, "scenario.map", &path, scenario::line_naming(&text, &s.map), words, en("Name a map by its file name or its title: one with at least two start positions, in the game, TA Reborn's own maps or the mod's maps/."));
                if self.halted { return; }
            }
            // (As the game checks it before the map is loaded: the map's start positions, as many
            // as it has forces at the least, on ground of TA's largest size.)
            let mut starts: Vec<(f32, f32)> = map.and_then(|m| m.info.schemas.first()).map(|schema| schema.start_positions.iter().map(|&(_, x, z)| (x, z)).collect()).unwrap_or_default();
            starts.resize(starts.len().max(s.forces().count()), (2048.0, 2048.0));
            let ground = scenario::Ground { size: (4096.0, 4096.0), starts };
            // (On each side the player may take: the page offers those that have all they need, so
            // it cannot be started at all where none has: told of the side it is written for.)
            let sides: Vec<String> = s.sides().into_iter().map(str::to_string).collect();
            let mut needs: Vec<(String, Vec<scenario::Need>)> = sides.into_iter().map(|side| { let needs = s.played_as(&side, &data).needs(&ground, &data); (side, needs) }).collect();
            let none = needs.iter().all(|(_, needs)| !needs.is_empty());
            let own = needs.iter().position(|(side, _)| side.eq_ignore_ascii_case(&s.player.side)).filter(|_| none).map_or(Vec::new(), |i| std::mem::take(&mut needs[i].1));
            for (side, needs) in needs.into_iter().filter(|(_, needs)| !none && !needs.is_empty()) {
                let missing: Vec<String> = needs.into_iter().map(|need| match need {
                    scenario::Need::Side(name) | scenario::Need::Unit(name) | scenario::Need::Extractor(name) => name,
                    scenario::Need::Place(bad) => bad.words,
                }).collect();
                let words = enf("On the side {side}, which it offers, the scenario lacks {missing}: the Scenarios page leaves that side out.", [("side", Fill::name(&side)), ("missing", Fill::name(&missing.join(", ")))]);
                self.content_issue(Severity::Warning, "scenario.choice", &path, scenario::line_naming(&text, &side), words, en("Offer sides the game data has, and name what stands for each unit there in a [[counterpart]]."));
                if self.halted { return; }
            }
            for need in own {
                let (code, line, words, suggestion) = match need {
                    scenario::Need::Side(side) => ("scenario.side", scenario::line_naming(&text, &side),
                        enf("The scenario gives a force the side {side}, which the game data has not: it cannot be started.", [("side", Fill::name(&side))]),
                        en("Name a side the game data has: ARM, CORE, or the mod's own (or a mod's it depends on).")),
                    scenario::Need::Unit(unit) => ("scenario.unit", scenario::line_naming(&text, &unit),
                        enf("The scenario names the unit {unit}, which the game data has not: it cannot be started.", [("unit", Fill::name(&unit))]),
                        en("Name a unit by its UnitName, as the game data has it, or commander for its side's Commander.")),
                    scenario::Need::Place(bad) => ("scenario.place", scenario::line_naming(&text, &bad.words),
                        enf("The scenario's position {place} does not read: {why}. It cannot be started.", [("place", Fill::name(&bad.words)), ("why", Words::raw(bad.why).into())]),
                        en("Give a position as docs/MODDING.md describes them: start 2, centre, northeast, 30% 70%, start 1 toward start 2 by 600…")),
                    scenario::Need::Extractor(unit) => ("scenario.extractor", scenario::line_naming(&text, &unit),
                        enf("The scenario stands {unit} on the metal deposits (in the formation deposits), but it extracts no metal: it cannot be started.", [("unit", Fill::name(&unit))]),
                        en("Stand metal extractors on the deposits, other units in a line or a grid.")),
                };
                self.content_issue(Severity::Error, code, &path, line, words, suggestion);
                if self.halted { return; }
            }
            // (On another side than the file's the player's units stand for their counterparts.)
            for side in s.sides().into_iter().filter(|side| crate::scenario::force_side(&data, side).is_some()) {
                let alone = s.without_counterpart(side, &data);
                if alone.is_empty() { continue; }
                let words = enf("On the side {side} the scenario keeps {units}: nothing of that side is known to stand for them.", [("side", Fill::name(side)), ("units", Fill::name(&alone.join(", ")))]);
                self.content_issue(Severity::Warning, "scenario.counterpart", &path, scenario::line_naming(&text, &alone[0]), words, en("Say what stands for each in a [[counterpart]]; the same unit for both sides keeps it on purpose."));
                if self.halted { return; }
            }
            // A wave out of units its force is not given, nor ever builds (nobody plays it).
            for wave in s.waves.iter().filter(|w| w.remnant <= 0.0) {
                let (Some(out_of), owner) = (&wave.out_of, s.wave_owner(wave)) else { continue };
                let placed = s.forces().nth(owner as usize).is_some_and(|f| f.units.iter().any(|p| p.count > 0 && p.unit.eq_ignore_ascii_case(out_of)) || f.commander && out_of.eq_ignore_ascii_case("commander"));
                if placed || !s.passive(owner) { continue; }
                let words = enf("A wave comes out of {unit}, but its force is given none and nobody plays it to build one: the wave never comes.", [("unit", Fill::name(out_of))]);
                self.content_issue(Severity::Warning, "scenario.wave", &path, scenario::line_naming(&text, out_of), words, en("Place some among its force's units, or give the wave a remnant."));
                if self.halted { return; }
            }
            self.message_pictures(&path, &text, &s, &data);
            if self.halted { return; }
            // (A scenario's mutators by the simulation's names: another is passed over.)
            let table = toml::from_str::<toml::Table>(&text).ok().and_then(|mut t| t.remove("mutators"));
            if let Some(toml::Value::Table(set)) = table {
                for key in set.keys().filter(|k| !scenario::MUTATOR_KEYS.contains(&k.as_str())) {
                    let words = enf("The scenario's [mutators] sets {key}, which is none of the mutators a scenario sets: the game passes it over.", [("key", Fill::name(key.as_str()))]);
                    let line = scenario::table_key_line(&text, "mutators", key);
                    self.content_issue(Severity::Warning, "scenario.mutator", &path, line, words, en("Use the names a scenario's mutators have: resources, build_speed, toughness, no_rush_minutes (the ceasefire), no_air, no_naval, no_nukes, no_artillery and no_experimentals."));
                    if self.halted { return; }
                }
            }
            self.engine.content.scenarios.push(s.title.clone());
        }
    }

    /// The mod's soundtracks (`music/<folder>/soundtrack.toml` of its own, as the game reads
    /// them): each list read, its keys and its tracks' read, each track's part one the game
    /// plays, its file there and a kind of sound the music decoder reads; the files of its folder
    /// it never names; sides the game data has not.
    fn soundtracks(&mut self, target: &str, progress: &mut dyn FnMut(Progress<'_>) -> bool) {
        let mut sides: Option<Vec<String>> = None;
        for folder in self.vfs.subdirs("music") {
            let path = soundtrack::list_path(&folder);
            if self.vfs.origin(&path).is_none_or(|o| o.layer != target) {
                continue;
            }
            if !self.going_on(progress, &path) {
                return;
            }
            let Some(text) = self.layer_text(target, &path) else { continue };
            let parsed = soundtrack::parse(&folder, &text);
            self.count_content(parsed.is_ok());
            let list = match parsed {
                Ok(list) => list,
                Err(fault) => {
                    let words = enf("The game cannot read this soundtrack's list, so it plays none of it: {error}", [("error", Words::raw(fault.message).into())]);
                    self.content_issue(Severity::Error, "soundtrack.unread", &path, fault.line, words, en("Correct the list as docs/MODDING.md describes soundtracks."));
                    if self.halted { return; }
                    continue;
                }
            };
            // Keys the game does not read: the list's, and each track's.
            let table = toml::from_str::<toml::Table>(&text).unwrap_or_default();
            let mut unread: Vec<String> = table.keys().filter(|k| !soundtrack::KEYS.contains(&k.as_str())).cloned().collect();
            if let Some(toml::Value::Array(tracks)) = table.get("track") {
                for key in tracks.iter().filter_map(toml::Value::as_table).flat_map(|t| t.keys()) {
                    if !soundtrack::TRACK_KEYS.contains(&key.as_str()) && !unread.contains(key) { unread.push(key.clone()); }
                }
            }
            for key in unread {
                let words = enf("The list sets {key}, which the game does not read: it passes it over.", [("key", Fill::name(key.as_str()))]);
                let line = text.lines().position(|l| l.trim_start().strip_prefix(key.as_str()).is_some_and(|rest| rest.trim_start().starts_with('='))).map(|i| i + 1);
                self.content_issue(Severity::Warning, "soundtrack.key", &path, line, words, en("A list sets name, sides and replaces_ta; each [[track]] its file and part."));
                if self.halted { return; }
            }
            if list.tracks.is_empty() {
                self.content_issue(Severity::Warning, "soundtrack.empty", &path, None, Words::text(en("The list names no track: the game has nothing of it to play.")), en("Give a [[track]] for each file, with its part."));
                if self.halted { return; }
            }
            let mut playable = 0;
            for track in &list.tracks {
                let line = scenario::line_naming(&text, track.file.rsplit('/').next().unwrap_or(&track.file)).or_else(|| scenario::line_naming(&text, &track.part));
                if !soundtrack::PARTS.contains(&track.part.as_str()) {
                    let words = enf("The track {file} plays the part {part}, which the game has not: it never plays it.", [("file", Fill::name(&track.file)), ("part", Fill::name(&track.part))]);
                    self.content_issue(Severity::Warning, "soundtrack.part", &path, scenario::line_naming(&text, &track.part).or(line), words, en("Give each track one of the parts: menu, briefing, building, battle, victory, defeat or film."));
                    if self.halted { return; }
                    continue;
                }
                let extension = track.file.rsplit_once('.').map_or("", |(_, e)| e);
                // (Each track read whole, as large as music is: the check may be cancelled
                // before each.)
                if !self.going_on(progress, &track.file) {
                    return;
                }
                let bytes = if self.vfs.exists(&track.file) { self.vfs.read(&track.file).ok() } else { None };
                match bytes {
                    None => {
                        let words = enf("The track {file} is not there: the game skips it.", [("file", Fill::name(&track.file))]);
                        self.content_issue(Severity::Warning, "soundtrack.file", &path, line, words, en("Name each file as the mod has it (music/<folder>/<file>, or the file's name alone in the soundtrack's folder)."));
                    }
                    Some(bytes) if !soundtrack::FORMATS.contains(&extension) || !soundtrack::decodable(&bytes) => {
                        let words = enf("The track {file} is no kind of sound the game plays music from (Ogg Vorbis, FLAC, WAV, MP3 or M4A): it skips it.", [("file", Fill::name(&track.file))]);
                        self.content_issue(Severity::Warning, "soundtrack.format", &path, line, words, en("Save the track as Ogg Vorbis, FLAC, WAV, MP3 or M4A, named for what it is."));
                    }
                    Some(_) => playable += 1,
                }
                if self.halted { return; }
            }
            // The files of its folder the list never names: the game never plays them.
            let named: BTreeSet<&str> = list.tracks.iter().map(|t| t.file.as_str()).collect();
            let unnamed: Vec<String> = self.vfs.list(&format!("music/{folder}"), None, false).into_iter()
                .filter(|p| !p.ends_with(&format!("/{}", soundtrack::LIST)) && soundtrack::FORMATS.iter().any(|e| p.ends_with(&format!(".{e}"))) && !named.contains(p.as_str())).collect();
            if !unnamed.is_empty() {
                let words = enf("Files of the soundtrack's folder its list never names, which the game never plays: {files}.", [("files", Fill::List(unnamed.iter().map(|f| Fill::name(f.as_str())).collect()))]);
                self.content_issue(Severity::Info, "soundtrack.unnamed", &path, None, words, en("Give each a [[track]] with its part, or leave it out of the mod."));
                if self.halted { return; }
            }
            if !list.sides.is_empty() {
                let known = sides.get_or_insert_with(|| crate::GameData::load(self.vfs).sides.iter().map(|s| s.name.to_ascii_uppercase()).collect());
                let missing: Vec<&String> = list.sides.iter().filter(|s| !known.contains(s)).collect();
                if !missing.is_empty() {
                    let words = enf("The soundtrack is for sides the game data has not with the mod: {sides}. It plays for them only beside a mod that has them.", [("sides", Fill::List(missing.iter().map(|s| Fill::name(s.as_str())).collect()))]);
                    let line = text.lines().position(|l| l.trim_start().starts_with("sides")).map(|i| i + 1);
                    self.content_issue(Severity::Info, "soundtrack.sides", &path, line, words, en("Nothing to do if the soundtrack is meant for another mod's sides; else name sides as the side data does."));
                    if self.halted { return; }
                }
            }
            if playable > 0 {
                self.engine.content.soundtracks.push(list.name.clone());
                self.engine.content.replacing += list.replaces_ta as usize;
            }
        }
    }

    /// The mod's mutator presets (`mutators/*.toml` of its own, as the game lists them): each
    /// read, its mutators by the names the game reads and with values it takes, among those the
    /// MUTATORS tab offers; two of one name.
    fn presets(&mut self, target: &str, progress: &mut dyn FnMut(Progress<'_>) -> bool) {
        let mut names: Vec<(String, String)> = Vec::new();
        for path in self.vfs.layer_list(target, "mutators", Some("toml")) {
            if !self.going_on(progress, &path) {
                return;
            }
            let Some(text) = self.layer_text(target, &path) else { continue };
            let parsed = mutators::Preset::parse(&text);
            self.count_content(parsed.is_ok());
            let preset = match parsed {
                Ok(preset) => preset,
                Err(fault) => {
                    let words = enf("The game cannot read this mutator preset, so the MUTATORS tab leaves it out: {error}", [("error", Words::raw(fault.message).into())]);
                    self.content_issue(Severity::Error, "preset.unread", &path, fault.line, words, en("Give it a name, perhaps a description, and its [mutators], as docs/MODDING.md describes presets."));
                    if self.halted { return; }
                    continue;
                }
            };
            for fault in preset.faults() {
                let name = || Fill::name(fault.name());
                let offered = |name: &str| match mutators::kind(name) {
                    Some(mutators::Kind::Number(values)) => Fill::Either(values.iter().map(|v| Fill::number(v)).collect()),
                    _ => Fill::Either(vec![Fill::name("true"), Fill::name("false")]),
                };
                let (words, suggestion) = match &fault {
                    mutators::Fault::Unknown(_) => (enf("The preset sets {name}, which is no mutator: the game passes it over.", [("name", name())]),
                        en("Use the mutators' names: resources, build_speed, toughness, no_rush (the ceasefire's minutes), and the switches no_air, no_naval, no_nukes, no_artillery and no_experimentals.")),
                    mutators::Fault::Unreadable(n) => (enf("The preset's {name} is a list or a table, or words with a comma, which the game cannot read: it plays {name} as TA has it. It takes {offered}.", [("name", name()), ("offered", offered(n))]),
                        en("Give it a value the MUTATORS tab offers.")),
                    mutators::Fault::NotNumber(n) => (enf("The preset's {name} is no whole number from 0 to 255: the game plays {name} as TA has it. It takes {offered}.", [("name", name()), ("offered", offered(n))]),
                        en("Give it a number the MUTATORS tab offers.")),
                    mutators::Fault::Unoffered(n, value) => (enf("The preset's {name} is {value}, which the MUTATORS tab does not offer ({offered}): the battle plays so, and the tab shows the number as it is.", [("name", name()), ("value", Fill::number(value)), ("offered", offered(n))]),
                        en("Give it a number the MUTATORS tab offers, unless the number is meant.")),
                    mutators::Fault::NotSwitch(_) => (enf("The preset's {name} is a switch, true or false: the game takes what it is given as on.", [("name", name())]),
                        en("Give it true or false.")),
                };
                self.content_issue(Severity::Warning, "preset.mutator", &path, mutators::key_line(&text, fault.name()), words, suggestion);
                if self.halted { return; }
            }
            if let Some((_, first)) = names.iter().find(|(n, _)| n.eq_ignore_ascii_case(&preset.name)) {
                let words = enf("Another of the mod's presets, {other}, is named {name} too: the MUTATORS tab lists both under one name.", [("other", Fill::name(first.as_str())), ("name", Fill::name(&preset.name))]);
                self.content_issue(Severity::Warning, "preset.duplicate", &path, mutators::key_line(&text, "name"), words, en("Give each of the mod's presets a name of its own."));
                if self.halted { return; }
            }
            names.push((preset.name.clone(), path.clone()));
            self.engine.content.presets.push(preset.name);
        }
    }

    /// What the mod brings of them, among how TA Reborn plays it (`add`: `engine_uses`').
    pub(super) fn content_uses(uses: &ContentUses, add: &mut dyn FnMut(&str, Support, Words, &str), named: &dyn Fn(&[String]) -> Fill) {
        if !uses.scenarios.is_empty() {
            add("engine.scenarios", Support::Played, enf("Scenarios of its own: {names}.", [("names", named(&uses.scenarios))]),
                en("Listed on the Scenarios page under the mod's name while the mod is on, each known by the mod's id and its own: none takes the place of another's."));
        }
        if !uses.soundtracks.is_empty() {
            let how = if uses.replacing > 0 {
                en("Played in TA's place, its parts for TA's music; any other is offered by SOUNDTRACK in the options' SOUND. The jukebox lists each under its name.")
            } else {
                en("Offered by SOUNDTRACK in the options' SOUND, beside TA's own music; the jukebox lists each under its name.")
            };
            add("engine.soundtracks", Support::Played, enf("Soundtracks of its own: {names}.", [("names", named(&uses.soundtracks))]), how);
        }
        if !uses.presets.is_empty() {
            add("engine.presets", Support::Played, enf("Mutator presets of its own: {names}.", [("names", named(&uses.presets))]),
                en("Offered on the MUTATORS tab of a skirmish and of a multiplayer battle, after TA Reborn's own, under the mod's name."));
        }
    }
}
