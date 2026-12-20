//! The library pages' shared parts (Maps first; Mods and Skins follow): a search box that
//! answers Ctrl+F and Escape, a grid of picture cards drawn only where they show, list rows
//! with a picture, an item's context menu ([`menu`]), and pictures made on worker threads
//! (those on show first) and kept on disk, textures held only for as many as can be on show.

pub mod menu;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::JoinHandle;

use egui::{Color32, CursorIcon, Id, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};

use crate::theme::*;
use crate::widgets;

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
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(hint));
    if find || response.gained_focus() { response.scroll_to_me(None); }
    response
}

/// What a library shows in its grid's place when nothing passes its search and filters: its
/// `words` (translated), then, in one row under them, CLEAR FILTERS where a search or a filter is
/// set (`filters`) and the page's own buttons after it (`more`). Whether CLEAR FILTERS was
/// pressed. (Every library says it so: its own words, its buttons in the same place.)
pub fn no_results(ui: &mut Ui, words: &str, filters: bool, more: impl FnOnce(&mut Ui)) -> bool {
    no_results_with(ui, Empty::Search, words, filters, more)
}

/// What an empty library's plate shows beside its words: a search that found nothing, a list
/// of favourites still to make, a collection still to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    Search,
    Favourites,
    Collection,
}

/// [`no_results`] with its own mark: a plate set into the page, the mark in a dark socket at
/// its left, the words and the buttons beside it.
pub fn no_results_with(ui: &mut Ui, mark: Empty, words: &str, filters: bool, more: impl FnOnce(&mut Ui)) -> bool {
    ui.add_space(space::M);
    // (No wider than its words want on a wide page: its words and button stay together.)
    let width = ui.available_width().min(760.0);
    const SOCKET: f32 = 46.0;
    egui::Frame::new()
        .fill(PANEL.gamma_multiply(0.85))
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(space::L as i8, space::M as i8))
        .show(ui, |ui| {
            ui.set_width((width - 2.0 * space::L - 2.0).max(1.0));
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = space::L;
                let (socket, _) = ui.allocate_exact_size(vec2(SOCKET, SOCKET), Sense::hover());
                paint_empty_mark(ui, socket, mark);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = space::S;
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
        }).inner
}

/// An empty library's mark in its dark round socket: a magnifier, a star, or a card with a plus.
fn paint_empty_mark(ui: &Ui, socket: Rect, mark: Empty) {
    if !ui.is_rect_visible(socket) { return; }
    let painter = ui.painter();
    let c = socket.center();
    let r = socket.width() * 0.5;
    painter.circle_filled(c, r, Color32::from_rgb(14, 14, 12));
    painter.circle_stroke(c, r - 0.5, Stroke::new(1.0, LINE_HI));
    painter.circle_stroke(c, r - 3.5, Stroke::new(1.0, Color32::from_black_alpha(140)));
    let ink = Stroke::new(2.2, STEEL);
    match mark {
        Empty::Search => {
            let lens = c + vec2(-3.0, -3.0);
            painter.circle_stroke(lens, 8.5, ink);
            painter.line_segment([lens + vec2(6.2, 6.2), lens + vec2(12.5, 12.5)], Stroke::new(3.2, STEEL));
        }
        Empty::Favourites => star(painter, c, 11.5, AMBER_DIM),
        Empty::Collection => {
            let card = Rect::from_center_size(c + vec2(-2.0, 1.0), vec2(20.0, 16.0));
            painter.rect_stroke(card, 2.0, ink, StrokeKind::Middle);
            let plus = c + vec2(8.0, -7.0);
            painter.circle_filled(plus, 6.5, Color32::from_rgb(14, 14, 12));
            painter.line_segment([plus + vec2(-4.0, 0.0), plus + vec2(4.0, 0.0)], Stroke::new(2.0, AMBER));
            painter.line_segment([plus + vec2(0.0, -4.0), plus + vec2(0.0, 4.0)], Stroke::new(2.0, AMBER));
        }
    }
}

// ---- Toolbars ------------------------------------------------------------------------------------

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
/// whether it stands at its row's right end, whether it starts a row of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    pub width: f32,
    pub grow: Grow,
    pub right: bool,
    pub row: bool,
}

