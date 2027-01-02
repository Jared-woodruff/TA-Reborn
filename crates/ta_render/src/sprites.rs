//! GAF sprite atlas and instanced sprite drawing (feature billboards, decals, effects).

use bytemuck::{Pod, Zeroable};
use ta_formats::gaf::{GafFrame, ReducedFrame};
use ta_formats::image::Palette;

use crate::compiling::Pipelines as _;
use crate::kept::{Draws, FoliageView, HandOver, KeptFeatures};
use crate::marks::{KeptMarks, Marks};
use crate::util::{DEPTH_FORMAT, depth_state};

/// The most cells of the ground that pictures are laid on in a frame (four megabytes of them): a
/// battle's four hundred scorch marks come to some twenty thousand.
pub(crate) const MOST_LAID: usize = 1 << 19;

/// So many flat pictures (painted shadows come by the thousand) are laid by a thread at a time, where there are
/// more than twice as many; and from so many translucent ones on a frame's order and the reflection's are found
/// side by side.
const LAID_AT_A_TIME: usize = 128;
const MANY_TRANSLUCENT: usize = 1024;

/// Side the atlas starts at; it grows as big mods fill it (see [`SpriteAtlas::grow`]).
const ATLAS_START: u32 = 4096;
/// Largest side when the device's is not known (what every device takes).
const ATLAS_MAX_DEFAULT: u32 = 8192;
const PAD: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct FrameInfo {
    pub uv: [f32; 4],
    /// Size (w, h) and origin (x, y) in pixels.
    pub geom: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct SpriteInstance {
    pub pos: [f32; 3],
    pub frame: u32,
    /// alpha, scale, brightness, rotation
    pub params: [f32; 4],
    pub tint: [f32; 4],
}

impl SpriteInstance {
    pub fn new(pos: [f32; 3], frame: SpriteId) -> Self {
        SpriteInstance { pos, frame: frame.0, params: [1.0, 1.0, 1.0, 0.0], tint: [1.0, 1.0, 1.0, 1.0] }
    }

    pub fn alpha(mut self, a: f32) -> Self {
        self.params[0] = a;
        self
    }

    pub fn scale(mut self, s: f32) -> Self {
        self.params[1] = s;
        self
    }

    pub fn brightness(mut self, b: f32) -> Self {
        self.params[2] = b;
        self
    }

    pub fn rotation(mut self, r: f32) -> Self {
        self.params[3] = r;
        self
    }

    pub fn tint(mut self, rgb: [f32; 3]) -> Self {
        self.tint = [rgb[0], rgb[1], rgb[2], self.tint[3]];
        self
    }

    /// Additive effects: how much (0..1) of what lies behind the sprite it hides, as a
    /// fireball does (perspective camera; 0 = plain light, the default).
    pub fn cover(mut self, c: f32) -> Self {
        self.tint[3] = 1.0 - c.clamp(0.0, 1.0);
        self
    }

    /// Effects: a thing, not a light: a square of its tint, as large as its frame, that hides what
    /// lies behind it under either camera, near the ground as well (the nanolathe's spray).
    pub fn solid(mut self) -> Self {
        self.tint[3] = -1.0;
        self
    }

    pub fn is_solid(&self) -> bool {
        self.tint[3] < 0.0
    }

    /// Billboards: how much (0..1) the sprite sways in the wind, as a tree does (perspective
    /// camera; 0 = standing still, the default).
    pub fn sway(mut self, s: f32) -> Self {
        self.tint[3] = 1.0 - s.clamp(0.0, 1.0);
        self
    }

    /// Billboards: how much (0..1) of it is drawn, less as the 3D model standing in for it takes
    /// over (see `foliage`); its contact occlusion and its reflection stay. (For effect sprites,
    /// their brightness.)
    pub fn shown(mut self, s: f32) -> Self {
        self.params[2] = s.clamp(0.0, 1.0);
        self
    }

    /// Billboards: rock on a footprint of so many squares, under the classic camera: what is painted
    /// lying round it is drawn as the ground is, under what stands there (see `fs_rock` in
    /// sprite.wgsl). It does not sway.
    pub fn rock(mut self, footprint: (u32, u32)) -> Self {
        self.tint[3] = (2 + footprint.0.min(63) + 64 * footprint.1.min(63)) as f32;
        self
    }

    pub(crate) fn is_rock(&self) -> bool {
        self.tint[3] >= 2.0
    }
}

/// A cell of the ground that a flat picture lies on (`vs_laid` in sprite.wgsl): the picture, by its
/// place among the frame's sprites, and the cell, x and z from the map's north-west corner in 16
/// bits each.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq, Eq)]
pub(crate) struct LaidCell {
    pub sprite: u32,
    pub cell: u32,
}

/// Calls `each` with every cell (16 units a side, of a map of `cells`) that the picture `s` of the
/// frame `f` lies on, laid flat round its anchor and turned as `vs_laid` in sprite.wgsl turns it,
/// but for those out of the view (`min` to `max`, on the ground).
pub(crate) fn cells_under(s: &SpriteInstance, f: &FrameInfo, cells: [u32; 2], (min, max): (glam::Vec2, glam::Vec2), mut each: impl FnMut(u32, u32)) {
    let [w, h, origin_x, origin_y] = f.geom;
    let scale = s.params[1];
    let (sin, cos) = s.params[3].sin_cos();
    // The picture's middle from its anchor, along its own axes, and its half size.
    let (u, v) = ((w * 0.5 - origin_x) * scale, (h * 0.5 - origin_y) * scale);
    let (across, down) = (w * 0.5 * scale.abs(), h * 0.5 * scale.abs());
    let middle = [s.pos[0] + u * cos - v * sin, s.pos[2] + u * sin + v * cos];
    let reach = [across * cos.abs() + down * sin.abs(), across * sin.abs() + down * cos.abs()];
    // (A place that is no number gives no cells.)
    let from = |i: usize, seen: f32| ((middle[i] - reach[i]).max(seen) / 16.0).floor().max(0.0) as u32;
    let to = |i: usize, seen: f32| ((middle[i] + reach[i]).min(seen) / 16.0).ceil().clamp(0.0, cells[i] as f32) as u32;
    // How far a cell reaches from its middle along either of the picture's axes.
    let cell = 8.0 * (sin.abs() + cos.abs());
    for z in from(1, min.y)..to(1, max.y) {
        for x in from(0, min.x)..to(0, max.x) {
            let d = [x as f32 * 16.0 + 8.0 - middle[0], z as f32 * 16.0 + 8.0 - middle[1]];
            if (d[0] * cos + d[1] * sin).abs() <= across + cell && (d[1] * cos - d[0] * sin).abs() <= down + cell {
                each(x, z);
            }
        }
    }
}

/// Adds to `cells` the ground's (`ground` cells, those in the `view`) under each of the flat pictures `of` the
/// frame's `sprites`, picture after picture: many on every core, put back together in their order. [`MOST_LAID`]
/// in all.
fn lay_on_ground(sprites: &[SpriteInstance], of: std::ops::Range<u32>, frames: &[FrameInfo], ground: [u32; 2], view: (glam::Vec2, glam::Vec2), cells: &mut Vec<LaidCell>) {
    let lay = |of: std::ops::Range<u32>, cells: &mut Vec<LaidCell>| {
        for sprite in of {
            let s = &sprites[sprite as usize];
            let Some(frame) = frames.get(s.frame as usize) else { continue };
            cells_under(s, frame, ground, view, |x, z| {
                if cells.len() < MOST_LAID {
                    cells.push(LaidCell { sprite, cell: x | z << 16 });
                }
            });
        }
    };
    if of.len() <= LAID_AT_A_TIME * 2 {
        return lay(of, cells);
    }
    let crew = ta_crew::crew();
    let parts = crew.map(of.len().div_ceil(LAID_AT_A_TIME), |part| {
        let from = of.start + (part * LAID_AT_A_TIME) as u32;
        let mut cells = Vec::new();
        lay(from..(from + LAID_AT_A_TIME as u32).min(of.end), &mut cells);
        cells
    });
    crew.gather(parts, cells);
    cells.truncate(MOST_LAID);
}

/// The sprites' shader: how the ground's mesh is made comes before it (`vs_laid` lies on it).
pub(crate) fn shader_source() -> String {
    format!("{}\n{}", crate::wgsl!("ground_mesh.wgsl"), crate::wgsl!("sprite.wgsl"))
}

/// Whether a feature standing `height` tall on a footprint `footprint` squares across (its
/// longer side), whose painting reaches `above` and `below` its anchor, was painted lying (a
/// car, a pipe, a barrier, a ruin): TA painted every feature from its own camera high above, so
/// a low thing's painting is mostly its top, round its footprint; stood on end before a low
/// camera it would be a card twice as tall as the thing. It is low (or no taller than half again
/// its footprint is long, and the painting lies round its anchor rather than rising from it, as
/// a tree's or a tower's does).
pub fn painted_lying(height: f32, footprint: u32, above: f32, below: f32) -> bool {
    let round_anchor = above <= 1.4 * below.max(1.0);
    height <= 20.0 || (height <= 60.0 && height <= 1.5 * footprint as f32 * 16.0 && round_anchor)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpriteId(pub u32);

/// Which pipeline a sprite batch uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteLayer {
    /// Flat on the ground, translucent (drawn right after terrain).
    Decal,
    /// Features painted lying (see [`painted_lying`]) under the perspective camera: laid over
    /// the ground as the ground's own paint is, lit as it is (drawn after the decals).
    Lying,
    /// Upright, alpha-tested, depth-writing.
    Billboard,
    /// Upright, additive HDR (explosions, flashes).
    Effect,
    /// Upright, alpha-blended (smoke, dust).
    Smoke,
}

/// CPU-side shelf packer; frames are added during loading, then uploaded once. It starts at
/// 4096 × 4096 and grows when full, taller and then wider, 4096 texels at a time, up to the
/// largest texture the graphics card takes (see [`SpriteRenderer::reset_atlas`]); past that,
/// frames are left out and the log says so once.
pub struct SpriteAtlas {
    pixels: Vec<u8>,
    /// Texels across and down.
    width: u32,
    height: u32,
    /// The largest either may grow to, and by how much at a time (its first side: a big mod's
    /// atlas, a little over 8192 × 16384, is 12288 × 16384 rather than twice that).
    max_side: u32,
    step: u32,
    frames: Vec<FrameInfo>,
    /// Each frame's texels (x, y, width, height): its uvs follow the atlas's size.
    rects: Vec<[u32; 4]>,
    /// The column shelves fill (left edge, width): the whole atlas until it widens, then
    /// each widening's new strip on the right.
    column: (u32, u32),
    cursor: (u32, u32),
    shelf_height: u32,
    dirty: bool,
    /// A frame was left out (said once).
    full: bool,
    /// Outlined paintings (trees, rocks, ruins) are calmed as they are added, their palette's
    /// static gone (`model::calm_sprite`): with HD surfaces, as the ground's dither is.
    pub calm_paintings: bool,
}

/// A GAF frame's texels made ready for the atlas, as [`SpriteAtlas::add_gaf`],
/// [`SpriteAtlas::add_gaf_decal`], [`SpriteAtlas::add_gaf_outlined`] and
/// [`SpriteAtlas::add_reduced`] make them, apart from the atlas (on every core, say), for
/// [`SpriteAtlas::add_ready`] to place in turn.
pub struct ReadyFrame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    origin: [f32; 2],
    /// How big it is drawn, in pixels (world units at scale 1).
    drawn: [f32; 2],
}

