//! The steelwork the interface is built of: conduits, the bolted fittings where they meet, a button's
//! two ends and its rails, worn order plates, rings and sleeves, and the etched wall it all hangs on.
//! Original parts, modelled and lit by `tools/look/steel.py` (the wall and the two sides' signs by
//! `tools/look/wall.py`), packed by `tools/look/pack.py` into `crates/ta_ui/steel/`.
//!
//! The parts are drawn there at several times the size they are ever seen at. For each display they are
//! made once at its own pixels ([`sheet`]: a part's anchor on a pixel's corner, its light, bolts and
//! shadow as they fall on that grid), at the few weights the interface uses, and put up one to one: sharp
//! at every scale, and a conduit goes into its fitting without a step. A context keeps its own; they are
//! made again when its scale changes.
//!
//! [`Works`] puts them up: pieces in the order they go on, with flat and shaded faces between them, all in
//! one mesh.
use std::sync::{Arc, Mutex, OnceLock};

use egui::epaint::Vertex;
use egui::{Color32, ColorImage, Context, Id, Mesh, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2, pos2, vec2};

const COLOURS: &[u8] = include_bytes!("../steel/steel.jpg");
const COVER: &[u8] = include_bytes!("../steel/steel_cover.png");
const TABLE: &str = include_str!("../steel/steel.txt");
const WALL: &[u8] = include_bytes!("../steel/wall.jpg");
const SIGNS: &[u8] = include_bytes!("../steel/signs.png");

/// A conduit's thickness at weight 1, points: what [`weight_of`] measures by.
pub const CONDUIT: f32 = 8.8;
/// A divider's bar's thickness at weight 1, points.
const BAR: f32 = 7.2;
/// How far a frame's bolts reach out from the middle of its conduits, at weight 1.
const REACH: f32 = 14.4;
/// The weights the parts are made at.
const WEIGHTS: [f32; 4] = [0.62, 0.74, 0.86, 1.0];

// ---- What the parts are made from ------------------------------------------------------------

/// A part as `tools/look/pack.py` lists it: its cell in the picture and its anchor in the cell, in points.
#[derive(Clone, Copy, Debug)]
struct Cell {
    at: Pos2,
    size: Vec2,
    anchor: Vec2,
}

/// The picture the parts are made from: its colours multiplied by how much they cover, so that nothing of
/// what is not there comes in as it is made smaller.
struct Master {
    width: usize,
    height: usize,
    /// Its pixels a point.
    scale: f32,
    texels: Vec<[u8; 4]>,
    cells: Vec<(&'static str, Cell)>,
}

impl Master {
    fn cell(&self, part: &str) -> Cell {
        self.cells.iter().find(|(name, _)| *name == part).map(|(_, cell)| *cell).unwrap_or_else(|| panic!("no part {part} in steel.txt"))
    }
}

/// The master as it is kept: decoded once, by whoever needs it first ([`read_ahead`]).
fn master() -> &'static Master {
    static MASTER: OnceLock<Master> = OnceLock::new();
    MASTER.get_or_init(|| {
        let colours = image::load_from_memory_with_format(COLOURS, image::ImageFormat::Jpeg).expect("the parts' colours").into_rgb8();
        let cover = image::load_from_memory_with_format(COVER, image::ImageFormat::Png).expect("the parts' cover").into_luma8();
        assert_eq!(colours.dimensions(), cover.dimensions());
        let texels = colours.pixels().zip(cover.pixels()).map(|(colour, cover)| {
            let cover = cover.0[0];
            let [r, g, b] = colour.0.map(|v| ((u32::from(v) * u32::from(cover) + 127) / 255) as u8);
            [r, g, b, cover]
        });
        let (mut scale, mut cells) = (4.0, Vec::new());
        for line in TABLE.lines().filter(|line| !line.starts_with('#')) {
            let mut words = line.split_ascii_whitespace();
            let Some(name) = words.next() else { continue };
            let n: Vec<f32> = words.filter_map(|word| word.parse().ok()).collect();
            match n[..] {
                [s] if name == "scale" => scale = s,
                [x, y, w, h, ax, ay] => cells.push((name, Cell { at: pos2(x, y), size: vec2(w, h), anchor: vec2(ax, ay) })),
                _ => panic!("steel.txt: {line}"),
            }
        }
        Master { width: colours.width() as usize, height: colours.height() as usize, scale, texels: texels.collect(), cells }
    })
}

/// Reads the parts' picture, the wall's and the signs' on a thread of its own, ahead of the first frame that draws them.
pub fn read_ahead() {
    let _ = std::thread::Builder::new().name("steelwork".into()).spawn(|| {
        master();
        wall_picture();
        crate::hall::castings();
    });
}

// ---- The pieces ------------------------------------------------------------------------------

macro_rules! pieces {
    ($($piece:ident = $part:literal $anchor:expr, $reach:expr, $open:expr;)*) => {
        /// A piece of the steelwork, as it is put up: a part, or the part of one round one of its corners.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Piece { $($piece),* }
        /// Each piece: its part, its anchor there (from the part's own), how far it reaches from that (left, up,
        /// right, down; none: to the cell's edge), and the sides it goes on past, where the next piece takes over.
        const PIECES: &[(Piece, &str, [f32; 2], Option<[f32; 4]>, Open)] = &[$((Piece::$piece, $part, $anchor, $reach, $open)),*];
    };
}

/// The sides a piece goes on past (left, top, right, bottom): it is whole pixels there, never a pixel half covered.
type Open = [bool; 4];
const SHUT: Open = [false; 4];
const ALONG: Open = [true, false, true, false];
const DOWN: Open = [false, true, false, true];

pieces! {
    PipeH = "pipe_h" [0.0, 0.0], None, ALONG;
    PipeV = "pipe_v" [0.0, 0.0], None, DOWN;
    BarH = "bar_h" [0.0, 0.0], None, ALONG;
    BarV = "bar_v" [0.0, 0.0], None, DOWN;
    RodH = "rod_h" [0.0, 0.0], None, ALONG;
    TopLeft = "corner_tl" [0.0, 0.0], None, [false, false, true, true];
    TopRight = "corner_tr" [0.0, 0.0], None, [true, false, false, true];
    BottomLeft = "corner_bl" [0.0, 0.0], None, [false, true, true, false];
    BottomRight = "corner_br" [0.0, 0.0], None, [true, true, false, false];
    SleeveH = "sleeve_h" [0.0, 0.0], None, SHUT;
    SleeveV = "sleeve_v" [0.0, 0.0], None, SHUT;
    CollarH = "collar_h" [0.0, 0.0], None, SHUT;
    CollarV = "collar_v" [0.0, 0.0], None, SHUT;
    Node = "node" [0.0, 0.0], None, SHUT;
    Keeper = "keeper" [0.0, 0.0], None, SHUT;
    RingRight = "ring_r" [0.0, 0.0], None, [true, false, false, false];
    RingLeft = "ring_l" [0.0, 0.0], None, [false, false, true, false];
    RingDown = "ring_d" [0.0, 0.0], None, [false, true, false, false];
    Socket = "socket" [0.0, 0.0], None, SHUT;
    Bolt = "bolt" [0.0, 0.0], None, SHUT;
    GripTop = "grip_v" [0.0, 0.0], Some([12.0, 6.0, 22.0, 36.0]), DOWN;
    GripBottom = "grip_v" [0.0, 72.0], Some([12.0, 36.0, 22.0, 20.0]), DOWN;
    GripLeft = "grip_h" [0.0, 0.0], Some([6.0, 12.0, 36.0, 22.0]), ALONG;
    GripRight = "grip_h" [72.0, 0.0], Some([36.0, 12.0, 20.0, 22.0]), ALONG;
    ButtonTopLeft = "button" [0.0, 0.0], Some([6.0, 6.0, 90.0, 24.0]), SHUT;
    ButtonTopRight = "button" [180.0, 0.0], Some([90.0, 6.0, 16.0, 24.0]), SHUT;
    ButtonBottomLeft = "button" [0.0, 48.0], Some([6.0, 24.0, 90.0, 18.0]), SHUT;
    ButtonBottomRight = "button" [180.0, 48.0], Some([90.0, 24.0, 16.0, 18.0]), SHUT;
    ButtonLeft = "button" [0.0, 24.0], Some([6.0, 7.0, 24.0, 7.0]), SHUT;
    ButtonRight = "button" [180.0, 24.0], Some([24.0, 7.0, 16.0, 7.0]), SHUT;
    SlimTopLeft = "slim" [0.0, 0.0], Some([6.0, 6.0, 46.0, 26.0]), SHUT;
    SlimTopRight = "slim" [92.0, 0.0], Some([46.0, 6.0, 14.0, 26.0]), SHUT;
    SlimBottomLeft = "slim" [0.0, 52.0], Some([6.0, 26.0, 46.0, 16.0]), SHUT;
    SlimBottomRight = "slim" [92.0, 52.0], Some([46.0, 26.0, 14.0, 16.0]), SHUT;
    PlateTopLeft = "order" [0.0, 0.0], Some([6.0, 6.0, 314.0, 50.0]), SHUT;
    PlateRight = "order" [320.0, 0.0], Some([6.0, 6.0, 14.0, 50.0]), SHUT;
    PlateBottom = "order" [0.0, 56.0], Some([6.0, 6.0, 314.0, 10.0]), SHUT;
    PlateCorner = "order" [320.0, 56.0], Some([6.0, 6.0, 14.0, 10.0]), SHUT;
    FrameTopLeft = "corner_tl" [0.0, 0.0], None, [false, false, true, true];
    FrameTopRight = "corner_tr" [0.0, 0.0], None, [true, false, false, true];
    FrameBottomLeft = "corner_bl" [0.0, 0.0], None, [false, true, true, false];
    FrameCollarV = "collar_v" [0.0, 0.0], None, SHUT;
    FrameCollarH = "collar_h" [0.0, 0.0], None, SHUT;
}