impl Tool {
    pub fn new(width: f32) -> Self { Tool { width, grow: Grow::No, right: false, row: false } }
    pub fn grow(mut self, grow: Grow) -> Self { self.grow = grow; self }
    /// At its row's right end (the controls so marked together, in their order).
    pub fn right(mut self) -> Self { self.right = true; self }
    /// At the start of a row of its own.
    pub fn row(mut self) -> Self { self.row = true; self }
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
        if !current.is_empty() && (tool.row || used + gap + width > room) {
            // (Full where it is the room that ended it.)
            rows.push((std::mem::take(&mut current), !tool.row));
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

/// How wide `ta_ui`'s segmented choice of `labels` (translated) can stand: the least it keeps its
/// lettering's size in (each segment its own lettering's width, 14 points each side, 58 at
/// least), and as wide as it is where it has the room (each as wide as the widest). Drawn filling
/// what it is given ([`widgets::segmented_fill`]), it reaches the end of its room.
pub fn segmented_width(ui: &Ui, labels: &[&str]) -> (f32, f32) {
    let widths: Vec<f32> = labels.iter()
        .map(|label| widgets::galley(ui, RichText::new(ta_ui::i18n::t(label)).font(strong(12.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.9))).size().x)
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
            let mut used: Vec<_> = self.textures.iter().map(|(key, (_, frame))| (*frame, key.clone())).collect();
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

// ---- The grid ---------------------------------------------------------------------------------

/// How a grid lays out: as many columns as fit cards at least `least` wide (the cards sharing
/// the width), each `ratio` times as tall as wide plus `extra` points for its words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout { pub columns: usize, pub card: Vec2, pub gap: f32 }

pub fn layout(width: f32, least: f32, ratio: f32, extra: f32, gap: f32) -> Layout {
    let columns = (((width + gap) / (least + gap)).floor() as usize).max(1);
    let card_width = ((width - gap * (columns - 1) as f32) / columns as f32).floor().max(1.0);
    Layout { columns, card: vec2(card_width, (card_width * ratio + extra).round()), gap }
}

/// How narrow a grid's cards may be, `width` across, for cards at least `least` wide: on a very
/// wide page (a large screen, the libraries taking all of it) a little wider, so that a row holds
/// about seven and their pictures are seen at a size, not shrunk among many.
pub fn card_least(width: f32, least: f32) -> f32 { (width / 7.0).clamp(least, least * 1.3) }

/// A list's layout: one column of rows `height` tall.
pub fn rows(width: f32, height: f32, gap: f32) -> Layout {
    Layout { columns: 1, card: vec2(width.max(1.0), height), gap }
}

/// The cards still to come while a library is looked through: the grid's shapes in the dark,
/// each card's picture well and the bars of its words, fading down the page, a faint light
/// passing over them (held still under reduced motion and in the background), `height` tall.
/// `well` is the pictures' height to their width.
pub fn skeleton(ui: &mut Ui, layout: Layout, height: f32, well: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height.max(1.0)), Sense::hover());
    if !ui.is_rect_visible(rect) { return; }
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    let pitch = layout.card.y + layout.gap;
    let rows = (((rect.height() + layout.gap) / pitch).ceil() as usize).max(1);
    for row in 0..rows {
        let fade = 1.0 - row as f32 / (rows as f32 + 0.5);
        for column in 0..layout.columns {
            let card = Rect::from_min_size(rect.min + vec2(column as f32 * (layout.card.x + layout.gap), 4.0 + row as f32 * pitch), layout.card);
            painter.rect_filled(card, 3.0, PANEL.gamma_multiply(0.8 * fade));
            let picture = Rect::from_min_size(card.min + vec2(6.0, 6.0), vec2(card.width() - 12.0, ((card.width() - 12.0) * well).round()));
            painter.rect_filled(picture, 2.0, INSET.gamma_multiply(fade));
            let y = picture.max.y + 10.0;
            painter.rect_filled(Rect::from_min_size(pos2(card.min.x + 8.0, y), vec2(card.width() * 0.55, 8.0)), 2.0, LINE.gamma_multiply(0.7 * fade));
            painter.rect_filled(Rect::from_min_size(pos2(card.min.x + 8.0, y + 15.0), vec2(card.width() * 0.35, 6.0)), 2.0, LINE.gamma_multiply(0.45 * fade));
        }
    }
    if !ta_ui::motion::still(ui.ctx()) {
        // (A band of light, leaning, crossing every 1.8 s.)
        let k = (ui.input(|i| i.time) % 1.8 / 1.8) as f32;
        let x = rect.min.x - 240.0 + (rect.width() + 480.0) * k;
        let band = vec![pos2(x, rect.min.y), pos2(x + 140.0, rect.min.y), pos2(x + 20.0, rect.max.y), pos2(x - 120.0, rect.max.y)];
        painter.add(egui::Shape::convex_polygon(band, Color32::from_white_alpha(7), Stroke::NONE));
        ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
    }
}

/// How wide a library's details stand beside its cards on a page `page` wide: about a third of
/// it, so a large window shows a large picture, never so narrow that their buttons crowd (nor so
/// wide that the cards are left a column or two).
pub fn details_width(page: f32) -> f32 { (page * 0.36).clamp(360.0, 600.0).min(page * 0.5).round() }

/// The width a grid's cards share in `width` (the scroll lane kept beside them).
pub fn grid_width(width: f32) -> f32 { (width - ta_ui::scroll::LANE - 2.0).max(1.0) }

/// A grid of `count` cards in a scroll area `height` high, drawn only where they show (and a
/// row beyond each edge, so that the arrow keys find the next one): `item(ui, index, rect)`
/// draws and senses one. `reveal` brings a card's row to the top. Returns the card with the keys.
pub fn grid(ui: &mut Ui, id: Id, count: usize, layout: Layout, height: f32, reveal: Option<usize>,
    mut item: impl FnMut(&mut Ui, usize, Rect) -> Response) -> Option<usize>
{
    // (Room round the cards for a chosen one's frame and the focus ring.)
    const INSET: f32 = 4.0;
    let rows = count.div_ceil(layout.columns);
    let pitch = layout.card.y + layout.gap;
    let total = (rows as f32 * pitch - layout.gap).max(0.0) + 2.0 * INSET;
    let height = height.max(1.0);
    let mut area = egui::ScrollArea::vertical().id_salt(id).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
    if let Some(index) = reveal.filter(|index| *index < count) {
        let row = (index / layout.columns) as f32;
        area = area.vertical_scroll_offset((row * pitch).clamp(0.0, (total - height).max(0.0)));
    }
    let mut focused = None;
    ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| {
        let top = ui.max_rect().top() + INSET;
        let left = ui.max_rect().left();
        let clip = ui.clip_rect();
        ui.set_height(total);
        ui.set_width(ui.available_width());
        let first = (((clip.top() - top) / pitch).floor() as isize - 1).max(0) as usize;
        let last = ((((clip.bottom() - top) / pitch).ceil() as isize + 1).max(0) as usize).min(rows);
        for row in first..last {
            for column in 0..layout.columns {
                let index = row * layout.columns + column;
                if index >= count { break; }
                let rect = Rect::from_min_size(pos2(left + column as f32 * (layout.card.x + layout.gap), top + row as f32 * pitch), layout.card);
                if item(ui, index, rect).has_focus() { focused = Some(index); }
            }
        }
    });
    focused
}

