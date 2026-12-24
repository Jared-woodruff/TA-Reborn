//! The menus in Supreme Commander: Forged Alliance's look (Options, INTERFACE: MENU THEME): the
//! theme the launcher makes of the player's own copy (`ta_supcom::menus`, the mod `supcom-menus`;
//! docs/SUPCOM_MENUS.md), whose list ([`THEME`]) names
//! - its colours, which the menus are drawn in ([`Grade`]): every colour of TA Reborn's own that
//!   their text and shapes are drawn in moved onto the theme's (its palette made as a mod's
//!   interface theme's is, `Palette::themed`), the colours between them moved as those nearest
//!   them; pictures, previews and portraits are drawn as they are, and the players' colours, black
//!   and white stay;
//! - its pictures, shown behind the menus one after another in place of the film ([`Pictures`]);
//! - its panels' border art (`ta_ui::panel::set_art`), round the menus' panels in place of the
//!   pipes;
//! - its interface sounds (by TA's interface events) and its menu music (the menus' playlist).
//!
//! The layouts and the widgets' shapes stay TA Reborn's. The battle takes the look too (its
//! modern HUD, its pages and dialogs: [`battle_in_look`]; not the classic interface, TA's own),
//! and so do the loading screens, one of the theme's pictures behind them ([`loading_look`]).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::mpsc;

use egui::{Color32, ColorImage, Rect, TextureHandle, TextureOptions, pos2};
use ta_ui::theme::{Palette, parse_colour};

/// The theme's list in the game's files (the mod `supcom-menus`'s).
pub const THEME: &str = "menus/supcom/theme.toml";

/// The panel's border pieces, in the order `ta_ui::panel::PanelArt` takes them.
pub const PANEL_PLACES: [&str; 9] = ta_ui::panel::PanelArt::PLACES;

/// The theme's list as written.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct ThemeFile {
    pictures: Vec<String>,
    music: Option<String>,
    colours: BTreeMap<String, String>,
    panel: BTreeMap<String, String>,
    sounds: BTreeMap<String, String>,
}

/// A menu theme, as its list has it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuTheme {
    /// TA Reborn's palette in the theme's colours.
    pub palette: Palette,
    /// Its pictures' files.
    pub pictures: Vec<String>,
    /// Its panel border's nine pieces' files ([`PANEL_PLACES`]), where it has all nine.
    pub panel: Option<[String; 9]>,
    /// The file played for each of TA's interface events (`ta_ui::sound::UiSound::event`).
    pub sounds: BTreeMap<String, String>,
    /// Its menu music's file.
    pub music: Option<String>,
}