impl ReadyFrame {
    fn of(frame: &GafFrame, rgba: Vec<u8>) -> ReadyFrame {
        let (width, height) = (frame.image.width, frame.image.height);
        ReadyFrame { width, height, rgba, origin: [frame.origin_x as f32, frame.origin_y as f32], drawn: [width as f32, height as f32] }
    }

    /// [`SpriteAtlas::add_reduced`]'s. None for a frame of no pixels.
    pub fn reduced(frame: ReducedFrame) -> Option<ReadyFrame> {
        let (w, h) = (frame.width as usize, frame.height as usize);
        if w == 0 || h == 0 {
            return None;
        }
        let (origin, scale) = ([frame.origin_x as f32, frame.origin_y as f32], frame.scale as f32);
        let mut rgba = frame.rgba;
        const RINGS: usize = 2;
        bleed_from(w as i32, h as i32, &mut rgba, RINGS as i32, 1);
        // What it covers: from its first row and column of texels to its last.
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (y, row) in rgba.chunks_exact(w * 4).enumerate() {
            let covered = |t: &[u8; 4]| t[3] > 0;
            let row = row.as_chunks::<4>().0;
            if let (Some(first), Some(last)) = (row.iter().position(covered), row.iter().rposition(covered)) {
                (x0, y0, x1, y1) = (x0.min(first), y0.min(y), x1.max(last), y);
            }
        }
        if y0 == h {
            return Some(ReadyFrame { width: 1, height: 1, rgba: vec![0; 4], origin, drawn: [scale, scale] });
        }
        let (x0, y0, x1, y1) = (x0.saturating_sub(RINGS), y0.saturating_sub(RINGS), (x1 + RINGS).min(w - 1), (y1 + RINGS).min(h - 1));
        let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut cropped = Vec::with_capacity(cw * ch * 4);
        for row in rgba.chunks_exact(w * 4).skip(y0).take(ch) {
            cropped.extend_from_slice(&row[x0 * 4..(x1 + 1) * 4]);
        }
        Some(ReadyFrame {
            width: cw as u32,
            height: ch as u32,
            rgba: cropped,
            origin: [origin[0] - x0 as f32 * scale, origin[1] - y0 as f32 * scale],
            drawn: [cw as f32 * scale, ch as f32 * scale],
        })
    }

    /// [`SpriteAtlas::add_gaf`]'s.
    pub fn gaf(frame: &GafFrame, palette: &Palette, shadow: bool) -> ReadyFrame {
        let img = &frame.image;
        let mut rgba: Vec<u8> = img
            .pixels
            .iter()
            .zip(&img.opaque)
            .flat_map(|(&p, &o)| {
                if !o {
                    [0, 0, 0, 0]
                } else if shadow {
                    [0, 0, 0, 255]
                } else {
                    palette.rgba(p)
                }
            })
            .collect();
        if shadow {
            let (w, h) = (img.width as i32, img.height as i32);
            let cut = cut_sides(w, h, &rgba);
            soften(w, h, &mut rgba);
            fade_cuts(w, h, &mut rgba, cut, SHADOW_CUT_FADE);
        } else {
            bleed(img.width as i32, img.height as i32, &mut rgba, 2);
        }
        ReadyFrame::of(frame, rgba)
    }

    /// [`SpriteAtlas::add_gaf_decal`]'s.
    pub fn decal(frame: &GafFrame, palette: &Palette, plant: bool) -> ReadyFrame {
        let img = &frame.image;
        let mut rgba: Vec<u8> = img.pixels.iter().zip(&img.opaque).flat_map(|(&p, &o)| if o { palette.rgba(p) } else { [0, 0, 0, 0] }).collect();
        let (w, h) = (img.width as i32, img.height as i32);
        bleed(w, h, &mut rgba, 2);
        if !plant {
            feather(w, h, &mut rgba);
        }
        ReadyFrame::of(frame, rgba)
    }

    /// [`SpriteAtlas::add_gaf_outlined`]'s, its painting `calm`ed as the atlas's
    /// [`SpriteAtlas::calm_paintings`] says.
    pub fn outlined(frame: &GafFrame, palette: &Palette, calm: bool) -> ReadyFrame {
        let img = &frame.image;
        let mut rgba: Vec<u8> = img.pixels.iter().zip(&img.opaque).flat_map(|(&p, &o)| if o { palette.rgba(p) } else { [0, 0, 0, 0] }).collect();
        if calm {
            crate::model::calm_sprite(img.width as usize, img.height as usize, &mut rgba);
        }
        outline(img.width, img.height, &mut rgba);
        ReadyFrame::of(frame, rgba)
    }
}

impl Default for SpriteAtlas {
    fn default() -> Self {
        SpriteAtlas::new(ATLAS_START, ATLAS_MAX_DEFAULT)
    }
}

impl SpriteAtlas {
    /// An empty atlas `start` texels square that may grow to `max_side` a side.
    pub fn new(start: u32, max_side: u32) -> Self {
        let side = start.min(max_side).max(1);
        SpriteAtlas {
            pixels: vec![0; side as usize * side as usize * 4],
            width: side,
            height: side,
            max_side: max_side.max(side),
            step: side,
            frames: vec![FrameInfo::default()],
            rects: vec![[0; 4]],
            column: (0, side),
            cursor: (0, 0),
            shelf_height: 0,
            dirty: true,
            full: false,
            calm_paintings: false,
        }
    }

    /// Texels across and down.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The largest side it may grow to (the largest texture the graphics card takes).
    pub fn max_side(&self) -> u32 {
        self.max_side
    }

    /// Makes room: a step taller, or once as tall as it may be, a step wider (the new strip on
    /// the right a column of shelves of its own). False when it is as big as it may be.
    fn grow(&mut self) -> bool {
        if self.height < self.max_side {
            self.height = (self.height + self.step).min(self.max_side);
            self.pixels.resize(self.width as usize * self.height as usize * 4, 0);
        } else if self.width < self.max_side {
            let width = (self.width + self.step).min(self.max_side);
            let mut pixels = vec![0; width as usize * self.height as usize * 4];
            let (old, new) = (self.width as usize * 4, width as usize * 4);
            for (row, dst) in self.pixels.chunks_exact(old).zip(pixels.chunks_exact_mut(new)) {
                dst[..old].copy_from_slice(row);
            }
            self.pixels = pixels;
            self.column = (self.width, width - self.width);
            self.cursor = (self.width, 0);
            self.shelf_height = 0;
            self.width = width;
        } else {
            return false;
        }
        // Every frame's uvs for the new size.
        let (w, h) = (self.width as f32, self.height as f32);
        for (f, r) in self.frames.iter_mut().zip(&self.rects).skip(1) {
            f.uv = [r[0] as f32 / w, r[1] as f32 / h, (r[0] + r[2]) as f32 / w, (r[1] + r[3]) as f32 / h];
        }
        log::info!("sprite atlas grown to {} x {}", self.width, self.height);
        true
    }

    /// Adds a GAF frame. `shadow` renders every opaque pixel as translucent black (TA's
    /// painted shadows use arbitrary dark indices), its edge softened (see `soften`) and faded
    /// out where its frame cuts it (see `fade_cuts`). Returns None if the atlas is full. (The colours of its edge are carried two
    /// texels out into the transparent ones round it, as far as the enlarged paint's spline
    /// reaches, so filtering, which mixes the two, fades its edge out rather than through a dark
    /// rim: a translucent decal's, a scar's, up close.)
    pub fn add_gaf(&mut self, frame: &GafFrame, palette: &Palette, shadow: bool) -> Option<SpriteId> {
        self.add_ready(&ReadyFrame::gaf(frame, palette, shadow))
    }

    /// Adds a GAF frame for a decal lying on the ground (metal deposits, craters, scars, ground
    /// plants): the colours of its edge are carried out into the transparent texels round it, so
    /// filtering fades the edge into the ground rather than through a dark rim, and a patch's
    /// outermost two texels fade out (TA painted its patches on its own ground, whose colour rings
    /// them; see `feather`). A `plant` (a frond, a Mars plant: painted leaf by leaf on nothing)
    /// keeps them.
    pub fn add_gaf_decal(&mut self, frame: &GafFrame, palette: &Palette, plant: bool) -> Option<SpriteId> {
        self.add_ready(&ReadyFrame::decal(frame, palette, plant))
    }

    /// Adds a GAF frame for an alpha-tested billboard (trees, rocks): its alpha channel holds
    /// the distance to the sprite's outline instead of TA's on/off mask, so the filtered
    /// outline stays smooth however close the camera gets (and anti-aliased with MSAA),
    /// and the colours of the edge are carried outwards so filtering never pulls in black.
    pub fn add_gaf_outlined(&mut self, frame: &GafFrame, palette: &Palette) -> Option<SpriteId> {
        self.add_ready(&ReadyFrame::outlined(frame, palette, self.calm_paintings))
    }

    /// Adds a frame made ready apart ([`ReadyFrame`]).
    pub fn add_ready(&mut self, frame: &ReadyFrame) -> Option<SpriteId> {
        self.add_rgba_drawn(frame.width, frame.height, &frame.rgba, frame.origin, frame.drawn)
    }

    /// Adds an animation frame read reduced (`GafReader::reduced`: a mod's explosion painted
    /// thousands of pixels across), drawn as big as it was painted, each of its texels `scale`
    /// of its pixels across, its origin where it was. Its colours are carried out into the
    /// transparent texels round it as [`Self::add_gaf`]'s are (from every texel it covers at
    /// all: its edge is soft), and the transparent margin beyond them is left out. A frame
    /// with nothing opaque is one transparent texel, so its animation keeps its length.
    pub fn add_reduced(&mut self, frame: ReducedFrame) -> Option<SpriteId> {
        self.add_ready(&ReadyFrame::reduced(frame)?)
    }

    pub fn add_rgba(&mut self, w: u32, h: u32, rgba: &[u8], origin_x: f32, origin_y: f32) -> Option<SpriteId> {
        self.add_rgba_drawn(w, h, rgba, [origin_x, origin_y], [w as f32, h as f32])
    }

