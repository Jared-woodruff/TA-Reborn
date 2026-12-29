//! The wizard's stage (`pages/supcom_wizard.rs`): one large picture over its four parts, the same on every step. While
//! the game is looked for it is a scope that sweeps; then it shows what each part brings, the one under the pointer or
//! each in turn: the four factions' commanders before their gates, the soundtrack's own theme (to be heard, too), the
//! menus' command centre, the maps passing by. While the parts are made it shows the thing in hand: a faction's units
//! coming through its gate, the map being painted. At the end the commanders stand there.
//!
//! What is seen on it is the player's own copy of the game (`crate::supcom_reel`), read as it is shown; where that has
//! nothing to show, the parts' own pictures (`pages/supcom_made.rs`). With reduced motion, or in a window nobody looks
//! at, nothing on it moves; nothing follows the pointer.

use egui::{Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, TextureHandle, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::motion;
use ta_ui::tooltip::TooltipExt as _;

use super::supcom_made::{Art, NANO, Raised, Said, Tile, chance, cover, raise, sheet_cells, sheet_height, tile_words, told};
use crate::app::{Action, LauncherApp};
use crate::supcom::{self, Entry, Phase, Tab};
use crate::supcom_reel::{FORCES, Force, Reel, Standing, Turned, force_of_unit};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// The least the stage is: smaller, the parts' own pictures are larger than it (points).
const LEAST: egui::Vec2 = vec2(700.0, 176.0);
/// Its frame stands this far round it.
const FRAME: f32 = 6.0;
/// The least height [`LauncherApp::stage_alone`] stands in.
pub(super) const ALONE: f32 = LEAST.y + 2.0 * FRAME;
/// How long one scene takes to come over the other, and how long each part is shown in turn (seconds).
const TURNS: f32 = 0.45;
const EACH: f64 = 7.0;
/// Between two units coming through a gate, and how long one is on its way (seconds).
const EVERY: f64 = 1.35;
const WAY: f64 = 5.2;
/// The parts' plates under the stage: how high they are at least and at most, the room between them and round their
/// words, and their pictures' width (where a plate is narrow, a strip of it: the stage shows it).
const PLATE: std::ops::RangeInclusive<f32> = 84.0..=128.0;
const GAP: f32 = 10.0;
const MARGIN: f32 = 8.0;
const FACE: f32 = 84.0;
const NARROW: f32 = 40.0;
const SAID: Said = Said { words: usize::MAX, lines: 3 };
/// The height of the button that plays the menu theme.
const LISTEN: f32 = 28.0;

/// What is on the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Scene {
    /// The game is looked for (`looking`), or not found.
    Scope { looking: bool },
    /// What a part brings.
    Part(Tab),
    /// A faction's units come through its gate ([`FORCES`]).
    Coming(usize),
    /// The maps as they are painted.
    Painting,
}

/// What it shows, since when, and what it showed before.
#[derive(Default)]
pub(crate) struct Stage {
    scene: Option<(Scene, f64)>,
    before: Option<(Scene, f64)>,
    /// The part whose turn it is, and since when; under the pointer or not.
    turn: Option<(Tab, f64)>,
    /// The part looked at in the last frame, by the pointer on its plate or the keys.
    looked: Option<Tab>,
    /// How high the plates were at the most, so wide: from one step to the next they stay as they are.
    plates: Option<(f32, f32)>,
}

/// What is to be shown: on the stage, the words over its foot, and the part it is (its plate's lamp lit).
pub(super) struct Shown {
    pub(super) scene: Scene,
    pub(super) caption: Caption,
    pub(super) part: Option<Tab>,
}

/// The words over its foot.
#[derive(Default)]
pub(super) struct Caption {
    pub(super) title: String,
    pub(super) words: String,
    /// At its right end.
    pub(super) end: String,
}

impl Stage {
    /// The part to show of those `offered`: the one looked at (and a while after), else each in turn (`moving`), or the
    /// one to `stay` with.
    fn turn(&mut self, now: f64, offered: &[Tab], moving: bool, stay: Option<Tab>) -> Option<Tab> {
        let first = *offered.first()?;
        if let Some(looked) = self.looked.filter(|tab| offered.contains(tab)) {
            self.turn = Some((looked, now));
            return Some(looked);
        }
        let (tab, since) = self.turn.filter(|(tab, _)| offered.contains(tab)).unwrap_or((first, now));
        self.turn = Some((tab, since));
        if moving && now - since >= EACH {
            let at = offered.iter().position(|other| *other == tab).unwrap_or(0);
            let next = stay.filter(|tab| offered.contains(tab)).unwrap_or(offered[(at + 1) % offered.len()]);
            self.turn = Some((next, now));
        }
        self.turn.map(|(tab, _)| tab)
    }

    /// From the first part again: the wizard's last step tells of what was made in its order.
    pub(crate) fn begin(&mut self) {
        self.turn = None;
    }

    /// `scene` is on it `now`: since when, and the one it comes over, with how far it has come (0 to 1; `at_once`: whole).
    fn show(&mut self, scene: Scene, now: f64, at_once: bool) -> (f64, Option<(Scene, f64)>, f32) {
        let since = match self.scene {
            Some((shown, since)) if shown == scene => since,
            before => {
                self.before = before.filter(|_| !at_once);
                self.scene = Some((scene, now));
                now
            }
        };
        let come = if self.before.is_none() { 1.0 } else { motion::smooth(motion::progress(now, since, TURNS)) };
        if come >= 1.0 {
            self.before = None;
        }
        (since, self.before, come)
    }
}

/// The part a capture wants on the stage (`TA_SUPCOM_STAGE=factions|music|menus|maps`).
fn shot_of() -> Option<Tab> {
    let wanted = std::env::var("TA_SUPCOM_STAGE").ok()?;
    Tab::ALL.into_iter().find(|tab| tab.label().eq_ignore_ascii_case(&wanted))
}

/// The faction whose units a capture wants to see come through their gate (`TA_SUPCOM_STAGE=uef|cybran|aeon|seraphim`).
fn shot_force() -> Option<usize> {
    let wanted = std::env::var("TA_SUPCOM_STAGE").ok()?;
    FORCES.iter().position(|force| force.side.eq_ignore_ascii_case(&wanted))
}

/// Whether nothing on it is to move: with reduced motion or flashes, and in a window left alone.
fn stands(ctx: &egui::Context) -> bool {
    motion::still(ctx) || motion::reduced(ctx) || motion::reduced_flashes(ctx)
}

