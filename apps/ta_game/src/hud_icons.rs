//! The modern HUD's order and state buttons and their icons. The icons are original art drawn by
//! `tools/hud/icons.py`: each glyph die-stamped with a bevel lit from the top left, in an atlas
//! with a row for each size the interface may draw it at (egui's wgpu renderer has no
//! mipmaps), so a glyph is drawn from the row nearest its size on screen, on whole pixels.

use egui::{Align, Color32, Context, CursorIcon, Id, Painter, Pos2, Rect, Response, Sense, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};
use ta_ui::metal::{self, Slab};

use crate::theme::*;

/// What an order or state button shows. (The order of the atlas's cells: `tools/hud/icons.py`'s
/// GLYPHS.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Stop,
    /// TA's MOVE: an arrow on its way.
    Move,
    Attack,
    Fight,
    Patrol,
    Guard,
    Capture,
    /// TA's REPAIR: a wrench.
    Repair,
    /// TA's LOAD: an arrow up into a crate (UNLOAD's the other way).
    Load,
    Unload,
    Resurrect,
    Reclaim,
    DGun,
    /// The fire orders, of rounds (a sight is ATTACK's): one struck through, one gone out for one come
    /// in, three abreast.
    HoldFire,
    ReturnFire,
    FireAtWill,
    /// The move orders: a pin, out and back, every way.
    HoldPosition,
    Maneuver,
    Roam,
    Cloaked,
    Visible,
    /// On/off (metal makers, radar, shields...).
    Power,
    SelfDestruct,
    /// Extractors over an area: a dashed ring around a small extractor.
    AreaMex,
    /// Perspective: an eye with a sight for its pupil.
    Perspective,
    /// The radial menu's: a crane (what a builder builds), an "i" (information), the way back, the
    /// rest of the choices, and an X (leave it).
    Build,
    Info,
    Back,
    More,
    Cancel,
    /// A constructor's duty: a cog, work that goes on by itself.
    Duty,
    /// A factory's queue: a crate on a belt, on its way out.
    Queue,
    /// Upgrade in place: a building raised a tier, two chevrons over it.
    Upgrade,
    /// Teleport: a broken ring where it leaves, a whole one where it comes, a dotted arc between.
    Teleport,
    /// Fire orders set differently across the selection: a round, and the outline of one.
    MixedFire,
    /// Formation: a block of units in rows under a forward chevron (moving together).
    Formation,
    /// Free movement: circles scattered, each its own way.
    FreeMovement,
    /// Move orders set differently: a pin, and an arrow off from it; and formation: some units in
    /// rows, some scattered.
    MixedMove,
    MixedFormation,
    /// A switch's two places, as every machine's are marked: off, a ring; on, a bar.
    SwitchOff,
    SwitchOn,
    /// A transport told neither to load nor to unload: a crate, shut. And transports told different
    /// things: one shut and one open.
    Carry,
    MixedLoad,
}

#[cfg(test)]
impl Glyph {
    /// Every glyph, in the atlas's order.
    pub const ALL: [Glyph; 43] = [
        Glyph::Stop, Glyph::Move, Glyph::Attack, Glyph::Fight, Glyph::Patrol, Glyph::Guard, Glyph::Capture, Glyph::Repair, Glyph::Load, Glyph::Unload,
        Glyph::Resurrect, Glyph::Reclaim, Glyph::DGun, Glyph::HoldFire, Glyph::ReturnFire, Glyph::FireAtWill, Glyph::HoldPosition, Glyph::Maneuver,
        Glyph::Roam, Glyph::Cloaked, Glyph::Visible, Glyph::Power, Glyph::SelfDestruct, Glyph::AreaMex, Glyph::Perspective,
        Glyph::Build, Glyph::Info, Glyph::Back, Glyph::More, Glyph::Cancel, Glyph::Duty, Glyph::Queue, Glyph::Upgrade, Glyph::Teleport, Glyph::MixedFire,
        Glyph::Formation, Glyph::FreeMovement, Glyph::MixedMove, Glyph::MixedFormation, Glyph::SwitchOff, Glyph::SwitchOn, Glyph::Carry, Glyph::MixedLoad,
    ];
}

