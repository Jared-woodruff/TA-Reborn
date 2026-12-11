//! The marks the map draws: what a unit's mark may show ([`mark`], from what the viewer knows of
//! it), and the shapes, drawn from a small atlas made here.
//!
//! A unit seen is its strategic icon, as the battlefield shows it far out (`strategic::icon_of`:
//! the Commander a star, buildings squares, factories hollow, armed ones hexagons, land units
//! circles, constructors hollow, aircraft triangles, ships and hovercraft diamonds, or the shape a
//! mod's `IconType` chooses: a cross, a chevron, an octagon, a bar among them); a contact on
//! radar a ring round a dot, never a kind. Each shape is white inside a dark rim in the atlas and
//! tinted with its owner's colour as it is laid, so that a pale colour keeps its edge on pale
//! ground, and thousands of marks are one mesh.

use egui::{Color32, Context, Id, Mesh, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};
use ta_render::icons::IconShape;
use ta_sim::Seen;

/// What a unit's mark on the map shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// Nothing: the viewer does not know it is there.
    None,
    /// A contact on radar or sonar: where it is, not what; whose only where the battlefield's
    /// radar marks tell it (`owner`).
    Contact { owner: bool },
    /// The unit: its icon, in its owner's colour.
    Unit,
}

/// What the viewer knows of a unit, for its mark: as the battlefield sees it (`seen`, the fog of
/// war's `Game::seen`), or everything when the viewer sees all (`all`: watching with everyone's
/// sight). A contact never says what it is, and says whose only as the battlefield colours its
/// radar marks (`owner_on_radar`: unless the colour-free team markers are on).
pub(crate) fn mark(seen: Seen, all: bool, owner_on_radar: bool) -> Mark {
    if all {
        return Mark::Unit;
    }
    match seen {
        Seen::Hidden => Mark::None,
        Seen::Radar => Mark::Contact { owner: owner_on_radar },
        Seen::Visible => Mark::Unit,
    }
}

/// A shape of the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sprite {
    /// A unit's strategic icon (and `IconShape::Ring`, the selection's ring).
    Icon(IconShape),
    /// A contact on radar or sonar: a ring round a dot.
    Contact,
    /// A metal deposit: a small ring.
    Metal,
    /// A wreck: a cross.
    Wreck,
    /// An enemy building remembered where it was last seen: a square's outline.
    Remembered,
}

/// The icons' columns in the atlas (an icon's is its shape's number), the rest's after them.
const ICONS: usize = IconShape::ALL.len();
/// Sprites in the atlas (a column each): the icons, then the rest.
const SPRITES: usize = ICONS + 4;

impl Sprite {
    fn column(self) -> usize {
        match self {
            Sprite::Icon(shape) => shape as usize,
            Sprite::Contact => ICONS,
            Sprite::Metal => ICONS + 1,
            Sprite::Wreck => ICONS + 2,
            Sprite::Remembered => ICONS + 3,
        }
    }

    fn of_column(column: usize) -> Sprite {
        match column.checked_sub(ICONS) {
            None => Sprite::Icon(IconShape::ALL[column]),
            Some(0) => Sprite::Contact,
            Some(1) => Sprite::Metal,
            Some(2) => Sprite::Wreck,
            Some(_) => Sprite::Remembered,
        }
    }

