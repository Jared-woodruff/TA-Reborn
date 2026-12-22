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

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};

use egui::{Color32, Context, CursorIcon, Id, Rect, Sense, TextureId, Vec2, vec2};
use ta_formats::gaf::Gaf;
use ta_formats::tnt::{CELL_SIZE, TntMap};
use ta_render::Fluid;
use ta_render::sand_table::{self as table, Ground, Growth, Laid, Near, Pose, SandTable, Sight};
use ta_ui::motion;

use crate::features::{Kind, Painting, kind_of};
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
/// A whole sway, out to both sides and back (seconds).
const SWAY: f64 = 26.0;
/// Clear round the slab, for the page's markers at the map's edge.
const MARGIN: f32 = 20.0;
/// How far a point's drag turns the table and tips it (radians).
const TURN: f32 = 0.0085;
const TIP: f32 = 0.0055;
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
    sight: Sight,
    flat: Picture,
    pixels: (u32, u32),
    asked: bool,
    /// On the card: its picture and what the interface knows it by, since when; what lies on it;
    /// and how it was last drawn.
    texture: Option<(TextureId, ta_render::util::Target, f64)>,
    laid: Option<(Lying, Laid)>,
    drawn: Option<(Lying, (u32, u32), Pose, f64)>,
    pose: Pose,
}

/// What lies on a table: a map's ground, or its flat picture's texture.
#[derive(Clone, Debug, PartialEq)]
enum Lying {
    Ground(String),
    Card(TextureId),
}

/// How a table stands: how the player has turned and tipped it, and its sway.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stance {
    turn: f32,
    tip: f32,
    /// Turning and tipping on after it was let go (radians a second).
    spin: Vec2,
    /// Being set straight (a double click).
    straightening: bool,
    /// How far its sway has eased to a stop (1: it holds still), and the sway's own time.
    calm: f32,
    sway: f64,
    /// The time its water has moved for.
    clock: f64,
}

/// What the pointer did to a table this frame.
#[derive(Clone, Copy, Debug, Default)]
struct Touch {
    /// Dragged this far (points), or held still.
    drag: Option<Vec2>,
    /// Let go, moving so fast (points a second).
    let_go: Option<Vec2>,
    /// The pointer rests on it, or on something the page put on it.
    over: bool,
    straighten: bool,
}

impl Default for Stance {
    fn default() -> Self {
        Stance { turn: 0.0, tip: table::TIP, spin: Vec2::ZERO, straightening: false, calm: 0.0, sway: 0.0, clock: 0.0 }
    }
}