/// The atlas: `tools/hud/icons.py` writes it (and its SIZES and PAD are these).
const ATLAS: &[u8] = include_bytes!("../hud/icons.png");
const SIZES: [u32; 10] = [14, 16, 18, 20, 24, 28, 32, 40, 48, 64];
const PAD: u32 = 2;

fn atlas(ctx: &Context) -> Option<TextureHandle> {
    let id = Id::new("hud_icons::atlas");
    if let Some(texture) = ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id)) {
        return texture;
    }
    let texture = image::load_from_memory(ATLAS).ok().map(|img| {
        let img = img.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        ctx.load_texture("hud_icons", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), TextureOptions::LINEAR)
    });
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// The atlas's texture, once a glyph has been drawn in `ctx`.
pub fn texture(ctx: &Context) -> Option<egui::TextureId> {
    ctx.data(|d| d.get_temp::<Option<TextureHandle>>(Id::new("hud_icons::atlas"))).flatten().map(|texture| texture.id())
}

/// Where a glyph of `size` pixels lies in the atlas (its row's top left).
fn cell(glyph: Glyph, row: usize) -> (u32, u32) {
    let y = SIZES[..row].iter().map(|s| s + 2 * PAD).sum::<u32>() + PAD;
    (glyph as u32 * (SIZES[row] + 2 * PAD) + PAD, y)
}

/// Paints `glyph` in `color` centred in `r` (square), from the atlas row nearest its size on
/// screen; within a fifth of it, at that row's own size, on whole pixels, so it stays sharp.
pub fn paint(painter: &Painter, r: Rect, glyph: Glyph, color: Color32) {
    let Some(texture) = atlas(painter.ctx()) else { return };
    let ppp = painter.ctx().pixels_per_point();
    let want = r.width().min(r.height()) * ppp;
    let row = (0..SIZES.len()).min_by(|&a, &b| (SIZES[a] as f32 / want).ln().abs().total_cmp(&(SIZES[b] as f32 / want).ln().abs())).unwrap_or(0);
    let px = SIZES[row] as f32;
    let (x, y) = cell(glyph, row);
    let [w, h] = texture.size();
    let uv = Rect::from_min_size(pos2(x as f32 / w as f32, y as f32 / h as f32), vec2(px / w as f32, px / h as f32));
    let side = if (px / want - 1.0).abs() <= 0.2 { px / ppp } else { want / ppp };
    let min = ((r.center() - Vec2::splat(side / 2.0)) * ppp).round() / ppp;
    painter.image(texture.id(), Rect::from_min_size(min, Vec2::splat(side)), uv, color);
}

/// [`paint`] with the dark edge below and to the right that TA's lettering has.
fn stamped(painter: &Painter, r: Rect, glyph: Glyph, color: Color32) {
    paint(painter, r.translate(Vec2::splat(1.0)), glyph, Color32::from_black_alpha(170));
    paint(painter, r, glyph, color);
}

/// The colour a glyph is stamped in on a button of `kind`: lit, the buttons' lettering made brighter
/// (TA Reborn's bright cream, or as a theme moved its `button_text`).
fn ink(kind: Slab, hot: f32, active: bool) -> Color32 {
    if active {
        retinted(CREAM_BRIGHT, Palette::REBORN.button_text, pal().button_text)
    } else if kind == Slab::Plate {
        crate::hud_skin::plate_ink(true, hot)
    } else {
        kind.text(hot)
    }
}

/// The room at a button's foot its keycap takes (points), and how tall a button has room for one under its glyph.
const KEY_BAND: f32 = 13.0;
const KEY_ROOM: f32 = 36.0;