/// Where a piece throws no shadow, from its anchor: to its right (1) or left (-1), and under (1) or over (-1) it; or
/// anywhere (0). It is the inside of a frame: the shade there is the glass's own, soft and all round
/// ([`Works::shade_inside`]), not the steel's, whose edge would lie across a picture like a step.
fn shadeless(piece: Piece) -> Option<[f32; 2]> {
    match piece {
        Piece::FrameTopLeft => Some([1.0, 1.0]),
        Piece::FrameTopRight => Some([-1.0, 1.0]),
        Piece::FrameBottomLeft => Some([1.0, -1.0]),
        Piece::FrameCollarV | Piece::FrameCollarH => Some([0.0, 0.0]),
        _ => None,
    }
}

/// A piece as a display has it: where it is in the sheet and how far it reaches from its anchor, in pixels.
#[derive(Clone, Copy, Debug, Default)]
struct Cut {
    at: [i32; 2],
    /// Left, up, right and down of its anchor.
    reach: [i32; 4],
}

impl Cut {
    fn size(&self) -> [i32; 2] { [self.reach[0] + self.reach[2], self.reach[1] + self.reach[3]] }
}

/// The sides past which a piece goes on: open ends, and where another piece of the same part takes over from it.
fn goes_on(cell: &Cell, anchor: [f32; 2], reach: Option<[f32; 4]>, open: Open) -> [bool; 4] {
    let (ax, ay) = (cell.anchor.x + anchor[0], cell.anchor.y + anchor[1]);
    let whole = [ax, ay, cell.size.x - ax, cell.size.y - ay];
    let wanted = reach.unwrap_or(whole);
    std::array::from_fn(|side| open[side] || wanted[side] < whole[side] - 0.01)
}

/// How far a piece reaches at `s` pixels a point: whole pixels, a side it goes on past never beyond what is there.
fn reach_at(cell: &Cell, anchor: [f32; 2], reach: Option<[f32; 4]>, open: Open, s: f32) -> [i32; 4] {
    let on = goes_on(cell, anchor, reach, open);
    let (ax, ay) = (cell.anchor.x + anchor[0], cell.anchor.y + anchor[1]);
    let whole = [ax, ay, cell.size.x - ax, cell.size.y - ay];
    let wanted = reach.unwrap_or(whole);
    std::array::from_fn(|side| {
        let at = wanted[side] * s;
        // (A hair's breadth of a pixel is the sum's own error.)
        (if on[side] { (at + 1e-3).floor() } else { (at - 1e-3).ceil() }) as i32
    })
}

/// What each pixel along a side takes of the master's: pixels `lo..hi` from the anchor, which is at `anchor` in the
/// master, each `step` of its pixels wide. A list for each: the first it takes, and how much of each from there.
pub(crate) fn taps(anchor: f32, lo: i32, hi: i32, step: f32, from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    (lo..hi).map(|i| {
        let (mut a, mut b) = (anchor + i as f32 * step, anchor + (i + 1) as f32 * step);
        // (Larger than the master is drawn: between its two nearest.)
        if step < 1.0 { let middle = (a + b) * 0.5; (a, b) = (middle - 0.5, middle + 0.5); }
        let (first, last) = ((a.floor() as i64).max(from as i64), (b.ceil() as i64).min(to as i64));
        let whole = 1.0 / (b - a);
        let shares = (first..last).map(|t| ((b.min(t as f32 + 1.0) - a.max(t as f32)).max(0.0)) * whole).collect();
        (first.max(0) as usize, shares)
    }).collect()
}

/// The parts at one weight, made for one display: a texture, and where each piece is in it.
pub struct Sheet {
    texture: TextureHandle,
    ppp: f32,
    weight: f32,
    size: [i32; 2],
    cuts: Vec<Cut>,
    /// A place in it that is white all over: for faces of one colour in the same mesh.
    white: Pos2,
}

/// The widest a sheet is, pixels (more where a piece is wider).
const SHEET: i32 = 1024;

impl Sheet {
    fn picture(ppp: f32, weight: f32) -> (ColorImage, Vec<Cut>, Pos2) {
        use rayon::prelude::*;
        let master = master();
        let s = ppp * weight;
        let mut cuts: Vec<Cut> = PIECES.iter().map(|(_, part, anchor, reach, open)| Cut { at: [0; 2], reach: reach_at(&master.cell(part), *anchor, *reach, *open, s) }).collect();
        // On shelves, the tallest first, a pixel round each. (The white patch stands first.)
        let width = cuts.iter().map(|cut| cut.size()[0] + 2).max().unwrap_or(0).max(SHEET);
        let mut order: Vec<usize> = (0..cuts.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(cuts[i].size()[1]));
        let (mut x, mut y, mut shelf) = (6, 0, 6);
        for i in order {
            let [w, h] = cuts[i].size();
            if x + w + 2 > width { (x, y, shelf) = (0, y + shelf, 0); }
            cuts[i].at = [x + 1, y + 1];
            (x, shelf) = (x + w + 2, shelf.max(h + 2));
        }
        let height = y + shelf;
        let mut image = ColorImage::filled([width as usize, height as usize], Color32::TRANSPARENT);
        let made: Vec<Vec<Color32>> = PIECES.par_iter().zip(&cuts).map(|((piece, part, anchor, _, _), cut)| {
            let cell = master.cell(part);
            let step = master.scale / s;
            let (x0, y0) = (cell.at.x * master.scale, cell.at.y * master.scale);
            let (left, top) = (x0.round() as usize, y0.round() as usize);
            let (right, bottom) = (left + (cell.size.x * master.scale).round() as usize, top + (cell.size.y * master.scale).round() as usize);
            let across = taps(x0 + (cell.anchor.x + anchor[0]) * master.scale, -cut.reach[0], cut.reach[2], step, left, right.min(master.width));
            let down = taps(y0 + (cell.anchor.y + anchor[1]) * master.scale, -cut.reach[1], cut.reach[3], step, top, bottom.min(master.height));
            // (The part as it is there, or without the shadow it throws where the piece has none.)
            let wide = right - left;
            let bare = shadeless(*piece).map(|[beside, below]| {
                let (ax, ay) = (cell.anchor.x * master.scale, cell.anchor.y * master.scale);
                (top..bottom.min(master.height)).flat_map(|y| {
                    let line = &master.texels[y * master.width + left..][..wide];
                    line.iter().enumerate().map(move |(x, &texel)| {
                        let there = ((left + x) as f32 - x0 - ax) * beside >= 0.0 && (y as f32 - y0 - ay) * below >= 0.0;
                        let [r, g, b, cover] = texel.map(u32::from);
                        if there && cover < 247 && r.max(g).max(b) * 255 < 12 * cover.max(1) { [0; 4] } else { texel }
                    })
                }).collect::<Vec<_>>()
            });
            let line_of = |y: usize| match &bare { Some(bare) => &bare[(y - top) * wide..][..wide], None => &master.texels[y * master.width + left..][..wide] };
            let mut pixels = Vec::with_capacity(across.len() * down.len());
            let mut row = vec![[0f32; 4]; wide];
            for (first, shares) in &down {
                row.fill([0.0; 4]);
                for (k, share) in shares.iter().enumerate() {
                    for (sum, texel) in row.iter_mut().zip(line_of(first + k)) {
                        for c in 0..4 { sum[c] += f32::from(texel[c]) * share; }
                    }
                }
                for (first, shares) in &across {
                    let mut sum = [0f32; 4];
                    for (texel, share) in row[first - left..].iter().zip(shares) {
                        for c in 0..4 { sum[c] += texel[c] * share; }
                    }
                    let [r, g, b, a] = sum.map(|v| (v + 0.5) as u8);
                    pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
                }
            }
            pixels
        }).collect();
        for ((cut, pixels), (_, part, anchor, reach, open)) in cuts.iter().zip(made).zip(PIECES) {
            let [w, h] = cut.size().map(|side| side.max(0) as usize);
            for (j, row) in pixels.chunks_exact(w.max(1)).enumerate() {
                let at = (cut.at[1] as usize + j) * width as usize + cut.at[0] as usize;
                image.pixels[at..at + row.len()].copy_from_slice(row);
            }
            // (Round it a clear pixel; past a side it goes on past, that side's own again. Drawn at another size than it
            // was made for, as a page shown smaller is, its edge takes something of the pixel beyond it: a clear one there
            // was a dark seam wherever two pieces meet.)
            if w == 0 || h == 0 { continue; }
            let [left, up, right, down] = goes_on(&master.cell(part), *anchor, *reach, *open);
            let at = |i: usize, j: usize| (cut.at[1] as usize + j) * width as usize + cut.at[0] as usize + i;
            for j in 0..h {
                if left { image.pixels[at(0, j) - 1] = image.pixels[at(0, j)]; }
                if right { image.pixels[at(w - 1, j) + 1] = image.pixels[at(w - 1, j)]; }
            }
            for i in 0..w {
                if up { image.pixels[at(i, 0) - width as usize] = image.pixels[at(i, 0)]; }
                if down { image.pixels[at(i, h - 1) + width as usize] = image.pixels[at(i, h - 1)]; }
            }
        }
        for j in 0..5 { image.pixels[j * width as usize..][..5].fill(Color32::WHITE); }
        (image, cuts, pos2(2.5, 2.5))
    }

