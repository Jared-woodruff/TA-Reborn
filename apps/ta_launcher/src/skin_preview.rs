//! The units a skin is looked at on, turning on their turntables (`turntable`), and the skins' thumbnails, made
//! on a worker with a graphics device of its own. One replaceable request (the details' preview, or the
//! editor's) comes first, and stale work never replaces a newer one's picture; thumbnails queue behind it, each
//! read from the disk cache when it was made before.

use ta_ui::tooltip::TooltipExt as _;
use std::{cell::RefCell, collections::{HashMap, HashSet, VecDeque}, path::{Path, PathBuf}, sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, Ordering}}, thread::JoinHandle, time::{Duration, Instant, SystemTime}};
use egui::{ColorImage, Rect, TextureHandle, TextureOptions, Ui, emath::GuiRounding as _, vec2};
use ta_render::turntable::{Hall, Shot};
use ta_ui::motion;
use ta_ui::i18n::{t, tf};
use crate::skin_editor::SharedPack;
use crate::theme::*;
use crate::widgets;
use super::Reference;

#[path = "preview_pose.rs"]
pub(crate) mod pose;
#[path = "skin_turntable.rs"]
mod turntable;

use turntable::{Layer, Stance, Touch};

/// A thumbnail's picture (pixels): as a card's well, three by two.
const THUMB_SIZE: [usize; 2] = [384, 256];
/// How large the units are drawn for a thumbnail (pixels), before they are brought down to it.
const THUMB_SIDE: u32 = 384;
/// The turns a thumbnail's units are seen at (radians, as the preview's): yours three quarters
/// on, facing right; theirs the same from its other side, facing left: face to face.
const THUMB_YAWS: [f32; 2] = [0.35, -1.68];
/// Where a thumbnail's units stand: the middle of each one's outline, and the most it may span,
/// as shares of the picture's width and height. Yours in front, lower at the left; theirs behind
/// it, higher at the right.
const THUMB_PLACES: [([f32; 2], [f32; 2]); 2] = [([0.33, 0.6], [0.56, 0.58]), ([0.68, 0.41], [0.52, 0.52])];
/// The most a unit's picture is enlarged to fill its place (beyond, it blurs).
const THUMB_GROW: f32 = 1.4;
/// Under a thumbnail (its picture has no alpha on disk): the card's well.
const WELL: [u8; 3] = [9, 10, 8];
/// How long a thumbnail no card has shown is kept: off the page, or scrolled out of sight, its
/// texture is let go (read again from the disk cache when it is wanted again).
const THUMB_UNUSED: Duration = Duration::from_secs(30);
/// The thumbnails' disk cache: a picture not used for this many days goes, and past this many
/// pictures the least recently used do.
const CACHE_DAYS: u64 = 60;
const CACHE_FILES: usize = 1000;
/// How long the worker, with nothing to draw, keeps its graphics device and the game's data. A
/// preview on the page keeps them for longer: paused, or still with reduced motion, it shows its
/// next angle or colour at once, where opening a device again took one to three seconds.
const KEPT: Duration = Duration::from_secs(20);
const KEPT_SHOWN: Duration = Duration::from_secs(300);
/// How many times the pixels a picture of the turntables has that is as fine as can be. (On a card that does
/// not keep up they are coarser while they move, and on one too slow for that they move only as the player
/// moves them: `crate::relief::Pace`.)
const FINER: f32 = 4.0;
/// The first picture being this long in coming (seconds), the page says what it waits for.
const SAID_AFTER: f64 = 0.8;

/// What the preview paints the units with.
pub enum Paint {
    /// An installed or built-in skin: its id, its name as the player knows it, and its files'
    /// version (`ta_skins::Entry::version`: another, and it is read again).
    Saved { id: String, name: String, version: u64 },
    /// The editor's skin: its models made again when `revision` changes, its livery painted live.
    Editing { pack: Arc<SharedPack>, serial: u64, revision: u64, livery: Option<ta_skins::Livery>, name: String },
}

/// A unit the preview can show.
#[derive(Clone, Debug)]
pub struct UnitChoice {
    pub name: String,
    pub display: String,
    pub arm: bool,
}

/// A unit's textures a skin may repaint, each with a small picture of its own paint.
pub struct Slot {
    pub unit: String,
    pub display: String,
    pub textures: Vec<(String, TextureHandle)>,
}

/// What a preview shows: the game's data (`source`, as of the library's `revision`), the skin
/// (an id at its files' `version`, or the editor's at its `textures` revision) and the units, in
/// Reborn's style or TA's own.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key { source: String, root: PathBuf, skin: String, revision: u64, textures: u64, version: u64, units: [String; 2], reborn: bool }

impl Key {
    /// The game's data it is made from.
    fn data(&self) -> String { data_key(&self.source, self.revision) }
}

/// The game's data a picture is made from, as of the library's revision.
fn data_key(source: &str, revision: u64) -> String { format!("{source}#{revision}") }

enum Painting {
    Saved,
    Editing { pack: Arc<SharedPack>, livery: Option<ta_skins::Livery> },
}

/// A picture of the turntables to make: `size` pixels across and high, each of `fine` times `fine`.
struct Request { key: Key, reference: Reference, shot: Shot, size: [usize; 2], fine: u32, paint: Painting,
    /// Woken once it is there (where the page's next frame does not come by itself soon enough).
    wake: Option<egui::Context> }

/// A unit's slots as the worker finds them: its name, its display name, its textures' names
/// and pictures.
type SlotImages = Vec<(String, String, Vec<(String, ColorImage)>)>;

struct Pictures { image: ColorImage, shot: Shot, names: Vec<String>, slots: Arc<SlotImages>, units: Arc<Vec<UnitChoice>>,
    /// How tall the units are (`Shot::tall`).
    tall: f32,
    /// How long it took to draw (not a skin's first, for which all is made ready).
    took: Option<Duration> }
struct Reply { key: Key, pictures: Result<Pictures, String> }

/// The picture last asked for: with nothing of it changed, no other is.
#[derive(PartialEq)]
struct Asked { key: Key, livery: Option<ta_skins::Livery>, shot: Shot, size: [usize; 2], fine: u32 }

struct Thumb { key: String, skin: String, revision: u64, root: PathBuf, reference: Reference, cache: PathBuf }

#[derive(Default)]
struct Shared {
    request: Mutex<Option<Request>>,
    reply: Mutex<Option<Reply>>,
    thumbs: Mutex<VecDeque<Thumb>>,
    made: Mutex<Vec<(String, Result<ColorImage, String>)>>,
    /// Where to ask for a repaint when a thumbnail is made.
    ctx: Mutex<Option<egui::Context>>,
    ready: Condvar,
    stop: AtomicBool,
    /// The disk cache has been kept in bounds (once a session, before the first thumbnail).
    pruned: AtomicBool,
    /// The player asked to try again: the worker may open a graphics device again after one
    /// failed (`State::broken`).
    retry: AtomicBool,
    /// A preview was on the page in the last frame drawn, for somebody to see ([`KEPT_SHOWN`]).
    shown: AtomicBool,
}

#[derive(Default)]
pub struct Preview {
    shared: Option<Arc<Shared>>,
    worker: Option<JoinHandle<()>>,
    key: Option<Key>,
    /// How the turntables stand, since when, and as the last picture of them has them.
    stance: Stance,
    moved: f64,
    drawn: Option<Shot>,
    /// When the two were last asked to change places.
    changed: Option<f64>,
    /// The player has turned one: it need not be said any more that they can be.
    known: bool,
    /// The pictures on the page, the newest on top.
    layers: Vec<Layer>,
    asked: Option<Asked>,
    waiting: bool,
    pace: crate::relief::Pace,
    names: Vec<String>,
    error: Option<String>,
    /// Since when a first picture is awaited.
    begun: Option<f64>,
    visible: bool,
    /// What its page takes of the picture's foot at its end, past the unit's name ([`Self::FOOT`]).
    pub aside: f32,
    /// Nobody sees it, whatever page is up ([`Preview::set_unseen`]).
    unseen: bool,
    slots: Vec<Slot>,
    slots_from: Option<Arc<SlotImages>>,
    units: Arc<Vec<UnitChoice>>,
    /// The thumbnails made, each with when a card last showed it.
    thumbs: HashMap<String, (TextureHandle, Instant)>,
    thumbs_asked: HashSet<String>,
    failed: HashSet<String>,
}

impl Preview {
    /// How far over the picture's lower edge the middle of its foot is: of the unit's name, and of what its page
    /// sets beside it.
    pub const FOOT: f32 = 25.5;

    /// A picture lower than this is no more than the unit: its name is left out, and what its page has to set there
    /// keeps to its foot.
    pub const LOW: f32 = 150.0;

    /// Visibility belongs to this frame. A wide details pane can disappear when
    /// the library reflows, without another call to `show` to clear the flag. The thumbnails no
    /// card has shown for a while are let go (the page left, or scrolled past them).
    pub fn begin_frame(&mut self) {
        if let Some(shared) = &self.shared { shared.shown.store(self.visible && !self.unseen, Ordering::Relaxed); }
        self.visible = false;
        self.release_unused(Instant::now());
    }

    /// Whether nobody sees the preview whatever page is up: the window minimised, or the game
    /// running. What the worker holds then goes as soon as off the page. (From `logic`: no frame
    /// is drawn of a minimised window.)
    pub fn set_unseen(&mut self, unseen: bool) {
        self.unseen = unseen;
        if unseen && let Some(shared) = &self.shared { shared.shown.store(false, Ordering::Relaxed); }
    }

    #[cfg(test)]
    pub(crate) fn is_unseen(&self) -> bool { self.unseen }

    /// Lets go of the thumbnails no card has shown since `now` less [`THUMB_UNUSED`].
    fn release_unused(&mut self, now: Instant) {
        let unused: Vec<String> = self.thumbs.iter().filter(|(_, (_, used))| now.saturating_duration_since(*used) >= THUMB_UNUSED).map(|(key, _)| key.clone()).collect();
        for key in unused {
            self.thumbs.remove(&key);
            self.thumbs_asked.remove(&key);
        }
    }

    /// The thumbnails that could not be made are tried again when next wanted (the library looked
    /// at again).
    pub fn forget_failures(&mut self) {
        let failed = std::mem::take(&mut self.failed);
        self.thumbs_asked.retain(|key| !failed.contains(key));
    }

    /// Whether what is on the page is there: the skin's own picture, as last asked for (or word of why not), and
    /// every thumbnail.
    pub fn ready(&self) -> bool {
        let shown = !self.waiting && self.layers.last().is_some_and(|top| Some(&top.key) == self.key.as_ref());
        (!self.visible || self.error.is_some() || shown) && self.thumbnails_idle()
    }

    /// Brings one side's unit forward (0 the Arm's, 1 the Core's), where it is not in front.
    pub fn bring(&mut self, side: usize) {
        if self.names.len() > 1 && !self.stance.moves() && self.stance.front() != side.min(1) { self.stance.step(0.0, &Touch { change: true, ..Touch::default() }, false, false); }
    }

    /// Whether every thumbnail asked for is made (or could not be).
    pub fn thumbnails_idle(&self) -> bool {
        self.thumbs_asked.iter().all(|key| self.thumbs.contains_key(key) || self.failed.contains(key))
    }

    /// The units the preview can show (known once it has shown one).
    pub fn units(&self) -> &[UnitChoice] { &self.units }

    /// The shown units' textures a skin may repaint.
    pub fn slots(&self) -> &[Slot] { &self.slots }