impl LauncherApp {
    /// The part whose turn it is on the stage ([`Stage::turn`]).
    pub(super) fn part_in_turn(&mut self, ctx: &egui::Context, offered: &[Tab]) -> Option<Tab> {
        let moving = !stands(ctx);
        if moving && offered.len() > 1 {
            motion::next_frame(ctx, std::time::Duration::from_millis(250));
        }
        // (The menu theme listened to, its scene is the one that tells how far it is.)
        let stay = self.sounds.listened().map(|_| Tab::Music);
        if let Some(wanted) = shot_of().filter(|tab| offered.contains(tab)) {
            return Some(wanted);
        }
        self.supcom.stage.turn(ctx.input(|i| i.time), offered, moving, stay)
    }

    /// The stage over the plates of `tiles`, both within the height `room`, with what is `shown` on it. What was ticked or
    /// unticked; `Err`, and nothing drawn, where there is no room for them.
    pub(super) fn stage_and_plates(&mut self, ui: &mut Ui, room: f32, tiles: &[Tile], shown: impl FnOnce(&mut Self, &egui::Context) -> Shown) -> Result<Option<Tab>, ()> {
        let width = ui.available_width();
        let across = plate_width(tiles.len(), width);
        let words = tiles.iter().map(|tile| tile_words(ui, tile, words_width(across), SAID).0).fold(0.0, f32::max);
        let kept = self.supcom.stage.plates.filter(|(so_wide, _)| *so_wide == width).map_or(0.0, |(_, tall)| tall);
        let plates = (words + 2.0 * MARGIN).clamp(*PLATE.start(), *PLATE.end()).ceil().max(kept);
        // (Between the two a gap, and the layout's own.)
        let tall = (room - plates - space::M - ui.spacing().item_spacing.y - 2.0 * FRAME).floor() - 1.0;
        if width - 2.0 * FRAME < LEAST.x || tall < LEAST.y {
            return Err(());
        }
        self.supcom.stage.plates = Some((width, plates));
        let mut shown = shown(self, ui.ctx());
        if let Some(at) = shot_force() {
            shown.scene = Scene::Coming(at);
        }
        let origin = ui.cursor().min.round();
        // (Its foot stays where it is; its head follows what stands over it.)
        let tall = motion::glide(ui.ctx(), egui::Id::new("supcom_stage_tall"), tall, 0.25).round().min(tall);
        let rect = Rect::from_min_size(origin + vec2(FRAME, FRAME), vec2((width - 2.0 * FRAME).floor(), tall));
        self.stage_drawn(ui, rect, shown.scene, &shown.caption);
        ui.allocate_rect(rect.expand(FRAME), Sense::hover());
        ui.add_space(space::M);
        let (toggled, looked) = self.part_plates(ui, plates, across, tiles, shown.part);
        self.supcom.stage.looked = looked;
        Ok(toggled)
    }

    /// The stage alone, at most `tall` points of it, as the dialog's tabs have it over what they say; nothing where there is
    /// no room for it. Whether it is there.
    pub(super) fn stage_alone(&mut self, ui: &mut Ui, tall: f32, shown: impl FnOnce(&mut Self, &egui::Context) -> Shown) -> bool {
        let size = vec2(ui.available_width() - 2.0 * FRAME, tall - 2.0 * FRAME).floor();
        if size.x < LEAST.x || size.y < LEAST.y {
            return false;
        }
        let shown = shown(self, ui.ctx());
        let rect = Rect::from_min_size(ui.cursor().min.round() + vec2(FRAME, FRAME), size);
        self.stage_drawn(ui, rect, shown.scene, &shown.caption);
        ui.allocate_rect(rect.expand(FRAME), Sense::hover());
        true
    }

