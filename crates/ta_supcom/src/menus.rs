//! Forged Alliance's look for TA Reborn's menus and battles, made from the player's own copy
//! (docs/SUPCOM_MENUS.md): the film behind its main menu ([`FILM`]), its menus' pictures
//! (`menus02`'s backgrounds and paintings, the factions' hall, [`HALL`]), its interface's colours
//! (`lua/skins/skins.lua`, the `default` skin), its menus' typeface ([`LETTERS`]), TA Reborn's
//! steelwork in the look of each of its factions ([`steelwork`]), the light behind each one's results
//! ([`RESULTS`]), its panels' border art (`scx_menu/panel-brd`), its interface sounds (the `Interface`
//! bank's menu cues) and its menu music (the `Music` bank's `Main_Menu`), into the mod
//! `supcom-menus`, with [`THEME`] saying what each is for. The game's MENU THEME (Options, INTERFACE)
//! plays it; the layouts stay TA Reborn's.

pub mod steelwork;

use std::path::Path;

use crate::files::Files;
use crate::soundtrack::{bank_head, sound_bank, wave_data};
use crate::xact::{Codec, Wave};
use crate::{Error, Result, lua};

/// The mod's id, name, words and tags as its manifest keeps them, in English.
pub const MOD_ID: &str = "supcom-menus";
pub const MOD_NAME: &str = "Supreme Commander menus";
pub const DESCRIPTION: &str = "Supreme Commander: Forged Alliance's look for TA Reborn's menus and battles: its menu film, panels and buttons in each faction's light, lettering, pictures, interface sounds and menu music, made from your own copy of the game.";
pub const TAGS: [&str; 3] = ["interface", "theme", "supreme commander"];
/// The converter's version, the mod's own (its manifest's `version`): a mod made by an older one
/// is offered to be made again. Raised whenever what is made changes. (2: the launcher's install of
/// version 1 left its `menus/` folder out, its theme with it: made again, it is whole; 3: the
/// colossus's picture left out, letterboxed, and the banner the launcher shows the mod by; 4: the
/// films, the typeface, and the steelwork, colours and results of each faction.)
pub const VERSION: u32 = 4;
/// What the mod's files are for, as the game reads it.
pub const THEME: &str = "menus/supcom/theme.toml";
/// The menu music's file in the mod.
pub const MUSIC: &str = "music/supcom-menus/menu.flac";
/// The film behind the game's main menu, and its file in the mod: the video alone, as it is coded (MPEG-1), out of its
/// container.
pub const FILM: (&str, &str) = ("movies/main_menu.sfd", "menus/supcom/film.m1v");
/// The typeface its menus' titles and buttons are set in (Zeroes Three), and its file in the mod.
pub const LETTERS: (&str, &str) = ("fonts/zeroes_3.ttf", "menus/supcom/letters.ttf");

/// The factions' hall as the game plays it behind its campaigns and its results, a short film over and over, and its file in
/// the mod: in place of the still of it, the last of [`PICTURES`], where the copy has it.
pub const HALL: (&str, &str) = ("movies/menu_background.sfd", "menus/supcom/pictures/factions.m1v");

/// The steelwork's sheet of the faction `name` in the mod: its picture and its table, without their `.png` and `.txt`.
pub fn steel_path(name: &str) -> String {
    format!("menus/supcom/steel/{name}")
}

/// The light in the wall that comes down over a battle decided, by the faction whose steelwork is worn: the picture behind
/// that faction's own results in the game's archives. (The Seraphim have none there: theirs is the Aeon's, in gold.)
pub const RESULTS: [(&str, &str); 4] = [
    ("uef", "textures/ui/common/dialogs/score-uef/background_bmp.dds"),
    ("cybran", "textures/ui/common/dialogs/score-cybran/background_bmp.dds"),
    ("aeon", "textures/ui/common/dialogs/score-aeon/background_bmp.dds"),
    (GILDED, "textures/ui/common/dialogs/score-aeon/background_bmp.dds"),
];
const GILDED: &str = "seraphim";

/// That picture of the faction `name` in the mod.
pub fn result_path(name: &str) -> String {
    format!("menus/supcom/results/{name}.dds")
}

/// What a battle's interface wears by its player's side, where not the theme's own (the UEF's, which ARM's battles wear
/// too): the sides, by their names as TA has them and as the factions' mod names its own, the faction whose steelwork it
/// is, and the colours, by the palette's keys. (These are ours, by eye: each faction's light, to be read on its dark
/// glass.)
pub const SKINS: [(&[&str], &str, [(&str, [u8; 3]); 11]); 3] = [
    (&["CORE", "CYBRAN"], "cybran", [
        ("text", [240, 205, 194]),
        ("text_bright", [255, 244, 240]),
        ("button_text", [255, 210, 192]),
        ("dim", [201, 131, 112]),
        ("accent", [226, 87, 58]),
        ("accent_bright", [255, 157, 124]),
        ("panel", [33, 23, 25]),
        ("inset", [14, 9, 10]),
        ("line", [90, 42, 38]),
        ("good", [105, 171, 77]),
        ("info", [217, 154, 134]),
    ]),
    (&["AEON"], "aeon", [
        ("text", [214, 236, 178]),
        ("text_bright", [251, 255, 240]),
        ("button_text", [220, 244, 172]),
        ("dim", [143, 176, 106]),
        ("accent", [156, 209, 90]),
        ("accent_bright", [211, 255, 138]),
        ("panel", [24, 32, 26]),
        ("inset", [10, 14, 10]),
        ("line", [55, 81, 47]),
        ("good", [127, 196, 84]),
        ("info", [156, 200, 134]),
    ]),
    (&["SERAPHIM"], "seraphim", [
        ("text", [239, 227, 189]),
        ("text_bright", [255, 253, 242]),
        ("button_text", [255, 238, 176]),
        ("dim", [184, 164, 104]),
        ("accent", [232, 207, 106]),
        ("accent_bright", [255, 240, 160]),
        ("panel", [33, 30, 24]),
        ("inset", [14, 12, 8]),
        ("line", [86, 76, 44]),
        ("good", [143, 184, 78]),
        ("info", [216, 201, 140]),
    ]),
];