    /// `paint` on two units (`units`: Arm's and Core's, empty for the usual examples) on their turntables, in
    /// `rect`, a part of a screen (whose steel its page draws over it): the one in front turning, and named at its
    /// foot. `held`: they stand as they first do (captures).
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, reference: Reference, root: PathBuf, paint: Paint, revision: u64, units: &[String; 2], held: bool) {
        let source = source_key(&reference);
        let installed = reference.game_dir.is_some();
        let (skin, painting, livery, textures, version, spoken) = match paint {
            Paint::Saved { id, name, version } => (id, Painting::Saved, None, 0, version, name),
            Paint::Editing { pack, serial, revision: textures, livery, name } => (format!("<editing:{serial}>"), Painting::Editing { pack, livery: livery.clone() }, livery, textures, 0, name),
        };
        let key = Key { source, root, skin, revision, textures, version, units: units.clone(), reborn: reference.reborn };
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let still = held || motion::still(&ctx);
        let rect = rect.round_ui();
        let inner = rect;
        if self.key.as_ref() != Some(&key) {
            // (The last picture stays until this one's is there, which shows the units standing just as they do
            // in that.)
            self.key = Some(key.clone());
            (self.error, self.waiting) = (None, false);
            if let Some(shot) = &self.drawn { self.stance.back_to(shot); }
        }
        self.poll(&ctx, now, still);
        let there = !self.layers.is_empty();
        let pair = there && self.names.len() > 1;

        // Dragged, the unit in front turns with the pointer; a click on the other brings it forward (as Enter and
        // Space do), a double click sets them as they first stood; the arrow keys turn it.
        let id = ui.id().with("unit_skin_preview");
        let response = ui.interact(inner, id, egui::Sense::click_and_drag());
        // Named image (by the skin's name, not its id): decorative rotation never floods the
        // accessibility live region.
        let name = tf("Live unit preview: {skin}", &[("skin", &spoken)]);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, name.clone()));
        let stands = pair.then(|| Hall::new(inner.width() / inner.height()));
        let drawn = self.drawn.unwrap_or_else(|| self.stance.shot());
        let at_other = |at: egui::Pos2| stands.is_some_and(|hall| {
            // (Nearer to the one behind than to the one in front, which stands before it.)
            let off = |which: usize| {
                let [left, top, right, bottom] = hall.stand_at(&drawn, which);
                let at = (at - inner.min) / inner.size();
                vec2((at.x * 2.0 - left - right) / (right - left).max(1e-3), (at.y * 2.0 - top - bottom) / (bottom - top).max(1e-3)).length()
            };
            let front = self.stance.front();
            off(1 - front) < off(front).min(1.0)
        });
        // (What stops it, in the corner opposite the kinds' rack, level with it: pointed at, the one behind it is not.)
        let mark = (there && !motion::reduced(&ctx) && !self.pace.stands()).then(|| Rect::from_center_size(egui::pos2(rect.right() - 27.0, rect.top() + 27.0), vec2(28.0, 28.0)));
        let pointed = !response.dragged() && response.hover_pos().is_some_and(|at| !mark.is_some_and(|mark| mark.contains(at)) && at_other(at));
        let lately = self.changed.is_some_and(|at| now - at < 0.6);
        let mut touch = Touch {
            drag: (response.dragged() && !response.drag_started()).then(|| response.drag_delta()),
            let_go: response.drag_stopped().then(|| ctx.input(|i| i.pointer.velocity())),
            at_other: pointed,
            change: pair && !lately && if response.clicked_by(egui::PointerButton::Primary) { pointed } else { response.clicked() },
            turn: 0.0,
            straighten: response.double_clicked() && !pointed && !lately,
        };
        if response.has_focus() {
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            let presses = ui.input_mut(|i| [egui::Key::ArrowRight, egui::Key::ArrowLeft].map(|key| i.count_and_consume_key(egui::Modifiers::NONE, key) as f32));
            touch.turn = (presses[0] - presses[1]) * turntable::KEY_TURNS;
        }
        if touch.change { self.changed = Some(now); }
        self.known |= touch.drag.is_some() || touch.turn != 0.0;
        let visible = ui.is_rect_visible(rect);
        self.visible = visible;
        // (Left to themselves they move a picture at a time, as far apart as the card can well do.)
        let apart = 1.0 / self.pace.rate();
        let still = still || self.pace.stands();
        let touched = touch.drag.is_some() || touch.let_go.is_some() || touch.change || touch.straighten || touch.turn != 0.0 || touch.at_other != (self.stance.shot().behind > 0.5);
        let busy = touched || self.stance.moves();
        let waits = turntable::coming(&self.layers, now) || self.layers.last().is_none_or(|top| top.key != key);
        let dt = now - self.moved;
        if !held && ctx.current_pass_index() == 0 && (busy || dt >= apart - 0.004) {
            self.stance.step(dt.clamp(0.0, 0.1) as f32, &touch, still, waits);
            self.moved = now;
        }
        let turning = !still && self.stance.turns();

        // The next picture, where it is another than the last.
        let size = crate::relief::pixels(inner.size(), ctx.pixels_per_point());
        let fine = if self.pace.coarse() && (busy || turning) { 1 } else { 2 };
        let asked = Asked { key: key.clone(), livery, shot: self.stance.shot(), size, fine };
        if visible && self.error.is_none() && !self.waiting && self.asked.as_ref() != Some(&asked) {
            if !installed {
                self.error = Some(t("Choose your Total Annihilation installation on PLAY to preview units.").into());
            } else {
                let paced = turning && !busy && !waits;
                self.submit(Request { key, reference, shot: asked.shot, size, fine, wake: (!paced).then(|| ctx.clone()), paint: painting });
                self.asked = Some(asked);
            }
        }
        if visible && self.error.is_none() {
            if self.stance.moves() || turntable::coming(&self.layers, now) { ctx.request_repaint(); }
            else if turning && there { motion::next_frame(&ctx, Duration::from_secs_f64(apart)); }
        }

        let painter = ui.painter_at(rect);
        turntable::paint(&ctx, &painter, inner, &self.layers, now);
        // Under it all the unit in front by its name, and what stops it.
        if there {
            let foot = Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - 40.0), inner.max);
            painter.add(ta_ui::metal::vgrad(foot, egui::Color32::TRANSPARENT, egui::Color32::from_black_alpha(150)));
        }
        painter.add(ta_ui::metal::shade_inside(inner, 13.0, 0.75));
        // (Not in a picture so low that it would lie on the unit.)
        if there && inner.height() >= Self::LOW && let Some(name) = self.names.get(self.stance.front()) {
            let mut words = egui::text::LayoutJob::simple(name.clone(), strong(13.0), TEXT, (inner.width() - self.aside - 32.0).max(1.0));
            words.wrap.max_rows = 1;
            words.wrap.break_anywhere = true;
            let words = painter.layout_job(words);
            painter.galley(egui::pos2(inner.left() + 16.0, rect.bottom() - Self::FOOT - words.size().y * 0.5), words, TEXT);
        }
        widgets::focus_ring(ui, &response, inner.shrink(9.0));
        if let Some(mark) = mark {
            let (glyph, label) = if self.stance.stopped { (widgets::Glyph::Play, t("Rotate preview")) } else { (widgets::Glyph::Stop, t("Pause preview")) };
            let stop = ui.interact(mark, id.with("stop"), egui::Sense::click());
            stop.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
            if stop.clicked() { self.stance.stopped = !self.stance.stopped; }
            let hot = stop.hovered() || stop.has_focus();
            painter.add(ta_ui::metal::slab_slim(&ctx, mark, ta_ui::metal::Slab::Plain, if hot { 1.0 } else { 0.0 }, stop.is_pointer_button_down_on()));
            widgets::paint_glyph(&painter, glyph, mark.center(), 0.7, if hot { CREAM_BRIGHT } else { CREAM });
            widgets::focus_ring(ui, &stop, mark.shrink(3.0));
            stop.hover_tip(label);
        }
        if there && self.error.is_none() {
            if pointed {
                let other = self.names.get(1 - self.stance.front()).cloned().unwrap_or_default();
                response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(tf("{unit}: click to bring it forward", &[("unit", &other)]));
            } else if response.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            } else {
                let response = response.on_hover_cursor(egui::CursorIcon::Grab);
                if !self.known { response.hover_tip(t("Drag to turn the unit; double-click to set it straight.")); }
            }
        }
        // What is wrong, over the last picture where there is one; or, the first long in coming, what is awaited.
        let begun = if there { None } else { Some(*self.begun.get_or_insert(now)) };
        self.begun = begun;
        // (Its link in a part of its own, there or not: what stands under the picture stays where it is, and who it is.)
        let mut own = ui.new_child(egui::UiBuilder::new().id_salt("failed").max_rect(inner).layout(egui::Layout::top_down(egui::Align::Center)));
        if let Some(error) = self.error.clone() {
            if there { painter.rect_filled(inner, 0.0, egui::Color32::from_black_alpha(178)); }
            // (Without the game there is nothing to try again: the message says where to choose it.)
            let link = if installed { 30.0 } else { 0.0 };
            // As much of it as there is the height for between the kinds' rack and the foot; all of it in its tip.
            const KEPT: f32 = 42.0;
            let line = ui.fonts_mut(|fonts| fonts.row_height(&body(14.0)));
            let mut words = egui::text::LayoutJob::simple(error.clone(), body(14.0), CREAM, (inner.width() - 32.0).max(1.0));
            words.halign = egui::Align::Center;
            words.wrap.max_rows = ((inner.height() - 2.0 * KEPT - link) / line).floor().max(1.0) as usize;
            let words = painter.layout_job(words);
            let (size, top) = (words.size(), inner.center().y - (words.size().y + link) * 0.5);
            let said = ui.interact(Rect::from_center_size(egui::pos2(inner.center().x, top + size.y * 0.5), size), id.with("failed"), egui::Sense::hover());
            said.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &error));
            if words.elided { said.hover_tip(&error); }
            painter.galley(egui::pos2(inner.center().x, top), words, CREAM);
            if installed {
                own.add_space(top + size.y + 6.0 - inner.top());
                if widgets::text_link(&mut own, "Retry preview").clicked() { self.retry(); }
            }
        } else if let Some(begun) = begun {
            if now - begun >= SAID_AFTER {
                painter.text(inner.center(), egui::Align2::CENTER_CENTER, t("Loading unit preview…"), body(14.0), STEEL);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64((SAID_AFTER - (now - begun)).max(0.01)));
            }
        }
    }

    /// The thumbnail of the skin `id` at its files' `version` (`revision`: the library's game
    /// data's), asked for once and made on the worker; none until it is made. Also whether it
    /// could not be.
    #[allow(clippy::too_many_arguments)]
    pub fn thumbnail(&mut self, ctx: &egui::Context, id: &str, version: u64, revision: u64, root: PathBuf, reference: &Reference, cache: PathBuf) -> (Option<TextureHandle>, bool) {
        let key = format!("{id}#{version}#{}#{revision}", style(reference.reborn));
        if let Some((texture, used)) = self.thumbs.get_mut(&key) {
            *used = Instant::now();
            return (Some(texture.clone()), false);
        }
        if self.failed.contains(&key) { return (None, true); }
        if reference.game_dir.is_none() { return (None, true); }
        if self.thumbs_asked.insert(key.clone()) {
            if !self.start() { self.failed.insert(key); return (None, true); }
            let shared = self.shared.as_ref().expect("started above");
            *shared.ctx.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx.clone());
            shared.thumbs.lock().unwrap_or_else(|e| e.into_inner()).push_back(Thumb { key, skin: id.to_string(), revision, root, reference: reference.clone(), cache });
            let _pending = shared.request.lock().unwrap_or_else(|e| e.into_inner());
            shared.ready.notify_one();
        }
        (None, false)
    }

    /// Takes the thumbnails made since, and forgets those made from the game's data as it was
    /// before (`revision`: the install or the mods changed).
    pub fn poll_thumbnails(&mut self, ctx: &egui::Context, revision: u64) {
        self.take_thumbnails(ctx);
        let current = format!("#{revision}");
        if self.thumbs.keys().chain(&self.failed).chain(&self.thumbs_asked).any(|key| !key.ends_with(&current)) {
            self.thumbs.retain(|key, _| key.ends_with(&current));
            self.failed.retain(|key| key.ends_with(&current));
            self.thumbs_asked.retain(|key| key.ends_with(&current));
            if let Some(shared) = &self.shared {
                shared.thumbs.lock().unwrap_or_else(|e| e.into_inner()).retain(|thumb| thumb.key.ends_with(&current));
            }
        }
    }

    /// The thumbnails made since (wherever the preview shows: the editor's too).
    fn take_thumbnails(&mut self, ctx: &egui::Context) {
        let made = self.shared.as_ref().map(|shared| std::mem::take(&mut *shared.made.lock().unwrap_or_else(|e| e.into_inner()))).unwrap_or_default();
        for (key, picture) in made {
            match picture {
                Ok(image) => { self.thumbs.insert(key.clone(), (ctx.load_texture(format!("skin thumbnail {key}"), image, TextureOptions::LINEAR), Instant::now())); }
                Err(error) => { log::warn!("skin thumbnail {key}: {error}"); self.failed.insert(key); }
            }
        }
    }

    fn retry(&mut self) {
        self.error = None;
        if let Some(shared) = &self.shared { shared.retry.store(true, Ordering::Relaxed); }
        // An old image can remain after a later GPU/readback failure. A paused or reduced-
        // motion preview still needs a fresh request when the player explicitly retries.
        (self.asked, self.waiting) = (None, false);
    }

    /// The worker, started when first wanted. False when it could not start.
    fn start(&mut self) -> bool {
        if self.shared.is_some() { return true; }
        let shared = Arc::new(Shared::default());
        let worker_shared = shared.clone();
        match std::thread::Builder::new().name("skin preview".into()).spawn(move || worker(worker_shared)) {
            Ok(worker) => { self.shared = Some(shared); self.worker = Some(worker); true }
            Err(error) => { self.error = Some(tf("Could not start the unit preview: {error}", &[("error", &error)])); false }
        }
    }

    fn submit(&mut self, request: Request) {
        if !self.start() { return; }
        let shared = self.shared.as_ref().expect("started above");
        *shared.request.lock().unwrap_or_else(|e| e.into_inner()) = Some(request);
        self.waiting = true;
        shared.ready.notify_one();
    }

    fn poll(&mut self, ctx: &egui::Context, now: f64, still: bool) {
        self.take_thumbnails(ctx);
        let reply = self.shared.as_ref().and_then(|s| s.reply.lock().unwrap_or_else(|e| e.into_inner()).take());
        // (Another's than the last asked for: that is still to come.)
        if let Some(reply) = reply.filter(|reply| self.key.as_ref() == Some(&reply.key)) {
            self.waiting = false;
            self.take_in(ctx, reply, now, still);
        }
        turntable::tidy(&mut self.layers, now);
    }

    /// A picture of the skin being shown, in the place of its last or over the one before.
    fn take_in(&mut self, ctx: &egui::Context, reply: Reply, now: f64, still: bool) {
        match reply.pictures {
            Ok(pictures) => {
                // (Judged as they are while they move: one at rest is as fine as can be.)
                if let Some(took) = pictures.took && self.asked.as_ref().is_some_and(|asked| (asked.fine == 1) == self.pace.coarse()) {
                    self.pace.saw_one_of_two(now, took, FINER);
                }
                self.drawn = Some(pictures.shot);
                self.names = pictures.names;
                // (The first there is comes out of the dark as it should be.)
                self.stance.meet(pictures.tall, still || self.layers.is_empty());
                match self.layers.last_mut().filter(|top| top.key == reply.key) {
                    Some(top) => top.texture.set(pictures.image, TextureOptions::LINEAR),
                    None => {
                        let texture = ctx.load_texture("unit skin preview", pictures.image, TextureOptions::LINEAR);
                        let layer = Layer::over(&self.layers, reply.key, texture, now, still);
                        self.layers.push(layer);
                    }
                }
                if self.slots_from.as_ref().is_none_or(|from| !Arc::ptr_eq(from, &pictures.slots)) {
                    self.slots = pictures.slots.iter().map(|(unit, display, textures)| Slot {
                        unit: unit.clone(), display: display.clone(),
                        textures: textures.iter().map(|(name, image)| (name.clone(), ctx.load_texture(format!("unit texture {name}"), image.clone(), TextureOptions::NEAREST))).collect(),
                    }).collect();
                    self.slots_from = Some(pictures.slots);
                }
                self.units = pictures.units;
            }
            Err(error) => { log::warn!("skin preview: {error}"); self.error = Some(tf("Preview unavailable: {error}", &[("error", &error)])); }
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        if let Some(shared) = &self.shared {
            // Hold the condition mutex while changing its predicate: otherwise shutdown
            // can notify between the worker's predicate check and its wait.
            let _pending = shared.request.lock().unwrap_or_else(|e| e.into_inner());
            shared.stop.store(true, Ordering::Relaxed);
            shared.ready.notify_one();
        }
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}

fn source_key(reference: &Reference) -> String {
    let mods: Vec<_> = reference.available.iter().filter(|m| reference.enabled.contains(&m.manifest.id))
        .map(|m| (&m.path, &m.manifest.id, &m.manifest.version, &m.manifest.rename)).collect();
    format!("{:?}|{:?}|{mods:?}", reference.game_dir, reference.enabled)
}

/// The units shown where none is asked for: the side, its unit.
const EXAMPLES: [(&str, &str); 2] = [("ARM", "ARMSTUMP"), ("CORE", "CORRAID")];

struct Source {
    /// What it was read from.
    reference: Reference,
    /// The models and scripts of the usual examples and of the units shown so far, by path ([`Files`]).
    files: RefCell<HashMap<String, Option<Arc<Vec<u8>>>>>,
    palette: ta_formats::image::Palette,
    units: Vec<ta_data::UnitDef>,
    gafs: Vec<ta_formats::gaf::Gaf>,
    /// Each texture's place among the GAFs, by lower-case name: its file, its entry.
    textures: HashMap<String, (usize, usize)>,
    choices: Arc<Vec<UnitChoice>>,
}

impl Source {
    /// A texture's frame count (none for one the install lacks).
    fn frames(&self, name: &str) -> Option<u32> {
        let &(gaf, entry) = self.textures.get(&name.to_ascii_lowercase())?;
        Some(self.gafs[gaf].entries[entry].frames.len() as u32)
    }

    /// A small picture of a texture's paint (its first frame).
    fn picture(&self, name: &str) -> ColorImage {
        const SIDE: usize = 24;
        let mut picture = ColorImage::filled([SIDE, SIDE], egui::Color32::from_gray(40));
        let Some(&(gaf, entry)) = self.textures.get(&name.to_ascii_lowercase()) else { return picture };
        let Some(frame) = self.gafs[gaf].entries[entry].frames.first() else { return picture };
        let image = &frame.image;
        if image.width == 0 || image.height == 0 { return picture; }
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (sx, sy) = (x * image.width as usize / SIDE, y * image.height as usize / SIDE);
                let [r, g, b] = self.palette.rgb(image.pixels[sy * image.width as usize + sx]);
                picture.pixels[y * SIDE + x] = egui::Color32::from_rgb(r, g, b);
            }
        }
        picture
    }
}

