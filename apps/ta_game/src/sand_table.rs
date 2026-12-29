//! The sand table on the menus' pages: a map shown large stands there as a slab of its own ground
//! under a lamp (`ta_render::sand_table`), in place of its flat picture (`map_preview`). It sways
//! slowly; dragging bare ground turns and tips it, a double click sets it straight again, and it
//! holds still under the pointer, so that what a page puts on the map can be caught.
//!
//! A page shows a map with [`show`] every frame it is drawn, and puts its markers on it by the
//! [`Placed`] that gives back, as it does on a flat picture. The table's picture is drawn by
//! [`draw`], which the app calls once a frame between laying the interface out and drawing it: the
//! picture on the page is of the very frame it is shown in. Where nobody calls it (the companion's
//! window, a film's), or the graphics card refuses, `show` shows the flat picture.
//!
//! Under a dialog a page's table holds still, as it stood: with a map of its own in the dialog there
//! are two, and only the one looked at is drawn.
//!
//! A map lies flat on the table while its ground is read (a tenth of a second, on a worker), then
//! rises out of its picture. With reduced motion it stands there at once, and still. Nothing is
//! kept, on the card or off it, once no page has shown a table for a second.
//!
//! [`window`] shows a part of a map's ground close to, filling a card: the way back into a battle on
//! the title screen, the battle a pause stands in.
//!
//! As a battle starts its loading screen takes the table over from the page ([`take_up`]): the map
//! goes on from where it stood there (`loading/scene.rs`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};

use egui::{Color32, Context, CursorIcon, Id, Rect, Sense, TextureId, Vec2, vec2};
use ta_render::sand_table::{self as table, Ground, Laid, Near, Pose, SandTable, Shot, Sight, Stance, Tone, Touch};
use ta_ui::motion;

use crate::loading::world::Work;
use crate::map_preview::{self, Picture, Placed};
use crate::setup::Assets;

/// A map is stood up once it has been shown this long (seconds): a list walked through with the
/// arrow keys lays each map's picture down, and stands up the one it stops at.
const SETTLE: f64 = 0.12;
/// How long a map's ground takes to rise out of its picture, and a page's first to be tipped
/// towards the viewer from straight above, where a flat picture is seen from.
const RISE: f32 = 0.42;
const TIP_OVER: f32 = 0.62;
/// How long a table's first picture takes to come over the flat one.
const FADE: f32 = 0.16;
/// Clear round the slab, for the page's markers at the map's edge.
const MARGIN: f32 = 20.0;
/// How long a table no page shows any more is kept (a page going out is drawn a moment longer,
/// from its last picture), and how many maps' grounds are, the last shown.
const KEEP: f64 = 1.0;
const GROUNDS: usize = 3;

/// The tables on show and what they need.
#[derive(Default)]
struct Tables {
    /// They are drawn ([`draw`] is called on this interface, and the card has not refused).
    live: bool,
    refused: bool,
    slots: HashMap<Id, Slot>,
    /// The grounds read or being read, by map (lower case), the last asked for last.
    grounds: Vec<(String, Reading)>,
    maker: Maker,
}

/// The pipelines: made the first time a page shows a table.
#[derive(Default)]
enum Maker {
    #[default]
    None,
    Making(mpsc::Receiver<anyhow::Result<SandTable>>),
    Made(SandTable),
}

enum Reading {
    Reading(mpsc::Receiver<Ground>),
    Read(Arc<Ground>),
    /// The map could not be read.
    Unread,
}

/// One table on a page.
struct Slot {
    /// The map on it (lower case), and since when.
    map: String,
    since: f64,
    /// Its ground, once read, and since when it has been rising.
    ground: Option<(Arc<Ground>, f64)>,
    /// When the table was first tipped (the first ground of the page's).
    tipped: Option<f64>,
    stance: Stance,
    /// The frame it was last shown in: when, where it was seen from, its flat picture, and its
    /// size in pixels; whether it is still to be drawn for it.
    seen: f64,
    rect: Rect,
    sight: Sight,
    flat: Picture,
    pixels: (u32, u32),
    asked: bool,
    /// On the card: its picture and what the interface knows it by, since when; what lies on it;
    /// and how it was last drawn.
    texture: Option<(TextureId, ta_render::util::Target, f64)>,
    laid: Option<(Lying, Laid)>,
    drawn: Option<(Lying, (u32, u32), Pose, f64, Tone)>,
    pose: Pose,
}

