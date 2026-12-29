//! The menus in Supreme Commander: Forged Alliance's look (Options, INTERFACE: MENU THEME): the
//! theme the launcher makes of the player's own copy (`ta_supcom::menus`, the mod `supcom-menus`;
//! docs/SUPCOM_MENUS.md), whose list ([`THEME`]) names
//! - its colours, which the menus are drawn in ([`Grade`]): every colour of TA Reborn's own that
//!   their text and shapes are drawn in moved onto the theme's (its palette made as a mod's
//!   interface theme's is, `Palette::themed`), the colours between them moved as those nearest
//!   them; pictures, previews and portraits are drawn as they are, and the players' colours, black
//!   and white stay;
//! - its make of the steelwork (`ta_ui::steel::Make`): the frames, plates and buttons everything is
//!   built of; or, without one, its panels' border art (`ta_ui::panel::set_art`) in place of the
//!   pipes;
//! - the typeface of its titles, names and buttons (`ta_ui::theme::set_letters`);
//! - the film behind its title page, which the game starts under too ([`film_to_start_under`]), and its
//!   pictures, shown behind the other menus one after another, one that is a film playing ([`Pictures`]);
//! - its interface sounds (by TA's interface events) and its menu music (the menus' playlist);
//! - what a battle wears by its player's side in place of its own colours and steelwork ([`Skin`]), and
//!   the picture in the wall that comes down over one decided ([`Suit::hang_the_result`]).
//!
//! The layouts stay TA Reborn's. The battle takes the look too (its modern HUD, its pages and
//! dialogs: [`battle_in_look`]; not the classic interface, TA's own), and so do the loading screens
//! ([`loading_look`]).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::mpsc;

use egui::{Color32, ColorImage, Rect, TextureHandle, TextureOptions, pos2};
use ta_ui::film::{self, Film};
use ta_ui::steel::Make;
use ta_ui::theme::{Palette, parse_colour};

/// The theme's list in the game's files (the mod `supcom-menus`'s).
pub const THEME: &str = "menus/supcom/theme.toml";

/// The panel's border pieces, in the order `ta_ui::panel::PanelArt` takes them.
pub const PANEL_PLACES: [&str; 9] = ta_ui::panel::PanelArt::PLACES;

/// The theme's list as written.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct ThemeFile {
    film: Option<String>,
    pictures: Vec<String>,
    music: Option<String>,
    font: Option<String>,
    steel: Option<String>,
    result: Option<String>,
    colours: BTreeMap<String, String>,
    panel: BTreeMap<String, String>,
    sounds: BTreeMap<String, String>,
    skin: Vec<SkinFile>,
}

/// A `[[skin]]` of the list as written.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct SkinFile {
    sides: Vec<String>,
    steel: Option<String>,
    result: Option<String>,
    colours: BTreeMap<String, String>,
}

/// A menu theme, as its list has it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuTheme {
    /// TA Reborn's palette in the theme's colours.
    pub palette: Palette,
    /// The film behind its title page (MPEG-1 video).
    pub film: Option<String>,
    /// Its pictures' files, a film among them by its name ([`film::is_film`]).
    pub pictures: Vec<String>,
    /// Its panel border's nine pieces' files ([`PANEL_PLACES`]), where it has all nine.
    pub panel: Option<[String; 9]>,
    /// The file played for each of TA's interface events (`ta_ui::sound::UiSound::event`).
    pub sounds: BTreeMap<String, String>,
    /// Its menu music's file.
    pub music: Option<String>,
    /// The typeface of its titles, names and buttons (`ta_ui::theme::set_letters`).
    pub font: Option<String>,
    /// Its own make of the steelwork (`ta_ui::steel::Make`): the file of its picture and that of its table, without their
    /// `.png` and `.txt`.
    pub steel: Option<String>,
    /// The picture in the wall that comes down over a battle decided (with its own steelwork, whose wall is of glass).
    pub result: Option<String>,
    /// What it wears in the battles of some sides in place of its own colours and steelwork.
    pub skins: Vec<Skin>,
}

/// A theme's colours and steelwork for the battles of the players of `sides` (by their names, as `sidedata.tdf` has them).
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub sides: Vec<String>,
    pub palette: Palette,
    pub steel: Option<String>,
    pub result: Option<String>,
}

impl MenuTheme {
    /// The theme of a list (`None` where it does not read).
    pub fn parse(text: &str) -> Option<MenuTheme> {
        let file: ThemeFile = toml::from_str(text).map_err(|e| log::warn!("{THEME}: {e}")).ok()?;
        let palette = Palette::REBORN.themed(&|key| file.colours.get(key).and_then(|c| parse_colour(c)));
        // (What a skin says nothing of is as the theme has it.)
        let skins = file.skin.into_iter().map(|skin| Skin {
            palette: Palette::REBORN.themed(&|key| skin.colours.get(key).or(file.colours.get(key)).and_then(|c| parse_colour(c))),
            steel: skin.steel.as_ref().or(file.steel.as_ref()).map(|s| ta_vfs::normalize(s)),
            result: skin.result.as_ref().or(file.result.as_ref()).map(|p| ta_vfs::normalize(p)),
            sides: skin.sides,
        });
        let skins = skins.collect();
        let panel = PANEL_PLACES.iter().map(|place| file.panel.get(*place).map(|p| ta_vfs::normalize(p))).collect::<Option<Vec<String>>>().and_then(|v| v.try_into().ok());
        Some(MenuTheme {
            palette,
            film: file.film.map(|f| ta_vfs::normalize(&f)),
            pictures: file.pictures.iter().map(|p| ta_vfs::normalize(p)).collect(),
            panel,
            sounds: file.sounds.into_iter().map(|(event, path)| (event, ta_vfs::normalize(&path))).collect(),
            music: file.music.map(|m| ta_vfs::normalize(&m)),
            font: file.font.map(|f| ta_vfs::normalize(&f)),
            steel: file.steel.map(|s| ta_vfs::normalize(&s)),
            result: file.result.map(|p| ta_vfs::normalize(&p)),
            skins,
        })
    }

    /// The theme the game's files have (its mod installed and on), if any.
    pub fn read(vfs: &ta_vfs::Vfs) -> Option<MenuTheme> {
        let bytes = vfs.read(THEME).ok()?;
        MenuTheme::parse(&String::from_utf8_lossy(&bytes))
    }
}

/// Whether the game's files have a menu theme (MENU THEME offers it).
pub fn installed(vfs: &ta_vfs::Vfs) -> bool {
    vfs.exists(THEME)
}

/// The theme's own make of the steelwork (`files`: [`MenuTheme::steel`]), or that of the folder `TA_STEEL` names (its
/// `steel.png` and `steel.txt`), to try one while it is drawn. None where it has none, or it does not read.
fn make_of(vfs: &ta_vfs::Vfs, files: Option<&str>) -> Option<Make> {
    let read = |what: &str| -> Result<Vec<u8>, String> {
        match (std::env::var_os("TA_STEEL"), files) {
            (Some(folder), _) => std::fs::read(std::path::Path::new(&folder).join(format!("steel.{what}"))).map_err(|e| e.to_string()),
            (None, Some(files)) => vfs.read(&format!("{files}.{what}")).map_err(|e| e.to_string()),
            (None, None) => Err(String::new()),
        }
    };
    let made = read("png").and_then(|picture| Make::read(&picture, &String::from_utf8_lossy(&read("txt")?)));
    made.map_err(|e| if !e.is_empty() { log::warn!("the menu theme's steelwork: {e}: TA Reborn's own is used") }).ok()
}

/// The typeface of `theme`'s titles, where it has one that reads.
fn letters_of(vfs: &ta_vfs::Vfs, theme: &MenuTheme) -> Option<Arc<Vec<u8>>> {
    let path = theme.font.as_ref()?;
    let read = vfs.read(path).map_err(|e| e.to_string()).and_then(|bytes| if ta_ui::theme::font_reads(&bytes) { Ok(bytes) } else { Err("no font that reads".into()) });
    read.map(Arc::new).map_err(|e| log::warn!("the menu theme's typeface {path}: {e}: TA Reborn's own is used")).ok()
}

/// The skin `theme` has for the player of `side`, by its place in the list.
fn skin_of(theme: &MenuTheme, side: &str) -> Option<usize> {
    theme.skins.iter().position(|skin| skin.sides.iter().any(|of| of.eq_ignore_ascii_case(side)))
}

/// What of a theme the interface is built of while it is drawn: its panels' art, its make of the steelwork and its
/// letters. (None of them: TA Reborn's own.) [`Dress::put_on`] before what `ctx` is to draw in it, [`Dress::take_off`]
/// after.
#[derive(Clone, Default)]
pub struct Dress {
    pub art: Option<ta_ui::panel::PanelArt>,
    pub make: Option<Make>,
    pub letters: Option<Arc<Vec<u8>>>,
    /// The light on the glass of the sand table (`crate::sand_table`).
    pub light: Option<Color32>,
    /// The picture in the glass of its wall ([`Suit::hang_the_result`]).
    pub wall: Option<TextureHandle>,
}

impl Dress {
    pub fn put_on(self, ctx: &egui::Context) {
        // (The letters stay the context's until it is dressed otherwise: its typefaces are made again as they change.)
        ta_ui::theme::set_letters(ctx, self.letters.as_ref());
        crate::sand_table::set_light(ctx, self.light);
        ta_ui::panel::set_art(self.art);
        ta_ui::steel::set_make(self.make);
        ta_ui::hall::set_picture(self.wall);
    }

    /// What of it another window wears: not its pictures, which are the textures of the window's context they were made in.
    pub fn abroad(&self) -> Dress {
        Dress { art: None, wall: None, make: self.make.clone(), letters: self.letters.clone(), light: self.light }
    }

    pub fn take_off() {
        ta_ui::panel::set_art(None);
        ta_ui::steel::set_make(None);
        ta_ui::hall::set_picture(None);
    }
}

/// What the interface is drawn in: a theme's own colours and steelwork, or a skin's.
pub struct Suit {
    pub grade: Grade,
    pub dress: Dress,
    result: Hung,
}

/// The picture for the wall over a battle decided: its file, decoded once there is a wall to hang it in.
enum Hung {
    Kept(Option<String>),
    Coming(mpsc::Receiver<Option<ColorImage>>),
    Done,
}

impl Suit {
    fn new(palette: &Palette, dress: Dress, result: Option<String>) -> Suit {
        Suit { grade: Grade::of_look(palette, dress.make.is_some()), dress, result: Hung::Kept(result) }
    }

    /// A battle is decided: the picture for its wall is read (on a worker), and hangs there once it is.
    pub fn hang_the_result(&mut self, ctx: &egui::Context, vfs: &Arc<ta_vfs::Vfs>) {
        match &mut self.result {
            Hung::Done => {}
            Hung::Kept(file) => {
                let Some(file) = file.take() else { return self.result = Hung::Done };
                let (send, coming) = mpsc::channel();
                let (vfs, ctx) = (vfs.clone(), ctx.clone());
                let started = std::thread::Builder::new().name("result picture".into()).spawn(move || {
                    let _ = send.send(decode_picture(&vfs, &file));
                    ctx.request_repaint();
                });
                self.result = if started.is_ok() { Hung::Coming(coming) } else { Hung::Done };
            }
            Hung::Coming(coming) => match coming.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                read => {
                    self.dress.wall = read.ok().flatten().map(|image| ctx.load_texture("result picture", image, TextureOptions::LINEAR));
                    self.result = Hung::Done;
                }
            },
        }
    }
}