/// The game mounted with the mods that are on, to read from and let go of at once: Windows neither
/// moves nor removes a folder with an open file in it, and a mount holds every archive of the mods
/// (held for the page's whole visit, no mod could be updated in the meantime). Once no mod's folder
/// is being moved.
fn mount(reference: &Reference, shared: &Shared) -> anyhow::Result<ta_vfs::Vfs> {
    use anyhow::{Context, anyhow, ensure};
    let game_dir = reference.game_dir.as_deref().context(t("Choose your Total Annihilation installation on PLAY to preview units."))?;
    while ta_vfs::package::replacing() {
        ensure!(!shared.stop.load(Ordering::Relaxed), "preview closed");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mounted = ta_vfs::mods::mount_enabled(Some(game_dir), ta_vfs::builtin_dir().as_deref(), &reference.enabled, &reference.available);
    mounted.install.map_err(|error| anyhow!(tf("The game's files could not be read: {error}", &[("error", &error)])))?;
    mounted.mods.map_err(|error| anyhow!(tf("The mods that are on could not be read: {error}", &[("error", &error)])))?;
    Ok(mounted.vfs)
}

fn load_source(reference: &Reference, shared: &Shared) -> anyhow::Result<Source> {
    loop {
        if let Some(source) = read_source(reference, shared)? { return Ok(source); }
    }
}

/// [`load_source`], in one go: `None` where a mod's folder was to be moved meanwhile, for which it
/// lets go of the mods.
fn read_source(reference: &Reference, shared: &Shared) -> anyhow::Result<Option<Source>> {
    use anyhow::{Context, anyhow, ensure};
    let vfs = mount(reference, shared)?;
    let palette = vfs.read("palettes/palette.pal").map_err(anyhow::Error::from).and_then(|bytes| Ok(ta_formats::image::Palette::parse(&bytes)?))
        .map_err(|error| anyhow!(tf("The game's palette could not be read: {error}", &[("error", &error)])))?;
    let mut units = Vec::new();
    for path in vfs.list("units", Some("fbi"), false) {
        ensure!(!shared.stop.load(Ordering::Relaxed), "preview closed");
        if ta_vfs::package::replacing() { return Ok(None); }
        if let Some(data) = vfs.read_opt(&path) {
            let doc = ta_formats::tdf::parse_bytes(&data);
            if let Some(unit) = doc.section("UNITINFO").and_then(ta_data::UnitDef::from_tdf) { units.push(unit); }
        }
    }
    let mut gafs = Vec::new();
    let mut budget = 256usize << 20;
    for path in vfs.list("textures", Some("gaf"), false) {
        ensure!(!shared.stop.load(Ordering::Relaxed), "preview closed");
        if ta_vfs::package::replacing() { return Ok(None); }
        if let Some(data) = vfs.read_opt(&path) && let Ok(gaf) = ta_formats::gaf::Gaf::parse(&data) {
            let size: usize = gaf.entries.iter().flat_map(|e| &e.frames).map(|f| f.image.pixels.len() * 2).sum();
            budget = budget.checked_sub(size).context(t("The game's textures are too large to preview."))?;
            gafs.push(gaf);
        }
    }
    let mut textures = HashMap::new();
    for (g, gaf) in gafs.iter().enumerate() {
        for (e, entry) in gaf.entries.iter().enumerate() {
            textures.entry(entry.name.to_ascii_lowercase()).or_insert((g, e));
        }
    }
    let mut choices: Vec<UnitChoice> = units.iter()
        .filter(|u| (u.side.eq_ignore_ascii_case("ARM") || u.side.eq_ignore_ascii_case("CORE")) && vfs.exists(&format!("objects3d/{}.3do", u.object)))
        .map(|u| UnitChoice { name: u.name.clone(), display: u.display_name.clone(), arm: u.side.eq_ignore_ascii_case("ARM") }).collect();
    choices.sort_by_key(|choice| (choice.display.to_lowercase(), choice.name.clone()));
    // (The examples' own files while the game is mounted: the first picture is of them.)
    let files = units.iter().filter(|u| EXAMPLES.iter().any(|(_, name)| u.name.eq_ignore_ascii_case(name)))
        .flat_map(|u| std::iter::once(format!("objects3d/{}.3do", u.object)).chain(u.script_paths()))
        .map(|path| { let bytes = vfs.read_opt(&path).map(Arc::new); (path, bytes) }).collect();
    Ok(Some(Source { reference: reference.clone(), files: RefCell::new(files), palette, units, gafs, textures, choices: Arc::new(choices) }))
}

/// The files of the units being made ready: those a [`Source`] has read, and those it has not, for
/// which the game is mounted until this goes.
struct Files<'a> { source: &'a Source, shared: &'a Shared, game: Option<ta_vfs::Vfs> }

impl Files<'_> {
    fn read(&mut self, path: &str) -> anyhow::Result<Option<Arc<Vec<u8>>>> {
        if let Some(read) = self.source.files.borrow().get(path) { return Ok(read.clone()); }
        if self.game.is_none() { self.game = Some(mount(&self.source.reference, self.shared)?); }
        let bytes = self.game.as_ref().and_then(|game| game.read_opt(path)).map(Arc::new);
        self.source.files.borrow_mut().insert(path.to_string(), bytes.clone());
        Ok(bytes)
    }
}

/// The units a preview shows, one a side: those `wanted` (by name, when there are), else a
/// pack's own unit overrides first, then the usual examples. With their names and slots.
fn subjects(source: &Source, pack: &ta_skins::Pack, wanted: &[String; 2], shared: &Shared) -> anyhow::Result<(Vec<ta_render::preview::PreviewModel>, Vec<String>, SlotImages)> {
    use anyhow::ensure;
    let mut files = Files { source, shared, game: None };
    let mut models = Vec::new();
    let mut names = Vec::new();
    let mut slots = Vec::new();
    for ((side, preferred), wanted) in EXAMPLES.into_iter().zip(wanted) {
        let mut candidates: Vec<_> = source.units.iter().filter(|u| u.side.eq_ignore_ascii_case(side)).collect();
        // A pack's unit overrides take precedence over the usual examples, so custom paint
        // is visible even when its author paints only one particular bot or vehicle.
        candidates.sort_by_key(|u| (!u.name.eq_ignore_ascii_case(wanted), !pack.manifest.units.contains_key(&u.name.to_ascii_lowercase()), !u.name.eq_ignore_ascii_case(preferred), &u.name));
        for unit in candidates {
            let path = format!("objects3d/{}.3do", unit.object);
            let Some(bytes) = files.read(&path)? else { continue };
            let Ok(model) = ta_formats::model3do::Model3do::parse(&bytes) else { continue };
            if model.pieces.iter().all(|p| p.primitives.is_empty()) { continue; }
            names.push(format!("{} · {}", t(side), unit.display_name));
            let textures = ta_render::model::paintable_textures(&model, |name| source.frames(name));
            slots.push((unit.name.clone(), unit.display_name.clone(), textures.into_iter().map(|name| { let picture = source.picture(&name); (name, picture) }).collect()));
            // (Its own script, else its model's, as the game runs it.)
            let mut script = None;
            for path in unit.script_paths() {
                if let Some(bytes) = files.read(&path)? { script = ta_formats::cob::CobScript::parse(&bytes).ok(); break; }
            }
            let pieces = pose::standing(&model, script, unit.activate_when_built);
            models.push(ta_render::preview::PreviewModel { unit: unit.name.clone(), object: unit.object.clone(), model, pieces: Some(pieces), ground: unit.stands_on_land() });
            break;
        }
    }
    ensure!(!models.is_empty(), "{}", t("The game and the mods that are on have no Arm or Core unit to show."));
    Ok((models, names, slots))
}