/// What lies on a table: a map's ground, or its flat picture's texture.
#[derive(Clone, Debug, PartialEq)]
enum Lying {
    Ground(String),
    Card(TextureId),
}

/// Has the plate of the tables `ctx` shows in the light of a menu theme's `colour` (none: TA Reborn's own).
pub fn set_light(ctx: &Context, colour: Option<Color32>) {
    let tone = colour.map_or(Tone::default(), |c| Tone::of([c.r(), c.g(), c.b()]));
    ctx.data_mut(|d| d.insert_temp(Id::new("sand_tables_light"), tone));
}

pub(crate) fn light(ctx: &Context) -> Tone {
    ctx.data(|d| d.get_temp(Id::new("sand_tables_light")).unwrap_or_default())
}

fn tables(ctx: &Context) -> Arc<Mutex<Tables>> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Tables>>>(Id::new("sand_tables")).clone())
}

fn lock(tables: &Mutex<Tables>) -> MutexGuard<'_, Tables> {
    tables.lock().unwrap_or_else(|e| e.into_inner())
}

/// How tall a frame `across` points wide is for the table to stand in it as large as its width lets
/// it, with a map `aspect` wide for its height on it: never taller than wide, nor so low that the
/// table has no room to be turned in.
pub fn height_for(across: f32, aspect: f32) -> f32 {
    // (The bezel and the room for markers round the slab.)
    let clear = 2.0 * (5.0 + MARGIN);
    ((across - clear).max(0.0) * table::tall_for(aspect) + clear).clamp(across * 0.6, across).floor()
}

/// Shows map `name` in `frame` on the sand table a page knows as `id`, in a riveted steel bezel:
/// where its places are, for what the page puts on it (drawn after, so over it). On its flat
/// picture where there is no table; none for a map that cannot be read.
pub fn show(ui: &mut egui::Ui, assets: &Assets, id: &str, name: &str, frame: Rect) -> Option<Placed> {
    let placed = bare(ui, assets, id, name, frame.shrink(5.0))?;
    ui.painter().add(ta_ui::metal::bezel(ui.ctx(), placed.rect, 4.0, true));
    Some(placed)
}