/// The light of an order just given, over its button's plate and under its glyph (`flash` 1, fading
/// to 0): what the click or the key did, seen where it was done. Dimmer with REDUCED FLASHES.
fn flashed(painter: &Painter, rect: Rect, flash: f32) {
    if flash <= 0.0 {
        return;
    }
    let flash = if ta_ui::motion::reduced_flashes(painter.ctx()) { 0.4 * flash } else { flash };
    let light = pal().live_bright;
    painter.rect_filled(rect.shrink(1.0), 0.0, light.gamma_multiply(0.36 * flash));
    painter.rect_stroke(rect.shrink(0.5), 0.0, egui::Stroke::new(1.5, light.gamma_multiply(flash)), egui::StrokeKind::Inside);
}

/// An order button `size` large, a worn plate: its glyph stamped above, and below it the key that gives
/// the order on a small keycap ("F", or "ALT F" for Alt+F), so the keys are learnt by looking; on a small
/// plate the letters alone, in its corner ([`corner_key`]). While the order waits for its click it is lit
/// glass with a lamp instead; `flash` lights it as the order is given ([`flashed`]).
pub fn order_button(ui: &mut Ui, glyph: Glyph, active: bool, key: &str, size: Vec2, flash: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = if response.hovered() { 1.0 } else { 0.0 };
        let kind = if active { Slab::Main } else { Slab::Plate };
        let painter = ui.painter();
        painter.add(metal::slab_slim(ui.ctx(), rect, kind, hot, !active && response.is_pointer_button_down_on()));
        flashed(painter, rect, flash);
        let color = ink(kind, hot, active || flash > 0.5);
        if rect.height() >= KEY_ROOM {
            // (In the middle of the room over its key, as large as that lets it be.)
            let over = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - KEY_BAND + 1.0));
            let side = (over.height() * 0.76).min(over.width() - 10.0).clamp(16.0, 28.0);
            stamped(painter, Rect::from_center_size(over.center() + vec2(0.0, 0.5), Vec2::splat(side)), glyph, color);
            keycap(painter, pos2(rect.center().x, rect.bottom() - 7.5), Align::Center, key, active, rect.width() - 3.0);
        } else {
            let side = (rect.width().min(rect.height()) - 8.0).clamp(14.0, 20.0);
            stamped(painter, Rect::from_center_size(rect.center() - vec2(1.5, 2.5), Vec2::splat(side)), glyph, color);
            corner_key(painter, rect, key, active);
        }
        if active {
            painter.add(metal::lamp(rect.right_top() + vec2(-7.0, 7.0), 2.2, pal().live, 1.0));
        }
    }
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A key as a small keycap at `at` (its middle there, or its right edge): its last key bright, the
/// modifiers before it small ("ALT F"), within `room` points. They go closer and smaller where they
/// need more ("CTRL R"), and where that is not enough a "+" stands for them: Ctrl+Alt+R is not R.
/// How wide it is (no cap, for a key of many letters or none: 0).
fn keycap(painter: &Painter, at: Pos2, align: Align, key: &str, lit: bool, room: f32) -> f32 {
    let Some(Cap { main, mods, gap, lettering, width, bright, dim }) = Cap::lettered(painter, key, lit, room) else { return 0.0 };
    let cap = Rect::from_center_size(if align == Align::Max { at - vec2(width / 2.0, 0.0) } else { at }, vec2(width, 11.0));
    // A dark recess with a lighter lip below, as a key sunk into the plate.
    painter.rect_filled(cap.translate(vec2(0.0, 1.0)), 0.0, Color32::from_white_alpha(14));
    painter.rect_filled(cap, 0.0, if lit { pal().live_deep } else { Color32::from_black_alpha(150) });
    painter.rect_stroke(cap, 0.0, egui::Stroke::new(1.0, Color32::from_black_alpha(200)), egui::StrokeKind::Inside);
    let mut x = cap.left() + (width - lettering) / 2.0;
    if let Some(m) = mods {
        let (mw, mh) = (m.size().x, m.size().y);
        painter.galley(pos2(x, cap.center().y - mh / 2.0 + 0.5), m, dim);
        x += mw + gap;
    }
    let mh = main.size().y;
    painter.galley(pos2(x, cap.center().y - mh / 2.0), main, bright);
    width
}

