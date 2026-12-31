//! What egui lays out drawn without a window or a graphics card, as a picture of any size: a card to be shown
//! around (the launcher's `pages/score/share.rs`) is the same from every window and every computer, and the look
//! itself can be seen from a test ([`crate::specimen`]). It draws as `egui_glow` does:
//! triangles, their colours and textures multiplied and laid over each other in gamma space, a pixel
//! belonging to a triangle when its middle does.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ImageData, Mesh, Primitive, Vertex};
use egui::{Color32, ColorImage, Context, Event, Pos2, RawInput, Rect, TextureId, TextureWrapMode, TexturesDelta, Ui, Vec2};

/// The textures what is drawn has, as egui hands them out.
#[derive(Default)]
pub struct Textures(HashMap<TextureId, Texture>);

/// One of them; after it, once it has been drawn that small, the same half as large, and half of that.
struct Texture {
    levels: Vec<ColorImage>,
    /// Past its edges it begins again (else what is on them goes on).
    repeats: bool,
}

impl Textures {
    /// Takes in what has changed of them since. (None is let go of: they live as long as one picture.)
    pub fn take(&mut self, mut delta: TexturesDelta) {
        for (id, changes) in std::mem::take(&mut delta.set) {
            for change in changes {
                let ImageData::Color(image) = change.image;
                match (change.pos, self.0.get_mut(&id)) {
                    (None, _) => {
                        self.0.insert(id, Texture { levels: vec![ColorImage::clone(&image)], repeats: change.options.wrap_mode == TextureWrapMode::Repeat });
                    }
                    (Some([x, y]), Some(texture)) => {
                        texture.levels.truncate(1);
                        let whole = &mut texture.levels[0];
                        for (row, line) in image.pixels.chunks_exact(image.size[0].max(1)).enumerate() {
                            let at = (y + row) * whole.size[0] + x;
                            whole.pixels[at..at + line.len()].copy_from_slice(line);
                        }
                    }
                    (Some(_), None) => {}
                }
            }
        }
        delta.clear();
    }
}

/// What `add` lays out on a page of `size` points at `scale` pixels a point in our look, a few frames on (what fades in
/// is there), with the pointer at `pointer`.
pub fn page(size: Vec2, scale: f32, pointer: Option<Pos2>, add: impl FnMut(&mut Ui)) -> ColorImage {
    page_over(Color32::BLACK, size, scale, pointer, add)
}

/// [`page`] over `under`: with nothing behind it ([`Color32::TRANSPARENT`]) a picture to be laid over something else, its
/// colours multiplied by how much they cover (light that covers nothing: more of it than that).
pub fn page_over(under: Color32, size: Vec2, scale: f32, pointer: Option<Pos2>, mut add: impl FnMut(&mut Ui)) -> ColorImage {
    let ctx = Context::default();
    crate::theme::install(&ctx);
    let mut textures = Textures::default();
    let mut last = Vec::new();
    for frame in 0..4 {
        // (No card's limit to keep to.)
        let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(f64::from(frame) * 0.5), max_texture_side: Some(16384), ..Default::default() };
        raw.viewports.entry(raw.viewport_id).or_default().native_pixels_per_point = Some(scale);
        raw.events.extend(pointer.map(Event::PointerMoved));
        let output = ctx.run_ui(raw, |ui| add(ui));
        textures.take(output.textures_delta);
        last = ctx.tessellate(output.shapes, output.pixels_per_point);
    }
    draw([(size.x * scale).round() as usize, (size.y * scale).round() as usize], scale, &last, &mut textures, under)
}

/// The picture of `shapes` (as `Context::tessellate` has them), `size` pixels large, `scale` of them a point,
/// over `under`: drawn in bands, one a thread, each the same as it would be alone.
pub fn draw(size: [usize; 2], scale: f32, shapes: &[ClippedPrimitive], textures: &mut Textures, under: Color32) -> ColorImage {
    let mut picture = ColorImage::filled(size, under);
    // The textures as small as they are drawn, made before all of the bands look at them.
    for (mesh, _) in meshes(shapes) {
        let Some(Texture { levels, .. }) = textures.0.get_mut(&mesh.texture_id) else { continue };
        let most = corners(mesh).map(|[a, b, c]| halvings(a, b, c, scale, levels[0].size)).max().unwrap_or(0);
        while levels.len() <= most {
            levels.push(halved(&levels[levels.len() - 1]));
        }
    }
    let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get().min(8));
    let (wide, rows) = (size[0].max(1), size[1].div_ceil(threads).max(1));
    let textures = &*textures;
    std::thread::scope(|scope| {
        for (k, pixels) in picture.pixels.chunks_mut(rows * wide).enumerate() {
            scope.spawn(move || Band { pixels, wide, top: k * rows }.draw(size, scale, shapes, textures));
        }
    });
    picture
}