/// [`show`] in the whole of `rect` without a bezel: for a page that puts a frame of its own round it.
pub fn bare(ui: &mut egui::Ui, assets: &Assets, id: &str, name: &str, rect: Rect) -> Option<Placed> {
    let ctx = ui.ctx().clone();
    let picture = map_preview::picture(&ctx, assets, name, rect.width().max(rect.height()))?;
    let shared = tables(&ctx);
    let mut tables = lock(&shared);
    if !tables.live || rect.width() < 40.0 || rect.height() < 40.0 {
        drop(tables);
        return Some(map_preview::bare(ui.painter(), &picture, rect));
    }
    let id = Id::new(("sand_table", id));
    let now = ctx.input(|i| i.time);
    // (Bare ground: what the page puts on it is asked for after it, and so lies over it. Not a
    // stop of the keyboard's: it does nothing a key could want.)
    let response = ui.interact(rect, id.with("ground"), Sense::CLICK | Sense::DRAG);
    let name_of = name.to_ascii_lowercase();
    let size = (rect.width(), rect.height());
    let first = !tables.slots.contains_key(&id);
    if first {
        let pose = Pose { tip: table::FROM_ABOVE, rise: 0.0, ..Pose::default() };
        let sight = Sight::of_card(picture.area, pose, size, MARGIN);
        tables.slots.insert(id, Slot::new(&name_of, now, &picture, pose, sight));
    }
    let reduced = motion::reduced(&ctx);
    // The map's ground: asked for once the map has been on the table a moment, and stood up once
    // the table is drawn (its pipelines made): till then the flat picture lies where it was.
    let changed = tables.slots.get(&id).is_some_and(|s| s.map != name_of);
    if changed && let Some(slot) = tables.slots.get_mut(&id) {
        (slot.map, slot.since, slot.ground) = (name_of.clone(), now, None);
    }
    let since = tables.slots.get(&id).map_or(now, |s| s.since);
    let wanted = tables.slots.get(&id).is_some_and(|s| s.ground.is_none());
    if wanted {
        let read = tables.grounds.iter().any(|(map, _)| *map == name_of);
        if read || now - since >= SETTLE || first || reduced {
            if let Some(ground) = tables.ground(&ctx, assets, name, &name_of)
                && let Some(slot) = tables.slots.get_mut(&id).filter(|s| s.texture.is_some())
            {
                slot.ground = Some((ground, now));
                slot.tipped.get_or_insert(now);
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETTLE - (now - since)));
        }
    }
    let slot = tables.slots.get_mut(&id)?;

    // What the pointer does to it. (Once a frame, however often the frame is laid out.)
    let under = ta_ui::panel::dialog_over(&ctx, ui.layer_id());
    let still = motion::still(&ctx) || under;
    if ctx.current_pass_index() == 0 {
        let dt = (now - slot.seen).clamp(0.0, 0.1) as f32;
        let over = ui.rect_contains_pointer(rect);
        let touch = Touch {
            drag: (response.dragged() && !response.drag_started()).then(|| response.drag_delta().into()),
            let_go: response.drag_stopped().then(|| ctx.input(|i| i.pointer.velocity()).into()),
            over,
            straighten: response.double_clicked(),
        };
        slot.stance.step(dt, touch, still);
        slot.seen = now;
    }
    if response.dragged() {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    } else if response.hovered() {
        ctx.set_cursor_icon(CursorIcon::Grab);
    }
    let along = |from: Option<f64>, len: f32| from.map_or(0.0, |from| motion::progress(now, from, if reduced { 0.0 } else { len }));
    let (tipped, rise) = (along(slot.tipped, TIP_OVER), along(slot.ground.as_ref().map(|g| g.1), RISE));
    slot.pose = slot.stance.pose(motion::in_out_cubic(tipped), motion::smooth(rise));
    slot.sight = match &slot.ground {
        Some((ground, _)) => Sight::of(ground, slot.pose, size, MARGIN),
        None => Sight::of_card(picture.area, slot.pose, size, MARGIN),
    };
    let scale = ctx.pixels_per_point();
    slot.pixels = ((rect.width() * scale).round().clamp(1.0, 4096.0) as u32, (rect.height() * scale).round().clamp(1.0, 4096.0) as u32);
    (slot.rect, slot.flat, slot.asked) = (rect, picture, true);
    // (The next frame: while it is on its way, and for its sway and its water.)
    let coming = slot.texture.as_ref().is_none_or(|t| motion::progress(now, t.2, FADE) < 1.0) || slot.ground.is_none();
    if coming || tipped < 1.0 || rise < 1.0 || slot.stance.moves() {
        ctx.request_repaint();
    } else if !under {
        motion::next_frame(&ctx, std::time::Duration::ZERO);
    }

    // Its picture, coming over the map's flat one lying where the table has it.
    let painter = ui.painter_at(rect.expand(8.0));
    let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let shown = slot.texture.as_ref().map_or(0.0, |t| if reduced { 1.0 } else { motion::progress(now, t.2, FADE) });
    if shown < 1.0 {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(30, 29, 26));
        let corner = |x: f32, z: f32| {
            let (x, y) = slot.sight.at(x, z);
            rect.min + vec2(x, y)
        };
        painter.image(slot.flat.texture.id(), Rect::from_two_pos(corner(0.0, 0.0), corner(slot.flat.area.0, slot.flat.area.1)), whole, Color32::WHITE);
    }
    if let Some((texture, ..)) = &slot.texture {
        painter.image(*texture, rect, whole, Color32::WHITE.gamma_multiply(shown));
    }
    Some(Placed::on_table(rect, slot.flat.area, slot.sight.clone(), motion::smooth(rise), response))
}