    /// Signed distance (half the shape's size a unit, y down the screen) to the coloured part
    /// at `p`: the strategic icons' own shapes (`shaders/icon.wgsl`).
    fn distance(self, p: [f32; 2]) -> f32 {
        let length = |p: [f32; 2]| p[0].hypot(p[1]);
        // (The shader's y is up the screen; here it is down.)
        let up = [p[0], -p[1]];
        match self {
            Sprite::Icon(IconShape::Square) => sd_box(p, 0.64) - 0.12,
            Sprite::Icon(IconShape::Triangle) => sd_triangle([up[0], up[1] + 0.1], 0.86),
            Sprite::Icon(IconShape::Diamond) => (p[0].abs() + p[1].abs() - 0.94) * std::f32::consts::FRAC_1_SQRT_2,
            Sprite::Icon(IconShape::Star) => sd_star5([up[0], up[1] + 0.06], 0.98, 0.46),
            Sprite::Icon(IconShape::Hexagon) => sd_hexagon(p, 0.8),
            Sprite::Icon(IconShape::Ring) => (length(p) - 0.84).abs() - 0.1,
            Sprite::Icon(IconShape::HollowSquare) => ((sd_box(p, 0.6) - 0.1).abs() - 0.13).min(length(p) - 0.2),
            Sprite::Icon(IconShape::HollowCircle) => ((length(p) - 0.72).abs() - 0.15).min(length(p) - 0.2),
            Sprite::Icon(IconShape::Cross) => sd_rect(p, [0.86, 0.27]).min(sd_rect(p, [0.27, 0.86])) - 0.05,
            Sprite::Icon(IconShape::Chevron) => sd_segment([up[0].abs(), up[1]], [0.0, 0.36], [0.6, -0.39]) - 0.28,
            Sprite::Icon(IconShape::Octagon) => sd_octagon(p, 0.8),
            Sprite::Icon(IconShape::Bar) => sd_rect(p, [0.84, 0.28]) - 0.08,
            Sprite::Icon(IconShape::Circle) => length(p) - 0.8,
            Sprite::Contact => ((length(p) - 0.76).abs() - 0.11).min(length(p) - 0.24),
            Sprite::Metal => (length(p) - 0.74).abs() - 0.14,
            Sprite::Wreck => {
                let r = [(p[0] + p[1]) * std::f32::consts::FRAC_1_SQRT_2, (p[0] - p[1]) * std::f32::consts::FRAC_1_SQRT_2];
                sd_rect(r, [0.78, 0.17]).min(sd_rect([r[1], r[0]], [0.78, 0.17]))
            }
            Sprite::Remembered => (sd_box(p, 0.62) - 0.08).abs() - 0.09,
        }
    }
}

fn sd_rect(p: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [p[0].abs() - b[0], p[1].abs() - b[1]];
    d[0].max(0.0).hypot(d[1].max(0.0)) + d[0].max(d[1]).min(0.0)
}

fn sd_box(p: [f32; 2], b: f32) -> f32 {
    sd_rect(p, [b, b])
}

/// An equilateral triangle pointing up (y up), `r` half its side (Inigo Quilez's).
fn sd_triangle(p: [f32; 2], r: f32) -> f32 {
    let k = 3f32.sqrt();
    let mut q = [p[0].abs() - r, p[1] + r / k];
    if q[0] + k * q[1] > 0.0 {
        q = [(q[0] - k * q[1]) / 2.0, (-k * q[0] - q[1]) / 2.0];
    }
    q[0] -= q[0].clamp(-2.0 * r, 0.0);
    -q[0].hypot(q[1]) * q[1].signum()
}

/// A regular hexagon, `r` the distance to its sides (Inigo Quilez's).
fn sd_hexagon(p: [f32; 2], r: f32) -> f32 {
    let k = [-0.866_025_4f32, 0.5, 0.577_350_26];
    let mut q = [p[0].abs(), p[1].abs()];
    let d = 2.0 * (k[0] * q[0] + k[1] * q[1]).min(0.0);
    q = [q[0] - d * k[0], q[1] - d * k[1]];
    q = [q[0] - q[0].clamp(-k[2] * r, k[2] * r), q[1] - r];
    q[0].hypot(q[1]) * q[1].signum()
}

/// A regular octagon, `r` the distance to its sides (Inigo Quilez's).
/// Distance to the segment from `a` to `b`.
fn sd_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (pa, ba) = ([p[0] - a[0], p[1] - a[1]], [b[0] - a[0], b[1] - a[1]]);
    let h = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1])).clamp(0.0, 1.0);
    (pa[0] - ba[0] * h).hypot(pa[1] - ba[1] * h)
}

fn sd_octagon(p: [f32; 2], r: f32) -> f32 {
    let k = [-0.923_879_5f32, 0.382_683_43, 0.414_213_57];
    let mut q = [p[0].abs(), p[1].abs()];
    let d = 2.0 * (k[0] * q[0] + k[1] * q[1]).min(0.0);
    q = [q[0] - d * k[0], q[1] - d * k[1]];
    let d = 2.0 * (-k[0] * q[0] + k[1] * q[1]).min(0.0);
    q = [q[0] + d * k[0], q[1] - d * k[1]];
    q = [q[0] - q[0].clamp(-k[2] * r, k[2] * r), q[1] - r];
    q[0].hypot(q[1]) * q[1].signum()
}