    /// The game not found, across the stage, as high as `room` and higher where the words need it: the scope that found
    /// nothing, and over it what is needed, where to get it, and the ways to find a copy that is there. `false`, and
    /// nothing drawn, where there is no room for it.
    pub(super) fn game_missing(&mut self, ui: &mut Ui, actions: &mut Vec<Action>, room: f32) -> bool {
        const EDGE: egui::Vec2 = vec2(28.0, 22.0);
        let (ctx, kept) = (ui.ctx().clone(), egui::Id::new("supcom_stage_missing"));
        let needs = ctx.data(|d| d.get_temp::<f32>(kept)).unwrap_or(0.0);
        let (width, tall) = ((ui.available_width() - 2.0 * FRAME).floor(), (room - 2.0 * FRAME).floor() - 1.0);
        if width < 420.0 || tall < 2.0 * LEAST.y {
            return false;
        }
        let rect = Rect::from_min_size(ui.cursor().min.round() + vec2(FRAME, FRAME), vec2(width, tall.max(needs + 2.0 * EDGE.y)));
        ui.painter().add(ta_ui::metal::well(rect, Color32::BLACK));
        // (Beside the words, where that leaves them room; else behind them, faint.)
        let beside = width >= 860.0;
        let mut far = ui.painter_at(rect);
        far.multiply_opacity(if beside { 1.0 } else { 0.4 });
        scope(ui, &far, if beside { Rect::from_min_max(pos2(rect.left() + width * 0.63, rect.top()), rect.max) } else { rect }, 0.0, false, true);
        let across = if beside { width * 0.63 } else { width - EDGE.x } - EDGE.x;
        let words = Rect::from_min_size(rect.min + EDGE + vec2(0.0, ((rect.height() - 2.0 * EDGE.y - needs) * 0.42).max(0.0)), vec2(across, rect.height()));
        let used = ui.scope_builder(egui::UiBuilder::new().max_rect(words).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            widgets::fitted_title(ui, t(super::supcom::NEEDED), 26.0, TEXT_BRIGHT);
            super::supcom::needed_words(ui);
            ui.add_space(space::S);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                super::supcom::stores_and_look(ui, actions);
                if ui.add(ActionButton::secondary("CHOOSE FOLDER…")).hover_tip(t("Choose the folder Supreme Commander: Forged Alliance is installed in.")).clicked() {
                    actions.push(Action::SupcomBrowse);
                }
            });
            // (What came of a folder chosen, or of the look.)
            let error = self.supcom.found().and_then(|found| found.error.clone());
            for error in self.supcom.folder_error.iter().chain(&error) {
                ui.add(egui::Label::new(RichText::new(error).color(RED)).wrap());
            }
        }).response.rect.height();
        if (used - needs).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(kept, used));
            ctx.request_discard("what the Supreme Commander wizard needs changed its height");
        }
        ui.painter().add(ta_ui::metal::bezel(&ctx, rect, 4.0, true));
        ui.advance_cursor_after_rect(rect.expand(FRAME));
        true
    }

    /// The stage in `rect` (its frame outside it) with `scene` on it, `caption` over its foot.
    fn stage_drawn(&mut self, ui: &mut Ui, rect: Rect, scene: Scene, caption: &Caption) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let still = stands(&ctx);
        ui.painter().add(ta_ui::metal::well(rect, Color32::BLACK));
        let painter = ui.painter_at(rect);
        let (since, before, come) = self.supcom.stage.show(scene, now, motion::reduced(&ctx));
        if let Some((before, began)) = before {
            self.stage_scene(ui, &painter, rect, before, now - began, false, still);
        }
        let mut over = painter.clone();
        over.multiply_opacity(come);
        over.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
        self.stage_scene(ui, &over, rect, scene, now - since, true, still);
        if come < 1.0 {
            motion::next_frame(&ctx, std::time::Duration::from_millis(16));
        }
        captioned(ui, &painter, rect, caption);
        if scene == Scene::Part(Tab::Music) || self.sounds.listened().is_some() {
            self.listen_button(ui, rect);
        }
        // (All it says, for a screen reader.)
        let response = ui.interact(rect, ui.id().with("supcom_stage"), Sense::hover());
        let spoken = [caption.title.as_str(), &caption.words, &caption.end].into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>().join(", ");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, &spoken));
        ui.painter().add(ta_ui::metal::bezel(&ctx, rect, 4.0, true));
    }

    /// `scene`, `age` seconds on; `live`: the one shown, whose film plays.
    #[allow(clippy::too_many_arguments)]
    fn stage_scene(&mut self, ui: &mut Ui, p: &Painter, rect: Rect, scene: Scene, age: f64, live: bool, still: bool) {
        match scene {
            Scene::Scope { looking } => scope(ui, p, rect, age, looking, still),
            Scene::Part(Tab::Factions) => self.commanders_stand(ui.ctx(), p, rect, live),
            Scene::Part(Tab::Music) => self.theme_sounds(ui, p, rect, live, still),
            Scene::Part(Tab::Menus) => self.command_centre(ui.ctx(), p, rect, live, still),
            Scene::Part(Tab::Maps) => self.maps_pass(ui, p, rect, age, still),
            Scene::Coming(at) => self.units_come(ui.ctx(), p, rect, at, age, live, still),
            Scene::Painting => self.map_painted(ui, p, rect, live),
        }
        if live && !matches!(scene, Scene::Part(Tab::Music | Tab::Menus) | Scene::Coming(_)) {
            // (No film on it.)
            self.supcom.reels.rest();
        }
    }

    /// The part's own picture, where the copy has nothing else to show of it.
    fn part_plain(&mut self, ctx: &egui::Context, p: &Painter, rect: Rect, tab: Tab) {
        self.part_art(ctx, tab).paint(p, rect, Color32::from_gray(200));
    }

    /// The factions' commanders side by side, each before its gate.
    fn commanders_stand(&mut self, ctx: &egui::Context, p: &Painter, rect: Rect, live: bool) {
        let found: Vec<&'static str> = self.supcom.factions.found().map(|found| found.factions.iter().map(|e| e.side()).collect()).unwrap_or_default();
        let sides: Vec<(usize, &Force)> = FORCES.iter().enumerate().filter(|(_, force)| found.is_empty() || found.contains(&force.side)).collect();
        if !self.supcom.reels.any() || sides.is_empty() {
            return self.part_plain(ctx, p, rect, Tab::Factions);
        }
        let across = rect.width() / sides.len() as f32;
        let tall = rect.height();
        let place = |i: usize| Rect::from_min_size(pos2(rect.left() + i as f32 * across, rect.top()), vec2(across, tall));
        for (i, &(at, force)) in sides.iter().enumerate() {
            let cell = place(i);
            // (Each gate's light goes over into the next one's, its ring in the middle behind who stands there.)
            let seam = (across * 0.2).min(64.0);
            match self.supcom.reels.still(ctx, Reel::Gate(at)) {
                Some(gate) => soft_left(p, &gate, cell.expand2(vec2(seam, 0.0)), if i == 0 { 0.0 } else { 2.0 * seam }, Color32::from_gray(215)),
                None => widgets::soft_glow(p, cell.center(), tall * 0.05, tall * 0.6, force.light.gamma_multiply(0.16)),
            }
        }
        // The floor they stand on, dark under them.
        widgets::gradient_v(p, Rect::from_min_max(pos2(rect.left(), rect.bottom() - tall * 0.5), rect.max), Color32::TRANSPARENT, Color32::from_black_alpha(210));
        let ppp = ctx.pixels_per_point();
        let standing: Vec<Option<Standing>> = sides.iter().enumerate().map(|(i, (_, force))| self.supcom.reels.unit(ctx, force.commander, turned_in(i, sides.len()), tall * ppp)).collect();
        // (Between their names and the caption, the tallest of them as high as that is.)
        let (letters, head) = ((tall * 0.034).clamp(11.0, 15.0), rect.top() + (tall * 0.035).max(8.0));
        let floor = rect.bottom() - (tall * 0.17).clamp(44.0, 74.0);
        let tallest = standing.iter().flatten().map(size_beside).fold(1.0, f32::max);
        let whole = ((floor - head - letters - 8.0) / tallest).min(tall * 0.8).max(8.0);
        for (i, (&(_, force), standing)) in sides.iter().zip(&standing).enumerate() {
            let cell = place(i);
            if let Some(standing) = standing {
                let (high, foot) = (whole * size_beside(standing), pos2(cell.center().x, floor));
                shade_under(p, foot, high * 0.42);
                stand(p, standing, foot, high, Color32::WHITE);
            }
            let name = p.layout_no_wrap(force.side.to_owned(), strong(letters), Color32::PLACEHOLDER);
            let ink = force.light.lerp_to_gamma(CREAM, 0.45);
            p.galley_with_override_text_color(pos2(cell.center().x - name.size().x / 2.0, head), name, ink);
        }
        // (While they are looked at, those who come through the gates are made ready.)
        if live && self.supcom.reels.ready() {
            for force in &FORCES {
                for (i, piece) in force.units.iter().enumerate() {
                    self.supcom.reels.unit(ctx, piece.id, side_of(i + 1), tall * ppp);
                }
            }
        }
    }

    /// A faction's units coming through its gate, one after another, `age` seconds on: out of the light, past the viewer.
    #[allow(clippy::too_many_arguments)]
    fn units_come(&mut self, ctx: &egui::Context, p: &Painter, rect: Rect, at: usize, age: f64, live: bool, still: bool) {
        let force = &FORCES[at.min(FORCES.len() - 1)];
        if !self.supcom.reels.any() {
            return self.part_plain(ctx, p, rect, Tab::Factions);
        }
        let film = if live { self.supcom.reels.film(ctx, Reel::Gate(at), still) } else { self.supcom.reels.left(ctx, Reel::Gate(at)) };
        match film {
            Some(gate) => {
                p.image(gate.id(), rect, cover(&gate, rect), Color32::WHITE);
            }
            None => widgets::soft_glow(p, rect.center(), rect.height() * 0.05, rect.height() * 0.7, force.light.gamma_multiply(0.2)),
        }
        widgets::gradient_v(p, Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max), Color32::TRANSPARENT, Color32::from_black_alpha(190));
        let tall = rect.height() * ctx.pixels_per_point();
        let who = |i: usize| match i % (force.units.len() + 1) {
            0 => (force.commander, false),
            i => (force.units[i - 1].id, force.units[i - 1].flies),
        };
        if still {
            // (Nobody walks: the commander, and one of its units at its side.)
            for (i, x) in [(0, 0.3), (3, 0.7)] {
                let (id, flies) = who(i);
                let Some(standing) = self.supcom.reels.unit(ctx, id, side_of(i), tall) else { continue };
                let foot = pos2(rect.left() + rect.width() * x, rect.bottom() - rect.height() * if flies { 0.5 } else { 0.18 });
                stand(p, &standing, foot, rect.height() * 0.74 * size_beside(&standing), Color32::WHITE);
            }
            return;
        }
        let horizon = rect.top() + rect.height() * 0.52;
        let first = ((age - WAY) / EVERY).ceil().max(0.0) as usize;
        let last = (age / EVERY).floor().max(0.0) as usize;
        // (The last to come are the farthest off: drawn first.)
        for i in (first..=last).rev() {
            let on = ((age - i as f64 * EVERY) / WAY).clamp(0.0, 1.0) as f32;
            let (id, flies) = who(i);
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let Some(standing) = self.supcom.reels.unit(ctx, id, side_of(i), tall) else { continue };
            // (Always as much nearer: it neither rushes nor stops.)
            let near = 0.1 * 15.0f32.powf(on);
            let high = rect.height() * 0.8 * near * size_beside(&standing);
            let foot = pos2(
                rect.center().x + side * rect.width() * (0.015 + 0.3 * near),
                if flies { horizon - rect.height() * 0.16 * near } else { horizon + rect.height() * 0.42 * near },
            );
            let seen = motion::smooth(on / 0.08) * (1.0 - motion::smooth((on - 0.88) / 0.12));
            if !flies {
                shade_under(p, foot, high * 0.5 * seen);
            }
            stand(p, &standing, foot, high, Color32::WHITE.gamma_multiply(seen));
            // Still hot from the gate: the light on it as well, fading as it comes.
            let hot = (1.0 - on / 0.42).max(0.0).powf(1.4) * seen;
            if hot > 0.01 {
                let [r, g, b] = [force.light.r(), force.light.g(), force.light.b()].map(|c| (f32::from(c).max(120.0) * hot) as u8);
                let light = Color32::from_rgba_premultiplied(r, g, b, 0);
                for _ in 0..3 {
                    stand(p, &standing, foot, high, light);
                }
            }
        }
        motion::next_frame(ctx, std::time::Duration::from_millis(16));
    }

    /// The game's menu theme across the stage: how loud it is from its beginning to its end, lit as far as it has been
    /// heard; and the button that plays it.
    fn theme_sounds(&mut self, ui: &mut Ui, p: &Painter, rect: Rect, live: bool, still: bool) {
        let ctx = ui.ctx().clone();
        let hall = if live { self.supcom.reels.film(&ctx, Reel::Hall, still) } else { self.supcom.reels.left(&ctx, Reel::Hall) };
        if let Some(hall) = hall {
            p.image(hall.id(), rect, cover(&hall, rect), Color32::from_gray(96));
        }
        let heard = self.sounds.listened();
        let Some(theme) = self.supcom.reels.theme(&ctx) else {
            return Art::Sound(None).paint(p, rect, Color32::from_gray(220));
        };
        let trace = Rect::from_center_size(pos2(rect.center().x, rect.top() + rect.height() * 0.44), vec2(rect.width() - 72.0, rect.height() * 0.62));
        wave(p, trace, &theme.levels, heard.map(|at| (at / theme.seconds.max(0.1)) as f32), Color32::WHITE);
    }

    /// The button in the stage's upper corner that plays the game's menu theme, or stops it.
    fn listen_button(&mut self, ui: &mut Ui, rect: Rect) {
        const NAME: &str = "supcom/menu_theme";
        let ctx = ui.ctx().clone();
        let playing = self.sounds.listened().is_some();
        if !playing && (!self.sounds.can_listen(&self.config.audio) || self.supcom.reels.theme(&ctx).is_none()) {
            return;
        }
        let button = ActionButton::secondary(if playing { n("STOP") } else { n("LISTEN") }).height(LISTEN);
        let wide = button.width_in(ui);
        let at = Rect::from_min_size(pos2(rect.right() - wide - 14.0, rect.top() + 12.0), vec2(wide, LISTEN));
        let place = egui::UiBuilder::new().id_salt("supcom_listen").max_rect(at);
        if ui.new_child(place).add(button).hover_tip(t("The game's menu theme, played from your own copy.")).clicked() {
            if playing {
                self.sounds.stop_listening();
            } else {
                let sound = self.supcom.reels.theme(&ctx).and_then(|theme| theme.sound.take());
                self.sounds.listen(&ctx, NAME, sound);
            }
        }
    }

    /// The command centre behind the game's own main menu, as the menus' look has it behind TA Reborn's.
    fn command_centre(&mut self, ctx: &egui::Context, p: &Painter, rect: Rect, live: bool, still: bool) {
        let film = if live { self.supcom.reels.film(ctx, Reel::Menus, still) } else { self.supcom.reels.left(ctx, Reel::Menus) };
        match film {
            Some(film) => {
                p.image(film.id(), rect, cover(&film, rect), Color32::WHITE);
            }
            None => self.part_plain(ctx, p, rect, Tab::Menus),
        }
    }

    /// The game's maps passing by, the one in the middle the largest, by its name.
    fn maps_pass(&mut self, ui: &Ui, p: &Painter, rect: Rect, age: f64, still: bool) {
        let Some(found) = self.supcom.found() else { return };
        let maps: Vec<&Entry> = found.maps.iter().filter(|e| !e.players_own).collect();
        if maps.is_empty() {
            return;
        }
        widgets::soft_glow(p, rect.center(), rect.height() * 0.1, rect.width() * 0.42, SKY.gamma_multiply(0.07));
        let tall = (rect.height() * 0.62).min(rect.width() * 0.4);
        // (Seton's Clutch in the middle first, which every player of the game knows.)
        let known = maps.iter().position(|e| e.folder.file_name().is_some_and(|name| name.eq_ignore_ascii_case("SCMP_009"))).unwrap_or(0);
        let on = known as f64 + if still { 0.0 } else { (age * 0.42).rem_euclid(maps.len() as f64) };
        // (Each rests in the middle for a moment.)
        let on = on.floor() + f64::from(motion::smooth((on.fract() as f32 * 1.5 - 0.25).clamp(0.0, 1.0)));
        let around = 4i64;
        let mut shown: Vec<(f32, usize)> = (-around..=around + 1).map(|k| {
            let at = on.floor() as i64 + k;
            ((at as f64 - on) as f32, at.rem_euclid(maps.len() as i64) as usize)
        }).collect();
        if maps.len() < shown.len() {
            shown.retain(|(off, _)| off.abs() <= maps.len() as f32 / 2.0);
        }
        shown.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        let middle = pos2(rect.center().x, rect.top() + rect.height() * 0.43);
        for (off, at) in shown {
            let far = off.abs();
            let side = tall * (1.0 - 0.17 * far.min(4.0)).max(0.2);
            let x = middle.x + off.signum() * tall * (0.86 * far.min(1.0) + 0.6 * (far - 1.0).max(0.0));
            let card = Rect::from_center_size(pos2(x, middle.y), vec2(side, side));
            if !card.intersects(rect) {
                continue;
            }
            let light = motion::lerp(1.0, 0.24, (far / 3.4).min(1.0));
            p.rect_filled(card.expand(5.0), 0.0, Color32::from_black_alpha(120));
            match self.supcom.texture(ui.ctx(), &maps[at].folder) {
                Some(texture) => { p.image(texture.id(), card, cover(&texture, card), Color32::from_gray((255.0 * light) as u8)); }
                None => { p.rect_filled(card, 0.0, Color32::from_gray(14)); }
            }
            p.rect_stroke(card, 0.0, Stroke::new(1.0, STEEL.gamma_multiply(0.2 + 0.6 * light)), egui::StrokeKind::Inside);
            let named = (1.0 - far * 2.2).max(0.0);
            if named > 0.0 {
                let words = format!("{}  ·  {}", maps[at].scenario.name, supcom::facts(maps[at]));
                let name = p.layout_no_wrap(words, strong((tall * 0.055).clamp(12.0, 16.0)), Color32::PLACEHOLDER);
                let at = pos2(x - name.size().x / 2.0, card.bottom() + 6.0);
                p.galley_with_override_text_color(at, name, CREAM.gamma_multiply(named));
            }
        }
        if !still {
            motion::next_frame(ui.ctx(), std::time::Duration::from_millis(16));
        }
    }

    /// The map in hand as it is painted, as high as the stage, what is known of it beside it, and under that every map of
    /// the import.
    fn map_painted(&mut self, ui: &mut Ui, p: &Painter, rect: Rect, live: bool) {
        let making = self.supcom.making().to_vec();
        let Some(found) = self.supcom.found().filter(|_| !making.is_empty() && live) else {
            return self.maps_pass(ui, p, rect, 0.0, true);
        };
        let progress = self.supcom.progress_at(Tab::Maps);
        let entries: Vec<Option<&Entry>> = making.iter().map(|folder| found.maps.iter().find(|entry| &entry.folder == folder)).collect();
        let at = progress.done.min(entries.len() - 1);
        let raised = if progress.phase == Phase::Installing { Raised::WHOLE } else { Raised::to(self.part_share(ui.ctx(), Tab::Maps)) };
        let large = Rect::from_min_size(rect.min, vec2(rect.height().min(rect.width() * 0.5), rect.height()));
        let art = Art::Picture(self.supcom.texture(ui.ctx(), &making[at]));
        raise(ui, large, raised, |painter, light| {
            let mut painter = painter.clone();
            painter.multiply_opacity(p.opacity());
            art.paint(&painter, large, light);
        });
        told(ui, egui::Id::new(("supcom_painting", at)), large, None);
        // (Its edge runs out into the dark of the stage.)
        widgets::gradient_h(p, Rect::from_min_max(pos2(large.right() - 26.0, large.top()), large.max), Color32::TRANSPARENT, Color32::BLACK);
        let mut words = Rect::from_min_max(pos2(large.right() + space::XL, rect.top() + 14.0), rect.max - vec2(22.0, 14.0));
        if self.sounds.listened().is_some() {
            // (Clear of the button that stops the music.)
            words.min.y += LISTEN;
        }
        if words.width() < 160.0 {
            return;
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(words).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.multiply_opacity(p.opacity());
            ui.spacing_mut().item_spacing.y = 3.0;
            let name = entries[at].map_or(progress.current.as_str(), |entry| entry.scenario.name.as_str());
            widgets::fitted_title(ui, name, (rect.height() * 0.085).clamp(20.0, 32.0), TEXT_BRIGHT);
            if let Some(entry) = entries[at] {
                ui.label(RichText::new(supcom::facts(entry)).font(body(14.0)).color(STEEL));
            }
            ui.add_space(space::S);
            if entries.len() > 1 {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(widgets::caption(n("MAP")));
                    ui.label(RichText::new(tf("{i} of {n}", &[("i", &(at + 1)), ("n", &entries.len())])).font(strong(18.0)).color(CREAM_BRIGHT));
                });
            }
            // All of them at its foot, in what room that takes; the game's own words on this one in what is left between.
            let left = words.bottom() - ui.cursor().top();
            let cells = (entries.len() > 1).then(|| sheet_cells(entries.len(), vec2(words.width(), left * 0.62))).flatten();
            let foot = cells.map_or(0.0, |cells| sheet_height(entries.len(), cells));
            let told = left - foot - 2.0 * space::M;
            if let Some(about) = entries[at].map(|entry| entry.scenario.description.trim()).filter(|about| !about.is_empty() && told > 34.0) {
                ui.add_space(space::S);
                let mut job = egui::text::LayoutJob::single_section(about.to_owned(), egui::TextFormat::simple(body(13.0), TEXT));
                job.wrap = egui::text::TextWrapping { max_width: words.width().min(520.0), max_rows: ((told - space::S) / 17.0).floor().max(1.0) as usize, ..Default::default() };
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                ui.add(egui::Label::new(galley));
            }
            if let Some(cells) = cells {
                let sheet = Rect::from_min_max(pos2(words.left(), words.bottom() - foot), words.max);
                self.maps_sheet(ui, sheet, cells, &making, &entries, at, raised, &progress);
            }
        });
    }

    /// The parts of `tiles` side by side, a plate `across` wide and `tall` high each: a picture, its name and its words
    /// beside it (`shown`: the one on the stage, its lamp lit). What was ticked or unticked, and which is looked at.
    fn part_plates(&mut self, ui: &mut Ui, tall: f32, across: f32, tiles: &[Tile], shown: Option<Tab>) -> (Option<Tab>, Option<Tab>) {
        let origin = ui.cursor().min.round();
        let (mut toggled, mut looked) = (None, None);
        for (at, tile) in tiles.iter().enumerate() {
            let whole = Rect::from_min_size(pos2((origin.x + at as f32 * (across + GAP)).round(), origin.y), vec2(across, tall));
            let picture = Rect::from_min_size(whole.min, vec2(face_width(across), tall));
            let words = Rect::from_min_max(pos2(picture.right() + GAP, whole.top() + MARGIN), whole.max - vec2(MARGIN, 0.0));
            let on = ui.ctx().animate_bool_with_time(egui::Id::new(("supcom_plate", tile.tab.label())), shown == Some(tile.tab), if motion::still(ui.ctx()) { 0.0 } else { 0.25 });
            ui.painter().rect_filled(whole, CornerRadius::ZERO, Color32::from_black_alpha(80 + (60.0 * on) as u8));
            let (pressed, over) = self.part_tile(ui, tile, whole, picture, words, SAID);
            if pressed {
                toggled = Some(tile.tab);
            }
            if over {
                looked = Some(tile.tab);
            }
            // The lamp of the one on the stage, on the side towards it.
            let lamp = Rect::from_min_max(whole.min, pos2(whole.right(), whole.top() + 2.5));
            ui.painter().rect_filled(lamp, CornerRadius::ZERO, LINE.lerp_to_gamma(LIVE, on));
        }
        ui.allocate_rect(Rect::from_min_size(origin, vec2(ui.available_width(), tall)), Sense::hover());
        (toggled, looked)
    }
}

