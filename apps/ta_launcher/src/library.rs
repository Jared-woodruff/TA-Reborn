//! The library pages' shared parts (Maps, Mods and Skins): a search box that answers Ctrl+F and Escape, a great
//! screen ([`screen`]) of picture cards in bays, or of a list's rows, drawn only where they show, the chosen one's
//! screen beside it, an item's context menu ([`menu`]), and pictures made on worker threads (those on show first) and
//! kept on disk, textures held only for as many as can be on show.

pub mod head;
pub mod menu;
pub mod screen;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::JoinHandle;

use egui::{Color32, Context, CursorIcon, EventFilter, FocusDirection, Id, Key, Layout as Flow, Modifiers, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, pos2, vec2};
use ta_ui::metal;
use ta_ui::steel::{self, Lamp, Piece, Works};

use crate::theme::*;
use crate::widgets::{self, ListLook as _};
use screen::{Between, Screen, by, heat, lettered, level_with, standing_on, wash};
pub use ta_ui::screen::{Fact, facts};

/// The search box of a library page, `width` wide. Ctrl+F puts the cursor in it when nothing
/// else has the keys (`shortcuts`); Escape clears it, and a second Escape gives the keys back.
/// `hint` is translated.
pub fn search(ui: &mut Ui, query: &mut String, id: Id, hint: &str, width: f32, shortcuts: bool) -> Response {
    let shortcuts = shortcuts && !egui::Popup::is_any_open(ui.ctx());
    let find = shortcuts && ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F));
    if find { ui.memory_mut(|memory| memory.request_focus(id)); }
    if shortcuts && ui.memory(|memory| memory.has_focus(id) || (memory.focused().is_none() && memory.had_focus_last_frame(id)))
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        if query.is_empty() { ui.memory_mut(|memory| memory.surrender_focus(id)); }
        else {
            query.clear();
            // (Escape clears egui's focus before widgets run: Find stays ready for typing.)
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
    let response = widgets::search_field(ui, query, hint, width, Some(id));
    // (Up and down are nothing to its one line: they go on from it, down to the first of what it found, whatever
    // stands nearest under its middle.)
    ui.memory_mut(|memory| memory.set_focus_lock_filter(id, EventFilter { horizontal_arrows: true, ..Default::default() }));
    if response.has_focus() && ui.input(|input| input.modifiers.is_none() && input.key_pressed(Key::ArrowDown)) {
        let pass = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|data| data.insert_temp(down_from_search(), pass));
    }
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(hint));
    if find || response.gained_focus() { response.scroll_to_me(None); }
    response
}

/// What an empty library's plate shows beside its words: a search that found nothing, a list
/// of favourites still to make, a collection still to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    Search,
    Favourites,
    Collection,
}

/// What a library shows on its own `screen` when nothing passes its search and filters: a `mark`, its
/// `words` (translated), then, in one row under them, CLEAR FILTERS where a search or a filter is
/// set (`filters`) and the page's own buttons after it (`more`). Whether CLEAR FILTERS was
/// pressed. (Every library says it so: its own words, its buttons in the same place.)
pub fn nothing_in(ui: &mut Ui, screen: &Screen, mark: Empty, words: &str, filters: bool, more: impl FnOnce(&mut Ui)) -> bool {
    screen.glass(ui);
    let view = screen.view();
    // (In the upper half of a tall one, in the middle of a low one.)
    let width = (view.width() - 2.0 * screen.inset()).clamp(1.0, 480.0);
    let top = view.min.y + ((view.height() - 110.0) * 0.36).max(space::S);
    let place = Rect::from_min_max(pos2(view.center().x - width / 2.0, top), pos2(view.center().x + width / 2.0, view.max.y.max(top + 1.0)));
    let clear = ui.scope_builder(UiBuilder::new().max_rect(place).layout(Flow::top_down(egui::Align::Min)), |ui| told_empty(ui, mark, words, filters, more)).inner;
    screen.steel(ui, |_| {});
    clear
}

/// An empty list's mark in a square socket, its words and its buttons beside it.
fn told_empty(ui: &mut Ui, mark: Empty, words: &str, filters: bool, more: impl FnOnce(&mut Ui)) -> bool {
    const SOCKET: f32 = 50.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = space::L;
        let (socket, _) = ui.allocate_exact_size(vec2(SOCKET, SOCKET), Sense::hover());
        paint_empty_mark(ui, socket, mark);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(words).font(body(14.5)).color(TEXT)).wrap());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let clear = filters && ui.add(widgets::ActionButton::secondary("CLEAR FILTERS").height(widgets::CONTROL_HEIGHT)).clicked();
                more(ui);
                clear
            }).inner
        }).inner
    }).inner
}

/// An empty list's mark in its dark socket: a magnifier, a star, or a card with a plus.
fn paint_empty_mark(ui: &Ui, socket: Rect, mark: Empty) {
    if !ui.is_rect_visible(socket) { return; }
    let painter = ui.painter();
    let c = socket.center();
    let mut works = Works::new(ui.ctx(), 0.74);
    works.of(socket).glass(socket.shrink(4.0), PANEL);
    works.slim(socket);
    painter.add(works.done());
    let ink = Stroke::new(2.2, CREAM_DIM);
    match mark {
        Empty::Search => {
            let lens = c + vec2(-3.0, -3.0);
            painter.circle_stroke(lens, 8.5, ink);
            painter.line_segment([lens + vec2(6.2, 6.2), lens + vec2(12.5, 12.5)], Stroke::new(3.2, CREAM_DIM));
        }
        Empty::Favourites => star(painter, c, 11.5, CREAM_DIM),
        Empty::Collection => {
            let card = Rect::from_center_size(c + vec2(-2.0, 1.0), vec2(20.0, 16.0));
            painter.rect_stroke(card, 0.0, ink, StrokeKind::Middle);
            let plus = c + vec2(8.0, -7.0);
            painter.rect_filled(Rect::from_center_size(plus, vec2(11.0, 11.0)), 0.0, PANEL);
            painter.line_segment([plus + vec2(-4.0, 0.0), plus + vec2(4.0, 0.0)], Stroke::new(2.0, LIVE));
            painter.line_segment([plus + vec2(0.0, -4.0), plus + vec2(0.0, 4.0)], Stroke::new(2.0, LIVE));
        }
    }
}

// ---- Toolbars ------------------------------------------------------------------------------------

/// How well a name answers a search, both in lower case: 0, the very name; 1, it begins with it; 2, one of
/// its words does; 3, it is found in it elsewhere, or not in the name but in what else was looked through.
pub fn nearness(name: &str, query: &str) -> u8 {
    if name == query { 0 }
        else if name.starts_with(query) { 1 }
        else if name.split(|c: char| !c.is_alphanumeric()).any(|word| !word.is_empty() && word.starts_with(query)) { 2 }
        else { 3 }
}

/// Whether a click now is the mouse's on what has only just come up (`fresh`: `ta_ui::fresh`), the second of a
/// double click on what stood there before. The keys come to a button one press after another, as fast as the
/// player's fingers: a name, Enter and Enter is a player who knows the way.
pub fn clicked_early(ctx: &egui::Context, fresh: bool) -> bool {
    fresh && ctx.input(|input| input.pointer.any_down() || input.pointer.any_released())
}

/// How a control of a library's toolbar takes up room its row has spare ([`flow`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grow {
    /// It keeps its width.
    No,
    /// It grows on any row, up to this wide (a search field).
    Up(f32),
    /// It grows on a full row only (one the next control did not fit on): the filters' boxes,
    /// widened so the row reaches the page's edge.
    Full,
}

/// A control of a library's toolbar as [`flow`] lays it out: the width it needs, how it grows,
/// whether it stands at its row's right end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    pub width: f32,
    pub grow: Grow,
    pub right: bool,
}

impl Tool {
    pub fn new(width: f32) -> Self { Tool { width, grow: Grow::No, right: false } }
    pub fn grow(mut self, grow: Grow) -> Self { self.grow = grow; self }
    /// At its row's right end (the controls so marked together, in their order).
    pub fn right(mut self) -> Self { self.right = true; self }
}

/// A toolbar's rows `room` wide, `gap` between controls: as many controls on each as fit, in
/// order (one wider than the room alone on its row, as wide as the room); the room a row has
/// spare goes to its growing controls ([`Grow`]), shared evenly, each up to its most. Each row
/// lists its controls (their places in `tools`) and the widths they take.
pub fn flow(tools: &[Tool], room: f32, gap: f32) -> Vec<Vec<(usize, f32)>> {
    let room = room.max(1.0);
    let mut rows: Vec<(Vec<usize>, bool)> = Vec::new();
    let (mut current, mut used) = (Vec::new(), 0.0);
    for (at, tool) in tools.iter().enumerate() {
        let width = tool.width.min(room);
        if !current.is_empty() && used + gap + width > room {
            // (Full: it is the room that ended it.)
            rows.push((std::mem::take(&mut current), true));
            used = 0.0;
        }
        used += if current.is_empty() { width } else { gap + width };
        current.push(at);
    }
    if !current.is_empty() { rows.push((current, false)); }
    rows.into_iter().map(|(row, full)| {
        let mut widths: Vec<f32> = row.iter().map(|&at| tools[at].width.min(room)).collect();
        let most = |at: usize| match tools[at].grow {
            Grow::No => 0.0,
            Grow::Up(most) => most,
            Grow::Full => if full { f32::INFINITY } else { 0.0 },
        };
        let mut spare = room - widths.iter().sum::<f32>() - gap * (row.len() - 1) as f32;
        // (Shared evenly; what one cannot take, past its most, goes round the others again.)
        for _ in 0..row.len() {
            let open: Vec<usize> = (0..row.len()).filter(|&k| widths[k] < most(row[k]) - 0.01).collect();
            if spare < 0.5 || open.is_empty() { break; }
            let share = spare / open.len() as f32;
            for k in open {
                let take = share.min(most(row[k]) - widths[k]);
                widths[k] += take;
                spare -= take;
            }
        }
        row.into_iter().zip(widths).collect()
    }).collect()
}

/// Which of a list is shown and what is looked for in it, in one row as wide as the ui: a choice of the `options`
/// (translated), each with how many it holds where all of that has the room, and a [`search`] box after it.
pub fn sift<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str, usize)], query: &mut String, id: Id, hint: &str, shortcuts: bool) {
    /// What a part of the choice takes beside its words, at least.
    const SEGMENT: f32 = 27.0;
    ui.horizontal(|ui| {
        let (room, gap, tall) = (ui.available_width(), 10.0, ui.available_height().max(widgets::CONTROL_HEIGHT));
        ui.spacing_mut().item_spacing.x = gap;
        ui.spacing_mut().interact_size.y = tall;
        let across = (room * 0.3).clamp(120.0, 340.0);
        let counted: Vec<String> = options.iter().map(|(_, label, count)| format!("{label} {}", ta_ui::i18n::grouped(*count as u64))).collect();
        let wide: f32 = counted.iter().map(|label| widgets::galley(ui, RichText::new(label).font(strong(13.0))).size().x + SEGMENT).sum();
        let whole = wide <= room - across - gap;
        let labels: Vec<(T, &str)> = options.iter().zip(&counted).map(|((value, label, _), counted)| (*value, if whole { counted.as_str() } else { *label })).collect();
        ui.allocate_ui(vec2(room - across - gap, tall), |ui| widgets::segmented_raw_fill(ui, value, &labels));
        search(ui, query, id, hint, ui.available_width(), shortcuts);
    });
}

/// How wide `ta_ui`'s segmented choice of `labels` (translated) can stand: the least it keeps its
/// lettering's size in (each segment its own lettering's width, 14 points each side, 58 at
/// least), and as wide as it is where it has the room (each as wide as the widest). Drawn filling
/// what it is given ([`widgets::segmented_fill`]), it reaches the end of its room.
pub fn segmented_width(ui: &Ui, labels: &[&str]) -> (f32, f32) {
    let widths: Vec<f32> = labels.iter()
        .map(|label| widgets::galley(ui, RichText::new(ta_ui::i18n::t(label)).font(strong(12.5))).size().x)
        .collect();
    let least = widths.iter().map(|width| (width + 28.0).max(58.0)).sum::<f32>();
    let widest = widths.iter().copied().fold(0.0, f32::max);
    (least.ceil(), ((widest + 28.0).max(58.0) * labels.len() as f32).ceil())
}

/// Draws a toolbar's rows ([`flow`]'s) `gap` apart: `tool(ui, at, width)` draws the control at
/// `at` in `tools`, `width` wide; the controls marked [`Tool::right`] at their row's right end.
pub fn toolbar(ui: &mut Ui, tools: &[Tool], gap: f32, mut tool: impl FnMut(&mut Ui, usize, f32)) {
    let room = ui.available_width();
    for row in flow(tools, room, gap) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let used: f32 = row.iter().map(|(_, width)| width).sum::<f32>() + gap * (row.len() - 1) as f32;
            let mut pushed = false;
            for (at, width) in row {
                if tools[at].right && !pushed {
                    pushed = true;
                    // (The gap before it is the row's own, counted in `used`.)
                    ui.add_space((room - used).max(0.0));
                }
                tool(ui, at, width);
            }
        });
    }
}

// ---- Pictures -----------------------------------------------------------------------------------

/// A picture made for a card, and the size of what it shows where the maker learnt it on the
/// way (a map's cells).
pub struct Picture {
    pub image: egui::ColorImage,
    pub size: Option<(u32, u32)>,
}

type Make = Box<dyn FnOnce() -> anyhow::Result<Picture> + Send>;
type Made = (String, Result<Picture, String>);

struct Queue {
    jobs: Mutex<VecDeque<(String, Make)>>,
    ready: Condvar,
    stop: AtomicBool,
}