    /// As [`Self::add_rgba`], its `w` x `h` texels drawn `drawn` pixels (world units at scale
    /// 1) across and down, its `origin` in those pixels.
    fn add_rgba_drawn(&mut self, w: u32, h: u32, rgba: &[u8], origin: [f32; 2], drawn: [f32; 2]) -> Option<SpriteId> {
        if w == 0 || h == 0 {
            return None;
        }
        let (pw, ph) = (w + PAD * 2, h + PAD * 2);
        loop {
            let (left, wide) = self.column;
            if self.cursor.0 + pw > left + wide {
                self.cursor = (left, self.cursor.1 + self.shelf_height);
                self.shelf_height = 0;
            }
            if self.cursor.1 + ph <= self.height && self.cursor.0 + pw <= left + wide {
                break;
            }
            if !self.grow() {
                if !self.full {
                    self.full = true;
                    log::warn!(
                        "sprite atlas full at {} x {} (the largest this graphics card takes): a {w} x {h} frame and any more are left out",
                        self.width,
                        self.height
                    );
                }
                return None;
            }
        }
        let (x0, y0) = (self.cursor.0 + PAD, self.cursor.1 + PAD);
        // Copied a row at a time, its edges repeated in the padding (fully transparent there) so
        // that bilinear filtering never bleeds.
        let (row, stride) = (w as usize * 4, self.width as usize * 4);
        for y in 0..ph {
            let from = &rgba[y.saturating_sub(PAD).min(h - 1) as usize * row..][..row];
            let to = &mut self.pixels[(self.cursor.1 + y) as usize * stride + self.cursor.0 as usize * 4..][..pw as usize * 4];
            let (left, rest) = to.split_at_mut(PAD as usize * 4);
            let (middle, right) = rest.split_at_mut(row);
            middle.copy_from_slice(from);
            if y < PAD || y >= h + PAD {
                middle.as_chunks_mut::<4>().0.iter_mut().for_each(|t| t[3] = 0);
            }
            for (side, edge) in [(left, &from[..4]), (right, &from[row - 4..])] {
                side.as_chunks_mut::<4>().0.iter_mut().for_each(|t| *t = [edge[0], edge[1], edge[2], 0]);
            }
        }
        self.cursor.0 += pw;
        self.shelf_height = self.shelf_height.max(ph);
        let (aw, ah) = (self.width as f32, self.height as f32);
        self.frames.push(FrameInfo {
            uv: [x0 as f32 / aw, y0 as f32 / ah, (x0 + w) as f32 / aw, (y0 + h) as f32 / ah],
            geom: [drawn[0], drawn[1], origin[0], origin[1]],
        });
        self.rects.push([x0, y0, w, h]);
        self.dirty = true;
        Some(SpriteId(self.frames.len() as u32 - 1))
    }

    pub fn frame(&self, id: SpriteId) -> &FrameInfo {
        &self.frames[id.0 as usize]
    }

    /// Every frame, by its number.
    pub(crate) fn frames(&self) -> &[FrameInfo] {
        &self.frames
    }

    /// Width in pixels (world units at scale 1) of frame `index`, if it exists.
    pub(crate) fn frame_width(&self, index: u32) -> Option<f32> {
        self.frames.get(index as usize).map(|f| f.geom[0])
    }
}

/// Distance (in texels) the outline alpha spans on either side of the edge.
const OUTLINE_RANGE: f32 = 3.0;
/// How far out the outline sits, in texels: a smooth outline cuts the corners of TA's
/// pixel staircases, which thins one-texel twigs and needles into dots; this keeps them
/// whole (and broad shapes as full as the original's squares).
const OUTLINE_BIAS: f32 = 0.35;

/// Rewrites an on/off alpha mask as the signed distance to the outline (0.5 on it, 1 well
/// inside, 0 well outside) and spreads the edge colours into the transparent texels around.
fn outline(w: u32, h: u32, rgba: &mut [u8]) {
    let (w, h) = (w as i32, h as i32);
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && rgba[((y * w + x) * 4 + 3) as usize] >= 128;
    let reach = OUTLINE_RANGE.ceil() as i32 + 1;
    let mut alpha = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let here = inside(x, y);
            // The nearest texel on the other side of the outline (off the sprite counts as outside).
            let mut nearest = f32::MAX;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    if inside(x + dx, y + dy) != here {
                        nearest = nearest.min(((dx * dx + dy * dy) as f32).sqrt());
                    }
                }
            }
            let distance = (nearest - 0.5).min(OUTLINE_RANGE);
            let signed = if here { distance } else { -distance } + OUTLINE_BIAS;
            alpha[(y * w + x) as usize] = ((0.5 + signed / (2.0 * OUTLINE_RANGE)).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    bleed(w, h, rgba, reach);
    for (i, a) in alpha.into_iter().enumerate() {
        rgba[i * 4 + 3] = a;
    }
}

/// Fades an on/off alpha mask out over its outermost texels: by the distance from each opaque
/// texel's middle to the nearest transparent one's (off the image counts as transparent), a
/// quarter at one texel, three quarters at two, all from two and a half. Only as far as the
/// painting is a body of paint (a metal patch, a crater, a flat rock: the fade keeps most of it):
/// one of strokes and specks (a scar's or a smudge's dither, a vent's cracks), whose outermost
/// texels are most of it, keeps them, its dither its soft edge (the fade, kept to half of it or
/// less, is not made at all; to seven tenths or more, in full).
fn feather(w: i32, h: i32, rgba: &mut [u8]) {
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && rgba[((y * w + x) * 4 + 3) as usize] >= 128;
    const REACH: i32 = 3;
    let fade: Vec<Option<f32>> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if !inside(x, y) {
                return None;
            }
            let mut nearest = REACH as f32;
            for dy in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    if !inside(x + dx, y + dy) {
                        nearest = nearest.min(((dx * dx + dy * dy) as f32).sqrt());
                    }
                }
            }
            let t = ((nearest - 0.5) / 2.0).clamp(0.0, 1.0);
            Some(t * t * (3.0 - 2.0 * t))
        })
        .collect();
    let (kept, painted) = fade.iter().flatten().fold((0.0f32, 0usize), |(k, n), &a| (k + a, n + 1));
    let share = ((kept / painted.max(1) as f32 - 0.5) / 0.2).clamp(0.0, 1.0);
    let body = share * share * (3.0 - 2.0 * share);
    for (i, a) in fade.into_iter().enumerate() {
        if let Some(a) = a {
            rgba[i * 4 + 3] = ((1.0 - body * (1.0 - a)) * 255.0).round() as u8;
        }
    }
}

/// How far (texels) a painted shadow fades out from an edge of its frame that cuts it.
const SHADOW_CUT_FADE: f32 = 10.0;

/// Softens a painted shadow's edge into a penumbra a few texels wide (two passes of a box blur
/// two texels each way): TA painted its shadows as hard polygons (a lava spire's with a ruler-
/// straight top and side), which enlarged were cut-outs, not shadows, beside soft light.
fn soften(w: i32, h: i32, rgba: &mut [u8]) {
    let mut a: Vec<f32> = (0..w * h).map(|i| rgba[(i * 4 + 3) as usize] as f32).collect();
    const R: i32 = 2;
    for _ in 0..2 {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let src = a.clone();
            for y in 0..h {
                for x in 0..w {
                    let sum: f32 = (-R..=R)
                        .map(|k| {
                            let (sx, sy) = (x + k * dx, y + k * dy);
                            if sx >= 0 && sy >= 0 && sx < w && sy < h { src[(sy * w + sx) as usize] } else { 0.0 }
                        })
                        .sum();
                    a[(y * w + x) as usize] = sum / (2 * R + 1) as f32;
                }
            }
        }
    }
    for (i, v) in a.into_iter().enumerate() {
        rgba[i * 4 + 3] = v.round().clamp(0.0, 255.0) as u8;
    }
}

/// Which edges of its frame (left, right, top, bottom) a painting runs into: a few of its
/// texels lie on them.
fn cut_sides(w: i32, h: i32, rgba: &[u8]) -> [bool; 4] {
    let opaque = |x: i32, y: i32| rgba[((y * w + x) * 4 + 3) as usize] >= 128;
    let on = |n: i32, at: &dyn Fn(i32) -> bool| (0..n).filter(|&k| at(k)).count() >= 3;
    [on(h, &|y| opaque(0, y)), on(h, &|y| opaque(w - 1, y)), on(w, &|x| opaque(x, 0)), on(w, &|x| opaque(x, h - 1))]
}

/// Fades a painted shadow out towards the edges of its frame that cut it (`cut`, see
/// `cut_sides`: TA cropped some of its shadows' frames, a lava spire's: what reached past them
/// lay under the feature's own painting), over `reach` texels, so the frame's straight edge and
/// corner do not show where the shadow runs into it beside the feature.
fn fade_cuts(w: i32, h: i32, rgba: &mut [u8], cut: [bool; 4], reach: f32) {
    if !cut.contains(&true) {
        return;
    }
    for y in 0..h {
        for x in 0..w {
            let away = [x as f32 + 0.5, (w - x) as f32 - 0.5, y as f32 + 0.5, (h - y) as f32 - 0.5];
            let d = (0..4).filter(|&k| cut[k]).map(|k| away[k]).fold(f32::MAX, f32::min);
            let t = (d / reach).clamp(0.0, 1.0);
            let i = ((y * w + x) * 4 + 3) as usize;
            rgba[i] = (rgba[i] as f32 * t * t * (3.0 - 2.0 * t)).round() as u8;
        }
    }
}

/// Spreads the colours of the opaque texels (alpha 128 or more) out into the transparent ones
/// round them, `rings` texels deep, so filtering at the edge never pulls in black.
fn bleed(w: i32, h: i32, rgba: &mut [u8], rings: i32) {
    bleed_from(w, h, rgba, rings, 128);
}

/// As [`bleed`], from the texels of alpha `from` or more (1: a reduced frame's, whose every
/// texel covering anything carries the colour of what it covers).
// (Averages three channels over the same count: one test of it reads better than three
// checked divisions.)
#[allow(clippy::manual_checked_ops)]
fn bleed_from(w: i32, h: i32, rgba: &mut [u8], rings: i32, from: u8) {
    let mut coloured: Vec<bool> = (0..w * h).map(|i| rgba[(i * 4 + 3) as usize] >= from).collect();
    for _ in 0..rings {
        let mut next = coloured.clone();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if coloured[i] {
                    continue;
                }
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= 0 && ny >= 0 && nx < w && ny < h && coloured[(ny * w + nx) as usize] {
                        let j = ((ny * w + nx) * 4) as usize;
                        for k in 0..3 {
                            sum[k] += rgba[j + k] as u32;
                        }
                        n += 1;
                    }
                }
                if n > 0 {
                    for k in 0..3 {
                        rgba[i * 4 + k] = (sum[k] / n) as u8;
                    }
                    next[i] = true;
                }
            }
        }
        coloured = next;
    }
}