    fn new(ctx: &Context, ppp: f32, weight: f32) -> Sheet {
        let (image, cuts, white) = Self::picture(ppp, weight);
        let size = image.size.map(|side| side as i32);
        Sheet { texture: ctx.load_texture(format!("steelwork {weight}"), image, TextureOptions::LINEAR), ppp, weight, size, cuts, white }
    }

    fn cut(&self, piece: Piece) -> Cut { self.cuts[piece as usize] }
}

/// The sheets a context has, for the scale it had when they were made.
#[derive(Default)]
struct Sheets {
    ppp: f32,
    made: Vec<Arc<Sheet>>,
}

/// The parts' sheet nearest to `weight`, for `ctx` at its scale: made the first time it is asked for.
pub fn sheet(ctx: &Context, weight: f32) -> Arc<Sheet> {
    let id = Id::new("ta_ui::steel");
    let sheets = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Sheets>>>(id).clone());
    let (ppp, weight) = (ctx.pixels_per_point(), made_at(weight));
    let mut sheets = sheets.lock().unwrap_or_else(|e| e.into_inner());
    if sheets.ppp != ppp { *sheets = Sheets { ppp, made: Vec::new() }; }
    if let Some(sheet) = sheets.made.iter().find(|sheet| sheet.weight == weight) { return sheet.clone(); }
    let sheet = Arc::new(Sheet::new(ctx, ppp, weight));
    sheets.made.push(sheet.clone());
    sheet
}

/// The weight parts asked for at `weight` are made at.
pub fn made_at(weight: f32) -> f32 {
    WEIGHTS.into_iter().min_by(|a, b| (a - weight).abs().total_cmp(&(b - weight).abs())).unwrap_or(1.0)
}

/// The weight of conduits `width` points thick.
pub fn weight_of(width: f32) -> f32 { made_at(width / CONDUIT) }

/// How far a frame of `weight` reaches out from the line its conduits run along ([`frame_path`]), with its bolts.
pub fn reach(weight: f32) -> f32 { REACH * made_at(weight) }

/// Half the thickness of a conduit of `weight`: what a frame's glass lies under at its edges.
pub fn half(weight: f32) -> f32 { CONDUIT / 2.0 * made_at(weight) }

/// Half the thickness of a bar between bays, in a frame of `weight` ([`Works::rib`]).
pub fn rib_half(weight: f32) -> f32 { BAR / 2.0 * made_at(weight) }

/// How far in from its rect a frame of `weight` leaves off: what it frames begins there.
pub fn frame_inset(weight: f32) -> f32 { (REACH + CONDUIT / 2.0) * made_at(weight) }

/// The line the conduits of a frame of `weight` run along in `rect`, their corners where its fittings sit.
pub fn frame_path(rect: Rect, weight: f32) -> Rect { rect.shrink(reach(weight)) }

/// How far in from its rect a slim frame leaves off.
pub const SLIM_INSET: f32 = 5.0;

/// The weight a button of `height` has its ends and rails at.
pub fn button_weight(height: f32) -> f32 {
    WEIGHTS.into_iter().rev().find(|weight| weight * 34.0 <= height).unwrap_or(WEIGHTS[0])
}

/// How wide a button's two ends are, each, at `weight`.
pub fn button_end(weight: f32) -> f32 { 15.0 * weight }

/// What a lamp says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    /// On, chosen, busy, well.
    Green,
    /// Something is wrong.
    Red,
    /// Mind this.
    Amber,
    /// In the colour of what it tells of: a side's, a resource's.
    Own(Color32),
}

impl Lamp {
    /// The lamp that says in light what `colour` says in words: red for a fault's, amber for a warning's, green for the
    /// rest.
    pub fn of(colour: Color32) -> Lamp {
        let [r, g, b] = [colour.r(), colour.g(), colour.b()].map(f32::from);
        if r > 1.8 * g { Lamp::Red } else if r > 1.1 * g && g > 1.3 * b { Lamp::Amber } else { Lamp::Green }
    }

    /// Its light at its top, a little below its middle and at its foot. (What is on in a theme's HUD is in its accent.)
    fn shades(self) -> [Color32; 3] {
        use crate::theme::{LIVE, pal};
        match self {
            Lamp::Green if pal().live != LIVE => Lamp::Own(pal().live).shades(),
            Lamp::Green => [Color32::from_rgb(125, 255, 106), Color32::from_rgb(31, 191, 26), Color32::from_rgb(15, 138, 16)],
            Lamp::Red => [Color32::from_rgb(255, 138, 112), Color32::from_rgb(226, 42, 22), Color32::from_rgb(168, 20, 10)],
            Lamp::Amber => [Color32::from_rgb(255, 214, 122), Color32::from_rgb(222, 150, 30), Color32::from_rgb(160, 96, 14)],
            Lamp::Own(colour) => [colour.lerp_to_gamma(Color32::WHITE, 0.42), colour, colour.lerp_to_gamma(Color32::BLACK, 0.4)],
        }
    }

    /// A dark part of it: `rest`, and over that as much of its light as `share`: its glass while it is out, the rim it
    /// stands in.
    fn dark(self, rest: [u8; 3], share: f32) -> Color32 {
        let light = self.shades()[1];
        let of = |rest: u8, light: u8| (f32::from(rest) + f32::from(light) * share).round().min(255.0) as u8;
        Color32::from_rgb(of(rest[0], light.r()), of(rest[1], light.g()), of(rest[2], light.b()))
    }
}

/// A direction conduits, rings and arrows go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way { Left, Right, Up, Down }

// ---- Putting them up ------------------------------------------------------------------------

/// Steelwork going up: pieces of one weight in the order they are put, and faces between them, all in one mesh.
pub struct Works {
    sheet: Arc<Sheet>,
    mesh: Mesh,
    tint: Color32,
    /// What it covers nothing of ([`Works::clear_of`]).
    clear: Option<Area>,
}

/// What the first two vertices of a work's mesh have in place of a texture's coordinates: no face has them for a corner,
/// they say what the work is of ([`made_for`]).
const MARK: Pos2 = Pos2::new(-7.0, -7.0);

/// The control or frame that `mesh` is the steelwork of, its shadows and its bolts' heads not counted; an empty rect for
/// steelwork that is of none (a conduit, a wall's); None for any other mesh.
pub fn made_for(mesh: &Mesh) -> Option<Rect> {
    match mesh.vertices[..] {
        [a, b, ..] if a.uv == MARK && b.uv == MARK => Some(Rect::from_min_max(a.pos, b.pos)),
        _ => None,
    }
}

/// Where there is `colour` in a work's mesh: a panel's glass, as a test looks for it.
#[cfg(test)]
pub(crate) fn coloured(mesh: &Mesh, colour: Color32) -> Option<Rect> {
    let all = mesh.vertices.iter().filter(|v| v.color == colour).fold(Rect::NOTHING, |all, v| all.union(Rect::from_pos(v.pos)));
    all.is_positive().then_some(all)
}

/// A rectangle in the display's pixels.
#[derive(Clone, Copy, Debug)]
struct Area { x0: i32, y0: i32, x1: i32, y1: i32 }

impl Area {
    const ALL: Area = Area { x0: i32::MIN / 2, y0: i32::MIN / 2, x1: i32::MAX / 2, y1: i32::MAX / 2 };

    fn within(self, other: Area) -> Area {
        Area { x0: self.x0.max(other.x0), y0: self.y0.max(other.y0), x1: self.x1.min(other.x1), y1: self.y1.min(other.y1) }
    }

    fn is_there(self) -> bool { self.x1 > self.x0 && self.y1 > self.y0 }
}

impl Works {
    /// Nothing up yet, of the weight nearest to `weight`.
    pub fn new(ctx: &Context, weight: f32) -> Works {
        let sheet = sheet(ctx, weight);
        let mut mesh = Mesh::with_texture(sheet.texture.id());
        mesh.vertices.extend([Vertex { pos: Pos2::ZERO, uv: MARK, color: Color32::TRANSPARENT }; 2]);
        Works { sheet, mesh, tint: Color32::WHITE, clear: None }
    }

    /// What goes up is the body of what is in `rect`: a list keeps that whole at its edges, not the shadows round it.
    pub fn of(&mut self, rect: Rect) -> &mut Self {
        (self.mesh.vertices[0].pos, self.mesh.vertices[1].pos) = (rect.min, rect.max);
        self
    }

    /// The weight it is of.
    pub fn weight(&self) -> f32 { self.sheet.weight }

    /// What goes up from here on is seen in `tint` (white: as it is).
    pub fn tint(&mut self, tint: Color32) -> &mut Self {
        self.tint = tint;
        self
    }

    /// What goes up from here on covers nothing of `rect`, nor throws a shadow on it: what is seen there is not on the wall
    /// the steel hangs on (the battlefield, between the bars of a battle's interface).
    pub fn clear_of(&mut self, rect: Rect) -> &mut Self {
        self.clear = Some(self.area(rect));
        self
    }

    /// A length at weight 1 as it is here.
    fn len(&self, points: f32) -> f32 { points * self.sheet.weight }

    fn px(&self, points: f32) -> i32 { (points * self.sheet.ppp).round() as i32 }