/// A five-pointed star pointing up (y up), `r` its outer radius, `rf` its inner over its outer
/// (Inigo Quilez's).
fn sd_star5(p: [f32; 2], r: f32, rf: f32) -> f32 {
    let k1 = [0.809_017f32, -0.587_785_24];
    let k2 = [-k1[0], k1[1]];
    let mut q = [p[0].abs(), p[1]];
    let d1 = 2.0 * (k1[0] * q[0] + k1[1] * q[1]).max(0.0);
    q = [q[0] - d1 * k1[0], q[1] - d1 * k1[1]];
    let d2 = 2.0 * (k2[0] * q[0] + k2[1] * q[1]).max(0.0);
    q = [q[0] - d2 * k2[0], q[1] - d2 * k2[1]];
    q[0] = q[0].abs();
    q[1] -= r;
    let ba = [rf * -k1[1], rf * k1[0] - 1.0];
    let h = ((q[0] * ba[0] + q[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1])).clamp(0.0, r);
    let e = [q[0] - ba[0] * h, q[1] - ba[1] * h];
    e[0].hypot(e[1]) * (q[1] * ba[0] - q[0] * ba[1]).signum()
}

/// The atlas's rows: its cells' sides (pixels), a size of mark each.
const ROWS: [usize; 5] = [12, 18, 26, 38, 56];
/// Pixels round a shape its cell keeps for the dark rim and its edge's smoothing, and the rim's
/// width (the strategic icons').
const MARGIN: f32 = 2.5;
const RIM: f32 = 1.5;
/// Clear pixels between cells (a mark's edge never takes a neighbour's in).
const PAD: usize = 1;

/// Half a row's shape in pixels.
fn half(row: usize) -> f32 {
    ROWS[row] as f32 / 2.0 - MARGIN
}

/// The atlas's size in pixels: a column a sprite as wide as the largest row's cells.
fn atlas_size() -> [usize; 2] {
    [SPRITES * (ROWS[ROWS.len() - 1] + 2 * PAD), ROWS.iter().map(|side| side + 2 * PAD).sum()]
}

/// Where a row's cell of a column begins in the atlas (its top left, inside its padding).
fn cell_origin(row: usize, column: usize) -> [usize; 2] {
    [column * (ROWS[ROWS.len() - 1] + 2 * PAD) + PAD, ROWS[..row].iter().map(|side| side + 2 * PAD).sum::<usize>() + PAD]
}

/// The atlas's pixels: a row a size, a column a sprite; each shape white, lit a little from the
/// top as the strategic icons are, inside its dark rim, premultiplied.
fn atlas_image() -> egui::ColorImage {
    let [width, height] = atlas_size();
    let mut pixels = vec![Color32::TRANSPARENT; width * height];
    for (row, &side) in ROWS.iter().enumerate() {
        let half = half(row);
        for column in 0..SPRITES {
            let sprite = Sprite::of_column(column);
            let [left, top] = cell_origin(row, column);
            for y in 0..side {
                for x in 0..side {
                    let p = [(x as f32 + 0.5 - side as f32 / 2.0) / half, (y as f32 + 0.5 - side as f32 / 2.0) / half];
                    let d = sprite.distance(p) * half;
                    let fill = (0.5 - d).clamp(0.0, 1.0);
                    let total = (0.5 - (d - RIM)).clamp(0.0, 1.0);
                    if total <= 0.0 {
                        continue;
                    }
                    let shade = 0.9 - 0.1 * p[1].clamp(-1.0, 1.0);
                    let light = (fill * shade * 255.0).round() as u8;
                    pixels[(top + y) * width + left + x] = Color32::from_rgba_premultiplied(light, light, light, (total * 255.0).round() as u8);
                }
            }
        }
    }
    egui::ColorImage::new([width, height], pixels)
}