/// Pictures made on worker threads, those asked for to show ahead of those only looked
/// ahead for (`prefetch`: the maker caches them and their size is kept). A bounded queue;
/// textures for at most `cap` pictures, the least recently shown let go first.
pub struct Pictures {
    name: &'static str,
    threads: usize,
    cap: usize,
    /// How the textures are drawn (smoothly, and to their edges unless repeated).
    options: egui::TextureOptions,
    queue: Option<Arc<Queue>>,
    workers: Vec<JoinHandle<()>>,
    results: Option<mpsc::Receiver<Made>>,
    pending: HashSet<String>,
    show: HashSet<String>,
    /// The pictures that could not be made, and why.
    failed: HashMap<String, String>,
    textures: HashMap<String, (TextureHandle, u64)>,
    sizes: HashMap<String, (u32, u32)>,
    frame: u64,
    made: u64,
}

const QUEUE_CAP: usize = 512;

impl Pictures {
    pub fn new(name: &'static str, threads: usize, cap: usize) -> Self {
        Self { name, threads, cap, options: egui::TextureOptions::LINEAR, queue: None, workers: Vec::new(), results: None, pending: HashSet::new(), show: HashSet::new(),
            failed: HashMap::new(), textures: HashMap::new(), sizes: HashMap::new(), frame: 0, made: 0 }
    }

    /// Its textures drawn so (a picture repeated across what it fills: `TextureWrapMode::Repeat`).
    pub fn options(mut self, options: egui::TextureOptions) -> Self {
        self.options = options;
        self
    }

    /// Lets go of every texture, and of the pictures still waiting their turn (those being made
    /// are let go as they come in): none of them is on show any more.
    pub fn clear(&mut self) {
        if self.textures.is_empty() && self.show.is_empty() { return; }
        self.drop_queued();
        self.show.clear();
        self.textures.clear();
    }

    /// The picture for `key`, if made (it counts as shown this frame).
    pub fn get(&mut self, key: &str) -> Option<TextureHandle> {
        let frame = self.frame;
        self.textures.get_mut(key).map(|(texture, used)| { *used = frame; texture.clone() })
    }

    /// Whether `key`'s picture is made, without counting it as shown.
    pub fn has(&self, key: &str) -> bool { self.textures.contains_key(key) }

    /// Whether `key` still needs asking for to show: not made, not on its way to show, not failed.
    pub fn wanted(&self, key: &str) -> bool {
        !self.textures.contains_key(key) && !self.show.contains(key) && !self.failed.contains_key(key)
    }

    pub fn failed(&self, key: &str) -> bool { self.failed.contains_key(key) }

    /// Why `key`'s picture could not be made, if it could not.
    pub fn failure(&self, key: &str) -> Option<&str> { self.failed.get(key).map(String::as_str) }

    /// How many pictures could not be made (it changes as more fail, or failures are forgotten).
    pub fn failures(&self) -> usize { self.failed.len() }

    /// What a maker learnt of `key`'s size, kept after its texture is let go.
    pub fn size(&self, key: &str) -> Option<(u32, u32)> { self.sizes.get(key).copied() }

    /// How many pictures (or sizes) have come in: a page's cached order changes with it.
    pub fn generation(&self) -> u64 { self.made }

    /// How many are asked for and not in yet, to show or looked ahead for.
    pub fn coming(&self) -> usize { self.pending.len() }

    /// Asks for `key`'s picture to show: made by `make` on a worker, ahead of everything asked
    /// for before.
    pub fn request(&mut self, key: String, make: impl FnOnce() -> anyhow::Result<Picture> + Send + 'static) {
        if !self.wanted(&key) { return; }
        let Some(queue) = self.queue() else { return };
        let mut jobs = queue.jobs.lock().unwrap_or_else(|e| e.into_inner());
        if self.pending.contains(&key) {
            // (Looked ahead for and not yet started: it moves to the front.)
            if let Some(at) = jobs.iter().position(|(queued, _)| *queued == key)
                && let Some(job) = jobs.remove(at) {
                jobs.push_front(job);
            }
        } else {
            jobs.push_front((key.clone(), Box::new(make)));
            self.pending.insert(key.clone());
        }
        self.show.insert(key);
        self.trim(&mut jobs);
        queue.ready.notify_one();
    }

    /// Drops the pictures still waiting their turn (not those being made, which come in as
    /// usual): their makers let go of what they hold, the maps' mounted archives.
    pub fn drop_queued(&mut self) {
        let Some(queue) = &self.queue else { return };
        let mut jobs = queue.jobs.lock().unwrap_or_else(|e| e.into_inner());
        for (key, _) in jobs.drain(..) {
            self.pending.remove(&key);
            self.show.remove(&key);
        }
    }

    /// Forgets which pictures could not be made, so that they are tried again (the content they
    /// are made from read again).
    pub fn forget_failures(&mut self) { self.failed.clear(); }

    /// Looks ahead for `key`: made after everything asked for to show, its size kept, no texture.
    pub fn prefetch(&mut self, key: String, make: impl FnOnce() -> anyhow::Result<Picture> + Send + 'static) {
        if self.textures.contains_key(&key) || self.pending.contains(&key) || self.failed.contains_key(&key) || self.sizes.contains_key(&key) { return; }
        let Some(queue) = self.queue() else { return };
        let mut jobs = queue.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.push_back((key.clone(), Box::new(make)));
        self.pending.insert(key);
        self.trim(&mut jobs);
        queue.ready.notify_one();
    }

    /// (A long scroll asks for more than can be made: the last in line give way.)
    fn trim(&mut self, jobs: &mut VecDeque<(String, Make)>) {
        while jobs.len() > QUEUE_CAP {
            if let Some((old, _)) = jobs.pop_back() {
                self.pending.remove(&old);
                self.show.remove(&old);
            }
        }
    }

    fn queue(&mut self) -> Option<Arc<Queue>> {
        if self.workers.is_empty() {
            let queue = Arc::new(Queue { jobs: Mutex::new(VecDeque::new()), ready: Condvar::new(), stop: AtomicBool::new(false) });
            let (send, receive) = mpsc::channel();
            for n in 0..self.threads.max(1) {
                let (queue, send) = (queue.clone(), send.clone());
                match std::thread::Builder::new().name(format!("{} pictures {n}", self.name)).spawn(move || work(&queue, &send)) {
                    Ok(worker) => self.workers.push(worker),
                    Err(error) => log::warn!("could not start a picture worker: {error}"),
                }
            }
            if self.workers.is_empty() { return None; }
            self.queue = Some(queue);
            self.results = Some(receive);
        }
        self.queue.clone()
    }

    /// Takes in the pictures made since the last frame (a few a frame, so that a burst of them
    /// does not stall one) and lets go of the least recently shown beyond the cap.
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        let Some(results) = &self.results else { return };
        let arrived: Vec<Made> = std::iter::from_fn(|| results.try_recv().ok()).take(16).collect();
        for (key, result) in arrived {
            self.pending.remove(&key);
            let show = self.show.remove(&key);
            self.made += 1;
            match result {
                Ok(picture) => {
                    if let Some(size) = picture.size { self.sizes.insert(key.clone(), size); }
                    if show {
                        let texture = ctx.load_texture(format!("{}:{key}", self.name), picture.image, self.options);
                        self.textures.insert(key, (texture, self.frame));
                    }
                }
                Err(error) => {
                    log::debug!("{} picture {key}: {error}", self.name);
                    self.failed.insert(key, error);
                }
            }
        }
        if self.textures.len() > self.cap {
            // (None the page shows, however many it does: it would ask for it again, and never come to rest.)
            let mut used: Vec<_> = self.textures.iter().filter(|(_, (_, frame))| frame + 2 < self.frame).map(|(key, (_, frame))| (*frame, key.clone())).collect();
            used.sort();
            for (_, key) in used.into_iter().take(self.textures.len() - self.cap) { self.textures.remove(&key); }
        }
        if !self.pending.is_empty() { ctx.request_repaint_after(std::time::Duration::from_millis(30)); }
    }

    /// Nothing asked for is still being made.
    pub fn idle(&self) -> bool { self.pending.is_empty() }

    /// Drops the asks not yet started (another picture is wanted instead).
    pub fn cancel_queued(&mut self) {
        if let Some(queue) = &self.queue {
            let mut jobs = queue.jobs.lock().unwrap_or_else(|e| e.into_inner());
            for (key, _) in jobs.drain(..) {
                self.pending.remove(&key);
                self.show.remove(&key);
            }
        }
    }
}

fn work(queue: &Queue, send: &mpsc::Sender<Made>) {
    loop {
        let (key, make) = {
            let mut jobs = queue.jobs.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if queue.stop.load(Ordering::Relaxed) { return; }
                if let Some(job) = jobs.pop_front() { break job; }
                jobs = queue.ready.wait(jobs).unwrap_or_else(|e| e.into_inner());
            }
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("the picture could not be made")))
            .map_err(|error| format!("{error:#}"));
        if send.send((key, result)).is_err() { return; }
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        if let Some(queue) = &self.queue {
            queue.stop.store(true, Ordering::Relaxed);
            queue.jobs.lock().unwrap_or_else(|e| e.into_inner()).clear();
            queue.ready.notify_all();
        }
        self.results = None;
        for worker in self.workers.drain(..) { let _ = worker.join(); }
    }
}

/// The pictures' disk cache folder for `kind` under the launcher's data folder.
pub fn cache_dir(data: &Path, kind: &str) -> PathBuf {
    data.join("cache").join("pictures").join(kind)
}

/// Where the picture cached under `key` (its content's identity) is kept in `dir`.
pub fn cache_file(dir: &Path, key: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    dir.join(format!("{:x}.jpg", Sha256::digest(key.as_bytes())))
}

/// Deletes the pictures cached in `dir` but those cached under `keys` (with what is kept beside
/// each: a map's size): those of things gone, or changed since (a picture is cached by its
/// content's identity), are not kept for ever. Only the cache's own files go (a picture's name is
/// its key's digest), and those still being written are left alone unless an hour old.
pub fn prune_cache(dir: &Path, keys: &[String]) {
    use sha2::{Digest, Sha256};
    let keep: HashSet<String> = keys.iter().map(|key| format!("{:x}", Sha256::digest(key.as_bytes()))).collect();
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut gone = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else { continue };
        let digest = name.split('.').next().unwrap_or_default();
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) || !entry.file_type().is_ok_and(|kind| kind.is_file()) { continue; }
        let stale = if name.ends_with(".part") {
            entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|at| at.elapsed().ok()).is_some_and(|age| age > std::time::Duration::from_secs(3600))
        } else {
            (name.ends_with(".jpg") || name.ends_with(".size")) && !keep.contains(digest)
        };
        if stale && std::fs::remove_file(&path).is_ok() { gone += 1; }
    }
    if gone > 0 { log::info!("{gone} cached pictures of things no longer there let go of in {}", dir.display()); }
}

/// Keeps the `most` pictures last written to `dir`, and lets the older ones go: for pictures of what
/// comes and goes, a battle's land, with no list of those still wanted.
pub fn trim_cache(dir: &Path, most: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut pictures: Vec<_> = entries.flatten()
        .filter(|entry| entry.path().extension().is_some_and(|x| x == "jpg"))
        .filter_map(|entry| Some((entry.metadata().ok().filter(|meta| meta.is_file())?.modified().ok()?, entry.path())))
        .collect();
    pictures.sort_unstable_by(|a, b| b.cmp(a));
    for (_, path) in pictures.drain(most.min(pictures.len())..) {
        let _ = std::fs::remove_file(path);
    }
}

/// Reads a cached picture, if there is one.
pub fn read_cached(path: &Path) -> Option<egui::ColorImage> {
    read_picture(path, 16 << 20)
}

/// Cached and benchmark pictures are user-writable. Bound the encoded file and
/// decoder allocations before reading pixels, including compressed image bombs.
pub(crate) fn read_picture(path: &Path, max_bytes: u64) -> Option<egui::ColorImage> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > max_bytes { return None; }
    let mut bytes = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > max_bytes { return None; }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let picture = reader.decode().ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], picture.as_raw()))
}

/// Writes a picture to the cache (best effort: a picture not kept is made again next time).
pub fn write_cached(path: &Path, picture: &egui::ColorImage) {
    use std::io::Write;
    let Some(folder) = path.parent() else { return };
    if std::fs::create_dir_all(folder).is_err() { return; }
    let rgb: Vec<u8> = picture.pixels.iter().flat_map(|p| { let [r, g, b, _] = p.to_array(); [r, g, b] }).collect();
    // (Written beside and moved in, so that no reader sees half a file.)
    let partial = path.with_extension(format!("{}.part", std::process::id()));
    let written = std::fs::File::create(&partial).ok().and_then(|file| {
        let mut writer = std::io::BufWriter::new(file);
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 90);
        encoder.encode(&rgb, picture.size[0] as u32, picture.size[1] as u32, image::ExtendedColorType::Rgb8).ok()?;
        writer.flush().ok()
    });
    if written.is_none() || std::fs::rename(&partial, path).is_err() { let _ = std::fs::remove_file(&partial); }
}

// ---- The bays ---------------------------------------------------------------------------------

/// How a screen's bays stand: so many side by side, each as large as `card`. They share their edges: the bars between
/// them run along those.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub columns: usize,
    pub card: Vec2,
    /// They end short of the screen's right conduit: the list's scroll bar has a channel of its own there ([`bays`]).
    pub lane: bool,
    /// No bars between them: what they hold lies on one glass (medals in a case).
    pub bare: bool,
}

/// As many columns as hold cards at least `least` wide, the cards sharing the `width`, each `ratio` times as tall as
/// it is wide plus `extra` points for its words.
pub fn layout(width: f32, least: f32, ratio: f32, extra: f32) -> Layout {
    let columns = ((width / least).floor() as usize).max(1);
    let across = width.max(1.0) / columns as f32;
    Layout { columns, card: vec2(across, (across * ratio + extra).round()), lane: false, bare: false }
}