/// What the worker's graphics device holds.
#[derive(PartialEq)]
enum Loaded {
    Saved(Key),
    Editing(Key),
    /// Reborn's models of these units made for liveries (`set_skin_for_editing`): every skin with no images of
    /// its own goes on them, one after the other, at the cost of a few numbers.
    Liveries([String; 2]),
    /// A skin with images of its own, for its thumbnail: known by its content
    /// (`thumb_key`), so that one replaced under the same id is uploaded again.
    Thumb(String),
}

#[derive(Default)]
struct State {
    source: Option<(String, Source)>,
    studio: Option<ta_render::preview::UnitStudio>,
    /// Why the graphics device could not be had (it would not open, or its driver failed as it
    /// drew): every picture fails at once with this until the player retries (or the worker,
    /// idle, starts afresh), rather than a new device opened, and failing, for each thumbnail.
    broken: Option<String>,
    /// How a device is opened (tests: one that fails).
    open: Option<fn() -> anyhow::Result<ta_render::preview::UnitStudio>>,
    loaded: Option<Loaded>,
    /// Whose paint is on them ([`Self::dress`]).
    worn: Option<Key>,
    names: Vec<String>,
    slots: Arc<SlotImages>,
}

impl State {
    fn source(&mut self, key: &str, reference: &Reference, shared: &Shared) -> anyhow::Result<()> {
        if self.source.as_ref().is_none_or(|(loaded, _)| loaded != key) {
            self.source = Some((key.to_string(), load_source(reference, shared)?));
            (self.loaded, self.worn) = (None, None);
        }
        Ok(())
    }

    fn studio(&mut self) -> anyhow::Result<()> {
        if let Some(error) = &self.broken { anyhow::bail!("{error}"); }
        if self.studio.is_none() {
            let open = self.open.unwrap_or(ta_render::preview::UnitStudio::new);
            match on_device(open) {
                Ok(studio) => self.studio = Some(studio),
                Err(error) => {
                    let error = error.to_string();
                    self.broken = Some(error.clone());
                    anyhow::bail!(error);
                }
            }
        }
        Ok(())
    }

    /// A picture's outcome. The driver failing as it drew (a panic in the device's work,
    /// [`on_device`]) breaks the device (`broken`, until the player retries); a panic anywhere
    /// else is a fault of TA Reborn's (reading the game's data, posing a unit), said as such,
    /// and the next picture is tried afresh. Any failure drops the device and the skin it holds
    /// (opened again next time, as after a device lost, unless broken).
    fn settle<T>(&mut self, outcome: std::thread::Result<anyhow::Result<T>>) -> anyhow::Result<T> {
        let result = outcome.unwrap_or_else(|panic| {
            let what = panic.downcast_ref::<&str>().map(|what| what.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default();
            Err(anyhow::anyhow!(tf("The preview stopped on a fault in TA Reborn: {error}", &[("error", &what)])))
        });
        if let Err(error) = &result {
            if error.downcast_ref::<DriverFailed>().is_some() { self.broken = Some(error.to_string()); }
            self.studio = None;
            (self.loaded, self.worn) = (None, None);
        }
        result
    }

    fn paint(&mut self, request: &Request, shared: &Shared) -> anyhow::Result<Pictures> {
        self.source(&request.key.data(), &request.reference, shared)?;
        anyhow::ensure!(!shared.stop.load(Ordering::Relaxed), "preview closed");
        self.studio()?;
        let fresh = self.dress(request, shared)?;
        anyhow::ensure!(!shared.stop.load(Ordering::Relaxed), "preview closed");
        let (Some((_, source)), Some(studio)) = (&self.source, &mut self.studio) else { unreachable!("made above") };
        studio.set_art_style(request.key.reborn);
        let started = Instant::now();
        let picture = on_device(|| studio.shop(&request.shot, (request.size[0] as u32, request.size[1] as u32), request.fine))?;
        let took = (!fresh).then(|| started.elapsed());
        let image = ColorImage::from_rgba_premultiplied(picture.size, &picture.rgba);
        Ok(Pictures { image, shot: request.shot, names: self.names.clone(), slots: self.slots.clone(), units: source.choices.clone(), tall: picture.tall, took })
    }

    /// Puts the units `request` asks for on the turntables, in its skin. Whether there was anything to do for it.
    fn dress(&mut self, request: &Request, shared: &Shared) -> anyhow::Result<bool> {
        let key = &request.key;
        let worn = self.worn.as_ref() == Some(key);
        self.worn = None;
        match &request.paint {
            Painting::Saved => if !worn {
                let pack = load_skin(&key.skin, &key.root)?;
                if pack.images.is_empty() {
                    self.liveries(&key.units, &key.root, shared)?;
                    let studio = self.studio.as_mut().expect("opened before");
                    on_device(|| studio.set_livery(pack.manifest.livery.as_ref()))?;
                } else {
                    let (Some((_, source)), Some(studio)) = (&self.source, &mut self.studio) else { unreachable!("made before") };
                    let (models, names, slots) = subjects(source, &pack, &key.units, shared)?;
                    on_device(|| studio.set_skin(&source.gafs, &source.palette, &pack, &models))?;
                    (self.names, self.slots, self.loaded) = (names, Arc::new(slots), Some(Loaded::Saved(key.clone())));
                }
            },
            Painting::Editing { pack, livery } => {
                if pack.images.is_empty() {
                    self.liveries(&key.units, &key.root, shared)?;
                } else if self.loaded.as_ref() != Some(&Loaded::Editing(key.clone())) {
                    // (The editor's images copied here, off the interface's thread.)
                    let pack = pack.to_pack();
                    let (Some((_, source)), Some(studio)) = (&self.source, &mut self.studio) else { unreachable!("made before") };
                    let (models, names, slots) = subjects(source, &pack, &key.units, shared)?;
                    on_device(|| studio.set_skin_for_editing(&source.gafs, &source.palette, &pack, &models))?;
                    (self.names, self.slots, self.loaded) = (names, Arc::new(slots), Some(Loaded::Editing(key.clone())));
                }
                let studio = self.studio.as_mut().expect("opened before");
                on_device(|| studio.set_livery(livery.as_ref()))?;
            }
        }
        self.worn = Some(key.clone());
        Ok(!worn)
    }

    /// `units` (as a preview asks for them) made for liveries, unless they are what the studio holds.
    fn liveries(&mut self, units: &[String; 2], root: &Path, shared: &Shared) -> anyhow::Result<()> {
        // (The usual examples by their names: asked for either way they are the same models.)
        let units: [String; 2] = std::array::from_fn(|side| if units[side].is_empty() { EXAMPLES[side].1.to_string() } else { units[side].to_uppercase() });
        if self.loaded.as_ref() == Some(&Loaded::Liveries(units.clone())) { return Ok(()); }
        let reborn = load_skin("reborn", root)?;
        let (Some((_, source)), Some(studio)) = (&self.source, &mut self.studio) else { unreachable!("made before") };
        let (models, names, slots) = subjects(source, &reborn, &units, shared)?;
        on_device(|| studio.set_skin_for_editing(&source.gafs, &source.palette, &reborn, &models))?;
        (self.names, self.slots, self.loaded) = (names, Arc::new(slots), Some(Loaded::Liveries(units)));
        Ok(())
    }

    /// A skin's thumbnail: from the disk cache, or made (and kept there).
    fn thumbnail(&mut self, thumb: &Thumb, shared: &Shared) -> anyhow::Result<ColorImage> {
        if !shared.pruned.swap(true, Ordering::Relaxed) {
            let removed = prune_cache(&thumb.cache, SystemTime::now());
            if removed > 0 { log::info!("skin thumbnails: {removed} old pictures taken out of the cache"); }
        }
        let pack = load_skin(&thumb.skin, &thumb.root)?;
        let source_key = source_key(&thumb.reference);
        // (The skin by its content: one replaced under the same id is another.)
        let content = thumb_key(&source_key, &pack, thumb.reference.reborn);
        let file = crate::library::cache_file(&thumb.cache, &content);
        if let Some(cached) = crate::library::read_cached(&file) {
            // (Used: kept the longer.)
            let _ = std::fs::OpenOptions::new().write(true).open(&file).and_then(|written| written.set_modified(SystemTime::now()));
            return Ok(cached);
        }
        // (The same game data as the previews': moving between them reads it once.)
        self.source(&data_key(&source_key, thumb.revision), &thumb.reference, shared)?;
        self.studio()?;
        self.worn = None;
        let examples = [String::new(), String::new()];
        if pack.images.is_empty() { self.liveries(&examples, &thumb.root, shared)?; }
        let (Some((_, source)), Some(studio)) = (&self.source, &mut self.studio) else { unreachable!("made above") };
        if pack.images.is_empty() {
            on_device(|| studio.set_livery(pack.manifest.livery.as_ref()))?;
        } else if self.loaded.as_ref() != Some(&Loaded::Thumb(content.clone())) {
            let (models, _, _) = subjects(source, &pack, &examples, shared)?;
            on_device(|| studio.set_skin(&source.gafs, &source.palette, &pack, &models))?;
            self.loaded = Some(Loaded::Thumb(content));
        }
        studio.set_art_style(thumb.reference.reborn);
        // (Each turned its own way: one picture of each unit at each turn, the one wanted kept.)
        let yours = on_device(|| studio.render(THUMB_YAWS[0], THUMB_SIDE))?;
        let theirs = on_device(|| studio.render(THUMB_YAWS[1], THUMB_SIDE))?;
        let picture = compose(&[yours.first(), theirs.get(1)].into_iter().flatten().collect::<Vec<_>>());
        crate::library::write_cached(&file, &picture);
        Ok(picture)
    }
}

/// A skin read for a picture, its failure said in the player's words.
fn load_skin(id: &str, root: &Path) -> anyhow::Result<ta_skins::Pack> {
    ta_skins::load(id, root).map_err(|error| anyhow::anyhow!(tf("The skin could not be read: {error}", &[("error", &super::describe(&error))])))
}

/// The graphics driver failed as the device drew (a panic in its work): the device is not tried
/// again until the player asks.
#[derive(Debug)]
struct DriverFailed;

impl std::fmt::Display for DriverFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(t("The graphics driver failed while drawing the preview."))
    }
}

impl std::error::Error for DriverFailed {}

/// `work` on the graphics device: its failure said in the player's words, and a panic in it the
/// driver failing ([`DriverFailed`]).
fn on_device<T>(work: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(anyhow::anyhow!(tf("The graphics card could not draw the preview: {error}", &[("error", &format!("{error:#}"))]))),
        Err(_) => Err(anyhow::Error::new(DriverFailed)),
    }
}

/// Keeps the thumbnails' disk cache `dir` in bounds: pictures not used (read or written) for
/// [`CACHE_DAYS`] go, then the least recently used past [`CACHE_FILES`]; pieces of a write cut
/// short go after an hour. Returns how many files went.
fn prune_cache(dir: &Path, now: SystemTime) -> usize {
    let Ok(read) = std::fs::read_dir(dir) else { return 0 };
    let mut pictures = Vec::new();
    let mut removed = 0;
    for child in read.flatten() {
        let path = child.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if !meta.is_file() { continue; }
        let age = meta.modified().ok().and_then(|at| now.duration_since(at).ok()).unwrap_or_default();
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        let gone = match extension {
            "jpg" => age >= Duration::from_secs(CACHE_DAYS * 24 * 60 * 60),
            "part" => age >= Duration::from_secs(60 * 60),
            _ => continue,
        };
        if gone {
            removed += usize::from(std::fs::remove_file(&path).is_ok());
        } else if extension == "jpg" {
            pictures.push((age, path));
        }
    }
    if pictures.len() > CACHE_FILES {
        // (The oldest first.)
        pictures.sort_by(|a, b| b.0.cmp(&a.0));
        let excess = pictures.len() - CACHE_FILES;
        for (_, path) in pictures.into_iter().take(excess) {
            removed += usize::from(std::fs::remove_file(&path).is_ok());
        }
    }
    removed
}