    /// How many pixels a conduit or a bar, `thick` at weight 1, takes up from its middle: whole ones.
    fn body(&self, thick: f32) -> i32 { (self.len(thick) / 2.0 * self.sheet.ppp).ceil() as i32 }

    fn at(&self, p: Pos2) -> [i32; 2] { [self.px(p.x), self.px(p.y)] }

    fn area(&self, rect: Rect) -> Area {
        let ([x0, y0], [x1, y1]) = (self.at(rect.min), self.at(rect.max));
        Area { x0, y0, x1, y1 }
    }

    /// `to` on the display covered by `from` of the sheet (its left and right, its top and bottom may be the other
    /// way round), both in pixels; what it is to be clear of left out.
    fn quad(&mut self, to: Area, from: [f32; 4]) {
        let Some(hole) = self.clear.map(|clear| clear.within(to)).filter(|hole| hole.is_there()) else { return self.face(to, from) };
        let share = |at: i32, (lo, hi): (i32, i32), (a, b): (f32, f32)| a + (b - a) * (at - lo) as f32 / (hi - lo) as f32;
        let beside = Area { y0: hole.y0, y1: hole.y1, ..to };
        for part in [Area { y1: hole.y0, ..to }, Area { y0: hole.y1, ..to }, Area { x1: hole.x0, ..beside }, Area { x0: hole.x1, ..beside }] {
            if part.is_there() {
                let u = |x: i32| share(x, (to.x0, to.x1), (from[0], from[2]));
                let v = |y: i32| share(y, (to.y0, to.y1), (from[1], from[3]));
                self.face(part, [u(part.x0), v(part.y0), u(part.x1), v(part.y1)]);
            }
        }
    }

    fn face(&mut self, to: Area, from: [f32; 4]) {
        let (ppp, [w, h]) = (self.sheet.ppp, self.sheet.size.map(|side| side as f32));
        let first = self.mesh.vertices.len() as u32;
        for (x, y, u, v) in [(to.x0, to.y0, from[0], from[1]), (to.x1, to.y0, from[2], from[1]), (to.x0, to.y1, from[0], from[3]), (to.x1, to.y1, from[2], from[3])] {
            self.mesh.vertices.push(Vertex { pos: pos2(x as f32 / ppp, y as f32 / ppp), uv: pos2(u / w, v / h), color: self.tint });
        }
        self.mesh.add_triangle(first, first + 1, first + 2);
        self.mesh.add_triangle(first + 1, first + 3, first + 2);
    }

    /// `piece` with its anchor on the pixel `at`, as much of it as is in `within`.
    fn cut(&mut self, piece: Piece, at: [i32; 2], within: Area) {
        let cut = self.sheet.cut(piece);
        let whole = Area { x0: at[0] - cut.reach[0], y0: at[1] - cut.reach[1], x1: at[0] + cut.reach[2], y1: at[1] + cut.reach[3] };
        let seen = whole.within(within);
        if seen.is_there() {
            let (u, v) = (cut.at[0] - whole.x0, cut.at[1] - whole.y0);
            self.quad(seen, [(seen.x0 + u) as f32, (seen.y0 + v) as f32, (seen.x1 + u) as f32, (seen.y1 + v) as f32]);
        }
    }

    /// A length of `piece` along `x0..x1` on the pixel row `y`, of its own `from..to` (from its anchor): over and over,
    /// every other one turned round, so that none begins otherwise than the last ends. As much as is in `within`.
    fn along(&mut self, piece: Piece, x0: i32, x1: i32, y: i32, (from, to): (i32, i32), within: Area) {
        let cut = self.sheet.cut(piece);
        let length = to - from;
        if length <= 0 { return; }
        let (top, bottom) = ((y - cut.reach[1]).max(within.y0), (y + cut.reach[3]).min(within.y1));
        if bottom <= top { return; }
        let v = cut.at[1] - (y - cut.reach[1]);
        let left = cut.at[0] + cut.reach[0] + from;
        let (mut x, mut turned) = (x0, false);
        while x < x1 {
            let end = (x + length).min(x1);
            let (a, b) = if turned { (left + length, left + length - (end - x)) } else { (left, left + end - x) };
            self.quad(Area { x0: x, y0: top, x1: end, y1: bottom }, [a as f32, (top + v) as f32, b as f32, (bottom + v) as f32]);
            (x, turned) = (end, !turned);
        }
    }

    /// [`Works::along`], down the pixel column `x`.
    fn down(&mut self, piece: Piece, y0: i32, y1: i32, x: i32, (from, to): (i32, i32), within: Area) {
        let cut = self.sheet.cut(piece);
        let length = to - from;
        if length <= 0 { return; }
        let (left, right) = ((x - cut.reach[0]).max(within.x0), (x + cut.reach[2]).min(within.x1));
        if right <= left { return; }
        let u = cut.at[0] - (x - cut.reach[0]);
        let top = cut.at[1] + cut.reach[1] + from;
        let (mut y, mut turned) = (y0, false);
        while y < y1 {
            let end = (y + length).min(y1);
            let (a, b) = if turned { (top + length, top + length - (end - y)) } else { (top, top + end - y) };
            self.quad(Area { x0: left, y0: y, x1: right, y1: end }, [(left + u) as f32, a as f32, (right + u) as f32, b as f32]);
            (y, turned) = (end, !turned);
        }
    }

    /// `piece` at `at`.
    pub fn put(&mut self, piece: Piece, at: Pos2) {
        let at = self.at(at);
        self.cut(piece, at, Area::ALL);
    }

    /// `rect` in one colour.
    pub fn fill(&mut self, rect: Rect, colour: Color32) { self.shade(rect, [colour; 4]); }

    /// `rect` shaded from `top` to `bottom`.
    pub fn fall(&mut self, rect: Rect, top: Color32, bottom: Color32) { self.shade(rect, [top, top, bottom, bottom]); }

    /// `rect` shaded between its corners' colours: top left, top right, bottom left, bottom right.
    pub fn shade(&mut self, rect: Rect, corners: [Color32; 4]) {
        let to = self.area(rect);
        if !to.is_there() { return; }
        let first = self.mesh.vertices.len();
        let white = self.sheet.white;
        self.face(to, [white.x, white.y, white.x, white.y]);
        for (vertex, colour) in self.mesh.vertices[first..].iter_mut().zip(corners) { vertex.color = colour; }
    }

    // ---- Conduits

    /// A conduit from `a` to `b`, level or upright, its ends cut square.
    pub fn conduit(&mut self, a: Pos2, b: Pos2) { self.run([Piece::PipeH, Piece::PipeV], a, b); }

    /// A thinner bar from `a` to `b`: a divider's.
    pub fn bar(&mut self, a: Pos2, b: Pos2) { self.run([Piece::BarH, Piece::BarV], a, b); }

    fn run(&mut self, [level, upright]: [Piece; 2], a: Pos2, b: Pos2) {
        let ([ax, ay], [bx, by]) = (self.at(a), self.at(b));
        if (bx - ax).abs() >= (by - ay).abs() {
            let length = self.sheet.cut(level).reach[2];
            self.along(level, ax.min(bx), ax.max(bx), ay, (0, length), Area::ALL);
        } else {
            let length = self.sheet.cut(upright).reach[3];
            self.down(upright, ay.min(by), ay.max(by), ax, (0, length), Area::ALL);
        }
    }

    /// A frame of conduits inside `rect`, a three-bolt fitting at each corner. What it frames begins
    /// [`frame_inset`] in.
    pub fn frame(&mut self, rect: Rect) {
        let path = self.area(frame_path(rect, self.sheet.weight));
        let (left, right) = (self.sheet.cut(Piece::TopLeft), self.sheet.cut(Piece::BottomRight));
        let (h, v) = (self.sheet.cut(Piece::PipeH).reach[2], self.sheet.cut(Piece::PipeV).reach[3]);
        // (The upper one and the left one end where they do: their shadows would fall on what is framed.)
        let half = self.body(CONDUIT);
        for (y, seen) in [(path.y0, Area { y1: path.y0 + half, ..Area::ALL }), (path.y1, Area::ALL)] { self.along(Piece::PipeH, path.x0 + left.reach[2], path.x1 - right.reach[0], y, (0, h), seen); }
        for (x, seen) in [(path.x0, Area { x1: path.x0 + half, ..Area::ALL }), (path.x1, Area::ALL)] { self.down(Piece::PipeV, path.y0 + left.reach[3], path.y1 - right.reach[1], x, (0, v), seen); }
        // (Each fitting in its own quarter: a frame too small for two side by side has as much of each as there is room for.)
        let (mx, my) = ((path.x0 + path.x1) / 2, (path.y0 + path.y1) / 2);
        let (left, right, upper, lower) = (Area { x1: mx, ..Area::ALL }, Area { x0: mx, ..Area::ALL }, Area { y1: my, ..Area::ALL }, Area { y0: my, ..Area::ALL });
        self.cut(Piece::FrameTopLeft, [path.x0, path.y0], left.within(upper));
        self.cut(Piece::FrameTopRight, [path.x1, path.y0], right.within(upper));
        self.cut(Piece::FrameBottomLeft, [path.x0, path.y1], left.within(lower));
        self.cut(Piece::BottomRight, [path.x1, path.y1], right.within(lower));
    }