/// A menu theme in use: its list, its pictures, and what the interface is drawn in: its own suit, and each skin's once it is
/// worn.
pub struct Look {
    pub theme: MenuTheme,
    pictures: Pictures,
    /// Its film, once there has been a title page to show it behind.
    film: Option<Film>,
    /// That came from a loading screen ([`Look::go_on_with`]): it is there at once.
    goes_on: bool,
    own: Suit,
    skins: Vec<Option<Suit>>,
    vfs: Arc<ta_vfs::Vfs>,
}

impl Look {
    /// `theme` made ready for `ctx` from the game's files `vfs` (its panels' art decoded; its
    /// pictures as they are shown), the first picture chosen by `seed`.
    pub fn new(ctx: &egui::Context, vfs: &Arc<ta_vfs::Vfs>, theme: MenuTheme, seed: u64) -> Look {
        let make = make_of(vfs, theme.steel.as_deref());
        // (With steelwork of its own its panels are of that, as everything is.)
        let art = theme.panel.as_ref().filter(|_| make.is_none()).and_then(|files| panel_art(ctx, vfs, files));
        let own = Suit::new(&theme.palette, Dress { art, make, letters: letters_of(vfs, &theme), light: Some(theme.palette.accent), wall: None }, theme.result.clone());
        let skins = theme.skins.iter().map(|_| None).collect();
        Look { pictures: Pictures::new(theme.pictures.clone(), vfs.clone(), seed), film: None, goes_on: false, own, skins, vfs: vfs.clone(), theme }
    }

    /// What it is drawn in for the player of `side` (none: off the battlefield): the skin for that side, or the theme's own.
    pub fn suit(&mut self, side: Option<&str>) -> &mut Suit {
        let Some(at) = side.and_then(|side| skin_of(&self.theme, side)) else { return &mut self.own };
        self.skins[at].get_or_insert_with(|| {
            let skin = &self.theme.skins[at];
            let make = make_of(&self.vfs, skin.steel.as_deref());
            let (art, letters) = (self.own.dress.art.clone().filter(|_| make.is_none()), self.own.dress.letters.clone());
            Suit::new(&skin.palette, Dress { art, make, letters, light: Some(skin.palette.accent), wall: None }, skin.result.clone())
        })
    }

    /// Whether its pictures stand behind the menus (in place of the film): not where none of them
    /// reads.
    pub fn covers(&self) -> bool {
        self.pictures.readable()
    }

    /// Paints what stands behind the menus over `screen` with `painter` (the background's): its film behind the title page
    /// (`title`) once it plays, its pictures behind the others, the one coming in over the other. Whether anything was
    /// painted (else what is behind shows).
    pub fn paint(&mut self, painter: &egui::Painter, screen: Rect, title: bool, still: Still) -> bool {
        let ctx = painter.ctx().clone();
        let now = ctx.input(|i| i.time);
        let wanted = title && !still.film && self.theme.film.is_some();
        if wanted && self.film.is_none() {
            self.film = self.theme.film.as_deref().map(|path| film_of(path, &self.vfs));
        }
        let plays = wanted && self.film.as_ref().is_some_and(Film::ready);
        let share = ctx.animate_bool_with_time(egui::Id::new("theme film"), plays, if std::mem::take(&mut self.goes_on) { 0.0 } else { FILM_FADE });
        let film = self.film.as_mut().and_then(|film| {
            if !wanted && share <= 0.0 {
                film.rest();
                return None;
            }
            film.at(&ctx, now, still.captured).cloned()
        });
        // (Nothing under a film that covers it.)
        let under = share < 1.0 && self.pictures.paint(&ctx, painter, screen, now, still);
        match film.filter(|_| share > 0.0) {
            Some(film) => behind_the_menus(painter, screen, &film, 1.0, share),
            None => return under,
        }
        true
    }

    /// The title page's film goes on with `film`, the one the game started under, or came back to the menus under.
    pub fn go_on_with(&mut self, film: Film) {
        (self.film, self.goes_on) = (Some(film), true);
    }

    /// Lets its film and the pictures held go (the menus left).
    pub fn let_go(&mut self) {
        self.pictures.let_go();
        self.film = None;
    }
}

/// What of a theme stands still behind the menus: its pictures (with reduced motion), its film, not shown then (with reduced
/// flashes too); and whether it is a capture that looks, which waits for the film's picture due.
#[derive(Clone, Copy, Debug)]
pub struct Still {
    pub pictures: bool,
    pub film: bool,
    pub captured: bool,
}

// ---- The colours -------------------------------------------------------------------------------

/// How far (in sRGB, 0..255 a channel) a colour may be from the nearest anchor and still move:
/// colours of other kinds stay as they are.
const REACH: f32 = 110.0;
/// How near a players' colour a colour is kept as it is (fully within the first; moved as the
/// others from the second): the players' colours drawn as they are, and their see-through kinds,
/// never pulling the interface's colours near them.
const PIN_NEAR: f32 = 1.5;
const PIN_FAR: f32 = 4.0;

/// The menus' colours moved from TA Reborn's onto a theme's. Each anchor is a colour TA Reborn
/// draws in and where it goes: its palette's colours onto the theme's ([`Palette`]'s fields, as
/// `Palette::themed` makes them from the theme's few), its steel's and the letters' stamped on it onto
/// the theme's at their own lightness, and black and white onto themselves. A colour moves as the anchors
/// nearest it do, weighted by how near (the inverse square of the distance), less the further it is from
/// the nearest ([`REACH`]). Its green lights go by a rule of their own ([`Grade::lit`]), in the theme's
/// accent, and what is green because all is well there (a health bar, the line of a move) by another, in the
/// theme's green ([`Grade::says_well`]); the players' colours are kept as they are, exactly ([`PIN_NEAR`]).
/// Made for a frame's meshes ([`Grade::apply`]), each colour worked out once.
pub struct Grade {
    anchors: Vec<([f32; 3], [f32; 3])>,
    /// What the green lights go by, TA Reborn's and the theme's: a button's glass at rest, what is on, the
    /// brightest of it.
    lights: [([f32; 3], [f32; 3]); 3],
    /// The lines between the shades of what is on, as it goes from one to another.
    on: Vec<[[f32; 3]; 2]>,
    /// The green that says all is well, TA Reborn's and the theme's; and the lines between a health bar's
    /// yellow and that, in each of its shades.
    good: ([f32; 3], [f32; 3]),
    health: [[[f32; 3]; 2]; 3],
    /// The dark letters on a glass that is alight: no colour near theirs goes by them (the glass itself
    /// passes that near them, as the pointer comes over it).
    letters: ([f32; 3], [f32; 3]),
    /// The shades METAL's and ENERGY's bars and names run through, each line from a shade to the next, and where it goes:
    /// along the theme's own, not towards the colours of the letters beside them.
    stores: Vec<[[[f32; 3]; 2]; 2]>,
    pins: Vec<[f32; 3]>,
    /// What the steelwork, drawn as it is on TA Reborn's plates, is multiplied by: the theme's lines' hue.
    steel: [f32; 3],
    /// The colours worked out so far, those of the steelwork (`true`) apart from the rest.
    cache: HashMap<(Color32, bool), Color32>,
}

fn rgb(c: Color32) -> [f32; 3] {
    [c.r() as f32, c.g() as f32, c.b() as f32]
}

/// A colour's lightness (its luma, sRGB weights).
fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn is_grey(c: Color32) -> bool {
    c.r() == c.g() && c.g() == c.b()
}