impl Stance {
    /// `dt` seconds on, with what the pointer did; `still`: nothing moves by itself.
    fn step(&mut self, dt: f32, touch: Touch, still: bool) {
        if let Some(by) = touch.drag {
            self.turn_by(by);
            (self.spin, self.straightening) = (Vec2::ZERO, false);
        } else if let Some(speed) = touch.let_go.filter(|_| !still) {
            // (No faster than a turn and a half a second, and not at all from a hand at rest.)
            self.spin = if speed.length() < 40.0 { Vec2::ZERO } else { speed.clamp(vec2(-1100.0, -500.0), vec2(1100.0, 500.0)) };
        }
        if touch.straighten {
            (self.spin, self.straightening) = (Vec2::ZERO, true);
        }
        if self.straightening {
            // (The short way round.)
            self.turn = (self.turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let k = if still { 1.0 } else { 1.0 - (-dt * 9.0).exp() };
            self.turn -= self.turn * k;
            self.tip += (table::TIP - self.tip) * k;
            if self.turn.abs() < 1e-3 && (self.tip - table::TIP).abs() < 1e-3 {
                (self.turn, self.tip, self.straightening) = (0.0, table::TIP, false);
            }
        }
        if self.spin != Vec2::ZERO {
            self.turn_by(self.spin * dt);
            self.spin *= (-dt * 4.2).exp();
            if self.spin.length() < 3.0 {
                self.spin = Vec2::ZERO;
            }
        }
        // Held still under the pointer, taken up again once it has gone.
        let calm = if touch.over || touch.drag.is_some() { 1.0 } else { 0.0 };
        self.calm += (calm - self.calm) * (1.0 - (-dt * if calm > 0.5 { 6.0 } else { 1.6 }).exp());
        if !still {
            self.sway += (dt * (1.0 - self.calm)) as f64;
            self.clock += dt as f64;
        }
    }

    fn turn_by(&mut self, by: Vec2) {
        self.turn += by.x * TURN;
        self.tip = (self.tip + by.y * TIP).clamp(table::TIPS.0, table::TIPS.1);
    }

    /// Whether it moves by itself.
    fn moves(&self) -> bool {
        self.straightening || self.spin != Vec2::ZERO
    }

    /// How it stands, tipped over so far from straight above (`tipped`, 0..1), its ground risen so
    /// far.
    fn pose(&self, tipped: f32, rise: f32) -> Pose {
        let tip = motion::lerp(table::FROM_ABOVE, self.tip, tipped);
        let sway = table::sway(tip) * (std::f64::consts::TAU * self.sway / SWAY).sin() as f32;
        // (Turned as far as it is tipped: from straight above it is its flat picture, north up.)
        let turn = self.turn * tipped;
        Pose { turn: turn + sway, framed: turn, tip, rise, near: None }
    }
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
    let ctx = ui.ctx().clone();
    let rect = frame.shrink(5.0);
    let picture = map_preview::picture(&ctx, assets, name, rect.width().max(rect.height()))?;
    let shared = tables(&ctx);
    let mut tables = lock(&shared);
    if !tables.live || rect.width() < 40.0 || rect.height() < 40.0 {
        drop(tables);
        return Some(map_preview::show(ui.painter(), &picture, frame));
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
            drag: (response.dragged() && !response.drag_started()).then(|| response.drag_delta()),
            let_go: response.drag_stopped().then(|| ctx.input(|i| i.pointer.velocity())),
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
    slot.flat = picture;
    slot.asked = true;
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
    painter.add(ta_ui::metal::bezel(rect, 4.0, true));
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
                slot.asked = true;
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

/// Reads a map's ground on a worker.
fn read(ctx: &Context, assets: &Assets, map: &str) -> Reading {
    let (send, coming) = mpsc::channel();
    let (vfs, data, repaint) = (assets.vfs.clone(), assets.data.clone(), ctx.clone());
    // (What its OTA says of its sea: a campaign's map is not among the skirmish's.)
    let told = assets.maps.iter().find(|m| m.name.eq_ignore_ascii_case(map)).map(|m| (m.info.lava_world, m.info.water_does_damage));
    let name = map.to_string();
    rayon::spawn(move || {
        let Some(map) = vfs.read_opt(&format!("maps/{name}.tnt")).and_then(|b| TntMap::parse(&b).ok()) else { return };
        let (lava, acid) = told.or_else(|| {
            let ota = vfs.read_opt(&format!("maps/{name}.ota"))?;
            let info = ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&ota));
            Some((info.lava_world, info.water_does_damage))
        }).unwrap_or_default();
        // (As a battle has it: see `Game::start`.)
        let fluid = |painted: Fluid| match painted {
            Fluid::Water if lava => Fluid::Lava,
            Fluid::Water if acid => Fluid::Acid,
            painted => painted,
        };
        let ground = Ground::read(&map, &data.palette, fluid, &growth(&map, &data, &vfs));
        if send.send(ground).is_ok() {
            repaint.request_repaint();
        }
    });
    Reading::Reading(coming)
}

/// The trees and rocks standing on `map`, each kind told by its painting as the battle's 3D ones
/// are, in its painting's colours.
fn growth(map: &TntMap, data: &ta_data::GameData, vfs: &ta_vfs::Vfs) -> Vec<Growth> {
    let mut gafs: HashMap<String, Option<Gaf>> = HashMap::new();
    let mut looks = |name: &String| -> Option<(Growth, (u32, u32))> {
        let def = &data.features[data.feature_id(name)?];
        if def.is_metal_deposit() || def.geothermal || def.filename.is_empty() {
            return None;
        }
        let file = def.filename.to_ascii_lowercase();
        let gaf = gafs.entry(file).or_insert_with_key(|file| vfs.read_opt(&format!("anims/{file}.gaf")).and_then(|b| Gaf::parse(&b).ok())).as_ref()?;
        let p = gaf.entry(&def.seq_name)?.frames.first().and_then(|f| Painting::of(f, &data.palette))?;
        // (How it comes to a point, how much of its painted height it stands, and its colour.)
        let (point, tall, colour) = match kind_of(def, &p, None)? {
            Kind::Conifer | Kind::Tropical | Kind::JungleTall => (1.0, 0.85, p.crown_lit),
            Kind::Broadleaf | Kind::JungleCanopy | Kind::Tuber => (0.5, 0.75, p.crown_lit),
            Kind::Bush | Kind::Fern => (0.5, 0.45, p.crown_lit),
            Kind::Spire | Kind::Pillar | Kind::Hoodoos | Kind::Shards | Kind::Crystal | Kind::Node => (0.8, 0.9, p.all_lit),
            Kind::Boulder | Kind::Ice | Kind::Gasbag | Kind::Dome | Kind::Optimizer => (0.0, 0.6, p.all_lit),
            _ => return None,
        };
        Some((Growth { at: [0.0; 2], across: p.width, high: p.above.max(6.0) * tall, colour, point }, (def.footprint_x, def.footprint_z)))
    };
    let kinds: Vec<Option<(Growth, (u32, u32))>> = map.feature_names.iter().map(&mut looks).collect();
    let cell = CELL_SIZE as f32;
    map.features
        .iter()
        .enumerate()
        .filter_map(|(i, &f)| {
            let (look, (w, h)) = kinds.get(f as usize).copied().flatten()?;
            let (x, z) = ((i as u32 % map.width) as f32, (i as u32 / map.width) as f32);
            Some(Growth { at: [(x + w as f32 / 2.0) * cell, (z + h as f32 / 2.0) * cell], ..look })
        })
        .collect()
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

/// The table's pipelines, once they are made: on a thread of their own where the graphics allow.
fn make<'a>(ctx: &Context, device: &wgpu::Device, maker: &'a mut Maker) -> anyhow::Result<Option<&'a mut SandTable>> {
    if let Maker::None = maker {
        if table::may_be_made_aside() {
            let (send, made) = mpsc::channel();
            let (device, repaint) = (device.clone(), ctx.clone());
            std::thread::Builder::new().name("sand table".into()).stack_size(16 << 20).spawn(move || {
                let _ = send.send(SandTable::new(&device));
                repaint.request_repaint();
            })?;
            *maker = Maker::Making(made);
        } else {
            *maker = Maker::Made(SandTable::new(device)?);
        }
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
        Slot { map: map.to_string(), since: now, ground: None, tipped: None, stance: Stance::default(), seen: now, sight, flat: flat.clone(), pixels: (1, 1), asked: false, texture: None, laid: None, drawn: None, pose }
    }