/// The menus' pictures: each one's file in the game's archives and its name in the mod. (The game
/// shows them behind its menus one after another. Not the colossus's, `background-colossus_bmp`:
/// letterboxed in black bars of its own, framed, with a wordmark, and `painting_1` again.)
pub const PICTURES: [(&str, &str); 11] = [
    ("textures/ui/common/menus02/background_bmp.dds", "space_1"),
    ("textures/ui/common/menus02/background02_bmp.dds", "space_2"),
    ("textures/ui/common/menus02/background03_bmp.dds", "space_3"),
    ("textures/ui/common/menus02/background04_bmp.dds", "space_4"),
    ("textures/ui/common/menus02/background05_bmp.dds", "space_5"),
    ("textures/ui/common/menus02/background-paint01_bmp.dds", "painting_1"),
    ("textures/ui/common/menus02/background-paint02_bmp.dds", "painting_2"),
    ("textures/ui/common/menus02/background-paint03_bmp.dds", "painting_3"),
    ("textures/ui/common/menus02/background-paint04_bmp.dds", "painting_4"),
    ("textures/ui/common/menus02/background-paint05_bmp.dds", "painting_5"),
    ("textures/ui/common/scx_menu/campaign-select/bg.dds", "factions"),
];

/// Where the panel's border art is in the game's archives.
const PANEL_DIR: &str = "textures/ui/common/scx_menu/panel-brd/";

/// The panel's border, nine pieces: each one's file in [`PANEL_DIR`] and its place, as the theme
/// names it (the corners, the edges between them, the middle).
pub const PANEL: [(&str, &str); 9] = [
    ("panel_brd_ul", "top_left"),
    ("panel_brd_horz_um", "top"),
    ("panel_brd_ur", "top_right"),
    ("panel_brd_vert_l", "left"),
    ("panel_brd_m", "middle"),
    ("panel_brd_vert_r", "right"),
    ("panel_brd_ll", "bottom_left"),
    ("panel_brd_lm", "bottom"),
    ("panel_brd_lr", "bottom_right"),
];

/// The interface's sounds: TA Reborn's interface event (as `ta_ui::sound::UiSound::event` names
/// it, TA's `allsound.tdf`'s) and the cue of Forged Alliance's `Interface` bank played for it.
pub const SOUNDS: [(&str, &str); 15] = [
    ("BIGBUTTON", "UI_Menu_MouseDown"),
    ("SMLBUTTON", "UI_Menu_MouseDown_Sml"),
    ("SMALLBUTTON", "UI_Opt_Mini_Button_Click"),
    ("PREVIOUS", "UI_Back_MouseDown"),
    ("MORE", "UI_Tab_Click_01"),
    ("SKIRMISH", "UI_Menu_MouseDown"),
    ("MULTI", "UI_Menu_MouseDown"),
    ("OPTIONS", "UI_Menu_MouseDown"),
    ("EXIT", "UI_Back_MouseDown"),
    ("MessageArrived", "UI_Announcement_Open"),
    ("ENDGAMESCORE", "UI_Objective_Checked"),
    ("SLIDER", "UI_Opt_Mini_Button_Over"),
    ("PANEL", "UI_Main_Window_Open"),
    ("SKIRMISHCHEAT", "UI_Menu_Error_01"),
    ("ENDGAMESTATBAR", "UI_Menu_Accept_01"),
];

/// The skin whose colours the menus take: the game's own default (the UEF's are the same; the
/// other factions' colour only their own screens).
const SKIN: &str = "default";

/// Forged Alliance's interface colours, as its skin names them (`AARRGGBB`), read from the copy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skin {
    pub colours: Vec<(String, [u8; 4])>,
}

impl Skin {
    /// The colour the skin calls `key` (any case): red, green, blue, alpha.
    pub fn colour(&self, key: &str) -> Option<[u8; 4]> {
        self.colours.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, c)| *c)
    }

    /// TA Reborn's palette in these colours: its keys (as `ta_ui::theme::Palette::themed` takes
    /// them) and each one's colour, those the skin lacks left out. Forged Alliance letters its
    /// buttons and captions in `fontColor` (a pale cyan), its body and column text in `bodyColor`
    /// (a teal), lights what the pointer is on in `fontOverColor` and `highlightColor`, greys what
    /// cannot be used in `disabledColor` and lays its panels in `panelColor`, see-through over the
    /// dark behind them; its dialogs' buttons are lettered in `dialogButtonColor` (a green).
    pub fn palette(&self) -> Vec<(&'static str, [u8; 3])> {
        const WHITE: [u8; 3] = [255; 3];
        const BLACK: [u8; 3] = [0; 3];
        let rgb = |c: [u8; 4]| [c[0], c[1], c[2]];
        // (`share` hundredths of the way from one colour to another.)
        let toward = |from: [u8; 3], to: [u8; 3], share: u16| [0, 1, 2].map(|i| ((from[i] as u16 * (100 - share) + to[i] as u16 * share + 50) / 100) as u8);
        let mut out = Vec::new();
        let mut put = |key: &'static str, colour: Option<[u8; 3]>| {
            if let Some(c) = colour {
                out.push((key, c));
            }
        };
        let font = self.colour("fontColor").map(rgb);
        put("text", font);
        put("text_bright", self.colour("fontOverColor").map(rgb));
        put("button_text", font.map(|c| toward(c, WHITE, 30)));
        put("dim", self.colour("bodyColor").map(rgb));
        // (The accent between the highlight and the lettering: lighter than the one, distinct
        // from the other.)
        put("accent", match (self.colour("highlightColor").map(rgb), font) {
            (Some(h), Some(f)) => Some(toward(h, f, 50)),
            (h, f) => h.or(f),
        });
        put("accent_bright", font.map(|c| toward(c, WHITE, 62)));
        // (Its panels are black glass with a breath of their colour, deeper where something is written into them; lines
        // on them are quieter than what cannot be used.)
        let panel = self.colour("panelColor").map(rgb);
        put("panel", panel.map(|c| toward(BLACK, c, 35)));
        put("inset", panel.map(|c| toward(BLACK, c, 14)));
        put("line", self.colour("disabledColor").map(|c| toward(BLACK, rgb(c), 80)));
        put("good", self.colour("dialogButtonColor").map(rgb));
        put("info", self.colour("tooltipBorderColor").or(self.colour("highlightColor")).map(rgb));
        out
    }
}

