//! Medals, rank plates and the emblem as pieces of metal that stand on a page (`ta_ui::mint` strikes them), lit from the
//! upper left as their pictures are. As the pointer comes to one its lamp goes round it, once, and the light runs along its
//! edges as it does on metal; it does not follow the pointer, and the piece stands where it is.
//!
//! A piece is struck once, on a worker thread. Lighting it is a few sums a pixel after that, done again only when the
//! lamp or the piece has moved, or more of it is built. Until it is struck the picture there is of it
//! (`ta_ui::badges`) stands in for it. With reduced motion the lamp stays where it hangs.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::{Color32, Context, Id, Mesh, Painter, Pos2, Rect, Shape, TextureFilter, TextureHandle, TextureId, TextureOptions, Ui, Vec2, pos2, vec2};
use glam::{Mat3, Vec3};
use ta_ui::mint::{self, Light, Relief};
use ta_ui::{badges, motion};

pub(crate) use ta_ui::mint::Piece;

/// How large a piece is struck (places each way), by how large it is shown.
const SIDES: [usize; 3] = [256, 384, 512];
/// How many pieces are kept struck, the last shown (more than any page shows at once: the benchmark's six
/// classes, and the case's and the plate's own).
const KEPT: usize = 10;
/// How long a piece takes to come up over its picture once it is struck (seconds).
const APPEAR: f32 = 0.25;

/// How a piece stands: turned to its right and downward (radians), under a lamp in a direction; and a light low
/// behind it, by its direction and strength (none: zero).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stance {
    pub right: f32,
    pub down: f32,
    pub lamp: Vec3,
    pub low: Vec3,
}

impl Stance {
    /// Facing whoever looks, under the lamp as it hangs.
    pub(crate) const STILL: Stance = Stance { right: 0.0, down: 0.0, lamp: Light::STILL.lamp, low: Vec3::ZERO };

    fn turn(self) -> Mat3 {
        Mat3::from_rotation_x(-self.down) * Mat3::from_rotation_y(self.right)
    }

    fn light(self) -> Light {
        Light { lamp: self.lamp, turn: self.turn(), low: self.low }
    }

    /// Whether it is lit alike, to the eye.
    fn like(self, other: Stance) -> bool {
        (self.lamp - other.lamp).abs().max_element() < 0.012 && (self.low - other.low).abs().max_element() < 0.02 && (self.right - other.right).abs() < 0.006 && (self.down - other.down).abs() < 0.006
    }
}

/// How long the lamp takes once round a piece (seconds).
const ROUND: f32 = 1.15;

/// How a piece is lit that the pointer or the keys come to (`on`: they are there now): its lamp goes round it once as they
/// do, and hangs where it hung. (`id`: its own, where that is kept between frames.)
pub(crate) fn gleams(ui: &Ui, id: Id, on: bool) -> Stance {
    let now = ui.input(|i| i.time);
    let (was, since) = ui.data(|d| d.get_temp::<(bool, f64)>(id)).unwrap_or((false, f64::NEG_INFINITY));
    // (Gone from it and back before the lamp is round, it goes on.)
    let since = if on && !was && now - since >= f64::from(ROUND) { now } else { since };
    if on != was { ui.data_mut(|d| d.insert_temp(id, (on, since))); }
    lit_round(ui.ctx(), since)
}

/// How a piece is lit whose lamp set out round it `since` then (egui's time).
pub(crate) fn lit_round(ctx: &Context, since: f64) -> Stance {
    let gone = motion::progress(ctx.input(|i| i.time), since, ROUND);
    if gone <= 0.0 || gone >= 1.0 || motion::reduced(ctx) || motion::still(ctx) { return Stance::STILL; }
    ctx.request_repaint();
    // (A little higher on the way: from low at its foot a piece would be seen hollow.)
    let round = Mat3::from_rotation_z(std::f32::consts::TAU * motion::smooth(gone));
    Stance { lamp: round * Light::STILL.lamp + Vec3::Z * 0.34 * (std::f32::consts::PI * gone).sin(), ..Stance::STILL }
}

// ---- The pieces there are --------------------------------------------------------------------