/// How narrow a grid's cards may be, `width` across, for cards at least `least` wide: on a wide page (a large screen,
/// the libraries taking all of it) somewhat wider, so that their pictures are seen at a size, not shrunk among many.
pub fn card_least(width: f32, least: f32) -> f32 { (width / 4.4).clamp(least, least * 1.35) }

/// A list's layout: one column of rows `height` tall.
pub fn rows(width: f32, height: f32) -> Layout {
    Layout { columns: 1, card: vec2(width.max(1.0), height), lane: false, bare: false }
}

/// How a library's bays stand in its `screen`: the cards of its sections, `counts` of them, laid out in a width by
/// `make`. All in sight, they go from conduit to conduit; more than that, they leave a channel for their scroll bar.
pub fn bays(screen: &Screen, counts: &[usize], make: impl Fn(f32) -> Layout) -> Layout {
    let high = screen.view().height();
    let whole = make(screen.path.width());
    let (rows, length) = section_rows(counts, whole);
    if length <= high { return whole; }
    let beside = Layout { lane: true, ..make((screen.path.width() - channel(screen.weight)).max(1.0)) };
    if section_rows(counts, beside).1 > high { return beside; }
    // (Narrower they are lower, and all in sight again: from conduit to conduit then, as much lower as that takes.)
    let cards = rows.iter().filter(|(_, row)| matches!(row, Row::Cards(..))).count().max(1) as f32;
    let headings = length - cards * whole.card.y;
    Layout { card: vec2(whole.card.x, ((high - headings) / cards).floor()), ..whole }
}

/// What a screen's scroll bar takes at its right: half its conduit, the bar's lane, half the bar that closes the bays.
pub fn channel(weight: f32) -> f32 { steel::half(weight) + ta_ui::scroll::LANE + steel::rib_half(weight) }

/// What a library's page needs under its head: a whole bay of its screen, or a few rows of its list, and as much as
/// shows the chosen one's picture, its name and its first button beside them.
pub fn least_under(weight: f32, layout: Layout) -> f32 {
    (Screen::over(weight) + 2.0 * steel::half(weight) + layout.card.y).max(240.0)
}

/// What the details of the chosen one need under the head where they have taken the library's place: with less than that
/// of the window left for them (the interface at twice its size in a small one) they stand beside their picture, all of
/// that in sight, and scroll by themselves.
pub const ALONE: f32 = 120.0;

/// `page` needs what stands over here, and `more` under it: in a window with less it scrolls as a whole
/// (`LauncherApp::central`, by [`needed`]), from the frame after this was measured.
pub fn needs(ui: &Ui, page: crate::app::Page, more: f32) {
    let least = (ui.cursor().top() - ui.max_rect().top() + more).ceil();
    if needed(ui.ctx(), page) != least {
        ui.ctx().data_mut(|data| data.insert_temp(needs_id(page), least));
        ui.ctx().request_repaint();
    }
}

/// The least height a library's page said it needs ([`needs`]); nothing before it has been drawn.
pub fn needed(ctx: &Context, page: crate::app::Page) -> f32 { ctx.data(|data| data.get_temp(needs_id(page))).unwrap_or(0.0) }

fn needs_id(page: crate::app::Page) -> Id { Id::new(("library_needs", page)) }

/// The cards still to come while a library is looked through: its screen with its bays in the dark, each one's picture
/// and the bars of its words, fading down the page, a faint light passing over them (held still under reduced motion
/// and in the background). `extra` is what a bay keeps for its words.
pub fn skeleton(ui: &mut Ui, screen: &Screen, layout: Layout, extra: f32) {
    screen.glass(ui);
    let view = screen.view();
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(view));
    let rows = ((view.height() / layout.card.y).ceil() as usize).max(1);
    let inset = screen.inset();
    for row in 0..rows {
        let fade = 1.0 - row as f32 / (rows as f32 + 0.5);
        for column in 0..layout.columns {
            let bay = Rect::from_min_size(pos2(screen.path.min.x + column as f32 * layout.card.x, view.min.y + row as f32 * layout.card.y), layout.card);
            if layout.card.y < LOW {
                // (A list's row: its picture at the left, its words beside it.)
                let picture = bay.with_max_x(bay.min.x + bay.height() * 1.3);
                painter.rect_filled(picture, 0.0, INSET.gamma_multiply(fade));
                painter.rect_filled(Rect::from_min_size(pos2(picture.max.x + 14.0, bay.min.y + bay.height() * 0.28), vec2(bay.width() * 0.26, 10.0)), 0.0, LINE.gamma_multiply(0.7 * fade));
                painter.rect_filled(Rect::from_min_size(pos2(picture.max.x + 14.0, bay.min.y + bay.height() * 0.58), vec2(bay.width() * 0.18, 7.0)), 0.0, LINE.gamma_multiply(0.45 * fade));
                continue;
            }
            let picture = bay.with_max_y((bay.max.y - extra).max(bay.min.y));
            painter.rect_filled(picture, 0.0, INSET.gamma_multiply(fade));
            painter.add(metal::shade_inside(picture, 13.0 * screen.weight, 0.75));
            let y = picture.max.y + extra * 0.2;
            painter.rect_filled(Rect::from_min_size(pos2(bay.min.x + inset, y), vec2(bay.width() * 0.5, extra * 0.2)), 0.0, LINE.gamma_multiply(0.7 * fade));
            painter.rect_filled(Rect::from_min_size(pos2(bay.min.x + inset, y + extra * 0.34), vec2(bay.width() * 0.32, extra * 0.13)), 0.0, LINE.gamma_multiply(0.45 * fade));
        }
    }
    if !ta_ui::motion::still(ui.ctx()) {
        // (A band of light, leaning, crossing every 1.8 s.)
        let k = (ui.input(|i| i.time) % 1.8 / 1.8) as f32;
        let x = view.min.x - 240.0 + (view.width() + 480.0) * k;
        let band = vec![pos2(x, view.min.y), pos2(x + 140.0, view.min.y), pos2(x + 20.0, view.max.y), pos2(x - 120.0, view.max.y)];
        painter.add(egui::Shape::convex_polygon(band, Color32::from_white_alpha(7), Stroke::NONE));
        ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
    }
    let all: Vec<(f32, Row)> = (0..rows).map(|row| (row as f32 * layout.card.y, Row::Cards(row * layout.columns, layout.columns))).collect();
    let mut own = ui.new_child(UiBuilder::new().max_rect(view));
    own.set_clip_rect(ui.clip_rect().intersect(Rect::from_x_y_ranges(ui.clip_rect().x_range(), view.y_range())));
    bars(&own, screen, &all, layout, view.min.y, rows as f32 * layout.card.y);
    screen.steel(ui, |works| if layout.lane { works.divider(screen.path.min.x + layout.card.x * layout.columns as f32, screen.path.min.y, screen.path.max.y); });
}

/// How wide the chosen one stands beside its library, on a page `page` wide: about a third of it, never so narrow that
/// its buttons crowd.
pub fn details_width(page: f32) -> f32 { (page * 0.31).clamp(300.0, 620.0).min(page * 0.5).floor() }

/// A page's room parted for a library and the chosen one beside it: their rooms, conduit to conduit apart.
pub fn side_by_side(ctx: &Context, room: Rect) -> (Rect, Rect) {
    let details = details_width(room.width());
    let right = room.with_min_x(room.max.x - details);
    (room.with_max_x((right.min.x - screen::apart(screen::weight(ctx))).max(room.min.x + 1.0)), right)
}

/// The width a grid's cards share in `width` (the scroll lane kept beside them).
pub fn grid_width(width: f32) -> f32 { (width - ta_ui::scroll::LANE - 2.0).max(1.0) }

/// A card a list has drawn this frame: its place in the list, what of it takes the keys, and where
/// it stands.
pub type Drawn = (usize, Id, Rect);

/// The arrow keys (a gamepad's moves come as them) in a list of cards laid out in `rows` (each the
/// first card's index and how many it holds), those `drawn` this frame: from card to card, off the
/// list only where it has no more of them that way. (egui's own go to what is nearest by its
/// middle: from the first row in sight up to what stands over the list, though the row above is
/// there, a card's height away.) In a list a card wide, right goes in to what a card has on it (a
/// mod's switch, its moves in the load order) and left comes back out; up and down go on from there
/// as from the card. Returns the card they have just gone to.
pub fn arrows(ui: &Ui, drawn: &[Drawn], rows: impl FnOnce() -> Vec<(usize, usize)>) -> Option<usize> {
    // (Down, in the search over it: to the first it lists.)
    if ui.data_mut(|data| data.remove_temp::<u64>(down_from_search())) == Some(ui.ctx().cumulative_pass_nr())
        && let Some(first) = drawn.iter().min_by_key(|card| card.0)
    {
        ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
        ui.memory_mut(|m| {
            m.move_focus(FocusDirection::None);
            m.request_focus(first.1);
        });
        ui.ctx().request_repaint();
        return Some(first.0);
    }
    let focused = ui.memory(|m| m.focused())?;
    let &card = drawn.iter().find(|card| card.1 == focused).or_else(|| {
        let on = ui.ctx().read_response(focused)?;
        let at = on.rect.center();
        drawn.iter().find(|card| card.2.contains(at) && ui.clip_rect().contains(at) && on.layer_id == ui.layer_id())
    })?;
    // (The list's to give away: egui takes the first of them as a frame begins.)
    ui.memory_mut(|m| m.set_focus_lock_filter(focused, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
    let ways = [(Key::ArrowUp, FocusDirection::Up), (Key::ArrowDown, FocusDirection::Down), (Key::ArrowLeft, FocusDirection::Left), (Key::ArrowRight, FocusDirection::Right)];
    let (key, way) = ui.input(|i| ways.into_iter().find(|&(key, _)| i.modifiers.is_none() && i.key_pressed(key)))?;
    let rows = rows();
    let next = step(&rows, card.0, way);
    let to = match next {
        Some(next) => drawn.iter().find(|card| card.0 == next).map(|card| card.1),
        // (One alone in its row, where the list begins with such.)
        None => (rows.first().is_some_and(|row| row.1 == 1) && rows.contains(&(card.0, 1))).then(|| along(ui, card, focused, way)).flatten(),
    };
    if to.is_none() && next.is_none() {
        let pass = ui.ctx().cumulative_pass_nr();
        if way == FocusDirection::Right && ui.data(|data| data.get_temp::<u64>(way_on("asked"))) == Some(pass) {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
            ui.data_mut(|data| data.insert_temp(way_on("gone"), pass));
            return None;
        }
        if way == FocusDirection::Up && let Some(over) = over(ui, card.2) {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            ui.memory_mut(|m| {
                m.move_focus(FocusDirection::None);
                m.request_focus(over);
            });
            return None;
        }
        ui.memory_mut(|m| m.move_focus(way));
        return None;
    }
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    ui.memory_mut(|m| m.move_focus(FocusDirection::None));
    match to {
        Some(to) => ui.memory_mut(|m| m.request_focus(to)),
        // (The wheel has turned the list on from the card that has them: back to it first.)
        None => ui.scroll_to_rect(card.2, None),
    }
    ui.ctx().request_repaint();
    to.and(next)
}

/// What Up leads to from a `card` of a list's first row: of what stands beside one another right over the list, the
/// nearest. (To egui that is within 45 degrees of straight up, and over the first columns is a page's name: from there
/// the keys went nowhere.)
fn over(ui: &Ui, card: Rect) -> Option<Id> {
    let (view, at) = (ui.clip_rect(), card.center().x);
    let above: Vec<(Id, Rect)> = ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(ui.layer_id())
        .filter(|w| w.enabled && w.sense.is_focusable() && w.rect.max.y <= view.min.y && w.rect.center().x >= view.min.x).map(|w| (w.id, w.rect)).collect());
    let lowest = above.iter().map(|(_, rect)| rect.max.y).fold(f32::NEG_INFINITY, f32::max);
    let aside = |rect: &Rect| (rect.min.x - at).max(at - rect.max.x).max(0.0);
    above.iter().filter(|(_, rect)| rect.max.y > lowest - 12.0).min_by(|a, b| aside(&a.1).total_cmp(&aside(&b.1))).map(|(id, _)| *id)
}

/// Where the passes are kept that a page asked for the way on in, and that the keys went it in ([`leads_on`]).
fn way_on(what: &str) -> Id { Id::new(("library_way_on", what)) }

/// Right, off the end of a row of the list drawn next, goes on to what its details beside it are for: the page has
/// the keys sent there where [`gone_on`] says so after the list. (egui's own way is to whatever stands level with the
/// card: from one map to its star, from the next to its skirmish.)
pub fn leads_on(ui: &Ui) {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|data| data.insert_temp(way_on("asked"), pass));
}

/// Whether Right has just left the list for its details ([`leads_on`]).
pub fn gone_on(ui: &Ui) -> bool { ui.data_mut(|data| data.remove_temp::<u64>(way_on("gone"))) == Some(ui.ctx().cumulative_pass_nr()) }

/// Left, from what stands first in its row in the details (`pane`) beside a list, goes back to the list's chosen
/// card (`chosen`, where the list has it). (egui's own way is to the card level with it: another, and the one chosen
/// then.) Whether the list has gone on from that card since, and is to bring it back into sight.
pub fn goes_back(ui: &Ui, pane: Rect, chosen: impl FnOnce() -> Option<Id>) -> bool {
    if !ui.input(|i| i.modifiers.is_none() && i.key_pressed(Key::ArrowLeft)) { return false; }
    let Some(on) = ui.memory(|m| m.focused()).and_then(|focused| ui.ctx().read_response(focused)) else { return false };
    if on.layer_id != ui.layer_id() || !pane.contains(on.rect.center()) { return false; }
    // (What it stands in, a pane that scrolls, is not before it.)
    let before = ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(ui.layer_id()).any(|w| w.enabled && w.sense.is_focusable() && w.id != on.id
        && pane.contains(w.rect.center()) && w.rect.center().x < on.rect.left() && w.rect.y_range().intersects(on.rect.y_range()) && !w.rect.contains_rect(on.rect)));
    if before { return false; }
    let Some(card) = chosen() else { return false };
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft));
    ui.memory_mut(|m| {
        m.move_focus(FocusDirection::None);
        m.request_focus(card);
    });
    ui.ctx().viewport(|v| v.this_pass.widgets.get(card).is_none())
}