/// How a [`window`] looks down on its ground (radians over the level), how it drifts over it (how
/// far it turns to either side, how far round the place it goes, as a share of the map, and how
/// long that takes, seconds), how long its ground takes to come over its flat picture, and how
/// long it is shown before its ground is read (a page passed through reads none).
const WINDOW_TIP: f32 = 0.62;
const WINDOW_TURN: f32 = 0.24;
const WINDOW_ROUND: f32 = 0.025;
const WINDOW_DRIFT: f64 = 52.0;
const WINDOW_FADE: f32 = 0.6;
const WINDOW_SETTLE: f64 = 0.35;

/// What a [`window`] shows: where its places are, for what a page puts on the ground, and how far
/// that ground has come over its flat picture (0..1: what stands on it comes with it).
pub struct Window {
    pub placed: Placed,
    pub shown: f32,
}

/// The part of a map a [`window`] shows: round world `at` (the map's middle, with none), `across` of
/// its longer side wide, put over the words that cover `foot` of it from its foot up (0..1), the
/// map's edges coming at most so far into it (`over`, of half of it: 0 none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub at: Option<(f32, f32)>,
    pub across: f32,
    pub foot: f32,
    pub over: f32,
}

/// A window onto map `name`'s ground, for a card: `part` of it filling `rect`, seen from low over it
/// and drifting slowly over it (still with reduced motion). The same part of its flat picture until
/// its ground is read, or where there is no table. Nothing in it answers to the pointer. None while
/// there is nothing to show yet (or the map cannot be read).
pub fn window(ui: &egui::Ui, assets: &Assets, id: &str, name: &str, rect: Rect, part: Part) -> Option<Window> {
    let Part { at, across, foot, over } = part;
    let ctx = ui.ctx().clone();
    let picture = map_preview::picture_soon(&ctx, assets, name, rect.width() / across.max(0.1))?;
    let now = ctx.input(|i| i.time);
    let under = ta_ui::panel::dialog_over(&ctx, ui.layer_id());
    let still = motion::still(&ctx);
    let place = at.map_or([0.5, 0.5], |(x, z)| [x / picture.area.0, z / picture.area.1]);
    let shared = tables(&ctx);
    let mut tables = lock(&shared);
    let id = Id::new(("sand_table_window", id));
    let key = name.to_ascii_lowercase();
    let (mut texture, mut sight) = (None, None);
    let live = tables.live;
    if live {
        let size = (rect.width(), rect.height());
        let pose = Pose { tip: WINDOW_TIP, near: Some(Near { at: place, across, foot, over }), ..Pose::default() };
        let slot = tables.slots.entry(id).or_insert_with(|| Slot::new(&key, now, &picture, pose, Sight::of_card(picture.area, pose, size, 0.0)));
        if slot.map != key {
            (slot.map, slot.since, slot.ground) = (key.clone(), now, None);
        }
        let (since, wanted) = (slot.since, slot.ground.is_none());
        if wanted && now - since < WINDOW_SETTLE {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(WINDOW_SETTLE - (now - since)));
        } else if wanted
            && let Some(ground) = tables.ground(&ctx, assets, name, &key)
            && let Some(slot) = tables.slots.get_mut(&id)
        {
            slot.ground = Some((ground, now));
        }
        if let Some(slot) = tables.slots.get_mut(&id) {
            if ctx.current_pass_index() == 0 {
                slot.stance.step((now - slot.seen).clamp(0.0, 0.1) as f32, Touch::default(), still || under);
                slot.seen = now;
            }
            if let Some((ground, _)) = &slot.ground {
                let round = std::f64::consts::TAU * slot.stance.clock / WINDOW_DRIFT;
                let (s, c) = if still { (0.0, 0.0) } else { (round.sin() as f32, round.cos() as f32 - 1.0) };
                let near = Near { at: [place[0] + WINDOW_ROUND * s, place[1] + WINDOW_ROUND * c], across, foot, over };
                slot.pose = Pose { turn: WINDOW_TURN * s, near: Some(near), ..pose };
                slot.sight = Sight::of(ground, slot.pose, size, 0.0);
                let scale = ctx.pixels_per_point();
                slot.pixels = ((rect.width() * scale).round().clamp(1.0, 4096.0) as u32, (rect.height() * scale).round().clamp(1.0, 4096.0) as u32);
                (slot.rect, slot.asked) = (rect, true);
                sight = Some(slot.sight.clone());
            }
            slot.flat = picture.clone();
            texture = slot.texture.as_ref().map(|t| (t.0, if motion::reduced(&ctx) { 1.0 } else { motion::progress(now, t.2, WINDOW_FADE) }));
            if !under || texture.is_none_or(|t| t.1 < 1.0) {
                motion::next_frame(&ctx, std::time::Duration::ZERO);
            }
        }
    }
    drop(tables);
    let painter = ui.painter_at(rect);
    // (As much of the flat picture as a card's shape takes of it.)
    let long = picture.area.0.max(picture.area.1);
    let half = vec2(across * long / picture.area.0, across * long * rect.height() / rect.width() / picture.area.1).min(Vec2::splat(1.0)) * 0.5;
    let middle = egui::pos2(place[0].clamp(half.x, 1.0 - half.x), (place[1] + foot * half.y).clamp(half.y, 1.0 - half.y));
    let part = Rect::from_center_size(middle, half * 2.0);
    if texture.is_none_or(|t| t.1 < 1.0) {
        painter.image(picture.texture.id(), rect, part, Color32::WHITE);
    }
    if let Some((texture, shown)) = texture {
        painter.image(texture, rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(shown));
    }
    Some(match sight {
        Some(sight) => Window { placed: Placed::on_table(rect, picture.area, sight, 1.0, ui.interact(rect, id, Sense::hover())), shown: texture.map_or(0.0, |t| t.1) },
        // (The whole picture, of which the window shows a part; on it nothing stands while the
        // ground is still to come.)
        None => {
            let whole = rect.size() / part.size();
            Window { placed: Placed::flat(Rect::from_min_size(rect.min - part.min.to_vec2() * whole, whole), picture.area), shown: if live { 0.0 } else { 1.0 } }
        }
    })
}