/// The units' style, for what a picture is known by.
fn style(reborn: bool) -> &'static str { if reborn { "reborn" } else { "classic" } }

/// What a thumbnail is made of: the game's data, the skin's manifest and images, and the units' style.
fn thumb_key(source: &str, pack: &ta_skins::Pack, reborn: bool) -> String {
    use sha2::{Digest, Sha256};
    let mut images = Sha256::new();
    for (name, image) in &pack.images {
        images.update(name.as_bytes());
        images.update(image.width().to_le_bytes());
        images.update(image.as_raw());
    }
    format!("{source}|skin thumbnail 4|{}|{}|{:x}", style(reborn), toml::to_string(&pack.manifest).unwrap_or_default(), images.finalize())
}

/// Under each unit of a thumbnail: a pool of warm light on the well, brightest just under its
/// middle, gone to the well's own colour before the corners.
const SPOT: [f32; 3] = [62.0, 58.0, 49.0];

/// What of a unit's picture is the unit: its outline's box, in the picture's pixels (`None`
/// when the picture is empty).
fn outline(image: &ta_render::preview::PreviewImage) -> Option<egui::Rect> {
    let side = image.size as usize;
    let (mut min, mut max) = ([usize::MAX; 2], [0usize; 2]);
    for y in 0..side {
        for x in 0..side {
            if image.rgba.get((y * side + x) * 4 + 3).copied().unwrap_or(0) > 6 {
                (min, max) = ([min[0].min(x), min[1].min(y)], [max[0].max(x), max[1].max(y)]);
            }
        }
    }
    (min[0] <= max[0]).then(|| egui::Rect::from_min_max(egui::pos2(min[0] as f32, min[1] as f32), egui::pos2(max[0] as f32 + 1.0, max[1] as f32 + 1.0)))
}

/// Where a unit's outline `shape` (pixels) goes in a thumbnail, as large as `place` lets it be
/// (no more than [`THUMB_GROW`] times), kept inside the picture: clear of its top and bottom
/// by what a card's wider well cuts off them.
fn placed(shape: egui::Vec2, (middle, most): ([f32; 2], [f32; 2])) -> egui::Rect {
    let [width, height] = THUMB_SIZE.map(|side| side as f32);
    let scale = (most[0] * width / shape.x.max(1.0)).min(most[1] * height / shape.y.max(1.0)).min(THUMB_GROW);
    let size = shape * scale;
    let (across, down) = (8.0, 16.0);
    let left = (middle[0] * width - size.x * 0.5).clamp(across, (width - across - size.x).max(across));
    let top = (middle[1] * height - size.y * 0.5).clamp(down, (height - down - size.y).max(down));
    egui::Rect::from_min_size(egui::pos2(left, top), size)
}

/// The light on a thumbnail's well at (`x`, `y`), its units standing at `places`: the well's
/// colour, lit towards [`SPOT`] in a soft pool round each unit, darker just under its foot.
fn backdrop(x: f32, y: f32, places: &[egui::Rect]) -> [f32; 3] {
    let (mut light, mut shade) = (0.0_f32, 0.0_f32);
    for place in places {
        let (dx, dy) = (x - place.center().x, y - (place.center().y + place.height() * 0.1));
        let s = ((dx * dx + dy * dy * 1.3).sqrt() / (place.width() * 0.62).max(1.0)).min(1.0);
        light = light.max((1.0 - s * s).powi(2));
        let (fx, fy) = ((x - place.center().x) / (place.width() * 0.46).max(1.0), (y - (place.bottom() - place.height() * 0.08)) / (place.height() * 0.14).max(1.0));
        shade = shade.max((1.0 - (fx * fx + fy * fy)).max(0.0) * 0.55);
    }
    std::array::from_fn(|k| (f32::from(WELL[k]) + (SPOT[k] - f32::from(WELL[k])) * light) * (1.0 - shade))
}

/// The two units' pictures (yours, then theirs) set face to face over the card's well, lit
/// under each: each cut to its outline and brought down (or up) to its place, the one behind
/// drawn first.
fn compose(images: &[&ta_render::preview::PreviewImage]) -> ColorImage {
    let [width, height] = THUMB_SIZE;
    let units: Vec<_> = images.iter().zip(THUMB_PLACES).filter_map(|(image, place)| outline(image).map(|shape| (*image, shape, placed(shape.size(), place)))).collect();
    let places: Vec<_> = units.iter().map(|(_, _, place)| *place).collect();
    let mut picture: Vec<[f32; 3]> = (0..width * height).map(|at| backdrop((at % width) as f32 + 0.5, (at / width) as f32 + 0.5, &places)).collect();
    for (image, shape, place) in units.iter().rev() {
        let side = image.size as usize;
        let scale = place.width() / shape.width();
        let (x0, x1) = (place.left().floor().max(0.0) as usize, (place.right().ceil() as usize).min(width));
        let (y0, y1) = (place.top().floor().max(0.0) as usize, (place.bottom().ceil() as usize).min(height));
        for y in y0..y1 {
            // (The rows of the unit's picture under this one, and how much of each.)
            let (from, to) = (shape.top() + (y as f32 - place.top()) / scale, shape.top() + (y as f32 + 1.0 - place.top()) / scale);
            for x in x0..x1 {
                let (left, right) = (shape.left() + (x as f32 - place.left()) / scale, shape.left() + (x as f32 + 1.0 - place.left()) / scale);
                // (Premultiplied: each pixel under it in the share of it that is under it.)
                let (mut sum, mut weight) = ([0.0_f32; 4], 0.0_f32);
                for sy in (from.floor().max(0.0) as usize)..(to.ceil().max(0.0) as usize).min(side) {
                    let wy = (to.min(sy as f32 + 1.0) - from.max(sy as f32)).max(0.0);
                    for sx in (left.floor().max(0.0) as usize)..(right.ceil().max(0.0) as usize).min(side) {
                        let w = wy * (right.min(sx as f32 + 1.0) - left.max(sx as f32)).max(0.0);
                        let at = (sy * side + sx) * 4;
                        for (k, total) in sum.iter_mut().enumerate() { *total += f32::from(image.rgba[at + k]) * w; }
                        weight += w;
                    }
                }
                if weight <= 0.0 { continue; }
                let [r, g, b, a] = sum.map(|total| total / weight);
                let under = &mut picture[y * width + x];
                let keep = 1.0 - a / 255.0;
                *under = [r + under[0] * keep, g + under[1] * keep, b + under[2] * keep];
            }
        }
    }
    let pixels = picture.into_iter().map(|[r, g, b]| egui::Color32::from_rgb(r.round().clamp(0.0, 255.0) as u8, g.round().clamp(0.0, 255.0) as u8, b.round().clamp(0.0, 255.0) as u8)).collect();
    ColorImage::new(THUMB_SIZE, pixels)
}

/// Whether the worker lets go of what it holds, with nothing to draw for `idle`.
fn lets_go(idle: Duration, shown: bool) -> bool { idle >= if shown { KEPT_SHOWN } else { KEPT } }

fn worker(shared: Arc<Shared>) {
    let mut state = State::default();
    loop {
        let since = Instant::now();
        let mut pending = shared.request.lock().unwrap_or_else(|e| e.into_inner());
        while pending.is_none() && shared.thumbs.lock().unwrap_or_else(|e| e.into_inner()).is_empty() && !shared.stop.load(Ordering::Relaxed) {
            let (guard, timeout) = shared.ready.wait_timeout(pending, KEPT).unwrap_or_else(|e| e.into_inner());
            pending = guard;
            if timeout.timed_out() && pending.is_none() && lets_go(since.elapsed(), shared.shown.load(Ordering::Relaxed)) {
                // Resource teardown can wait for the driver. Never hold the UI mailbox
                // while releasing GPU objects or dropping the parsed installation.
                drop(pending);
                state = State::default();
                pending = shared.request.lock().unwrap_or_else(|e| e.into_inner());
            }
        }
        if shared.stop.load(Ordering::Relaxed) { return; }
        let request = pending.take();
        drop(pending);
        if let Some(request) = request {
            if shared.retry.swap(false, Ordering::Relaxed) { state.broken = None; }
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| state.paint(&request, &shared)));
            let result = state.settle(outcome);
            *shared.reply.lock().unwrap_or_else(|e| e.into_inner()) = Some(Reply { key: request.key, pictures: result.map_err(|e| e.to_string()) });
            if let Some(ctx) = &request.wake { ctx.request_repaint(); }
            continue;
        }
        // No preview waiting: every thumbnail asked for, in one go (the liveries' on one set of
        // models), before the next preview makes its own again.
        let stopped = take_each(&shared.thumbs, |thumb| {
            if shared.stop.load(Ordering::Relaxed) { return std::ops::ControlFlow::Break(()); }
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| state.thumbnail(&thumb, &shared)));
            let result = state.settle(outcome);
            shared.made.lock().unwrap_or_else(|e| e.into_inner()).push((thumb.key, result.map_err(|e| e.to_string())));
            if let Some(ctx) = shared.ctx.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { ctx.request_repaint(); }
            std::ops::ControlFlow::Continue(())
        });
        if stopped.is_break() { return; }
    }
}