/// A small plate's key in its lower right corner, rimmed so that it reads over the glyph's foot: a cap would hide that.
fn corner_key(painter: &Painter, plate: Rect, key: &str, lit: bool) {
    let Some(Cap { main, mods, gap, lettering, bright, dim, .. }) = Cap::lettered(painter, key, lit, plate.width() - 1.0) else { return };
    let mut x = plate.right() - 2.5 - lettering;
    // (Their feet on one line.)
    let foot = |letters: &egui::Galley| plate.bottom() - 3.0 - metal::cap_band(letters).1;
    if let Some(m) = mods {
        let wide = m.size().x;
        metal::outlined(painter, pos2(x, foot(&m)), m, dim);
        x += wide + gap;
    }
    metal::outlined(painter, pos2(x, foot(&main)), main, bright);
}

/// A [`keycap`]'s lettering: the key's, its modifiers' and the gap between them, how wide those are
/// together and the cap round them, and the colours of the two.
struct Cap {
    main: std::sync::Arc<egui::Galley>,
    mods: Option<std::sync::Arc<egui::Galley>>,
    gap: f32,
    lettering: f32,
    width: f32,
    bright: Color32,
    dim: Color32,
}

impl Cap {
    fn lettered(painter: &Painter, key: &str, lit: bool, room: f32) -> Option<Cap> {
        let mut parts: Vec<String> = key.split('+').map(|p| p.trim().to_uppercase()).filter(|p| !p.is_empty()).collect();
        let last = parts.pop().filter(|last| last.chars().count() <= 4)?;
        // (Lit, in green; else in the buttons' lettering: TA Reborn's, or as a theme moved it.)
        let p = pal();
        let lettered = |colour: Color32| retinted(colour, Palette::REBORN.button_text, p.button_text);
        let bright = if lit { p.live_bright } else { lettered(Color32::from_rgb(222, 218, 186)) };
        // (The modifier in a size and tone to read at a glance: Alt+F is not F.)
        let dim = if lit { p.live } else { lettered(Color32::from_rgb(190, 187, 154)) };
        // The modifiers' lettering and the key's, the gap between them and the room at the two ends, the
        // largest first.
        const CAPS: [[f32; 4]; 3] = [[7.5, 9.5, 2.0, 6.0], [6.75, 9.5, 1.5, 4.0], [6.0, 9.0, 1.0, 3.0]];
        let laid_out = |mods: &str, [small, large, gap, ends]: [f32; 4]| {
            let main = painter.layout_no_wrap(last.clone(), strong(large), bright);
            let mods = (!mods.is_empty()).then(|| painter.layout_no_wrap(mods.to_string(), strong(small), dim));
            let lettering = main.size().x + mods.as_ref().map_or(0.0, |m| m.size().x + gap);
            (main, mods, gap, lettering, lettering + ends)
        };
        let written = parts.join(" ");
        let (main, mods, gap, lettering, width) =
            CAPS.into_iter().map(|sizes| laid_out(&written, sizes)).find(|(.., width)| *width <= room).unwrap_or_else(|| laid_out(if written.is_empty() { "" } else { "+" }, CAPS[0]));
        Some(Cap { main, mods, gap, lettering, width: width.max(14.0), bright, dim })
    }
}

/// A state button's lamp: out; half lit, the button a plate still (a selection set both ways:
/// switches some on and some off); or lit, the button's glass with it (a cloak that is on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Out,
    Half,
    Lit,
}

impl Lamp {
    pub fn of(lit: bool, mixed: bool) -> Lamp {
        if lit {
            Lamp::Lit
        } else if mixed {
            Lamp::Half
        } else {
            Lamp::Out
        }
    }

    /// How bright the lamp burns (0 out, 1 lit).
    fn glow(self) -> f32 {
        match self {
            Lamp::Out => 0.0,
            Lamp::Half => 0.45,
            Lamp::Lit => 1.0,
        }
    }
}