impl Tables {
    /// The ground of `map` (`key` its name in lower case) once it is read; asked for the first time
    /// it is wanted.
    fn ground(&mut self, ctx: &Context, assets: &Assets, map: &str, key: &str) -> Option<Arc<Ground>> {
        let reading = match self.grounds.iter().position(|(k, _)| k == key) {
            Some(i) => self.grounds.remove(i).1,
            None => read(ctx, assets, map),
        };
        let reading = match reading {
            Reading::Reading(coming) => match coming.try_recv() {
                Ok(ground) => Reading::Read(Arc::new(ground)),
                Err(mpsc::TryRecvError::Empty) => Reading::Reading(coming),
                Err(mpsc::TryRecvError::Disconnected) => Reading::Unread,
            },
            read => read,
        };
        let ground = if let Reading::Read(ground) = &reading { Some(ground.clone()) } else { None };
        self.grounds.push((key.to_string(), reading));
        if self.grounds.len() > GROUNDS {
            self.grounds.remove(0);
        }
        ground
    }
}

/// Reads a map's ground on a thread of its own. (Not on rayon's: a battle may be loading there, and a worker
/// waiting for a part of that would take this up meanwhile, all of it, and the battle wait for it.)
fn read(ctx: &Context, assets: &Assets, map: &str) -> Reading {
    let (send, coming) = mpsc::channel();
    let (vfs, data, repaint) = (assets.vfs.clone(), assets.data.clone(), ctx.clone());
    // (What its OTA says of its sea: a campaign's map is not among the skirmish's.)
    let told = assets.maps.iter().find(|m| m.name.eq_ignore_ascii_case(map)).map(|m| (m.info.lava_world, m.info.water_does_damage));
    let name = map.to_string();
    let reading = std::thread::Builder::new().name("table's ground".into()).stack_size(16 << 20).spawn(move || {
        let since = std::time::Instant::now();
        let Some(ground) = ta_relief::read(&vfs, &data, &name, told) else { return };
        log::debug!("the ground of {name} for the table in {:.0?}", since.elapsed());
        if send.send(ground).is_ok() {
            repaint.request_repaint();
        }
    });
    if let Err(e) = reading {
        log::warn!("no thread to read {map}'s ground for the table: {e}");
    }
    Reading::Reading(coming)
}