/// A section of a grid in [`sections`]: its heading (translated where it is drawn), a note beside
/// it, how many cards it holds and its colour; a star marks a heading of favourites.
pub struct Section<'a> {
    pub title: &'a str,
    pub note: Option<&'a str>,
    pub count: usize,
    pub accent: Color32,
    pub star: bool,
}

/// The height of a section's heading in [`sections`].
const HEADING: f32 = 42.0;

/// What a row of [`sections`] holds: a section's heading, or cards (the first's index, how many).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Heading(usize),
    Cards(usize, usize),
}

/// The rows of [`sections`] (each with its top, from the grid's top) and the grid's height: under
/// a heading each where two sections or more hold cards (a section of none left out), the cards'
/// indexes running on from one section to the next.
fn section_rows(sections: &[Section<'_>], layout: Layout) -> (Vec<(f32, Row)>, f32) {
    let shown: Vec<usize> = (0..sections.len()).filter(|&k| sections[k].count > 0).collect();
    let headings = shown.len() > 1;
    let pitch = layout.card.y + layout.gap;
    let (mut rows, mut y, mut first) = (Vec::new(), 0.0, 0);
    for k in shown {
        if headings {
            rows.push((y, Row::Heading(k)));
            y += HEADING;
        }
        let count = sections[k].count;
        for row in 0..count.div_ceil(layout.columns) {
            rows.push((y, Row::Cards(first + row * layout.columns, (count - row * layout.columns).min(layout.columns))));
            y += pitch;
        }
        first += count;
        // (A little more room before the next section's heading.)
        if headings {
            y += layout.gap;
        }
    }
    // (Down to the last row's foot.)
    let height = rows.last().map_or(0.0, |(y, row)| y + if matches!(row, Row::Heading(_)) { HEADING } else { layout.card.y });
    (rows, height)
}

/// [`grid`] in sections, each under its heading where two or more hold cards: the cards'
/// indexes run on from one section to the next, and `item` and `reveal` go by them as
/// [`grid`]'s do. Returns the card with the keys.
pub fn sections(ui: &mut Ui, id: Id, sections: &[Section<'_>], layout: Layout, height: f32, reveal: Option<usize>,
    mut item: impl FnMut(&mut Ui, usize, Rect) -> Response) -> Option<usize>
{
    const INSET: f32 = 4.0;
    let (rows, length) = section_rows(sections, layout);
    let total = length + 2.0 * INSET;
    let height = height.max(1.0);
    let mut area = egui::ScrollArea::vertical().id_salt(id).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
    if let Some(index) = reveal {
        // (The row the card is in, and its section's heading over it where it is the first.)
        let at = rows.iter().position(|(_, row)| matches!(row, Row::Cards(first, count) if (*first..first + count).contains(&index)));
        if let Some(at) = at {
            let top = if at > 0 && matches!(rows[at - 1].1, Row::Heading(_)) { rows[at - 1].0 } else { rows[at].0 };
            area = area.vertical_scroll_offset(top.clamp(0.0, (total - height).max(0.0)));
        }
    }
    let mut focused = None;
    ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| {
        let top = ui.max_rect().top() + INSET;
        let left = ui.max_rect().left();
        let width = ui.available_width();
        let clip = ui.clip_rect();
        ui.set_height(total);
        ui.set_width(width);
        // (A row beyond each edge drawn too, so that the arrow keys find the next card.)
        let reach = layout.card.y + layout.gap;
        for &(y, row) in rows.iter().filter(|(y, _)| top + y + reach * 2.0 >= clip.top() && top + y - reach <= clip.bottom()) {
            match row {
                Row::Heading(k) => heading(ui, Rect::from_min_size(pos2(left, top + y), vec2(width, HEADING)), &sections[k]),
                Row::Cards(first, count) => {
                    for column in 0..count {
                        let rect = Rect::from_min_size(pos2(left + column as f32 * (layout.card.x + layout.gap), top + y), layout.card);
                        if item(ui, first + column, rect).has_focus() { focused = Some(first + column); }
                    }
                }
            }
        }
    });
    focused
}

/// A section's heading in `rect`: its title in its colour (a star before a heading of
/// favourites), how many it holds, its note, over a rule led in its colour.
fn heading(ui: &Ui, rect: Rect, section: &Section<'_>) {
    if !ui.is_rect_visible(rect) { return; }
    let painter = ui.painter();
    let base = rect.bottom() - 10.0;
    let mut x = rect.left() + 2.0;
    if section.star {
        star(painter, pos2(x + 7.0, base - 11.0), 6.5, section.accent);
        x += 20.0;
    }
    let title = widgets::galley(ui, RichText::new(ta_ui::i18n::t(section.title)).font(strong(14.5)).color(section.accent).extra_letter_spacing(ta_ui::i18n::tracking(1.6)));
    painter.galley(pos2(x, base - 4.0 - title.size().y), title.clone(), section.accent);
    x += title.size().x + 10.0;
    let count = widgets::galley(ui, RichText::new(section.count.to_string()).font(strong(12.0)).color(STEEL));
    painter.galley(pos2(x, base - 5.0 - count.size().y), count.clone(), STEEL);
    x += count.size().x + 14.0;
    if let Some(note) = section.note {
        let room = rect.right() - x - 4.0;
        if room > 80.0 {
            let mut job = egui::text::LayoutJob::single_section(ta_ui::i18n::t(note).to_string(), egui::TextFormat { font_id: body(12.0), color: STEEL, ..Default::default() });
            job.wrap = egui::text::TextWrapping::truncate_at_width(room);
            let galley = painter.layout_job(job);
            painter.galley(pos2(x, base - 5.0 - galley.size().y), galley, STEEL);
        }
    }
    painter.hline(rect.x_range(), base + 0.5, Stroke::new(1.0, LINE));
    painter.hline(rect.left()..=rect.left() + 64.0, base + 0.5, Stroke::new(2.0, section.accent));
}

#[cfg(test)]
mod section_tests {
    use super::*;

    fn section(count: usize) -> Section<'static> {
        Section { title: "T", note: None, count, accent: Color32::WHITE, star: false }
    }

    #[test]
    fn sections_head_their_cards_and_number_them_on() {
        let layout = Layout { columns: 3, card: vec2(100.0, 80.0), gap: 10.0 };
        // Two sections hold cards (the empty one is left out): each under its heading.
        let (rows, height) = section_rows(&[section(4), section(0), section(2)], layout);
        let kinds: Vec<Row> = rows.iter().map(|r| r.1).collect();
        assert_eq!(kinds, [Row::Heading(0), Row::Cards(0, 3), Row::Cards(3, 1), Row::Heading(2), Row::Cards(4, 2)]);
        assert_eq!(rows[1].0, HEADING);
        assert_eq!(rows[3].0, HEADING + 2.0 * 90.0 + 10.0);
        assert_eq!(height, rows[4].0 + 80.0);
        // One section alone: no heading, the cards from the top.
        let (rows, height) = section_rows(&[section(0), section(5)], layout);
        assert_eq!(rows.iter().map(|r| r.1).collect::<Vec<_>>(), [Row::Cards(0, 3), Row::Cards(3, 2)]);
        assert_eq!((rows[0].0, height), (0.0, 170.0));
        assert!(section_rows(&[section(0)], layout).0.is_empty());
    }
}