/// A standing order as a button with its glyph, `size` large; what it is set to on the pointer.
/// `lamp` lit makes it lit glass (a cloak that is on), half lit shows it half on (some of the
/// selection on); `warn` puts a red light behind it (a countdown running); `steps`, which of how many
/// settings it is at (a bit each: a mixed selection lights each of its own), as a column of lamps
/// at its right. `key`, the key that changes it, on a keycap along its foot (none: the glyph has
/// the button to itself); `flash` lights it as it changes ([`flashed`]).
#[allow(clippy::too_many_arguments)]
pub fn stance_button(ui: &mut Ui, glyph: Glyph, size: Vec2, lamp: Lamp, warn: bool, steps: Option<(u8, u8)>, key: &str, flash: f32) -> Response {
    let lit = lamp == Lamp::Lit;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        // (Danger's glass is red as if pointed at: it is alight for as long as the countdown runs.)
        let hot = if response.hovered() || warn { 1.0 } else { 0.0 };
        let kind = if warn { Slab::Danger } else if lit { Slab::Main } else { Slab::Plate };
        let painter = ui.painter();
        painter.add(metal::slab_slim(ui.ctx(), rect, kind, hot, kind == Slab::Plate && response.is_pointer_button_down_on()));
        flashed(painter, rect, flash);
        // (Its key along its foot: the glyph and the lamps in the room over it.)
        let keyed = !key.is_empty() && rect.height() >= 28.0;
        let over = if keyed { Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - KEY_BAND + 1.0)) } else { rect };
        let c = over.center() + vec2(if steps.is_some() { -3.0 } else { 0.0 }, if keyed { 0.5 } else { 0.0 });
        let side = (over.height() - if keyed { 4.0 } else { 8.0 }).clamp(14.0, 18.0);
        stamped(painter, Rect::from_center_size(c, Vec2::splat(side)), glyph, ink(kind, hot, lit || flash > 0.5));
        if let Some((lit, of)) = steps {
            let spacing = ((over.height() - if keyed { 4.0 } else { 8.0 }) / f32::from(of.max(1))).min(6.0);
            let first = over.center().y + if keyed { 0.5 } else { 0.0 } - spacing * f32::from(of.saturating_sub(1)) / 2.0;
            for k in 0..of {
                painter.add(metal::lamp(pos2(rect.right() - 5.0, first + spacing * f32::from(k)), 1.7, pal().live, if lit & 1 << k != 0 { 1.0 } else { 0.0 }));
            }
        } else if lamp != Lamp::Out {
            painter.add(metal::lamp(rect.right_top() + vec2(-7.0, 7.0), 2.2, pal().live, lamp.glow()));
        }
        if keyed {
            keycap(painter, pos2(rect.center().x, rect.bottom() - 7.0), Align::Center, key, lit, rect.width() - 3.0);
        }
    }
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// What a standing order's plate keeps from its left end, and the slot of its `lamps` at its right end.
const PLATE_PAD: f32 = 9.0;
fn lamp_slot(rect: Rect, lamps: u8) -> Rect {
    let (tall, lamp) = ((rect.height() * 0.46).round(), 8.0);
    let wide = f32::from(lamps.max(1)) * (lamp + 1.0) + 3.0;
    Rect::from_center_size(pos2(rect.right() - PLATE_PAD - wide / 2.0, rect.center().y), vec2(wide, tall))
}

/// How much room the words of a [`standing_plate`] have on one so large with so many lamps.
pub fn standing_room(width: f32, tall: f32, lamps: u8) -> f32 {
    lamp_slot(Rect::from_min_size(Pos2::ZERO, vec2(width, tall)), lamps).left() - PLATE_PAD - 6.0
}