/// The meshes there are to draw, and what each is clipped to. (A callback draws on a graphics card only.)
fn meshes(shapes: &[ClippedPrimitive]) -> impl Iterator<Item = (&Mesh, Rect)> {
    shapes.iter().filter_map(|ClippedPrimitive { clip_rect, primitive }| if let Primitive::Mesh(mesh) = primitive { Some((mesh, *clip_rect)) } else { None })
}

fn corners(mesh: &Mesh) -> impl Iterator<Item = [&Vertex; 3]> {
    mesh.indices.chunks_exact(3).map(|corners| [0, 1, 2].map(|k| &mesh.vertices[corners[k] as usize]))
}

/// How often a texture this large is halved to have about a texel a pixel on this triangle.
fn halvings(a: &Vertex, b: &Vertex, c: &Vertex, scale: f32, size: [usize; 2]) -> usize {
    if size[0] * size[1] == 0 {
        return 0;
    }
    let across = |a: Pos2, b: Pos2, c: Pos2| ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs();
    let (texels, pixels) = (across(a.uv, b.uv, c.uv) * (size[0] * size[1]) as f32, across(a.pos, b.pos, c.pos) * scale * scale);
    let most = size[0].max(size[1]).ilog2() as f32;
    if pixels <= 0.0 || texels <= pixels { 0 } else { (0.5 * (texels / pixels).log2()).round().min(most) as usize }
}

/// `image` at half its size: each pixel the middle of four.
fn halved(image: &ColorImage) -> ColorImage {
    let [wide, high] = image.size;
    let size = [(wide / 2).max(1), (high / 2).max(1)];
    let at = |x: usize, y: usize| image.pixels[y.min(high - 1) * wide + x.min(wide - 1)].to_array();
    let pixels = (0..size[0] * size[1]).map(|k| {
        let (x, y) = (k % size[0] * 2, k / size[0] * 2);
        let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
        let [r, g, b, a] = std::array::from_fn(|k| (four.iter().map(|texel| u16::from(texel[k])).sum::<u16>() + 2) / 4).map(|v| v as u8);
        Color32::from_rgba_premultiplied(r, g, b, a)
    }).collect();
    ColorImage::new(size, pixels)
}

/// The pixels of a clip rectangle, as the graphics card's scissor has them: from, and up to.
fn pixels(clip: Rect, scale: f32, size: [usize; 2]) -> [i64; 4] {
    let within = |v: f32, most: usize| (v * scale).round().clamp(0.0, most as f32) as i64;
    [within(clip.min.x, size[0]), within(clip.min.y, size[1]), within(clip.max.x, size[0]), within(clip.max.y, size[1])]
}

/// A pixel in the parts corners are placed by: 1/256, so that two triangles along one edge share its pixels
/// out between them, each to one of them.
const PART: i64 = 256;

/// Some rows of the picture, from `top` on.
struct Band<'a> {
    pixels: &'a mut [Color32],
    wide: usize,
    top: usize,
}

impl Band<'_> {
    fn draw(mut self, size: [usize; 2], scale: f32, shapes: &[ClippedPrimitive], textures: &Textures) {
        let rows = [self.top as i64, (self.top + self.pixels.len() / self.wide) as i64];
        for (mesh, clip) in meshes(shapes) {
            let Some(Texture { levels, repeats }) = textures.0.get(&mesh.texture_id).filter(|texture| texture.levels[0].size[0] * texture.levels[0].size[1] > 0) else { continue };
            let [left, top, right, foot] = pixels(clip, scale, size);
            let within = [left, top.max(rows[0]), right, foot.min(rows[1])];
            if within[1] >= within[3] {
                continue;
            }
            for [a, b, c] in corners(mesh) {
                triangle(&mut self, a, b, c, scale, within, (&levels[halvings(a, b, c, scale, levels[0].size)], *repeats));
            }
        }
    }
}