/// Hands `queue`'s items to `each` one at a time, the queue unlocked while each is handled: the
/// interface adds to it as cards come into view, and a thumbnail takes a while to make (a
/// `while let` on the lock would hold it through the loop's body, the interface waiting).
fn take_each<T>(queue: &Mutex<VecDeque<T>>, mut each: impl FnMut(T) -> std::ops::ControlFlow<()>) -> std::ops::ControlFlow<()> {
    loop {
        let Some(item) = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { return std::ops::ControlFlow::Continue(()) };
        each(item)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(id: &str) -> Paint {
        Paint::Saved { id: id.into(), name: format!("{id} skin"), version: 0 }
    }

    const PAGE: egui::Vec2 = vec2(500.0, 400.0);
    /// Where the turntables stand on it.
    const PLACE: Rect = Rect { min: egui::Pos2::ZERO, max: egui::pos2(500.0, 400.0) };

    /// A preview on a page of its own, whose worker is the test: it sees what is asked for and answers by hand.
    struct Stage { ctx: egui::Context, preview: Preview, shared: Arc<Shared>, reference: Reference, time: f64, spoken: Vec<(String, Rect)>, tall: f32 }

    impl Stage {
        fn new() -> Stage {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.enable_accesskit();
            let shared = Arc::new(Shared::default());
            let mut preview = Preview::default();
            preview.shared = Some(shared.clone());
            let reference = Reference { game_dir: Some("game".into()), ..Default::default() };
            Stage { ctx, preview, shared, reference, time: 0.0, spoken: Vec::new(), tall: 0.0 }
        }

        /// A frame `dt` seconds on, and what it asked of the worker.
        fn frame(&mut self, dt: f64, paint: Paint, events: Vec<egui::Event>) -> Option<Request> {
            self.time += dt;
            self.preview.begin_frame();
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, PAGE)), time: Some(self.time), events, focused: true, ..Default::default() };
            let (preview, reference) = (&mut self.preview, self.reference.clone());
            let mut paint = Some(paint);
            let mut output = self.ctx.run_ui(input, |ui| if let Some(paint) = paint.take() { preview.show(ui, PLACE, reference.clone(), PathBuf::new(), paint, 0, &Default::default(), false); });
            output.textures_delta.clear();
            self.spoken = output.platform_output.accesskit_update.map(|update| update.nodes.iter().filter_map(|(_, node)| {
                let at = node.bounds().map(|b| Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)))?;
                Some((node.label()?.to_string(), at))
            }).collect()).unwrap_or_default();
            self.shared.request.lock().unwrap().take()
        }

        /// The worker's answer to `request`: a picture of two units.
        fn answer(&self, request: &Request) {
            let pictures = Pictures { image: ColorImage::filled([8, 8], egui::Color32::WHITE), shot: request.shot, names: vec!["ARM · Stumpy".into(), "CORE · Raider".into()],
                slots: Default::default(), units: Default::default(), tall: self.tall, took: Some(Duration::from_millis(4)) };
            *self.shared.reply.lock().unwrap() = Some(Reply { key: request.key.clone(), pictures: Ok(pictures) });
        }

        /// A frame with these events, the picture it asked for answered. Whether there was one.
        fn act(&mut self, id: &str, events: Vec<egui::Event>) -> bool {
            self.frame(1.0 / 60.0, saved(id), events).inspect(|request| self.answer(request)).is_some()
        }

        /// So many frames of a sixtieth of a second, each picture asked for answered. How many there were.
        fn play(&mut self, frames: usize, id: &str) -> usize { (0..frames).filter(|_| self.act(id, Vec::new())).count() }

        /// Frames until the last picture asked for is on the page.
        fn rest(&mut self, id: &str) { while self.act(id, Vec::new()) {} }

        fn at(&self, name: &str) -> Rect { self.spoken.iter().find(|(label, _)| label == name).unwrap_or_else(|| panic!("{name} is not among {:?}", self.spoken)).1 }
    }

    fn pressed(key: egui::Key) -> Vec<egui::Event> {
        [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }).to_vec()
    }

    fn clicked(at: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        vec![egui::Event::PointerMoved(at), button(true), button(false)]
    }

    /// Another skin's picture is asked for just as the last one shows the units, which stand still till it is
    /// there; until then the last stays, whatever is chosen meanwhile, and then they turn on.
    #[test]
    fn the_last_picture_stays_until_the_next_is_there() {
        let mut stage = Stage::new();
        let first = stage.frame(0.0, saved("reborn"), Vec::new()).expect("a first picture is asked for");
        assert!(first.wake.is_some(), "the page waits for it");
        assert!(stage.frame(0.1, saved("reborn"), Vec::new()).is_none() && !stage.preview.ready(), "once");
        stage.answer(&first);
        stage.play(120, "reborn");
        stage.rest("reborn");
        assert!(stage.preview.ready() && stage.preview.layers.len() == 1);
        let stands = stage.preview.drawn.unwrap();
        assert_ne!(stands, first.shot, "it has turned");
        let desert = stage.frame(1.0 / 60.0, saved("builtin:desert"), Vec::new()).expect("another skin, another picture");
        assert_eq!(desert.shot, stands, "of the units as they stand");
        assert!(desert.wake.is_some());
        assert_eq!((stage.preview.layers.len(), stage.preview.layers[0].key.skin.as_str()), (1, "reborn"));
        assert!(!stage.preview.ready());
        for _ in 0..30 { assert!(stage.frame(1.0 / 60.0, saved("builtin:desert"), Vec::new()).is_none(), "nothing moves while it is awaited"); }
        // (Chosen in passing: only the one stayed at is shown.)
        let navy = stage.frame(1.0 / 60.0, saved("builtin:navy"), Vec::new()).expect("the one chosen since");
        stage.answer(&desert);
        assert!(stage.frame(1.0 / 60.0, saved("builtin:navy"), Vec::new()).is_none());
        assert_eq!(stage.preview.layers.len(), 1, "a picture come too late is none");
        stage.answer(&navy);
        stage.frame(1.0 / 60.0, saved("builtin:navy"), Vec::new());
        assert_eq!(stage.preview.layers.iter().map(|layer| layer.key.skin.as_str()).collect::<Vec<_>>(), ["reborn", "builtin:navy"], "over the last");
        assert!(stage.preview.ready());
        assert_eq!(stage.play(20, "builtin:navy"), 0, "still while the paint goes over them");
        assert!(stage.play(60, "builtin:navy") > 10, "then they turn on");
        assert_eq!(stage.preview.layers.len(), 1);
    }

    /// Units taller than the last are seen whole: the camera goes there from where it stands as their first picture
    /// comes, the player's own angle kept; the first picture of all is made so at once.
    #[test]
    fn the_camera_draws_back_for_tall_units() {
        let mut stage = Stage::new();
        stage.tall = 1.0;
        stage.act("reborn", Vec::new());
        stage.act("reborn", Vec::new());
        stage.act("reborn", Vec::new());
        assert_eq!(stage.preview.drawn.map(|shot| shot.tall), Some(1.0), "the second is as it should be, before the first is out of the dark");
        let from_below = stage.preview.drawn.unwrap().pitch;
        assert!(from_below < Shot::default().pitch);
        stage.play(60, "reborn");
        // (Other units, on the same discs.)
        stage.tall = 0.0;
        stage.preview.key = None;
        stage.act("tanks", Vec::new());
        let mut heights = Vec::new();
        for _ in 0..60 {
            stage.act("tanks", Vec::new());
            heights.push(stage.preview.drawn.unwrap().tall);
        }
        assert!(heights.windows(2).all(|two| two[1] <= two[0]) && heights.iter().filter(|tall| **tall > 0.0 && **tall < 1.0).count() > 6, "{heights:?}");
        let there = stage.preview.drawn.unwrap();
        assert!(there.tall == 0.0 && (there.pitch - Shot::default().pitch).abs() < 1e-4, "back at its own height: {there:?}");
        assert!(!stage.preview.stance.moves());
    }

    /// Left to itself it asks for no more pictures than it may show, and none that nothing wakes the page for
    /// twice; stopped by its mark it asks for none, and turns on by it.
    #[test]
    fn it_turns_by_itself_until_it_is_stopped() {
        let mut stage = Stage::new();
        stage.play(60, "reborn");
        let (before, asked) = (stage.preview.drawn.unwrap(), stage.play(120, "reborn"));
        assert!((50..=62).contains(&asked), "thirty a second: {asked} in two seconds");
        let turned = stage.preview.drawn.unwrap().turned[0] - before.turned[0];
        assert!((0.3..0.5).contains(&turned), "{turned}");
        let request = (0..10).find_map(|_| stage.frame(1.0 / 60.0, saved("reborn"), Vec::new())).unwrap();
        assert!(request.wake.is_none(), "the page's next frame shows it");
        stage.answer(&request);
        stage.frame(1.0 / 60.0, saved("reborn"), Vec::new());
        let mark = stage.at("Pause preview").center();
        stage.act("reborn", clicked(mark));
        stage.play(3, "reborn");
        assert_eq!(stage.play(120, "reborn"), 0, "stopped");
        let mark = stage.at("Rotate preview").center();
        stage.act("reborn", clicked(mark));
        assert!(stage.play(120, "reborn") > 40);
    }

    /// The one behind comes forward when it is clicked, and with Enter; the arrow keys turn the one in front, and
    /// the picture keeps the keys.
    #[test]
    fn the_other_comes_forward_by_click_and_by_key() {
        let mut stage = Stage::new();
        stage.play(30, "reborn");
        let picture = stage.at("Live unit preview: reborn skin");
        let hall = Hall::new(picture.width() / picture.height());
        let [left, top, right, bottom] = hall.stand_at(&stage.preview.drawn.unwrap(), 1);
        let other = picture.min + vec2(left + right, top + bottom) * 0.5 * picture.size();
        stage.act("reborn", vec![egui::Event::PointerMoved(other)]);
        stage.play(30, "reborn");
        assert!(stage.preview.drawn.unwrap().behind > 0.9, "pointed at, it is lit");
        stage.act("reborn", clicked(other));
        stage.play(80, "reborn");
        assert_eq!((stage.preview.stance.front(), stage.preview.drawn.unwrap().round), (1, 1.0));
        // By the keys.
        for _ in 0..3 { if stage.ctx.memory(|memory| memory.focused()).is_none() { stage.act("reborn", pressed(egui::Key::Tab)); } }
        let focused = stage.ctx.memory(|memory| memory.focused()).expect("the keys reach it");
        let before = stage.preview.stance.shot().turned[1];
        stage.act("reborn", pressed(egui::Key::ArrowRight));
        let turned = stage.preview.stance.shot().turned[1] - before;
        assert!((turned - turntable::KEY_TURNS).abs() < 0.02, "{turned}");
        assert_eq!(stage.ctx.memory(|memory| memory.focused()), Some(focused));
        stage.play(5, "reborn");
        stage.act("reborn", pressed(egui::Key::Enter));
        stage.play(80, "reborn");
        assert_eq!(stage.preview.stance.front(), 0);
        // (Asked for by the page: the editor's choice of a unit.)
        stage.preview.bring(0);
        assert!(!stage.preview.stance.moves(), "it is in front");
        stage.preview.bring(1);
        stage.play(80, "reborn");
        assert_eq!(stage.preview.stance.front(), 1);
    }

    /// With reduced motion there is one picture, and another only for what the player does.
    #[test]
    fn with_reduced_motion_only_the_player_moves_it() {
        let mut stage = Stage::new();
        motion::set_reduced(&stage.ctx, true);
        assert_eq!(stage.play(120, "reborn"), 1);
        assert!(!stage.spoken.iter().any(|(label, _)| label == "Pause preview"), "nothing turns that could be stopped");
        let from = PLACE.center();
        let button = |at, pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        stage.act("reborn", vec![egui::Event::PointerMoved(from), button(from, true)]);
        for k in 1..=5 { stage.act("reborn", vec![egui::Event::PointerMoved(from + vec2(20.0 * k as f32, 0.0))]); }
        stage.act("reborn", vec![button(from + vec2(100.0, 0.0), false)]);
        stage.play(3, "reborn");
        assert!(stage.preview.drawn.unwrap().turned[0] > 1.2, "turned with the hand: {:?}", stage.preview.drawn);
        assert_eq!(stage.play(60, "reborn"), 0, "and left there");
        let other = stage.frame(1.0 / 60.0, saved("builtin:navy"), Vec::new()).unwrap();
        stage.answer(&other);
        stage.frame(1.0 / 60.0, saved("builtin:navy"), Vec::new());
        assert_eq!(stage.preview.layers.len(), 1, "another skin at once");
    }

    /// The worker makes each thumbnail with the queue unlocked: the interface asking for more
    /// as cards come into view never waits for one being made.
    #[test]
    fn thumbnails_are_made_with_their_queue_unlocked() {
        let queue = Mutex::new(VecDeque::from([1, 2, 3]));
        let mut made = Vec::new();
        let flow = take_each(&queue, |item| {
            let mut waiting = queue.try_lock().expect("the queue is free while a thumbnail is made");
            if item == 1 { waiting.push_back(4); }
            drop(waiting);
            made.push(item);
            std::ops::ControlFlow::Continue(())
        });
        assert!(flow.is_continue());
        assert_eq!(made, [1, 2, 3, 4], "those asked for meanwhile are made too");
        queue.lock().unwrap().extend([5, 6]);
        assert!(take_each(&queue, |_| std::ops::ControlFlow::Break(())).is_break(), "a stop stops at once");
        assert_eq!(queue.lock().unwrap().len(), 1, "the rest stay queued");
    }

    #[test]
    fn a_hidden_pending_preview_does_not_block_readiness_after_the_library_reflows() {
        let mut stage = Stage::new();
        stage.frame(0.0, saved("reborn"), Vec::new());
        assert!(!stage.preview.ready(), "the visible preview still needs its first rendered frame");
        // A narrow library renders cards only, so show is not called next frame.
        stage.preview.begin_frame();
        assert!(stage.preview.ready(), "a preview absent from this layout must not stall a capture or film");
    }

    /// A picture that fails says so over the last one; tried again, it is asked for anew though nothing else has
    /// changed (stopped, with a picture there).
    #[test]
    fn retry_queues_a_fresh_frame_even_with_a_paused_cached_image() {
        let mut stage = Stage::new();
        stage.play(10, "reborn");
        stage.preview.stance.stopped = true;
        stage.play(10, "reborn");
        let failing = stage.frame(0.1, saved("builtin:navy"), Vec::new()).unwrap();
        *stage.shared.reply.lock().unwrap() = Some(Reply { key: failing.key, pictures: Err("temporary readback failure".into()) });
        assert!(stage.frame(0.1, saved("builtin:navy"), Vec::new()).is_none());
        assert!(stage.preview.ready() && stage.preview.layers.len() == 1, "the last picture is there under it");
        stage.frame(0.1, saved("builtin:navy"), Vec::new());
        let retry = stage.at("Retry preview").center();
        assert!(stage.frame(0.1, saved("builtin:navy"), clicked(retry)).or_else(|| stage.frame(0.1, saved("builtin:navy"), Vec::new())).is_some(), "retry must reach the renderer even when the old image is still displayed");
        assert!(stage.preview.waiting && stage.shared.retry.load(Ordering::Relaxed));
    }

    #[test]
    fn a_new_livery_is_a_new_picture_but_the_editors_models_stay() {
        let mut stage = Stage::new();
        stage.preview.stance.stopped = true;
        let desert = ta_skins::load("builtin:desert", std::path::Path::new("unused")).unwrap();
        let pack = Arc::new(SharedPack { manifest: desert.manifest.clone(), images: Default::default() });
        let show = |stage: &mut Stage, livery: Option<ta_skins::Livery>, revision: u64, serial: u64| {
            let request = stage.frame(0.1, Paint::Editing { pack: pack.clone(), serial, revision, livery, name: "Desert copy".into() }, Vec::new());
            if let Some(request) = &request { stage.answer(request); }
            request.map(|request| request.key)
        };
        let first = show(&mut stage, desert.manifest.livery.clone(), 0, 1).expect("the first picture");
        assert!(show(&mut stage, desert.manifest.livery.clone(), 0, 1).is_none(), "stopped, nothing new to paint");
        let tiger = ta_skins::builtin_livery("builtin:tiger");
        let second = show(&mut stage, tiger, 0, 1).expect("a new livery is a new picture");
        assert_eq!(first, second, "with the same models");
        stage.frame(0.1, Paint::Editing { pack: pack.clone(), serial: 1, revision: 0, livery: ta_skins::builtin_livery("builtin:tiger"), name: "Desert copy".into() }, Vec::new());
        assert_eq!(stage.preview.layers.len(), 1, "in the place of the last: a slider dragged shows at once");
        let third = show(&mut stage, None, 1, 1).expect("new textures");
        assert_ne!(first, third, "new textures make the models again");
        assert_eq!(first.data(), third.data(), "on the same game data");
        assert_eq!(stage.preview.layers.len(), 1, "the editor's last picture stays until the new one comes");
        // A different editor can have the same units and texture revision. It
        // must still rebuild models, even with rotation paused and no new livery.
        let fourth = show(&mut stage, None, 1, 2).expect("another skin opened");
        assert_ne!(third, fourth);
    }

    /// A graphics device that will not open is tried once, not again for every thumbnail, until
    /// the player retries; then it is tried once more.
    #[test]
    fn a_device_that_fails_is_not_opened_for_every_thumbnail() {
        static OPENED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn failing() -> anyhow::Result<ta_render::preview::UnitStudio> {
            OPENED.fetch_add(1, Ordering::Relaxed);
            anyhow::bail!("no adapter")
        }
        let mut state = State { open: Some(failing), ..Default::default() };
        for _ in 0..5 {
            assert!(state.studio().is_err());
        }
        assert_eq!(OPENED.load(Ordering::Relaxed), 1, "opened once for five pictures");
        // (A driver failing as it draws is as broken.)
        state.broken = None;
        let failed: anyhow::Result<()> = state.settle(Ok(on_device(|| -> anyhow::Result<()> { panic!("device lost") })));
        assert!(failed.is_err() && state.broken.is_some());
        assert!(state.studio().is_err());
        assert_eq!(OPENED.load(Ordering::Relaxed), 1, "a broken device is not opened again");
        // Retry: tried once more.
        state.broken = None;
        assert!(state.studio().is_err());
        assert_eq!(OPENED.load(Ordering::Relaxed), 2);
    }

    /// A panic outside the device's work (reading the game's data, posing a unit) is a fault of
    /// TA Reborn's, not the driver's: said so, and the device is tried again for the next
    /// picture, not shut off until the player retries.
    #[test]
    fn a_fault_of_ours_is_not_taken_for_the_driver() {
        let mut state = State::default();
        let outcome = std::panic::catch_unwind(|| -> anyhow::Result<()> { panic!("index out of bounds") });
        let error = state.settle(outcome).unwrap_err().to_string();
        assert!(state.broken.is_none(), "the device is not given up for it");
        assert!(error.contains("index out of bounds") && !error.contains("driver"), "{error}");
        let error = state.settle::<()>(Ok(on_device(|| anyhow::bail!("out of memory")))).unwrap_err().to_string();
        assert!(state.broken.is_none() && error.contains("out of memory"), "a device's own error, said: {error}");
    }

    /// Thumbnails no card has shown for a while are let go (the library left, or scrolled past),
    /// and asked for again when a card wants them.
    #[test]
    fn thumbnails_not_shown_for_a_while_are_let_go() {
        let ctx = egui::Context::default();
        let mut preview = Preview::default();
        let start = Instant::now();
        let texture = || ctx.load_texture("thumbnail", ColorImage::filled([1, 1], egui::Color32::WHITE), TextureOptions::LINEAR);
        for (key, used) in [("shown#1#0", start + THUMB_UNUSED), ("passed#1#0", start)] {
            preview.thumbs.insert(key.into(), (texture(), used));
            preview.thumbs_asked.insert(key.into());
        }
        preview.release_unused(start + THUMB_UNUSED + Duration::from_secs(1));
        assert!(preview.thumbs.contains_key("shown#1#0") && !preview.thumbs.contains_key("passed#1#0"));
        assert!(!preview.thumbs_asked.contains("passed#1#0"), "asked for again when wanted");
        assert!(preview.thumbnails_idle());
        // (A failure is tried again when the library is looked at again.)
        preview.thumbs_asked.insert("broken#1#0".into());
        preview.failed.insert("broken#1#0".into());
        preview.forget_failures();
        assert!(preview.failed.is_empty() && !preview.thumbs_asked.contains("broken#1#0"));
    }

    /// The disk cache keeps the pictures used lately, up to its count; pieces of an old write
    /// cut short go; files of other kinds stay.
    #[test]
    fn the_thumbnail_cache_is_kept_in_bounds() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_skin_cache_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..CACHE_FILES + 5 { std::fs::write(dir.join(format!("{i:04}.jpg")), b"picture").unwrap(); }
        std::fs::write(dir.join("0000.123.part"), b"half").unwrap();
        std::fs::write(dir.join("notes.txt"), b"not ours").unwrap();
        // (Seen from a while on: the pictures not used for days, the part an hour old.)
        let later = SystemTime::now() + Duration::from_secs(2 * 60 * 60);
        assert_eq!(prune_cache(&dir, later), 6, "the five over the count and the part");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), CACHE_FILES + 1);
        assert!(dir.join("notes.txt").is_file());
        let much_later = SystemTime::now() + Duration::from_secs((CACHE_DAYS + 1) * 24 * 60 * 60);
        assert_eq!(prune_cache(&dir, much_later), CACHE_FILES, "none used for months");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The preview is named by the skin's name (a built-in's in the player's language, the
    /// editor's as it is called), never its id; without the game, nothing offers to try again.
    #[test]
    fn the_preview_is_named_by_the_skin_and_offers_no_retry_without_the_game() {
        let mut stage = Stage::new();
        stage.reference.game_dir = None;
        for _ in 0..2 { assert!(stage.frame(0.1, Paint::Saved { id: "builtin:desert".into(), name: "Wüste".into(), version: 0 }, Vec::new()).is_none()); }
        let labels: Vec<&str> = stage.spoken.iter().map(|(label, _)| label.as_str()).collect();
        assert!(labels.contains(&"Live unit preview: Wüste"), "{labels:?}");
        assert!(!labels.iter().any(|label| label.contains("builtin:")), "{labels:?}");
        assert!(stage.preview.error.is_some() && stage.preview.ready(), "it says where to choose the game");
        assert!(!labels.contains(&"Retry preview") && !labels.contains(&"Pause preview"), "{labels:?}");
    }

    /// A picture that could not be made says so within itself, however much there is to say, and moves nothing of what
    /// stands under it. (Its link was laid out among that, which then came up over the picture, each control of it
    /// another than before: the keys lost, and a click that was under way.)
    #[test]
    fn a_failure_moves_nothing_under_the_picture() {
        let mut stage = Stage::new();
        stage.ctx.enable_accesskit();
        let mut stood = Vec::new();
        for error in [None, Some("It failed.".to_string()), Some("The driver has a lot to say of it. ".repeat(60))] {
            let (mut under, mut place, mut spoken) = (None, Rect::NOTHING, Vec::new());
            stage.preview.error = error.clone();
            for _ in 0..2 {
                stage.time += 0.1;
                stage.preview.begin_frame();
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, PAGE)), time: Some(stage.time), focused: true, ..Default::default() };
                let (preview, reference) = (&mut stage.preview, stage.reference.clone());
                let mut output = stage.ctx.run_ui(input, |ui| {
                    place = ui.allocate_exact_size(vec2(260.0, 200.0), egui::Sense::hover()).0;
                    preview.show(ui, place, reference.clone(), PathBuf::new(), saved("reborn"), 0, &Default::default(), false);
                    under = Some(ui.button("under it"));
                });
                output.textures_delta.clear();
                spoken = output.platform_output.accesskit_update.map(|update| update.nodes.iter().filter_map(|(_, node)| {
                    let at = node.bounds().map(|b| Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)))?;
                    Some((node.label().or(node.value())?.to_string(), at))
                }).collect::<Vec<_>>()).unwrap_or_default();
            }
            let under = under.expect("laid out");
            assert!(under.rect.top() >= place.bottom(), "{error:?}: under the picture, not over it: {:?} and {place:?}", under.rect);
            stood.push((under.id, under.rect));
            let Some(error) = error else { continue };
            let at = |name: &str| spoken.iter().find(|(label, _)| label == name).unwrap_or_else(|| panic!("{name} is not among {spoken:?}")).1;
            assert!(place.contains_rect(at(&error)) && place.contains_rect(at("Retry preview")), "within the picture: {spoken:?}");
            assert!(at(&error).bottom() <= at("Retry preview").top(), "the link under the words: {spoken:?}");
        }
        assert!(stood.iter().all(|one| *one == stood[0]), "{stood:?}");
    }

    /// The preview reads the game and the mods that are on, and lets go of them: on Windows the
    /// folder of a mod whose archive is open can be neither moved aside for its update nor removed,
    /// and the page held every mod's for all of a visit. While a mod's folder is being moved it
    /// waits, and reads it after.
    #[test]
    fn the_preview_holds_no_mods_archive_open() {
        let dir = std::env::temp_dir().join(format!("ta_launcher_preview_lets_go_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (game, mods) = (dir.join("game"), dir.join("mods"));
        std::fs::create_dir_all(&game).unwrap();
        ta_vfs::test_archive::write(&mods.join("held/held.ufo"), &[
            ("palettes/palette.pal", &[7; 1024]),
            ("units/held.fbi", b"[UNITINFO]{UnitName=HELD;Name=Held;Side=ARM;Objectname=HELD;}"),
            ("objects3d/held.3do", b"its model"),
            ("units/armstump.fbi", b"[UNITINFO]{UnitName=ARMSTUMP;Name=Stumpy;Side=ARM;Objectname=ARMSTUMP;}"),
            ("objects3d/armstump.3do", b"the usual one"),
        ]);
        std::fs::write(mods.join("held/mod.toml"), "id = \"held\"\nname = \"Held\"\n").unwrap();
        // (As an update moves it, patient with what reads a file for a moment.)
        let moves = || {
            let (folder, aside) = (mods.join("held"), mods.join(".held.old"));
            ta_vfs::package::rename_patiently(&folder, &aside).and_then(|()| ta_vfs::package::rename_patiently(&aside, &folder))
        };
        let reference = Reference { game_dir: Some(game), enabled: vec!["held".into()], available: ta_vfs::mods::scan(&mods).0, reborn: false };
        let shared = Shared::default();
        let source = load_source(&reference, &shared).unwrap();
        assert_eq!(source.choices.len(), 2, "the mod's units are read");
        moves().expect("its archive is let go of, the game's data read");
        // A unit's own files are read as it is first shown, the usual examples' with the data.
        let model = |unit: &str| Files { source: &source, shared: &shared, game: None }.read(&format!("objects3d/{unit}.3do")).unwrap().expect("the mod has it");
        assert_eq!(*model("HELD"), b"its model");
        moves().expect("and again once they are");
        std::fs::rename(mods.join("held"), mods.join("gone")).unwrap();
        assert_eq!(*model("HELD"), b"its model", "read once, however often it is shown");
        assert_eq!(*model("ARMSTUMP"), b"the usual one", "there from the start");
        std::fs::rename(mods.join("gone"), mods.join("held")).unwrap();

        let replacing = ta_vfs::package::Replacing::begin();
        let reading = std::thread::spawn(move || load_source(&reference, &Shared::default()).map(|source| source.choices.len()));
        std::thread::sleep(Duration::from_millis(80));
        assert!(!reading.is_finished(), "not while a mod's folder is being moved");
        drop(replacing);
        assert_eq!(reading.join().unwrap().unwrap(), 2, "then it is read");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A preview on the page, paused, keeps the worker's device for minutes: its next angle comes
    /// at once. One no longer on it (the page left, the details gone) does not.
    #[test]
    fn a_paused_preview_on_the_page_keeps_its_device() {
        assert!(!lets_go(KEPT, true) && lets_go(KEPT_SHOWN, true), "on the page, for minutes");
        assert!(lets_go(KEPT, false), "off it, soon");
        let mut stage = Stage::new();
        stage.preview.stance.stopped = true;
        let shared = stage.shared.clone();
        let mut frame = |on_the_page: bool| {
            if on_the_page { stage.frame(0.1, saved("reborn"), Vec::new()); } else { stage.preview.begin_frame(); }
            stage.shared.shown.load(Ordering::Relaxed)
        };
        frame(true);
        assert!(frame(true), "the worker knows it is on the page, all through a frame");
        frame(false);
        assert!(!frame(false), "and that it has left it");
        // The window minimised, or the game started from this page: nobody sees it, though the page
        // is still the last thing drawn.
        frame(true);
        assert!(frame(true));
        stage.preview.set_unseen(true);
        assert!(!shared.shown.load(Ordering::Relaxed), "told at once, no frame drawn any more");
        let mut frame = || { stage.frame(0.1, saved("reborn"), Vec::new()); shared.shown.load(Ordering::Relaxed) };
        assert!(!frame(), "nor by one that is, the launcher open beside the game");
        stage.preview.set_unseen(false);
        let mut frame = || { stage.frame(0.1, saved("reborn"), Vec::new()); shared.shown.load(Ordering::Relaxed) };
        frame();
        assert!(frame(), "back again, for minutes");
    }

    #[test]
    fn retry_lets_the_worker_open_a_device_again() {
        let shared = Arc::new(Shared::default());
        let mut preview = Preview::default();
        preview.shared = Some(shared.clone());
        preview.retry();
        assert!(shared.retry.load(Ordering::Relaxed), "the worker is told");
    }

    #[test]
    fn closing_an_idle_preview_wakes_the_worker_without_waiting_for_eviction() {
        for _ in 0..8 {
            let shared = Arc::new(Shared::default());
            let runner = shared.clone();
            let worker = std::thread::spawn(move || super::worker(runner));
            let mut preview = Preview::default();
            preview.shared = Some(shared);
            preview.worker = Some(worker);
            let started = std::time::Instant::now();
            drop(preview);
            assert!(started.elapsed() < KEPT / 2);
        }
    }
    #[test]
    fn preview_source_key_includes_install_mod_order_and_mod_path() {
        let mut r = Reference { game_dir: Some("one".into()), enabled: vec!["a".into(), "b".into()], ..Default::default() };
        let first = source_key(&r);
        r.game_dir = Some("two".into()); assert_ne!(first, source_key(&r));
        let second = source_key(&r); r.enabled.reverse(); assert_ne!(second, source_key(&r));
    }
    #[test]
    fn new_selection_replaces_pending_preview_instead_of_growing_a_queue() {
        let shared = Shared::default();
        for i in 0..1000 {
            *shared.request.lock().unwrap() = Some(Request { key: Key { source: "same".into(), root: PathBuf::new(), skin: i.to_string(), revision: 0, textures: 0, version: 0, units: Default::default(), reborn: false },
                reference: Reference::default(), shot: Shot::default(), size: [8, 8], fine: 1, wake: None, paint: Painting::Saved });
        }
        assert_eq!(shared.request.lock().unwrap().as_ref().unwrap().key.skin, "999");
    }
    /// A thumbnail sets the two units face to face over the well: each cut to its outline and
    /// brought to its place, yours in front where they meet, a pool of light round each.
    #[test]
    fn a_thumbnail_sets_the_two_units_face_to_face_over_the_well() {
        let side = THUMB_SIDE as usize;
        // (Each unit a wide block in the middle of its picture, the rest transparent.)
        let unit = |colour: [u8; 4]| {
            let mut rgba = vec![0u8; side * side * 4];
            for y in side / 2 - 50..side / 2 + 50 {
                for x in side / 2 - 150..side / 2 + 150 { rgba[(y * side + x) * 4..][..4].copy_from_slice(&colour); }
            }
            ta_render::preview::PreviewImage { size: THUMB_SIDE, rgba }
        };
        let (yours, theirs) = (unit([200, 0, 0, 255]), unit([0, 0, 200, 255]));
        let picture = compose(&[&yours, &theirs]);
        let [width, height] = THUMB_SIZE;
        assert_eq!(picture.size, THUMB_SIZE);
        let at = |x: f32, y: f32| picture.pixels[(y * height as f32) as usize * width + (x * width as f32) as usize];
        let well = egui::Color32::from_rgb(WELL[0], WELL[1], WELL[2]);
        assert_eq!(picture.pixels[0], well, "the corners are the well's own colour");
        assert_eq!(picture.pixels[width - 1], well);
        let [(mine, _), (other, _)] = THUMB_PLACES;
        assert_eq!(at(mine[0], mine[1]), egui::Color32::from_rgb(200, 0, 0), "yours where it stands");
        assert_eq!(at(other[0], other[1]), egui::Color32::from_rgb(0, 0, 200), "theirs where it stands");
        // (Where the two meet, yours is in front.)
        let (front, behind) = (placed(egui::vec2(300.0, 100.0), THUMB_PLACES[0]), placed(egui::vec2(300.0, 100.0), THUMB_PLACES[1]));
        let meet = front.intersect(behind);
        assert!(meet.is_positive(), "{front:?} {behind:?}");
        assert_eq!(picture.pixels[meet.center().y as usize * width + meet.center().x as usize], egui::Color32::from_rgb(200, 0, 0));
        // (Each fills its place across, and keeps inside the picture.)
        for (place, (_, most)) in [front, behind].into_iter().zip(THUMB_PLACES) {
            assert!((place.width() - most[0] * width as f32).abs() < 0.5 && place.min.x >= 0.0 && place.max.x <= width as f32 && place.min.y >= 0.0 && place.max.y <= height as f32, "{place:?}");
        }
        // (Under each, where it is transparent, a pool of warm light.)
        let near = picture.pixels[(front.bottom() + 14.0) as usize * width + front.center().x as usize + 40];
        assert!(near.r() > WELL[0] + 25 && near.r() > near.b(), "lit warm under the unit: {near:?}");
        // (A small unit is enlarged, but only so far.)
        assert!((placed(egui::vec2(20.0, 10.0), THUMB_PLACES[0]).width() - 20.0 * THUMB_GROW).abs() < 0.01);
        assert!(outline(&ta_render::preview::PreviewImage { size: THUMB_SIDE, rgba: vec![0; side * side * 4] }).is_none(), "an empty picture has no outline");
        let pack = ta_skins::load("builtin:navy", std::path::Path::new("unused")).unwrap();
        let other = ta_skins::load("builtin:urban", std::path::Path::new("unused")).unwrap();
        assert_ne!(thumb_key("game", &pack, false), thumb_key("game", &other, false));
        assert_ne!(thumb_key("game", &pack, false), thumb_key("modded", &pack, false), "another game's data, another picture");
        assert_ne!(thumb_key("game", &pack, false), thumb_key("game", &pack, true), "the units in another style, another picture");
        assert_eq!(thumb_key("game", &pack, true), thumb_key("game", &pack, true));
    }
    #[test]
    #[ignore = "requires a GPU and the locally installed original game"]
    fn installed_preview_framing_keeps_rotating_units_inside_the_image() {
        let game_dir = std::env::var_os("TA_REBORN_GAME_DIR").map(PathBuf::from)
            .unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let shared = Shared::default();
        let source = load_source(&Reference { game_dir: Some(game_dir), ..Default::default() }, &shared).unwrap();
        let mut studio = ta_render::preview::UnitStudio::new().unwrap();
        for id in ta_skins::builtin_ids() {
            let pack = ta_skins::load(id, std::path::Path::new(".")).unwrap();
            let (models, _, slots) = subjects(&source, &pack, &Default::default(), &shared).unwrap();
            assert!(slots.iter().all(|(_, _, textures)| !textures.is_empty()), "the examples have armour to repaint");
            studio.set_skin(&source.gafs, &source.palette, &pack, &models).unwrap();
            for yaw in [0.0, 0.65, std::f32::consts::FRAC_PI_2, std::f32::consts::PI, 3.0 * std::f32::consts::FRAC_PI_2, 5.5] {
                for (unit, picture) in studio.render(yaw, 320).unwrap().iter().enumerate() {
                    let size = picture.size as usize;
                    let visible = picture.rgba.chunks_exact(4).filter(|p| p[3] > 128).count();
                    assert!(visible > 1000, "{id} model {unit} at {yaw} must remain visible");
                    for y in 0..size { for x in 0..size {
                        if x < 2 || x >= size - 2 || y < 2 || y >= size - 2 {
                            assert!(picture.rgba[(y * size + x) * 4 + 3] <= 8,
                                "{id} model {unit} at {yaw} clips the image edge at {x},{y}");
                        }
                    }}
                }
            }
        }
        assert!(source.choices.iter().any(|choice| choice.name.eq_ignore_ascii_case("ARMCOM") && choice.arm));
        assert!(source.choices.iter().any(|choice| choice.name.eq_ignore_ascii_case("CORKROG") && !choice.arm));
    }

    /// The kinds of units on their turntables, posed as the page has them, to look at: `TA_SHOP_OUT=<dir>` for the
    /// pictures, `TA_SHOP_SKINS=reborn,builtin:desert,surprise:7` (thrown with one die, in turn, from that number), `TA_SHOP_SIZE=724x620`,
    /// `TA_SHOP_UNITS=ARMPW+CORAK,...`, `TA_SHOP_STYLE=classic|reborn`. A skin with no images goes on over the last at the cost of a picture,
    /// whatever the units.
    #[test]
    #[ignore = "requires a GPU and the locally installed original game"]
    fn installed_units_on_the_turntables() {
        let game_dir = std::env::var_os("TA_REBORN_GAME_DIR").map(PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let word = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.into());
        let reference = Reference { game_dir: Some(game_dir), reborn: word("TA_SHOP_STYLE", "classic") == "reborn", ..Default::default() };
        let size = word("TA_SHOP_SIZE", "724x620").split_once('x').map(|(w, h)| [w.parse().unwrap(), h.parse().unwrap()]).unwrap();
        let kinds: Vec<[String; 2]> = match std::env::var("TA_SHOP_UNITS") {
            Ok(units) => units.split(',').map(|pair| { let (arm, core) = pair.split_once('+').unwrap(); [arm.into(), core.into()] }).collect(),
            Err(_) => crate::skins::Subjects::ALL.iter().map(|kind| kind.units()).collect(),
        };
        let (shared, mut state) = (Shared::default(), State::default());
        for units in kinds {
            let mut die = crate::skins::surprise::Die::default();
            for id in word("TA_SHOP_SKINS", "reborn,builtin:desert,builtin:tiger").split(',') {
                let key = Key { source: source_key(&reference), root: PathBuf::from("."), skin: id.into(), revision: 0, textures: 0, version: 0, units: units.clone(), reborn: reference.reborn };
                let paint = match id.strip_prefix("surprise:").map(|seed| die.throw(seed.parse().unwrap(), |_| false)) {
                    Some(drawn) => {
                        println!("{id}: {}", drawn.name);
                        let manifest = ta_skins::Manifest { format: ta_skins::FORMAT, id: "surprise".into(), name: drawn.name, author: String::new(), description: String::new(),
                            livery: Some(drawn.livery.clone()), textures: Default::default(), units: Default::default() };
                        Painting::Editing { pack: Arc::new(SharedPack { manifest, images: Default::default() }), livery: Some(drawn.livery) }
                    }
                    None => Painting::Saved,
                };
                let request = Request { key, reference: reference.clone(), shot: Stance::default().shot(), size, fine: 2, paint, wake: None };
                let started = Instant::now();
                let pictures = state.paint(&request, &shared).unwrap();
                println!("{units:?} in {id}: {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
                assert!(pictures.took.is_none() && state.paint(&request, &shared).unwrap().took.is_some(), "its first picture is no measure");
                assert_eq!((pictures.image.size, pictures.names.len()), (size, 2));
                if let Some(folder) = std::env::var_os("TA_SHOP_OUT") {
                    std::fs::create_dir_all(&folder).unwrap();
                    let bytes: Vec<u8> = pictures.image.pixels.iter().flat_map(|px| px.to_array()).collect();
                    image::save_buffer(Path::new(&folder).join(format!("{}_{}.png", units[0].to_lowercase(), id.replace(':', "-"))), &bytes, size[0] as u32, size[1] as u32, image::ColorType::Rgba8).unwrap();
                }
            }
        }
    }
}