/// A standing order's plate over `rect`: what it is set to, in letters `size` points high, and a lamp for each of its
/// settings at its right end, those it is at alight (`lit`, a bit each, of so many). `flash` lights it as it changes.
pub fn standing_plate(ui: &mut Ui, rect: Rect, id: Id, words: &str, size: f32, (lit, of): (u8, u8), flash: f32) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, words));
    if ui.is_rect_visible(rect) {
        let (hot, down) = (if response.hovered() { 1.0 } else { 0.0 }, response.is_pointer_button_down_on());
        let painter = ui.painter();
        painter.add(metal::slab_slim(ui.ctx(), rect, Slab::Plate, hot, down));
        flashed(painter, rect, flash);
        let slot = lamp_slot(rect, of);
        let mut works = ta_ui::steel::Works::new(ui.ctx(), 0.62);
        works.fill(slot, Color32::from_black_alpha(205));
        let inside = slot.shrink(1.5);
        let wide = (inside.width() + 1.0) / f32::from(of.max(1)) - 1.0;
        for k in 0..of {
            let lamp = Rect::from_min_size(inside.min + vec2(f32::from(k) * (wide + 1.0), 0.0), vec2(wide, inside.height()));
            works.one_lamp(lamp, if lit & 1 << k != 0 { 1.0 } else { 0.0 }, ta_ui::steel::Lamp::Green);
        }
        painter.add(works.done());
        let galley = lettering(painter, words, size, standing_room(rect.width(), rect.height(), of) + 1.0, Color32::WHITE);
        metal::slab_text(painter, pos2(rect.left() + PLATE_PAD + galley.size().x / 2.0, rect.center().y), galley, ink(Slab::Plate, hot, flash > 0.5), down);
    }
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// An order's plate over `rect`: its name in letters `size` points high, in the middle, and its key small at its right
/// end where that leaves the name alone; lit glass while the order waits for its click (`active`), its name red while it
/// counts down (`warn`).
#[allow(clippy::too_many_arguments)]
pub fn word_plate(ui: &mut Ui, rect: Rect, id: Id, words: &str, size: f32, key: &str, active: bool, warn: bool, flash: f32) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, words));
    if ui.is_rect_visible(rect) {
        let (hot, down) = (if response.hovered() { 1.0 } else { 0.0 }, response.is_pointer_button_down_on());
        let kind = if active { Slab::Main } else { Slab::Plate };
        let painter = ui.painter();
        painter.add(metal::slab_slim(ui.ctx(), rect, kind, hot, !active && down));
        flashed(painter, rect, flash);
        let galley = middled(painter, words, size, rect.width() - 12.0);
        // (The name in the middle of what the key leaves, no further off the plate's own than it must be.)
        let cap = cap_width(painter, key);
        let spare = (rect.width() - galley.size().x) / 2.0;
        let shown = cap > 0.0 && galley.size().x + cap + 14.0 <= rect.width();
        let aside = if shown { (cap + 7.0 - spare).max(0.0) } else { 0.0 };
        let colour = if warn { pal().bad } else { ink(kind, hot, active || flash > 0.5) };
        metal::slab_text(painter, rect.center() - vec2(aside, 0.0), galley, colour, down);
        if shown {
            keycap(painter, pos2(rect.right() - 4.0, rect.center().y), Align::Max, key, active, CAP_ROOM);
        }
    }
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The most room a plate's keycap takes, and how wide a key's cap is in that (0: it has none).
const CAP_ROOM: f32 = 40.0;
fn cap_width(painter: &Painter, key: &str) -> f32 {
    Cap::lettered(painter, key, false, CAP_ROOM).map_or(0.0, |cap| cap.width)
}

/// The size a family of buttons is lettered in: the buttons' own 10.5 points if every one of
/// `labels` (each with the room its button leaves it) fits on one line, else smaller, down to
/// 8. One size for the family, so that its lettering matches from button to button (one label
/// shrunk on its own looked like another face beside its neighbours).
pub fn family_size<'a>(painter: &Painter, labels: impl IntoIterator<Item = (&'a str, f32)> + Clone) -> f32 {
    family_size_of(painter, labels, 10.5, 8.0)
}