/// A battle's map on the table, handed over to its loading screen: the table and the ground, as far
/// as they are there yet, and where the page it was started from showed them.
pub struct TakenUp {
    maker: Maker,
    ground: Reading,
    /// It on the card already.
    pub laid: Option<Laid>,
    pub from: Option<Stood>,
}

/// Where a page's table stood in its last picture: in which part of the window (points), seen how,
/// its ground risen so far, and the time its water had moved for.
#[derive(Clone, Copy, Debug)]
pub struct Stood {
    pub rect: Rect,
    pub shot: Shot,
    pub rise: f32,
    pub clock: f32,
}

/// Takes the table up from the interface's pages for a battle on `map`: from the page it was started
/// from, where it stood in the last frame, or its pipelines and its ground begun for it. With it the
/// work of making those, where whoever loads the battle is to do it ([`begin`]). None where there is no
/// table (the graphics card refused one, `TA_SAND_TABLE_OFF`).
pub fn take_up(ctx: &Context, device: &wgpu::Device, assets: &Assets, map: &str) -> Option<(TakenUp, Option<Work>)> {
    let shared = tables(ctx);
    let mut tables = lock(&shared);
    if tables.refused || std::env::var_os("TA_SAND_TABLE_OFF").is_some() {
        return None;
    }
    let key = map.to_ascii_lowercase();
    let now = ctx.input(|i| i.time);
    // (The largest in the last frame: a dialog's rather than the page's under it, more often than not.)
    let stood = tables.slots.values_mut().filter(|s| s.map == key && s.ground.is_some() && s.texture.is_some() && now - s.seen < 1e-3);
    let slot = stood.max_by(|a, b| a.rect.area().total_cmp(&b.rect.area()));
    let (from, laid) = slot.map_or((None, None), |slot| {
        let laid = slot.laid.take().filter(|(lying, _)| matches!(lying, Lying::Ground(_))).map(|l| l.1);
        slot.drawn = None;
        (Some(Stood { rect: slot.rect, shot: slot.sight.shot(), rise: slot.sight.rise(), clock: (slot.stance.clock % 3600.0) as f32 }), laid)
    });
    let ground = match tables.grounds.iter().position(|(k, _)| *k == key) {
        Some(i) => tables.grounds.remove(i).1,
        None => read(ctx, assets, map),
    };
    let mut maker = std::mem::take(&mut tables.maker);
    let work = match begin(ctx, device, &mut maker) {
        Ok(work) => work,
        Err(e) => {
            log::warn!("no sand table for the battle's loading screen: {e:#}");
            tables.refused = true;
            return None;
        }
    };
    Some((TakenUp { maker, ground, laid, from }, work))
}

impl TakenUp {
    /// The table and the ground, once both are there; an error when they are not to be had.
    pub fn there(&mut self, ctx: &Context, device: &wgpu::Device) -> anyhow::Result<Option<(&mut SandTable, Arc<Ground>)>> {
        if let Reading::Reading(coming) = &self.ground {
            match coming.try_recv() {
                Ok(ground) => self.ground = Reading::Read(Arc::new(ground)),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.ground = Reading::Unread,
            }
        }
        let mut table = make(ctx, device, &mut self.maker)?;
        if let Some(table) = table.as_mut() { table.tone = light(ctx); }
        match &self.ground {
            Reading::Read(ground) => Ok(table.map(|table| (table, ground.clone()))),
            Reading::Reading(_) => Ok(None),
            Reading::Unread => anyhow::bail!("its ground could not be read"),
        }
    }
}