    /// A divider down a frame's inside at `x`, between its conduits at `top` and `bottom` ([`frame_path`]'s), a collar
    /// at each end. (Before the frame: it goes in under its conduits.)
    pub fn divider(&mut self, x: f32, top: f32, bottom: f32) {
        self.rib(pos2(x, top), pos2(x, bottom));
        for y in [top + self.len(7.0), bottom - self.len(7.0)] { self.put(Piece::FrameCollarV, pos2(x, y)); }
    }

    /// [`Works::divider`], across at `y`.
    pub fn divider_across(&mut self, y: f32, left: f32, right: f32) {
        self.rib(pos2(left, y), pos2(right, y));
        for x in [left + self.len(7.0), right - self.len(7.0)] { self.put(Piece::FrameCollarH, pos2(x, y)); }
    }

    /// The bar of a divider, level or upright from `a` to `b`, without its collars: between two bays. It throws no
    /// shadow on them.
    pub fn rib(&mut self, a: Pos2, b: Pos2) {
        let ([ax, ay], [bx, by], half) = (self.at(a), self.at(b), self.body(BAR));
        if (bx - ax).abs() >= (by - ay).abs() {
            let length = self.sheet.cut(Piece::BarH).reach[2];
            self.along(Piece::BarH, ax.min(bx), ax.max(bx), ay, (0, length), Area { y1: ay + half, ..Area::ALL });
        } else {
            let length = self.sheet.cut(Piece::BarV).reach[3];
            self.down(Piece::BarV, ay.min(by), ay.max(by), ax, (0, length), Area { x1: ax + half, ..Area::ALL });
        }
    }

    /// A ring on a rod out of `at`, `way`.
    pub fn ring(&mut self, at: Pos2, way: Way) {
        self.put(match way { Way::Left => Piece::RingLeft, Way::Right | Way::Up => Piece::RingRight, Way::Down => Piece::RingDown }, at);
    }

    // ---- Buttons, small frames, plates