/// Whether `c` is one of TA Reborn's green lights: a lamp, the light behind the glass of what is chosen, the
/// glass itself (which is less of a green, and dark).
fn is_light(c: [f32; 3]) -> bool {
    c[1] > c[0].max(c[2]) * if c[1] < 40.0 { 1.7 } else { 1.9 }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// The shade between two others that is nearest `c`: how far on from the first to the second it is (0..1), and how far
/// `c` is from it.
fn by_line(c: [f32; 3], [a, b]: [[f32; 3]; 2]) -> (f32, f32) {
    let along: f32 = (0..3).map(|i| (c[i] - a[i]) * (b[i] - a[i])).sum();
    let along = (along / distance(a, b).powi(2).max(1e-3)).clamp(0.0, 1.0);
    (along, distance(c, mix(a, b, along)))
}

/// The lines of [`Grade::stores`] for one whose colour `was` goes to `is`: its bar's, from its colour to its lightest shade and
/// to its darkest, and its name's `letters`, from the top to the foot.
fn store_lines(was: Color32, is: Color32, letters: [Color32; 4]) -> Vec<[[[f32; 3]; 2]; 2]> {
    let lighter = |c: Color32| [c, c.lerp_to_gamma(Color32::WHITE, 0.32)].map(rgb);
    let darker = |c: Color32| [c, c.lerp_to_gamma(Color32::BLACK, 0.45)].map(rgb);
    let named = letters.windows(2).map(|two| [[two[0], two[1]].map(rgb), [two[0], two[1]].map(|c| rgb(ta_ui::theme::retinted(c, was, is)))]);
    [[lighter(was), lighter(is)], [darker(was), darker(is)]].into_iter().chain(named).collect()
}

/// How far `c` is from the nearest shade between two others.
fn off_line(c: [f32; 3], line: [[f32; 3]; 2]) -> f32 {
    by_line(c, line).1
}

fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `like`'s hue and colourfulness at `c`'s lightness.
fn rehued(c: Color32, like: Color32) -> [f32; 3] {
    let (to, from) = (luma(rgb(c)), luma(rgb(like)).max(1.0));
    rgb(like).map(|v| (v * to / from).clamp(0.0, 255.0))
}

impl Grade {
    /// TA Reborn's colours onto the palette `to`, in a theme with a make of the steelwork of its own (`made`), which is
    /// drawn as it is, or without one: TA Reborn's steel then in the hue of the theme's lines.
    pub fn of_look(to: &Palette, made: bool) -> Grade {
        let mut grade = Grade::new(to);
        if made { grade.steel = [1.0; 3]; }
        grade
    }

    /// TA Reborn's colours onto the palette `to`.
    fn new(to: &Palette) -> Grade {
        let from = Palette::REBORN;
        let mut anchors: Vec<([f32; 3], [f32; 3])> = Vec::new();
        let mut anchor = |a: Color32, b: [f32; 3]| {
            // (The first anchor of a colour holds: TA Reborn draws two roles in one colour here
            // and there.)
            if !anchors.iter().any(|(f, _)| *f == rgb(a)) {
                anchors.push((rgb(a), b));
            }
        };
        let pairs = [
            (from.bg_deep, to.bg_deep), (from.bg, to.bg), (from.panel, to.panel), (from.panel_hi, to.panel_hi), (from.inset, to.inset),
            (from.line, to.line), (from.line_hi, to.line_hi), (from.steel, to.steel), (from.steel_dim, to.steel_dim), (from.text, to.text),
            (from.text_bright, to.text_bright), (from.accent, to.accent), (from.accent_bright, to.accent_bright), (from.accent_dim, to.accent_dim),
            (from.live, to.live), (from.live_bright, to.live_bright), (from.live_dim, to.live_dim), (from.good, to.good), (from.good_deep, to.good_deep), (from.bad, to.bad),
            (from.bad_deep, to.bad_deep), (from.info, to.info), (from.button_text, to.button_text), (from.faint_bg, to.faint_bg), (from.widget, to.widget),
            (from.widget_hover, to.widget_hover), (from.selection, to.selection), (from.metal_bar, to.metal_bar), (from.energy_bar, to.energy_bar),
        ];
        for (a, b) in pairs {
            anchor(a, rgb(b));
        }
        // The steel at the theme's lines' hue, and the letters stamped on the plates at its accent's.
        let steel = to.line_hi;
        for c in [ta_ui::metal::STEEL_SHINE, ta_ui::metal::STEEL_BODY, ta_ui::metal::STEEL_SHADE, ta_ui::metal::STEEL_EDGE] {
            anchor(c, rehued(c, steel));
        }
        let stamped = ta_ui::metal::Slab::Plate.text(0.0);
        anchor(stamped, rehued(stamped, to.accent_bright));
        // How a thing is set, in words on glass.
        anchor(ta_ui::theme::ON_GLASS, rgb(to.button_text));
        // What is dark until it is lit (`ta_ui::steel`'s: a rail's lights, a lamp's ring): in the accent's
        // hue, as the lamps' own glass goes by the rule for lights, though less green than that.
        for (r, g, b) in [(18, 32, 12), (29, 42, 26)] {
            let share = f32::from(g) / f32::from(from.live.g());
            anchor(Color32::from_rgb(r, g, b), rgb(to.live).map(|v| v * share));
        }
        // Black and white stay, and what is near them goes less.
        anchor(Color32::BLACK, [0.0; 3]);
        anchor(Color32::WHITE, [255.0; 3]);
        // The players' colours (both sets) stay exactly.
        let pins = crate::palette::TEAM_COLORS.into_iter().chain(crate::palette::TEAM_COLORS_CB).map(|c| c.map(f32::from)).collect();
        // (No brighter for it: the steel's own light is as much as it can have.)
        let body = ta_ui::metal::STEEL_BODY;
        let (was, is) = (rgb(body), rehued(body, steel));
        let share: [f32; 3] = [0, 1, 2].map(|i| is[i] / was[i].max(1.0));
        let most = share.iter().fold(1.0f32, |most, v| most.max(*v));
        let lights = [(rgb(from.panel), rgb(to.panel)), (rgb(from.live), rgb(to.live)), (rgb(from.live_bright), rgb(to.live_bright))];
        let (live, bright) = (from.live, from.live_bright);
        let on = [(from.live_deep, from.live_dim), (from.live_deep, live), (from.live_deep, bright), (from.live_dim, live), (from.live_dim, bright), (from.line, live), (from.line_hi, live), (live, bright)];
        let [head, foot] = [0, 1].map(|end| [crate::hud_skin::HALF_HEALTH, from.good].map(|c| rgb(crate::hud_skin::gauge_shades(c)[end])));
        Grade {
            anchors,
            lights,
            on: on.map(|(a, b)| [rgb(a), rgb(b)]).to_vec(),
            good: (rgb(from.good), rgb(to.good)),
            health: [[rgb(crate::hud_skin::HALF_HEALTH), rgb(from.good)], head, foot],
            letters: (rgb(from.on_live), rgb(to.on_live)),
            stores: [(from.metal_bar, to.metal_bar, ta_ui::metal::METAL_LETTERS), (from.energy_bar, to.energy_bar, ta_ui::metal::ENERGY_LETTERS)].into_iter().flat_map(|(was, is, letters)| store_lines(was, is, letters.map(|(_, colour)| colour))).collect(),
            pins,
            steel: share.map(|v| v / most),
            cache: HashMap::new(),
        }
    }

    /// Where the green light `c` goes: as bright in the theme's accent as it is in TA Reborn's green. The
    /// light behind a button's glass comes on over the theme's own glass (which may be far lighter than TA
    /// Reborn's: a button that is lit must not be the darker one); a lamp, greener than any glass, over the
    /// dark: one that is out stays a dark slot.
    fn lit(&self, c: [f32; 3]) -> [f32; 3] {
        let [(glass, to_glass), (live, to_live), (bright, to_bright)] = self.lights;
        let green = c[1];
        let lamp = to_live.map(|v| v * (green / live[1]).min(1.0));
        let behind = mix(to_glass.map(|v| v * (green / glass[1]).min(1.0)), to_live, ((green - glass[1]) / (live[1] - glass[1])).clamp(0.0, 1.0));
        let on = mix(lamp, behind, eased((c[0].max(c[2]) / green.max(1.0) - 0.3) / 0.1));
        mix(on, to_bright, ((green - live[1]) / (bright[1] - live[1])).clamp(0.0, 1.0))
    }

    /// Whether the green `c` says that all is well, and is not a light: one of a health bar's shades, or a green
    /// with no more red than blue in it, as orders and ranges have (the light behind a glass is the yellower) that
    /// is none of what is on: further than `near` from its shades.
    fn says_well(&self, c: [f32; 3], near: f32) -> bool {
        let [r, g, b] = c;
        g > 60.0 && g > 1.05 * r.max(b) && (b >= r || self.health.iter().any(|line| off_line(c, *line) < 2.0)) && !self.on.iter().any(|line| off_line(c, *line) <= near)
    }

    /// Where the colour `c` (opaque) goes (`near`: as [`Grade::says_well`] has it).
    fn moved(&self, c: [f32; 3], near: f32) -> [f32; 3] {
        let pinned = self.pins.iter().map(|pin| distance(c, *pin)).fold(f32::MAX, f32::min);
        let keep = eased((PIN_FAR - pinned) / (PIN_FAR - PIN_NEAR));
        if keep >= 1.0 {
            return c;
        }
        mix(self.graded(c, near), c, keep)
    }

    /// Where the colour `c` goes by the anchors, and by the rules for greens, alone.
    fn graded(&self, c: [f32; 3], near: f32) -> [f32; 3] {
        let apart = |from: &[f32; 3]| (0..3).map(|i| (c[i] - from[i]).powi(2)).sum::<f32>();
        if apart(&self.letters.0) < 0.25 {
            return self.letters.1;
        }
        // (Of the lines the one it lies on: two meet in each shade of a name's letters.)
        let store = self.stores.iter().map(|[from, to]| (by_line(c, *from), to)).min_by(|((_, a), _), ((_, b), _)| a.total_cmp(b));
        if let Some(((along, off), to)) = store && off < 3.0 {
            return mix(to[0], to[1], along);
        }
        let mut sum = [0.0f32; 3];
        let mut weights = 0.0f32;
        let mut nearest = f32::MAX;
        for (from, to) in &self.anchors {
            let d2 = apart(from);
            if d2 < 0.25 {
                return *to;
            }
            nearest = nearest.min(d2);
            let w = 1.0 / d2;
            weights += w;
            for i in 0..3 {
                sum[i] += w * (to[i] - from[i]);
            }
        }
        let well = self.says_well(c, near);
        if !well && is_light(c) {
            return self.lit(c);
        }
        let reach = eased(1.0 - nearest.sqrt() / REACH);
        let by_anchors = [0, 1, 2].map(|i| (c[i] + reach * sum[i] / weights).clamp(0.0, 255.0));
        if !well {
            return by_anchors;
        }
        // (As far as the theme's green is from TA Reborn's, less where it is the darker or the less of a green.)
        let (good, to_good) = self.good;
        let share = c[1] / good[1];
        let green = eased((c[1] / c[0].max(c[2]) - 1.05) / 1.35);
        mix(by_anchors, [0, 1, 2].map(|i| (c[i] + share * (to_good[i] - good[i])).clamp(0.0, 255.0)), green)
    }

    /// Where the colour `c` goes (premultiplied, as egui keeps colours: its alpha kept).
    pub fn colour(&mut self, c: Color32) -> Color32 {
        self.of(c, false)
    }

    /// [`Grade::colour`], in the steelwork (`steel`) or outside it: all of its greens are lights.
    fn of(&mut self, c: Color32, steel: bool) -> Color32 {
        if let Some(to) = self.cache.get(&(c, steel)) {
            return *to;
        }
        // (A see-through colour is known the less exactly the less there is of it.)
        let near = |of: u8| if steel { f32::INFINITY } else { 1.5 * 255.0 / f32::from(of.max(1)) };
        let a = c.a();
        let most = c.r().max(c.g()).max(c.b());
        let to = if most > a {
            // (Light added to what is under it, more of it than it covers, a lamp's glow say: its colour
            // moved at its full strength, and as strong as it was. A green one is of what is on.)
            let full = rgb(c).map(|v| v * 255.0 / f32::from(most));
            let [r, g, b] = self.moved(full, f32::INFINITY).map(|v| (v * f32::from(most) / 255.0).round() as u8);
            Color32::from_rgba_premultiplied(r, g, b, a)
        } else if a == 0 {
            c
        } else {
            let unmultiplied = rgb(c).map(|v| (v * 255.0 / a as f32).min(255.0));
            let [r, g, b] = self.moved(unmultiplied, near(a)).map(|v| (v * a as f32 / 255.0).round().min(a as f32) as u8);
            Color32::from_rgba_premultiplied(r, g, b, a)
        };
        // (A frame's colours are few, those of the next the same: kept while they are few.)
        if self.cache.len() > 4096 {
            self.cache.clear();
        }
        self.cache.insert((c, steel), to);
        to
    }

    /// A frame's meshes in the theme's colours: those drawn in egui's own texture (shapes and
    /// text), and the steelwork's (`ta_ui::steel`, a texture of its own: its glass and its lights
    /// are coloured as shapes are, its steel white, or grey where it is dulled); not pictures,
    /// previews, portraits or the theme's own art (textures of their own).
    /// (A battle's frame has many: a run of vertices of one colour is worked out once.) `inked`: a texture of glyphs that
    /// are drawn as letters are, in an ink.
    pub fn apply(&mut self, prims: &mut [egui::ClippedPrimitive], inked: Option<egui::TextureId>) {
        for prim in prims {
            let egui::epaint::Primitive::Mesh(mesh) = &mut prim.primitive else { continue };
            let steel = ta_ui::steel::made_for(mesh).is_some();
            if !steel && mesh.texture_id != egui::TextureId::default() && Some(mesh.texture_id) != inked {
                continue;
            }
            let mut last: Option<(Color32, Color32)> = None;
            for v in &mut mesh.vertices {
                // (A theme's own colour.)
                if steel && v.uv == ta_ui::steel::OWN { continue; }
                let to = match last {
                    Some((from, to)) if from == v.color => to,
                    _ if steel && is_grey(v.color) => self.steeled(v.color),
                    _ if steel => self.of(v.color, true),
                    _ => self.colour(v.color),
                };
                last = Some((v.color, to));
                v.color = to;
            }
        }
    }

    /// The light `c` (white, or a grey) a piece of steel is seen in, in the theme's hue.
    fn steeled(&self, c: Color32) -> Color32 {
        let [r, g, b] = [0, 1, 2].map(|i| (f32::from(c.to_array()[i]) * self.steel[i]).round() as u8);
        Color32::from_rgba_premultiplied(r, g, b, c.a())
    }
}

// ---- The pictures ------------------------------------------------------------------------------

/// How long a picture is shown before the next comes in, and how long the next takes to come in
/// (seconds).
const PICTURE_SECONDS: f64 = 24.0;
const FADE_SECONDS: f64 = 2.5;
/// How much a picture grows while it is shown (with reduced motion: none).
const DRIFT: f32 = 0.06;
/// How long the title page's film takes to come in over the pictures, and to go.
const FILM_FADE: f32 = 0.6;

/// The theme's pictures behind the menus: one shown, growing slowly, the next fading in over it,
/// each decoded on a worker before its turn (two held at most).
pub struct Pictures {
    files: Vec<String>,
    vfs: Arc<ta_vfs::Vfs>,
    /// The picture shown, and when it came in.
    shown: usize,
    since: f64,
    held: HashMap<usize, Held>,
    decoding: Option<(usize, mpsc::Receiver<Option<ColorImage>>)>,
    /// The pictures that would not read: passed over.
    broken: std::collections::BTreeSet<usize>,
}

/// One of the pictures, there to be shown: as it is, or a film that plays while it is.
enum Held {
    Still(TextureHandle),
    Film(Film),
}

impl Pictures {
    /// The pictures `files` of the game's files `vfs`, the first chosen by `seed`.
    pub fn new(files: Vec<String>, vfs: Arc<ta_vfs::Vfs>, seed: u64) -> Pictures {
        let shown = if files.is_empty() { 0 } else { (seed % files.len() as u64) as usize };
        Pictures { files, vfs, shown, since: f64::NAN, held: HashMap::new(), decoding: None, broken: Default::default() }
    }

    /// The file of the picture shown now.
    pub fn shown_file(&self) -> Option<&str> {
        self.files.get(self.shown).map(String::as_str)
    }

    /// Decodes picture `index` on a worker, unless one is decoding or it is held.
    fn want(&mut self, index: usize) {
        if self.decoding.is_some() || self.held.contains_key(&index) || self.broken.contains(&index) {
            return;
        }
        let Some(path) = self.files.get(index).cloned() else { return };
        if film::is_film(&path) {
            self.held.insert(index, Held::Film(film_of(&path, &self.vfs)));
            return;
        }
        let vfs = self.vfs.clone();
        let (send, receive) = mpsc::channel();
        let started = std::thread::Builder::new().name("menu picture".into()).spawn(move || {
            let _ = send.send(decode_picture(&vfs, &path));
        });
        if started.is_ok() {
            self.decoding = Some((index, receive));
        }
    }

    /// Takes in a picture decoded.
    fn poll(&mut self, ctx: &egui::Context) {
        let Some((index, receive)) = &self.decoding else { return };
        match receive.try_recv() {
            Ok(image) => {
                let index = *index;
                self.decoding = None;
                match image {
                    Some(image) => {
                        self.held.insert(index, Held::Still(ctx.load_texture(format!("menu picture {index}"), image, TextureOptions::LINEAR)));
                    }
                    None => {
                        self.broken.insert(index);
                    }
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                let index = *index;
                self.decoding = None;
                self.broken.insert(index);
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
        }
    }

    /// Picture `index` as it is at `now`, where it is held: a film's is the one it has come to, or, held `still`, its first.
    /// (A film that does not read is known broken from here on.)
    fn at(&mut self, ctx: &egui::Context, index: usize, now: f64, still: Still) -> Option<TextureHandle> {
        let film = match self.held.get_mut(&index)? {
            Held::Still(texture) => return Some(texture.clone()),
            Held::Film(film) => film,
        };
        let shown = if still.film { film.still(ctx, still.captured) } else { film.at(ctx, now, still.captured) }.cloned();
        if film.broken() {
            self.held.remove(&index);
            self.broken.insert(index);
        }
        shown
    }

    /// Paints the pictures over `screen` with `painter` (the background's), at time `now`:
    /// whether one was painted (else what is behind shows).
    pub fn paint(&mut self, ctx: &egui::Context, painter: &egui::Painter, screen: Rect, now: f64, still: Still) -> bool {
        if self.files.is_empty() {
            return false;
        }
        self.poll(ctx);
        // (A picture that would not read passed over for the next; none that reads, none shown.)
        if !self.readable() {
            return false;
        }
        while self.broken.contains(&self.shown) {
            self.shown = (self.shown + 1) % self.files.len();
            self.since = f64::NAN;
        }
        self.want(self.shown);
        let Some(current) = self.at(ctx, self.shown, now, still) else { return false };
        if self.since.is_nan() {
            self.since = now;
        }
        let age = now - self.since;
        let mut next = (self.shown + 1) % self.files.len();
        while self.broken.contains(&next) && next != self.shown {
            next = (next + 1) % self.files.len();
        }
        // (The next decoded ahead of its turn.)
        if age > PICTURE_SECONDS - FADE_SECONDS - 6.0 {
            self.want(next);
        }
        let grown = |age: f64| if still.pictures { 1.0 } else { 1.0 + DRIFT * (age / PICTURE_SECONDS).clamp(0.0, 1.0) as f32 };
        behind_the_menus(painter, screen, &current, grown(age), 1.0);
        if age > PICTURE_SECONDS - FADE_SECONDS
            && let Some(incoming) = self.at(ctx, next, now, still)
        {
            let t = ((age - (PICTURE_SECONDS - FADE_SECONDS)) / FADE_SECONDS).clamp(0.0, 1.0) as f32;
            behind_the_menus(painter, screen, &incoming, 1.0, t);
            if t >= 1.0 {
                self.held.retain(|i, _| *i == next);
                self.shown = next;
                self.since = now;
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(if still.pictures { 250 } else { 33 }));
        true
    }

    /// Whether any of the pictures may yet read (none listed, or all broken: none).
    fn readable(&self) -> bool {
        self.broken.len() < self.files.len()
    }

    /// Lets the pictures held go (the menus left).
    pub fn let_go(&mut self) {
        self.held.clear();
        self.decoding = None;
        self.since = f64::NAN;
    }
}

/// How dark a picture behind the menus is made, from the top of the screen to its foot: at which share of the way down, by
/// how much. (The game's name and the player's stand at the top, the title's buttons along the foot.)
const SHADE: [(f32, f32); 4] = [(0.0, 0.42), (0.3, 0.14), (0.6, 0.18), (1.0, 0.72)];

/// A picture over `screen`, covering it (cut at its sides or top and bottom), `grown` from its size there, at `opacity`;
/// darkened a little ([`SHADE`]).
pub(crate) fn behind_the_menus(painter: &egui::Painter, screen: Rect, texture: &TextureHandle, grown: f32, opacity: f32) {
    let size = texture.size_vec2();
    let scale = (screen.width() / size.x).max(screen.height() / size.y) * grown;
    let rect = Rect::from_center_size(screen.center(), size * scale);
    let tint = Color32::from_white_alpha((opacity * 255.0) as u8);
    painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    let mut mesh = egui::Mesh::default();
    for (k, (down, dark)) in SHADE.into_iter().enumerate() {
        let (y, shade) = (screen.top() + screen.height() * down, Color32::from_black_alpha((dark * opacity * 255.0) as u8));
        mesh.colored_vertex(pos2(screen.left(), y), shade);
        mesh.colored_vertex(pos2(screen.right(), y), shade);
        if let Some(at) = (2 * k as u32).checked_sub(2) {
            mesh.add_triangle(at, at + 1, at + 2);
            mesh.add_triangle(at + 1, at + 2, at + 3);
        }
    }
    painter.add(mesh);
}

/// Whether the battle is drawn in the menus' theme's look: a menu theme in use (MENU THEME), on
/// the battlefield, with the modern HUD (the classic interface is TA's own, as it was).
pub fn battle_in_look(look: bool, playing: bool, classic: bool) -> bool {
    look && playing && !classic
}

/// A picture of the game's files decoded at once, of a film its first (on a worker, or for a loading screen, whose window
/// waits on nothing else): none where it does not read.
pub fn decode_picture(vfs: &ta_vfs::Vfs, path: &str) -> Option<ColorImage> {
    let bytes = vfs.read(path).map_err(|e| log::warn!("{path}: {e}")).ok()?;
    if film::is_film(path) {
        let first = film::first_picture(&bytes);
        if first.is_none() { log::warn!("{path}: no MPEG-1 video that reads"); }
        return first;
    }
    let image = ta_formats::dds::decode(&bytes, 0).map_err(|e| log::warn!("{path}: {e}")).ok()?;
    let pixels: Vec<u8> = image.rgba.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    Some(ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &pixels))
}

/// The film the game starts under, and comes back to its menus under, in a menu theme that has one: the title page's, which
/// goes on there ([`Look::go_on_with`]). The theme in use's (`look`), else that of the game's files (`vfs`); none where the title
/// page does not play it either (`still`: with reduced motion or reduced flashes).
pub fn film_to_start_under(look: Option<&Look>, vfs: &Arc<ta_vfs::Vfs>, still: bool) -> Option<Film> {
    if still { return None; }
    let path = match look {
        Some(look) => look.theme.film.clone(),
        None => MenuTheme::read(vfs)?.film,
    };
    path.filter(|path| vfs.exists(path)).map(|path| film_of(&path, vfs))
}

/// The film `path` of the game's files `vfs`, from its beginning.
fn film_of(path: &str, vfs: &Arc<ta_vfs::Vfs>) -> Film {
    let (vfs, file) = (vfs.clone(), path.to_string());
    Film::new(path, move || vfs.read(&file).map_err(|e| e.to_string()))
}

/// A loading screen in a menu theme's look: what it is drawn in, and the picture behind it.
pub struct LoadingLook {
    pub suit: Suit,
    pub picture: Option<ColorImage>,
}

/// The loading screen's look for a menu theme: the theme in use's (`look`, its picture shown
/// now, the menus' screen carried on), in the skin for the player of `side` where a battle loads; else, at
/// the game's start, the theme of the game's files (`vfs`) with the picture `seed` chooses. None without a theme.
pub fn loading_look(look: Option<&Look>, vfs: &ta_vfs::Vfs, side: Option<&str>, seed: u64) -> Option<LoadingLook> {
    let read;
    let (theme, file) = match look {
        Some(look) => (&look.theme, look.pictures.shown_file().map(str::to_owned)),
        None => {
            read = MenuTheme::read(vfs)?;
            let file = (!read.pictures.is_empty()).then(|| read.pictures[(seed % read.pictures.len() as u64) as usize].clone());
            (&read, file)
        }
    };
    let skin = side.and_then(|side| skin_of(theme, side)).map(|at| &theme.skins[at]);
    let (palette, steel) = skin.map_or((&theme.palette, &theme.steel), |skin| (&skin.palette, &skin.steel));
    // (Of a suit that has been worn, the make that was read for it.)
    let worn = look.and_then(|look| match side.and_then(|side| skin_of(theme, side)) {
        Some(at) => look.skins[at].as_ref(),
        None => Some(&look.own),
    });
    let (make, letters) = match worn {
        Some(suit) => (suit.dress.make.clone(), suit.dress.letters.clone()),
        None => (make_of(vfs, steel.as_deref()), look.map_or_else(|| letters_of(vfs, theme), |look| look.own.dress.letters.clone())),
    };
    // (Its panels' art is a context's own, and a loading screen has no panel.)
    let suit = Suit::new(palette, Dress { art: None, make, letters, light: Some(palette.accent), wall: None }, None);
    Some(LoadingLook { suit, picture: file.and_then(|f| decode_picture(vfs, &f)) })
}

/// The panel border's pieces of the theme as textures, decoded from the game's files.
pub fn panel_art(ctx: &egui::Context, vfs: &ta_vfs::Vfs, files: &[String; 9]) -> Option<ta_ui::panel::PanelArt> {
    let mut pieces = Vec::with_capacity(9);
    let mut middle = egui::Color32::TRANSPARENT;
    for (place, path) in PANEL_PLACES.iter().zip(files) {
        let bytes = vfs.read(path).map_err(|e| log::warn!("{path}: {e}")).ok()?;
        let image = ta_formats::dds::decode(&bytes, 0).map_err(|e| log::warn!("{path}: {e}")).ok()?;
        if *place == "middle" {
            middle = mean_colour(&image.rgba);
        }
        let pixels: Vec<u8> = image.rgba.iter().flatten().copied().collect();
        let colour = ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &pixels);
        pieces.push(ctx.load_texture(format!("menu panel {place}"), colour, TextureOptions::LINEAR));
    }
    Some(ta_ui::panel::PanelArt { pieces: pieces.try_into().ok()?, middle })
}

/// The mean of `texels`, their colours carried by their alphas (premultiplied): what they look
/// like from afar, laid over what is under them.
fn mean_colour(texels: &[[u8; 4]]) -> egui::Color32 {
    let n = texels.len().max(1) as u64;
    let mut sum = [0u64; 4];
    for t in texels {
        let a = t[3] as u64;
        for c in 0..3 {
            sum[c] += t[c] as u64 * a / 255;
        }
        sum[3] += a;
    }
    let [r, g, b, a] = sum.map(|s| (s / n) as u8);
    egui::Color32::from_rgba_premultiplied(r, g, b, a)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// As with reduced motion.
    const STILL: Still = Still { pictures: true, film: true, captured: false };
    /// As a capture has them: everything moves, and is waited for.
    const CAPTURED: Still = Still { pictures: false, film: false, captured: true };

    /// A film of our own: a light disc going round, 48 by 32, 25 pictures a second, 20 of them.
    pub(crate) const FILM: &[u8] = include_bytes!("../../../crates/ta_video/tests/data/disc.m1v");

    /// The picture and the table of a made-up make: TA Reborn's own parts at a pixel a point, and `more` lines.
    fn make_files(more: &str) -> (Vec<u8>, String) {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(560, 224, image::Rgba([200, 220, 240, 128])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        (png.into_inner(), format!("{}\n{more}\n", include_str!("../../../crates/ta_ui/steel/steel.txt").replace("scale 4", "scale 1")))
    }

    /// Such a make, up until it is dropped.
    pub(crate) struct Up;

    impl Up {
        pub(crate) fn new() -> Up {
            let (picture, table) = make_files("");
            ta_ui::steel::set_make(Some(Make::read(&picture, &table).unwrap()));
            Up
        }
    }

    impl Drop for Up {
        fn drop(&mut self) { ta_ui::steel::set_make(None); }
    }

    /// A made-up theme in the files of a mod of its own, gone with it: a film, a picture, which is its panels' art too,
    /// letters, two makes of the steelwork (its own, and one skin's, whose buttons have lights of their own) and pictures
    /// for the wall over a battle decided.
    struct Made {
        dir: std::path::PathBuf,
        vfs: Arc<ta_vfs::Vfs>,
    }

    /// Its list.
    const DRESSED: &str = r##"film = "menus/supcom/film.m1v"
pictures = ["menus/supcom/pictures/a.dds", "Menus\\SupCom\\Film.m1v"]
font = "menus/supcom/letters.ttf"
steel = "menus/supcom/steel/uef"
result = "menus/supcom/results/uef.dds"

[colours]
text = "#badbdb"
accent = "#9cc1ff"
panel = "#101820"
metal = "#8fd0ff"
energy = "#ffb020"

[panel]
top_left = "menus/supcom/pictures/a.dds"
top = "menus/supcom/pictures/a.dds"
top_right = "menus/supcom/pictures/a.dds"
left = "menus/supcom/pictures/a.dds"
middle = "menus/supcom/pictures/a.dds"
right = "menus/supcom/pictures/a.dds"
bottom_left = "menus/supcom/pictures/a.dds"
bottom = "menus/supcom/pictures/a.dds"
bottom_right = "menus/supcom/pictures/a.dds"

[[skin]]
sides = ["CORE", "Cybran"]
steel = "menus/supcom/steel/cybran"
result = "menus/supcom/results/cybran.dds"
[skin.colours]
text = "#e2b0a0"
accent = "#ff3018"
metal = "#ff9080"

[[skin]]
sides = ["AEON"]
result = "menus/supcom/results/none.dds"
[skin.colours]
accent = "#90e020"

[[skin]]
sides = ["SERAPHIM"]
"##;

    /// The accents in it: its own, that of the Core's skin, that of the Aeon's.
    const ACCENTS: [Color32; 3] = [Color32::from_rgb(0x9c, 0xc1, 0xff), Color32::from_rgb(0xff, 0x30, 0x18), Color32::from_rgb(0x90, 0xe0, 0x20)];

    fn plain_dds(width: u32, height: u32, bgra: [u8; 4]) -> Vec<u8> {
        let mut dds = ta_formats::dds::header(width, height, 1, None);
        (0..width * height).for_each(|_| dds.extend_from_slice(&bgra));
        dds
    }

    impl Made {
        fn new(name: &str) -> Made {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let dir = std::env::temp_dir().join(format!("ta-made-theme-{name}-{}-{nanos}", std::process::id()));
            let write = |path: &str, bytes: &[u8]| {
                let path = dir.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, bytes).unwrap();
            };
            write(THEME, DRESSED.as_bytes());
            write("menus/supcom/film.m1v", FILM);
            write("menus/supcom/pictures/a.dds", &plain_dds(8, 6, [30, 60, 90, 255]));
            write("menus/supcom/letters.ttf", ta_ui::theme::ui_face(ta_ui::theme::Weight::Regular));
            write("menus/supcom/results/uef.dds", &plain_dds(4, 2, [200, 100, 50, 255]));
            write("menus/supcom/results/cybran.dds", &plain_dds(6, 2, [20, 40, 200, 255]));
            let lights = "rest #201008 #100804\nhot #ffb0a0 #a04030\ndown #c06050 #602018\nchosen #802010 #401008\nfield #180c08 #0c0604\ndanger #c03020 #601008";
            for (faction, more) in [("uef", ""), ("cybran", lights)] {
                let (picture, table) = make_files(more);
                write(&format!("menus/supcom/steel/{faction}.png"), &picture);
                write(&format!("menus/supcom/steel/{faction}.txt"), table.as_bytes());
            }
            let mut vfs = ta_vfs::Vfs::new();
            vfs.mount_mod_dir(&dir, "theme").unwrap();
            Made { dir, vfs: Arc::new(vfs) }
        }

        fn look(&self, ctx: &egui::Context) -> Look {
            Look::new(ctx, &self.vfs, MenuTheme::read(&self.vfs).expect("its list"), 0)
        }
    }

    impl Drop for Made {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); }
    }

    /// Whether a texture has been written since this was last asked (or since the last frame, whose output has them): a film
    /// that plays writes each of its pictures into its own.
    pub(crate) fn written(ctx: &egui::Context) -> bool {
        let mut deltas = ctx.tex_manager().write().take_delta();
        let any = !deltas.set.is_empty();
        deltas.clear();
        any
    }

    /// What is asked again and again until there is something: what a worker makes.
    fn wait_for<T>(mut there: impl FnMut() -> Option<T>) -> T {
        let since = std::time::Instant::now();
        loop {
            if let Some(there) = there() { return there; }
            assert!(since.elapsed().as_secs() < 30, "it never comes");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// What a theme is dressed in is read: its film, letters, steelwork and the wall's picture, their paths as the game
    /// has them; and the skins, each by its sides' names, however written, what one says nothing of as the theme has it. An
    /// older import's list names none of it.
    #[test]
    fn a_themes_list_names_what_it_is_dressed_in() {
        let theme = MenuTheme::parse(DRESSED).unwrap();
        let named = |path: &Option<String>| path.clone().unwrap_or_default();
        assert_eq!([&theme.film, &theme.font, &theme.steel, &theme.result].map(named), ["menus/supcom/film.m1v", "menus/supcom/letters.ttf", "menus/supcom/steel/uef", "menus/supcom/results/uef.dds"]);
        assert_eq!(theme.pictures[1], "menus/supcom/film.m1v");
        let [core, aeon, plain] = &theme.skins[..] else { panic!("{} skins", theme.skins.len()) };
        assert_eq!((named(&core.steel), named(&core.result)), ("menus/supcom/steel/cybran".into(), "menus/supcom/results/cybran.dds".into()));
        assert_eq!((&aeon.steel, named(&aeon.result)), (&theme.steel, "menus/supcom/results/none.dds".into()));
        assert_eq!((&plain.steel, &plain.result, &plain.palette), (&theme.steel, &theme.result, &theme.palette));
        assert_eq!([theme.palette.accent, core.palette.accent, aeon.palette.accent], ACCENTS);
        assert_eq!((core.palette.text, aeon.palette.text), (Color32::from_rgb(0xe2, 0xb0, 0xa0), theme.palette.text));
        assert!([core, aeon].iter().all(|skin| skin.palette.panel == theme.palette.panel && skin.palette.energy_bar == theme.palette.energy_bar));
        assert_eq!(["CORE", "core", "CYBRAN", "Aeon", "ARM", ""].map(|side| skin_of(&theme, side)), [Some(0), Some(0), Some(0), Some(1), None, None]);
        let older = MenuTheme::parse(LIST).unwrap();
        assert!(older.film.is_none() && older.font.is_none() && older.steel.is_none() && older.result.is_none() && older.skins.is_empty());
    }

    /// Each side fights in its own skin, everything else in the theme's: the colours, the steelwork, the light on the sand
    /// table; the letters are the theme's in all of them. Each is made ready once.
    #[test]
    fn each_side_fights_in_its_own_skin() {
        let (made, ctx) = (Made::new("skins"), egui::Context::default());
        let mut look = made.look(&ctx);
        let letters = look.suit(None).dress.letters.clone().expect("letters");
        for (side, accent) in [(None, ACCENTS[0]), (Some("ARM"), ACCENTS[0]), (Some("CORE"), ACCENTS[1]), (Some("cybran"), ACCENTS[1]), (Some("AEON"), ACCENTS[2])] {
            let suit = look.suit(side);
            assert_eq!((suit.grade.colour(Palette::REBORN.accent), suit.dress.light), (accent, Some(accent)), "{side:?}");
            assert!(suit.dress.make.is_some() && suit.dress.art.is_none() && suit.dress.letters.as_ref().is_some_and(|own| Arc::ptr_eq(own, &letters)), "{side:?}");
        }
        let mut worn = |side: &str| std::ptr::from_ref(look.suit(Some(side)));
        assert!(worn("CORE") == worn("CYBRAN") && worn("CORE") != worn("AEON"));
        // Steelwork that does not read: TA Reborn's, in the theme's colours all the same, its panels in the theme's art.
        std::fs::write(made.dir.join("menus/supcom/steel/uef.txt"), "scale 1\n").unwrap();
        let mut look = made.look(&ctx);
        assert!(look.suit(None).dress.make.is_none() && look.suit(Some("CORE")).dress.make.is_some());
        assert!(look.suit(None).dress.art.is_some() && look.suit(Some("CORE")).dress.art.is_none());
        assert_eq!(look.suit(None).grade.colour(Palette::REBORN.accent), ACCENTS[0]);
    }

    /// What is put on for what is drawn in a look is taken off after it; only the letters stay the context's, until it is
    /// dressed otherwise.
    #[test]
    fn what_is_put_on_is_taken_off() {
        let (made, ctx) = (Made::new("dress"), egui::Context::default());
        crate::theme::install_compact(&ctx);
        let title = || {
            let mut wide = 0.0;
            ctx.run_ui(Default::default(), |ui| wide = ui.painter().layout_no_wrap("SKIRMISH".to_owned(), ta_ui::theme::display(30.0), Color32::WHITE).size().x).drop_without_applying_deltas();
            wide
        };
        let ours = title();
        let dress = made.look(&ctx).suit(Some("CORE")).dress.clone();
        assert!(!ta_ui::steel::is_themed());
        dress.put_on(&ctx);
        assert!(ta_ui::steel::is_themed() && ta_ui::steel::behind().is_some(), "the Core's, whose buttons have lights of their own");
        let theirs = title();
        Dress::take_off();
        assert!(!ta_ui::steel::is_themed() && ta_ui::steel::behind().is_none());
        assert!((theirs - ours).abs() > 1.0 && title() == theirs, "{theirs}, not {ours}");
        let dark = ta_render::sand_table::Tone::default();
        assert_ne!(crate::sand_table::light(&ctx), dark, "the light on the table is the Core's");
        Dress::default().put_on(&ctx);
        assert!(!ta_ui::steel::is_themed() && title() == ours && crate::sand_table::light(&ctx) == dark);
        Dress::take_off();
    }

    /// The pictures of a dress, in the wall over a battle decided and round the panels, are the window's they were made in:
    /// they are taken off with it, and the other window wears the rest of it without them.
    #[test]
    fn a_dresses_pictures_stay_in_their_window() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        let [hung, border] = ["hung", "border"].map(|name| ctx.load_texture(name, ColorImage::filled([4, 2], Color32::WHITE), TextureOptions::LINEAR));
        let (picture, table) = make_files("wall #203040 #101820 #40608040 32");
        let make = Make::read(&picture, &table).unwrap();
        let art = ta_ui::panel::PanelArt { pieces: std::array::from_fn(|_| border.clone()), middle: Color32::BLACK };
        let dress = Dress { art: Some(art), make: Some(make.clone()), letters: None, light: Some(ACCENTS[0]), wall: Some(hung.clone()) };
        // Whether the picture in the wall and the art round a panel are drawn. (An area is laid out unseen first.)
        let drawn = || {
            let mut there = [false; 2];
            for _ in 0..2 {
                let output = ctx.run_ui(Default::default(), |ui| {
                    let screen = ui.max_rect();
                    ta_ui::title::wall(ui.painter(), screen, 0.0);
                    ta_ui::panel::strip_in(ui.ctx(), "a strip", screen, screen.center().x, |ui| ui.label("Words"));
                });
                let prims = ctx.tessellate(output.shapes.clone(), 1.0);
                there = [&hung, &border].map(|of| prims.iter().any(|p| matches!(&p.primitive, egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == of.id())));
                output.drop_without_applying_deltas();
            }
            there
        };
        dress.clone().put_on(&ctx);
        assert_eq!(drawn(), [true, true]);
        Dress::take_off();
        // (Another make's wall after it, with nothing said of a picture.)
        ta_ui::steel::set_make(Some(make));
        assert_eq!(drawn(), [false, false]);
        dress.abroad().put_on(&ctx);
        assert!(drawn() == [false, false] && ta_ui::steel::is_themed());
        assert_ne!(crate::sand_table::light(&ctx), ta_render::sand_table::Tone::default());
        Dress::take_off();
    }

    /// Colours of a make's own are left as they are, the rest of its steelwork graded as ever, but for its steel, which is drawn as
    /// it was made; a texture of glyphs in an ink goes with the letters, no other picture does.
    #[test]
    fn a_makes_own_colours_and_other_pictures_stay() {
        let theme = MenuTheme::parse(DRESSED).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let _up = Up::new();
        let own = Color32::from_rgb(1, 200, 3);
        let output = ctx.run_ui(Default::default(), |ui| {
            let rect = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(300.0, 200.0));
            let mut works = ta_ui::steel::Works::new(ui.ctx(), 1.0);
            works.fill(rect, Palette::REBORN.panel);
            works.own(true).fill(rect, own);
            works.own(false).frame(rect);
            ui.painter().add(works.done());
        });
        let mut prims = ctx.tessellate(output.shapes.clone(), 1.0);
        output.drop_without_applying_deltas();
        let ink = Palette::REBORN.accent;
        for texture in [7, 9] {
            let mut picture = egui::Mesh::with_texture(egui::TextureId::User(texture));
            picture.vertices.push(egui::epaint::Vertex { pos: egui::Pos2::ZERO, uv: egui::Pos2::ZERO, color: ink });
            prims.push(egui::ClippedPrimitive { clip_rect: egui::Rect::EVERYTHING, primitive: egui::epaint::Primitive::Mesh(picture) });
        }
        let colours = |prims: &[egui::ClippedPrimitive]| -> Vec<Vec<Color32>> {
            prims.iter().filter_map(|p| match &p.primitive { egui::epaint::Primitive::Mesh(m) => Some(m.vertices.iter().map(|v| v.color).collect()), _ => None }).collect()
        };
        let before = colours(&prims);
        Grade::of_look(&theme.palette, true).apply(&mut prims, Some(egui::TextureId::User(9)));
        let after = colours(&prims);
        let count = |of: &[Vec<Color32>], colour: Color32| of.iter().flatten().filter(|c| **c == colour).count();
        assert!(count(&before, own) >= 4 && count(&after, own) == count(&before, own), "the make's own");
        assert!(count(&before, Palette::REBORN.panel) >= 4 && count(&after, Palette::REBORN.panel) == 0 && count(&after, theme.palette.panel) >= 4);
        assert!(count(&before, Color32::WHITE) >= 32 && count(&after, Color32::WHITE) == count(&before, Color32::WHITE), "its steel as it was made");
        let [.., picture, glyphs] = &after[..] else { panic!("no pictures") };
        assert_eq!((picture[0], glyphs[0]), (ink, theme.palette.accent));
    }

    /// METAL's and ENERGY's bars and names run through the shades of the theme's own metal and energy, in each of its
    /// skins, and not towards the colours of what is beside them.
    #[test]
    fn the_stores_run_through_the_themes_own_shades() {
        let theme = MenuTheme::parse(DRESSED).unwrap();
        let near = |a: Color32, b: Color32, by: u8| a.to_array().iter().zip(b.to_array()).all(|(a, b)| a.abs_diff(b) <= by);
        let reborn = Palette::REBORN;
        for palette in [&theme.palette, &theme.skins[0].palette, &theme.skins[1].palette] {
            let mut grade = Grade::of_look(palette, true);
            for (was, is, letters) in [(reborn.metal_bar, palette.metal_bar, ta_ui::metal::METAL_LETTERS), (reborn.energy_bar, palette.energy_bar, ta_ui::metal::ENERGY_LETTERS)] {
                assert!(was != is);
                assert_eq!(grade.colour(was), is);
                for (to, much) in [(Color32::BLACK, 0.12), (Color32::BLACK, 0.45), (Color32::WHITE, 0.32)] {
                    let (from, to) = (was.lerp_to_gamma(to, much), is.lerp_to_gamma(to, much));
                    assert!(near(grade.colour(from), to, 4), "{from:?} goes to {:?}, not {to:?}", grade.colour(from));
                }
                for two in letters.windows(2) {
                    for k in 0..=4 {
                        let shade = two[0].1.lerp_to_gamma(two[1].1, k as f32 / 4.0);
                        let ends = [two[0].1, two[1].1].map(|c| ta_ui::theme::retinted(c, was, is));
                        let to = ends[0].lerp_to_gamma(ends[1], k as f32 / 4.0);
                        assert!(near(grade.colour(shade), to, 8), "{shade:?} goes to {:?}, not {to:?}", grade.colour(shade));
                    }
                }
            }
        }
    }

    /// A battle loads in the skin of its player's side, the rest in the theme's own; at the game's start as well as in a
    /// theme in use, whose steelwork is handed on once that skin has been worn; a film's picture is its first.
    #[test]
    fn a_battle_loads_in_its_players_skin() {
        let (made, ctx) = (Made::new("loads"), egui::Context::default());
        let mut look = made.look(&ctx);
        for round in 0..2 {
            for used in [None, Some(&look)] {
                for (side, accent) in [(None, ACCENTS[0]), (Some("ARM"), ACCENTS[0]), (Some("CORE"), ACCENTS[1]), (Some("AEON"), ACCENTS[2])] {
                    let mut loading = loading_look(used, &made.vfs, side, 0).expect("a look");
                    assert_eq!((loading.suit.grade.colour(Palette::REBORN.accent), loading.suit.dress.light), (accent, Some(accent)), "{side:?}");
                    assert!(loading.suit.dress.letters.is_some() && loading.suit.dress.art.is_none());
                    assert_eq!(loading.picture.expect("a picture").size, [8, 6]);
                    ta_ui::steel::set_make(loading.suit.dress.make);
                    let (themed, lights) = (ta_ui::steel::is_themed(), ta_ui::steel::behind().is_some());
                    ta_ui::steel::set_make(None);
                    assert_eq!((themed, lights), (true, side == Some("CORE")), "{side:?}, round {round}");
                }
            }
            look.suit(Some("CORE"));
        }
        assert_eq!(loading_look(None, &made.vfs, None, 1).and_then(|look| look.picture).expect("the film's").size, [48, 32]);
    }

    /// What a look paints at `time`: whether anything, and each picture of it with how much of it is seen.
    fn painted(ctx: &egui::Context, look: &mut Look, time: f64, title: bool, still: Still) -> (bool, Vec<(egui::TextureId, u8)>) {
        let input = egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
        let mut any = false;
        let output = ctx.run_ui(input, |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            any = look.paint(&painter, ui.ctx().content_rect(), title, still);
        });
        let seen = output.shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => Some((mesh.texture_id, mesh.vertices[0].color.a())),
            _ => None,
        }).collect();
        output.drop_without_applying_deltas();
        (any, seen)
    }

    /// The film plays behind the title page, coming in over the pictures and hiding them once it is there; behind the
    /// other pages those stand, and it goes as it came. With reduced motion there is none of it.
    #[test]
    fn a_film_plays_behind_the_title_page() {
        let (made, ctx) = (Made::new("film"), egui::Context::default());
        let mut look = made.look(&ctx);
        let mut time = 0.0;
        // (Its picture first, which a worker decodes.)
        wait_for(|| { time += 0.01; let (any, seen) = painted(&ctx, &mut look, time, false, CAPTURED); any.then_some(seen) });
        assert!(look.film.is_none(), "nothing of it is read before there is a title page");
        let mut frames = |look: &mut Look, title: bool, still: Still, count: usize| -> Vec<Vec<(egui::TextureId, u8)>> {
            (0..count).map(|_| { time += 1.0 / 30.0; let (any, seen) = painted(&ctx, look, time, title, still); assert!(any); seen }).collect()
        };
        let coming = frames(&mut look, true, CAPTURED, 40);
        let film = look.film.as_ref().and_then(Film::picture).expect("the film").id();
        let much = |seen: &[(egui::TextureId, u8)]| seen.iter().find(|(of, _)| *of == film).map_or(0, |(_, much)| *much);
        let share: Vec<u8> = coming.iter().map(|seen| much(seen)).collect();
        assert!(share.windows(2).all(|two| two[1] >= two[0]) && share[2] < 128 && share[10] > 40 && share[39] == 255, "it comes in within {FILM_FADE} s: {share:?}");
        assert!(coming[5].len() == 2 && coming[39].len() == 1, "over the pictures, which it hides once it is there");
        let going = frames(&mut look, false, CAPTURED, 30);
        assert!(much(&going[3]) > 0 && much(&going[29]) == 0 && going[29].len() == 1 && going[29][0].1 == 255, "{going:?}");
        // At rest meanwhile, it goes on from the picture it stood at, not from where it would be by now.
        let mut goes_on = |look: &mut Look, after: f64| {
            time += after;
            let mut another = false;
            ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
                written(ui.ctx());
                look.paint(&ui.ctx().layer_painter(egui::LayerId::background()), ui.ctx().content_rect(), true, CAPTURED);
                another = written(ui.ctx());
            }).drop_without_applying_deltas();
            another
        };
        assert!(!goes_on(&mut look, 5.0) && goes_on(&mut look, 0.05));
        let mut frames = |look: &mut Look, count: usize| (0..count).map(|_| { time += 1.0 / 30.0; painted(&ctx, look, time, true, STILL).1 }).collect::<Vec<_>>();
        assert!(frames(&mut look, 30)[29].iter().all(|(of, _)| *of != film), "none with reduced motion");
        look.let_go();
        assert!(look.film.is_none() && look.pictures.held.is_empty());
    }

    /// The film the game started under goes on behind the title page, there from the first frame of it.
    #[test]
    fn the_film_the_game_started_under_goes_on() {
        let (made, ctx) = (Made::new("goes-on"), egui::Context::default());
        let mut film = film_to_start_under(None, &made.vfs, false).expect("its film");
        ctx.run_ui(Default::default(), |ui| { assert!(film.at(ui.ctx(), 0.0, true).is_some()); }).drop_without_applying_deltas();
        let mut look = made.look(&ctx);
        look.go_on_with(film.carried());
        let (any, seen) = painted(&ctx, &mut look, 1.0, true, CAPTURED);
        assert!(any && matches!(seen[..], [(_, 255)]), "{seen:?}");
        // On the way back from a battle too, where another page than the title's was the last before it, without the film.
        let mut time = 2.0;
        wait_for(|| { time += 0.1; let (_, seen) = painted(&ctx, &mut look, time, false, CAPTURED); (seen.len() == 1 && look.film.as_ref().and_then(Film::picture).is_none_or(|film| film.id() != seen[0].0)).then_some(()) });
        look.let_go();
        let mut film = film_to_start_under(Some(&look), &made.vfs, false).expect("its film");
        ctx.run_ui(Default::default(), |ui| { assert!(film.at(ui.ctx(), 0.0, true).is_some()); }).drop_without_applying_deltas();
        look.go_on_with(film.carried());
        let (any, seen) = painted(&ctx, &mut look, time + 5.0, true, CAPTURED);
        assert!(any && matches!(seen[..], [(_, 255)]), "{seen:?}");
        // Which film that is: the theme's in use, or that of the game's files; none where the title page plays none.
        assert!(film_to_start_under(Some(&look), &made.vfs, false).is_some() && film_to_start_under(Some(&look), &made.vfs, true).is_none());
        look.theme.film = None;
        assert!(film_to_start_under(Some(&look), &made.vfs, false).is_none());
        look.theme.film = Some("menus/supcom/gone.m1v".into());
        assert!(film_to_start_under(Some(&look), &made.vfs, false).is_none());
        assert!(film_to_start_under(None, &Arc::new(ta_vfs::Vfs::new()), false).is_none());
    }

    /// A picture grows slowly while it is shown; with reduced motion it stands as it is.
    #[test]
    fn a_picture_grows_but_not_with_reduced_motion() {
        let (made, ctx) = (Made::new("grows"), egui::Context::default());
        let mut look = made.look(&ctx);
        // (Where its first corner is, and what of the picture is there.)
        let mut corner = |time: f64, still: Still| {
            let output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
                look.paint(&ui.ctx().layer_painter(egui::LayerId::background()), ui.ctx().content_rect(), false, still);
            });
            let first = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => Some((mesh.vertices[0].pos, mesh.vertices[0].uv)),
                _ => None,
            });
            output.drop_without_applying_deltas();
            first
        };
        let first = wait_for(|| corner(1.0, CAPTURED));
        let on = corner(9.0, CAPTURED).expect("the same picture");
        assert!(on != first && corner(17.0, CAPTURED).is_some_and(|later| later != on));
        assert!(corner(18.0, STILL) == Some(first) && corner(22.0, STILL) == Some(first));
    }

    /// A film among the pictures plays while it is shown, stands at its first picture with reduced motion, and is passed over
    /// where it does not read.
    #[test]
    fn a_film_among_the_pictures_plays() {
        let made = Made::new("among");
        std::fs::write(made.dir.join("menus/supcom/broken.m1v"), b"no film").unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&made.dir, "theme").unwrap();
        let mut pictures = Pictures::new(vec!["menus/supcom/broken.m1v".into(), "menus/supcom/film.m1v".into()], Arc::new(vfs), 0);
        let ctx = egui::Context::default();
        // (Whether one was painted, how large the film's is, and whether it is another than the frame before.)
        let mut frame = |now: f64, still: Still| {
            let (mut any, mut shown) = (false, None);
            ctx.run_ui(Default::default(), |ui| {
                written(ui.ctx());
                let painter = ui.ctx().layer_painter(egui::LayerId::background());
                any = pictures.paint(ui.ctx(), &painter, ui.ctx().content_rect(), now, still);
                if let Some(Held::Film(film)) = pictures.held.get(&1) { shown = film.picture().map(|picture| (picture.size(), written(ui.ctx()))); }
            }).drop_without_applying_deltas();
            any.then_some(shown)
        };
        let mut now = 0.0;
        assert_eq!(wait_for(|| { now += 0.04; frame(now, CAPTURED) }), Some(([48, 32], true)));
        for (later, still, another) in [(0.2, CAPTURED, true), (0.4, STILL, false), (0.6, STILL, false), (0.8, CAPTURED, false), (1.0, CAPTURED, true)] {
            assert_eq!(frame(now + later, still), Some(Some(([48, 32], another))), "{later} s later");
        }
        assert!(pictures.broken.contains(&0) && pictures.shown == 1);
    }

    /// The picture for the wall over a battle decided is read once there is such a wall, that of the side's own skin; one
    /// that is not there leaves the wall bare.
    #[test]
    fn a_picture_hangs_over_a_battle_decided() {
        let (made, ctx) = (Made::new("result"), egui::Context::default());
        let mut look = made.look(&ctx);
        for (side, size) in [("ARM", Some([4, 2])), ("CORE", Some([6, 2])), ("AEON", None)] {
            let suit = look.suit(Some(side));
            assert!(suit.dress.wall.is_none() && matches!(suit.result, Hung::Kept(Some(_))), "{side}: not before");
            wait_for(|| { suit.hang_the_result(&ctx, &made.vfs); matches!(suit.result, Hung::Done).then_some(()) });
            assert_eq!(suit.dress.wall.as_ref().map(TextureHandle::size), size, "{side}");
        }
    }

    /// The battle takes the look on the battlefield with the modern HUD; never with the classic
    /// interface (TA's own), off the battlefield, or without a theme in use.
    #[test]
    fn the_battle_takes_the_look_with_the_modern_hud() {
        assert!(battle_in_look(true, true, false));
        assert!(!battle_in_look(true, true, true), "the classic interface is TA's own");
        assert!(!battle_in_look(true, false, false), "off the battlefield, the menus' own rule");
        assert!(!battle_in_look(false, true, false), "no theme in use");
    }

    /// A loading screen's look from the game's files (at the game's start): the theme's colours
    /// and the picture the seed chooses, decoded at once; a picture that does not read, none of
    /// it; without a theme, no look.
    #[test]
    fn a_loading_screen_takes_the_themes_colours_and_a_picture() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("ta-loading-look-{}-{nanos}", std::process::id()));
        let pictures = dir.join("menus/supcom/pictures");
        std::fs::create_dir_all(&pictures).unwrap();
        let mut dds = ta_formats::dds::header(4, 2, 1, None);
        for _ in 0..8 {
            dds.extend_from_slice(&[20, 40, 200, 255]);
        }
        std::fs::write(pictures.join("a.dds"), dds).unwrap();
        std::fs::write(pictures.join("broken.dds"), b"not a picture").unwrap();
        let theme = |picture: &str| format!("pictures = [\"menus/supcom/pictures/{picture}\"]\n\n[colours]\ntext = \"#badbdb\"\n");
        std::fs::write(dir.join(THEME), theme("a.dds")).unwrap();
        let mount = || {
            let mut vfs = ta_vfs::Vfs::new();
            vfs.mount_mod_dir(&dir, "menus").unwrap();
            vfs
        };
        let mut look = loading_look(None, &mount(), None, 7).expect("a theme");
        assert_eq!(look.suit.grade.colour(Palette::REBORN.text), Color32::from_rgb(0xba, 0xdb, 0xdb));
        let picture = look.picture.expect("its picture");
        assert_eq!((picture.size, picture.pixels[0]), ([4, 2], Color32::from_rgb(200, 40, 20)));
        std::fs::write(dir.join(THEME), theme("broken.dds")).unwrap();
        assert!(loading_look(None, &mount(), None, 7).is_some_and(|look| look.picture.is_none()), "its colours, without the picture");
        assert!(loading_look(None, &ta_vfs::Vfs::new(), None, 7).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A panel's middle as it looks from afar: its texels' mean, their colours carried by their
    /// alphas (what a list over the panel fades into).
    #[test]
    fn a_pictures_mean_is_carried_by_its_alpha() {
        let mean = mean_colour(&[[255, 0, 0, 255], [0, 0, 255, 0]]);
        assert_eq!(mean, egui::Color32::from_rgba_premultiplied(127, 0, 0, 127));
        assert_eq!(mean_colour(&[]), egui::Color32::TRANSPARENT);
    }

    /// A theme's list as the launcher writes it (`ta_supcom::menus::theme`).
    const LIST: &str = r##"# Supreme Commander: Forged Alliance's look for TA Reborn's menus
pictures = ["menus/supcom/pictures/space_1.dds", "menus/supcom/pictures/factions.dds"]
music = "music/supcom-menus/menu.flac"

[colours]
text = "#badbdb"
text_bright = "#ffffff"
button_text = "#badbdb"
dim = "#6fafaf"
accent = "#9cc1bf"
panel = "#313e47"
line = "#47555a"
good = "#69ab4d"
info = "#7fa8a4"

[panel]
top_left = "menus/supcom/panel/top_left.dds"
top = "menus/supcom/panel/top.dds"
top_right = "menus/supcom/panel/top_right.dds"
left = "menus/supcom/panel/left.dds"
middle = "menus/supcom/panel/middle.dds"
right = "menus/supcom/panel/right.dds"
bottom_left = "menus/supcom/panel/bottom_left.dds"
bottom = "menus/supcom/panel/bottom.dds"
bottom_right = "menus/supcom/panel/bottom_right.dds"

[sounds]
BIGBUTTON = "sounds/supcom-menus/ui_menu_mousedown.wav"
PREVIOUS = "sounds/supcom-menus/ui_back_mousedown.wav"
"##;

    /// The list read: its pictures, music, sounds, the panel's nine pieces in their order, and the
    /// palette made of its colours; without all nine pieces, no panel art.
    #[test]
    fn a_themes_list_is_read() {
        let theme = MenuTheme::parse(LIST).unwrap();
        assert_eq!(theme.pictures, ["menus/supcom/pictures/space_1.dds", "menus/supcom/pictures/factions.dds"]);
        assert_eq!(theme.music.as_deref(), Some("music/supcom-menus/menu.flac"));
        assert_eq!(theme.sounds.get("PREVIOUS").map(String::as_str), Some("sounds/supcom-menus/ui_back_mousedown.wav"));
        assert_eq!(theme.panel.as_ref().map(|p| p[8].as_str()), Some("menus/supcom/panel/bottom_right.dds"));
        assert_eq!(theme.palette.text, Color32::from_rgb(0xba, 0xdb, 0xdb));
        assert_eq!(theme.palette.panel, Color32::from_rgb(0x31, 0x3e, 0x47));
        assert_ne!(theme.palette.bg, Palette::REBORN.bg, "the shades made from the theme's");
        let without = LIST.replace("middle = \"menus/supcom/panel/middle.dds\"\n", "");
        assert!(MenuTheme::parse(&without).unwrap().panel.is_none());
        assert!(MenuTheme::parse("pictures = 3").is_none());
    }

    /// The pictures behind the menus: one that does not read is passed over (not decoded again
    /// frame after frame), the next shown once decoded; let go of, none held.
    #[test]
    fn a_picture_that_does_not_read_is_passed_over() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("ta-menu-pictures-{}-{nanos}", std::process::id()));
        let pictures = dir.join("menus/supcom/pictures");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::write(pictures.join("broken.dds"), b"not a picture").unwrap();
        let mut good = ta_formats::dds::header(8, 6, 1, None);
        for _ in 0..8 * 6 {
            good.extend_from_slice(&[30, 60, 90, 255]);
        }
        std::fs::write(pictures.join("good.dds"), good).unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "theme").unwrap();
        let files = vec!["menus/supcom/pictures/broken.dds".to_string(), "menus/supcom/pictures/good.dds".to_string()];
        let mut shown = Pictures::new(files, Arc::new(vfs), 0);
        let ctx = egui::Context::default();
        let mut painted = false;
        for frame in 0..400 {
            ctx.run_ui(Default::default(), |ui| {
                let painter = ui.ctx().layer_painter(egui::LayerId::background());
                painted = shown.paint(ui.ctx(), &painter, ui.ctx().content_rect(), frame as f64 / 30.0, STILL);
            }).drop_without_applying_deltas();
            if painted {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(painted, "the good picture shown");
        assert!(shown.broken.contains(&0) && shown.shown == 1, "the broken one passed over");
        assert!(shown.decoding.is_none(), "nothing decoding again");
        shown.let_go();
        assert!(shown.held.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A theme whose only picture does not read: none shown, and the menus not frozen looking
    /// for one (the battlefield behind them again).
    #[test]
    fn a_theme_whose_pictures_all_fail_shows_none() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("ta-menu-broken-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(dir.join("menus/supcom/pictures")).unwrap();
        std::fs::write(dir.join("menus/supcom/pictures/broken.dds"), b"not a picture").unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "theme").unwrap();
        let mut shown = Pictures::new(vec!["menus/supcom/pictures/broken.dds".to_string()], Arc::new(vfs), 0);
        assert!(shown.readable(), "not known broken before it is tried");
        let ctx = egui::Context::default();
        for frame in 0..400 {
            let mut painted = true;
            ctx.run_ui(Default::default(), |ui| {
                let painter = ui.ctx().layer_painter(egui::LayerId::background());
                painted = shown.paint(ui.ctx(), &painter, ui.ctx().content_rect(), frame as f64 / 30.0, STILL);
            }).drop_without_applying_deltas();
            assert!(!painted);
            if !shown.readable() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!shown.readable(), "known broken");
        // (And again, now that it is known: nothing to show, at once.)
        ctx.run_ui(Default::default(), |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            assert!(!shown.paint(ui.ctx(), &painter, ui.ctx().content_rect(), 20.0, STILL));
        }).drop_without_applying_deltas();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// TA Reborn's colours go onto the theme's exactly; the players' colours, black and white
    /// stay; a colour between two of TA Reborn's goes between theirs; a colour far from every
    /// anchor stays; alpha is kept.
    #[test]
    fn the_grade_moves_reborns_colours_onto_the_themes() {
        let theme = MenuTheme::parse(LIST).unwrap();
        let mut grade = Grade::new(&theme.palette);
        let reborn = Palette::REBORN;
        assert_eq!(grade.colour(reborn.accent), theme.palette.accent);
        assert_eq!(grade.colour(reborn.text), theme.palette.text);
        assert_eq!(grade.colour(reborn.panel), theme.palette.panel);
        for [r, g, b] in crate::palette::TEAM_COLORS {
            assert_eq!(grade.colour(Color32::from_rgb(r, g, b)), Color32::from_rgb(r, g, b), "a player's colour stays");
        }
        // (And see-through, as a player's colour is drawn faded; yet the hover colour beside the
        // players' dark grey moves as the rest of the interface.)
        let faded = Color32::from_rgb(210, 40, 30).gamma_multiply(0.5);
        assert_eq!(grade.colour(faded), faded);
        assert_eq!(grade.colour(reborn.panel_hi), theme.palette.panel_hi);
        assert_eq!(grade.colour(Color32::BLACK), Color32::BLACK);
        assert_eq!(grade.colour(Color32::WHITE), Color32::WHITE);
        // (Half way from TA Reborn's text to its accent: near half way between the theme's.)
        let between = grade.colour(reborn.text.lerp_to_gamma(reborn.accent, 0.5));
        let mid = theme.palette.text.lerp_to_gamma(theme.palette.accent, 0.5);
        let off = (0..3).map(|i| (between.to_array()[i] as i32 - mid.to_array()[i] as i32).abs()).max().unwrap();
        assert!(off < 24, "{between:?} near {mid:?}");
        // (A saturated magenta, far from every anchor, stays.)
        let magenta = Color32::from_rgb(255, 0, 255);
        assert_eq!(grade.colour(magenta), magenta);
        // (A colour half see-through: moved as it is unmultiplied, its alpha kept.)
        let half = reborn.accent.gamma_multiply(0.5);
        let faded = grade.colour(half);
        assert_eq!(faded.a(), half.a());
        let expect = theme.palette.accent.gamma_multiply(0.5);
        let off = (0..3).map(|i| (faded.to_array()[i] as i32 - expect.to_array()[i] as i32).abs()).max().unwrap();
        assert!(off <= 2, "{faded:?} near {expect:?}");
    }

    /// The steelwork, in a texture of its own, goes with the rest: a panel's glass and what is lit in
    /// it onto the theme's, its steel no brighter and in the theme's lines' hue; and a picture's mesh
    /// stays as it is.
    #[test]
    fn the_steelwork_is_graded_too() {
        use ta_ui::steel::{Lamp, Works};
        let mut theme = MenuTheme::parse(LIST).unwrap();
        // (Lines of a hue nobody could take for TA Reborn's steel's.)
        theme.palette.line_hi = Color32::from_rgb(150, 90, 40);
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let output = ctx.run_ui(Default::default(), |ui| {
            let rect = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(300.0, 200.0));
            let mut works = Works::new(ui.ctx(), 1.0);
            works.fill(rect.shrink(12.0), Palette::REBORN.panel);
            works.frame(rect);
            works.one_lamp(egui::Rect::from_min_size(rect.center(), egui::vec2(20.0, 8.0)), 1.0, Lamp::Green);
            ui.painter().add(works.done());
        });
        let mut prims = ctx.tessellate(output.shapes.clone(), 1.0);
        output.drop_without_applying_deltas();
        let mut picture = egui::Mesh::with_texture(egui::TextureId::User(7));
        picture.vertices.push(egui::epaint::Vertex { pos: egui::Pos2::ZERO, uv: egui::Pos2::ZERO, color: Color32::WHITE });
        prims.push(egui::ClippedPrimitive { clip_rect: egui::Rect::EVERYTHING, primitive: egui::epaint::Primitive::Mesh(picture) });
        let colours = |prims: &[egui::ClippedPrimitive]| -> Vec<Vec<Color32>> {
            prims.iter().filter_map(|p| match &p.primitive { egui::epaint::Primitive::Mesh(m) => Some(m.vertices.iter().map(|v| v.color).collect()), _ => None }).collect()
        };
        let before = colours(&prims);
        let works = prims.iter().position(|p| matches!(&p.primitive, egui::epaint::Primitive::Mesh(m) if ta_ui::steel::made_for(m).is_some())).expect("the steelwork's mesh");
        Grade::new(&theme.palette).apply(&mut prims, None);
        let after = colours(&prims);
        assert_eq!(after.last(), before.last(), "a picture stays");
        let mut steel = 0;
        for (was, is) in before[works].iter().zip(&after[works]) {
            if *was == Palette::REBORN.panel {
                assert_eq!(*is, theme.palette.panel, "the glass");
            } else if *was == Color32::WHITE {
                assert!(is.r() == 255 && is.g() < 200 && is.b() < is.g(), "steel in the lines' hue: {is:?}");
                steel += 1;
            } else if was.a() == 255 && was.g() > 2 * was.r().max(was.b()) {
                assert!(!still_green(*is), "a green light in the theme's accent: {was:?} -> {is:?}");
            }
        }
        assert!(steel >= 32, "the frame's four conduits and four fittings: {steel} of its corners white");
    }

    fn still_green(c: Color32) -> bool {
        f32::from(c.g()) > 2.0 * f32::from(c.r().max(c.b()).max(1))
    }

    /// The green lights come on in the theme's accent as they do in TA Reborn's green: the brighter the
    /// brighter, with no dip on the way (the glass under a pointer that comes over it passes the dark
    /// letters' colour), and what is lit lighter than the glass at rest, however light a theme's panels
    /// are; a lamp that is out stays darker than they, and its glow no stronger than it was. So it is in the
    /// steelwork, and in a row's ground or a tab's line beside it.
    #[test]
    fn a_light_comes_on_in_the_themes_accent() {
        let theme = MenuTheme::parse(LIST).unwrap();
        let mut grade = Grade::new(&theme.palette);
        let light = |c: Color32| luma(rgb(c));
        let panel = light(theme.palette.panel);
        let live = Palette::REBORN.live;
        let mut comes_on = |from: Color32, to: Color32, steel: bool, about: &str| {
            let mut last = 0.0;
            for k in 0..=20 {
                let was = from.lerp_to_gamma(to, k as f32 / 20.0);
                let is = grade.of(was, steel);
                if was == Palette::REBORN.on_live {
                    continue;
                }
                assert!(light(is) >= last - 1.0, "{about}, {k} of 20: {was:?} -> {is:?}, darker than {last}");
                assert!(!still_green(is), "{about}: still green: {was:?} -> {is:?}");
                last = light(is);
            }
            last
        };
        // (A plain button's glass and a row's ground, pointed at; the glass of what is chosen, pressed.)
        let (glass, chosen) = (Color32::from_rgb(5, 11, 2), Palette::REBORN.live_deep);
        assert!(comes_on(glass, chosen, true, "a button's glass") > panel + 10.0);
        assert!(comes_on(Palette::REBORN.panel, chosen, false, "a row's ground") > panel + 10.0);
        assert!(comes_on(chosen, Color32::from_rgb(92, 188, 62), true, "pressed") > panel + 40.0);
        let out = Color32::from_rgb(13, 43, 11);
        assert!(comes_on(out, Palette::REBORN.live_bright, true, "a lamp") > panel + 100.0);
        assert!(comes_on(Palette::REBORN.live_dim, live, false, "a line") > panel + 100.0);
        assert!(light(grade.of(out, true)) < panel, "a lamp that is out");
        assert_eq!(grade.colour(live), theme.palette.live);
        assert_eq!(grade.colour(Palette::REBORN.on_live), theme.palette.on_live, "the letters on a lit glass");
        let glow = Color32::from_rgba_premultiplied(10, 64, 9, 30);
        let is = grade.colour(glow);
        assert!(is.a() == 30 && is.r().max(is.g()).max(is.b()) <= 64 && !still_green(is), "a lamp's glow: {is:?}");
        assert_eq!(grade.colour(Color32::TRANSPARENT), Color32::TRANSPARENT);
    }

    /// The greens that say all is well are in the theme's own green, not in the accent of what is on, which may be
    /// a pale blue: a health bar whole and a little worn, in each of its shades, the line of a move, a word. And
    /// what is on beside them, whole, half see-through or on its way from one shade to the next, is in the accent.
    #[test]
    fn what_says_all_is_well_stays_green() {
        use crate::hud_skin::{gauge_shades, health_color};
        let theme = MenuTheme::parse(LIST).unwrap();
        let mut grade = Grade::new(&theme.palette);
        let reborn = Palette::REBORN;
        let green = |c: Color32| c.g() > c.r() && i32::from(c.g()) > i32::from(c.b()) + 25;
        assert!(green(theme.palette.good) && !green(theme.palette.live), "the theme's green and its accent can be told apart");
        assert_eq!(grade.colour(reborn.good), theme.palette.good);
        let bars = [1.0, 0.97, 0.9, 0.8].map(health_color);
        for c in bars.into_iter().chain(bars.into_iter().flat_map(gauge_shades)).chain([Color32::from_rgb(80, 220, 90), Color32::from_rgb(90, 220, 90), Color32::from_rgba_unmultiplied(120, 255, 120, 180)]) {
            let is = grade.colour(c);
            assert!(green(is), "{c:?} -> {is:?}");
        }
        for c in [reborn.live, reborn.live_bright, reborn.live_dim, reborn.live.gamma_multiply(0.7), reborn.live.gamma_multiply(0.25), reborn.live.lerp_to_gamma(reborn.live_bright, 0.1), reborn.line.lerp_to_gamma(reborn.live, 0.9)] {
            let is = grade.colour(c);
            assert!(!green(is), "{c:?} -> {is:?}");
        }
    }
}