/// An `AARRGGBB` colour as the skins write them (`"FFbadbdb"`), or `RRGGBB`.
fn hex_colour(text: &str) -> Option<[u8; 4]> {
    let t = text.trim().trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(t.get(i..i + 2)?, 16).ok();
    match t.len() {
        8 => Some([byte(2)?, byte(4)?, byte(6)?, byte(0)?]),
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        _ => None,
    }
}

/// The interface's colours of the copy whose files are `files`: its default skin's.
pub fn skin(files: &Files) -> Result<Skin> {
    let bytes = files.read("lua/skins/skins.lua")?.ok_or_else(|| Error::Missing("lua/skins/skins.lua".into()))?;
    let text = String::from_utf8_lossy(&bytes);
    let statements = lua::parse(&text)?;
    let skins = lua::top(&statements, "skins").and_then(lua::Value::table).ok_or_else(|| Error::Format("lua/skins/skins.lua: no skins".into()))?;
    let default = skins.get_ci(SKIN).and_then(lua::Value::table).ok_or_else(|| Error::Format(format!("lua/skins/skins.lua: no {SKIN} skin")))?;
    let colours = default.fields.iter().filter(|(k, _)| k.to_ascii_lowercase().ends_with("color")).filter_map(|(k, v)| Some((k.clone(), hex_colour(v.str()?)?))).collect();
    Ok(Skin { colours })
}

/// What the copy has of the theme: its colours, whether the film, the typeface and the factions'
/// clamps, which pictures, whether its panel art, which sounds (by their cues), and its menu music
/// (how long it plays).
#[derive(Clone, Debug, Default)]
pub struct Contents {
    pub skin: Skin,
    pub film: bool,
    pub letters: bool,
    /// The factions whose clamps there are, by their names ([`steelwork::FACTIONS`]).
    pub steel: Vec<&'static str>,
    /// The pictures there are, by their names in the mod.
    pub pictures: Vec<&'static str>,
    pub panel: bool,
    pub sounds: Vec<&'static str>,
    pub music_seconds: Option<f64>,
}

/// The wave the cue `cue` of the sound bank `bank` (in `sounds`) plays first, of the bank's own
/// wave bank (`bank.xwb`), where it is PCM.
fn cue_wave(sounds: &Path, bank: &str, cue: &str) -> Result<Option<(crate::xact::WaveBank, usize)>> {
    let cues = sound_bank(sounds, &format!("{bank}.xsb"))?;
    let waves = bank_head(sounds, &format!("{bank}.xwb"))?;
    let Some(&(_, wave)) = cues.cue(cue).and_then(|c| c.waves.first()) else { return Ok(None) };
    let ok = waves.waves.get(wave as usize).is_some_and(|w| w.codec == Codec::Pcm && w.channels > 0);
    Ok(ok.then_some((waves, wave as usize)))
}

/// What of the theme the copy has, its `files` and its `sounds` folder (none: no sounds, no
/// music).
pub fn contents(files: &Files, sounds: Option<&Path>) -> Result<Contents> {
    let skin = skin(files)?;
    // (What the archives hold, listed once: not read.)
    let listed = files.list("textures/ui/common/");
    let has = |path: &str| listed.binary_search_by(|p| p.as_str().cmp(path)).is_ok();
    let pictures = PICTURES.iter().filter(|(path, _)| has(path)).map(|(_, name)| *name).collect();
    let panel = PANEL.iter().all(|(file, _)| has(&format!("{PANEL_DIR}{file}.dds")));
    let steel = steelwork::FACTIONS.iter().filter(|faction| faction.art().all(|path| files.has(&path))).map(|faction| faction.name).collect();
    let mut found = Contents { skin, film: files.has(FILM.0), letters: files.has(LETTERS.0), steel, pictures, panel, ..Default::default() };
    if let Some(sounds) = sounds {
        let interface = sound_bank(sounds, "Interface.xsb").ok();
        let mut cues: Vec<&'static str> = SOUNDS.iter().map(|(_, cue)| *cue).filter(|cue| interface.as_ref().is_some_and(|b| b.cue(cue).is_some())).collect();
        cues.sort_unstable();
        cues.dedup();
        found.sounds = cues;
        found.music_seconds = cue_wave(sounds, "Music", "Main_Menu").ok().flatten().map(|(bank, wave)| bank.waves[wave].seconds());
    }
    Ok(found)
}

/// A picture of the theme, decoded (its first level): for showing what an import makes.
pub fn picture(files: &Files, name: &str) -> Result<Option<crate::dds::Image>> {
    let Some((path, _)) = PICTURES.iter().find(|(_, n)| *n == name) else { return Ok(None) };
    match files.read(path)? {
        Some(bytes) => Ok(Some(crate::dds::decode(&bytes, 0)?)),
        None => Ok(None),
    }
}

/// A wave's PCM as a WAV file (`RIFF`, PCM, its samples as they are).
pub fn wav(pcm: &[u8], wave: &Wave) -> Vec<u8> {
    let (channels, rate, bits) = (wave.channels as u32, wave.rate, wave.bits as u32);
    let block = channels * bits / 8;
    let mut b = Vec::with_capacity(44 + pcm.len());
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&(channels as u16).to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * block).to_le_bytes());
    b.extend_from_slice(&(block as u16).to_le_bytes());
    b.extend_from_slice(&(bits as u16).to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    b.extend_from_slice(pcm);
    b
}

/// A sound's file in the mod, by its cue.
pub fn sound_path(cue: &str) -> String {
    format!("sounds/supcom-menus/{}.wav", cue.to_ascii_lowercase())
}

/// The mod's manifest.
pub fn manifest(reborn: &str) -> String {
    let tags: Vec<String> = TAGS.iter().map(|t| format!("\"{t}\"")).collect();
    format!(
        "id = \"{MOD_ID}\"\nname = \"{MOD_NAME}\"\nversion = \"{VERSION}\"\nrequires_reborn = \"{reborn}\"\ndescription = \"{DESCRIPTION}\"\ntags = [{}]\n",
        tags.join(", ")
    )
}