struct Struck {
    piece: Piece,
    relief: Relief,
    face: TextureHandle,
    shadow: TextureHandle,
    /// How it was lit last, and how much of it was built.
    lit: (Stance, f32),
    /// When it was struck, and last shown (egui's time).
    since: f64,
    shown: f64,
}

/// The pieces struck so far, and those under the press.
#[derive(Default)]
pub(crate) struct Foundry {
    struck: Vec<Struck>,
    under_way: Vec<(Piece, usize, Receiver<Relief>)>,
}

impl Foundry {
    /// `piece` in `rect` (its cell: a piece leaves a little room round itself), standing as `stance` has it, `cast` of
    /// it built (0 to 1), seen as much as `shows` (0 to 1).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint(&mut self, ui: &Ui, painter: &Painter, rect: Rect, piece: Piece, stance: Stance, cast: f32, shows: f32) {
        let ctx = ui.ctx();
        let light = Color32::WHITE.gamma_multiply(shows);
        self.take_in(ctx, stance, cast);
        let now = ctx.input(|i| i.time);
        // (As large as it is shown, or near enough.)
        let pixels = rect.width() * ctx.pixels_per_point();
        let side = SIDES.into_iter().find(|side| *side as f32 >= pixels * 0.94).unwrap_or(SIDES[SIDES.len() - 1]);
        if self.struck.iter().find(|struck| struck.piece == piece).is_none_or(|struck| struck.relief.side < side) {
            self.begin(ctx, piece, side);
        }
        let Some(struck) = self.struck.iter_mut().find(|struck| struck.piece == piece) else {
            badges::paint_known(ctx, painter, rect, piece, cast, light);
            return;
        };
        struck.shown = now;
        if !struck.lit.0.like(stance) || (struck.lit.1 - cast).abs() > 0.002 || (cast >= 1.0) != (struck.lit.1 >= 1.0) {
            struck.face.set(struck.relief.lit(&stance.light(), cast), OPTIONS);
            struck.lit = (stance, cast);
        }
        let come = if motion::still(ctx) || motion::reduced(ctx) { 1.0 } else { motion::progress(now, struck.since, APPEAR) };
        if come < 1.0 {
            badges::paint_known(ctx, painter, rect, piece, cast, light);
            ctx.request_repaint();
        }
        let come = motion::smooth(come) * shows;
        // Its shadow under it, the further off the more it is turned.
        let fall = rect.width() * (0.022 + 0.03 * (stance.right.abs() + stance.down.abs()));
        painter.add(turned(struck.shadow.id(), rect.translate(vec2(-stance.lamp.x * fall * 0.6, fall)), stance, 0.0, Color32::from_white_alpha((200.0 * come) as u8), 2));
        // Its side, where it is turned: the piece again behind itself, dark, a point at a time.
        let thick = rect.width() * 0.045;
        let seen = thick * stance.right.sin().abs().max(stance.down.sin().abs()) * ctx.pixels_per_point();
        let slices = (seen / 1.2).ceil().min(16.0) as usize;
        for k in 0..slices {
            let back = (slices - k) as f32 / slices as f32;
            let grey = Color32::from_gray((112.0 - 60.0 * back) as u8).gamma_multiply(come);
            painter.add(turned(struck.face.id(), rect, stance, -thick * back, grey, 3));
        }
        painter.add(turned(struck.face.id(), rect, stance, 0.0, Color32::WHITE.gamma_multiply(come), 8));
    }

    /// Whether every piece asked for has been struck, and every picture of one made (for captures).
    pub(crate) fn idle(&self, ctx: &Context) -> bool {
        self.under_way.is_empty() && badges::idle(ctx)
    }

    /// The page with pieces on it has been left: some of them are let go of, and nobody waits for those under the press.
    pub(crate) fn rest(&mut self) {
        self.struck.truncate(KEPT / 2);
        self.under_way.clear();
    }

    fn begin(&mut self, ctx: &Context, piece: Piece, side: usize) {
        if self.under_way.iter().any(|(known, of, _)| *known == piece && *of >= side) {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("launcher foundry".into()).spawn(move || {
            let _ = tx.send(mint::strike(piece, side, 1.0));
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => self.under_way.push((piece, side, rx)),
            Err(error) => log::warn!("a piece of the foundry's: {error}"),
        }
    }

    fn take_in(&mut self, ctx: &Context, stance: Stance, cast: f32) {
        let now = ctx.input(|i| i.time);
        let mut struck = Vec::new();
        self.under_way.retain(|(piece, _, rx)| match rx.try_recv() {
            Ok(relief) => {
                struck.push((*piece, relief));
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
        for (piece, relief) in struck {
            // (Struck again, larger: it takes the other's place as it stands.)
            let since = match self.struck.iter().position(|known| known.piece == piece) {
                Some(at) if self.struck[at].relief.side >= relief.side => continue,
                Some(at) => self.struck.swap_remove(at).since,
                None => now,
            };
            let face = ctx.load_texture(format!("struck {piece:?}"), relief.lit(&stance.light(), cast), OPTIONS);
            let shadow = ctx.load_texture(format!("shadow {piece:?}"), relief.shadow(), TextureOptions::LINEAR);
            self.struck.push(Struck { piece, relief, face, shadow, lit: (stance, cast), since, shown: now });
        }
        while self.struck.len() > KEPT {
            let last = (0..self.struck.len()).min_by(|&a, &b| self.struck[a].shown.total_cmp(&self.struck[b].shown)).expect("some are kept");
            self.struck.swap_remove(last);
        }
    }
}

/// (Mipmapped: most pieces are shown smaller than they are struck.)
const OPTIONS: TextureOptions = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };

/// Where a place on a plate at `rect` (its share of the way across it and down) is seen, with the plate standing
/// as `stance` has it, `rise` points over the page (before it is turned), from a little way off.
pub(crate) fn seen_at(rect: Rect, stance: Stance, rise: f32) -> impl Fn(Vec2) -> Pos2 {
    let turn = stance.turn();
    let (middle, half) = (rect.center(), rect.size() * 0.5);
    let eye = rect.width().max(rect.height()) * 2.4;
    move |share| {
        let place = turn * Vec3::new((share.x * 2.0 - 1.0) * half.x, (share.y * 2.0 - 1.0) * half.y, rise);
        middle + vec2(place.x, place.y) * (eye / (eye - place.z))
    }
}

/// `texture` on such a plate, in `fine` pieces each way for what is far to be small.
pub(crate) fn turned(texture: TextureId, rect: Rect, stance: Stance, rise: f32, tint: Color32, fine: usize) -> Shape {
    let seen = seen_at(rect, stance, rise);
    let mut mesh = Mesh::with_texture(texture);
    mesh.reserve_vertices((fine + 1) * (fine + 1));
    mesh.reserve_triangles(2 * fine * fine);
    for k in 0..(fine + 1) * (fine + 1) {
        let uv = pos2((k % (fine + 1)) as f32, (k / (fine + 1)) as f32) / fine as f32;
        mesh.vertices.push(egui::epaint::Vertex { pos: seen(uv.to_vec2()), uv, color: tint });
    }
    for row in 0..fine as u32 {
        for column in 0..fine as u32 {
            let (a, wide) = (row * (fine as u32 + 1) + column, fine as u32 + 1);
            mesh.add_triangle(a, a + 1, a + wide);
            mesh.add_triangle(a + 1, a + wide + 1, a + wide);
        }
    }
    Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Struck off the interface's thread, and no more asked for once it stands; what is asked for to turn asks for no
    /// picture beside that.
    #[test]
    fn a_piece_comes_and_stays() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut foundry = Foundry::default();
        let frame = |foundry: &mut Foundry, piece: Piece| {
            ctx.run_ui(Default::default(), |ui| {
                let painter = ui.painter().clone();
                foundry.paint(ui, &painter, Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)), piece, Stance::STILL, 1.0, 1.0);
            }).drop_without_applying_deltas();
        };
        frame(&mut foundry, Piece::Insignia(3));
        assert!(foundry.struck.is_empty() && !foundry.idle(&ctx) && badges::idle(&ctx));
        let start = std::time::Instant::now();
        while foundry.struck.is_empty() {
            assert!(start.elapsed() < crate::PATIENCE, "the piece is never struck");
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame(&mut foundry, Piece::Insignia(3));
        }
        assert!(foundry.idle(&ctx));
        frame(&mut foundry, Piece::Insignia(3));
        assert!(foundry.idle(&ctx) && foundry.struck.len() == 1);
    }
}