/// How wide each of `count` plates is in `width` (one or two of them do not run its whole length).
fn plate_width(count: usize, width: f32) -> f32 {
    let count = count.max(1) as f32;
    ((width - GAP * (count - 1.0)) / count).min(420.0).floor()
}

/// How wide a plate's picture is, the plate being `across`.
fn face_width(across: f32) -> f32 { if across < 214.0 { NARROW } else { FACE } }

fn words_width(across: f32) -> f32 { (across - face_width(across) - GAP - MARGIN).max(60.0) }

/// Which way the unit that comes `i`th through a gate is turned: they come past the viewer by turns, left and right.
fn side_of(i: usize) -> Turned {
    if i % 2 == 0 { Turned::Left } else { Turned::Right }
}

/// Which way the `i`th of `count` side by side is turned: to the middle.
pub(super) fn turned_in(i: usize, count: usize) -> Turned {
    if 2 * i + 1 < count { Turned::Right } else { Turned::Left }
}

/// How high a unit stands beside the others, in shares of a commander's height: they are not as different in size as they
/// are in the game, or its tanks would be specks beside what crushes them.
pub(super) fn size_beside(standing: &Standing) -> f32 {
    // (A commander's height, and the side of a square as large as its picture, in the game's cells.)
    const COMMANDER: (f32, f32) = (3.15, 2.86);
    let [wide, high] = standing.texture.size().map(|texels| texels as f32 / standing.cell.max(1.0));
    let square = (wide * high).sqrt().max(0.05);
    (high / COMMANDER.0 * (square / COMMANDER.1).powf(-0.6)).clamp(0.2, 1.5)
}