/// What a kept feature's painting hands over to its model by (`Sight` in sprite.wgsl; see
/// [`crate::kept`]): where the eye is, whatever is drawn (the reflection's frame has its mirror
/// image), and the game's clock, which the marks on the ground fade by ([`crate::marks`]).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct Sight {
    eye: [f32; 3],
    scale: f32,
    close: f32,
    close_low: f32,
    /// Tenths of a second.
    tenths: u32,
    /// Whether the pictures are the kept features' (1), the marks on the ground (2), or the frame's
    /// own (0): those come with their share worked out.
    kept: u32,
    /// Game seconds.
    now: f32,
    close_built: f32,
    unused: [f32; 2],
}

/// `Sight::kept` for the marks on the ground.
const MARKS: u32 = 2;

pub struct SpriteRenderer {
    pub atlas: SpriteAtlas,
    /// The largest texture the device takes (how far the atlas may grow).
    max_side: u32,
    layout: wgpu::BindGroupLayout,
    texture: wgpu::Texture,
    /// The atlas texture's size (made again when the atlas grows).
    texture_size: (u32, u32),
    frame_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    /// What the frame's own pictures and the kept features' hand over by, and the marks on the ground
    /// fade by ([`Sight`]); and the one hand-over the frame's own have between them, none.
    sights: [wgpu::Buffer; 3],
    no_over: wgpu::Buffer,
    /// The bind group of the kept features' pictures, for those of that serial
    /// (`KeptFeatures::serial`).
    kept_group: Option<(u64, wgpu::BindGroup)>,
    /// The marks on the ground, kind by kind, and whether this frame shows them.
    marks: Vec<KeptMarks>,
    marks_shown: bool,
    /// The classic camera's decals; and what the perspective camera lays on the ground, decals and
    /// features painted lying.
    decal: wgpu::RenderPipeline,
    laid: [wgpu::RenderPipeline; 2],
    cutout: wgpu::RenderPipeline,
    /// Billboards that are rock ([`SpriteInstance::rock`]).
    rock: wgpu::RenderPipeline,
    additive: wgpu::RenderPipeline,
    smoke: wgpu::RenderPipeline,
    /// Billboards, effects and smoke mirrored in the water (reflection.rs).
    reflection: [wgpu::RenderPipeline; 3],
    instance_buffer: wgpu::Buffer,
    /// Each layer's instances (first, count): decals, billboards, effects, smoke, lying.
    batches: [(u32, u32); 5],
    /// How many of the billboards, the last of them, are rock.
    rocks: u32,
    staging: Vec<SpriteInstance>,
    /// The ground the flat pictures lie on: its heights, and its size in cells.
    ground: (wgpu::TextureView, [u32; 2]),
    /// The ground's cells under this frame's decals and lying features (`lay`; first, count), and
    /// whether the decals lie on them (the perspective camera) or are drawn flat (the classic one).
    cells: Vec<LaidCell>,
    cell_buffer: wgpu::Buffer,
    cell_batches: [(u32, u32); 2],
    draped: bool,
    /// The effects and the smoke in the order they are drawn: in the picture, and mirrored.
    in_order: [BackToFront; 2],
    reflection_instances: wgpu::Buffer,
    reflection_batches: [(u32, u32); 2],
}