/// A card of a grid or a list: a picture (painted by the caller) and its words, lamps for what
/// it is to the player, a star for a favourite; chosen, a brass frame and lead. A `ribbon`
/// (translated where it is drawn) marks a card that stands out: a brass band over its picture's
/// corner, and the card's frame in brass.
pub struct Card<'a> {
    pub title: &'a str,
    pub detail: &'a str,
    pub lamps: &'a [Color32],
    pub star: bool,
    pub selected: bool,
    pub spoken: &'a str,
    pub ribbon: Option<&'a str>,
}

/// A small brass band lettered `text` (translated), its left end at `at` (centred on it).
pub fn tag(ui: &Ui, at: egui::Pos2, text: &str) {
    let painter = ui.painter();
    let ink = Color32::from_rgb(34, 26, 10);
    let words = widgets::galley(ui, RichText::new(ta_ui::i18n::t(text)).font(strong(9.5)).color(ink).extra_letter_spacing(ta_ui::i18n::tracking(1.0)));
    let band = Rect::from_min_size(pos2(at.x, at.y - (words.size().y + 4.0) * 0.5), words.size() + vec2(10.0, 4.0));
    painter.add(ta_ui::metal::vgrad(band, AMBER_BRIGHT, AMBER_DIM));
    painter.rect_stroke(band, 2.0, Stroke::new(1.0, Color32::from_rgb(70, 52, 20)), StrokeKind::Inside);
    painter.galley(band.min + vec2(5.0, 2.0), words, ink);
}