/// Where a search keeps the pass Down was pressed in it in ([`search`]), for the list it searches ([`arrows`]).
fn down_from_search() -> Id {
    Id::new("library_down_from_search")
}

/// What left and right lead to on a card itself ([`arrows`]): right from it to the first of its own
/// controls, along them, and left from the first back to it. (One that does nothing now is passed over
/// for one that does, further on: a mod at the head of the order has no way up.)
fn along(ui: &Ui, (_, card, rect): Drawn, focused: Id, way: FocusDirection) -> Option<Id> {
    let mut own: Vec<(f32, Id, bool)> = ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(ui.layer_id())
        .filter(|w| w.enabled && w.sense.is_focusable() && w.id != card && rect.contains_rect(w.rect)).map(|w| (w.rect.center().x, w.id, w.sense.interactive())).collect());
    own.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = own.iter().position(|(_, id, _)| *id == focused);
    let live = |control: &&(f32, Id, bool)| control.2;
    match (way, at) {
        (FocusDirection::Right, at) => { let on = &own[at.map_or(0, |at| at + 1)..]; on.iter().find(live).or(on.first()).map(|control| control.1) }
        (FocusDirection::Left, Some(at)) => { let back = &own[..at]; Some(back.iter().rev().find(live).or(back.last()).map_or(card, |control| control.1)) }
        _ => None,
    }
}

/// The card an arrow leads to from the card `at` in a list's `rows` ([`arrows`]): beside it, or in
/// its column a row on (a short row's last).
fn step(rows: &[(usize, usize)], at: usize, way: FocusDirection) -> Option<usize> {
    let row = rows.iter().position(|&(first, count)| (first..first + count).contains(&at))?;
    let (first, count) = rows[row];
    let column = at - first;
    let in_row = |row: usize| rows.get(row).map(|&(first, count)| first + column.min(count - 1));
    match way {
        FocusDirection::Up => row.checked_sub(1).and_then(in_row),
        FocusDirection::Down => in_row(row + 1),
        FocusDirection::Left => (column > 0).then(|| at - 1),
        FocusDirection::Right => (column + 1 < count).then_some(at + 1),
        _ => None,
    }
}

/// A library's `count` cards in its `screen`, drawn only where they show (and a row beyond each edge, so that the
/// arrow keys find the next one): `item(ui, index, rect)` draws and senses one in its bay. `reveal` brings a card's
/// row to the top. Returns the card with the keys.
pub fn grid(ui: &mut Ui, id: Id, screen: &Screen, count: usize, layout: Layout, reveal: Option<usize>, item: impl FnMut(&mut Ui, usize, Rect) -> Response) -> Option<usize> {
    sections(ui, id, screen, &[Section { title: "", note: None, count, star: false, tally: &[] }], layout, reveal, item)
}

/// A section of a grid in [`sections`]: its heading (translated where it is drawn), a note beside
/// it, how many cards it holds; a star marks a heading of favourites.
pub struct Section<'a> {
    pub title: &'a str,
    pub note: Option<&'a str>,
    pub count: usize,
    pub star: bool,
    /// Figures at its heading's end, each with a plate of its colour before it (the medals of each metal), as many of
    /// them from the last on as there is room for.
    pub tally: &'a [(Color32, String)],
}

/// The height of a section's heading in [`sections`]: a strip of the screen between two bars.
pub const HEADING: f32 = 34.0;
/// Bays lower than this are the rows of a list: hairlines between them, not bars.
const LOW: f32 = 84.0;

/// What a row of [`sections`] holds: a section's heading, or cards (the first's index, how many).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Heading(usize),
    Cards(usize, usize),
}

/// The rows of [`sections`] (each with its top, from the grid's top) and the grid's height: `counts` cards in each
/// section, under a heading each where two or more hold any (a section of none left out), the cards'
/// indexes running on from one section to the next.
fn section_rows(counts: &[usize], layout: Layout) -> (Vec<(f32, Row)>, f32) {
    let shown: Vec<usize> = (0..counts.len()).filter(|&k| counts[k] > 0).collect();
    let headings = shown.len() > 1;
    let (mut rows, mut y, mut first) = (Vec::new(), 0.0, 0);
    for k in shown {
        if headings {
            rows.push((y, Row::Heading(k)));
            y += HEADING;
        }
        for row in 0..counts[k].div_ceil(layout.columns) {
            rows.push((y, Row::Cards(first + row * layout.columns, (counts[k] - row * layout.columns).min(layout.columns))));
            y += layout.card.y;
        }
        first += counts[k];
    }
    (rows, y)
}

/// [`grid`] in sections, each under its heading where two or more hold cards: the cards'
/// indexes run on from one section to the next, and `item` and `reveal` go by them as
/// [`grid`]'s do. Returns the card with the keys.
pub fn sections(ui: &mut Ui, id: Id, screen: &Screen, sections: &[Section<'_>], layout: Layout, reveal: Option<usize>,
    mut item: impl FnMut(&mut Ui, usize, Rect) -> Response) -> Option<usize>
{
    let counts: Vec<usize> = sections.iter().map(|section| section.count).collect();
    let (rows, length) = section_rows(&counts, layout);
    let view = screen.view();
    let height = view.height().max(1.0);
    screen.glass(ui);
    let mut area = egui::ScrollArea::vertical().id_salt(id).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
    if let Some(index) = reveal {
        // (The row the card is in, and its section's heading over it where it is the first.)
        let at = rows.iter().position(|(_, row)| matches!(row, Row::Cards(first, count) if (*first..first + count).contains(&index)));
        if let Some(at) = at {
            let top = if at > 0 && matches!(rows[at - 1].1, Row::Heading(_)) { rows[at - 1].0 } else { rows[at].0 };
            area = area.vertical_scroll_offset(top.clamp(0.0, (length - height).max(0.0)));
        }
    }
    let mut focused = None;
    // (Where the row of the card that has the keys begins.)
    let keys = id.with("keys");
    let held = ui.data(|data| data.get_temp::<usize>(keys)).and_then(|card| rows.iter().find(|(_, row)| matches!(row, Row::Cards(first, count) if (*first..first + count).contains(&card)))).map(|row| row.0);
    // (Across to the line its conduits run along: what goes under them is covered by them, and every bay is as wide.)
    let place = Rect::from_x_y_ranges(screen.path.x_range(), view.y_range());
    let mut own = ui.new_child(UiBuilder::new().max_rect(place).layout(Flow::top_down(egui::Align::Min)));
    ta_ui::scroll::show_list(&mut own, area, ta_ui::scroll::Behind::Sheet, steel::half(screen.weight), |ui| {
        let top = ui.max_rect().top();
        let left = screen.path.min.x;
        let clip = ui.clip_rect();
        ui.set_height(length);
        ui.set_width(ui.available_width());
        // (A row beyond each edge drawn too, so that the arrow keys find the next card.)
        let mut drawn = Vec::new();
        let reach = layout.card.y;
        let near = |y: f32| top + y + reach * 2.0 + 0.5 >= clip.top() && top + y - reach <= clip.bottom();
        let seen: Vec<(f32, Row)> = rows.iter().copied().filter(|(y, _)| near(*y)).collect();
        let strip = |y: f32| Rect::from_min_size(pos2(left, top + y), vec2(layout.card.x * layout.columns as f32, HEADING));
        // (The row of the card with the keys as well, wherever the wheel has gone since: it keeps them, and an arrow
        // comes back to it.)
        for (y, row) in rows.iter().copied().filter(|(y, _)| near(*y) || held == Some(*y)) {
            match row {
                Row::Heading(_) => { ui.painter().rect_filled(strip(y), 0.0, PANEL_HI.gamma_multiply(0.6)); }
                Row::Cards(first, count) => {
                    for column in 0..count {
                        let rect = Rect::from_min_size(pos2(left + column as f32 * layout.card.x, top + y), layout.card);
                        let card = item(ui, first + column, rect);
                        if card.has_focus() { focused = Some(first + column); }
                        drawn.push((first + column, card.id, rect));
                    }
                }
            }
        }
        arrows(ui, &drawn, || rows.iter().filter_map(|&(_, row)| match row { Row::Cards(first, count) => Some((first, count)), Row::Heading(_) => None }).collect());
        bars(ui, screen, &seen, layout, top, length);
        // (Their words over the steel's shade.)
        for &(y, row) in &seen {
            if let Row::Heading(k) = row { heading(ui, screen, strip(y), &sections[k]); }
        }
    });
    screen.steel(ui, |works| {
        // (The bays closed off from the channel their scroll bar runs in.)
        if layout.lane { works.divider(screen.path.min.x + layout.card.x * layout.columns as f32, screen.path.min.y, screen.path.max.y); }
    });
    ui.data_mut(|data| match focused {
        Some(card) => { data.insert_temp(keys, card); }
        None => { data.remove::<usize>(keys); }
    });
    focused
}

/// The bars between a screen's bays, over the `seen` of its rows: under each row and round each heading's strip; and
/// upright from bay to bay, the empty ones of a short row too, for the bays are a rack. A node where two cross. In a
/// list hairlines between the rows. `top`: where the rows begin, `length` how far down they go.
fn bars(ui: &Ui, screen: &Screen, seen: &[(f32, Row)], layout: Layout, top: f32, length: f32) {
    let k = screen.weight;
    let (left, right) = (screen.path.min.x, screen.path.min.x + layout.card.x * layout.columns as f32);
    let low = layout.card.y < LOW;
    // (Glass left under the last of them: closed off from it.)
    let closed = length + 6.0 < screen.view().height();
    let mut works = Works::new(ui.ctx(), k);
    let mut nodes = Vec::new();
    let mut before = None;
    for &(y, row) in seen {
        if y > 0.0 {
            if matches!((before, row), (Some(Row::Cards(..)) | None, Row::Cards(..))) && (low || layout.bare) {
                if !layout.bare { ui.painter().add(metal::seam(egui::Rangef::new(left, right), (top + y).round())); }
            } else {
                works.divider_across(top + y, left, right);
            }
        }
        before = Some(row);
    }
    if closed && !layout.bare { works.divider_across(top + length, left, right); }
    if layout.columns > 1 && !low && !layout.bare {
        for (at, &(y, row)) in seen.iter().enumerate() {
            if !matches!(row, Row::Cards(..)) { continue; }
            let foot = y + layout.card.y;
            // (Where the next row's own crossings are not to be.)
            let ends = !matches!(seen.get(at + 1), Some((_, Row::Cards(..))));
            for column in 1..layout.columns {
                let x = left + column as f32 * layout.card.x;
                works.rib(pos2(x, top + y), pos2(x, top + foot));
                let collar = 7.0 * k - steel::half(k);
                if y > 0.0 { nodes.push(pos2(x, top + y)); } else { works.put(Piece::FrameCollarV, pos2(x, top + collar)); }
                if foot + 0.5 >= length && !closed { works.put(Piece::FrameCollarV, pos2(x, top + length - collar)); } else if ends { nodes.push(pos2(x, top + foot)); }
            }
        }
    }
    for node in nodes { works.put(Piece::Node, node); }
    ui.painter().add(works.done());
}

/// The bars round a row of bays that a page lays out itself in a `screen`, `columns` of them across `rect`: over it, under
/// it and from bay to bay, a node where two cross.
pub fn rack(ui: &Ui, screen: &Screen, rect: Rect, columns: usize) {
    rack_under(ui, screen, rect.min.y, rect, columns);
}

/// [`rack`] whose upright bars begin at `top`, on the bar that is there: over the bays' headings.
pub fn rack_under(ui: &Ui, screen: &Screen, top: f32, rect: Rect, columns: usize) {
    let mut works = Works::new(ui.ctx(), screen.weight);
    let across = rect.width() / columns.max(1) as f32;
    for y in [rect.min.y, rect.max.y] { works.divider_across(y, rect.min.x, rect.max.x); }
    for column in 1..columns {
        let x = (rect.min.x + column as f32 * across).round();
        works.rib(pos2(x, top), pos2(x, rect.max.y));
        if top < rect.min.y { works.put(Piece::Node, pos2(x, top)); }
        for y in [rect.min.y, rect.max.y] { works.put(Piece::Node, pos2(x, y)); }
    }
    ui.painter().add(works.done());
}

/// The heading of a part of what a `screen` holds, across `rect`, for a page that lays its parts out itself: as
/// [`sections`] have theirs, without a number. Returns where its words end.
pub fn strip(ui: &Ui, screen: &Screen, rect: Rect, title: &str) -> f32 { strip_words(ui, screen, rect, ta_ui::i18n::t(title)) }

/// [`strip`], its title in the language shown already.
pub fn strip_words(ui: &Ui, screen: &Screen, rect: Rect, title: &str) -> f32 {
    ui.painter().rect_filled(rect, 0.0, PANEL_HI.gamma_multiply(0.6));
    let left = rect.left() + screen.inset();
    let words = widgets::fitted_galley(ui, |size| RichText::new(title).font(strong(size)), 14.0, (rect.right() - left - 12.0).max(20.0), 0.75);
    let end = left + words.size().x;
    lettered(ui, level_with(&words, left, rect.center().y), words, CREAM);
    end
}

/// A section's heading in `rect`, a strip between two bars: its title (a star before the favourites'), how many it
/// holds, its note.
fn heading(ui: &Ui, screen: &Screen, rect: Rect, section: &Section<'_>) {
    if !ui.is_rect_visible(rect) { return; }
    let painter = ui.painter();
    let middle = rect.center().y;
    let mut x = rect.left() + screen.inset();
    if section.star {
        star(painter, pos2(x + 6.0, middle), 6.5, CREAM_BRIGHT);
        x += 20.0;
    }
    let title = widgets::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::t(section.title)).font(strong(size)), 14.0, (rect.right() - x - 50.0).max(20.0), 0.75);
    let across = title.size().x;
    lettered(ui, level_with(&title, x, middle), title, CREAM);
    x += across + 10.0;
    let count = widgets::galley(ui, RichText::new(section.count.to_string()).font(label(12.0)));
    let across = count.size().x;
    painter.galley_with_override_text_color(level_with(&count, x, middle), count, STEEL);
    x += across + 16.0;
    let mut right = rect.right() - screen.inset();
    for (colour, figure) in section.tally.iter().rev() {
        let figure = widgets::galley(ui, RichText::new(figure).font(value(12.0)));
        let wide = figure.size().x + 14.0;
        if right - wide < x + 6.0 { break; }
        let plate = Rect::from_min_size(pos2(right - wide, (middle - 4.0).round()), vec2(8.0, 8.0));
        painter.rect_filled(plate.expand(1.0), 0.0, Color32::from_black_alpha(190));
        painter.add(metal::vgrad(plate, *colour, colour.lerp_to_gamma(Color32::BLACK, 0.45)));
        painter.galley_with_override_text_color(level_with(&figure, right - figure.size().x, middle), figure, STEEL);
        right -= wide + 13.0;
    }
    if let Some(note) = section.note {
        let room = right - x;
        if room > 80.0 {
            // (A little smaller where it needs to be; and rather none than one cut off.)
            let words = widgets::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::t(note)).font(body(size)).color(STEEL), 12.5, room, 0.87);
            if !words.elided { painter.galley(level_with(&words, x, middle), words, STEEL); }
        }
    }
}