/// Forgets map `name`'s ground (the map editor saved a new version of it).
pub fn forget(ctx: &Context, name: &str) {
    let shared = tables(ctx);
    let mut tables = lock(&shared);
    tables.grounds.retain(|(map, _)| !map.eq_ignore_ascii_case(name));
    tables.slots.retain(|_, s| !s.map.eq_ignore_ascii_case(name) || s.texture.is_some());
    for slot in tables.slots.values_mut().filter(|s| s.map.eq_ignore_ascii_case(name)) {
        (slot.ground, slot.laid, slot.drawn) = (None, None, None);
    }
}

/// Draws the tables the interface laid out for this frame shows, and lets go of those no page
/// shows any more. Called once a frame, after the interface's own new textures are on the card
/// (a flat picture lies on a table) and before it is drawn.
pub fn draw(ctx: &Context, device: &wgpu::Device, queue: &wgpu::Queue, interface: &mut egui_wgpu::Renderer) {
    let shared = tables(ctx);
    let mut tables = lock(&shared);
    // (`TA_SAND_TABLE_OFF=1`: the flat pictures, to compare.)
    tables.live = !tables.refused && std::env::var_os("TA_SAND_TABLE_OFF").is_none();
    if tables.slots.is_empty() {
        return;
    }
    let now = ctx.input(|i| i.time);
    let Tables { slots, maker, grounds, refused, live } = &mut *tables;
    slots.retain(|_, slot| {
        let kept = *live && now - slot.seen <= KEEP;
        if !kept && let Some((id, ..)) = slot.texture.take() {
            interface.free_texture(&id);
        }
        kept
    });
    if slots.is_empty() {
        (*maker, *grounds) = (Maker::None, Vec::new());
        return;
    }
    let drawn = make(ctx, device, maker).and_then(|table| {
        let Some(table) = table else { return Ok(()) };
        table.tone = light(ctx);
        for slot in slots.values_mut() {
            if std::mem::take(&mut slot.asked) {
                slot.draw(ctx, device, queue, interface, table, now)?;
            }
        }
        Ok(())
    });
    if let Err(e) = drawn {
        log::warn!("no sand table, the maps' flat pictures instead: {e:#}");
        for (_, slot) in slots.drain() {
            if let Some((id, ..)) = slot.texture {
                interface.free_texture(&id);
            }
        }
        (*refused, *live, *maker, *grounds) = (true, false, Maker::None, Vec::new());
        ctx.request_repaint();
    }
}

/// Has the table's pipelines made, unless they are: on a thread of their own where the graphics allow;
/// else (Direct3D 12's compiler makes one thing at a time) the work of making them comes back, for the
/// thread that makes the rest to do. It takes a second or more: not the window's, which would stand still.
fn begin(ctx: &Context, device: &wgpu::Device, maker: &mut Maker) -> anyhow::Result<Option<Work>> {
    let Maker::None = maker else { return Ok(None) };
    let (send, made) = mpsc::channel();
    let (device, repaint) = (device.clone(), ctx.clone());
    let work = move || {
        let _ = send.send(SandTable::new(&device));
        repaint.request_repaint();
    };
    *maker = Maker::Making(made);
    if !table::may_be_made_aside() {
        return Ok(Some(Box::new(work)));
    }
    std::thread::Builder::new().name("sand table".into()).stack_size(16 << 20).spawn(work)?;
    Ok(None)
}

/// The table's pipelines, once they are made ([`begin`]; for a page's table right here, where that asks
/// for it).
fn make<'a>(ctx: &Context, device: &wgpu::Device, maker: &'a mut Maker) -> anyhow::Result<Option<&'a mut SandTable>> {
    if let Some(work) = begin(ctx, device, maker)? {
        work();
    }
    if let Maker::Making(coming) = maker {
        match coming.try_recv() {
            Ok(made) => *maker = Maker::Made(made?),
            Err(mpsc::TryRecvError::Empty) => return Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => anyhow::bail!("its pipelines were not made"),
        }
    }
    Ok(match maker {
        Maker::Made(table) => Some(table),
        _ => None,
    })
}