    /// Draws its picture for the frame just laid out (as it was if nothing has changed).
    fn draw(&mut self, ctx: &Context, device: &wgpu::Device, queue: &wgpu::Queue, interface: &mut egui_wgpu::Renderer, table: &mut SandTable, now: f64) -> anyhow::Result<()> {
        let lying = match &self.ground {
            Some(_) => Lying::Ground(self.map.clone()),
            None => Lying::Card(self.flat.texture.id()),
        };
        let as_drawn = (lying.clone(), self.pixels, self.pose, self.stance.clock);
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
        table.draw(device, queue, &mut encoder, laid, &self.sight, target, (self.stance.clock % 3600.0) as f32, None)?;
        queue.submit([encoder.finish()]);
        self.drawn = Some(as_drawn);
        ctx.request_repaint();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Dragging turns and tips it no further than it goes; let go in motion it turns on and comes
    /// to rest; a double click sets it straight, the short way round.
    #[test]
    fn the_pointer_turns_and_tips_it() {
        let mut s = Stance::default();
        s.step(DT, Touch { drag: Some(vec2(100.0, 0.0)), over: true, ..Touch::default() }, false);
        assert!((s.turn - 100.0 * TURN).abs() < 1e-6 && s.tip == table::TIP);
        for _ in 0..50 {
            s.step(DT, Touch { drag: Some(vec2(0.0, 40.0)), over: true, ..Touch::default() }, false);
        }
        assert_eq!(s.tip, table::TIPS.1, "no further than nearly straight above");
        let at = s.turn;
        s.step(DT, Touch { let_go: Some(vec2(600.0, 0.0)), over: true, ..Touch::default() }, false);
        assert!(s.moves() && s.turn > at);
        for _ in 0..300 {
            s.step(DT, Touch::default(), false);
        }
        assert!(!s.moves() && s.turn > at + 0.5, "come to rest further round: {}", s.turn - at);
        s.turn = 3.0 * std::f32::consts::PI + 0.4;
        s.step(DT, Touch { straighten: true, ..Touch::default() }, false);
        assert!(s.turn < 0.0, "the short way: {}", s.turn);
        for _ in 0..300 {
            s.step(DT, Touch::default(), false);
        }
        assert_eq!((s.turn, s.tip, s.moves()), (0.0, table::TIP, false));
    }

    /// A frame is as tall as its map asks, but never taller than wide nor too low to turn it in.
    #[test]
    fn a_frame_is_as_tall_as_its_map_asks() {
        let tall = [4.0, 2.0, 1.0, 0.5, 0.2].map(|aspect| height_for(320.0, aspect));
        assert!(tall.windows(2).all(|t| t[0] <= t[1]), "{tall:?}");
        assert!(tall[0] == 192.0 && tall[2] > 220.0 && tall[2] < 320.0 && tall[4] == 320.0, "{tall:?}");
        // (No room to speak of, as on a page's first frame: still a frame.)
        assert!(height_for(0.0, 1.0) >= 0.0 && height_for(12.0, 1.0) <= 12.0);
    }

    /// It sways by itself, comes to a stop under the pointer, and never moves by itself with
    /// reduced motion (nor turns on after a drag).
    #[test]
    fn it_holds_still_under_the_pointer_and_with_reduced_motion() {
        let mut s = Stance::default();
        for _ in 0..240 {
            s.step(DT, Touch::default(), false);
        }
        let swayed = s.pose(1.0, 1.0);
        assert!(swayed.turn != swayed.framed && (swayed.turn - swayed.framed).abs() <= table::sway(table::TIP) + 1e-6);
        for _ in 0..120 {
            s.step(DT, Touch { over: true, ..Touch::default() }, false);
        }
        let held = s.pose(1.0, 1.0).turn;
        s.step(DT, Touch { over: true, ..Touch::default() }, false);
        assert!((s.pose(1.0, 1.0).turn - held).abs() < 1e-5, "still under the pointer");
        let mut calm = Stance::default();
        for _ in 0..240 {
            calm.step(DT, Touch { let_go: Some(vec2(900.0, 0.0)), ..Touch::default() }, true);
        }
        assert_eq!((calm.pose(1.0, 1.0).turn, calm.clock, calm.moves()), (0.0, 0.0, false));
        calm.step(DT, Touch { drag: Some(vec2(10.0, 0.0)), ..Touch::default() }, true);
        assert!(calm.turn > 0.0, "it can still be turned by hand");
        calm.step(DT, Touch { straighten: true, ..Touch::default() }, true);
        assert_eq!(calm.turn, 0.0, "straight at once");
    }

    /// Before it is tipped it is the flat picture's own view: north up, from straight above,
    /// whatever the player had turned it to and however long it has swayed.
    #[test]
    fn it_begins_as_the_flat_picture() {
        let s = Stance { turn: 1.0, sway: 5.0, ..Stance::default() };
        assert_eq!(s.pose(0.0, 0.0), Pose { tip: table::FROM_ABOVE, rise: 0.0, ..Pose::default() });
        assert_eq!(s.pose(1.0, 1.0).tip, table::TIP);
    }

    /// Where nobody draws the tables (the companion's window, a test), a page shows the flat
    /// picture.
    #[test]
    fn without_a_table_a_page_shows_the_flat_picture() {
        let ctx = Context::default();
        assert!(!lock(&tables(&ctx)).live);
    }
}