/// [`family_size`], from `most` points down to `least`.
pub fn family_size_of<'a>(painter: &Painter, labels: impl IntoIterator<Item = (&'a str, f32)> + Clone, most: f32, least: f32) -> f32 {
    let fits = |size: f32| labels.clone().into_iter().all(|(text, room)| painter.layout_no_wrap(text.to_string(), strong(size), Color32::WHITE).size().x <= room);
    let mut size = most;
    while size > least && !fits(size) {
        size -= 0.5;
    }
    size
}

/// `text` within `room` points in lettering `size` points high: on one line, wrapped if it
/// does not fit at that (a long translation).
pub fn lettering(painter: &Painter, text: &str, size: f32, room: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    let galley = painter.layout_no_wrap(text.to_string(), strong(size), color);
    if galley.size().x <= room { galley } else { painter.layout(text.to_string(), strong(size), color, room) }
}

/// [`lettering`] in white for the middle of a plate: on several lines, each is in the middle too.
fn middled(painter: &Painter, text: &str, size: f32, room: f32) -> std::sync::Arc<egui::Galley> {
    let galley = lettering(painter, text, size, room, Color32::WHITE);
    if galley.rows.len() < 2 {
        return galley;
    }
    let mut job = egui::text::LayoutJob::simple(text.to_string(), strong(size), Color32::WHITE, room);
    job.halign = egui::Align::Center;
    painter.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLYPHS: u32 = Glyph::ALL.len() as u32;

    /// A lit order's glyph is TA Reborn's bright cream outside a theme, and the theme's buttons'
    /// lettering, as bright, in its HUD; what is stamped on the plates follows it too.
    #[test]
    fn a_lit_glyph_follows_the_buttons_lettering() {
        assert_eq!(ink(Slab::Main, 0.0, true), CREAM_BRIGHT);
        assert_eq!(ink(Slab::Plate, 0.0, false), Slab::Plate.text(0.0));
        let ctx = Context::default();
        crate::theme::install_compact(&ctx);
        let blue = Palette::REBORN.themed(&|key| (key == "button_text").then_some(Color32::from_rgb(150, 200, 255)));
        set_battle_palette(blue);
        ctx.run_ui(Default::default(), |ui| {
            hud(ui, |_| {
                let lit = ink(Slab::Main, 0.0, true);
                assert!(lit.b() > lit.r() && lit.b() >= blue.button_text.b(), "{lit:?}");
                let stamped = ink(Slab::Plate, 0.0, false);
                assert!(stamped.b() > stamped.r(), "{stamped:?}");
            });
        })
        .drop_without_applying_deltas();
        set_battle_palette(Palette::REBORN);
    }

    /// A name too long for a line of its plate stands there on two, both in the middle, as one on a single line does.
    #[test]
    fn a_long_name_stands_in_the_middle_of_its_plate() {
        let ctx = Context::default();
        crate::theme::install_compact(&ctx);
        let plate = Rect::from_min_size(pos2(40.0, 60.0), Vec2::new(120.0, 34.0));
        // (Its lines, each from where to where, and the middle of them all.)
        let drawn = |words: &str| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                word_plate(ui, plate, Id::new("a plate"), words, 11.0, "", false, false, 0.0);
            });
            out.textures_delta.clear();
            let text = out.shapes.iter().filter_map(|clipped| if let egui::Shape::Text(text) = &clipped.shape { Some(text) } else { None }).next_back().unwrap();
            let lines: Vec<Rect> = text.galley.rows.iter().map(|row| row.rect().translate(text.pos.to_vec2())).collect();
            let all = lines.iter().fold(Rect::NOTHING, |all, line| all.union(*line));
            (lines, all.center())
        };
        for (words, count) in [("MOVE", 1), ("EXTRACTORS IN A LARGE AREA", 2)] {
            let (lines, middle) = drawn(words);
            assert_eq!(lines.len(), count, "{words}");
            assert!((middle.y - plate.center().y).abs() <= 1.0, "{words}: {middle:?} in {plate:?}");
            for line in &lines {
                assert!((line.center().x - plate.center().x).abs() <= 1.0 && plate.x_range().contains(line.left()) && plate.x_range().contains(line.right()), "{words}: {line:?} in {plate:?}");
            }
        }
    }

    /// The glyphs' texture is known once one of them has been drawn, for a menu theme to have them in its colours.
    #[test]
    fn the_glyphs_texture_is_known_once_one_is_drawn() {
        let ctx = Context::default();
        assert!(texture(&ctx).is_none());
        let input = egui::RawInput { max_texture_side: Some(8192), ..Default::default() };
        let output = ctx.run_ui(input, |ui| paint(ui.painter(), Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(24.0)), Glyph::ALL[0], Color32::WHITE));
        let drawn = output.shapes.iter().find_map(|shape| match &shape.shape { egui::Shape::Mesh(mesh) => Some(mesh.texture_id), _ => None });
        output.drop_without_applying_deltas();
        assert!(drawn.is_some() && texture(&ctx) == drawn);
    }

    /// An order's key is never shown as another: without room for its modifiers they are smaller,
    /// and at the last a "+" (Attack on Ctrl+R read "R", which is Repair's).
    #[test]
    fn a_keycap_keeps_its_modifiers() {
        let ctx = Context::default();
        crate::theme::install_compact(&ctx);
        // (What it says, and how wide its cap is.)
        let drawn = |key: &str, room: f32| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                keycap(ui.painter(), pos2(100.0, 100.0), Align::Center, key, false, room);
            });
            out.textures_delta.clear();
            let mut said = Vec::new();
            let mut wide = 0.0_f32;
            for clipped in &out.shapes {
                match &clipped.shape {
                    egui::Shape::Text(text) => said.push(text.galley.text().to_string()),
                    egui::Shape::Rect(cap) => wide = wide.max(cap.rect.width()),
                    _ => {}
                }
            }
            (said.join(" "), wide)
        };
        // (The room of a small plate in the column, in a small window and in a large one; and plenty.)
        for room in [27.0, 33.0, 60.0] {
            assert_eq!(drawn("R", room).0, "R");
            for key in ["Alt+F", "Ctrl+R", "Shift+F12", "Ctrl+Alt+Shift+R"] {
                let (said, wide) = drawn(key, room);
                let (mods, last) = said.rsplit_once(' ').unwrap_or_else(|| panic!("{key} reads {said:?} in {room} points"));
                assert!(key.to_uppercase().ends_with(last) && (mods == "+" || key.to_uppercase().replace('+', " ").starts_with(mods)), "{key} reads {said:?}");
                assert!(wide <= room + 3.0, "{key} in {room} points: {wide}");
            }
        }
        assert_eq!(drawn("Ctrl+R", 36.0).0, "CTRL R");
        assert_eq!(drawn("Ctrl+Alt+Shift+R", 36.0).0, "+ R");
        // (A key of many letters has no cap: the tile's hint names it.)
        assert_eq!(drawn("PageUp", 60.0).0, "");
    }

    #[test]
    fn the_atlas_is_laid_out_as_the_tool_draws_it() {
        let img = image::load_from_memory(ATLAS).unwrap();
        let width = SIZES.iter().map(|s| (s + 2 * PAD) * GLYPHS).max().unwrap();
        let height: u32 = SIZES.iter().map(|s| s + 2 * PAD).sum();
        assert_eq!((img.width(), img.height()), (width, height));
        // Every glyph has something in its cell at every size, and nothing in the padding.
        let img = img.to_rgba8();
        for (row, &s) in SIZES.iter().enumerate() {
            for (g, &glyph) in Glyph::ALL.iter().enumerate() {
                assert_eq!(glyph as usize, g);
                let (x, y) = cell(glyph, row);
                let inside = (0..s).flat_map(|j| (0..s).map(move |i| (i, j))).filter(|&(i, j)| img.get_pixel(x + i, y + j)[3] > 128).count();
                assert!(inside > (s * s / 20) as usize, "glyph {g} at {s} px is empty");
                let edge = (0..s).filter(|&j| img.get_pixel(x - PAD, y + j)[3] > 0).count();
                assert_eq!(edge, 0, "glyph {g} at {s} px reaches its padding");
            }
        }
    }
}