fn triangle(band: &mut Band, a: &Vertex, b: &Vertex, c: &Vertex, scale: f32, within: [i64; 4], texture: (&ColorImage, bool)) {
    let place = |p: Pos2| ((p.x * scale * PART as f32).round() as i64, (p.y * scale * PART as f32).round() as i64);
    let (pa, mut pb, mut pc) = (place(a.pos), place(b.pos), place(c.pos));
    let (mut b, mut c) = (b, c);
    let side = |from: (i64, i64), to: (i64, i64), at: (i64, i64)| (to.0 - from.0) * (at.1 - from.1) - (to.1 - from.1) * (at.0 - from.0);
    let mut area = side(pa, pb, pc);
    if area == 0 {
        return;
    }
    if area < 0 {
        (pb, pc, b, c, area) = (pc, pb, c, b, -area);
    }
    let from = [(pa.0.min(pb.0).min(pc.0) / PART - 1).max(within[0]), (pa.1.min(pb.1).min(pc.1) / PART - 1).max(within[1])];
    let to = [(pa.0.max(pb.0).max(pc.0) / PART + 2).min(within[2]), (pa.1.max(pb.1).max(pc.1) / PART + 2).min(within[3])];
    if from[0] >= to[0] || from[1] >= to[1] {
        return;
    }
    // A pixel right on an edge is the triangle's whose top or left edge that is.
    let edge = |from: (i64, i64), to: (i64, i64)| {
        let way = (to.0 - from.0, to.1 - from.1);
        i64::from(!(way.1 < 0 || (way.1 == 0 && way.0 > 0)))
    };
    let edges = [(pb, pc, edge(pb, pc)), (pc, pa, edge(pc, pa)), (pa, pb, edge(pa, pb))];
    // One colour and one texel all over, as most of what egui lays out has.
    let plain = (a.color == b.color && b.color == c.color && a.uv == b.uv && b.uv == c.uv).then(|| times(a.color.to_array().map(f32::from), texel(texture, a.uv)));
    for y in from[1]..to[1] {
        let start = (from[0] * PART + PART / 2, y * PART + PART / 2);
        let mut sides = edges.map(|(from, to, off)| side(from, to, start) - off);
        let steps = edges.map(|(from, to, _)| -(to.1 - from.1) * PART);
        for x in from[0]..to[0] {
            if sides.iter().all(|side| *side >= 0) {
                let seen = plain.unwrap_or_else(|| {
                    let share = [0, 1].map(|k| (sides[k] + edges[k].2) as f32 / area as f32);
                    let mix = |a: f32, b: f32, c: f32| a * share[0] + b * share[1] + c * (1.0 - share[0] - share[1]);
                    let uv = Pos2::new(mix(a.uv.x, b.uv.x, c.uv.x), mix(a.uv.y, b.uv.y, c.uv.y));
                    let colour: [f32; 4] = std::array::from_fn(|k| mix(f32::from(a.color.to_array()[k]), f32::from(b.color.to_array()[k]), f32::from(c.color.to_array()[k])));
                    times(colour, texel(texture, uv))
                });
                let at = &mut band.pixels[(y as usize - band.top) * band.wide + x as usize];
                *at = over(seen, *at, grain(x as f32 + 0.5, y as f32 + 0.5));
            }
            for (side, step) in sides.iter_mut().zip(steps) {
                *side += step;
            }
        }
    }
}

/// Two colours multiplied (0 to 255 each).
fn times(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|k| a[k] * b[k] / 255.0)
}

/// The texture at `uv`, between its four nearest texels; past its edges what is on them, or, of one that `repeats`, what
/// is at the other side.
fn texel((texture, repeats): (&ColorImage, bool), uv: Pos2) -> [f32; 4] {
    let [wide, high] = texture.size;
    let at = [uv.x * wide as f32 - 0.5, uv.y * high as f32 - 0.5];
    let low = at.map(f32::floor);
    let part = [at[0] - low[0], at[1] - low[1]];
    let place = |v: f32, size: usize| if repeats { (v as i64).rem_euclid(size as i64) as usize } else { (v.max(0.0) as usize).min(size - 1) };
    let texel = |x: f32, y: f32| texture.pixels[place(y, high) * wide + place(x, wide)].to_array();
    let four = [texel(low[0], low[1]), texel(low[0] + 1.0, low[1]), texel(low[0], low[1] + 1.0), texel(low[0] + 1.0, low[1] + 1.0)];
    std::array::from_fn(|k| {
        let across = |a: usize, b: usize| f32::from(four[a][k]) + (f32::from(four[b][k]) - f32::from(four[a][k])) * part[0];
        across(0, 1) + (across(2, 3) - across(0, 1)) * part[1]
    })
}