    /// A button's steel in `rect`: two bolted ends and a rail above and below. (Its glass goes under it first:
    /// [`Works::glass_of`].)
    pub fn button(&mut self, rect: Rect) {
        let (r, reach) = (self.area(rect), self.sheet.cut(Piece::ButtonTopLeft).reach);
        let (mx, my) = ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2);
        // Down the two ends between their bolts, where it is taller than its pieces are.
        let (top, bottom) = (r.y0 + reach[3], r.y1 - reach[3]);
        if bottom > top {
            let [_, up, _, low] = self.sheet.cut(Piece::ButtonLeft).reach;
            self.down(Piece::ButtonLeft, top, bottom, r.x0, (-up, low), Area { x1: mx, ..Area::ALL });
            self.down(Piece::ButtonRight, top, bottom, r.x1, (-up, low), Area { x0: mx, ..Area::ALL });
        }
        // The rails, from one end's to the other's: more of the same where it is wider than they are.
        let rail = (self.px(self.len(30.0)), reach[2]);
        for (left, right, y, half) in [
            (Piece::ButtonTopLeft, Piece::ButtonTopRight, r.y0, Area { y1: my.max(r.y0 + 1), ..Area::ALL }),
            (Piece::ButtonBottomLeft, Piece::ButtonBottomRight, r.y1, Area { y0: my, ..Area::ALL }),
        ] {
            self.cut(left, [r.x0, y], Area { x1: mx, ..half });
            self.cut(right, [r.x1, y], Area { x0: mx, ..half });
            let (from, to) = (r.x0 + reach[2], r.x1 - reach[2]);
            if to > from { self.along(left, from, to, y, rail, half); }
        }
        // The keepers, where the bolts leave them room.
        let middle = my as f32 / self.sheet.ppp;
        if rect.height() >= self.len(30.0) {
            for x in [rect.min.x + self.len(7.5), rect.max.x - self.len(7.5)] { self.put(Piece::Keeper, pos2(x, middle)); }
        }
    }

    /// Where a button's glass shows in `rect`: between its ends and rails.
    pub fn glass_of(&self, rect: Rect) -> Rect { rect.shrink2(vec2(self.len(14.0), self.len(6.0))) }

    /// A small control's frame in `rect`: four flat bars, a bolt where they meet. Its inside is [`SLIM_INSET`] in, at
    /// this weight.
    pub fn slim(&mut self, rect: Rect) {
        let (r, reach) = (self.area(rect), self.sheet.cut(Piece::SlimTopLeft).reach);
        let (mx, my) = ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2);
        let bar = (self.px(self.len(12.0)), reach[2]);
        let side = (self.px(self.len(12.0)), reach[3]);
        for (left, right, y, half) in [
            (Piece::SlimTopLeft, Piece::SlimTopRight, r.y0, Area { y1: my, ..Area::ALL }),
            (Piece::SlimBottomLeft, Piece::SlimBottomRight, r.y1, Area { y0: my, ..Area::ALL }),
        ] {
            self.cut(left, [r.x0, y], Area { x1: mx, ..half });
            self.cut(right, [r.x1, y], Area { x0: mx, ..half });
            let (from, to) = (r.x0 + reach[2], r.x1 - reach[2]);
            if to > from { self.along(left, from, to, y, bar, half); }
        }
        let (from, to) = (r.y0 + reach[3], r.y1 - reach[3]);
        if to > from {
            self.down(Piece::SlimTopLeft, from, to, r.x0, side, Area { x1: mx, ..Area::ALL });
            self.down(Piece::SlimTopRight, from, to, r.x1, side, Area { x0: mx, ..Area::ALL });
        }
    }

    /// A worn plate over `rect`, painted grey-green: an order's, a switch's.
    pub fn plate(&mut self, rect: Rect) {
        let r = self.area(rect);
        let [face, foot, corner] = [Piece::PlateTopLeft, Piece::PlateBottom, Piece::PlateCorner].map(|piece| self.sheet.cut(piece).reach);
        // The face, over and over where it is larger than one, every other one turned round; its right and lower
        // edges, and the corner between them, are the plate's own.
        let (right, bottom) = ((r.x1 - corner[0]).max(r.x0), (r.y1 - corner[1]).max(r.y0));
        let edge = self.px(self.len(3.0));
        let (mut y, mut first) = (r.y0, true);
        while y < bottom {
            // (The first row has the plate's upper edge; those below go on from under it.)
            let anchor = if first { y } else { y - edge };
            let end = (anchor + face[3]).min(bottom);
            let band = Area { y0: if first { y - face[1] } else { y }, y1: end, ..Area::ALL };
            self.cut(Piece::PlateTopLeft, [r.x0, anchor], Area { x1: right, ..band });
            self.along(Piece::PlateTopLeft, r.x0 + face[2], right, anchor, (edge, face[2]), band);
            self.cut(Piece::PlateRight, [r.x1, anchor], Area { x0: right, ..band });
            (y, first) = (end, false);
        }
        let low = Area { y0: bottom, ..Area::ALL };
        self.cut(Piece::PlateBottom, [r.x0, r.y1], Area { x1: right, ..low });
        self.along(Piece::PlateBottom, r.x0 + foot[2], right, r.y1, (edge, foot[2]), low);
        self.cut(Piece::PlateCorner, [r.x1, r.y1], Area { x0: right, ..low });
    }

    /// A thick sleeve on a conduit, over `rect`'s length, along its middle: a scroll bar's grip.
    pub fn grip(&mut self, rect: Rect) {
        let r = self.area(rect);
        let (mx, my) = ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2);
        let upright = rect.height() > rect.width();
        let (a, b) = if upright { (Piece::GripTop, Piece::GripBottom) } else { (Piece::GripLeft, Piece::GripRight) };
        let reach = self.sheet.cut(a).reach;
        let body = self.px(self.len(12.0));
        if upright {
            self.cut(a, [mx, r.y0], Area { y1: my, ..Area::ALL });
            self.cut(b, [mx, r.y1], Area { y0: my, ..Area::ALL });
            let (from, to) = (r.y0 + reach[3], r.y1 - reach[3]);
            if to > from { self.down(a, from, to, mx, (body, reach[3]), Area::ALL); }
        } else {
            self.cut(a, [r.x0, my], Area { x1: mx, ..Area::ALL });
            self.cut(b, [r.x1, my], Area { x0: mx, ..Area::ALL });
            let (from, to) = (r.x0 + reach[2], r.x1 - reach[2]);
            if to > from { self.along(a, from, to, my, (body, reach[2]), Area::ALL); }
        }
    }

    // ---- Glass

    /// Dark glass over `rect`, the shade of its frame on it all round.
    pub fn glass(&mut self, rect: Rect, glass: Color32) {
        self.fill(rect, glass);
        self.shade_inside(rect, self.len(14.0), 0.85);
    }

    /// Glass over `rect` with a light behind its middle: `middle` there, `edge` at its sides and in its corners.
    pub fn lit_glass(&mut self, rect: Rect, middle: Color32, edge: Color32) {
        let to = self.area(rect);
        if !to.is_there() { return; }
        if middle == edge { return self.fill(rect, middle); }
        let (wide, high) = ((to.x1 - to.x0) as f32, (to.y1 - to.y0) as f32);
        let across = ((rect.width() / 14.0).ceil() as i32).clamp(4, 24);
        const DOWN: i32 = 4;
        let (ppp, white, [w, h]) = (self.sheet.ppp, self.sheet.white, self.sheet.size.map(|side| side as f32));
        let first = self.mesh.vertices.len() as u32;
        for j in 0..=DOWN {
            for i in 0..=across {
                let (x, y) = ((wide * i as f32 / across as f32).round(), (high * j as f32 / DOWN as f32).round());
                // (An ellipse of light nearly as wide as the glass and taller than it.)
                let away = ((x / wide - 0.5) / 0.9).hypot((y / high - 0.5) / 1.6) / 0.7;
                self.mesh.vertices.push(Vertex {
                    pos: pos2((to.x0 as f32 + x) / ppp, (to.y0 as f32 + y) / ppp),
                    uv: pos2(white.x / w, white.y / h),
                    color: middle.lerp_to_gamma(edge, away.min(1.0)),
                });
            }
        }
        let row = across as u32 + 1;
        for j in 0..DOWN as u32 {
            for i in 0..across as u32 {
                let at = first + j * row + i;
                self.mesh.add_triangle(at, at + 1, at + row);
                self.mesh.add_triangle(at + 1, at + row + 1, at + row);
            }
        }
    }

    /// The shade a frame throws on what it frames: `deep` points in from `rect`'s edges, darkest there.
    pub fn shade_inside(&mut self, rect: Rect, deep: f32, dark: f32) {
        let deep = deep.min(rect.width() * 0.5).min(rect.height() * 0.5);
        if deep <= 0.0 { return; }
        // (In three steps, as a soft shadow falls off.)
        let falls = [(0.0, 1.0), (0.3, 0.52), (0.62, 0.16), (1.0, 0.0)];
        for pair in falls.windows(2) {
            let ((a, dark_a), (b, dark_b)) = (pair[0], pair[1]);
            let (outer, inner) = (rect.shrink(deep * a), rect.shrink(deep * b));
            let (oc, ic) = (Color32::from_black_alpha((255.0 * dark * dark_a) as u8), Color32::from_black_alpha((255.0 * dark * dark_b) as u8));
            self.border(outer, inner, oc, ic);
        }
    }

    /// The border between two rects, each edge of a colour: mitred at the corners.
    pub fn border(&mut self, outer: Rect, inner: Rect, outside: Color32, inside: Color32) {
        let (o, i) = (self.area(outer), self.area(inner));
        let (ppp, white) = (self.sheet.ppp, self.sheet.white);
        let [w, h] = self.sheet.size.map(|side| side as f32);
        let uv = pos2(white.x / w, white.y / h);
        let first = self.mesh.vertices.len() as u32;
        for (area, color) in [(o, outside), (i, inside)] {
            for (x, y) in [(area.x0, area.y0), (area.x1, area.y0), (area.x1, area.y1), (area.x0, area.y1)] {
                self.mesh.vertices.push(Vertex { pos: pos2(x as f32 / ppp, y as f32 / ppp), uv, color });
            }
        }
        for k in 0..4 {
            let next = (k + 1) % 4;
            self.mesh.add_triangle(first + k, first + next, first + 4 + k);
            self.mesh.add_triangle(first + next, first + 4 + next, first + 4 + k);
        }
    }

    /// Lamps in a row over `rect`, `lit` of `count` of them (or a share of the last) alight in `light`: a switch's,
    /// a page's in the list of pages, a bar's as it fills.
    pub fn lamps(&mut self, rect: Rect, count: usize, lit: f32, light: Lamp) {
        let gap = self.sheet.ppp.recip() * self.px(2.0).max(1) as f32;
        let wide = (rect.width() + gap) / count.max(1) as f32;
        for k in 0..count {
            let x = rect.min.x + wide * k as f32;
            let one = Rect::from_min_max(pos2(x, rect.min.y), pos2(x + wide - gap, rect.max.y));
            self.one_lamp(one, (lit - k as f32).clamp(0.0, 1.0), light);
        }
    }

    /// One lamp, `on` (0 to 1): its dark glass, and its light with the glow round it.
    pub fn one_lamp(&mut self, rect: Rect, on: f32, light: Lamp) {
        let line = self.sheet.ppp.recip() * self.px(1.0).max(1) as f32;
        let [top, middle, foot] = light.shades();
        let part = |c: Color32, k: f32| c.gamma_multiply(k);
        if on > 0.0 {
            // (The glow on what is round it, in two steps out.)
            for (from, to, a, b) in [(0.0, 2.0, 0.34, 0.12), (2.0, 5.0, 0.12, 0.0)] {
                let glow = |k: f32| Color32::from_rgba_premultiplied(part(middle, k * on).r(), part(middle, k * on).g(), part(middle, k * on).b(), (90.0 * k * on) as u8);
                self.border(rect.expand(to), rect.expand(from), glow(b), glow(a));
            }
        }
        let mixed = |off: Color32, on_: Color32| off.lerp_to_gamma(on_, on);
        self.fill(rect, mixed(light.dark([26, 23, 23], 0.1), light.dark([2, 1, 2], 0.3)));
        let out = [0.22, 0.168, 0.137].map(|share| light.dark([6, 4, 5], share));
        let glass = rect.shrink(line);
        let bend = pos2(glass.max.x, glass.min.y + glass.height() * 0.55);
        self.fall(Rect::from_min_max(glass.min, bend), mixed(out[0], top), mixed(out[1], middle));
        self.fall(Rect::from_min_max(pos2(glass.min.x, bend.y), glass.max), mixed(out[1], middle), mixed(out[2], foot));
    }

    /// Lights side by side all along `rect` (or up it, where it is taller than wide), `share` of them (0 to 1) alight in
    /// `light`, the last of those by as much of it as is reached: how far along something is, how much of it there is.
    /// That last one stands out by `head` (0 to 1): what a slider is held by.
    pub fn lights(&mut self, rect: Rect, share: f32, light: Lamp, head: f32) {
        let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
        self.lights_by(rect, |k, count| {
            let lit = share * count as f32;
            (light, (lit - k as f32).clamp(0.0, 1.0), if k == (lit.ceil() as i32 - 1).max(0) { head } else { 0.0 })
        });
    }

    /// [`Works::lights`], each as `of` says by its number and how many there are: in which light, how far it is alight,
    /// and how much brighter than that it stands out.
    pub fn lights_by(&mut self, rect: Rect, of: impl Fn(i32, i32) -> (Lamp, f32, f32)) {
        let r = self.area(rect);
        if !r.is_there() { return; }
        let upright = rect.height() > rect.width();
        let (long, gap) = (if upright { r.y1 - r.y0 } else { r.x1 - r.x0 }, self.px(2.0).max(1));
        // (About six points each and two between.)
        let count = ((rect.width().max(rect.height()) + 2.0) / 8.0).round().max(1.0) as i32;
        let edge = |k: i32| ((i64::from(long + gap) * i64::from(k) + i64::from(count) / 2) / i64::from(count)) as i32;
        let ppp = self.sheet.ppp;
        let place = |k: i32| {
            let (a, b) = (edge(k), (edge(k + 1) - gap).max(edge(k) + 1));
            let area = if upright { Area { x0: r.x0, y0: r.y1 - b, x1: r.x1, y1: r.y1 - a } } else { Area { x0: r.x0 + a, y0: r.y0, x1: r.x0 + b, y1: r.y1 } };
            Rect::from_min_max(pos2(area.x0 as f32 / ppp, area.y0 as f32 / ppp), pos2(area.x1 as f32 / ppp, area.y1 as f32 / ppp))
        };
        // (The glow round those alight first, on the dark they stand in.)
        for k in 0..count {
            let (light, on, _) = of(k, count);
            if on > 0.0 { self.border(place(k).expand(3.0), place(k), Color32::TRANSPARENT, light.shades()[1].gamma_multiply(0.2 * on.min(1.0))); }
        }
        for k in 0..count {
            let (one, (light, on, bright)) = (place(k), of(k, count));
            let on = on.clamp(0.0, 1.0);
            let dark = light.dark([15, 13, 9], 0.1);
            if on <= 0.0 { self.fill(one, dark); continue; }
            let [top, middle, foot] = light.shades().map(|shade| dark.lerp_to_gamma(shade.lerp_to_gamma(Color32::from_rgb(232, 255, 224), 0.6 * bright.clamp(0.0, 1.0)), on));
            let bend = one.min.y + one.height() * 0.45;
            self.fall(Rect::from_min_max(one.min, pos2(one.max.x, bend)), top, middle);
            self.fall(Rect::from_min_max(pos2(one.min.x, bend), one.max), middle, foot);
        }
    }

    /// The mesh as a shape.
    pub fn done(mut self) -> Shape {
        if self.mesh.indices.is_empty() { return Shape::Noop; }
        // (Of nothing in particular: the mark is where the work is, not a corner of the screen it would seem to reach to.)
        let [first, last, corner, ..] = self.mesh.vertices[..] else { return Shape::Noop };
        if first.pos == last.pos { self.of(Rect::from_min_max(corner.pos, corner.pos)); }
        Shape::mesh(self.mesh)
    }
}

// ---- The wall --------------------------------------------------------------------------------

/// The wall's tile, points across and down: it meets itself.
const WALL_POINTS: f32 = 640.0;

/// How much brighter its texture is than its picture: what lights a place more than another is a vertex's colour, which
/// only darkens. (Its lightest texel is 77: none of them is cut.)
pub(crate) const WALL_LIGHT: f32 = 2.2;
/// The most of that a page's own wall ([`wall`]) has of it.
const PAGE_LIGHT: f32 = 1.2;

fn wall_picture() -> &'static image::RgbImage {
    static PICTURE: OnceLock<image::RgbImage> = OnceLock::new();
    PICTURE.get_or_init(|| image::load_from_memory_with_format(WALL, image::ImageFormat::Jpeg).expect("the wall").into_rgb8())
}