impl SpriteRenderer {
    pub fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, samples: u32) -> Self {
        use wgpu::{BindingType as B, ShaderStages as S};
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprites"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: S::VERTEX,
                    ty: B::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: S::FRAGMENT,
                    ty: B::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: S::FRAGMENT, ty: B::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                // (This frame's sprites, and the ground's heights: see `vs_laid`.)
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: S::VERTEX,
                    ty: B::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: S::VERTEX,
                    ty: B::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                // (What the kept features' pictures hand over by, and how each does.)
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: S::VERTEX,
                    ty: B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: S::VERTEX,
                    ty: B::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let shader = crate::util::shader(device, "sprites", &shader_source());
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprites"),
            bind_group_layouts: &[Some(frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let instance_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SpriteInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x4, 3 => Float32x4],
        })];
        let cell_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LaidCell>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Uint32, 1 => Uint32],
        })];
        // The scene pass's pipelines, or with `mirrored` those of the reflection pass.
        let make_for = |label: &str, vs: &str, fs: &str, blend: Option<wgpu::BlendState>, depth: wgpu::DepthStencilState, mirrored: bool| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), buffers: if vs == "vs_laid" { &cell_layout } else { &instance_layout }, compilation_options: Default::default() },
                primitive: if mirrored { crate::reflection::primitive() } else { wgpu::PrimitiveState { cull_mode: None, ..Default::default() } },
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState { count: if mirrored { 1 } else { samples }, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState { format: hdr, blend, write_mask: wgpu::ColorWrites::ALL })],
                    // (How many samples a billboard's outline is cut from, and a painting handing over
                    // to its model shares with it.)
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &[("SCENE_SAMPLES", if mirrored { 1.0 } else { samples as f64 })], ..Default::default() },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let make = |label: &str, vs: &str, fs: &str, blend: Option<wgpu::BlendState>, depth: wgpu::DepthStencilState| make_for(label, vs, fs, blend, depth, false);
        let premultiplied = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        // (A fragment's alpha is how much of what lies behind it the effect hides: 0 for plain
        // light; see `additive_color` in sprite.wgsl. The target's alpha is left alone.)
        let additive_blend = Some(wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        });
        let decal_depth = wgpu::DepthStencilState {
            depth_write_enabled: Some(false),
            bias: wgpu::DepthBiasState { constant: -8, slope_scale: -1.0, clamp: 0.0 },
            ..depth_state(false)
        };
        let decal = make("sprite decal", "vs_decal", "fs_decal", premultiplied, decal_depth.clone());
        let laid = [
            make("sprite decal on the ground", "vs_laid", "fs_decal", premultiplied, decal_depth.clone()),
            make("sprite lying", "vs_laid", "fs_lying", premultiplied, decal_depth),
        ];
        let cutout = make("sprite billboard", "vs_billboard", "fs_cutout", None, depth_state(true));
        let rock = make("sprite rock", "vs_rock", "fs_rock", None, depth_state(true));
        let additive = make("sprite additive", "vs_effect", "fs_additive", additive_blend, wgpu::DepthStencilState { depth_write_enabled: Some(false), ..depth_state(false) });
        let smoke = make("sprite smoke", "vs_effect", "fs_smoke", premultiplied, wgpu::DepthStencilState { depth_write_enabled: Some(false), ..depth_state(false) });
        let reflection = [
            make_for("sprite billboard reflection", "vs_billboard", "fs_cutout_reflection", None, depth_state(true), true),
            make_for("sprite additive reflection", "vs_effect", "fs_additive_reflection", additive_blend, wgpu::DepthStencilState { depth_write_enabled: Some(false), ..depth_state(false) }, true),
            make_for("sprite smoke reflection", "vs_effect", "fs_smoke_reflection", premultiplied, wgpu::DepthStencilState { depth_write_enabled: Some(false), ..depth_state(false) }, true),
        ];
        let _ = DEPTH_FORMAT;

        let max_side = device.limits().max_texture_dimension_2d;
        let atlas = SpriteAtlas::new(ATLAS_START, max_side);
        let texture_size = atlas.size();
        let texture = Self::make_texture(device, texture_size);
        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite frames"),
            size: 16 * 1024 * 32,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprites"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let instance_buffer = Self::make_instances(device, 4096);
        // (No ground before a map is loaded.)
        let nowhere = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sprites, no ground"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let ground = (nowhere.create_view(&Default::default()), [0; 2]);
        // (Zeroed, as every new buffer is: not kept, and no hand-over.)
        let zeroed = |label: &str, size: usize, usage: wgpu::BufferUsages| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sights = ["sprites' sight", "kept features' sight", "marks' sight"].map(|label| zeroed(label, size_of::<Sight>(), wgpu::BufferUsages::UNIFORM));
        let no_over = zeroed("sprites' hand-over, none", size_of::<HandOver>(), wgpu::BufferUsages::STORAGE);
        let bind_group = Self::make_bind_group(device, &layout, [&frame_buffer, &instance_buffer, &sights[0], &no_over], &texture, &sampler, &ground.0);
        SpriteRenderer {
            atlas,
            max_side,
            layout,
            texture,
            texture_size,
            frame_buffer,
            bind_group,
            sampler,
            sights,
            no_over,
            kept_group: None,
            marks: Vec::new(),
            marks_shown: false,
            decal,
            laid,
            cutout,
            rock,
            additive,
            smoke,
            reflection,
            instance_buffer,
            batches: [(0, 0); 5],
            rocks: 0,
            staging: Vec::new(),
            ground,
            cells: Vec::new(),
            cell_buffer: Self::make_cells(device, 4096),
            cell_batches: [(0, 0); 2],
            draped: false,
            reflection_instances: Self::make_instances(device, 1024),
            in_order: Default::default(),
            reflection_batches: [(0, 0); 2],
        }
    }

    /// An empty atlas for a new set of sprites (a battle's, the editor's), able to grow to the
    /// largest texture the device takes.
    pub fn reset_atlas(&mut self) {
        self.atlas = SpriteAtlas::new(ATLAS_START, self.max_side);
    }

    fn make_texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sprite atlas"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    fn make_instances(device: &wgpu::Device, n: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite instances"),
            size: (n * std::mem::size_of::<SpriteInstance>()) as u64,
            // (Read by their place too: see `LaidCell`.)
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn make_cells(device: &wgpu::Device, n: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprites' ground cells"),
            size: (n * std::mem::size_of::<LaidCell>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// (The atlas's frames, the pictures, what they hand over by and how each does.)
    fn make_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        [frames, pictures, sight, overs]: [&wgpu::Buffer; 4],
        texture: &wgpu::Texture,
        sampler: &wgpu::Sampler,
        heights: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprites"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frames.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: pictures.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(heights) },
                wgpu::BindGroupEntry { binding: 5, resource: sight.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: overs.as_entire_binding() },
            ],
        })
    }

    /// The bind group anew, one of what it holds having been made anew.
    fn rebind(&mut self, device: &wgpu::Device) {
        self.bind_group = Self::make_bind_group(device, &self.layout, [&self.frame_buffer, &self.instance_buffer, &self.sights[0], &self.no_over], &self.texture, &self.sampler, &self.ground.0);
        self.kept_group = None;
        self.marks.iter_mut().for_each(|m| m.group = None);
    }

    /// The size in cells of the ground there is.
    pub(crate) fn ground_cells(&self) -> [u32; 2] {
        self.ground.1
    }

    /// The kept features' pictures as this frame draws them: seen from `view`, `time` game seconds
    /// in.
    pub(crate) fn sight_kept(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, kept: &KeptFeatures, view: &FoliageView, time: f32) {
        let sight = Sight { eye: view.eye.to_array(), scale: view.scale, close: view.close, close_low: view.close_flat, close_built: view.close_built, tenths: (time * 10.0) as u32, kept: 1, ..Default::default() };
        queue.write_buffer(&self.sights[1], 0, bytemuck::bytes_of(&sight));
        if self.kept_group.as_ref().is_none_or(|(serial, _)| *serial != kept.serial) {
            let group = Self::make_bind_group(device, &self.layout, [&self.frame_buffer, &kept.pictures, &self.sights[1], &kept.overs], &self.texture, &self.sampler, &self.ground.0);
            self.kept_group = Some((kept.serial, group));
        }
    }

    /// The marks on the ground this frame shows, `now` game seconds in: `kinds` of them, each over
    /// those before it. (Not shown in a frame that is not told of them after [`SpriteRenderer::prepare`].)
    pub(crate) fn show_marks(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, kinds: &[&Marks], now: f32) {
        self.marks_shown = true;
        self.marks.truncate(kinds.len());
        for (k, marks) in kinds.iter().enumerate() {
            match self.marks.get_mut(k) {
                Some(kept) if kept.fits(marks) => {}
                Some(kept) => *kept = KeptMarks::new(device, marks, self.ground.1),
                None => self.marks.push(KeptMarks::new(device, marks, self.ground.1)),
            }
            self.marks[k].follow(queue, marks, &self.atlas.frames, self.ground.1);
        }
        if self.marks.iter().all(KeptMarks::is_empty) {
            return;
        }
        queue.write_buffer(&self.sights[2], 0, bytemuck::bytes_of(&Sight { kept: MARKS, now, ..Default::default() }));
        for kept in &mut self.marks {
            if kept.group.is_none() {
                let [pictures, fading] = kept.buffers();
                kept.group = Some(Self::make_bind_group(device, &self.layout, [&self.frame_buffer, pictures, &self.sights[2], fading], &self.texture, &self.sampler, &self.ground.0));
            }
        }
    }

    /// Draws the marks on the ground, over the decals.
    pub(crate) fn draw_marks<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        for kept in self.marks.iter().filter(|m| self.marks_shown && !m.is_empty()) {
            let Some(group) = &kept.group else { continue };
            pass.set_pipeline(if self.draped { &self.laid[0] } else { &self.decal });
            pass.set_bind_group(1, group, &[]);
            if self.draped { kept.draw_laid(pass) } else { kept.draw_flat(pass) }
        }
    }

    /// The features kept are none any more: nothing of theirs is held on to.
    pub(crate) fn forget_kept(&mut self) {
        self.kept_group = None;
    }

    /// Draws a layer of the kept features' pictures, as much of them as `draws` says.
    pub(crate) fn draw_kept<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, layer: SpriteLayer, kept: &'a KeptFeatures, draws: &Draws) {
        match layer {
            SpriteLayer::Decal if kept.draped => self.draw_stretches(pass, &self.laid[0], &kept.cells, &draws.decals),
            SpriteLayer::Decal => self.draw_stretches(pass, &self.decal, &kept.pictures, &draws.decals),
            SpriteLayer::Lying => self.draw_stretches(pass, &self.laid[1], &kept.cells, &draws.lying),
            SpriteLayer::Billboard => {
                self.draw_stretches(pass, &self.cutout, &kept.pictures, &draws.standing);
                self.draw_stretches(pass, &self.rock, &kept.pictures, &draws.rocks);
            }
            SpriteLayer::Effect | SpriteLayer::Smoke => {}
        }
    }

    /// Draws the kept features' standing pictures mirrored in the water (inside the reflection
    /// pass).
    pub(crate) fn draw_kept_reflection<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, kept: &'a KeptFeatures, draws: &Draws) {
        self.draw_stretches(pass, &self.reflection[0], &kept.pictures, &draws.mirrored);
    }

    fn draw_stretches<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a wgpu::RenderPipeline, instances: &'a wgpu::Buffer, stretches: &[std::ops::Range<u32>]) {
        let Some((_, group)) = self.kept_group.as_ref().filter(|_| !stretches.is_empty()) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        for stretch in stretches {
            pass.draw(0..6, stretch.clone());
        }
    }

    /// The ground there is from now on: its heights, and its size in cells.
    pub(crate) fn set_ground(&mut self, device: &wgpu::Device, heights: &wgpu::TextureView, cells: [u32; 2]) {
        self.ground = (heights.clone(), cells);
        self.rebind(device);
    }

    /// Uploads the atlas and this frame's instances (decals, billboards, effects, smoke and the
    /// features lying on the ground).
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        decals: &[SpriteInstance],
        billboards: &[SpriteInstance],
        effects: &[SpriteInstance],
        smoke: &[SpriteInstance],
        lying: &[SpriteInstance],
    ) {
        if self.atlas.dirty {
            let size = self.atlas.size();
            let resized = size != self.texture_size;
            if resized {
                self.texture = Self::make_texture(device, size);
                self.texture_size = size;
            }
            crate::util::write_texture_level(queue, &self.texture, 0, size.0, size.1, &self.atlas.pixels, 4);
            let needed = (self.atlas.frames.len() * std::mem::size_of::<FrameInfo>()) as u64;
            if needed > self.frame_buffer.size() {
                self.frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("sprite frames"),
                    size: needed.next_power_of_two(),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.rebind(device);
            } else if resized {
                self.rebind(device);
            }
            queue.write_buffer(&self.frame_buffer, 0, bytemuck::cast_slice(&self.atlas.frames));
            self.atlas.dirty = false;
        }
        self.marks_shown = false;
        self.staging.clear();
        let mut batches = [(0u32, 0u32); 5];
        for (i, list) in [decals, billboards, effects, smoke, lying].iter().enumerate() {
            batches[i] = (self.staging.len() as u32, list.len() as u32);
            self.staging.extend_from_slice(list);
        }
        // (The rock last of the billboards, in its order.)
        let (first, count) = batches[1];
        let standing = &mut self.staging[first as usize..(first + count) as usize];
        self.rocks = standing.iter().filter(|s| s.is_rock()).count() as u32;
        if self.rocks > 0 {
            standing.sort_by_key(SpriteInstance::is_rock);
        }
        self.batches = batches;
        if self.staging.is_empty() {
            return;
        }
        let bytes = (self.staging.len() * std::mem::size_of::<SpriteInstance>()) as u64;
        if bytes > self.instance_buffer.size() {
            self.instance_buffer = Self::make_instances(device, self.staging.len().next_power_of_two());
            self.rebind(device);
        }
        // (The effects and the smoke between them go once they are in order: `sort_transparency`.)
        for part in [0..batches[2].0 as usize, batches[4].0 as usize..self.staging.len()] {
            if !part.is_empty() {
                queue.write_buffer(&self.instance_buffer, (part.start * std::mem::size_of::<SpriteInstance>()) as u64, bytemuck::cast_slice(&self.staging[part]));
            }
        }
    }

    /// Lays this frame's flat pictures on the ground, for the camera drawing it: finds the ground's
    /// cells under each that are in its view (`min` to `max`, on the ground). Under the classic
    /// camera (`perspective` false) the decals are drawn flat, as TA's are.
    pub(crate) fn lay(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, perspective: bool, view: (glam::Vec2, glam::Vec2)) {
        self.draped = perspective;
        if perspective && self.marks_shown {
            self.marks.iter_mut().for_each(|m| m.lay(device, queue, view));
        }
        self.cells.clear();
        for (batch, layer) in [0usize, 4].into_iter().enumerate() {
            let start = self.cells.len();
            let (first, count) = self.batches[layer];
            if perspective || layer != 0 {
                lay_on_ground(&self.staging, first..first + count, &self.atlas.frames, self.ground.1, view, &mut self.cells);
            }
            self.cell_batches[batch] = (start as u32, (self.cells.len() - start) as u32);
        }
        if self.cells.is_empty() {
            return;
        }
        if std::mem::size_of_val(self.cells.as_slice()) as u64 > self.cell_buffer.size() {
            self.cell_buffer = Self::make_cells(device, self.cells.len().next_power_of_two());
        }
        queue.write_buffer(&self.cell_buffer, 0, bytemuck::cast_slice(&self.cells));
    }

    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, layer: SpriteLayer) {
        let (index, pipeline) = match layer {
            SpriteLayer::Decal if self.draped => return self.draw_laid(pass, 0),
            SpriteLayer::Decal => (0, &self.decal),
            SpriteLayer::Billboard => (1, &self.cutout),
            SpriteLayer::Effect => (2, &self.additive),
            SpriteLayer::Smoke => (3, &self.smoke),
            SpriteLayer::Lying => return self.draw_laid(pass, 1),
        };
        let batch = self.batches[index];
        if layer == SpriteLayer::Billboard {
            let trees = batch.1 - self.rocks;
            self.draw_batch(pass, (batch.0, trees), pipeline);
            self.draw_batch(pass, (batch.0 + trees, self.rocks), &self.rock);
        } else {
            self.draw_batch(pass, batch, pipeline);
        }
    }

    /// Draws the pictures laid on the ground: the decals (0) or the features painted lying (1).
    fn draw_laid<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, batch: usize) {
        let (first, count) = self.cell_batches[batch];
        if count == 0 {
            return;
        }
        pass.set_pipeline(&self.laid[batch]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.cell_buffer.slice(..));
        pass.draw(0..6, first..first + count);
    }

    /// Sort translucent layers for the camera actually drawing this frame (including photos).
    /// A reflection needs its own order: mirroring the camera can reverse two plumes' depth.
    pub(crate) fn sort_transparency(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, depth: [f32; 4], reflected: Option<[f32; 4]>) {
        let [effects, smoke] = [self.batches[2], self.batches[3]];
        let layers = [effects, smoke].map(|(first, count)| &self.staging[first as usize..(first + count) as usize]);
        self.reflection_batches = reflected.map_or_else(Default::default, |_| [(0, effects.1), (effects.1, smoke.1)]);
        if effects.1 + smoke.1 == 0 {
            return;
        }
        let [seen, mirrored] = &mut self.in_order;
        match reflected {
            Some(reflected) if layers[0].len() + layers[1].len() >= MANY_TRANSLUCENT => {
                ta_crew::crew().join(|| seen.put(layers, depth), || mirrored.put(layers, reflected));
            }
            Some(reflected) => {
                seen.put(layers, depth);
                mirrored.put(layers, reflected);
            }
            None => seen.put(layers, depth),
        }
        queue.write_buffer(&self.instance_buffer, u64::from(effects.0) * std::mem::size_of::<SpriteInstance>() as u64, bytemuck::cast_slice(&seen.sprites));
        if reflected.is_some() {
            if std::mem::size_of_val(&mirrored.sprites[..]) as u64 > self.reflection_instances.size() {
                self.reflection_instances = Self::make_instances(device, mirrored.sprites.len().next_power_of_two());
            }
            queue.write_buffer(&self.reflection_instances, 0, bytemuck::cast_slice(&mirrored.sprites));
        }
    }

    /// Draws one layer mirrored in the water (inside the reflection pass). Decals and lying
    /// sprites lie on the ground and are left out.
    pub(crate) fn draw_reflection<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, layer: SpriteLayer) {
        let (index, pipeline) = match layer {
            SpriteLayer::Decal | SpriteLayer::Lying => return,
            SpriteLayer::Billboard => (1, &self.reflection[0]),
            SpriteLayer::Effect => (2, &self.reflection[1]),
            SpriteLayer::Smoke => (3, &self.reflection[2]),
        };
        if index == 2 || index == 3 {
            let (first, count) = self.reflection_batches[index - 2];
            if count > 0 {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.reflection_instances.slice(..));
                pass.draw(0..6, first..first + count);
            }
            return;
        }
        self.draw_batch(pass, self.batches[index], pipeline);
    }

    fn draw_batch<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, (first, count): (u32, u32), pipeline: &'a wgpu::RenderPipeline) {
        if count == 0 {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        pass.draw(0..6, first..first + count);
    }
}