#[cfg(test)]
mod section_tests {
    use super::*;

    fn section(count: usize) -> Section<'static> {
        Section { title: "T", note: None, count, star: false, tally: &[] }
    }

    #[test]
    fn sections_head_their_cards_and_number_them_on() {
        let layout = Layout { columns: 3, card: vec2(100.0, 80.0), lane: false, bare: false };
        // Two sections hold cards (the empty one is left out): each under its heading, one row on the next.
        let (rows, height) = section_rows(&[4, 0, 2], layout);
        let kinds: Vec<Row> = rows.iter().map(|r| r.1).collect();
        assert_eq!(kinds, [Row::Heading(0), Row::Cards(0, 3), Row::Cards(3, 1), Row::Heading(2), Row::Cards(4, 2)]);
        assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), [0.0, HEADING, HEADING + 80.0, HEADING + 160.0, 2.0 * HEADING + 160.0], "from the screen's top, no gap between two");
        assert_eq!(height, rows[4].0 + 80.0);
        // One section alone: no heading, the cards from the top.
        let (rows, height) = section_rows(&[0, 5], layout);
        assert_eq!(rows.iter().map(|r| r.1).collect::<Vec<_>>(), [Row::Cards(0, 3), Row::Cards(3, 2)]);
        assert_eq!((rows[0].0, height), (0.0, 160.0));
        assert!(section_rows(&[0], layout).0.is_empty());
    }

    /// A library's bays go from conduit to conduit while they are all in sight, and leave their scroll bar a channel of
    /// its own where there are more of them; none is left cut at the screen's foot for want of that channel alone.
    #[test]
    fn the_bays_leave_a_channel_where_they_scroll() {
        let screen = Screen { path: Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 500.0)), weight: 0.62 };
        let view = screen.view().height();
        let make = |width: f32| layout(width, 170.0, 0.66, 44.0);
        let mut scrolled = 0;
        for count in 0..60 {
            let bays = bays(&screen, &[count], make);
            let (across, long) = (bays.card.x * bays.columns as f32, section_rows(&[count], bays).1);
            if bays.lane {
                scrolled += 1;
                assert!(long > view && (across - (800.0 - channel(0.62))).abs() < 0.5, "{count}: {bays:?}, {long} long");
            } else {
                assert!(long <= view && (across - 800.0).abs() < 0.5, "{count}: {bays:?}, {long} long in {view}");
            }
        }
        assert!((1..60).contains(&scrolled), "some of them scroll, some do not: {scrolled}");
    }

    /// A page with a list on it: a button over it, as near as a toolbar's, and one beside it. Worked
    /// with the keyboard's arrows, or with a gamepad's.
    struct Page {
        ctx: egui::Context,
        list: fn(&mut Ui, Option<usize>),
        pad: Option<ta_ui::pad::FocusFollow>,
    }

    fn card_id(at: usize) -> Id { Id::new(("card", at)) }

    /// A card with nothing on it, followed as the pages follow theirs.
    fn card(ui: &mut Ui, at: usize, rect: Rect) -> Response {
        let card = ui.interact(rect, card_id(at), Sense::click());
        if card.has_focus() { card.scroll_to_me(None); }
        card
    }

    /// The list's screen: all of the room it is given.
    fn screen(ui: &Ui) -> Screen { screen::of(ui.ctx(), ui.max_rect()) }

    /// Four to a row, three rows in sight: a grid of 22 (the last two on a row of their own), and
    /// one of 6 and 16 under a heading each.
    const FOUR: Layout = Layout { columns: 4, card: vec2(196.0, 162.0), lane: true, bare: false };
    fn a_grid(ui: &mut Ui, reveal: Option<usize>) { let screen = screen(ui); grid(ui, Id::new("list"), &screen, 22, FOUR, reveal, card); }
    fn two_sections(ui: &mut Ui, reveal: Option<usize>) { let screen = screen(ui); sections(ui, Id::new("list"), &screen, &[section(6), section(0), section(16)], FOUR, reveal, card); }

    /// A list of rows with a switch and a button at each one's right.
    fn rows_with_buttons(ui: &mut Ui, reveal: Option<usize>) {
        let screen = screen(ui);
        grid(ui, Id::new("list"), &screen, 20, rows(800.0, 60.0), reveal, |ui, at, rect| {
            let row = card(ui, at, rect);
            for (name, x) in [("switch", 90.0), ("button", 40.0)] { ui.interact(Rect::from_center_size(pos2(rect.right() - x, rect.center().y), vec2(30.0, 22.0)), row.id.with(name), Sense::click()); }
            row
        });
    }

    impl Page {
        fn new(list: fn(&mut Ui, Option<usize>), pad: bool) -> Self {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            Page { ctx, list, pad: pad.then(ta_ui::pad::FocusFollow::default) }
        }

        fn frame(&mut self, reveal: Option<usize>, events: Vec<egui::Event>) {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 560.0))), events, ..Default::default() };
            let list = self.list;
            let mut output = self.ctx.run_ui(input, |ui| {
                for (id, at) in [("over", pos2(240.0, 14.0)), ("beside", pos2(860.0, 260.0))] { ui.interact(Rect::from_min_size(at, vec2(120.0, 28.0)), Id::new(id), Sense::click()); }
                ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(8.0, 52.0), vec2(844.0, 490.0))), |ui| list(ui, reveal));
            });
            output.textures_delta.clear();
        }

        /// The keys on the card `at`, its row the first in sight.
        fn on(&mut self, at: usize) {
            self.ctx.memory_mut(|m| m.request_focus(card_id(at)));
            for _ in 0..3 { self.frame(Some(at), Vec::new()); }
        }

        /// An arrow pressed, and the list come to rest: what has the keys then.
        fn press(&mut self, way: ta_ui::pad::Nav) -> Id {
            for n in 0..30 {
                let nav = if n == 0 { vec![way] } else { Vec::new() };
                let focused = self.ctx.memory(|m| m.focused());
                let events = match &mut self.pad {
                    Some(follow) => follow.events(&nav, focused, false).0,
                    None => ta_ui::pad::nav_events(&nav, true, false),
                };
                self.frame(None, events);
            }
            self.ctx.memory(|m| m.focused()).expect("the keys are never lost")
        }
    }

    /// The arrows go from card to card however the list is scrolled, up its rows as down them, and
    /// leave it only past its first row, its last and its sides. (egui's own left it from the first
    /// row in sight, the page's controls nearer than the row above: there was no way back up.)
    #[test]
    fn the_arrows_leave_a_list_only_where_it_ends() {
        use ta_ui::pad::Nav::{Down, Left, Right, Up};
        for pad in [false, true] {
            let mut page = Page::new(a_grid, pad);
            page.on(9);
            // Its third row the first in sight: up, up, and only then out of it.
            assert_eq!([page.press(Up), page.press(Up), page.press(Up)], [card_id(5), card_id(1), Id::new("over")], "a pad: {pad}");
            // Down to its end, where a short row's last card is under those past it.
            page.on(11);
            assert_eq!([page.press(Down), page.press(Down), page.press(Down), page.press(Down)], [card_id(15), card_id(19), card_id(21), card_id(21)], "a pad: {pad}");
            // Along a row, and off its end.
            page.on(9);
            assert_eq!([page.press(Right), page.press(Right), page.press(Right)], [card_id(10), card_id(11), Id::new("beside")], "a pad: {pad}");
            page.on(9);
            assert_eq!([page.press(Left), page.press(Left)], [card_id(8), card_id(8)], "a pad: {pad}");
            // Sections: over a heading, into a shorter row and out of it.
            let mut page = Page::new(two_sections, pad);
            page.on(12);
            assert_eq!([page.press(Up), page.press(Up), page.press(Up), page.press(Up)], [card_id(8), card_id(5), card_id(1), Id::new("over")], "a pad: {pad}");
            page.on(5);
            assert_eq!([page.press(Down), page.press(Down)], [card_id(7), card_id(11)], "a pad: {pad}");
        }
    }

    /// The wheel has turned the list on, the card with the keys just out of sight: an arrow comes
    /// back to it where the next one is not drawn, and the keys are never lost.
    #[test]
    fn an_arrow_finds_the_card_with_the_keys_again() {
        use ta_ui::pad::Nav::{Down, Up};
        let mut page = Page::new(a_grid, false);
        page.list = |ui, reveal| { let screen = screen(ui); grid(ui, Id::new("list"), &screen, 22, FOUR, reveal, |ui, at, rect| ui.interact(rect, card_id(at), Sense::click())); };
        // (The second row the last one drawn over the view, which starts at the fourth.)
        page.on(5);
        page.frame(Some(13), Vec::new());
        assert_eq!(page.press(Up), card_id(5), "back to it first");
        assert_eq!(page.press(Up), card_id(1));
        page.on(9);
        page.frame(Some(13), Vec::new());
        assert_eq!(page.press(Down), card_id(13), "in sight: straight on");
    }

    /// In a list of rows right goes in to what a row has on it, and on out of the list; left comes
    /// back to the row; up and down go on from row to row.
    #[test]
    fn right_goes_in_to_a_rows_own_buttons() {
        use ta_ui::pad::Nav::{Down, Left, Right, Up};
        for pad in [false, true] {
            let mut page = Page::new(rows_with_buttons, pad);
            page.on(4);
            assert_eq!([page.press(Down), page.press(Down), page.press(Up)], [card_id(5), card_id(6), card_id(5)], "a pad: {pad}");
            let own = |name: &str| card_id(5).with(name);
            assert_eq!([page.press(Right), page.press(Right), page.press(Left), page.press(Left)], [own("switch"), own("button"), own("switch"), card_id(5)], "a pad: {pad}");
            assert_eq!([page.press(Right), page.press(Down)], [own("switch"), card_id(6)], "a pad: {pad}");
            assert_eq!([page.press(Right), page.press(Right), page.press(Right)], [card_id(6).with("switch"), card_id(6).with("button"), Id::new("beside")], "a pad: {pad}");
        }
    }
}

/// A card in a library's bay, or a row of its list: a picture (painted by the caller) and its words, its name in
/// capitals; the chosen one's words stand in green light, three lamps beside them. A `ribbon` (translated where it is
/// drawn) marks one that stands out, on its picture's corner.
#[derive(Clone, Copy, Default)]
pub struct Card<'a> {
    pub title: &'a str,
    /// The line under it, its parts (a dot between them) by what they are worth: where they do not fit, the last is
    /// left out first.
    pub detail: &'a str,
    /// That line's colour, where it says what is wrong, or waits.
    pub ink: Option<Color32>,
    /// What is wrong with it, or sets it apart, a lamp each.
    pub lamps: &'a [Color32],
    pub star: bool,
    pub selected: bool,
    /// It cannot be used as it is: its picture and its words are dim.
    pub dim: bool,
    pub spoken: &'a str,
    pub ribbon: Option<&'a str>,
    /// Kept clear at the right of its words, for a control its page puts there.
    pub keep: f32,
    /// What a press on it sounds like, where that does more than choose it.
    pub sound: Option<ta_ui::sound::UiSound>,
    /// A button, where a press on it does something at once and chooses nothing: whether it may be pressed.
    pub press: Option<bool>,
}

/// The lamps of the chosen one, and the room kept for them beside its words.
const CHOSEN: Vec2 = vec2(19.0, 13.0);
const CHOSEN_ROOM: f32 = CHOSEN.x + 9.0;

/// The colour of a card's sentence, `lit` (0 to 1) as its name is.
pub fn said(lit: f32, dim: bool) -> Color32 { if dim { STEEL_DIM.lerp_to_gamma(STEEL, 0.4 + 0.6 * lit) } else { STEEL.lerp_to_gamma(TEXT, 0.5 + 0.5 * lit) } }