/// The light on the wall down a screen, at how far down it is: cooler above, browner towards the foot.
const DAYLIGHT: [(f32, [f32; 3]); 4] = [(0.0, [1.04, 1.05, 1.14]), (0.34, [1.0, 0.99, 1.0]), (0.7, [0.97, 0.95, 0.86]), (1.0, [1.02, 0.97, 0.78])];

pub(crate) fn daylight(down: f32) -> [f32; 3] {
    let down = down.clamp(0.0, 1.0);
    let next = DAYLIGHT.iter().position(|(at, _)| *at >= down).unwrap_or(DAYLIGHT.len() - 1).max(1);
    let ((a, from), (b, to)) = (DAYLIGHT[next - 1], DAYLIGHT[next]);
    let t = (down - a) / (b - a);
    std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t)
}

/// The wall's tile for a display: as many pixels across as it is seen at, never more than it has.
fn wall_tile(pixels: usize) -> ColorImage {
    use rayon::prelude::*;
    let picture = wall_picture();
    let (n, wanted) = (picture.width() as usize, pixels.clamp(16, picture.width() as usize));
    let step = n as f32 / wanted as f32;
    // (What a pixel takes of the picture's, round its edges.)
    let shares: Vec<Vec<(usize, f32)>> = (0..wanted).map(|i| {
        let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
        (a.floor() as usize..b.ceil() as usize).map(|t| (t % n, (b.min(t as f32 + 1.0) - a.max(t as f32)).max(0.0) / step)).collect()
    }).collect();
    let texels = picture.as_raw();
    let rows: Vec<Vec<Color32>> = shares.par_iter().map(|down| {
        let mut line = vec![[0f32; 3]; n];
        for &(y, share) in down {
            for (sum, texel) in line.iter_mut().zip(texels[y * n * 3..][..n * 3].chunks_exact(3)) {
                for c in 0..3 { sum[c] += f32::from(texel[c]) * share; }
            }
        }
        shares.iter().map(|across| {
            let mut sum = [0f32; 3];
            for &(x, share) in across { for c in 0..3 { sum[c] += line[x][c] * share; } }
            let [r, g, b] = sum.map(|v| (v * WALL_LIGHT + 0.5).min(255.0) as u8);
            Color32::from_rgb(r, g, b)
        }).collect()
    }).collect();
    ColorImage::new([wanted, wanted], rows.concat())
}

/// A texture a context keeps by a `name` at a size of its display's `pixels`: made again for another, the last few kept
/// (it is seen at one size here and at another there).
pub(crate) fn kept(ctx: &Context, name: &'static str, pixels: [usize; 2], options: TextureOptions, make: impl FnOnce([usize; 2]) -> ColorImage) -> egui::TextureId {
    const MOST: usize = 3;
    type Kept = Vec<([usize; 2], TextureHandle)>;
    let id = Id::new(("ta_ui::steel", name));
    let found = ctx.data(|d| d.get_temp::<Kept>(id).and_then(|kept| kept.iter().find(|(size, _)| *size == pixels).map(|(_, texture)| texture.id())));
    if let Some(found) = found { return found; }
    let texture = ctx.load_texture(name, make(pixels), options);
    let made = texture.id();
    ctx.data_mut(|d| {
        let kept = d.get_temp_mut_or_default::<Kept>(id);
        kept.insert(0, (pixels, texture));
        kept.truncate(MOST);
    });
    made
}

/// The wall behind a page, over `rect`: etched machine plates, the same for every part of a screen that draws it, a
/// little cooler at the top of the screen and browner towards its foot. `base` is what it is to be on the whole
/// ([`crate::theme::BG`]: as it was made).
pub fn wall(ctx: &Context, rect: Rect, base: Color32) -> Shape {
    lit_wall(ctx, rect, base, daylight)
}

/// [`wall`] where it is no page's but goes round something else (the battlefield): as cool all over as at the top.
pub fn cool_wall(ctx: &Context, rect: Rect, base: Color32) -> Shape {
    lit_wall(ctx, rect, base, |_| DAYLIGHT[0].1)
}

/// The wall's tile as a texture that goes on where it ends, and how many pixels a side it is.
pub(crate) fn wall_texture(ctx: &Context) -> (egui::TextureId, i32) {
    let side = (WALL_POINTS * ctx.pixels_per_point()).round().max(1.0) as i32;
    (kept(ctx, "wall", [side as usize; 2], TextureOptions::LINEAR_REPEAT, |[side, _]| wall_tile(side)), side)
}

/// The wall in the light there is so far down the screen.
fn lit_wall(ctx: &Context, rect: Rect, base: Color32, daylight: impl Fn(f32) -> [f32; 3]) -> Shape {
    let ppp = ctx.pixels_per_point();
    let (texture, side) = wall_texture(ctx);
    let px = |v: f32| (v * ppp).round() as i32;
    let (x0, y0, x1, y1) = (px(rect.min.x), px(rect.min.y), px(rect.max.x), px(rect.max.y));
    if x1 <= x0 || y1 <= y0 { return Shape::Noop; }
    let screen = ctx.content_rect();
    // Cut where a tile ends and where the light bends.
    let cuts = |lo: i32, hi: i32, bends: &[i32]| {
        let mut at: Vec<i32> = (lo.div_euclid(side) + 1..=(hi - 1).div_euclid(side)).map(|k| k * side).chain(bends.iter().copied().filter(|&y| y > lo && y < hi)).chain([lo, hi]).collect();
        at.sort_unstable();
        at.dedup();
        at
    };
    let bends: Vec<i32> = DAYLIGHT.iter().map(|(down, _)| px(screen.min.y + screen.height() * down)).collect();
    let (xs, ys) = (cuts(x0, x1, &[]), cuts(y0, y1, &bends));
    let toned: [f32; 3] = std::array::from_fn(|c| f32::from(base.to_array()[c]) / f32::from(crate::theme::BG.to_array()[c]).max(1.0));
    let light = |y: i32| {
        let day = daylight((y as f32 / ppp - screen.min.y) / screen.height().max(1.0));
        let lit: [f32; 3] = std::array::from_fn(|c| day[c] * toned[c]);
        // (The picture is drawn no lighter than it was made: a base lighter than that gives it its hue alone.)
        let over = lit.into_iter().fold(PAGE_LIGHT, f32::max) / PAGE_LIGHT;
        let [r, g, b] = lit.map(|v| (v / over / WALL_LIGHT * 255.0).round().clamp(0.0, 255.0) as u8);
        Color32::from_rgb(r, g, b)
    };
    let mut mesh = Mesh::with_texture(texture);
    for down in ys.windows(2) {
        let v = down[0].div_euclid(side) * side;
        for across in xs.windows(2) {
            let u = across[0].div_euclid(side) * side;
            let first = mesh.vertices.len() as u32;
            for (x, y) in [(across[0], down[0]), (across[1], down[0]), (across[0], down[1]), (across[1], down[1])] {
                mesh.vertices.push(Vertex { pos: pos2(x as f32 / ppp, y as f32 / ppp), uv: pos2((x - u) as f32 / side as f32, (y - v) as f32 / side as f32), color: light(y) });
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 1, first + 3, first + 2);
        }
    }
    Shape::mesh(mesh)
}