/// What was made.
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub film: bool,
    pub letters: bool,
    /// The factions whose steelwork was made, and those with a picture for their results.
    pub steel: Vec<&'static str>,
    pub results: Vec<&'static str>,
    pub pictures: usize,
    pub sounds: usize,
    pub music: bool,
    pub panel: bool,
    pub files: usize,
    pub bytes: u64,
    /// What was left out (a picture, a sound...), and why.
    pub skipped: Vec<(String, String)>,
    /// Stopped before all was made (the watch said so): the files written are no whole mod.
    pub stopped: bool,
}

/// The theme's list: what each of the mod's files is for (the `film`, the `pictures`, the `music`,
/// the typeface, `font`, the steelwork, `steel`, the light behind a battle's `result`, the `[colours]`,
/// the `[panel]`'s pieces, the `[sounds]` by TA Reborn's interface events, and each `[[skin]]` a battle
/// wears by its player's side): of what `made` says there is.
fn theme(skin: &Skin, made: &Made, pictures: &[String], sounds: &[(&str, String)]) -> String {
    let mut s = String::from("# Supreme Commander: Forged Alliance's look for TA Reborn's menus and battles, made from the player's own\n# copy of the game: what each file is for. The game's MENU THEME (Options, Interface) reads it.\n");
    let colours = |s: &mut String, colours: &[(&'static str, [u8; 3])]| {
        for (key, c) in colours {
            s.push_str(&format!("{key} = \"#{:02x}{:02x}{:02x}\"\n", c[0], c[1], c[2]));
        }
    };
    if made.film {
        s.push_str(&format!("film = \"{}\"\n", FILM.1));
    }
    let quoted: Vec<String> = pictures.iter().map(|path| format!("\"{path}\"")).collect();
    s.push_str(&format!("pictures = [{}]\n", quoted.join(", ")));
    if made.music {
        s.push_str(&format!("music = \"{MUSIC}\"\n"));
    }
    if made.letters {
        s.push_str(&format!("font = \"{}\"\n", LETTERS.1));
    }
    // (The theme's own steelwork is the first faction's; without it none is worn, and the panels take their art.)
    let own = steelwork::FACTIONS[0].name;
    let has = |name: &str| made.steel.contains(&name);
    let wears = |s: &mut String, name: &str| {
        s.push_str(&format!("steel = \"{}\"\n", steel_path(name)));
        if made.results.contains(&name) {
            s.push_str(&format!("result = \"{}\"\n", result_path(name)));
        }
    };
    if has(own) {
        wears(&mut s, own);
    }
    s.push_str("\n[colours]\n");
    colours(&mut s, &skin.palette());
    if made.panel {
        s.push_str("\n[panel]\n");
        for (_, place) in PANEL {
            s.push_str(&format!("{place} = \"menus/supcom/panel/{place}.dds\"\n"));
        }
    }
    if !sounds.is_empty() {
        s.push_str("\n[sounds]\n");
        for (event, path) in sounds {
            s.push_str(&format!("{event} = \"{path}\"\n"));
        }
    }
    for (sides, name, its) in SKINS.iter().filter(|(_, name, _)| has(own) && has(name)) {
        let sides: Vec<String> = sides.iter().map(|side| format!("\"{side}\"")).collect();
        s.push_str(&format!("\n[[skin]]\nsides = [{}]\n", sides.join(", ")));
        wears(&mut s, name);
        s.push_str("[skin.colours]\n");
        colours(&mut s, its);
    }
    s
}

/// The film `path` of the copy, its video alone: whole where it is one that TA Reborn plays.
fn film(files: &Files, path: &str) -> Result<Vec<u8>> {
    let file = files.read(path)?.ok_or_else(|| Error::Missing(path.into()))?;
    let unread = || Error::Format(format!("{path}: no MPEG-1 video"));
    let video = ta_video::mpeg1::video(&file).ok_or_else(unread)?;
    ta_video::mpeg1::Decoder::new(&video[..]).ok_or_else(unread)?;
    Ok(video.into_owned())
}

/// The typeface of the copy: a font by its first bytes (TrueType's or OpenType's).
fn letters(files: &Files) -> Result<Vec<u8>> {
    let font = files.read(LETTERS.0)?.ok_or_else(|| Error::Missing(LETTERS.0.into()))?;
    match font.get(..4) {
        Some([0, 1, 0, 0] | b"true" | b"OTTO") => Ok(font),
        _ => Err(Error::Format(format!("{}: no typeface", LETTERS.0))),
    }
}

/// The picture `path` of the copy, the light behind the results of the faction `name`.
fn result(files: &Files, name: &str, path: &str) -> Result<Vec<u8>> {
    let bytes = files.read(path)?.ok_or_else(|| Error::Missing(path.into()))?;
    crate::dds::Header::parse(&bytes)?;
    if name == GILDED { gilded(&bytes) } else { Ok(bytes) }
}

/// A picture in the Seraphim's light: as bright as it is, in gold, the brightest of it the whiter. (Half as large: there is
/// nothing sharp in it.)
fn gilded(picture: &[u8]) -> Result<Vec<u8>> {
    let picture = crate::dds::halve(&crate::dds::decode(picture, 0)?);
    let mut out = crate::dds::header(picture.width, picture.height, 1, None);
    for [r, g, b, _] in &picture.rgba {
        let light = u32::from(*r.max(g).max(b));
        let of = |share: u32| ((light * share + light * light * (255 - share) / 510) / 255) as u8;
        out.extend_from_slice(&[of(92), of(196), of(255), 255]);
    }
    Ok(out)
}

/// Makes the menus' mod of the copy whose files are `files` and whose `sounds` folder is `sounds`,
/// for TA Reborn `reborn` and newer: the pictures and the panel's art as the game has them (DDS),
/// the films' video and the typeface likewise, the steelwork's sheets, the sounds as WAV, the
/// music as FLAC, the theme, the manifest and the banner the launcher shows the mod by
/// ([`crate::banner::menus`]), written through `write` (a path in the mod, its bytes).
/// `watch` is told before each step how many are done and what it makes: false from it stops the
/// making there ([`Made::stopped`]).
pub fn make(files: &Files, sounds: Option<&Path>, reborn: &str, write: &mut dyn FnMut(&str, &[u8]) -> Result<()>, watch: &mut dyn FnMut(usize, &str) -> bool) -> Result<Made> {
    let skin = skin(files)?;
    let mut made = Made::default();
    let mut put = |path: &str, bytes: &[u8], made: &mut Made| -> Result<()> {
        made.files += 1;
        made.bytes += bytes.len() as u64;
        write(path, bytes)
    };
    // The banner the launcher shows the mod by, where the copy has the pictures it is made of;
    // the manifest naming it then.
    let banner = crate::banner::menus(files);
    let mut text = manifest(reborn);
    if banner.is_some() {
        text.push_str(&crate::banner::manifest_lines());
    }
    put("mod.toml", text.as_bytes(), &mut made)?;
    if let Some(banner) = &banner {
        put(crate::banner::PATH, banner, &mut made)?;
    }
    let mut step = 0;
    let mut stop = |step: &mut usize, what: &str, made: &mut Made| -> bool {
        let go = watch(*step, what);
        *step += 1;
        made.stopped = !go;
        !go
    };
    // The pictures, as they are; the hall as it plays, where the copy has that.
    let mut pictures = Vec::new();
    for (path, name) in PICTURES {
        if stop(&mut step, name, &mut made) {
            return Ok(made);
        }
        if path == PICTURES[PICTURES.len() - 1].0 && let Ok(video) = film(files, HALL.0) {
            put(HALL.1, &video, &mut made)?;
            pictures.push(HALL.1.to_string());
            continue;
        }
        match files.read(path).and_then(|b| b.ok_or_else(|| Error::Missing(path.into()))) {
            Ok(bytes) => match crate::dds::Header::parse(&bytes) {
                Ok(_) => {
                    let at = format!("menus/supcom/pictures/{name}.dds");
                    put(&at, &bytes, &mut made)?;
                    pictures.push(at);
                }
                Err(e) => made.skipped.push((name.to_string(), e.to_string())),
            },
            Err(e) => made.skipped.push((name.to_string(), e.to_string())),
        }
    }
    made.pictures = pictures.len();
    if stop(&mut step, "film", &mut made) {
        return Ok(made);
    }
    match film(files, FILM.0) {
        Ok(video) => {
            put(FILM.1, &video, &mut made)?;
            made.film = true;
        }
        Err(e) => made.skipped.push(("film".into(), e.to_string())),
    }
    if stop(&mut step, "letters", &mut made) {
        return Ok(made);
    }
    match letters(files) {
        Ok(font) => {
            put(LETTERS.1, &font, &mut made)?;
            made.letters = true;
        }
        Err(e) => made.skipped.push(("letters".into(), e.to_string())),
    }
    for faction in &steelwork::FACTIONS {
        if stop(&mut step, faction.name, &mut made) {
            return Ok(made);
        }
        match steelwork::sheet(files, faction) {
            Ok(sheet) => {
                let path = steel_path(faction.name);
                put(&format!("{path}.png"), &sheet.picture, &mut made)?;
                put(&format!("{path}.txt"), sheet.table.as_bytes(), &mut made)?;
                made.steel.push(faction.name);
            }
            Err(e) => made.skipped.push((format!("steel/{}", faction.name), e.to_string())),
        }
    }
    // The light behind the results of those that have a wall for it.
    if stop(&mut step, "results", &mut made) {
        return Ok(made);
    }
    for (name, path) in RESULTS {
        if !made.steel.contains(&name) {
            continue;
        }
        match result(files, name, path) {
            Ok(picture) => {
                put(&result_path(name), &picture, &mut made)?;
                made.results.push(name);
            }
            Err(e) => made.skipped.push((format!("results/{name}"), e.to_string())),
        }
    }
    // The panel's border: all nine pieces, or none.
    if stop(&mut step, "panel", &mut made) {
        return Ok(made);
    }
    let pieces: Result<Vec<(&str, Vec<u8>)>> = PANEL.iter().map(|(file, place)| {
        let path = format!("{PANEL_DIR}{file}.dds");
        let bytes = files.read(&path)?.ok_or_else(|| Error::Missing(path.clone()))?;
        crate::dds::Header::parse(&bytes)?;
        Ok((*place, bytes))
    }).collect();
    match pieces {
        Ok(pieces) => {
            for (place, bytes) in pieces {
                put(&format!("menus/supcom/panel/{place}.dds"), &bytes, &mut made)?;
            }
            made.panel = true;
        }
        Err(e) => made.skipped.push(("panel".into(), e.to_string())),
    }
    // The interface's sounds, each cue once.
    if stop(&mut step, "sounds", &mut made) {
        return Ok(made);
    }
    let mut played: Vec<(&str, String)> = Vec::new();
    if let Some(sounds) = sounds {
        let mut done: Vec<(&str, String)> = Vec::new();
        for (event, cue) in SOUNDS {
            if let Some((_, path)) = done.iter().find(|(c, _)| *c == cue) {
                played.push((event, path.clone()));
                continue;
            }
            match cue_wave(sounds, "Interface", cue).and_then(|w| w.ok_or_else(|| Error::Missing(format!("sounds/Interface.xsb: {cue}")))) {
                Ok((bank, wave)) => {
                    let pcm = wave_data(sounds, "Interface.xwb", &bank, wave)?;
                    let path = sound_path(cue);
                    put(&path, &wav(&pcm, &bank.waves[wave]), &mut made)?;
                    done.push((cue, path.clone()));
                    played.push((event, path));
                }
                Err(e) => made.skipped.push((cue.to_string(), e.to_string())),
            }
        }
        made.sounds = done.len();
    }
    // The menu music.
    if stop(&mut step, "music", &mut made) {
        return Ok(made);
    }
    if let Some(sounds) = sounds {
        let music = cue_wave(sounds, "Music", "Main_Menu").and_then(|w| w.ok_or_else(|| Error::Missing("sounds/Music.xsb: Main_Menu".into()))).and_then(|(bank, wave)| {
            let pcm = wave_data(sounds, "Music.xwb", &bank, wave)?;
            let w = &bank.waves[wave];
            crate::soundtrack::flac(&pcm, w.channels, w.rate, w.bits)
        });
        match music {
            Ok(flac) => {
                put(MUSIC, &flac, &mut made)?;
                made.music = true;
            }
            Err(e) => made.skipped.push(("Main_Menu".into(), e.to_string())),
        }
    }
    if stop(&mut step, "theme", &mut made) {
        return Ok(made);
    }
    let theme = theme(&skin, &made, &pictures, &played);
    put(THEME, theme.as_bytes(), &mut made)?;
    Ok(made)
}

/// How many steps [`make`] tells its watch of: a picture each, the film, the typeface, each
/// faction's steelwork, the results, the panel, the sounds, the music, the theme.
pub const STEPS: usize = PICTURES.len() + steelwork::FACTIONS.len() + 7;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xact::tests::{sound_bank as xsb, wave_bank as xwb};

    const SKINS: &str = r#"-- This file defines skin directories
skins = {
    uef = {
        default = "default",
        fontColor = "FFbadbdb",
        tooltipBorderColor = "FF7392a5",
    },
    default = {
        -- note, no default value here
        texturesPath = "/textures/ui/common",
        buttonFont = "Zeroes Three",
        fontColor = "FFbadbdb",
        fontOverColor = "FFFFFFFF",
        bodyColor = "FF6FAFAF",
        dialogButtonColor = "FF69AB4D",
        highlightColor = "FF7FA8A4",
        disabledColor = "FF47555a",
        panelColor = "FF4A5D6B",
        transparentPanelColor = "AA4A5D6B",
        menuFontSize = 18,
        cursors = {
            RULEUCC_Attack = {'/textures/ui/common/game/cursors/attack-.dds', 15, 15, 11, 12},
        },
    },
}
"#;

    /// A plain DDS picture, `side` texels square, of one colour.
    fn picture(side: u32) -> Vec<u8> {
        let mut b = crate::dds::header(side, side, 1, None);
        for _ in 0..side * side {
            b.extend_from_slice(&[40, 60, 80, 255]);
        }
        b
    }

    /// A copy of the game: its skins, two of the pictures, the light behind the Aeon's results, the
    /// panel's art, and the sounds folder's interface and music banks; of the factions' clamps those of
    /// `clamps`, both films `film` and the typeface `letters`.
    fn copy_with(dir: &Path, clamps: &[&str], film: &[u8], letters: &[u8]) -> Files {
        let pic = picture(8);
        let mut members: Vec<(String, Vec<u8>)> = vec![("lua/skins/skins.lua".into(), SKINS.as_bytes().to_vec())];
        members.extend([(FILM.0.into(), film.to_vec()), (HALL.0.into(), film.to_vec()), (LETTERS.0.into(), letters.to_vec())]);
        members.push((RESULTS[2].1.into(), picture(12)));
        for faction in steelwork::FACTIONS.iter().filter(|faction| clamps.contains(&faction.name)) {
            members.extend(faction.art().map(|path| (path, picture(6))));
        }
        members.push((PICTURES[0].0.into(), pic.clone()));
        members.push((PICTURES[10].0.into(), pic.clone()));
        for (file, _) in PANEL {
            members.push((format!("{PANEL_DIR}{file}.dds"), picture(4)));
        }
        let entries: Vec<(&str, &[u8], bool)> = members.iter().map(|(p, b)| (p.as_str(), b.as_slice(), true)).collect();
        let archive = dir.join("textures.scd");
        std::fs::write(&archive, crate::scd::tests::zip(&entries)).unwrap();
        let sounds = dir.join("sounds");
        std::fs::create_dir_all(&sounds).unwrap();
        let click = |n: usize| (0..n).map(|i| ((i as i32 * 97) % 3000) as i16).collect::<Vec<i16>>();
        std::fs::write(sounds.join("Interface.xwb"), xwb("Interface", &[(32_000, 1, click(100)), (32_000, 1, click(60))])).unwrap();
        std::fs::write(sounds.join("Interface.xsb"), xsb(&[("UI_Menu_MouseDown", vec![0], false), ("UI_Back_MouseDown", vec![1], false)])).unwrap();
        std::fs::write(sounds.join("Music.xwb"), xwb("Music", &[(44_100, 2, click(800))])).unwrap();
        std::fs::write(sounds.join("Music.xsb"), xsb(&[("Main_Menu", vec![0], true)])).unwrap();
        Files::of(Vec::new(), vec![crate::scd::Scd::open(&archive).unwrap()])
    }

    /// Likewise, with the clamps of the UEF, the Cybran and the Seraphim, and films and a typeface that read (ours).
    fn copy(dir: &Path) -> Files {
        copy_with(dir, &["uef", "cybran", "seraphim"], include_bytes!("../../ta_video/tests/data/disc.m1v"), include_bytes!("../../ta_ui/fonts/SofiaSans-Title.ttf"))
    }

    /// The default skin's colours, read from the game's script; and the palette made of them.
    #[test]
    fn the_skins_colours_make_the_palette() {
        let dir = crate::tests::Temp::new("menus_skin");
        let files = copy(&dir.0);
        let skin = skin(&files).unwrap();
        assert_eq!(skin.colour("fontcolor"), Some([0xba, 0xdb, 0xdb, 0xff]));
        assert_eq!(skin.colour("transparentPanelColor"), Some([0x4a, 0x5d, 0x6b, 0xaa]));
        assert_eq!(skin.colour("tooltipBorderColor"), None, "the UEF's, not the default skin's");
        let palette = skin.palette();
        let get = |k: &str| palette.iter().find(|(key, _)| *key == k).map(|(_, c)| *c);
        assert_eq!(get("text"), Some([0xba, 0xdb, 0xdb]));
        assert_eq!(get("dim"), Some([0x6f, 0xaf, 0xaf]));
        assert_eq!(get("accent"), Some([(0x7fu16 + 0xba).div_ceil(2), (0xa8u16 + 0xdb).div_ceil(2), (0xa4u16 + 0xdb).div_ceil(2)].map(|v| v as u8)));
        assert_eq!(get("panel"), Some([0x1a, 0x21, 0x25]), "its colour, dark");
        assert_eq!(get("inset"), Some([0x0a, 0x0d, 0x0f]), "and darker");
        assert_eq!((get("button_text"), get("accent_bright")), (Some([0xcf, 0xe6, 0xe6]), Some([0xe5, 0xf1, 0xf1])), "the lettering, lighter and lighter");
        assert_eq!(get("good"), Some([0x69, 0xab, 0x4d]));
        assert_eq!(get("info"), Some([0x7f, 0xa8, 0xa4]), "the highlight, where the skin has no tooltip border");
        assert_eq!(hex_colour("#112233"), Some([0x11, 0x22, 0x33, 0xff]));
        assert_eq!(hex_colour("bad"), None);
        // (What a battle wears by its player's side has a colour for each of the palette's keys.)
        for (sides, name, colours) in &super::SKINS {
            assert!(!sides.is_empty() && steelwork::FACTIONS[1..].iter().any(|faction| faction.name == *name), "{name}");
            assert!(colours.iter().map(|(key, _)| *key).eq(palette.iter().map(|(key, _)| *key)), "{name}: {colours:?}");
        }
    }

    /// What the copy has: the two pictures, the panel, the two sounds of the menus' cues it
    /// has, and the menu music's length.
    #[test]
    fn the_copys_contents_are_listed() {
        let dir = crate::tests::Temp::new("menus_contents");
        let files = copy(&dir.0);
        let found = contents(&files, Some(&dir.0.join("sounds"))).unwrap();
        assert_eq!(found.pictures, ["space_1", "factions"]);
        assert!(found.panel && found.film && found.letters);
        assert_eq!(found.steel, ["uef", "cybran", "seraphim"]);
        assert_eq!(found.sounds, ["UI_Back_MouseDown", "UI_Menu_MouseDown"]);
        assert!((found.music_seconds.unwrap() - 400.0 / 44_100.0).abs() < 1e-9);
        let image = picture_of(&files);
        assert_eq!((image.width, image.height, image.rgba[0]), (8, 8, [80, 60, 40, 255]));
        let none = contents(&files, None).unwrap();
        assert!(none.sounds.is_empty() && none.music_seconds.is_none());
    }

    fn picture_of(files: &Files) -> crate::dds::Image {
        super::picture(files, "space_1").unwrap().unwrap()
    }

    /// The mod made: its manifest, the pictures there are, the panel's nine pieces, each sound
    /// once (the events sharing one cue, one file), the music, and the theme naming them all; a
    /// cue the copy lacks is said; stopped, no theme.
    #[test]
    fn the_menus_mod_is_made_with_its_theme() {
        let dir = crate::tests::Temp::new("menus_make");
        let files = copy(&dir.0);
        let sounds = dir.0.join("sounds");
        let mut out: Vec<(String, Vec<u8>)> = Vec::new();
        let made = make(&files, Some(&sounds), "1.0.9", &mut |path, bytes| {
            out.push((path.to_string(), bytes.to_vec()));
            Ok(())
        }, &mut |_, _| true).unwrap();
        assert_eq!((made.pictures, made.panel, made.sounds, made.music, made.stopped), (2, true, 2, true, false));
        let paths: Vec<&str> = out.iter().map(|(p, _)| p.as_str()).collect();
        assert!(paths.contains(&"menus/supcom/pictures/space_1.dds") && paths.contains(&"menus/supcom/panel/bottom_right.dds"), "{paths:?}");
        // (Its banner, of the space the copy has, named by its manifest.)
        assert_eq!(&paths[..2], ["mod.toml", crate::banner::PATH]);
        assert!(String::from_utf8_lossy(&out[0].1).ends_with("\n[media]\nbanner = \"media/banner.png\"\n"));
        assert_eq!(&out[1].1[..8], b"\x89PNG\r\n\x1a\n");
        assert!(paths.contains(&"sounds/supcom-menus/ui_menu_mousedown.wav") && paths.contains(&MUSIC) && paths.last() == Some(&THEME), "{paths:?}");
        let wav = &out.iter().find(|(p, _)| p == "sounds/supcom-menus/ui_back_mousedown.wav").unwrap().1;
        assert_eq!((&wav[..4], &wav[8..16], u32::from_le_bytes(wav[24..28].try_into().unwrap()), wav.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], 32_000, 44 + 120));
        let theme = String::from_utf8(out.last().unwrap().1.clone()).unwrap();
        assert!(theme.contains("pictures = [\"menus/supcom/pictures/space_1.dds\", \"menus/supcom/pictures/factions.m1v\"]"), "{theme}");
        assert!(theme.contains("music = \"music/supcom-menus/menu.flac\""), "{theme}");
        assert!(theme.contains("[colours]\ntext = \"#badbdb\""), "{theme}");
        assert!(theme.contains("top_left = \"menus/supcom/panel/top_left.dds\""), "{theme}");
        // (The four events of the menus' big buttons share one cue's file; an event whose cue the
        // copy lacks is left to TA's sound.)
        assert!(theme.contains("BIGBUTTON = \"sounds/supcom-menus/ui_menu_mousedown.wav\"\n") && theme.contains("OPTIONS = \"sounds/supcom-menus/ui_menu_mousedown.wav\"\n"), "{theme}");
        assert!(!theme.contains("PANEL ="), "{theme}");
        // The film's video and the typeface as they are; the steelwork of the factions whose clamps there are, its own the
        // UEF's, each picture and table a make TA Reborn's interface reads; and what a battle wears by its side.
        assert!(made.film && made.letters && made.steel == ["uef", "cybran", "seraphim"], "{made:?}");
        let file = |path: &str| &out.iter().find(|(p, _)| p == path).unwrap_or_else(|| panic!("no {path}")).1;
        for film in [FILM, HALL] { assert_eq!(file(film.1).as_slice(), include_bytes!("../../ta_video/tests/data/disc.m1v")); }
        assert!(!paths.contains(&"menus/supcom/pictures/factions.dds"), "the hall plays, and is not there a second time");
        assert_eq!(file(LETTERS.1).as_slice(), include_bytes!("../../ta_ui/fonts/SofiaSans-Title.ttf"));
        for name in made.steel.iter().copied() {
            let path = steel_path(name);
            ta_ui::steel::Make::read(file(&format!("{path}.png")), std::str::from_utf8(file(&format!("{path}.txt"))).unwrap()).map(|_| ()).unwrap();
        }
        assert!(theme.contains("film = \"menus/supcom/film.m1v\"\n") && theme.contains("font = \"menus/supcom/letters.ttf\"\nsteel = \"menus/supcom/steel/uef\"\n\n[colours]"), "{theme}");
        assert!(theme.contains("[[skin]]\nsides = [\"CORE\", \"CYBRAN\"]\nsteel = \"menus/supcom/steel/cybran\"\n[skin.colours]\ntext = \"#f0cdc2\""), "{theme}");
        assert!(!theme.contains("AEON") && made.skipped.iter().any(|(what, _)| what == "steel/aeon"), "{theme}");
        // The light behind the results: the Seraphim's the Aeon's picture in gold; of those the copy lacks it is said, and
        // the Aeon's own is not made, with no steelwork to hang it in.
        assert_eq!(made.results, ["seraphim"]);
        assert!(theme.contains("sides = [\"SERAPHIM\"]\nsteel = \"menus/supcom/steel/seraphim\"\nresult = \"menus/supcom/results/seraphim.dds\"\n[skin.colours]"), "{theme}");
        assert!(["results/uef", "results/cybran"].iter().all(|lacks| made.skipped.iter().any(|(what, _)| what == lacks)) && !made.skipped.iter().any(|(what, _)| what == "results/aeon"), "{:?}", made.skipped);
        let gold = crate::dds::decode(file(&result_path("seraphim")), 0).unwrap();
        assert_eq!((gold.width, gold.height), (6, 6));
        assert!(gold.rgba.iter().all(|[r, g, b, _]| *r == 80 && r > g && *g > *b + *b / 2), "as bright as it was, in gold: {:?}", gold.rgba[0]);
        assert!(made.skipped.iter().any(|(what, _)| what == "UI_Main_Window_Open") && made.skipped.iter().any(|(what, _)| what == "space_2"));
        let stopped = make(&files, Some(&sounds), "1.0.9", &mut |_, _| Ok(()), &mut |i, _| i < 3).unwrap();
        assert!(stopped.stopped && stopped.pictures == 0);
    }

    /// Words read on every glass there is, whichever faction's look it is in: a page's, a plate's, a button's at rest, chosen and
    /// written into, all in the colours the interface letters them in, dark letters where it lights up under the pointer
    /// or is pressed. And the light of what is chosen is told from what is not.
    #[test]
    fn words_read_in_every_factions_light() {
        use ta_ui::theme::{Palette, contrast, parse_colour};
        let dir = crate::tests::Temp::new("menus_contrast");
        let files = copy_with(&dir.0, &steelwork::FACTIONS.each_ref().map(|faction| faction.name), b"", b"");
        let own = skin(&files).unwrap().palette();
        let black = parse_colour("#000000").unwrap();
        for (name, colours) in std::iter::once(("uef", own)).chain(super::SKINS.iter().map(|(_, name, colours)| (*name, colours.to_vec()))) {
            let faction = steelwork::FACTIONS.iter().find(|faction| faction.name == name).unwrap();
            let table = steelwork::sheet(&files, faction).unwrap().table;
            // (A light's two colours as they are over the dark: the lighter of them is where the words are.)
            let glass = |of: &str| {
                let line = table.lines().find_map(|line| line.strip_prefix(of)?.strip_prefix(' ')).unwrap_or_else(|| panic!("{name}: no {of}: {table}"));
                line.split_whitespace().map(|colour| parse_colour(colour).unwrap()).collect::<Vec<_>>()
            };
            let palette = Palette::REBORN.themed(&|key| colours.iter().find(|(k, _)| *k == key).and_then(|(_, [r, g, b])| parse_colour(&format!("#{r:02x}{g:02x}{b:02x}"))));
            let (rest, chosen) = (glass("rest"), glass("chosen"));
            for (words, on, least, about) in [
                (palette.text, glass("pane"), 7.0, "a page's text"),
                (palette.steel, glass("pane"), 3.0, "its quieter words"),
                (palette.button_text, rest.clone(), 7.0, "a button's"),
                (palette.text_bright, chosen.clone(), 4.5, "the main action's"),
                (palette.text, glass("field"), 7.0, "a field's"),
                (palette.button_text, glass("plate"), 3.0, "a plate's"),
                (black, glass("hot"), 4.5, "under the pointer"),
                (black, glass("down"), 7.0, "pressed"),
            ] {
                let read = on.iter().take(if about.starts_with("under") || about == "pressed" { 1 } else { 2 }).map(|on| contrast(words, *on)).fold(f32::MAX, f32::min);
                assert!(read >= least, "{name}: {about} read at {read}");
            }
            let told = contrast(chosen[0], rest[0]);
            assert!(told > 1.12, "{name}: what is chosen beside what is not: {told}");
        }
    }

    /// A copy without the UEF's clamps gives no steelwork of any faction (the panels keep their art), one whose film or
    /// typeface does not read goes without: said, and the rest is made.
    #[test]
    fn what_does_not_read_is_left_out() {
        let dir = crate::tests::Temp::new("menus_lacking");
        let files = copy_with(&dir.0, &["cybran"], b"no film", b"no typeface");
        let mut theme = String::new();
        let made = make(&files, None, "1.0.9", &mut |path, bytes| {
            if path == THEME {
                theme = String::from_utf8(bytes.to_vec()).unwrap();
            }
            Ok(())
        }, &mut |_, _| true).unwrap();
        assert!(!made.film && !made.letters && made.panel && made.pictures == 2 && made.steel == ["cybran"], "{made:?}");
        assert!(theme.contains("\"menus/supcom/pictures/factions.dds\"]"), "the hall's still: {theme}");
        for what in ["film", "letters", "steel/uef"] {
            assert!(made.skipped.iter().any(|(skipped, _)| skipped == what), "{what}: {:?}", made.skipped);
        }
        assert!(["film =", "font =", "steel =", "[[skin]]"].iter().all(|word| !theme.contains(word)) && theme.contains("[panel]"), "{theme}");
    }

    /// A WAV of a wave as it is: its format and its samples.
    #[test]
    fn a_wave_becomes_a_wav_file() {
        let wave = Wave { codec: Codec::Pcm, channels: 2, rate: 44_100, bits: 16, frames: 2, offset: 0, length: 8 };
        let wav = wav(&[1, 2, 3, 4, 5, 6, 7, 8], &wave);
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 2);
        assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 44_100 * 4);
        assert_eq!(&wav[44..], [1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