/// The colour of a card's name.
pub fn named(lit: f32, dim: bool) -> Color32 { if dim { STEEL_DIM.lerp_to_gamma(CREAM, 0.35 + 0.4 * lit) } else { TEXT_BRIGHT.lerp_to_gamma(CREAM_BRIGHT, lit) } }

/// Lamps at the right end of a card's words, `right` where they end, their middle at `middle`: the chosen one's three,
/// then those it has itself. Returns where they begin.
fn card_lamps(ui: &Ui, mut right: f32, middle: f32, card: &Card<'_>) -> f32 {
    if !card.selected && card.lamps.is_empty() { return right; }
    let mut works = Works::new(ui.ctx(), 1.0);
    if card.selected {
        works.lamps(Rect::from_min_size(pos2(right - CHOSEN.x, middle - CHOSEN.y / 2.0), CHOSEN), 3, 3.0, Lamp::Green);
        right -= CHOSEN_ROOM;
    }
    for &lamp in card.lamps {
        works.one_lamp(Rect::from_min_size(pos2(right - 5.0, middle - 5.5), vec2(5.0, 11.0)), 1.0, Lamp::of(lamp));
        right -= 11.0;
    }
    ui.painter().add(works.done());
    right
}

/// The shade on a card's picture, pointed at or chosen as far as it is `lit`: at rest a little less than its full
/// light; what cannot be used (`dim`), in the dark.
pub fn dimmed(ui: &Ui, frame: Rect, lit: f32, dim: bool) {
    let dark = if dim { 150.0 - 60.0 * lit } else { 30.0 * (1.0 - lit) };
    if dark >= 1.0 { ui.painter().rect_filled(frame, 0.0, Color32::from_black_alpha(dark as u8)); }
}

/// A line of parts with a dot between them, `size` large in a room `room` wide: what there is no room for is left out
/// part by part, the last first, before a word is cut short; and the one that is left is a little smaller before that.
pub fn parts_in(ui: &Ui, words: &str, size: f32, room: f32) -> Arc<egui::Galley> {
    let set = |words: &str| egui::WidgetText::from(RichText::new(words).font(body(size))).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Body);
    let (mut words, mut line) = (words, set(words));
    while line.elided && let Some((kept, _)) = words.rsplit_once(" · ") { (words, line) = (kept, set(kept)); }
    if line.elided { widgets::fitted_galley(ui, |size| RichText::new(words).font(body(size)), size, room, 0.84) } else { line }
}

/// `text` (translated) as a small plate has it, `size` large and no wider than `room`: smaller where a translation runs
/// longer than that, before it is cut.
fn band_words(ui: &Ui, text: &str, size: f32, room: f32) -> Arc<egui::Galley> {
    widgets::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::t(text)).font(strong(size)), size, room.max(1.0), 0.7)
}

/// The small plate `words` stand on, in `band`: dark glass, a line of steel round it.
fn band(ui: &Ui, band: Rect, words: Arc<egui::Galley>) {
    ui.painter().rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(7, 9, 6, 226));
    ui.painter().rect_stroke(band, 0.0, Stroke::new(1.0, LINE_HI), StrokeKind::Inside);
    ui.painter().galley_with_override_text_color((band.center() - words.size() / 2.0).round(), words, CREAM_BRIGHT);
}

/// A small plate lettered `text` (translated), its left end at `at` (centred on it), no wider than `room`: none
/// where even its smallest letters would be cut.
pub fn tag(ui: &Ui, at: egui::Pos2, room: f32, text: &str) {
    let words = band_words(ui, text, 10.5, room - 12.0);
    // (A letter by itself is never cut: it only stands past its room.)
    if words.elided || words.size().x > room - 12.0 { return; }
    let size = words.size() + vec2(12.0, 3.0);
    band(ui, Rect::from_min_size(pos2(at.x, at.y - size.y * 0.5), size), words);
}

/// A small plate lettered `text` (translated) on a picture's top-left corner, as far as the picture's other side at
/// most.
pub fn ribbon(ui: &Ui, frame: Rect, text: &str) {
    let out = steel::rib_half(1.0) + 6.0;
    let words = band_words(ui, text, 11.5, frame.width() - 2.0 * out - 14.0);
    let size = words.size() + vec2(14.0, 4.0);
    band(ui, Rect::from_min_size(frame.min + vec2(out, out), size), words);
}

/// Draws `card` in its bay `rect` as the widget `id`, sensing clicks: its picture (`picture` paints it in the frame it
/// is given, bar to bar) `well` tall, its words on the glass under it. Under the pointer (or with the keys) its picture
/// has its full light and its words stand in green.
pub fn card(ui: &mut Ui, id: Id, rect: Rect, well: f32, card: Card<'_>, picture: impl FnOnce(&Ui, Rect)) -> Response {
    card_seen(ui, id, rect, well, card, |ui, frame, _, _| picture(ui, frame))
}

/// [`card`], its picture painted as it is looked at: `picture` has the card's response too, and how far it is lit for
/// the pointer or the keys on it (0 to 1).
pub fn card_seen(ui: &mut Ui, id: Id, rect: Rect, well: f32, card: Card<'_>, picture: impl FnOnce(&Ui, Rect, &Response, f32)) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| card_info(ui, card.press, card.selected, card.spoken));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !card.selected && card.press != Some(false) { ta_ui::sound::play(ui.ctx(), card.sound.unwrap_or(ta_ui::sound::UiSound::Toggle)); }
    if !ui.is_rect_visible(rect) { return response; }
    let k = screen::weight(ui.ctx());
    let lit = heat(ui, &response);
    let frame = rect.with_max_y((rect.min.y + well).min(rect.max.y));
    let shown = lit.max(if card.selected { 1.0 } else { 0.0 });
    picture(ui, frame, &response, lit);
    dimmed(ui, frame, shown, card.dim);
    let painter = ui.painter();
    painter.add(metal::shade_inside(frame, 13.0 * k, 0.75));
    let under = rect.with_min_y(frame.max.y);
    let on = if card.selected { 1.0 } else { 0.42 * lit };
    if on > 0.01 { painter.add(wash(under, on)); }
    painter.add(metal::vgrad(under.with_max_y((under.min.y + 7.0).min(under.max.y)), Color32::from_black_alpha(150), Color32::TRANSPARENT));
    if let Some(text) = card.ribbon { ribbon(ui, frame, text); }
    let inset = by(k, 10.0, 16.0);
    let (left, right) = (under.min.x + inset, under.max.x - inset - card.keep);
    // (One with a control of its own there has no other lamps beside that one's.)
    let lamps = if card.keep > 0.0 { right } else { card_lamps(ui, right, under.center().y, &card) };
    // (The chosen one's lamps have their room beside every name: choosing it changes no letter of it.)
    let room = (lamps.min(if card.keep > 0.0 { right } else { right - CHOSEN_ROOM }) - left - if card.star { 18.0 } else { 0.0 }).max(1.0);
    let title = ta_ui::i18n::upper_name(&card.title);
    let title = widgets::fitted_galley(ui, |size| RichText::new(&title).font(strong(size)), by(k, 14.0, 17.0), room, 0.72);
    let detail = parts_in(ui, card.detail, by(k, 12.5, 14.2), (lamps - left).max(1.0));
    let tall = under.height();
    if card.star { star(ui.painter(), pos2(left + title.size().x + 12.0, under.min.y + tall * 0.29), 5.5, CREAM_BRIGHT); }
    lettered(ui, standing_on(&title, left, under.min.y + tall * 0.4), title, named(shown, card.dim));
    ui.painter().galley_with_override_text_color(standing_on(&detail, left, under.min.y + tall * 0.71), detail, card.ink.unwrap_or_else(|| said(shown, card.dim)));
    widgets::focus_ring(ui, &response, rect.shrink(steel::rib_half(k) + 3.0));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// What a screen reader is told a card or a row of a library is: one to choose, or a button ([`Card::press`]).
pub fn card_info(ui: &Ui, press: Option<bool>, selected: bool, spoken: &str) -> egui::WidgetInfo {
    match press {
        Some(may) => egui::WidgetInfo::labeled(egui::WidgetType::Button, may && ui.is_enabled(), spoken),
        None => egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), selected, spoken),
    }
}

/// A band of light crossing `frame` once, leaning, in the moments after the pointer comes to the
/// widget `id` (`pointer`: it is there now).
pub fn gleam(ui: &Ui, id: Id, frame: Rect, pointer: bool) {
    const CROSSING: f64 = 0.7;
    let key = id.with("gleam");
    let now = ui.input(|i| i.time);
    let since = ui.ctx().data_mut(|d| if pointer { Some(*d.get_temp_mut_or_insert_with(key, || now)) } else { d.remove::<f64>(key); None });
    let Some(since) = since else { return };
    let k = ((now - since) / CROSSING) as f32;
    if !(0.0..1.0).contains(&k) || !frame.is_positive() { return; }
    ui.ctx().request_repaint();
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(frame));
    // Across with a quick start and a slow end; brightest midway.
    let eased = 1.0 - (1.0 - k).powi(3);
    let (width, lean) = ((frame.width() * 0.32).max(24.0), frame.height() * 0.45);
    let x = frame.min.x - width - lean + (frame.width() + 2.0 * width + lean) * eased;
    let peak = (72.0 * (1.0 - (2.0 * k - 1.0).abs())) as u8;
    let mut mesh = egui::Mesh::default();
    for (dx, alpha) in [(0.0, 0), (width * 0.5, peak), (width, 0)] {
        let colour = Color32::from_white_alpha(alpha);
        mesh.colored_vertex(pos2(x + dx + lean, frame.min.y), colour);
        mesh.colored_vertex(pos2(x + dx, frame.max.y), colour);
    }
    for i in 0..2u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A picture filling `frame`, cropped to fill it (a map's art runs to its edges); while it is made, a rail at work,
/// and a quiet cross where it could not be.
pub fn picture(ui: &Ui, frame: Rect, texture: Option<&TextureHandle>, failed: bool) {
    let painter = ui.painter();
    match texture {
        Some(texture) => {
            let size = texture.size_vec2();
            let uv = fill_uv(size.x / size.y.max(1.0), frame.width() / frame.height().max(1.0));
            painter.image(texture.id(), frame, uv, Color32::WHITE);
        }
        None => {
            painter.rect_filled(frame, 0.0, Color32::from_rgb(8, 10, 7));
            if failed { return no_picture(ui, frame); }
            let rail = Rect::from_center_size(frame.center(), vec2((frame.width() * 0.45).clamp(24.0, 96.0), 6.0));
            ta_ui::progress::paint(ui, rail, None, true);
        }
    }
}

/// Where a picture could not be made: the well hatched faintly, a picture's mark struck through
/// in its middle (smaller in a small well).
pub fn no_picture(ui: &Ui, inner: Rect) {
    let painter = ui.painter().with_clip_rect(inner);
    let hatch = Stroke::new(1.0, Color32::from_white_alpha(7));
    let mut x = inner.left() - inner.height();
    while x < inner.right() {
        painter.line_segment([pos2(x, inner.bottom()), pos2(x + inner.height(), inner.top())], hatch);
        x += 9.0;
    }
    let scale = (inner.height() / 90.0).clamp(0.5, 1.0);
    let c = inner.center();
    let frame = Rect::from_center_size(c, vec2(30.0, 22.0) * scale);
    painter.rect_filled(frame.expand(5.0 * scale), 0.0, Color32::from_rgb(9, 10, 8));
    let ink = Stroke::new(1.6, STEEL_DIM);
    painter.rect_stroke(frame, 0.0, ink, StrokeKind::Middle);
    // (Hills and a sun in it, as a picture's mark is drawn.)
    let at = |x: f32, y: f32| pos2(frame.left() + frame.width() * x, frame.top() + frame.height() * y);
    painter.add(egui::Shape::line(vec![at(0.1, 0.85), at(0.38, 0.45), at(0.58, 0.7), at(0.72, 0.55), at(0.9, 0.85)], ink));
    painter.circle_stroke(at(0.72, 0.28), 2.4 * scale, ink);
    painter.line_segment([frame.left_bottom() + vec2(-4.0, 4.0) * scale, frame.right_top() + vec2(4.0, -4.0) * scale], Stroke::new(2.0, STEEL_DIM));
}

/// A skin's colours where its picture could not be made: a chip of each, side by side in the
/// well's middle, so its card still shows what it paints.
pub fn colour_chips(ui: &Ui, inner: Rect, colours: &[Color32]) {
    if colours.is_empty() { return no_picture(ui, inner); }
    let painter = ui.painter().with_clip_rect(inner);
    let side = (inner.height() * 0.34).clamp(10.0, 30.0);
    let gap = (side * 0.25).round();
    let width = side * colours.len() as f32 + gap * (colours.len() as f32 - 1.0);
    let mut left = inner.center().x - width * 0.5;
    for colour in colours {
        let chip = Rect::from_min_size(pos2(left, inner.center().y - side * 0.5), vec2(side, side));
        painter.rect_filled(chip.expand(2.0), 0.0, Color32::from_black_alpha(160));
        painter.rect_filled(chip, 0.0, *colour);
        // (Lit from the top as a painted plate is.)
        painter.rect_filled(Rect::from_min_max(chip.min, pos2(chip.right(), chip.top() + side * 0.3)), 0.0, Color32::from_white_alpha(14));
        left += side + gap;
    }
}

/// The part of a picture `picture` wide (over its height) that fills a frame `frame` wide,
/// centred.
pub fn fill_uv(picture: f32, frame: f32) -> Rect {
    if !(picture.is_finite() && frame.is_finite() && picture > 0.0 && frame > 0.0) { return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)); }
    if picture > frame {
        let keep = frame / picture;
        Rect::from_min_max(pos2((1.0 - keep) * 0.5, 0.0), pos2((1.0 + keep) * 0.5, 1.0))
    } else {
        let keep = picture / frame;
        Rect::from_min_max(pos2(0.0, (1.0 - keep) * 0.5), pos2(1.0, (1.0 + keep) * 0.5))
    }
}