/// A side's sign standing out of the wall in `rect` (square), as strong as `strength` (1: as it was made).
pub fn sign(ctx: &Context, rect: Rect, arm: bool, strength: f32) -> Shape {
    let pixels = (rect.width() * ctx.pixels_per_point()).round().clamp(16.0, 640.0) as usize;
    let texture = kept(ctx, if arm { "the Arm's sign" } else { "the Core's sign" }, [pixels; 2], TextureOptions::LINEAR, |[pixels, _]| {
        static SHEET: OnceLock<image::RgbaImage> = OnceLock::new();
        let sheet = SHEET.get_or_init(|| image::load_from_memory_with_format(SIGNS, image::ImageFormat::Png).expect("the signs").into_rgba8());
        let side = sheet.height();
        let mut cell = image::imageops::crop_imm(sheet, if arm { 0 } else { side }, 0, side, side).to_image();
        // (Its colours by how much they cover, as they are made smaller.)
        for p in cell.pixels_mut() { let a = u16::from(p.0[3]); for c in 0..3 { p.0[c] = ((u16::from(p.0[c]) * a + 127) / 255) as u8; } }
        let small = image::imageops::resize(&cell, pixels as u32, pixels as u32, image::imageops::FilterType::Triangle);
        ColorImage::new([pixels, pixels], small.pixels().map(|p| Color32::from_rgba_premultiplied(p.0[0].min(p.0[3]), p.0[1].min(p.0[3]), p.0[2].min(p.0[3]), p.0[3])).collect())
    });
    let k = (255.0 * strength.clamp(0.0, 1.0)) as u8;
    Shape::image(texture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_rgba_premultiplied(k, k, k, k))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALES: [f32; 6] = [1.0, 1.1, 1.25, 1.5, 2.0, 3.0];

    /// The table and the picture go together: every piece's part is there, in the picture, and its anchor is in reach.
    #[test]
    fn every_piece_has_its_part() {
        let master = master();
        let (w, h) = (master.width as f32 / master.scale, master.height as f32 / master.scale);
        for (piece, part, anchor, reach, _) in PIECES {
            let cell = master.cell(part);
            assert!(cell.at.x >= 0.0 && cell.at.y >= 0.0 && cell.at.x + cell.size.x <= w && cell.at.y + cell.size.y <= h, "{piece:?}: {cell:?} in {w}x{h}");
            let at = cell.anchor + vec2(anchor[0], anchor[1]);
            let [left, up, right, down] = reach.unwrap_or([at.x, at.y, cell.size.x - at.x, cell.size.y - at.y]);
            assert!(at.x - left >= 0.0 && at.y - up >= 0.0 && at.x + right <= cell.size.x && at.y + down <= cell.size.y, "{piece:?} reaches past its cell");
        }
        for (k, (piece, ..)) in PIECES.iter().enumerate() { assert_eq!(*piece as usize, k, "the pieces are in their order"); }
    }

    /// Where a conduit goes into its fitting nothing steps: the last pixels of the one are the first of the other, at every
    /// weight and scale. (Steel to steel: the far edge of its shadow ends a pixel or two later on a fitting's flange.)
    #[test]
    fn a_conduit_goes_into_its_fitting() {
        for ppp in SCALES {
            for weight in WEIGHTS {
                let (image, cuts, _) = Sheet::picture(ppp, weight);
                let at = |piece: Piece, x: i32, y: i32| {
                    let cut = cuts[piece as usize];
                    image.pixels[(cut.at[1] + cut.reach[1] + y) as usize * image.size[0] + (cut.at[0] + cut.reach[0] + x) as usize].to_array().map(i32::from)
                };
                let corner = cuts[Piece::TopLeft as usize];
                let (level, upright) = (cuts[Piece::PipeH as usize], cuts[Piece::PipeV as usize]);
                let across: Vec<_> = (-level.reach[1].min(corner.reach[1])..level.reach[3].min(corner.reach[3])).map(|y| (at(Piece::TopLeft, corner.reach[2] - 1, y), at(Piece::PipeH, 0, y))).collect();
                let down: Vec<_> = (-upright.reach[0].min(corner.reach[0])..upright.reach[2].min(corner.reach[2])).map(|x| (at(Piece::TopLeft, x, corner.reach[3] - 1), at(Piece::PipeV, x, 0))).collect();
                for (way, pairs) in [("level", across), ("upright", down)] {
                    let step = |(a, b): &([i32; 4], [i32; 4])| (0..4).map(|c| (a[c] - b[c]).abs()).max().unwrap();
                    let (steel, shadow): (Vec<_>, Vec<_>) = pairs.iter().partition(|(a, b)| a[3].max(b[3]) == 255);
                    let (worst, late) = (steel.iter().map(|pair| step(pair)).max().unwrap(), shadow.iter().filter(|pair| step(pair) > 48).count());
                    assert!(steel.len() >= 3 && worst <= 24 && late <= 2, "{way}, {ppp} at {weight}: a step of {worst}, {late} pixels of its shadow");
                }
            }
        }
    }

    fn drawn(ppp: f32, draw: impl Fn(&Context) -> Vec<Shape>) -> Vec<Mesh> {
        let ctx = Context::default();
        ctx.set_pixels_per_point(ppp);
        ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
        assert_eq!(ctx.pixels_per_point(), ppp);
        let mut meshes = Vec::new();
        ctx.run_ui(Default::default(), |ui| {
            meshes = draw(ui.ctx()).into_iter().filter_map(|shape| if let Shape::Mesh(mesh) = shape { Some(Mesh::clone(&mesh)) } else { None }).collect();
        }).drop_without_applying_deltas();
        meshes
    }

    /// Everything put up stands on whole pixels, wherever it is asked for, at every size: a small frame, a button lower
    /// than its bolts, a plate larger than the one there is.
    #[test]
    fn the_works_stand_on_whole_pixels() {
        for ppp in SCALES {
            for size in [vec2(9.0, 7.0), vec2(40.0, 21.3), vec2(133.3, 34.0), vec2(700.7, 58.1), vec2(1111.1, 640.0)] {
                let rect = Rect::from_min_size(pos2(33.37, 41.91), size);
                let meshes = drawn(ppp, |ctx| {
                    WEIGHTS.into_iter().flat_map(|weight| {
                        let all: [&dyn Fn(&mut Works); 6] = [&|w| w.frame(rect), &|w| w.button(rect), &|w| w.slim(rect), &|w| w.plate(rect), &|w| w.grip(rect), &|w| w.glass(rect, Color32::BLACK)];
                        all.map(|put| { let mut works = Works::new(ctx, weight); put(&mut works); works.done() })
                    }).collect()
                });
                assert_eq!(meshes.len(), 6 * WEIGHTS.len());
                for mesh in meshes {
                    assert!(mesh.is_valid());
                    // (The first two are the mark that says what it is of.)
                    for v in &mesh.vertices[2..] {
                        for at in [v.pos.x * ppp, v.pos.y * ppp] { assert!((at - at.round()).abs() < 0.01, "{at} at {ppp}, {size:?}"); }
                        assert!((0.0..=1.0).contains(&v.uv.x) && (0.0..=1.0).contains(&v.uv.y));
                    }
                }
            }
        }
    }

    /// A frame keeps inside its rect, its shadow apart, and leaves [`frame_inset`] round what it frames.
    #[test]
    fn a_frame_keeps_inside_its_rect() {
        let rect = Rect::from_min_size(pos2(20.0, 30.0), vec2(400.0, 300.0));
        for weight in WEIGHTS {
            let meshes = drawn(1.0, |ctx| { let mut works = Works::new(ctx, weight); works.frame(rect); vec![works.done()] });
            // (The shadow falls to the right and down, as far as the bolts stand out.)
            let bounds = meshes[0].calc_bounds();
            assert!(bounds.min.x >= rect.min.x - 6.5 && bounds.min.y >= rect.min.y - 6.5 && rect.expand(17.0).contains_rect(bounds), "{weight}: {bounds:?}");
            assert!(frame_inset(weight) > REACH * weight && frame_path(rect, weight).width() < rect.width());
        }
    }

    /// What is in a frame, or beside a divider, has no shadow of the steel's on it: past the conduits, the fittings and
    /// their bolts nothing of a frame covers its inside, at any scale; and the wall outside it has all of its shadow.
    #[test]
    fn a_frame_throws_no_shadow_on_what_it_frames() {
        for ppp in SCALES {
            for weight in WEIGHTS {
                let (image, cuts, _) = Sheet::picture(ppp, weight);
                let at = |piece: Piece, x: i32, y: i32| {
                    let cut = cuts[piece as usize];
                    image.pixels[(cut.at[1] + cut.reach[1] + y) as usize * image.size[0] + (cut.at[0] + cut.reach[0] + x) as usize]
                };
                for (piece, plain, beside, below) in [(Piece::FrameTopLeft, Piece::TopLeft, 1, 1), (Piece::FrameTopRight, Piece::TopRight, -1, 1), (Piece::FrameBottomLeft, Piece::BottomLeft, 1, -1)] {
                    let [left, up, right, down] = cuts[piece as usize].reach;
                    let (mut shaded, mut was, mut changed) = (0, 0, 0);
                    for (x, y) in (-up..down).flat_map(|y| (-left..right).map(move |x| (x, y))) {
                        let (now, before) = (at(piece, x, y), at(plain, x, y));
                        // (A pixel of a step's edge has some of the steel in it; and a fitting has dark seams of its own.)
                        let dark = |c: Color32| c.a() > 60 && c.r().max(c.g()).max(c.b()) < 6;
                        if x * beside > 1 && y * below > 1 { shaded += usize::from(dark(now)); was += usize::from(dark(before)); } else if x * beside < -1 || y * below < -1 { changed += usize::from(now != before); }
                    }
                    assert!(was > 40 && shaded * 8 <= was && changed == 0, "{piece:?} at {ppp}, {weight}: {shaded} of {was} left, {changed} outside it");
                }
            }
        }
    }

    /// The wall meets itself where a tile ends, and is all there is of the rect it is asked for.
    #[test]
    fn the_wall_is_one_wall() {
        for ppp in SCALES {
            let rect = Rect::from_min_size(pos2(-30.0, 500.0), vec2(1400.0, 900.0));
            let mesh = &drawn(ppp, |ctx| vec![wall(ctx, rect, crate::theme::BG)])[0];
            assert!(mesh.is_valid());
            let bounds = mesh.calc_bounds();
            for (a, b) in [(bounds.min.x, rect.min.x), (bounds.min.y, rect.min.y), (bounds.max.x, rect.max.x), (bounds.max.y, rect.max.y)] { assert!((a - b).abs() * ppp <= 0.51, "{bounds:?}"); }
            let covered: f32 = mesh.indices.chunks_exact(6).map(|quad| { let (a, d) = (mesh.vertices[quad[0] as usize].pos, mesh.vertices[quad[4] as usize].pos); (d.x - a.x) * (d.y - a.y) }).sum();
            assert!((covered - bounds.area()).abs() < bounds.area() * 1e-3, "no gap and nothing twice");
        }
        // (Two seams each way, where the plates meet, one of them at the tile's edge: that is as deep as the other.)
        let tile = wall_tile(640);
        let step = |a: usize, b: usize| (0..640).map(|y| i32::from(tile.pixels[y * 640 + a].g()).abs_diff(i32::from(tile.pixels[y * 640 + b].g()))).sum::<u32>();
        let (edge, other) = (step(639, 0), step(359, 360));
        assert!(edge < other * 5 / 4 && other < edge * 5 / 4, "the seam where it goes on is a seam as the other is: {edge} against {other}");
    }
}