impl Slot {
    /// A table with map `map` on it from `now`, its flat picture for a start.
    fn new(map: &str, now: f64, flat: &Picture, pose: Pose, sight: Sight) -> Slot {
        Slot { map: map.to_string(), since: now, ground: None, tipped: None, stance: Stance::default(), seen: now, rect: Rect::NOTHING, sight, flat: flat.clone(), pixels: (1, 1), asked: false, texture: None, laid: None, drawn: None, pose }
    }

    /// Draws its picture for the frame just laid out (as it was if nothing has changed).
    fn draw(&mut self, ctx: &Context, device: &wgpu::Device, queue: &wgpu::Queue, interface: &mut egui_wgpu::Renderer, table: &mut SandTable, now: f64) -> anyhow::Result<()> {
        let lying = match &self.ground {
            Some(_) => Lying::Ground(self.map.clone()),
            None => Lying::Card(self.flat.texture.id()),
        };
        let as_drawn = (lying.clone(), self.pixels, self.pose, self.stance.clock, table.tone);
        if self.drawn.as_ref() == Some(&as_drawn) {
            return Ok(());
        }
        if self.laid.as_ref().is_none_or(|(l, _)| *l != lying) {
            let laid = match &self.ground {
                Some((ground, _)) => table.lay(device, queue, ground)?,
                None => {
                    let Some(flat) = interface.texture(&self.flat.texture.id()).and_then(|t| t.texture.as_ref()) else { return Ok(()) };
                    table.card(device, queue, &flat.create_view(&Default::default()), self.flat.area)?
                }
            };
            self.laid = Some((lying, laid));
        }
        let Some((_, laid)) = &self.laid else { return Ok(()) };
        let (width, height) = self.pixels;
        if self.texture.as_ref().is_none_or(|(_, t, _)| (t.texture.width(), t.texture.height()) != self.pixels) {
            let target = table::picture(device, width, height)?;
            let kept = self.texture.take();
            let id = match &kept {
                Some((id, ..)) => {
                    interface.update_egui_texture_from_wgpu_texture(device, &target.view, wgpu::FilterMode::Linear, *id);
                    *id
                }
                None => interface.register_native_texture(device, &target.view, wgpu::FilterMode::Linear),
            };
            self.texture = Some((id, target, kept.map_or(now, |k| k.2)));
        }
        let Some((_, target, _)) = &self.texture else { return Ok(()) };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand table") });
        table.draw(device, queue, &mut encoder, laid, &self.sight, None, target, (self.stance.clock % 3600.0) as f32, None)?;
        queue.submit([encoder.finish()]);
        self.drawn = Some(as_drawn);
        ctx.request_repaint();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame is as tall as its map asks, but never taller than wide nor too low to turn it in.
    #[test]
    fn a_frame_is_as_tall_as_its_map_asks() {
        let tall = [4.0, 2.0, 1.0, 0.5, 0.2].map(|aspect| height_for(320.0, aspect));
        assert!(tall.windows(2).all(|t| t[0] <= t[1]), "{tall:?}");
        assert!(tall[0] == 192.0 && tall[2] > 220.0 && tall[2] < 320.0 && tall[4] == 320.0, "{tall:?}");
        // (No room to speak of, as on a page's first frame: still a frame.)
        assert!(height_for(0.0, 1.0) >= 0.0 && height_for(12.0, 1.0) <= 12.0);
    }

    /// The tables of a context stand in the light of the menu theme it is dressed in, and in TA Reborn's without one.
    #[test]
    fn a_table_is_lit_as_its_page_is() {
        let ctx = Context::default();
        assert_eq!(light(&ctx), Tone::default());
        set_light(&ctx, Some(Color32::from_rgb(90, 160, 255)));
        assert!(light(&ctx) == Tone::of([90, 160, 255]) && light(&ctx) != Tone::default());
        set_light(&ctx, None);
        assert_eq!(light(&ctx), Tone::default());
    }

    /// Where nobody draws the tables (the companion's window, a test), a page shows the flat
    /// picture.
    #[test]
    fn without_a_table_a_page_shows_the_flat_picture() {
        let ctx = Context::default();
        assert!(!lock(&tables(&ctx)).live);
    }
}