/// A brass band lettered `text` (translated) over a picture's top-left corner, `size` its
/// lettering's.
pub fn ribbon(ui: &Ui, frame: Rect, text: &str, size: f32) {
    let painter = ui.painter();
    let ink = Color32::from_rgb(34, 26, 10);
    let words = widgets::galley(ui, RichText::new(ta_ui::i18n::t(text)).font(strong(size)).color(ink).extra_letter_spacing(ta_ui::i18n::tracking(1.0)));
    let band = Rect::from_min_size(frame.min + vec2(5.0, 5.0), words.size() + vec2(14.0, 6.0));
    painter.rect_filled(band.translate(vec2(1.0, 2.0)), 2.0, Color32::from_black_alpha(130));
    painter.add(ta_ui::metal::vgrad(band, AMBER_BRIGHT, AMBER_DIM));
    painter.rect_stroke(band, 2.0, Stroke::new(1.0, Color32::from_rgb(70, 52, 20)), StrokeKind::Inside);
    painter.galley(band.min + vec2(7.0, 3.0), words, ink);
}

/// Draws `card` in `rect` as the widget `id`, sensing clicks: its picture (`picture` paints it
/// in the frame it is given) `well` tall over its words. Under the pointer (or with the keys) it
/// rises a little off the backdrop on a longer shadow, its plate and rim warm, and a gleam
/// crosses its picture once; none of it moves under reduced motion.
pub fn card(ui: &mut Ui, id: Id, rect: Rect, well: f32, card: Card<'_>, picture: impl FnOnce(&Ui, Rect)) -> Response {
    card_keeping(ui, id, rect, well, card, 0.0, picture)
}

/// Where a control kept beside a card's words stands ([`card_keeping`]'s `room` wide): the middle
/// of its words' right end, under its picture `well` tall.
pub fn card_control(rect: Rect, well: f32, room: f32) -> egui::Pos2 {
    pos2(rect.right() - 8.0 - room * 0.5, rect.top() + 6.0 + well + 6.0 + CARD_WORDS * 0.5)
}

/// How tall a card's two lines of words stand.
const CARD_WORDS: f32 = 32.0;