/// A list row with a small picture at its left end (`picture` paints it), `aspect` times as wide as
/// the row is tall: `title` over `detail`, its lamps and a star at its right; chosen, it stands in green light.
pub fn picture_row(ui: &mut Ui, id: Id, rect: Rect, aspect: f32, card: Card<'_>, picture: impl FnOnce(&Ui, Rect)) -> Response {
    row(ui, id, rect, aspect, card, &[], picture)
}

/// A fact a wide list row shows in a column of its own: its words, and the column's width.
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
    pub text: &'a str,
    pub width: f32,
}

/// How far from a row's right end its [`Column`]s end: the room its lamps and star take, the
/// same on every row so that the columns of a list line up.
const COLUMNS_END: f32 = 62.0;

/// [`picture_row`] with `columns` of facts between its name and its marks, where the row is
/// wide enough to keep its name clear of them; else as [`picture_row`].
pub fn picture_row_columns(ui: &mut Ui, id: Id, rect: Rect, aspect: f32, card: Card<'_>, columns: &[Column<'_>], picture: impl FnOnce(&Ui, Rect)) -> Response {
    row(ui, id, rect, aspect, card, columns, picture)
}

/// How much wider than they ask a row's columns are drawn, `asked` wide in all, in `free` across
/// for the name and the columns: only into what the name leaves past three fifths of the row, a
/// third more at most, and never past the name's least.
fn column_stretch(free: f32, asked: f32) -> f32 {
    if asked <= 0.0 { return 1.0; }
    ((free * 0.4) / asked).min((free - 240.0) / asked).clamp(1.0, 4.0 / 3.0)
}

/// How wide a row's name and the line under it may be, beside a picture `picture` wide and with these `columns`: as
/// [`picture_row_columns`] draws them.
pub fn name_room(width: f32, picture: f32, columns: &[Column<'_>]) -> f32 {
    let free = width - picture.round() - 14.0 - COLUMNS_END - 16.0;
    let asked = columns.iter().map(|column| column.width).sum::<f32>();
    if shows_columns(width, picture / 58.0, columns) { free - asked * column_stretch(free, asked) } else { width - picture.round() - 14.0 - 14.0 - CHOSEN_ROOM - 10.0 }.max(1.0)
}

/// Whether a row `width` wide shows `columns` (its name keeping 240 points clear of them).
pub fn shows_columns(width: f32, aspect: f32, columns: &[Column<'_>]) -> bool {
    let picture = 58.0 * aspect;
    !columns.is_empty() && width - 8.0 - picture - 12.0 - COLUMNS_END - 16.0 - columns.iter().map(|column| column.width).sum::<f32>() >= 240.0
}

fn row(ui: &mut Ui, id: Id, rect: Rect, aspect: f32, card: Card<'_>, columns: &[Column<'_>], picture: impl FnOnce(&Ui, Rect)) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), card.selected, card.spoken));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !card.selected { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    if !ui.is_rect_visible(rect) { return response; }
    let lit = heat(ui, &response);
    let shown = lit.max(if card.selected { 1.0 } else { 0.0 });
    let frame = Rect::from_min_size(rect.min, vec2((rect.height() * aspect).round(), rect.height()));
    let beyond = rect.with_min_x(frame.max.x);
    let on = if card.selected { 1.0 } else { 0.42 * lit };
    if on > 0.01 { ui.painter().add(wash(beyond, on)); }
    picture(ui, frame);
    dimmed(ui, frame, shown, card.dim);
    ui.painter().add(metal::shade_inside(frame, 7.0, 0.6));
    let left = frame.right() + 14.0;
    let end = rect.right() - 14.0 - card.keep;
    let mut x = card_lamps(ui, end, rect.center().y, &card);
    if card.star {
        star(ui.painter(), pos2(x - 6.0, rect.center().y), 5.5, CREAM_BRIGHT);
        x -= 18.0;
    }
    // (Its columns, where it shows them, at the same places on every row of the list: as wide as
    // they ask, up to a third more on a long row, so that its short words stay near one another;
    // the name and its line take the rest.)
    let columns = if shows_columns(rect.width(), aspect, columns) { columns } else { &[] };
    let asked = columns.iter().map(|column| column.width).sum::<f32>();
    let free = rect.right() - COLUMNS_END - left - 16.0;
    // (A list of few has higher rows, and larger letters in them: the name has all the room there is.)
    let high = ((rect.height() - 64.0) / 44.0).clamp(0.0, 1.0);
    let stretch = if high > 0.0 { 1.0 } else { column_stretch(free, asked) };
    let name_room = free - asked * stretch;
    let start = left + name_room + 16.0;
    // (As for a card: the chosen one's lamps have their room beside every row's words.)
    let room = if columns.is_empty() { x.min(end - CHOSEN_ROOM) - left - 10.0 } else { name_room }.max(1.0);
    let title = ta_ui::i18n::upper_name(&card.title);
    // (A long one in letters as small as a low row's, before any of it is left out.)
    let (large, small) = (15.0 + 9.0 * high, 12.8 + 1.7 * high);
    let name = widgets::fitted_galley(ui, |size| RichText::new(&title).font(strong(size)), large, room, 12.0 / large);
    let under = widgets::fitted_galley(ui, |size| RichText::new(card.detail).font(body(size)), small, room, 12.8 / small);
    let middle = rect.center().y;
    // (A row's ribbon follows its name, clear of the small picture, where there is room for it.)
    let after = pos2(left + name.size().x + 10.0, middle - 8.0 - 3.5 * high);
    lettered(ui, standing_on(&name, left, middle - 2.0 - high), name, named(shown, card.dim));
    ui.painter().galley_with_override_text_color(standing_on(&under, left, middle + 15.5 + 4.5 * high), under, card.ink.unwrap_or_else(|| said(shown, card.dim)));
    if let Some(text) = card.ribbon { tag(ui, after, left + room - after.x, text); }
    let mut x = start;
    for column in columns {
        let width = column.width * stretch;
        let text = egui::WidgetText::from(RichText::new(column.text).font(body(13.5 + 2.0 * high)))
            .into_galley(ui, Some(egui::TextWrapMode::Truncate), (width - 14.0).max(1.0), egui::TextStyle::Body);
        ui.painter().galley_with_override_text_color(level_with(&text, x, middle), text, if card.dim { STEEL } else { TEXT });
        x += width;
    }
    widgets::focus_ring(ui, &response, rect.shrink(4.0));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A five-pointed star (a favourite's mark), with a dark rim so that it reads on a picture.
pub fn star(painter: &egui::Painter, centre: egui::Pos2, radius: f32, colour: Color32) {
    let points: Vec<_> = (0..10).map(|i| {
        let angle = i as f32 * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
        centre + vec2(angle.cos(), angle.sin()) * if i % 2 == 0 { radius } else { radius * 0.45 }
    }).collect();
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(centre, colour);
    for point in &points { mesh.colored_vertex(*point, colour); }
    for i in 0..10u32 { mesh.add_triangle(0, i + 1, (i + 1) % 10 + 1); }
    let mut rim = points.clone();
    rim.push(points[0]);
    painter.add(egui::Shape::line(rim, Stroke::new(1.5, Color32::from_black_alpha(150))));
    painter.add(egui::Shape::mesh(mesh));
}

/// A [`star_button`] of `size`.
pub fn star_button_sized(ui: &mut Ui, on: &mut bool, label: &str, size: Vec2) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, label));
    widgets::reveal_focus(ui, &response);
    // (A double click turns it once, not on and off again: nor the star of the map that has the
    // place of one gone from the favourites listed.)
    if response.clicked() && !response.double_clicked() {
        *on = !*on;
        response.mark_changed();
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    if ui.is_rect_visible(rect) {
        let hot = heat(ui, &response);
        let painter = ui.painter();
        painter.add(metal::slab(ui.ctx(), rect, if *on { metal::Slab::Main } else { metal::Slab::Plain }, hot, response.is_pointer_button_down_on()));
        let ink = if *on { CREAM_BRIGHT } else { CREAM_DIM.lerp_to_gamma(TEXT, hot) };
        star(painter, rect.center(), (rect.height() * 0.24).clamp(6.5, 10.0), ink);
        widgets::focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A drop-down of a toolbar `width` wide showing `label` (translated, as a caption) and the
/// choice; `choices` as (value, translated name).
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, id: &str, width: f32, label: &str, value: &mut T, choices: &[(T, String)]) -> Response {
    let shown = choices.iter().find(|(v, _)| v == value).map_or("", |(_, name)| name.as_str());
    let mut job = egui::text::LayoutJob::default();
    // (In the line's middle: at its foot the small caption hangs below the choice's own letters.)
    if !label.is_empty() { job.append(&format!("{label}  "), 0.0, egui::TextFormat { valign: egui::Align::Center, ..egui::TextFormat::simple(strong(10.5), STEEL) }); }
    // (Set to anything but its first, it is lit: what leaves some of the list out.)
    let set = choices.first().is_some_and(|(first, _)| first != value);
    job.append(shown, 0.0, egui::TextFormat::simple(body(13.0), if set { CREAM_BRIGHT } else { TEXT }));
    let mut changed = false;
    let mut response = egui::ComboBox::from_id_salt(id).width(width).wrap_mode(egui::TextWrapMode::Truncate)
        .selected_text(job)
        .show_list(ui, |ui| {
            for (option, name) in choices {
                if ui.selectable_label(value == option, name).clicked() && value != option {
                    *value = *option;
                    changed = true;
                }
            }
        }).response;
    if changed {
        response.mark_changed();
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, format!("{label} {shown}").trim()));
    response
}

/// The room a details pane's picture leaves the rest at least; with less, it scrolls with the rest.
const PANE_REST: f32 = 160.0;

/// How a chosen one's screen holds its picture and its words ([`pane`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    /// How tall its picture is.
    pub tall: f32,
    /// What stands between it and the words under it.
    pub between: screen::Between,
    /// How far down its words are scrolled, for captures.
    pub offset: Option<f32>,
}

/// What stands between a chosen one's picture and its words, each in a frame of its own: the fittings of both.
pub fn parting(weight: f32) -> f32 { (1.8 * steel::reach(weight)).round() }

/// The chosen one's `screen`, as tall as it is whatever it holds (it keeps its size from one item to the next). At its
/// top what is chosen is pictured from conduit to conduit, and stays in sight; the
/// rest scrolls under it where it is longer than the room there is, its bar inside the frame. In a room too low for
/// that the picture scrolls with the rest.
pub fn pane(ui: &mut Ui, id: Id, screen: &Screen, parts: Parts, picture: impl FnOnce(&mut Ui, Rect), rest: impl FnOnce(&mut Ui)) {
    let (path, view, weight) = (screen.path, screen.view(), screen.weight);
    let between = if parts.between == Between::Frames { parting(weight) } else { 0.0 };
    let mut own = ui.new_child(UiBuilder::new().id_salt(id).max_rect(path).layout(Flow::top_down(egui::Align::Min)));
    own.spacing_mut().item_spacing.y = 0.0;
    let mut area = egui::ScrollArea::vertical().id_salt((id, "rest")).min_scrolled_height(0.0).auto_shrink([false, false]);
    if let Some(offset) = parts.offset { area = area.vertical_scroll_offset(offset); }
    let at = path.with_max_y((path.min.y + parts.tall).min(path.max.y));
    if view.height() - parts.tall - between < PANE_REST {
        screen.glass(ui);
        let place = Rect::from_x_y_ranges(path.x_range(), view.y_range());
        own.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            ta_ui::scroll::show_framed(ui, area.max_height(place.height()), ta_ui::scroll::Behind::Plate, steel::half(weight), |ui| {
                let at = Rect::from_min_size(pos2(path.min.x, ui.max_rect().min.y), vec2(path.width(), parts.tall));
                ui.allocate_exact_size(vec2(ui.available_width(), parts.tall), Sense::hover());
                picture(ui, at);
                if parts.between != Between::Glass { ui.painter().add(metal::seam(at.x_range(), at.max.y)); }
                worded(ui, screen, place.width(), rest);
            });
        });
        screen.steel(ui, |_| {});
    } else if parts.between == Between::Frames {
        let (over, under) = (Screen { path: at, weight }, Screen { path: path.with_min_y(at.max.y + between), weight });
        over.glass(ui);
        picture(&mut own, at);
        over.steel(ui, |_| {});
        under.glass(ui);
        words_in(&mut own, &under, Rect::from_x_y_ranges(path.x_range(), under.view().y_range()), area, rest);
        under.steel(ui, |_| {});
    } else {
        screen.glass(ui);
        picture(&mut own, at);
        let bar = parts.between == Between::Bar;
        let under = Rect::from_min_max(pos2(path.min.x, at.max.y + if bar { steel::rib_half(weight) } else { 0.0 }), pos2(path.max.x, view.max.y));
        words_in(&mut own, screen, under, area, rest);
        screen.steel(ui, |works| if bar { works.divider_across(at.max.y, path.min.x, path.max.x) });
    }
}

/// `rest` in `under`, a part of a `screen`'s glass, scrolled in `area` where it is longer than that.
pub fn words_in(ui: &mut Ui, screen: &Screen, under: Rect, area: egui::ScrollArea, rest: impl FnOnce(&mut Ui)) {
    let outer = if (under.max.x - screen.path.max.x).abs() < 0.5 { steel::half(screen.weight) } else { steel::rib_half(screen.weight) };
    ui.scope_builder(UiBuilder::new().max_rect(under).layout(Flow::top_down(egui::Align::Min)), |ui| {
        ta_ui::scroll::show_framed(ui, area.max_height(under.height().max(1.0)), ta_ui::scroll::Behind::Plate, outer, |ui| worded(ui, screen, under.width(), rest));
    });
}