/// The atlas's texture in `ctx`'s interface (made the first time it is asked for).
pub(crate) fn atlas(ctx: &Context) -> TextureHandle {
    let id = Id::new("minimap::marks::atlas");
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let texture = ctx.load_texture("minimap marks", atlas_image(), TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// Lays `sprite` into `mesh` (whose texture is the atlas), centred on `at`, `size` points across
/// (its shape, without the rim; as `strategic::icon_of` sizes it), tinted `tint`; `ppp` pixels to
/// the point. From the atlas's row nearest the size it is shown at.
pub(crate) fn add(mesh: &mut Mesh, at: Pos2, sprite: Sprite, size: f32, tint: Color32, ppp: f32) {
    let want = (size * ppp / 2.0).max(1.0);
    // (The row nearest by ratio: rows give way to the next at the geometric mean of their halves.)
    let mut row = 0;
    while row + 1 < ROWS.len() && want * want > half(row) * half(row + 1) {
        row += 1;
    }
    let side = ROWS[row] as f32;
    let [left, top] = cell_origin(row, sprite.column());
    let [w, h] = atlas_size().map(|v| v as f32);
    let uv = Rect::from_min_size(pos2(left as f32 / w, top as f32 / h), vec2(side / w, side / h));
    // (The cell's side in points: as much larger than the shape as the row's is.)
    let cell = side * want / half(row) / ppp;
    mesh.add_rect_with_uv(Rect::from_center_size(at, vec2(cell, cell)), uv, tint);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the viewer does not see is not drawn; what radar reports is a place, never a kind;
    /// what it sees is the unit itself; watching with everyone's sight, everything.
    #[test]
    fn a_mark_shows_only_what_the_viewer_knows() {
        assert_eq!(mark(Seen::Hidden, false, true), Mark::None, "out of sight and off radar: nothing");
        assert_eq!(mark(Seen::Radar, false, true), Mark::Contact { owner: true }, "radar: a contact, whose as the battlefield colours it");
        assert_eq!(mark(Seen::Radar, false, false), Mark::Contact { owner: false }, "with the colour-free team markers, nobody's");
        assert_eq!(mark(Seen::Visible, false, false), Mark::Unit, "in sight: the unit's icon");
        for seen in [Seen::Hidden, Seen::Radar, Seen::Visible] {
            assert_eq!(mark(seen, true, false), Mark::Unit, "watching with everyone's sight: everything ({seen:?})");
        }
    }

    /// Each shape is drawn at every size: lit, inside a dark rim; and the pixels between cells
    /// stay clear, so that a mark never takes in its neighbour's edge.
    #[test]
    fn every_shape_is_drawn_lit_in_a_dark_rim_at_every_size() {
        let image = atlas_image();
        let [width, height] = image.size;
        assert_eq!([width, height], atlas_size());
        let at = |x: usize, y: usize| image.pixels[y * width + x];
        for (row, &side) in ROWS.iter().enumerate() {
            for column in 0..SPRITES {
                let [left, top] = cell_origin(row, column);
                let sprite = Sprite::of_column(column);
                assert_eq!(sprite.column(), column);
                let cell: Vec<Color32> = (0..side).flat_map(|y| (0..side).map(move |x| (x, y))).map(|(x, y)| at(left + x, top + y)).collect();
                assert!(cell.iter().any(|c| c.r() > 120 && c.a() > 200), "{sprite:?} at {side}: some of it lit");
                assert!(cell.iter().any(|c| c.r() < 40 && c.a() > 150), "{sprite:?} at {side}: a dark rim");
                for k in 0..side + 2 * PAD {
                    for (x, y) in [(k, 0), (k, side + 1), (0, k), (side + 1, k)] {
                        assert_eq!(at(left + x - PAD, top + y - PAD).a(), 0, "{sprite:?} at {side}: the padding clear");
                    }
                }
            }
        }
    }

    /// A mark is laid from the row nearest its size on screen, the cell scaled to put the shape
    /// at the size asked for.
    #[test]
    fn a_mark_is_laid_at_the_size_asked_for() {
        let mut mesh = Mesh::default();
        add(&mut mesh, pos2(100.0, 100.0), Sprite::Icon(IconShape::Star), 10.0, Color32::RED, 1.8);
        assert_eq!(mesh.vertices.len(), 4);
        let width = mesh.vertices[1].pos.x - mesh.vertices[0].pos.x;
        // (18 pixels of shape: the 26-pixel row, whose shape is 21 pixels across.)
        assert!((width - 26.0 * 9.0 / 10.5 / 1.8).abs() < 1e-3, "{width}");
        assert_eq!(mesh.vertices[0].color, Color32::RED);
    }
}