impl MenuTheme {
    /// The theme of a list (`None` where it does not read).
    pub fn parse(text: &str) -> Option<MenuTheme> {
        let file: ThemeFile = toml::from_str(text).map_err(|e| log::warn!("{THEME}: {e}")).ok()?;
        let palette = Palette::REBORN.themed(&|key| file.colours.get(key).and_then(|c| parse_colour(c)));
        let panel = PANEL_PLACES.iter().map(|place| file.panel.get(*place).map(|p| ta_vfs::normalize(p))).collect::<Option<Vec<String>>>().and_then(|v| v.try_into().ok());
        Some(MenuTheme {
            palette,
            pictures: file.pictures.iter().map(|p| ta_vfs::normalize(p)).collect(),
            panel,
            sounds: file.sounds.into_iter().map(|(event, path)| (event, ta_vfs::normalize(&path))).collect(),
            music: file.music.map(|m| ta_vfs::normalize(&m)),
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

/// A menu theme in use: its list, its colours' grade, its pictures and its panels' art.
pub struct Look {
    pub theme: MenuTheme,
    pub grade: Grade,
    pub pictures: Pictures,
    pub art: Option<ta_ui::panel::PanelArt>,
}

impl Look {
    /// `theme` made ready for `ctx` from the game's files `vfs` (its panels' art decoded; its
    /// pictures as they are shown), the first picture chosen by `seed`.
    pub fn new(ctx: &egui::Context, vfs: &Arc<ta_vfs::Vfs>, theme: MenuTheme, seed: u64) -> Look {
        let art = theme.panel.as_ref().and_then(|files| panel_art(ctx, vfs, files));
        Look { grade: Grade::new(&theme.palette), pictures: Pictures::new(theme.pictures.clone(), vfs.clone(), seed), art, theme }
    }

    /// Whether its pictures stand behind the menus (in place of the film): not where none of them
    /// reads.
    pub fn covers(&self) -> bool {
        self.pictures.readable()
    }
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

/// How far `c` is from the nearest shade between two others.
fn off_line(c: [f32; 3], [a, b]: [[f32; 3]; 2]) -> f32 {
    let along: f32 = (0..3).map(|i| (c[i] - a[i]) * (b[i] - a[i])).sum();
    distance(c, mix(a, b, (along / distance(a, b).powi(2).max(1e-3)).clamp(0.0, 1.0)))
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
    /// TA Reborn's colours onto the palette `to`.
    pub fn new(to: &Palette) -> Grade {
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
            (from.widget_hover, to.widget_hover), (from.selection, to.selection),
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
    /// (A battle's frame has many: a run of vertices of one colour is worked out once.)
    pub fn apply(&mut self, prims: &mut [egui::ClippedPrimitive]) {
        for prim in prims {
            let egui::epaint::Primitive::Mesh(mesh) = &mut prim.primitive else { continue };
            let steel = ta_ui::steel::made_for(mesh).is_some();
            if !steel && mesh.texture_id != egui::TextureId::default() {
                continue;
            }
            let mut last: Option<(Color32, Color32)> = None;
            for v in &mut mesh.vertices {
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

/// The theme's pictures behind the menus: one shown, growing slowly, the next fading in over it,
/// each decoded on a worker before its turn (two held as textures at most).
pub struct Pictures {
    files: Vec<String>,
    vfs: Arc<ta_vfs::Vfs>,
    /// The picture shown, and when it came in.
    shown: usize,
    since: f64,
    textures: HashMap<usize, TextureHandle>,
    decoding: Option<(usize, mpsc::Receiver<Option<ColorImage>>)>,
    /// The pictures that would not read: passed over.
    broken: std::collections::BTreeSet<usize>,
}

impl Pictures {
    /// The pictures `files` of the game's files `vfs`, the first chosen by `seed`.
    pub fn new(files: Vec<String>, vfs: Arc<ta_vfs::Vfs>, seed: u64) -> Pictures {
        let shown = if files.is_empty() { 0 } else { (seed % files.len() as u64) as usize };
        Pictures { files, vfs, shown, since: f64::NAN, textures: HashMap::new(), decoding: None, broken: Default::default() }
    }

    /// The file of the picture shown now.
    pub fn shown_file(&self) -> Option<&str> {
        self.files.get(self.shown).map(String::as_str)
    }

    /// Decodes picture `index` on a worker, unless one is decoding or it is held.
    fn want(&mut self, index: usize) {
        if self.decoding.is_some() || self.textures.contains_key(&index) || self.broken.contains(&index) {
            return;
        }
        let Some(path) = self.files.get(index).cloned() else { return };
        let vfs = self.vfs.clone();
        let (send, receive) = mpsc::channel();
        let started = std::thread::Builder::new().name("menu picture".into()).spawn(move || {
            let image = vfs.read(&path).ok().and_then(|bytes| ta_formats::dds::decode(&bytes, 0).map_err(|e| log::warn!("{path}: {e}")).ok()).map(|image| {
                let pixels: Vec<u8> = image.rgba.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
                ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &pixels)
            });
            let _ = send.send(image);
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
                        self.textures.insert(index, ctx.load_texture(format!("menu picture {index}"), image, TextureOptions::LINEAR));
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

    /// Paints the pictures over `screen` with `painter` (the background's), at time `now`:
    /// whether one was painted (else what is behind shows).
    pub fn paint(&mut self, ctx: &egui::Context, painter: &egui::Painter, screen: Rect, now: f64, reduced_motion: bool) -> bool {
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
        let Some(current) = self.textures.get(&self.shown).cloned() else { return false };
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
        draw(painter, screen, &current, age, reduced_motion, 1.0);
        if age > PICTURE_SECONDS - FADE_SECONDS
            && let Some(incoming) = self.textures.get(&next).cloned()
        {
            let t = ((age - (PICTURE_SECONDS - FADE_SECONDS)) / FADE_SECONDS).clamp(0.0, 1.0) as f32;
            draw(painter, screen, &incoming, 0.0, reduced_motion, t);
            if t >= 1.0 {
                self.textures.retain(|i, _| *i == next);
                self.shown = next;
                self.since = now;
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(if reduced_motion { 250 } else { 33 }));
        true
    }

    /// Whether any of the pictures may yet read (none listed, or all broken: none).
    fn readable(&self) -> bool {
        self.broken.len() < self.files.len()
    }

    /// Lets the pictures held go (the menus left).
    pub fn let_go(&mut self) {
        self.textures.clear();
        self.decoding = None;
        self.since = f64::NAN;
    }
}

/// A picture over `screen`, covering it (cut at its sides or top and bottom), grown by its `age`
/// (seconds shown), at `opacity`; darkened a little, more at the left where the menu stands.
fn draw(painter: &egui::Painter, screen: Rect, texture: &TextureHandle, age: f64, reduced_motion: bool, opacity: f32) {
    let size = texture.size_vec2();
    let grow = if reduced_motion { 1.0 } else { 1.0 + DRIFT * (age / PICTURE_SECONDS).clamp(0.0, 1.0) as f32 };
    let scale = (screen.width() / size.x).max(screen.height() / size.y) * grow;
    let shown = size * scale;
    let rect = Rect::from_center_size(screen.center(), shown);
    let tint = Color32::from_white_alpha((opacity * 255.0) as u8);
    painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    // (The menu stands at the left: the picture darker there, for its words.)
    let shade = |a: f32| Color32::from_black_alpha((a * opacity * 255.0) as u8);
    let mut mesh = egui::Mesh::default();
    let (l, r) = (screen.left(), screen.right());
    let mid = l + screen.width() * 0.55;
    for (x0, x1, a0, a1) in [(l, mid, 0.55, 0.25), (mid, r, 0.25, 0.15)] {
        let at = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x0, screen.top()), shade(a0));
        mesh.colored_vertex(pos2(x1, screen.top()), shade(a1));
        mesh.colored_vertex(pos2(x1, screen.bottom()), shade(a1));
        mesh.colored_vertex(pos2(x0, screen.bottom()), shade(a0));
        mesh.add_triangle(at, at + 1, at + 2);
        mesh.add_triangle(at, at + 2, at + 3);
    }
    painter.add(mesh);
}

/// Whether the battle is drawn in the menus' theme's look: a menu theme in use (MENU THEME), on
/// the battlefield, with the modern HUD (the classic interface is TA's own, as it was).
pub fn battle_in_look(look: bool, playing: bool, classic: bool) -> bool {
    look && playing && !classic
}

/// A picture of the game's files decoded at once (for a loading screen, whose window waits on
/// nothing else): none where it does not read.
pub fn decode_picture(vfs: &ta_vfs::Vfs, path: &str) -> Option<ColorImage> {
    let bytes = vfs.read(path).map_err(|e| log::warn!("{path}: {e}")).ok()?;
    let image = ta_formats::dds::decode(&bytes, 0).map_err(|e| log::warn!("{path}: {e}")).ok()?;
    let pixels: Vec<u8> = image.rgba.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    Some(ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &pixels))
}

/// A loading screen in a menu theme's look: its colours, and the picture behind it.
pub struct LoadingLook {
    pub palette: Palette,
    pub picture: Option<ColorImage>,
}

/// The loading screen's look for a menu theme: the theme in use's (`look`, its picture shown
/// now, the menus' screen carried on); else, at the game's start, the theme of the game's files
/// (`vfs`) with the picture `seed` chooses. None without a theme.
pub fn loading_look(look: Option<&Look>, vfs: &ta_vfs::Vfs, seed: u64) -> Option<LoadingLook> {
    let (palette, file) = match look {
        Some(look) => (look.theme.palette, look.pictures.shown_file().map(str::to_owned)),
        None => {
            let theme = MenuTheme::read(vfs)?;
            let file = (!theme.pictures.is_empty()).then(|| theme.pictures[(seed % theme.pictures.len() as u64) as usize].clone());
            (theme.palette, file)
        }
    };
    Some(LoadingLook { palette, picture: file.and_then(|f| decode_picture(vfs, &f)) })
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
mod tests {
    use super::*;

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
        let look = loading_look(None, &mount(), 7).expect("a theme");
        assert_eq!(look.palette.text, Color32::from_rgb(0xba, 0xdb, 0xdb));
        let picture = look.picture.expect("its picture");
        assert_eq!((picture.size, picture.pixels[0]), ([4, 2], Color32::from_rgb(200, 40, 20)));
        std::fs::write(dir.join(THEME), theme("broken.dds")).unwrap();
        assert!(loading_look(None, &mount(), 7).is_some_and(|look| look.picture.is_none()), "its colours, without the picture");
        assert!(loading_look(None, &ta_vfs::Vfs::new(), 7).is_none());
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
                painted = shown.paint(ui.ctx(), &painter, ui.ctx().content_rect(), frame as f64 / 30.0, true);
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
        assert!(shown.textures.is_empty());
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
                painted = shown.paint(ui.ctx(), &painter, ui.ctx().content_rect(), frame as f64 / 30.0, true);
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
            assert!(!shown.paint(ui.ctx(), &painter, ui.ctx().content_rect(), 20.0, true));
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
        Grade::new(&theme.palette).apply(&mut prims);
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