/// [`card`] keeping `room` points at the right of its words, past its lamps, for a control the
/// caller puts there (a mod's switch, at [`card_control`]).
pub fn card_keeping(ui: &mut Ui, id: Id, rect: Rect, well: f32, card: Card<'_>, room: f32, picture: impl FnOnce(&Ui, Rect)) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), card.selected, card.spoken));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !card.selected { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    if !ui.is_rect_visible(rect) { return response; }
    let ctx = ui.ctx().clone();
    let pointer = response.hovered() || response.has_focus();
    let reduced = ta_ui::motion::reduced(&ctx);
    let lift = if reduced { if pointer { 1.0 } else { 0.0 } } else { ctx.animate_bool_with_time(id.with("lift"), pointer, 0.14) };
    let rect = rect.translate(vec2(0.0, if reduced { 0.0 } else { -2.0 * lift }));
    let hot = pointer;
    let painter = ui.painter();
    if lift > 0.0 {
        painter.add(egui::Shadow { offset: [0, (1.0 + 5.0 * lift) as i8], blur: (4.0 + 12.0 * lift) as u8, spread: 0, color: Color32::from_black_alpha((150.0 * lift) as u8) }.as_shape(rect, 3));
    }
    painter.add(ta_ui::metal::plate(&ctx, rect, if card.selected { PANEL_HI } else { PANEL.lerp_to_gamma(PANEL_HI, 0.55 * lift) }));
    let frame = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(rect.width() - 12.0, well));
    picture(ui, frame);
    if !reduced && !ta_ui::motion::still(&ctx) {
        gleam(ui, id, frame.shrink(2.0), pointer);
    }
    if let Some(text) = card.ribbon {
        ribbon(ui, frame, text, 10.5);
    }
    let colour = if card.selected { AMBER_BRIGHT } else if hot { TEXT_BRIGHT } else { TEXT };
    let marks = card.lamps.len() as f32 * 14.0 + if card.star { 16.0 } else { 0.0 };
    let line = |text: &str, font: egui::FontId, colour: Color32, room: f32| egui::WidgetText::from(RichText::new(text).font(font).color(colour))
        .into_galley(ui, Some(egui::TextWrapMode::Truncate), room.max(1.0), egui::TextStyle::Body);
    let title = line(card.title, strong(13.5), colour, rect.width() - 20.0 - marks - room);
    let detail = line(card.detail, body(11.5), STEEL, rect.width() - 20.0 - room);
    let top = frame.bottom() + 6.0;
    let middle = top + title.size().y * 0.5;
    let below = top + title.size().y + 1.0;
    painter.galley(pos2(rect.left() + 10.0, top), title, colour);
    painter.galley(pos2(rect.left() + 10.0, below), detail, STEEL);
    let mut x = rect.right() - 13.0 - room;
    if card.star {
        star(painter, pos2(x, middle), 5.5, AMBER_BRIGHT);
        x -= 16.0;
    }
    for &lamp in card.lamps {
        painter.add(ta_ui::metal::lamp(pos2(x, middle), 3.4, lamp, 1.0));
        x -= 14.0;
    }
    if card.selected {
        painter.rect_stroke(rect, 3.0, Stroke::new(1.5, AMBER), StrokeKind::Inside);
        painter.rect_filled(Rect::from_min_size(pos2(rect.left(), rect.top() + 8.0), vec2(3.0, rect.height() - 16.0)), 1.0, AMBER_BRIGHT);
    } else {
        // (A ribbon's card keeps a faint brass rim; the pointer warms any card's.)
        let rest = if card.ribbon.is_some() { 0.75 } else { 0.0 };
        let rim = rest + (1.0 - rest) * lift;
        if rim > 0.01 {
            painter.rect_stroke(rect, 3.0, Stroke::new(1.0, AMBER_DIM.gamma_multiply(rim)), StrokeKind::Inside);
        }
    }
    widgets::focus_ring(ui, &response, rect.shrink(3.0));
    response.on_hover_cursor(CursorIcon::PointingHand)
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

/// A picture in a recessed well filling `frame`, cropped to fill it (a map's art runs to its
/// edges); while it is made, a rail at work, and a quiet cross where it could not be.
pub fn picture(ui: &Ui, frame: Rect, texture: Option<&TextureHandle>, failed: bool) {
    let painter = ui.painter();
    painter.add(ta_ui::metal::well(frame, Color32::from_rgb(9, 10, 8)));
    let inner = frame.shrink(2.0);
    match texture {
        Some(texture) => {
            let size = texture.size_vec2();
            let uv = fill_uv(size.x / size.y.max(1.0), inner.width() / inner.height().max(1.0));
            painter.image(texture.id(), inner, uv, Color32::WHITE);
            // (The picture sits under the well's rim.)
            painter.rect_stroke(inner, 1.0, Stroke::new(1.0, Color32::from_black_alpha(110)), StrokeKind::Inside);
        }
        None if failed => no_picture(ui, inner),
        None => {
            let rail = Rect::from_center_size(inner.center(), vec2((inner.width() * 0.45).clamp(24.0, 96.0), 6.0));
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
    painter.rect_filled(frame.expand(5.0 * scale), 3.0, Color32::from_rgb(9, 10, 8));
    let ink = Stroke::new(1.6, STEEL_DIM);
    painter.rect_stroke(frame, 2.0, ink, StrokeKind::Middle);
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
        painter.rect_filled(chip.expand(2.0), 3.0, Color32::from_black_alpha(160));
        painter.rect_filled(chip, 2.0, *colour);
        // (Lit from the top as a painted plate is.)
        painter.rect_filled(Rect::from_min_max(chip.min, pos2(chip.right(), chip.top() + side * 0.3)), 2.0, Color32::from_white_alpha(14));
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

/// A list row with a small picture at its left (`picture` paints it), `aspect` times as wide as
/// tall: `title` over `detail`, a lamp and a star at its right; chosen, the brass lead every list
/// marks its choice with.
pub fn picture_row(ui: &mut Ui, id: Id, rect: Rect, aspect: f32, card: Card<'_>, picture: impl FnOnce(&Ui, Rect)) -> Response {
    picture_row_keeping(ui, id, rect, aspect, card, 0.0, picture)
}

/// [`picture_row`] keeping `room` points at the row's right, past its lamps, for a control the
/// caller puts there (a mod's switch).
pub fn picture_row_keeping(ui: &mut Ui, id: Id, rect: Rect, aspect: f32, card: Card<'_>, room: f32, picture: impl FnOnce(&Ui, Rect)) -> Response {
    row(ui, id, rect, aspect, card, Beside::Room(room), picture)
}

/// A fact a wide list row shows in a column of its own: its words, and the column's width.
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
    pub text: &'a str,
    pub width: f32,
}

/// How far from a row's right end its [`Column`]s end: the room its lamps and star take, the
/// same on every row so that the columns of a list line up.
const COLUMNS_END: f32 = 58.0;

/// [`picture_row`] with `columns` of facts between its name and its marks, where the row is
/// wide enough to keep its name clear of them; else as [`picture_row`].
pub fn picture_row_columns(ui: &mut Ui, id: Id, rect: Rect, aspect: f32, card: Card<'_>, columns: &[Column<'_>], picture: impl FnOnce(&Ui, Rect)) -> Response {
    row(ui, id, rect, aspect, card, Beside::Columns(columns), picture)
}

/// How much wider than they ask a row's columns are drawn, `asked` wide in all, in `free` across
/// for the name and the columns: only into what the name leaves past three fifths of the row, a
/// third more at most, and never past the name's least.
fn column_stretch(free: f32, asked: f32) -> f32 {
    if asked <= 0.0 { return 1.0; }
    ((free * 0.4) / asked).min((free - 240.0) / asked).clamp(1.0, 4.0 / 3.0)
}

/// Whether a row `width` wide shows `columns` (its name keeping 240 points clear of them).
pub fn shows_columns(width: f32, aspect: f32, columns: &[Column<'_>]) -> bool {
    let picture = (58.0 - 10.0) * aspect;
    !columns.is_empty() && width - 8.0 - picture - 12.0 - COLUMNS_END - 16.0 - columns.iter().map(|column| column.width).sum::<f32>() >= 240.0
}

/// What a row keeps between its name and its right end: room for a control of the caller's, or
/// columns of facts.
#[derive(Clone, Copy)]
enum Beside<'a> {
    Room(f32),
    Columns(&'a [Column<'a>]),
}