/// Translucent sprites as they are drawn over one another.
#[derive(Default)]
struct BackToFront {
    sprites: Vec<SpriteInstance>,
    /// How far off each is (the farthest the least), and its place among those given.
    order: Vec<u64>,
}

impl BackToFront {
    /// Takes the sprites of each of the `layers`, one layer after the other, each from the farthest to the
    /// nearest along `depth`. Of two as far off the one made first is drawn first, so that puffs in one plane
    /// keep their order.
    fn put(&mut self, layers: [&[SpriteInstance]; 2], depth: [f32; 4]) {
        self.sprites.clear();
        for layer in layers {
            self.order.clear();
            self.order.extend(layer.iter().zip(0u32..).map(|(s, place)| {
                let bits = (s.pos[0] * depth[0] + s.pos[1] * depth[1] + s.pos[2] * depth[2] + depth[3]).to_bits();
                // (Whole numbers in the order `f32::total_cmp` has the distances in, turned round.)
                let near = if bits >> 31 == 1 { !bits } else { bits | 1 << 31 };
                u64::from(!near) << 32 | u64::from(place)
            }));
            self.order.sort_unstable();
            self.sprites.extend(self.order.iter().map(|&key| layer[key as u32 as usize]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rock is told from the sprites that sway, and says its footprint as `fs_rock` reads it.
    #[test]
    fn rock_carries_its_footprint_to_the_shader() {
        let sprite = SpriteInstance::new([0.0; 3], SpriteId(0));
        assert!(!sprite.is_rock() && !sprite.sway(1.0).is_rock() && !sprite.cover(0.5).is_rock());
        let rock = sprite.rock((8, 7));
        assert!(rock.is_rock());
        let size = rock.tint[3].floor() - 2.0;
        assert_eq!(((size % 64.0) * 8.0, (size / 64.0).floor() * 8.0), (64.0, 56.0), "half its footprint, px");
    }

    #[test]
    fn translucent_sprites_follow_view_depth_including_reflections() {
        let original = [
            SpriteInstance::new([1000.0, 10.0, 10.0], SpriteId(0)),
            SpriteInstance::new([0.0, 30.0, 30.0], SpriteId(1)),
            SpriteInstance::new([0.0, 30.0, 30.0], SpriteId(2)),
        ];
        let mut order = BackToFront::default();
        let mut frames = |layers: [&[SpriteInstance]; 2], depth: [f32; 4]| {
            order.put(layers, depth);
            order.sprites.iter().map(|s| s.frame).collect::<Vec<_>>()
        };
        assert_eq!(frames([&original, &[]], [0.0, 0.0, 1.0, 0.0]), [1, 2, 0], "depth, not Euclidean distance; ties stay stable");
        assert_eq!(frames([&original, &[]], [0.0, -2.0, 1.0, 0.0]), [0, 1, 2], "a mirrored view can reverse two plumes");
        assert_eq!(frames([&original[..2], &original], [0.0, 0.0, 1.0, 0.0]), [1, 0, 1, 2, 0], "each layer by itself");
    }

    /// The order is the one a stable sort by the distances gives, whatever they are.
    #[test]
    fn sprites_go_back_to_front_as_a_stable_sort_has_them() {
        let mut dice = crate::kept::tests::Dice(5);
        let odd = [0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -f32::NAN, f32::MIN_POSITIVE, -1.0, f32::MAX];
        for count in [0u32, 1, 2, 7, 60, 5000] {
            let sprites: Vec<SpriteInstance> = (0..count)
                .map(|i| {
                    let z = if i % 11 == 0 { odd[i as usize / 11 % odd.len()] } else { (dice.within(-400.0, 400.0) * 0.25).round() * 4.0 };
                    SpriteInstance::new([dice.within(0.0, 9.0), 0.0, z], SpriteId(i))
                })
                .collect();
            for depth in [[0.0, 0.0, 1.0, 0.0], [0.0, 0.0, -1.0, 50.0], [1.0, 0.0, 0.0, 0.0]] {
                let distance = |s: &SpriteInstance| s.pos[0] * depth[0] + s.pos[1] * depth[1] + s.pos[2] * depth[2] + depth[3];
                let mut want = sprites.clone();
                want.sort_by(|a, b| distance(b).total_cmp(&distance(a)));
                let mut order = BackToFront::default();
                order.put([&[], &sprites], depth);
                assert!(order.sprites.iter().map(|s| s.frame).eq(want.iter().map(|s| s.frame)), "{count} along {depth:?}");
            }
        }
    }

    /// Every cell of the ground a flat picture touches is told, once, however the picture is turned,
    /// and hardly any that it does not; none beyond the map or out of the view.
    #[test]
    fn a_picture_lies_on_every_cell_it_touches() {
        use glam::Vec2;
        use std::collections::HashSet;
        let frame = FrameInfo { uv: [0.0; 4], geom: [64.0, 40.0, 10.0, 30.0] };
        let everywhere = (Vec2::splat(-1e6), Vec2::splat(1e6));
        let under = |s: &SpriteInstance, cells: [u32; 2], view: (Vec2, Vec2)| {
            let mut told = HashSet::new();
            cells_under(s, &frame, cells, view, |x, z| assert!(told.insert((x, z)), "{x}, {z} told twice"));
            told
        };
        for turn in [0.0f32, 0.4, 1.57, 3.0, -2.2] {
            let s = SpriteInstance::new([200.0, 5.0, 150.0], SpriteId(0)).scale(1.5).rotation(turn);
            let told = under(&s, [64, 64], everywhere);
            // (Where the picture's texels fall, as `vs_decal` in sprite.wgsl turns them.)
            let (sin, cos) = turn.sin_cos();
            let texels = (0..=160).flat_map(|v| (0..=256).map(move |u| [(u as f32 / 4.0 - 10.0) * 1.5, (v as f32 / 4.0 - 30.0) * 1.5]));
            let touched: HashSet<(u32, u32)> = texels.map(|[u, v]| (((200.0 + u * cos - v * sin) / 16.0) as u32, ((150.0 + u * sin + v * cos) / 16.0) as u32)).collect();
            assert!(touched.is_subset(&told), "turned {turn}: {:?} left out", touched.difference(&told));
            assert!(told.len() <= touched.len() + 14, "turned {turn}: {} cells for the {} it touches", told.len(), touched.len());
            // What is out of the view, or beyond the map's edges, is left out.
            let near = under(&s, [64, 64], (Vec2::new(208.0, 0.0), Vec2::new(1024.0, 1024.0)));
            assert!(near.iter().all(|c| c.0 >= 13) && near == told.iter().copied().filter(|c| c.0 >= 13).collect());
            assert!(under(&s, [13, 9], everywhere).iter().all(|c| c.0 < 13 && c.1 < 9));
            assert!(under(&s, [0, 0], everywhere).is_empty(), "no map, no ground");
        }
        for corner in [[-300.0, 0.0, 40.0], [f32::NAN, 0.0, 40.0]] {
            assert!(under(&SpriteInstance::new(corner, SpriteId(0)), [64, 64], everywhere).is_empty(), "{corner:?}");
        }
    }

    /// Laid by the thousand, on every core, flat pictures lie as they do one after another; and never on more cells
    /// than there is room for.
    #[test]
    fn many_flat_pictures_lie_as_one_after_another() {
        let mut dice = crate::kept::tests::Dice(9);
        let frames = [[64.0, 40.0, 10.0, 30.0], [20.0, 20.0, 10.0, 10.0]].map(|geom| FrameInfo { uv: [0.0; 4], geom });
        let view = (glam::Vec2::new(300.0, 0.0), glam::Vec2::new(1900.0, 1500.0));
        let sprites: Vec<SpriteInstance> = (0..3000).map(|i| SpriteInstance::new([dice.within(0.0, 2048.0), 0.0, dice.within(0.0, 2048.0)], SpriteId(i % 3)).rotation(dice.within(0.0, 6.0))).collect();
        let mut want = Vec::new();
        for (i, s) in sprites.iter().enumerate().skip(100) {
            if let Some(frame) = frames.get(s.frame as usize) {
                cells_under(s, frame, [128, 128], view, |x, z| want.push(LaidCell { sprite: i as u32, cell: x | z << 16 }));
            }
        }
        let before = LaidCell { sprite: 7, cell: 7 };
        let mut laid = vec![before];
        lay_on_ground(&sprites, 100..3000, &frames, [128, 128], view, &mut laid);
        assert!(laid[0] == before && laid[1..] == want && want.len() > 5000, "{} cells", want.len());
        // (All over the map, each on some 40,000 cells.)
        let vast: Vec<SpriteInstance> = (0..600).map(|_| SpriteInstance::new([1600.0, 0.0, 1600.0], SpriteId(1)).scale(400.0)).collect();
        for count in [20, 600] {
            let mut laid = vec![before];
            lay_on_ground(&vast[..count], 0..count as u32, &frames, [200, 200], (glam::Vec2::splat(-1e6), glam::Vec2::splat(1e6)), &mut laid);
            assert_eq!((laid.len(), laid.last().unwrap().sprite), (MOST_LAID, 13), "{count} of them");
        }
    }

    #[test]
    #[ignore = "requires a GPU; run explicitly for rendering changes"]
    fn gpu_sprite_filter_stays_in_frame_and_effects_do_not_sway() {
        use crate::gpu::CheckedBufferInit;
        let source = include_str!("shaders/sprite.wgsl");
        let section = |start: &str, end: &str| {
            let at = source.find(start).expect(start);
            &source[at..at + source[at..].find(end).expect(end)]
        };
        // Execute the production filter and vertex function. The wind is a known displacement
        // so the test can distinguish a feature's sway from an effect's opacity/cover field.
        let shader = format!(
            r#"
{}
{}
{}
{}
struct Frame {{ view_proj: mat4x4<f32>, billboard_right: vec4<f32>, billboard_up: vec4<f32>, camera_pos: vec4<f32>, wind: vec4<f32>, }};
var<private> frame: Frame;
fn wind_bend(p: vec3<f32>, h: f32, rise: f32) -> vec3<f32> {{ return vec3<f32>(2.0, 0.0, 0.0); }}
@group(0) @binding(5) var<storage, read_write> results: array<vec4<f32>>;
@compute @workgroup_size(1)
fn check() {{
    frame.view_proj = mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    frame.billboard_right = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    frame.billboard_up = vec4<f32>(0.0, 1.0, 0.0, 0.0);
    frame.camera_pos = vec4<f32>(0.0, 10.0, 20.0, 1.0);
    frame.wind = vec4<f32>(0.0, 0.0, 1.0, 0.0);
    var vertex: VIn;
    vertex.vi = 0u;
    vertex.pos = vec3<f32>(0.0);
    vertex.frame_index = 0u;
    vertex.params = vec4<f32>(1.0, 1.0, 1.0, 0.0);
    vertex.tint = vec4<f32>(1.0, 1.0, 1.0, 0.15);
    results[0] = vec4<f32>(hd_sprite(vec2<f32>(0.255), vec4<f32>(0.25, 0.25, 0.75, 0.75)), 1.0);
    results[1] = vec4<f32>(billboard_vertex(vertex, false).world, 1.0);
    results[2] = vec4<f32>(billboard_vertex(vertex, true).world, 1.0);
}}
"#,
            section("struct SpriteFrame", "fn corner").replace("@group(1)", "@group(0)"),
            section("fn corner", "@vertex"),
            section("fn billboard_vertex", "@vertex").to_owned() + section("fn standing_order", "// A decal"),
            section("fn hd_sprite", "// Opaque-ish")
        );
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let module = crate::util::shader_standalone(&device, "sprite regression", &shader);
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("check"), compilation_options: Default::default(), cache: None });
        let frame = FrameInfo { uv: [0.25, 0.25, 0.75, 0.75], geom: [2.0, 2.0, 1.0, 1.0] };
        let frames = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&frame), usage: wgpu::BufferUsages::STORAGE });
        let texture = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        let pixels: Vec<_> = (0..16).flat_map(|i| if (1..3).contains(&(i % 4)) && (1..3).contains(&(i / 4)) { [255u8, 0, 0, 255] } else { [0u8, 255, 0, 255] }).collect();
        crate::util::write_texture_level(&queue, &texture, 0, 4, 4, &pixels, 4);
        let results = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 48, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 48, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None, layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frames.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 5, resource: results.as_entire_binding() },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&results, 0, &read, 0, 48);
        queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let bytes = read.get_mapped_range(..).unwrap();
        let values: &[f32] = bytemuck::cast_slice(&bytes);
        // Hue calming preserves the red texel's light, with no neighbouring green contribution.
        assert!((values[0] - 1.0).abs() < 1e-5 && values[1].abs() < 1e-5 && values[2].abs() < 1e-5, "edge colour: {:?}", &values[..3]);
        assert!((values[4] + 1.0).abs() < 1e-5, "effect moved in the wind: {}", values[4]);
        assert!((values[8] - values[4] - 1.7).abs() < 1e-5, "standing feature should still sway");
    }

    /// A kept feature's painting hands over by the very share its model is drawn with
    /// (`HandOver::shown`), whatever the distance; of pictures shown in turn it shows the one the
    /// game's clock is at; what is all handed over is not drawn; and the frame's own sprites are
    /// drawn as they come.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn gpu_kept_paintings_hand_over_as_their_models_do() {
        use crate::gpu::CheckedBufferInit;
        use crate::kept::{Stands, tests::Dice};
        const COUNT: usize = 4096;
        let source = include_str!("shaders/sprite.wgsl");
        let section = |start: &str, end: &str| {
            let at = source.find(start).expect(start);
            source[at..at + source[at..].find(end).expect(end)].replace("@group(1)", "@group(0)")
        };
        // The production vertex function, a sprite at each place of the buffer.
        let shader = format!(
            r#"
{}
{}
{}
{}
struct Frame {{ view_proj: mat4x4<f32>, billboard_right: vec4<f32>, billboard_up: vec4<f32>, camera_pos: vec4<f32>, wind: vec4<f32>, }};
var<private> frame: Frame;
fn wind_bend(p: vec3<f32>, h: f32, rise: f32) -> vec3<f32> {{ return vec3<f32>(0.0); }}
@group(0) @binding(7) var<storage, read_write> results: array<vec4<f32>>;
@compute @workgroup_size(1)
fn check(@builtin(global_invocation_id) id: vec3<u32>) {{
    frame.view_proj = mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    frame.billboard_right = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    frame.billboard_up = vec4<f32>(0.0, 1.0, 0.0, 0.0);
    frame.camera_pos = vec4<f32>(0.0, 10.0, 20.0, 1.0);
    var vertex: VIn;
    vertex.vi = 0u;
    vertex.pos = vec3<f32>(0.0);
    vertex.frame_index = 3u;
    vertex.params = vec4<f32>(1.0, 1.0, 1.0, 0.0);
    vertex.tint = vec4<f32>(1.0);
    let out = standing_vertex(vertex, id.x);
    results[id.x] = vec4<f32>(left_of(id.x), out.params.z, out.clip.z, out.uv.x);
}}
"#,
            section("struct SpriteFrame", "fn corner"),
            section("fn corner", "@vertex"),
            section("struct HandOver", "fn billboard_vertex"),
            section("fn billboard_vertex", "@vertex") + &section("fn standing_order", "// A decal"),
        );
        let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let module = crate::util::shader_standalone(&device, "hand-over regression", &shader);
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("check"), compilation_options: Default::default(), cache: None });
        let storage = |contents: &[u8]| device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: None, contents, usage: wgpu::BufferUsages::STORAGE });
        // (Each frame's texture coordinates say which it is.)
        let frames: Vec<FrameInfo> = (0..16).map(|i| FrameInfo { uv: [i as f32 / 16.0, 0.0, (i + 1) as f32 / 16.0, 1.0], geom: [2.0, 2.0, 1.0, 1.0] }).collect();
        let mut dice = Dice(11);
        let all: Vec<(HandOver, u32, u32)> = (0..COUNT)
            .map(|i| {
                let middle = glam::Vec3::new(dice.within(-900.0, 900.0), dice.within(0.0, 150.0), dice.within(-900.0, 900.0));
                let over = if i % 9 == 0 { HandOver::default() } else { HandOver::new(middle, dice.within(4.0, 120.0), [Stands::Scenery, Stands::Scenery, Stands::Plant, Stands::Building][(dice.roll() % 4) as usize], dice.roll() << 8) };
                let count = [0, 0, 2, 5, 12][i % 5];
                (over, count, if count == 0 { 0 } else { dice.roll() % count })
            })
            .collect();
        let overs: Vec<HandOver> = all.iter().map(|&(over, count, first)| over.in_turn(count as u16, first as u16)).collect();
        // (And marks on the ground in the features' place: some not made yet, some gone.)
        let mut marks = Marks::new(60.0, 0.6, COUNT);
        (0..COUNT).for_each(|_| marks.add(crate::Mark { picture: SpriteInstance::new([0.0; 3], SpriteId(0)), born: dice.within(30.0, 130.0) }));
        let fading: Vec<HandOver> = marks.iter().map(|m| marks.fading(m)).collect();
        let (frames, overs, fading) = (storage(bytemuck::cast_slice(&frames)), storage(bytemuck::cast_slice(&overs)), storage(bytemuck::cast_slice(&fading)));
        let size = (COUNT * 16) as u64;
        let results = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let (mut same, mut partly, mut gone) = (0, 0, 0);
        for (round, (kept, close, up)) in [(1, 1.0, 60.0), (1, 0.62, 300.0), (1, 0.3, 700.0), (1, 1.0, 2500.0), (0, 1.0, 60.0), (MARKS, 1.0, 60.0)].into_iter().enumerate() {
            let view = FoliageView { eye: glam::Vec3::new(40.0, up, 90.0), close, close_flat: close * 0.9, close_built: 1.0 - close * 0.5, scale: 1500.0, ..Default::default() };
            let tenths = 1234 + round as u32 * 7;
            let sight = Sight { eye: view.eye.to_array(), scale: view.scale, close: view.close, close_low: view.close_flat, close_built: view.close_built, tenths, kept, now: 123.4, ..Default::default() };
            let sight = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&sight), usage: wgpu::BufferUsages::UNIFORM });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[(0, &frames), (5, &sight), (6, if kept == MARKS { &fading } else { &overs }), (7, &results)].map(|(binding, buffer)| wgpu::BindGroupEntry { binding, resource: buffer.as_entire_binding() }),
            });
            let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(COUNT as u32, 1, 1);
            }
            encoder.copy_buffer_to_buffer(&results, 0, &read, 0, size);
            queue.submit([encoder.finish()]);
            read.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
            device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
            let bytes = read.get_mapped_range(..).unwrap();
            let values: &[[f32; 4]] = bytemuck::cast_slice(&bytes);
            if kept == MARKS {
                let mut ended = 0;
                for (mark, &[left, drawn, depth, u]) in marks.iter().zip(values) {
                    let want = marks.left(mark, 123.4);
                    assert!((left - want).abs() < 1e-5, "{left} left of {mark:?}, not {want}");
                    ended += usize::from(left == 0.0);
                    assert!(if left > 0.0 { (drawn, u) == (left, 3.0 / 16.0) } else { depth > 1.0 }, "drawn as strong as that, or not at all");
                }
                assert!((1000..2000).contains(&ended), "{ended} gone");
                continue;
            }
            for (&(over, count, first), &[left, drawn, depth, u]) in all.iter().zip(values) {
                if kept == 0 {
                    assert_eq!((left, drawn, u), (1.0, 1.0, 3.0 / 16.0), "the frame's own, as it comes");
                    continue;
                }
                // (One with no model hands over to nothing, however near.)
                let want = if over == HandOver::default() { 1.0 } else { 1.0 - over.shown(&view, over.pixels(&view)) };
                // (A distance is a rounding apart on the two: of 256ths, one at most.)
                assert!((left - want).abs() <= 1.0 / 256.0, "{left} left, not {want}: {over:?}");
                assert_eq!(left * 256.0, (left * 256.0).round());
                same += (left == want) as usize;
                partly += (left > 0.0 && left < 1.0) as usize;
                if left > 0.0 {
                    let frame = 3 + if count > 1 { (tenths + first) % count } else { 0 };
                    assert_eq!((drawn, u), (left, frame as f32 / 16.0));
                } else {
                    gone += 1;
                    assert!(depth > 1.0, "nothing left: out of the view");
                }
            }
        }
        assert!(same > COUNT * 4 * 995 / 1000 && partly > 100 && gone > 1000, "{same} the same, {partly} partly, {gone} gone");
    }

    /// A decal's edge colours spread into the transparent texels round it (filtering at its edge
    /// fades into the ground, not through black), its transparency kept.
    #[test]
    fn edge_colours_bleed_into_the_transparent_texels() {
        // A 6 x 1 strip: two opaque texels on the left, then four transparent ones.
        let mut rgba = vec![200, 100, 50, 255, 200, 100, 50, 255];
        rgba.extend([0u8; 16]);
        bleed(6, 1, &mut rgba, 2);
        assert_eq!(&rgba[8..12], &[200, 100, 50, 0], "the first ring takes the edge's colour");
        assert_eq!(&rgba[12..16], &[200, 100, 50, 0], "so does the second");
        assert_eq!(&rgba[16..20], &[0, 0, 0, 0], "and no further");
    }

    /// A painted shadow fades out towards an edge of its frame that cuts it, and nowhere else.
    #[test]
    fn shadows_fade_where_their_frame_cuts_them() {
        // 30 x 30: the top 20 rows opaque, running into the frame's top, left and right edges.
        let (w, h) = (30i32, 30i32);
        let mut rgba: Vec<u8> = (0..w * h).flat_map(|i| if i / w < 20 { [0, 0, 0, 255] } else { [0, 0, 0, 0] }).collect();
        let cut = cut_sides(w, h, &rgba);
        assert_eq!(cut, [true, true, true, false], "cut at its left, right and top");
        fade_cuts(w, h, &mut rgba, cut, 10.0);
        let alpha = |x: i32, y: i32| rgba[((y * w + x) * 4 + 3) as usize];
        assert!(alpha(15, 0) < 10, "faded at the top edge: {}", alpha(15, 0));
        assert!(alpha(0, 15) < 10, "and at the left: {}", alpha(0, 15));
        assert_eq!(alpha(15, 15), 255, "not in the middle");
        assert_eq!(alpha(15, 19), 255, "nor at its own edge, inside the frame");
        assert_eq!(alpha(15, 25), 0, "transparent as it was");
    }

    /// A decal painted as a patch (a body of paint) fades out over its outermost texels; one of
    /// specks (a dithered scar, a frond's leaves) and a plant keep every texel as painted.
    #[test]
    fn only_patches_fade_at_their_edges() {
        let mut palette = Palette::default();
        palette.colors[7] = [90, 140, 60];
        const N: usize = 20;
        let frame = |opaque: Vec<bool>| GafFrame {
            image: ta_formats::image::IndexedImage { width: N as u32, height: N as u32, pixels: opaque.iter().map(|&o| if o { 7 } else { 0 }).collect(), opaque },
            origin_x: 0,
            origin_y: 0,
            transparency_index: 0,
            duration: 0,
        };
        let alphas = |atlas: &SpriteAtlas, id: SpriteId| {
            let f = atlas.frame(id);
            let (x0, y0) = ((f.uv[0] * 256.0).round() as usize, (f.uv[1] * 256.0).round() as usize);
            (0..N * N).map(|i| atlas.pixels[((y0 + i / N) * 256 + x0 + i % N) * 4 + 3]).collect::<Vec<u8>>()
        };
        let mut atlas = SpriteAtlas::new(256, 256);
        // A disc sixteen texels across.
        let middle = (N / 2) as f32 - 0.5;
        let disc: Vec<bool> = (0..N * N).map(|i| ((i % N) as f32 - middle).hypot((i / N) as f32 - middle) < 8.0).collect();
        let id = atlas.add_gaf_decal(&frame(disc.clone()), &palette, false).unwrap();
        let patch = alphas(&atlas, id);
        assert_eq!(patch[10 * N + 10], 255, "a patch's middle as painted");
        assert!(disc[10 * N + 2] && patch[10 * N + 2] < 64, "its rim faded ({})", patch[10 * N + 2]);
        // Every other texel: specks.
        let specks: Vec<bool> = (0..N * N).map(|i| (i % N + i / N).is_multiple_of(2)).collect();
        let id = atlas.add_gaf_decal(&frame(specks.clone()), &palette, false).unwrap();
        let a = alphas(&atlas, id);
        assert!(specks.iter().zip(&a).all(|(&o, &a)| a == if o { 255 } else { 0 }), "specks as painted");
        let id = atlas.add_gaf_decal(&frame(disc.clone()), &palette, true).unwrap();
        let a = alphas(&atlas, id);
        assert!(disc.iter().zip(&a).all(|(&o, &a)| a == if o { 255 } else { 0 }), "a plant as painted");
    }

    /// A GAF frame's transparent texels next to its edge take the edge's colour (a shadow's stay
    /// black), its opaque texels and its transparency as they were.
    #[test]
    fn gaf_frames_carry_their_edge_colours_out() {
        let mut palette = Palette::default();
        palette.colors[7] = [200, 100, 50];
        let frame = |w: u32| GafFrame {
            image: ta_formats::image::IndexedImage { width: w, height: 1, pixels: vec![7, 7, 0, 0, 0], opaque: vec![true, true, false, false, false] },
            origin_x: 0,
            origin_y: 0,
            transparency_index: 0,
            duration: 0,
        };
        let mut atlas = SpriteAtlas::new(64, 256);
        let texels = |atlas: &SpriteAtlas, id: SpriteId| {
            let f = atlas.frame(id);
            let (x, y) = ((f.uv[0] * 64.0).round() as usize, (f.uv[1] * 64.0).round() as usize);
            (0..5).map(|k| atlas.pixels[(y * 64 + x + k) * 4..(y * 64 + x + k) * 4 + 4].to_vec()).collect::<Vec<_>>()
        };
        let id = atlas.add_gaf(&frame(5), &palette, false).unwrap();
        let t = texels(&atlas, id);
        assert_eq!(t[1], palette.rgba(7).to_vec(), "opaque as painted");
        assert_eq!(t[2], vec![200, 100, 50, 0], "the edge's colour, transparent");
        assert_eq!(t[3], vec![200, 100, 50, 0], "two texels out");
        assert_eq!(t[4], vec![0, 0, 0, 0], "no further");
        let shadow = atlas.add_gaf(&frame(5), &palette, true).unwrap();
        assert_eq!(texels(&atlas, shadow)[2][..3], [0, 0, 0], "a shadow's stay black (its penumbra spreads into them)");
    }

    /// A frame read reduced is drawn as big as it was painted, cropped to what it covers (and
    /// the colours carried round that), its origin where it was; an empty one is one texel.
    #[test]
    fn reduced_frames_are_drawn_as_big_as_painted() {
        // 8 x 6 texels at 2.5 pixels each (a 20 x 15 frame, origin 10, 7): a red texel at
        // (3, 2) and a faint blue one beside it.
        let mut rgba = vec![0u8; 8 * 6 * 4];
        rgba[(2 * 8 + 3) * 4..(2 * 8 + 3) * 4 + 4].copy_from_slice(&[255, 0, 0, 255]);
        rgba[(2 * 8 + 4) * 4..(2 * 8 + 4) * 4 + 4].copy_from_slice(&[0, 0, 255, 64]);
        let frame = ReducedFrame { width: 8, height: 6, rgba, scale: 2.5, full_width: 20, full_height: 15, origin_x: 10, origin_y: 7, duration: 0 };
        let mut atlas = SpriteAtlas::new(64, 64);
        let id = atlas.add_reduced(frame.clone()).unwrap();
        let f = *atlas.frame(id);
        // Texels 1 to 6 across, 0 to 4 down (two round what it covers): 15 x 12.5 pixels, its
        // corner 2.5 pixels in from the frame's, so its origin 2.5 nearer.
        assert_eq!(f.geom, [15.0, 12.5, 7.5, 7.0]);
        assert_eq!((((f.uv[2] - f.uv[0]) * 64.0).round(), ((f.uv[3] - f.uv[1]) * 64.0).round()), (6.0, 5.0));
        let texel = |x: usize, y: usize| {
            let (x0, y0) = ((f.uv[0] * 64.0).round() as usize, (f.uv[1] * 64.0).round() as usize);
            atlas.pixels[((y0 + y) * 64 + x0 + x) * 4..((y0 + y) * 64 + x0 + x) * 4 + 4].to_vec()
        };
        assert_eq!(texel(2, 2), [255, 0, 0, 255], "the red texel, as read");
        assert_eq!(texel(3, 2), [0, 0, 255, 64], "the faint one keeps its own colour");
        assert_eq!(texel(4, 2), [0, 0, 255, 0], "its colour carried out, transparent");
        assert_eq!(texel(0, 0), [255, 0, 0, 0], "two rings out");
        let empty = ReducedFrame { rgba: vec![0; 8 * 6 * 4], ..frame };
        let id = atlas.add_reduced(empty).unwrap();
        assert_eq!(atlas.frame(id).geom, [2.5, 2.5, 10.0, 7.0], "one texel, drawing nothing");
    }

    #[test]
    fn a_frames_edges_go_on_unseen_in_its_padding() {
        let mut atlas = SpriteAtlas::new(16, 16);
        // (Two texels by two, each of a colour of its own.)
        let texels: Vec<[u8; 4]> = (1..=4).map(|k| [k * 10, k * 20, k * 30, 200 + k]).collect();
        atlas.add_rgba(1, 1, &[9; 4], 0.0, 0.0).unwrap();
        atlas.add_rgba(2, 2, texels.as_flattened(), 0.0, 0.0).unwrap();
        let left = 1 + 2 * PAD;
        for y in 0..2 + 2 * PAD {
            for x in 0..2 + 2 * PAD {
                let inside = |n: u32| (PAD..2 + PAD).contains(&n);
                let nearest = |n: u32| n.saturating_sub(PAD).min(1);
                let mut wanted = texels[(nearest(y) * 2 + nearest(x)) as usize];
                if !(inside(x) && inside(y)) {
                    wanted[3] = 0;
                }
                let at = ((y * atlas.width + left + x) * 4) as usize;
                assert_eq!(atlas.pixels[at..at + 4], wanted, "{x}, {y}");
            }
        }
    }

    /// A full atlas grows (taller, then wider), keeping every frame where it was and their uvs
    /// right; at the largest side it takes no more.
    #[test]
    fn the_atlas_grows_when_full() {
        let mut atlas = SpriteAtlas::new(64, 256);
        let tile = |c: u8| vec![c; 30 * 30 * 4];
        let mut ids = Vec::new();
        while let Some(id) = atlas.add_rgba(30, 30, &tile(ids.len() as u8), 0.0, 0.0) {
            ids.push(id);
        }
        assert_eq!(atlas.size(), (256, 256), "grew to the largest side");
        // 32 px a frame with its padding: 8 shelves of 8 in 256 x 256.
        assert_eq!(ids.len(), 64);
        for (k, &id) in ids.iter().enumerate() {
            let f = atlas.frame(id);
            let (x, y) = ((f.uv[0] * 256.0).round() as usize, (f.uv[1] * 256.0).round() as usize);
            assert_eq!(((f.uv[2] - f.uv[0]) * 256.0).round(), 30.0);
            assert_eq!(atlas.pixels[(y * 256 + x) * 4], k as u8, "frame {k} where its uvs say");
            assert_eq!(atlas.pixels[((y + 29) * 256 + x + 29) * 4], k as u8);
        }
        assert!(atlas.add_rgba(30, 30, &tile(0), 0.0, 0.0).is_none(), "full at the largest side");
        assert!(atlas.add_rgba(300, 2, &[0; 300 * 2 * 4], 0.0, 0.0).is_none(), "wider than the largest side");
    }
}