/// A unit `high` points high, its middle on the ground at `foot`.
pub(super) fn stand(p: &Painter, standing: &Standing, foot: Pos2, high: f32, light: Color32) {
    let size = vec2(high * standing.texture.aspect_ratio(), high);
    p.image(standing.texture.id(), Rect::from_min_size(foot - size * standing.foot, size), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), light);
}

/// The shade a unit throws on the ground it stands on, `reach` to each side.
pub(super) fn shade_under(p: &Painter, at: Pos2, reach: f32) {
    const ROUND: usize = 20;
    if reach < 1.0 {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(at, Color32::from_black_alpha(170));
    for i in 0..ROUND {
        let angle = std::f32::consts::TAU * i as f32 / ROUND as f32;
        mesh.colored_vertex(at + vec2(angle.cos() * reach, angle.sin() * reach * 0.2), Color32::TRANSPARENT);
        mesh.add_triangle(0, 1 + i as u32, 1 + ((i + 1) % ROUND) as u32);
    }
    p.add(Shape::mesh(mesh));
}

/// `picture` over `rect`, cut to its shape, its left edge coming out of what is behind it over `soft` points.
fn soft_left(p: &Painter, picture: &TextureHandle, rect: Rect, soft: f32, light: Color32) {
    let uv = cover(picture, rect);
    let mut mesh = Mesh::with_texture(picture.id());
    let middle = if soft > 0.0 { soft / rect.width() } else { 0.0 };
    for (share, light) in [(0.0, if soft > 0.0 { Color32::TRANSPARENT } else { light }), (middle, light), (1.0, light)] {
        let (x, u) = (motion::lerp(rect.left(), rect.right(), share), motion::lerp(uv.left(), uv.right(), share));
        for (y, v) in [(rect.top(), uv.top()), (rect.bottom(), uv.bottom())] {
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv: pos2(u, v), color: light });
        }
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    p.add(Shape::mesh(mesh));
}