/// What a screen's words keep clear over them and under them.
pub fn clear(weight: f32) -> (f32, f32) { (by(weight, 9.0, 14.0).round(), by(weight, 10.0, 16.0).round()) }

/// `rest` as a screen has its words, `across` from conduit to conduit: in from both, clear of the scroll bar's lane
/// whether there is a bar or not (they keep their width as it comes and goes).
fn worded(ui: &mut Ui, screen: &Screen, across: f32, rest: impl FnOnce(&mut Ui)) {
    let left = screen.inset();
    let right = left.max(steel::half(screen.weight) + ta_ui::scroll::LANE + 4.0);
    let lane = across - ui.available_width();
    let (top, foot) = clear(screen.weight);
    egui::Frame::new().inner_margin(egui::Margin { left: left.round() as i8, right: (right - lane).max(0.0).round() as i8, top: top as i8, bottom: foot as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        rest(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_files_are_bounded_before_decoding_and_valid_cache_images_roundtrip() {
        let root = std::env::temp_dir().join(format!("ta-picture-limits-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("picture.jpg");
        let picture = egui::ColorImage::filled([16, 8], Color32::RED);
        write_cached(&path, &picture);
        assert_eq!(read_cached(&path).unwrap().size, [16, 8]);
        let length = std::fs::metadata(&path).unwrap().len();
        assert!(read_picture(&path, length - 1).is_none(), "encoded bytes are bounded");
        // A tiny compressed file with an out-of-range dimension is refused by
        // the decoder's limits, before allocating its pixel buffer.
        image::RgbImage::new(4097, 1).save(&path).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() < 1 << 20);
        assert!(read_cached(&path).is_none());
        assert!(read_picture(&path, 2 << 20).is_none(), "benchmark pictures share the same limits");
        std::fs::write(&path, b"damaged image").unwrap();
        assert!(read_cached(&path).is_none());
        std::fs::File::create(&path).unwrap().set_len((16 << 20) + 1).unwrap();
        assert!(read_cached(&path).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A card's ribbon keeps to the picture it lies on in every language, whole; a row's stands clear of its lamps, and
    /// is left out where there is no room for it. (In Italian who wears a skin ran over its card's side.)
    #[test]
    fn a_band_keeps_to_its_picture() {
        crate::app::driven::in_every_language("library::tests::a_band_keeps_to_its_picture", || {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let worn = [ta_ui::i18n::t("Both armies"), ta_ui::i18n::t("Your army"), ta_ui::i18n::t("Enemy")].map(ta_ui::i18n::upper);
            let drawn = |rect: Rect, draw: &dyn Fn(&mut Ui, Rect)| {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui, rect));
                output.textures_delta.clear();
                let mut words = Vec::new();
                for clipped in &output.shapes {
                    crate::app::driven::each_word(&clipped.shape, &mut |text| words.push((text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()), text.galley.elided)));
                }
                words
            };
            for worn in &worn {
                let card = |lamps: &'static [Color32]| Card { title: "Reborn", lamps, ribbon: Some(worn), ..Default::default() };
                // (The narrowest a skin's card is.)
                let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(150.0, 140.0));
                let words = drawn(rect, &|ui, rect| { super::card(ui, Id::new("card"), rect, 90.0, card(&[]), |_, _| {}); });
                let (_, at, cut) = words.iter().find(|(said, ..)| said == worn).unwrap_or_else(|| panic!("no {worn:?} in {words:?}"));
                assert!(!cut && at.left() >= rect.left() + 13.0 && at.right() <= rect.right() - 13.0 + 0.5, "{worn:?} at {at:?} on a card at {rect:?}");
                for wide in [150.0, 200.0, 260.0, 420.0] {
                    let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(wide, 44.0));
                    let words = drawn(rect, &|ui, rect| { picture_row(ui, Id::new("row"), rect, 1.5, card(&[Color32::GREEN, Color32::GOLD]), |_, _| {}); });
                    let band = words.iter().find(|(said, ..)| said == worn);
                    assert!(band.is_none_or(|(_, at, cut)| !cut && at.right() <= rect.right() - 40.0), "{worn:?} on a row {wide} wide: {words:?}");
                    assert!(wide < 420.0 || band.is_some(), "{worn:?} is left out of a row with room for it: {words:?}");
                }
            }
        });
    }

    /// A list row shows its columns only where its name keeps its room beside them.
    #[test]
    fn a_rows_columns_show_where_its_name_keeps_room() {
        let columns = [Column { text: "8 players", width: 100.0 }, Column { text: "32 × 32", width: 80.0 }, Column { text: "Archipelago", width: 150.0 }];
        assert!(shows_columns(1000.0, 1.3, &columns));
        assert!(!shows_columns(700.0, 1.3, &columns), "a narrow row keeps its name whole");
        assert!(!shows_columns(2000.0, 1.3, &[]));
    }

    /// A long row's columns widen by a third at most, so its short words stay near one another,
    /// and not at all while the name has little room.
    #[test]
    fn a_long_rows_columns_widen_a_little() {
        assert_eq!(column_stretch(844.0, 526.0), 1.0);
        // (The name keeps three fifths of a long row; the columns widen into the rest...)
        let stretch = column_stretch(1524.0, 526.0);
        assert!((1524.0 - 526.0 * stretch - 1524.0 * 0.6).abs() < 0.01, "{stretch}");
        // (...by a third at most.)
        assert!((column_stretch(2400.0, 526.0) - 4.0 / 3.0).abs() < 0.001);
        let stretch = column_stretch(1200.0, 400.0);
        assert!(stretch > 1.0 && stretch <= 4.0 / 3.0, "{stretch}");
        assert!(1200.0 - 400.0 * stretch >= 240.0);
        assert_eq!(column_stretch(900.0, 0.0), 1.0);
    }

    /// A grid's cards keep their least width on an ordinary page (what a library has beside its chosen one's screen in the
    /// default window, and in one of 1600), and widen a little on a very wide one (about seven to a row), never past a
    /// third more.
    #[test]
    fn cards_widen_a_little_on_a_very_wide_page() {
        assert_eq!(card_least(500.0, 170.0), 170.0);
        assert_eq!(card_least(740.0, 170.0), 170.0);
        let wide = card_least(1680.0, 170.0);
        assert!(wide > 170.0 && wide <= 170.0 * 1.35 + 0.01, "{wide}");
        assert_eq!(layout(1680.0, wide, 0.66, 50.0).columns, 7);
        assert!((card_least(4000.0, 150.0) - 202.5).abs() < 0.01);
    }

    #[test]
    fn a_toolbars_rows_reach_the_edge_and_keep_their_controls_whole() {
        let gap = 8.0;
        let filter = |width: f32| Tool::new(width).grow(Grow::Full);
        let tools = [Tool::new(220.0).grow(Grow::Up(f32::INFINITY)), Tool::new(470.0), filter(137.0), filter(133.0), filter(183.0), filter(210.0),
            Tool::new(30.0), filter(171.0), Tool::new(87.0), Tool::new(140.0), Tool::new(100.0).right()];
        let rows = flow(&tools, 823.0, gap);
        let places: Vec<Vec<usize>> = rows.iter().map(|row| row.iter().map(|(at, _)| *at).collect()).collect();
        assert_eq!(places, [vec![0, 1], vec![2, 3, 4, 5, 6], vec![7, 8, 9, 10]]);
        let end = |row: &Vec<(usize, f32)>| row.iter().map(|(_, width)| width).sum::<f32>() + gap * (row.len() - 1) as f32;
        assert!((end(&rows[0]) - 823.0).abs() < 0.01, "the search fills its row");
        assert!((end(&rows[1]) - 823.0).abs() < 0.01, "the filters fill theirs");
        assert_eq!(rows[1][4].1, 30.0, "the star keeps its width");
        assert_eq!(rows[2].iter().map(|(_, width)| *width).collect::<Vec<_>>(), [171.0, 87.0, 140.0, 100.0], "the last row keeps its widths");
        // A search grows up to its most; a control wider than the room has a row, and the room.
        assert_eq!(flow(&[Tool::new(220.0).grow(Grow::Up(360.0)), Tool::new(300.0)], 1600.0, gap)[0][0].1, 360.0);
        assert_eq!(flow(&[Tool::new(900.0), Tool::new(50.0)], 600.0, gap), [vec![(0, 600.0)], vec![(1, 50.0)]]);
    }

    #[test]
    fn cards_share_the_width_and_never_go_below_their_least() {
        let grid = layout(916.0, 180.0, 0.75, 46.0);
        assert_eq!(grid.columns, 5);
        assert!(grid.card.x >= 180.0 && (grid.card.x * 5.0 - 916.0).abs() < 0.01, "from conduit to conduit, bar to bar: {grid:?}");
        assert_eq!(layout(120.0, 180.0, 0.75, 46.0).columns, 1, "a narrow page still has a column");
        let uv = fill_uv(2.0, 1.0);
        assert!((uv.width() - 0.5).abs() < 1e-6 && (uv.height() - 1.0).abs() < 1e-6, "a wide picture is cropped at its sides");
    }

    #[test]
    fn pictures_to_show_come_before_looking_ahead_and_textures_are_capped() {
        let ctx = egui::Context::default();
        let mut pictures = Pictures::new("test", 1, 2);
        let (hold, wait) = mpsc::channel::<()>();
        let order = Arc::new(Mutex::new(Vec::new()));
        let make = |name: &'static str, order: Arc<Mutex<Vec<&'static str>>>| move || {
            order.lock().unwrap().push(name);
            Ok(Picture { image: egui::ColorImage::filled([2, 2], Color32::RED), size: Some((64, 32)) })
        };
        // (The worker is held on the first job while the rest queue up behind it.)
        pictures.request("first".into(), move || { wait.recv().ok(); Ok(Picture { image: egui::ColorImage::filled([2, 2], Color32::RED), size: None }) });
        std::thread::sleep(std::time::Duration::from_millis(50));
        for name in ["ahead-a", "ahead-b"] { pictures.prefetch(name.into(), make(name, order.clone())); }
        for name in ["shown-a", "shown-b", "shown-c"] { pictures.request(name.into(), make(name, order.clone())); }
        hold.send(()).unwrap();
        let deadline = std::time::Instant::now() + crate::PATIENCE;
        while !pictures.idle() && std::time::Instant::now() < deadline {
            pictures.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // (One that came in within two frames may be on show: it is kept, whatever the cap.)
        for _ in 0..4 { pictures.poll(&ctx); }
        assert_eq!(*order.lock().unwrap(), ["shown-c", "shown-b", "shown-a", "ahead-a", "ahead-b"], "the newest asked for to show is made first");
        assert_eq!(pictures.size("ahead-a"), Some((64, 32)), "looking ahead keeps the size");
        assert!(!pictures.has("ahead-a"), "and makes no texture");
        assert!(pictures.textures.len() <= 2, "textures beyond the cap are let go");
        assert!(pictures.size("shown-a").is_some(), "a size outlives its texture");
        // A page that shows more of them than are kept has them all: let go of, they would be made again, for ever.
        let three = ["shown-a", "shown-b", "shown-c"];
        for name in three { if pictures.wanted(name) { pictures.request(name.into(), make(name, order.clone())); } }
        while !pictures.idle() && std::time::Instant::now() < deadline {
            for name in three { pictures.get(name); }
            pictures.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for _ in 0..8 {
            assert!(three.iter().all(|name| pictures.get(name).is_some()), "what the page shows stays");
            pictures.poll(&ctx);
        }
    }

    /// Opened in its library's place in a low window, a mod and a skin have their name in sight and what is done with them
    /// first, whole, without the wheel. (The maps: `a_maps_battle_is_in_sight_in_every_window`.)
    #[test]
    fn what_is_done_with_a_mod_or_a_skin_is_in_sight_in_low_windows() {
        use crate::app::{Page, driven::Driven};
        let (mut launcher, _, _) = Driven::new("alone_in_sight", &["Commander"], vec2(1120.0, 720.0));
        let dir = launcher.root.join("mods/naval");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.toml"), "id = 'naval'\nname = 'Naval Additions'\ndescription = 'Ships for both sides, and harbours that build them.'\n").unwrap();
        launcher.app.refresh_mods();
        for (page, name, does) in [(Page::Mods, "NAVAL ADDITIONS", "TURN ON"), (Page::Skins, "TIGER", "USE FOR YOUR UNITS")] {
            for (pixels, scale) in [(vec2(1120.0, 720.0), 1.5), (vec2(1120.0, 720.0), 2.0), (vec2(940.0, 600.0), 2.0)] {
                (launcher.pixels, launcher.app.config.gameplay.ui_scale, launcher.app.page) = (pixels, scale, page);
                // (The window first: a page that is still wide has them beside the library, and shuts them there.)
                launcher.settle();
                if page == Page::Mods {
                    assert!(launcher.app.show_wanted_mod("naval"));
                } else {
                    launcher.app.skins.browser.inspecting = "builtin:tiger".into();
                    launcher.app.skins.browser.details_open = true;
                }
                for _ in 0..3 { launcher.settle(); }
                assert!(if page == Page::Mods { launcher.app.mod_library.details_open } else { launcher.app.skins.browser.details_open }, "{name} alone at {pixels:?} x{scale}");
                let (view, button) = (launcher.in_sight(does), launcher.named(does).unwrap().rect);
                assert!(view.expand(0.5).contains_rect(button), "{does}, {button:?} in {view:?} at {pixels:?} x{scale}");
                assert!(launcher.says(name), "{name} at {pixels:?} x{scale}: {:?}", launcher.words.iter().filter(|word| word.text == name).collect::<Vec<_>>());
            }
        }
        launcher.done();
    }
}