fn row(ui: &mut Ui, id: Id, rect: Rect, aspect: f32, card: Card<'_>, beside: Beside<'_>, picture: impl FnOnce(&Ui, Rect)) -> Response {
    let (kept, columns) = match beside { Beside::Room(room) => (room, &[][..]), Beside::Columns(columns) => (0.0, columns) };
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), card.selected, card.spoken));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !card.selected { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    if !ui.is_rect_visible(rect) { return response; }
    let hot = response.hovered();
    let painter = ui.painter();
    ta_ui::panel::row_state(painter, rect, card.selected, hot);
    painter.add(ta_ui::metal::seam(rect.x_range().shrink(4.0), rect.bottom() - 1.0));
    let side = rect.height() - 10.0;
    let frame = Rect::from_min_size(pos2(rect.left() + 8.0, rect.top() + 5.0), vec2(side * aspect, side));
    picture(ui, frame);
    let left = frame.right() + 12.0;
    let marks = card.lamps.len() as f32 * 14.0 + if card.star { 16.0 } else { 0.0 } + kept;
    // (Its columns, where it shows them, at the same places on every row of the list: as wide as
    // they ask, up to a third more on a long row, so that its short words stay near one another;
    // the name and its line take the rest.)
    let columns = if shows_columns(rect.width(), aspect, columns) { columns } else { &[] };
    let asked = columns.iter().map(|column| column.width).sum::<f32>();
    let free = rect.right() - COLUMNS_END - left - 16.0;
    let stretch = column_stretch(free, asked);
    let name_room = free - asked * stretch;
    let start = left + name_room + 16.0;
    let room = if columns.is_empty() { rect.right() - left - 12.0 - marks } else { name_room }.max(1.0);
    let colour = if card.selected { AMBER_BRIGHT } else if hot { TEXT_BRIGHT } else { TEXT };
    let line = |text: &str, font: egui::FontId, colour: Color32| egui::WidgetText::from(RichText::new(text).font(font).color(colour))
        .into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Body);
    let name = line(card.title, body(14.5), colour);
    let under = line(card.detail, body(11.5), STEEL);
    let top = rect.center().y - (name.size().y + under.size().y + 1.0) * 0.5;
    let below = top + name.size().y + 1.0;
    // (A row's ribbon follows its name, clear of the small picture.)
    let after = pos2(left + name.size().x + 10.0, top + name.size().y * 0.5);
    painter.galley(pos2(left, top), name, colour);
    painter.galley(pos2(left, below), under, STEEL);
    if let Some(text) = card.ribbon
        && after.x + 60.0 < left + room
    {
        tag(ui, after, text);
    }
    let mut x = start;
    for column in columns {
        let width = column.width * stretch;
        let text = egui::WidgetText::from(RichText::new(column.text).font(body(13.0)).color(TEXT))
            .into_galley(ui, Some(egui::TextWrapMode::Truncate), (width - 14.0).max(1.0), egui::TextStyle::Body);
        painter.galley(pos2(x, rect.center().y - text.size().y * 0.5), text, TEXT);
        x += width;
    }
    let mut x = rect.right() - 14.0 - kept;
    if card.star { star(painter, pos2(x, rect.center().y), 5.5, AMBER_BRIGHT); x -= 16.0; }
    for &lamp in card.lamps {
        painter.add(ta_ui::metal::lamp(pos2(x, rect.center().y), 3.4, lamp, 1.0));
        x -= 14.0;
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

/// A button showing a star, lit when `on`; clicking flips it. `label` (translated) names it.
pub fn star_button(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(widgets::CONTROL_HEIGHT + 2.0, widgets::CONTROL_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, label));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    if ui.is_rect_visible(rect) {
        let hot = response.hovered();
        let painter = ui.painter();
        painter.add(ta_ui::metal::slab(ui.ctx(), rect, ta_ui::metal::Slab::Slot, if hot { 1.0 } else { 0.0 }, *on));
        star(painter, rect.center(), 7.0, if *on { AMBER_BRIGHT } else if hot { TEXT } else { STEEL_DIM });
        widgets::focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A drop-down of a toolbar `width` wide showing `label` (translated, as a caption) and the
/// choice; `choices` as (value, translated name).
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, id: &str, width: f32, label: &str, value: &mut T, choices: &[(T, String)]) -> Response {
    let shown = choices.iter().find(|(v, _)| v == value).map_or("", |(_, name)| name.as_str());
    let mut job = egui::text::LayoutJob::default();
    job.append(&format!("{label}  "), 0.0, egui::TextFormat::simple(strong(10.5), STEEL));
    job.append(shown, 0.0, egui::TextFormat::simple(body(13.0), TEXT));
    let mut changed = false;
    let mut response = egui::ComboBox::from_id_salt(id).width(width).wrap_mode(egui::TextWrapMode::Truncate)
        .selected_text(job)
        .show_ui(ui, |ui| {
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
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, format!("{label} {shown}")));
    response
}

/// A fact of a details pane, `width` wide: a small caption (translated) over its value.
pub fn fact(ui: &mut Ui, width: f32, caption: &str, value: &str) -> Response {
    let value_galley = egui::WidgetText::from(RichText::new(value).font(body(14.5)).color(TEXT_BRIGHT))
        .into_galley(ui, Some(egui::TextWrapMode::Truncate), width, egui::TextStyle::Body);
    let caption_galley = widgets::galley(ui, widgets::caption(caption));
    let caption_height = caption_galley.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, caption_height + value_galley.size().y + 2.0), Sense::hover());
    let painter = ui.painter();
    painter.galley(rect.min, caption_galley, STEEL);
    painter.galley(rect.min + vec2(0.0, caption_height + 2.0), value_galley, TEXT_BRIGHT);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}: {value}", ta_ui::i18n::t(caption))));
    response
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

    /// A toolbar's rows reach the page's edge: the search grows on its own row, the filters'
    /// boxes on a row they fill; the last row keeps its widths, its count at its right end.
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

    /// A grid's cards keep their least width on an ordinary page, and widen a little on a very
    /// wide one (about seven to a row), never past a third more.
    #[test]
    fn cards_widen_a_little_on_a_very_wide_page() {
        assert_eq!(card_least(900.0, 170.0), 170.0);
        assert_eq!(card_least(1190.0, 170.0), 170.0);
        let wide = card_least(1680.0, 170.0);
        assert!(wide > 170.0 && wide <= 170.0 * 1.3 + 0.01, "{wide}");
        assert_eq!(layout(1680.0, wide, 0.66, 50.0, 12.0).columns, 7);
        assert!((card_least(4000.0, 150.0) - 195.0).abs() < 0.01);
    }

    #[test]
    fn a_toolbars_rows_reach_the_edge_and_keep_their_controls_whole() {
        let gap = 8.0;
        let filter = |width: f32| Tool::new(width).grow(Grow::Full);
        let tools = [Tool::new(220.0).grow(Grow::Up(f32::INFINITY)), Tool::new(470.0), filter(137.0).row(), filter(133.0), filter(183.0), filter(210.0),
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
        let grid = layout(916.0, 180.0, 0.75, 46.0, 12.0);
        assert_eq!(grid.columns, 4);
        assert!(grid.card.x >= 180.0 && grid.card.x * 4.0 + 36.0 <= 916.0);
        assert_eq!(layout(120.0, 180.0, 0.75, 46.0, 12.0).columns, 1, "a narrow page still has a column");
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
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !pictures.idle() && std::time::Instant::now() < deadline {
            pictures.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        pictures.poll(&ctx);
        assert_eq!(*order.lock().unwrap(), ["shown-c", "shown-b", "shown-a", "ahead-a", "ahead-b"], "the newest asked for to show is made first");
        assert_eq!(pictures.size("ahead-a"), Some((64, 32)), "looking ahead keeps the size");
        assert!(!pictures.has("ahead-a"), "and makes no texture");
        assert!(pictures.textures.len() <= 2, "textures beyond the cap are let go");
        assert!(pictures.size("shown-a").is_some(), "a size outlives its texture");
    }
}