/// A sound's loudness over its length (`levels`, 0 to 1000) as bars about the middle of `rect`, those before `heard` (a
/// share of it) lit: all of them alike where nothing is heard.
pub(super) fn wave(p: &Painter, rect: Rect, levels: &[u16], heard: Option<f32>, light: Color32) {
    if levels.is_empty() || rect.width() < 8.0 {
        return;
    }
    // (As many bars as can be told apart.)
    let pitch = (rect.width() / levels.len() as f32).max(4.0);
    let bars = ((rect.width() / pitch) as usize).max(1);
    let wide = (pitch * 0.5).max(1.0);
    let small = Color32::from_rgb(70, 92, 118);
    for i in 0..bars {
        let (from, to) = (i * levels.len() / bars, ((i + 1) * levels.len() / bars).max(i * levels.len() / bars + 1));
        let level = levels[from..to.min(levels.len())].iter().copied().max().unwrap_or(0) as f32 / 1000.0;
        let reach = (rect.height() * 0.5 * (0.03 + 0.97 * level)).max(1.0);
        let x = rect.left() + (i as f32 + 0.5) * rect.width() / bars as f32;
        let on = heard.is_none_or(|heard| (i as f32 + 0.5) / bars as f32 <= heard);
        let colour = if on { SKY.lerp_to_gamma(CREAM, level * 0.7) } else { small } * light;
        let bar = |wide: f32, reach: f32| Rect::from_center_size(pos2(x, rect.center().y), vec2(wide, 2.0 * reach));
        if on {
            p.rect_filled(bar(wide + 3.0, reach + 2.0), CornerRadius::ZERO, colour.gamma_multiply(0.16));
        }
        p.rect_filled(bar(wide, reach), CornerRadius::ZERO, colour);
    }
    p.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, SKY.gamma_multiply(0.35) * light));
}