/// A little noise, less than a step of a colour, that keeps a soft shade from standing in bands (the one
/// egui's own painter has).
fn grain(x: f32, y: f32) -> f32 {
    let fract = |v: f32| v - v.floor();
    (fract(52.982_918_9 * fract(0.067_110_56 * x + 0.005_837_15 * y)) - 0.5) * 0.95
}

/// `seen` (premultiplied) laid over `under`.
fn over(seen: [f32; 4], under: Color32, grain: f32) -> Color32 {
    let left = 1.0 - seen[3] / 255.0;
    let under = under.to_array();
    let [r, g, b, a] = std::array::from_fn(|k| (seen[k] + if k < 3 { grain } else { 0.0 } + f32::from(under[k]) * left + 0.5).clamp(0.0, 255.0) as u8);
    Color32::from_rgba_premultiplied(r, g, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{CornerRadius, RawInput, Shape, pos2, vec2};

    /// `shapes` laid out by egui at `scale` pixels a point, drawn here.
    fn drawn(size: [usize; 2], scale: f32, paint: impl Fn(&egui::Ui)) -> ColorImage {
        let ctx = egui::Context::default();
        let mut textures = Textures::default();
        let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size[0] as f32, size[1] as f32) / scale)), ..Default::default() };
        raw.viewports.entry(raw.viewport_id).or_default().native_pixels_per_point = Some(scale);
        let output = ctx.run_ui(raw, |ui| paint(ui));
        let shapes = ctx.tessellate(output.shapes, output.pixels_per_point);
        assert_eq!(output.pixels_per_point, scale);
        textures.take(output.textures_delta);
        draw(size, scale, &shapes, &mut textures, Color32::BLACK)
    }

    /// A rectangle covers its pixels and no others, all of them alike; and its clip is kept to.
    #[test]
    fn a_plate_has_its_pixels() {
        let red = Color32::from_rgb(200, 10, 20);
        let picture = drawn([40, 30], 2.0, |ui| {
            ui.painter().with_clip_rect(Rect::from_min_max(pos2(0.0, 0.0), pos2(20.0, 10.0))).rect_filled(Rect::from_min_max(pos2(4.0, 3.0), pos2(15.0, 12.0)), CornerRadius::ZERO, red);
        });
        for (k, pixel) in picture.pixels.iter().enumerate() {
            let (x, y) = (k % 40, k / 40);
            let inside = (9..29).contains(&x) && (7..20).contains(&y);
            let outside = !(7..31).contains(&x) || !(5..20).contains(&y);
            if inside {
                assert!(pixel.r().abs_diff(red.r()) <= 1 && pixel.g().abs_diff(red.g()) <= 1 && pixel.b().abs_diff(red.b()) <= 1, "{x},{y}: {pixel:?}");
            } else if outside {
                assert!(pixel.r() <= 1, "{x},{y}: {pixel:?}");
            }
        }
    }

    /// Triangles that share an edge leave no pixel of it out and lay none over twice: what is half seen is half
    /// seen all over.
    #[test]
    fn neighbours_share_their_edge_out() {
        for (scale, tip) in [(1.0, pos2(17.3, 11.9)), (1.5, pos2(9.5, 20.25)), (2.0, pos2(16.0, 16.0))] {
            let half = Color32::from_rgba_premultiplied(100, 100, 100, 128);
            let size = [(32.0 * scale) as usize; 2];
            let picture = drawn(size, scale, |ui| {
                let mut mesh = Mesh::default();
                for at in [pos2(-1.0, -1.0), pos2(33.0, -1.0), pos2(33.0, 33.0), pos2(-1.0, 33.0), tip] {
                    mesh.colored_vertex(at, half);
                }
                for k in 0..4 {
                    mesh.add_triangle(k, (k + 1) % 4, 4);
                }
                ui.painter().add(Shape::mesh(mesh));
            });
            assert!(picture.pixels.iter().all(|pixel| pixel.r().abs_diff(100) <= 1), "{scale}: {:?}", picture.pixels.iter().map(|p| p.r()).collect::<std::collections::BTreeSet<_>>());
        }
    }

    /// A picture shown at its own size is that picture; and words are drawn.
    #[test]
    fn pictures_and_words_come_out() {
        let ctx = egui::Context::default();
        let pixels: Vec<Color32> = (0..64).map(|k| Color32::from_rgb((k * 4) as u8, 255 - (k * 3) as u8, (k % 8 * 30) as u8)).collect();
        let source = ColorImage::new([8, 8], pixels);
        let mut textures = Textures::default();
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(60.0, 24.0))), ..Default::default() };
        let mut held = None;
        let output = ctx.run_ui(raw, |ui| {
            let texture = held.get_or_insert_with(|| ui.ctx().load_texture("picture", source.clone(), egui::TextureOptions::LINEAR));
            ui.painter().image(texture.id(), Rect::from_min_size(Pos2::ZERO, vec2(8.0, 8.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            ui.painter().text(pos2(20.0, 2.0), egui::Align2::LEFT_TOP, "TA", egui::FontId::proportional(16.0), Color32::WHITE);
        });
        let shapes = ctx.tessellate(output.shapes, output.pixels_per_point);
        textures.take(output.textures_delta);
        let picture = draw([60, 24], 1.0, &shapes, &mut textures, Color32::BLACK);
        for y in 0..8 {
            for x in 0..8 {
                let (seen, had) = (picture.pixels[y * 60 + x], source.pixels[y * 8 + x]);
                assert!(seen.to_array().iter().zip(had.to_array()).all(|(a, b)| a.abs_diff(b) <= 2), "{x},{y}: {seen:?} for {had:?}");
            }
        }
        let bright = (0..24).flat_map(|y| (20..60).map(move |x| (x, y))).filter(|&(x, y)| picture.pixels[y * 60 + x].r() > 180).count();
        assert!((20..300).contains(&bright), "{bright} bright pixels of the words");
    }

    /// Past its edges a picture goes on with what is on them, or, one that repeats, begins again.
    #[test]
    fn a_picture_that_repeats_begins_again() {
        for (options, there) in [(egui::TextureOptions::NEAREST, 30), (egui::TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..egui::TextureOptions::NEAREST }, 200)] {
            let ctx = egui::Context::default();
            let source = ColorImage::new([4, 1], [200, 90, 60, 30].map(Color32::from_gray).to_vec());
            let texture = ctx.load_texture("ramp", source, options);
            let output = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(8.0, 1.0))), ..Default::default() }, |ui| {
                ui.painter().image(texture.id(), Rect::from_min_size(Pos2::ZERO, vec2(8.0, 1.0)), Rect::from_min_max(Pos2::ZERO, pos2(2.0, 1.0)), Color32::WHITE);
            });
            let shapes = ctx.tessellate(output.shapes, output.pixels_per_point);
            let mut textures = Textures::default();
            textures.take(output.textures_delta);
            let picture = draw([8, 1], 1.0, &shapes, &mut textures, Color32::BLACK);
            assert!(picture.pixels[0].r().abs_diff(200) <= 1 && picture.pixels[4].r().abs_diff(there) <= 1, "{:?}", picture.pixels);
        }
    }

    /// A picture drawn far smaller than it is has all of it in what is seen, not one texel in many.
    #[test]
    fn what_is_drawn_small_is_seen_whole() {
        let ctx = egui::Context::default();
        // (A line in four of it is white.)
        let source = ColorImage::new([256, 256], (0..256 * 256).map(|k| if k % 4 == 0 { Color32::WHITE } else { Color32::BLACK }).collect());
        let texture = ctx.load_texture("lines", source, egui::TextureOptions::LINEAR);
        let output = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(32.0, 32.0))), ..Default::default() }, |ui| {
            ui.painter().image(texture.id(), Rect::from_min_size(Pos2::ZERO, vec2(32.0, 32.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        });
        let shapes = ctx.tessellate(output.shapes, output.pixels_per_point);
        let mut textures = Textures::default();
        textures.take(output.textures_delta);
        let picture = draw([32, 32], 1.0, &shapes, &mut textures, Color32::BLACK);
        assert!(picture.pixels.iter().all(|pixel| (60..=70).contains(&pixel.r())), "{:?}", &picture.pixels[..8]);
        assert_eq!(textures.0[&texture.id()].levels.len(), 4, "halved three times, and no more");
    }
}