/// The scope the game is looked for with: its rings and cross, and the beam that sweeps round while it is.
fn scope(ui: &Ui, p: &Painter, rect: Rect, age: f64, looking: bool, still: bool) {
    let (middle, radius) = (pos2(rect.center().x, rect.top() + rect.height() * 0.46), rect.height() * 0.4);
    let green = if looking { NANO } else { STEEL_DIM };
    widgets::soft_glow(p, middle, radius * 0.2, radius * 1.5, green.gamma_multiply(0.05));
    for share in [1.0, 0.68, 0.36] {
        p.circle_stroke(middle, radius * share, Stroke::new(1.0, green.gamma_multiply(0.42)));
    }
    p.hline(egui::Rangef::new(middle.x - radius, middle.x + radius), middle.y, Stroke::new(1.0, green.gamma_multiply(0.22)));
    p.vline(middle.x, egui::Rangef::new(middle.y - radius, middle.y + radius), Stroke::new(1.0, green.gamma_multiply(0.22)));
    for i in 0..72 {
        let way = egui::Vec2::angled(std::f32::consts::TAU * i as f32 / 72.0);
        let inner = if i % 6 == 0 { 0.93 } else { 0.965 };
        p.line_segment([middle + way * radius * inner, middle + way * radius], Stroke::new(1.0, green.gamma_multiply(0.4)));
    }
    if !looking {
        return;
    }
    let turn = if still { -0.9 } else { (age * 1.9).rem_euclid(std::f64::consts::TAU) as f32 };
    // (The beam's glow behind it, going out.)
    const STEPS: usize = 26;
    const TAIL: f32 = 1.25;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, NANO.gamma_multiply(0.22));
    for i in 0..=STEPS {
        let back = i as f32 / STEPS as f32;
        mesh.colored_vertex(middle + egui::Vec2::angled(turn - back * TAIL) * radius, NANO.gamma_multiply(0.34 * (1.0 - back).powi(2)));
        if i > 0 {
            mesh.add_triangle(0, i as u32, i as u32 + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    p.line_segment([middle, middle + egui::Vec2::angled(turn) * radius], Stroke::new(1.5, NANO.gamma_multiply(0.9)));
    // What it comes upon, lit as the beam passes.
    for i in 0..7u32 {
        let (angle, far) = (chance(i * 7 + 2) * std::f32::consts::TAU, 0.2 + 0.7 * chance(i * 13 + 5));
        let since = (turn - angle).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        p.circle_filled(middle + egui::Vec2::angled(angle) * radius * far, 2.4, NANO.gamma_multiply((1.0 - since).powi(3)));
    }
    if !still {
        motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
    }
}

/// The caption over the foot of the stage `rect`, dark enough behind it for any picture: its words on a second line
/// where one is too short for them.
fn captioned(ui: &Ui, p: &Painter, rect: Rect, caption: &Caption) {
    if caption.title.is_empty() && caption.words.is_empty() {
        return;
    }
    let (left, right, foot) = (rect.left() + 18.0, rect.right() - 18.0, rect.bottom() - 11.0);
    let end = widgets::galley(ui, RichText::new(&caption.end).font(strong(14.0)).color(Color32::PLACEHOLDER));
    let room = (right - left - if caption.end.is_empty() { 0.0 } else { end.size().x + 24.0 }).max(60.0);
    let title = widgets::fitted_galley(ui, |size| RichText::new(&caption.title).font(display(size)).color(Color32::PLACEHOLDER), (rect.height() * 0.08).clamp(20.0, 30.0), room, 0.6);
    let mut job = egui::text::LayoutJob::single_section(caption.words.clone(), egui::TextFormat::simple(body(13.5), Color32::PLACEHOLDER));
    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 2, ..Default::default() };
    let words = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let words_tall = if caption.words.is_empty() { 0.0 } else { words.size().y };
    let top = foot - words_tall - title.size().y;
    widgets::gradient_v(p, Rect::from_min_max(pos2(rect.left(), top - 34.0), pos2(rect.right(), top + 8.0)), Color32::TRANSPARENT, Color32::from_black_alpha(168));
    widgets::gradient_v(p, Rect::from_min_max(pos2(rect.left(), top + 8.0), rect.max), Color32::from_black_alpha(168), Color32::from_black_alpha(226));
    p.galley_with_override_text_color(pos2(left, top), title, CREAM_BRIGHT);
    if !caption.words.is_empty() {
        p.galley_with_override_text_color(pos2(left, foot - words_tall), words, TEXT);
    }
    if !caption.end.is_empty() {
        p.galley_with_override_text_color(Align2::RIGHT_BOTTOM.anchor_size(pos2(right, foot), end.size()).min, end, CREAM);
    }
}

/// The faction whose units are being made, by its place among [`FORCES`], from the unit in hand (`side`'s until one is
/// known).
pub(super) fn coming_now(unit: &str, side: Option<&str>) -> usize {
    let force = force_of_unit(unit).or_else(|| crate::supcom_reel::force(side?));
    force.and_then(|force| FORCES.iter().position(|other| other.side == force.side)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFERED: [Tab; 4] = [Tab::Factions, Tab::Music, Tab::Menus, Tab::Maps];

    /// Each part has its turn, one after another and round again; the one looked at stays for as long as it is and its whole
    /// time after; nothing goes on where nothing moves.
    #[test]
    fn each_part_has_its_turn() {
        let mut stage = Stage::default();
        let parts = |stage: &mut Stage, moving: bool, stay: Option<Tab>, times: &[f64]| times.iter().map(|&now| stage.turn(now, &OFFERED, moving, stay).unwrap()).collect::<Vec<_>>();
        assert_eq!(parts(&mut stage, true, None, &[100.0, 106.9, 107.1, 114.0, 114.2, 121.3, 128.4]), [Tab::Factions, Tab::Factions, Tab::Music, Tab::Music, Tab::Menus, Tab::Maps, Tab::Factions]);
        // Looked at out of its turn: there at once, for a minute, and seven seconds after it.
        stage.looked = Some(Tab::Menus);
        assert_eq!(parts(&mut stage, true, None, &[129.0, 150.0, 189.0]), [Tab::Menus; 3]);
        stage.looked = None;
        assert_eq!(parts(&mut stage, true, None, &[195.9, 196.1]), [Tab::Menus, Tab::Maps]);
        // (With reduced motion it stays where it is, however long; the one looked at comes all the same.)
        assert_eq!(parts(&mut stage, false, None, &[300.0, 900.0]), [Tab::Maps; 2]);
        stage.looked = Some(Tab::Music);
        assert_eq!(parts(&mut stage, false, None, &[901.0]), [Tab::Music]);
        stage.looked = None;
        // The theme listened to: once its scene's turn has come it stays.
        assert_eq!(parts(&mut stage, true, Some(Tab::Music), &[901.0, 909.0, 917.0, 990.0]), [Tab::Music; 4]);
        // From the first again.
        stage.begin();
        assert_eq!(parts(&mut stage, true, None, &[1000.0, 1007.1]), [Tab::Factions, Tab::Music]);
        // One no longer offered gives way to the first; one looked at that is not offered is nobody's turn.
        stage.looked = Some(Tab::Factions);
        assert_eq!(stage.turn(1008.0, &[Tab::Menus, Tab::Maps], true, None), Some(Tab::Menus));
        assert_eq!(stage.turn(1009.0, &[Tab::Maps], true, None), Some(Tab::Maps));
        assert_eq!(stage.turn(1010.0, &[], true, None), None);
    }

    /// One scene comes over the other, which goes on meanwhile; with reduced motion it is there at once.
    #[test]
    fn a_scene_comes_over_the_one_before_it() {
        let mut stage = Stage::default();
        let (first, second) = (Scene::Part(Tab::Factions), Scene::Coming(2));
        assert_eq!(stage.show(first, 5.0, false), (5.0, None, 1.0), "nothing before it");
        assert_eq!(stage.show(first, 9.0, false), (5.0, None, 1.0));
        assert_eq!(stage.show(second, 10.0, false), (10.0, Some((first, 5.0)), 0.0));
        let (since, before, come) = stage.show(second, 10.0 + f64::from(TURNS) / 2.0, false);
        assert!(since == 10.0 && before == Some((first, 5.0)) && (come - 0.5).abs() < 0.01, "{come}");
        assert_eq!(stage.show(second, 10.5, false), (10.0, None, 1.0), "whole: the other is gone");
        assert_eq!(stage.show(first, 11.0, true), (11.0, None, 1.0));
    }

    /// The faction whose units come is the one whose unit is in hand, whatever is said of whose turn it is; before the first
    /// is known, that one.
    #[test]
    fn the_units_that_come_are_the_faction_in_hands() {
        let sides = |unit: &str, side: Option<&str>| FORCES[coming_now(unit, side)].side;
        assert_eq!(sides("URL0107", Some("UEF")), "CYBRAN");
        assert_eq!([sides("XSL0401", None), sides("xel0305", None), sides("", Some("AEON"))], ["SERAPHIM", "UEF", "AEON"]);
        assert_eq!([sides("", None), sides("?", Some("ARM"))], ["UEF", "UEF"]);
        assert_eq!([0, 1, 2, 3].map(|i| turned_in(i, 4)), [Turned::Right, Turned::Right, Turned::Left, Turned::Left], "all of them to the middle");
        assert_eq!([0, 1, 2].map(|i| turned_in(i, 3)), [Turned::Right, Turned::Left, Turned::Left]);
    }

    /// Units stand beside each other in the order of their sizes, none a speck, none out of the picture.
    #[test]
    fn units_stand_beside_each_other_by_their_size() {
        let ctx = egui::Context::default();
        // (How wide and high each is, in the game's cells.)
        let size = |wide: f32, high: f32| {
            let texels = [wide, high].map(|cells| (cells * 20.0).max(1.0) as usize);
            size_beside(&Standing { texture: ctx.load_texture("unit", egui::ColorImage::filled(texels, Color32::WHITE), Default::default()), foot: vec2(0.5, 1.0), cell: 20.0 })
        };
        let (bot, tank, commander, monkeylord, colossus) = (size(0.5, 0.75), size(1.3, 0.7), size(2.6, 3.15), size(9.0, 4.0), size(6.0, 10.5));
        assert!((commander - 1.0).abs() < 0.02, "{commander}");
        assert!(tank < bot + 0.2 && bot < commander && commander < colossus, "{bot} {tank} {commander} {colossus}");
        assert!([bot, tank, commander, monkeylord, colossus].iter().all(|high| (0.2..=1.5).contains(high)), "{bot} {tank} {commander} {monkeylord} {colossus}");
        assert!(size(0.01, 0.01) >= 0.2 && size(20.0, 60.0) <= 1.5);
    }

    /// A sound's bars are lit as far as it was heard, all of them where it is only shown; as many as can be told apart.
    #[test]
    fn a_sounds_bars_are_lit_as_far_as_it_was_heard() {
        let ctx = egui::Context::default();
        let bars = |levels: usize, wide: f32, heard: Option<f32>| {
            let output = ctx.run_ui(Default::default(), |ui| {
                wave(ui.painter(), Rect::from_min_size(pos2(10.0, 10.0), vec2(wide, 60.0)), &vec![500; levels], heard, Color32::WHITE);
            });
            let lights = output.shapes.iter().filter(|shape| matches!(shape.shape, Shape::Rect(_))).count();
            output.drop_without_applying_deltas();
            lights
        };
        // (A lit bar has its glow behind it.)
        assert_eq!([None, Some(1.0), Some(0.5), Some(0.0)].map(|heard| bars(20, 200.0, heard)), [40, 40, 30, 20]);
        assert_eq!(bars(1000, 200.0, Some(0.0)), 50);
        assert_eq!((bars(0, 200.0, None), bars(20, 4.0, None)), (0, 0));
    }

    /// Four plates share the width between them; one or two alone do not run its whole length. A narrow plate's picture is a
    /// strip, its words the wider.
    #[test]
    fn the_plates_share_the_width() {
        for width in [700.0, 836.0, 1100.0, 1500.0] {
            for count in 1..=4 {
                let across = plate_width(count, width);
                assert!(count as f32 * across + (count - 1) as f32 * GAP <= width && across <= 420.0, "{count} in {width}: {across}");
                assert!(words_width(across) >= 90.0 && words_width(across) + face_width(across) + GAP + MARGIN <= across + 0.5, "{count} in {width}: {}", words_width(across));
            }
        }
    }
}
