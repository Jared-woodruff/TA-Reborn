//! Portraits of Forged Alliance's units, drawn from the player's own copy of the game: what the launcher's import
//! shows of what it makes (`apps/ta_launcher/src/supcom_reel.rs`), before any of it is made. A unit's mesh at rest in
//! its own paint, by a small painter of our own on the processor: a worn yard's light from the front, the gate's light
//! behind it in its faction's colour, its own shadow on it, on a clear ground. A portrait a few hundred texels high
//! takes some tens of milliseconds.
//!
//! What the paint's channels hold is as docs/SUPCOM_UNITS.md has it: how much is mirrored, how glossy it is, how much
//! it glows and where the player's colour goes; the light is ours, not the game's.

use rayon::prelude::*;
use ta_formats::dds::{self, Image};
use ta_formats::surface::Finish;

use crate::factions::textures;
use crate::files::Files;
use crate::{Error, Result, scm, unit};

type V3 = [f32; 3];

/// How many samples a texel of the portrait is made of, each way.
const SAMPLES: usize = 3;
/// How far off a unit is looked at from, in its own sizes: a long lens.
const EYE: f32 = 4.6;
/// What is kept free round the unit, a share of the portrait's height, for what glows on it.
const ROOM: f32 = 0.045;
/// The shadow map's side.
const SHADOW: usize = 1024;
/// How the sheet of light behind a unit and the lights before it stand (to the right, up, towards the eye), and how
/// strong they are.
const KEY: (V3, V3) = ([-0.52, 0.72, 0.62], [3.3, 3.05, 2.6]);
const FILL: (V3, V3) = ([0.85, 0.12, 0.45], [0.20, 0.25, 0.34]);
const BACK: [(V3, f32); 2] = [([-0.62, 0.30, -0.72], 1.3), ([0.66, 0.42, -0.62], 2.2)];

/// A unit as it sits for its portrait: its mesh and its paint.
pub struct Sitter {
    vertices: Vec<scm::Vertex>,
    triangles: Vec<[u32; 3]>,
    /// Its colour, its specular and team colour and its normal maps (DDS), as the game has them.
    paint: [Option<Vec<u8>>; 3],
    gain: V3,
    finish: Finish,
    /// How long one of its lengths is, in the game's cells.
    scale: f32,
}

/// How a portrait is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sitting {
    /// How high the portrait is at most (texels), and how wide at most, in its heights.
    pub height: usize,
    pub widest: f32,
    /// Where it is looked at from: degrees round to its left from straight ahead, and degrees above the level.
    pub yaw: f32,
    pub pitch: f32,
    /// The colour of the light behind it, and the player's colour on it (sRGB, 0 to 1).
    pub light: V3,
    pub player: V3,
}

/// A portrait on a clear ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Portrait {
    pub width: usize,
    pub height: usize,
    /// Row by row from the top: red, green, blue (sRGB, multiplied by the alpha) and alpha. What glows round it is
    /// light alone: a colour with less alpha than itself.
    pub pixels: Vec<[u8; 4]>,
    /// Where its middle stands on the ground, in shares of the width and the height.
    pub foot: [f32; 2],
    /// How many texels one of the game's cells takes, as far off as its middle: how large it is beside another.
    pub cell: f32,
}

impl Sitter {
    /// The unit `id` (`UEL0001`) of the copy; none where the copy has no such unit.
    pub fn read(files: &Files, id: &str) -> Result<Option<Sitter>> {
        let id = id.to_ascii_lowercase();
        let Some(blueprint) = files.read(&format!("units/{id}/{id}_unit.bp"))? else { return Ok(None) };
        let blueprint = unit::parse(&id, &String::from_utf8_lossy(&blueprint))?;
        let Some(lod) = blueprint.display.lods.first() else { return Ok(None) };
        let Some(mesh) = files.read(&lod.mesh)? else { return Ok(None) };
        let paint = [files.read(&lod.albedo)?, files.read(&lod.specular)?, files.read(&lod.normals)?];
        Sitter::new(scm::parse(&mesh)?, paint, &lod.shader, blueprint.display.uniform_scale as f32).map(Some)
    }

    /// The `mesh` in its `paint` (its colour, specular and normal maps), drawn as `shader` says its channels are, one of
    /// its lengths `scale` of the game's cells.
    pub fn new(mesh: scm::Mesh, paint: [Option<Vec<u8>>; 3], shader: &str, scale: f32) -> Result<Sitter> {
        if mesh.triangles.is_empty() {
            return Err(Error::Format("a mesh with nothing to draw".into()));
        }
        let gain = textures::paint_gain(shader).map(|g| g as f32 / 256.0);
        Ok(Sitter { vertices: mesh.vertices, triangles: mesh.triangles, paint, gain, finish: textures::finish(shader), scale: if scale.is_finite() && scale > 0.0 { scale } else { 1.0 } })
    }

    /// Its portrait. None where nothing of it is to be seen.
    pub fn sit(&self, how: &Sitting) -> Option<Portrait> {
        let view = View::of(self, how)?;
        let picture = view.rows * view.columns;
        let depth = depths(&view.corners, &self.triangles, view.columns, view.rows, true);
        let shade = self.shadow(&view);
        let maps = self.maps(&view);
        // Every sample's colour as it is seen (light's own measure, brought within what a screen shows), and what of it
        // glows.
        let mut seen = vec![[0.0f32; 4]; picture];
        let mut glows = vec![[0.0f32; 3]; picture];
        seen.par_chunks_mut(view.columns).zip(glows.par_chunks_mut(view.columns)).enumerate().for_each(|(y, (row, glow))| {
            for x in 0..view.columns {
                let (_, which) = depth[y * view.columns + x];
                if which == NONE {
                    continue;
                }
                let (colour, shines) = self.colour(&view, &depth, &shade, &maps, how, x, y, which);
                row[x] = [colour[0], colour[1], colour[2], 1.0];
                glow[x] = shines;
            }
        });
        Some(developed(&view, &seen, &glows, view.scale / SAMPLES as f32 / self.scale))
    }

    /// Its paint decoded at the level its texels come out about as large as the samples.
    fn maps(&self, view: &View) -> [Image; 3] {
        let plain = [textures::PLAIN_ALBEDO, textures::PLAIN_SPECULAR, textures::PLAIN_NORMALS];
        std::array::from_fn(|i| {
            let decoded = self.paint[i].as_deref().and_then(|bytes| {
                let header = dds::Header::parse(bytes).ok()?;
                let texels = (header.width as f32 * header.height as f32).sqrt() * view.texel;
                let level = (texels.max(1.0).log2() - 0.3).max(0.0) as u32;
                let level = level.min(header.levels_held(bytes).max(1) - 1);
                dds::decode(bytes, level).ok().filter(|image| !image.rgba.is_empty() && image.rgba.len() == image.width as usize * image.height as usize)
            });
            decoded.unwrap_or(Image { width: 1, height: 1, rgba: vec![plain[i]] })
        })
    }

    /// How deep the light from the front reaches, as the light sees it: what casts the unit's shadow on itself.
    fn shadow(&self, view: &View) -> Shadow {
        let forward = unit3(view.out(KEY.0));
        let right = unit3(cross(if forward[1].abs() > 0.95 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, forward));
        let up = cross(forward, right);
        let along: Vec<V3> = self.vertices.iter().map(|v| [dot(v.position, right), dot(v.position, up), dot(v.position, forward)]).collect();
        let (low, high) = bounds(self.triangles.iter().flatten().map(|&i| along[i as usize]));
        let scale = (SHADOW as f32 - 4.0) / (high[0] - low[0]).max(high[1] - low[1]).max(1e-6);
        let corners: Vec<Corner> = along.iter().map(|p| Corner { x: (p[0] - low[0]) * scale + 2.0, y: (p[1] - low[1]) * scale + 2.0, near: p[2], w: 1.0 }).collect();
        let depth = depths(&corners, &self.triangles, SHADOW, SHADOW, false);
        Shadow { right, up, forward, low, scale, slack: (high[2] - low[2]).max(1e-6) * 0.012 + 2.0 / scale, depth }
    }

    /// The colour of the sample (`x`, `y`), where the triangle `which` is seen, and what of it glows.
    #[allow(clippy::too_many_arguments)]
    fn colour(&self, view: &View, depth: &[(f32, u32)], shade: &Shadow, maps: &[Image; 3], how: &Sitting, x: usize, y: usize, which: u32) -> (V3, V3) {
        let corners = self.triangles[which as usize].map(|i| i as usize);
        let [a, b, c] = corners.map(|i| view.corners[i]);
        // How much of each corner there is here: across the picture, then as far off as each is.
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        let second = ((px - a.x) * (c.y - a.y) - (c.x - a.x) * (py - a.y)) / area;
        let third = ((b.x - a.x) * (py - a.y) - (px - a.x) * (b.y - a.y)) / area;
        let share = [(1.0 - second - third) * a.w, second * b.w, third * c.w];
        let whole = share[0] + share[1] + share[2];
        let share = share.map(|s| s / whole);
        let mix = |of: fn(&scm::Vertex) -> V3| -> V3 {
            let [a, b, c] = corners.map(|i| of(&self.vertices[i]));
            std::array::from_fn(|k| a[k] * share[0] + b[k] * share[1] + c[k] * share[2])
        };
        let place = mix(|v| v.position);
        let (normal, tangent, binormal) = (mix(|v| v.normal), mix(|v| v.tangent), mix(|v| v.binormal));
        let uv: [f32; 2] = std::array::from_fn(|k| (0..3).map(|i| self.vertices[corners[i]].uv0[k] * share[i]).sum());
        let paint = texel(&maps[0], uv);
        let gloss = texel(&maps[1], uv);
        let bent = texel(&maps[2], uv);
        // (Across in the green, along in the alpha.)
        let (across, along) = (bent[1] * 2.0 - 1.0, bent[3] * 2.0 - 1.0);
        let out = (1.0 - across * across - along * along).max(0.0).sqrt();
        let plain = unit3(view.into(normal));
        let normal = unit3(view.into(std::array::from_fn(|k| across * binormal[k] + along * tangent[k] + out * normal[k])));
        let eye = unit3([-(px - view.columns as f32 / 2.0) / view.scale, (py - view.rows as f32 / 2.0) / view.scale, view.away]);
        let facing = dot(normal, eye).clamp(0.0, 1.0);

        let player = how.player.map(light_of);
        // (The light behind is white at its heart.)
        let light = how.light.map(|c| 0.25 + 0.75 * light_of(c));
        let lustre = self.finish == Finish::Lustre;
        let team = if lustre { paint[3] } else { gloss[3] };
        let (mirror, sheen, shines) = (gloss[0], gloss[1], if self.finish == Finish::Energy { 0.0 } else { gloss[2] });
        let mut base: V3 = std::array::from_fn(|k| light_of((paint[k] * self.gain[k]).min(1.0)));
        if lustre {
            // Black chrome, the player's colour a play of light over it.
            base = base.map(|c| c * 0.32);
        } else {
            base = std::array::from_fn(|k| base[k] + (player[k] * (0.35 + 0.65 * lightness(paint).min(1.0)) - base[k]) * team);
        }
        let rough = (0.62 - 0.30 * sheen - 0.22 * mirror).clamp(0.2, 0.8);
        let bright: V3 = std::array::from_fn(|k| 0.04 + (base[k] * 0.6 + 0.3) * mirror);
        let hidden = hollow(view, depth, x, y);
        let lit = shade.reaches(place);

        let mut colour = [0.0f32; 3];
        let mut falls = |from: V3, strength: V3, open: f32| {
            let from = unit3(from);
            let on = dot(normal, from).max(0.0) * open;
            if on > 0.0 {
                let shine = glint(normal, eye, from, rough);
                for k in 0..3 {
                    colour[k] += strength[k] * on * (base[k] * (1.0 - 0.7 * mirror) + bright[k] * shine);
                }
            }
        };
        falls(KEY.0, KEY.1, lit);
        falls(FILL.0, FILL.1, 1.0);
        for (from, strength) in BACK {
            falls(from, light.map(|c| c * strength), 1.0);
        }
        // What light there is all round: the yard's from above, little from below; and what of all that it mirrors.
        let sky = 0.5 + 0.5 * normal[1];
        let turned: V3 = std::array::from_fn(|k| 2.0 * facing * normal[k] - eye[k]);
        // (By the shape's own turn, not its relief's: every seam in the paint has edges of its own.)
        let aside = 1.0 - dot(plain, eye).clamp(0.0, 1.0);
        let edge = aside.powi(5);
        let rim = aside.powi(3) * (0.5 + 0.5 * normal[1]).max(0.0);
        let around = surroundings(turned, light);
        for k in 0..3 {
            let ambient = [0.062, 0.072, 0.09][k] * sky + 0.012;
            let fresnel = bright[k] + (1.0 - bright[k]) * edge * (0.25 + 0.5 * sheen);
            colour[k] += (ambient * base[k] * 2.2 + around[k] * fresnel * (0.75 + 1.5 * mirror)) * hidden;
            // (The gate's light round it.)
            colour[k] += light[k] * rim * 0.22 * hidden;
        }
        if lustre {
            let play = (1.0 - facing).powf(0.7);
            for k in 0..3 {
                colour[k] += player[k] * team * (0.25 + 1.35 * play) * hidden;
            }
        }
        let shines = std::array::from_fn(|k| light_of(paint[k]) * shines * 2.2);
        for k in 0..3 {
            colour[k] += shines[k];
        }
        (colour.map(shown), shines)
    }
}

/// How a unit is seen.
struct View {
    right: V3,
    up: V3,
    forward: V3,
    /// Its corners in the picture, in samples from the upper left.
    corners: Vec<Corner>,
    columns: usize,
    rows: usize,
    /// Samples to a unit of length where the unit's middle is, and how far off the eye is.
    scale: f32,
    away: f32,
    /// How much of a texture's side a sample crosses.
    texel: f32,
    foot: [f32; 2],
}

/// A corner in a picture: where it is, how near it is (the greater, the nearer) and one over how far off.
#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    near: f32,
    w: f32,
}

impl View {
    fn of(sitter: &Sitter, how: &Sitting) -> Option<View> {
        let (yaw, pitch) = (how.yaw.to_radians(), how.pitch.clamp(-80.0, 80.0).to_radians());
        let forward = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
        let right = unit3(cross([0.0, 1.0, 0.0], forward));
        let up = cross(forward, right);
        let (low, high) = bounds(sitter.triangles.iter().flatten().map(|&i| sitter.vertices[i as usize].position));
        let middle: V3 = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
        let size = dot(sub(high, low), sub(high, low)).sqrt() / 2.0;
        if !size.is_finite() || size <= 0.0 {
            return None;
        }
        let away = size * EYE;
        let project = |p: V3| -> Corner {
            let p = sub(p, middle);
            let (x, y, near) = (dot(p, right), dot(p, up), dot(p, forward));
            let w = 1.0 / (away - near);
            Corner { x: x * away * w, y: -y * away * w, near, w }
        };
        let mut corners: Vec<Corner> = sitter.vertices.iter().map(|v| project(v.position)).collect();
        let (low, high) = bounds(sitter.triangles.iter().flatten().map(|&i| [corners[i as usize].x, corners[i as usize].y, 0.0]));
        let (across, tall) = ((high[0] - low[0]).max(1e-6), (high[1] - low[1]).max(1e-6));
        // As high as asked, or as wide as it may be.
        let room = how.height.max(16) as f32 * SAMPLES as f32;
        let free = room * ROOM;
        let scale = ((room - 2.0 * free) / tall).min((room * how.widest.max(0.1) - 2.0 * free) / across);
        let whole = |across: f32| ((across * scale + 2.0 * free) / SAMPLES as f32 - 0.01).ceil().max(1.0) as usize;
        let (width, height) = (whole(across), whole(tall));
        let (columns, rows) = (width * SAMPLES, height * SAMPLES);
        let (left, top) = ((columns as f32 - across * scale) / 2.0 - low[0] * scale, (rows as f32 - tall * scale) / 2.0 - low[1] * scale);
        for corner in &mut corners {
            (corner.x, corner.y) = (corner.x * scale + left, corner.y * scale + top);
        }
        // (How large the texture is laid on it, over all that faces the eye.)
        let (mut laid, mut seen) = (0.0f64, 0.0f64);
        for triangle in &sitter.triangles {
            let [a, b, c] = triangle.map(|i| corners[i as usize]);
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area < 0.0 {
                let [p, q, r] = triangle.map(|i| sitter.vertices[i as usize].uv0);
                laid += ((q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1])).abs() as f64;
                seen -= area as f64;
            }
        }
        if seen <= 0.0 {
            return None;
        }
        let ground = project([0.0, 0.0, 0.0]);
        let foot = [(ground.x * scale + left) / columns as f32, (ground.y * scale + top) / rows as f32];
        Some(View { right, up, forward, corners, columns, rows, scale, away, texel: (laid / seen).sqrt() as f32, foot })
    }

    /// A direction of the model's as it is seen: to the right, up, towards the eye.
    fn into(&self, d: V3) -> V3 {
        [dot(d, self.right), dot(d, self.up), dot(d, self.forward)]
    }

    /// The model's direction of one as it is seen.
    fn out(&self, d: V3) -> V3 {
        std::array::from_fn(|k| self.right[k] * d[0] + self.up[k] * d[1] + self.forward[k] * d[2])
    }
}

/// No triangle.
const NONE: u32 = u32::MAX;

/// For every sample of a picture `columns` by `rows`, how near the nearest of the `triangles` is and which it is
/// ([`NONE`]: none); those turned away left out where only `faces` are seen. In bands of rows, each on its own.
fn depths(corners: &[Corner], triangles: &[[u32; 3]], columns: usize, rows: usize, faces: bool) -> Vec<(f32, u32)> {
    const BAND: usize = 48;
    let mut out = vec![(f32::NEG_INFINITY, NONE); columns * rows];
    out.par_chunks_mut(columns * BAND).enumerate().for_each(|(band, out)| {
        let (first, tall) = (band * BAND, out.len() / columns);
        for (which, triangle) in triangles.iter().enumerate() {
            let [a, b, c] = triangle.map(|i| corners[i as usize]);
            let (top, foot) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
            if foot < first as f32 || top > (first + tall) as f32 {
                continue;
            }
            // (Its corners run anticlockwise seen from outside: the other way in a picture whose rows go down.)
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area.abs() < 1e-9 || !area.is_finite() || (faces && area > 0.0) {
                continue;
            }
            let from = ((top - 0.5).ceil().max(first as f32) as usize).max(first);
            let to = ((foot - 0.5).floor() + 1.0).clamp(0.0, (first + tall) as f32) as usize;
            let left = (a.x.min(b.x).min(c.x) - 0.5).ceil().max(0.0) as usize;
            let right = ((a.x.max(b.x).max(c.x) - 0.5).floor() + 1.0).clamp(0.0, columns as f32) as usize;
            for y in from..to {
                let py = y as f32 + 0.5 - a.y;
                let row = &mut out[(y - first) * columns..][..columns];
                for (x, held) in row.iter_mut().enumerate().take(right).skip(left) {
                    let px = x as f32 + 0.5 - a.x;
                    let second = (px * (c.y - a.y) - (c.x - a.x) * py) / area;
                    let third = ((b.x - a.x) * py - px * (b.y - a.y)) / area;
                    let first = 1.0 - second - third;
                    if first < 0.0 || second < 0.0 || third < 0.0 {
                        continue;
                    }
                    let near = first * a.near + second * b.near + third * c.near;
                    if near > held.0 {
                        *held = (near, which as u32);
                    }
                }
            }
        }
    });
    out
}

struct Shadow {
    right: V3,
    up: V3,
    forward: V3,
    low: V3,
    scale: f32,
    /// How far behind what the light meets first a place may lie and still be lit.
    slack: f32,
    depth: Vec<(f32, u32)>,
}

impl Shadow {
    /// How much of the light reaches `place` of the model: 0 to 1, soft at a shadow's edge.
    fn reaches(&self, place: V3) -> f32 {
        let (x, y) = ((dot(place, self.right) - self.low[0]) * self.scale + 2.0, (dot(place, self.up) - self.low[1]) * self.scale + 2.0);
        let near = dot(place, self.forward) + self.slack;
        let mut lit = 0;
        for (dx, dy) in [(-1.5, -0.5), (0.5, -1.5), (1.5, 0.5), (-0.5, 1.5), (0.0, 0.0)] {
            let at = |v: f32| v.clamp(0.0, SHADOW as f32 - 1.0) as usize;
            lit += (self.depth[at(y + dy) * SHADOW + at(x + dx)].0 <= near) as u32;
        }
        lit as f32 / 5.0
    }
}

/// How open the sample (`x`, `y`) lies to what is round it: 1, less where what is next to it stands out before it.
fn hollow(view: &View, depth: &[(f32, u32)], x: usize, y: usize) -> f32 {
    const AROUND: usize = 10;
    let near = depth[y * view.columns + x].0;
    let reach = view.rows as f32 * 0.035;
    // (Turned from sample to sample: what they come to together is even.)
    let turn = ((x * 7 + y * 13) % 9) as f32 * 0.698;
    let mut shut = 0.0;
    for i in 0..AROUND {
        let angle = turn + i as f32 * 2.399;
        let far = reach * ((i as f32 + 0.5) / AROUND as f32).sqrt();
        let (sx, sy) = (x as f32 + angle.cos() * far, y as f32 + angle.sin() * far);
        if sx < 0.0 || sy < 0.0 || sx >= view.columns as f32 || sy >= view.rows as f32 {
            continue;
        }
        let there = depth[sy as usize * view.columns + sx as usize];
        if there.1 == NONE {
            continue;
        }
        let before = (there.0 - near) * view.scale / far.max(1.0);
        // (What stands far before it is something else in front, not a wall beside it.)
        shut += (before - 0.15).clamp(0.0, 1.0) * (1.0 - ((there.0 - near) * view.scale / (reach * 3.0)).clamp(0.0, 1.0));
    }
    (1.0 - 1.7 * shut / AROUND as f32).clamp(0.12, 1.0)
}

/// What a mirror would show in the direction `d` (to the right, up, towards the eye): the gate's `light` behind, a
/// yard's lamps above, the dark ground.
fn surroundings(d: V3, light: V3) -> V3 {
    let up = d[1];
    let sky = (up * 1.6 + 0.2).clamp(0.0, 1.0);
    let lamps = (1.0 - ((up - 0.62) * 5.0).abs()).max(0.0) * (0.5 + 0.5 * (d[0] * 6.0).sin()).max(0.0);
    let behind = (-d[2] * 1.25 - 0.05).clamp(0.0, 1.0);
    let ground = (-up * 2.0).clamp(0.0, 1.0);
    std::array::from_fn(|k| {
        let sky = [0.22, 0.27, 0.34][k] * sky + [0.95, 0.92, 0.82][k] * lamps * 0.8;
        (sky + light[k] * behind * 1.1) * (1.0 - 0.75 * ground) + 0.012
    })
}

/// How much brighter than its plain colour a surface is where it glances the light from `from` to the eye.
fn glint(normal: V3, eye: V3, from: V3, rough: f32) -> f32 {
    let half = unit3(std::array::from_fn(|k| eye[k] + from[k]));
    let a = rough * rough;
    let n = dot(normal, half).clamp(0.0, 1.0);
    let d = n * n * (a * a - 1.0) + 1.0;
    (a * a / (d * d) * 0.32).min(30.0)
}

/// The samples made the portrait's texels, what glows on it round it.
fn developed(view: &View, seen: &[[f32; 4]], glows: &[V3], cell: f32) -> Portrait {
    let (width, height) = (view.columns / SAMPLES, view.rows / SAMPLES);
    let mut texels = vec![[0.0f32; 4]; width * height];
    let mut glow = vec![[0.0f32; 3]; width * height];
    texels.par_chunks_mut(width).zip(glow.par_chunks_mut(width)).enumerate().for_each(|(y, (row, light))| {
        for x in 0..width {
            for j in 0..SAMPLES {
                let at = (y * SAMPLES + j) * view.columns + x * SAMPLES;
                for (s, g) in seen[at..at + SAMPLES].iter().zip(&glows[at..at + SAMPLES]) {
                    for k in 0..4 {
                        row[x][k] += s[k];
                    }
                    for k in 0..3 {
                        light[x][k] += g[k];
                    }
                }
            }
            let share = 1.0 / (SAMPLES * SAMPLES) as f32;
            row[x] = row[x].map(|v| v * share);
            light[x] = light[x].map(|v| v * share);
        }
    });
    if glow.iter().any(|g| g[0] + g[1] + g[2] > 0.0) {
        for reach in [height / 90, height / 34] {
            glow = spread(&glow, width, height, reach.max(1));
            for (t, g) in texels.iter_mut().zip(&glow) {
                for k in 0..3 {
                    t[k] += shown(g[k] * 0.55) * (1.0 - t[k].min(1.0));
                }
            }
        }
    }
    let pixels = texels.iter().map(|&[r, g, b, a]| {
        // (Its colour as a screen has it, then multiplied by how much of the texel it covers.)
        let solid = a.max(1e-4);
        let of = |c: f32| if a > 0.0 { screen(c / solid) * a } else { screen(c) };
        [of(r), of(g), of(b), a].map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8)
    });
    Portrait { width, height, pixels: pixels.collect(), foot: view.foot, cell }
}

/// A picture of light spread `reach` texels round, evenly, twice (each way in turn).
fn spread(light: &[V3], width: usize, height: usize, reach: usize) -> Vec<V3> {
    let along = |from: &[V3], length: usize, step: usize, first: usize, out: &mut dyn FnMut(usize, V3)| {
        let mut sum = [0.0f32; 3];
        let get = |i: i64| -> V3 { if i < 0 || i >= length as i64 { [0.0; 3] } else { from[first + i as usize * step] } };
        for i in -(reach as i64)..=(reach as i64) {
            sum = std::array::from_fn(|k| sum[k] + get(i)[k]);
        }
        for i in 0..length as i64 {
            out(i as usize, sum.map(|s| s.max(0.0) / (2 * reach + 1) as f32));
            sum = std::array::from_fn(|k| sum[k] + get(i + reach as i64 + 1)[k] - get(i - reach as i64)[k]);
        }
    };
    let mut held = light.to_vec();
    for _ in 0..2 {
        let mut across = vec![[0.0f32; 3]; held.len()];
        for y in 0..height {
            along(&held, width, 1, y * width, &mut |x, v| across[y * width + x] = v);
        }
        for x in 0..width {
            along(&across, height, width, x, &mut |y, v| held[y * width + x] = v);
        }
    }
    held
}

/// The texel of `image` at `uv`, blended with those beside it: 0 to 1.
fn texel(image: &Image, uv: [f32; 2]) -> [f32; 4] {
    let (w, h) = (image.width as usize, image.height as usize);
    let at = |v: f32, side: usize| {
        let v = v - v.floor();
        let v = (if v.is_finite() { v } else { 0.0 }) * side as f32 - 0.5;
        let first = v.floor();
        (((first as i64).rem_euclid(side as i64)) as usize, v - first)
    };
    let ((x, fx), (y, fy)) = (at(uv[0], w), at(uv[1], h));
    let (x1, y1) = ((x + 1) % w, (y + 1) % h);
    let t = |x: usize, y: usize| image.rgba[y * w + x];
    let (a, b, c, d) = (t(x, y), t(x1, y), t(x, y1), t(x1, y1));
    std::array::from_fn(|k| {
        let top = a[k] as f32 + (b[k] as f32 - a[k] as f32) * fx;
        let foot = c[k] as f32 + (d[k] as f32 - c[k] as f32) * fx;
        (top + (foot - top) * fy) / 255.0
    })
}

fn lightness(c: [f32; 4]) -> f32 {
    0.35 * c[0] + 0.5 * c[1] + 0.15 * c[2] + 0.35
}

/// A colour's channel (sRGB, 0 to 1) in light's own measure, and one of that as a screen has it.
fn light_of(c: f32) -> f32 {
    c * (c * (c * 0.305_306 + 0.682_171) + 0.012_523)
}

fn screen(c: f32) -> f32 {
    if c <= 0.003_130_8 { c.max(0.0) * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// Light of any strength brought within what a screen shows, as film takes it: the dark deep, the bright ever less so.
fn shown(c: f32) -> f32 {
    let c = c.max(0.0) * 0.6;
    (c * (2.44 * c + 0.05) / (c * (2.43 * c + 0.59) + 0.14)).min(1.0)
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|k| a[k] - b[k])
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit3(v: V3) -> V3 {
    let length = dot(v, v).sqrt();
    if length > 1e-12 { v.map(|c| c / length) } else { [0.0, 0.0, 1.0] }
}

fn bounds(points: impl Iterator<Item = V3>) -> (V3, V3) {
    points.fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(low, high), p| (std::array::from_fn(|k| low[k].min(p[k])), std::array::from_fn(|k| high[k].max(p[k]))))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: [u8; 4] = [110, 110, 110, 255];
    /// Dull paint that takes no player's colour, all of it the player's, and paint that glows.
    const DULL: [u8; 4] = [0, 64, 0, 0];
    const TEAM: [u8; 4] = [0, 64, 0, 255];
    const GLOWS: [u8; 4] = [0, 64, 255, 0];
    const HOW: Sitting = Sitting { height: 96, widest: 1.5, yaw: 28.0, pitch: 6.0, light: [0.3, 0.6, 1.0], player: [0.1, 0.3, 0.9] };

    /// A block `size` across, high and long, standing on the ground, each of its sides with corners of its own.
    fn block(size: V3) -> scm::Mesh {
        const X: V3 = [1.0, 0.0, 0.0];
        const Y: V3 = [0.0, 1.0, 0.0];
        const Z: V3 = [0.0, 0.0, 1.0];
        let half = size.map(|s| s / 2.0);
        let mut mesh = scm::Mesh { bones: Vec::new(), vertices: Vec::new(), triangles: Vec::new(), info: String::new() };
        for (u, v) in [(Y, Z), (Z, Y), (Z, X), (X, Z), (X, Y), (Y, X)] {
            let out = cross(u, v);
            let first = mesh.vertices.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let place = std::array::from_fn(|k| (out[k] + su * u[k] + sv * v[k]) * half[k] + if k == 1 { half[1] } else { 0.0 });
                let uv = [(su + 1.0) / 2.0, (sv + 1.0) / 2.0];
                mesh.vertices.push(scm::Vertex { position: place, normal: out, tangent: u.map(|c| -c), binormal: v.map(|c| -c), uv0: uv, uv1: uv, bone: 0 });
            }
            mesh.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        }
        mesh
    }

    /// A paint texture of one colour all over (red, green, blue, alpha).
    fn solid([r, g, b, a]: [u8; 4]) -> Option<Vec<u8>> {
        let mut file = dds::header(4, 4, 1, None);
        file.extend(std::iter::repeat_n([b, g, r, a], 16).flatten());
        Some(file)
    }

    fn sitter(size: V3, specular: [u8; 4]) -> Sitter {
        Sitter::new(block(size), [solid(GREY), solid(specular), None], "Unit", 1.0).unwrap()
    }

    /// How much redder than blue a portrait is, over all that is whole of it.
    fn warmth(portrait: &Portrait) -> i64 {
        portrait.pixels.iter().filter(|p| p[3] == 255).map(|p| p[0] as i64 - p[2] as i64).sum()
    }

    /// A portrait is as high as asked, or as wide as it may be; its unit stands in it where it says, and is as large in
    /// it as it is in the game.
    #[test]
    fn a_portrait_is_as_high_as_asked_or_as_wide_as_it_may_be() {
        let ahead = Sitting { yaw: 0.0, ..HOW };
        let tall = sitter([1.0, 3.0, 1.0], DULL).sit(&ahead).unwrap();
        assert_eq!((tall.height, tall.pixels.len()), (96, tall.width * tall.height));
        assert!((30..60).contains(&tall.width), "{}", tall.width);
        assert!((tall.foot[0] - 0.5).abs() < 0.01 && (0.85..1.0).contains(&tall.foot[1]), "{:?}", tall.foot);
        let wide = sitter([9.0, 1.0, 1.0], DULL).sit(&ahead).unwrap();
        assert!(wide.width.abs_diff(144) <= 1 && wide.height < 60, "{}x{}", wide.width, wide.height);
        // (Three cells high, less what is kept free round it.)
        assert!((tall.cell * 3.0 - 96.0 * (1.0 - 2.0 * ROOM)).abs() < 6.0, "{}", tall.cell);
        let twice = Sitter::new(block([1.0, 3.0, 1.0]), [None, None, None], "Unit", 2.0).unwrap().sit(&ahead).unwrap();
        assert!((twice.cell * 2.0 - tall.cell).abs() < 1e-3, "{} and {}", twice.cell, tall.cell);
        // (A length of nothing is one of the game's.)
        let none = Sitter::new(block([1.0, 3.0, 1.0]), [None, None, None], "Unit", 0.0).unwrap().sit(&ahead).unwrap();
        assert!((none.cell - tall.cell).abs() < 1e-3);
    }

    /// Round it the ground is clear: what glows on it alone reaches there, as light that covers nothing.
    #[test]
    fn round_a_unit_there_is_nothing_but_the_light_of_what_glows_on_it() {
        let covered = |portrait: &Portrait| portrait.pixels.iter().map(|p| p[3]).collect::<Vec<u8>>();
        let dull = sitter([1.0, 2.0, 1.0], DULL).sit(&HOW).unwrap();
        assert!(dull.pixels.iter().all(|p| p[3] > 0 || *p == [0; 4]), "nothing on the ground round it");
        assert_eq!((dull.pixels[0], dull.pixels[dull.width - 1], dull.pixels[dull.pixels.len() - 1]), ([0; 4], [0; 4], [0; 4]));
        assert_eq!(dull.pixels[dull.width * (dull.height / 2) + dull.width / 2][3], 255, "whole at its middle");
        // (Multiplied by how much of a texel it covers: no colour is more than that.)
        assert!(dull.pixels.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])));
        let glowing = sitter([1.0, 2.0, 1.0], GLOWS).sit(&HOW).unwrap();
        assert!(glowing.pixels.iter().any(|p| p[3] == 0 && p[..3] != [0; 3]), "its light round it");
        assert_eq!(covered(&glowing), covered(&dull), "which covers nothing");
    }

    /// The gate's light is on it from behind, and the player's colour where its paint takes that alone; the same unit sits
    /// the same twice, on every core.
    #[test]
    fn a_unit_takes_the_light_behind_it_and_the_players_colour_where_its_paint_does() {
        let (red, blue) = ([1.0, 0.15, 0.1], [0.1, 0.15, 1.0]);
        let plain = sitter([1.0, 2.0, 1.5], DULL);
        let [warm, cold] = [red, blue].map(|light| plain.sit(&Sitting { light, ..HOW }).unwrap());
        assert!(warmth(&warm) > warmth(&cold) + 2_000, "{} and {}", warmth(&warm), warmth(&cold));
        let [first, second] = [red, blue].map(|player| plain.sit(&Sitting { player, ..HOW }).unwrap());
        assert_eq!(first, second, "no player's colour on paint that takes none");
        let team = sitter([1.0, 2.0, 1.5], TEAM);
        let [reds, blues] = [red, blue].map(|player| team.sit(&Sitting { player, ..HOW }).unwrap());
        assert!(warmth(&reds) > warmth(&blues) + 20_000, "{} and {}", warmth(&reds), warmth(&blues));
        // The Seraphim's is in their paint's own alpha, and a play of light over black.
        let lustre = Sitter::new(block([1.0, 2.0, 1.5]), [solid(GREY), solid(DULL), None], "Seraphim", 1.0).unwrap();
        let [reds, blues] = [red, blue].map(|player| lustre.sit(&Sitting { player, ..HOW }).unwrap());
        assert!(warmth(&reds) > warmth(&blues) + 2_000, "{} and {}", warmth(&reds), warmth(&blues));
    }

    /// The gate's light comes from behind: it falls on the side that is turned from the eye, hardly on the front.
    #[test]
    fn the_light_behind_a_unit_falls_on_what_is_turned_to_it() {
        let plain = sitter([1.0, 2.0, 1.5], DULL);
        let [warm, cold] = [[1.0, 0.15, 0.1], [0.1, 0.15, 1.0]].map(|light| plain.sit(&Sitting { light, ..HOW }).unwrap());
        // (Its front takes the left half of the portrait, the side the right.)
        let warmer = |across: f32| {
            let [warm, cold] = [&warm, &cold].map(|portrait| {
                let p = portrait.pixels[portrait.width * (portrait.height / 2) + (portrait.width as f32 * across) as usize];
                assert_eq!(p[3], 255);
                p[0] as i32 - p[2] as i32
            });
            warm - cold
        };
        // (What it mirrors of that light and has of it all round comes to 23.)
        let (front, side) = (warmer(0.28), warmer(0.78));
        assert!(front < 10 && side > 60, "the front {front}, the side {side}");
    }

    /// What is turned away from the eye is not seen: an open box shows none of its insides.
    #[test]
    fn nothing_is_seen_of_what_is_turned_away() {
        let covered = |mesh: scm::Mesh| Sitter::new(mesh, [None, None, None], "Unit", 1.0).unwrap().sit(&HOW).unwrap().pixels.iter().filter(|p| p[3] == 255).count();
        let (whole, mut open) = (block([1.0, 2.0, 1.5]), block([1.0, 2.0, 1.5]));
        open.triangles.retain(|t| whole.vertices[t[0] as usize].normal[2] != 1.0);
        assert_eq!(open.triangles.len(), 10, "without its front");
        let (whole, open) = (covered(whole), covered(open));
        assert!(open > whole / 4 && open < whole * 6 / 10, "{open} of {whole}");
    }

    /// A unit's own front throws its shadow on what lies behind it, out of the light.
    #[test]
    fn a_unit_throws_its_shadow_on_itself() {
        let light = |portrait: &Portrait| portrait.pixels.iter().filter(|p| p[3] == 255).map(|p| p[..3].iter().map(|c| *c as u64).sum::<u64>()).sum::<u64>() / portrait.pixels.iter().filter(|p| p[3] == 255).count() as u64;
        // (A slab on the ground, and over it, held clear of it, a smaller one that hides none of it from this high up.)
        let mut mesh = block([4.0, 0.2, 4.0]);
        let alone = Sitter::new(mesh.clone(), [solid(GREY), solid(DULL), None], "Unit", 1.0).unwrap().shadow_share();
        let (roof, first) = (block([3.0, 0.2, 3.0]), mesh.vertices.len() as u32);
        mesh.vertices.extend(roof.vertices.iter().map(|v| scm::Vertex { position: [v.position[0], v.position[1] + 1.5, v.position[2]], ..*v }));
        mesh.triangles.extend(roof.triangles.iter().map(|t| t.map(|i| i + first)));
        let under = Sitter::new(mesh, [solid(GREY), solid(DULL), None], "Unit", 1.0).unwrap();
        assert!(alone > 0.95 && under.shadow_share() < 0.7, "{alone} and {}", under.shadow_share());
        assert!(light(&under.sit(&HOW).unwrap()) > 0);
    }

    impl Sitter {
        /// How much of the light from the front reaches the top of the slab at its foot, on the average.
        fn shadow_share(&self) -> f32 {
            let view = View::of(self, &HOW).unwrap();
            let shade = self.shadow(&view);
            let places: Vec<V3> = (0..400).map(|i| [((i % 20) as f32 + 0.5) * 0.18 - 1.8, 0.2, ((i / 20) as f32 + 0.5) * 0.18 - 1.8]).collect();
            places.iter().map(|&place| shade.reaches(place)).sum::<f32>() / places.len() as f32
        }
    }

    /// Nothing to draw, or nothing of it to be seen: no portrait.
    #[test]
    fn of_nothing_there_is_no_portrait() {
        let mut nothing = block([1.0, 1.0, 1.0]);
        nothing.triangles.clear();
        assert!(Sitter::new(nothing, [None, None, None], "Unit", 1.0).is_err());
        // (Its far side alone, turned away.)
        let mut away = block([1.0, 1.0, 1.0]);
        away.triangles.drain(..10);
        let away = Sitter::new(away, [None, None, None], "Unit", 1.0).unwrap();
        assert!(away.sit(&Sitting { yaw: 0.0, pitch: 0.0, ..HOW }).is_none());
        assert!(away.sit(&Sitting { yaw: 180.0, pitch: 0.0, ..HOW }).is_some(), "seen from behind it");
        // (All of it at one place.)
        assert!(Sitter::new(block([0.0; 3]), [None, None, None], "Unit", 1.0).unwrap().sit(&HOW).is_none());
    }

    /// A unit is read from the copy by its id, however that is written: its mesh and its paint, each as its blueprint
    /// names it; one the copy does not have is none, and paint that does not read is plain.
    #[test]
    fn a_unit_is_read_from_the_copy_by_its_id() {
        let dir = crate::tests::Temp::new("portrait");
        let blueprint = |id: &str| format!("UnitBlueprint {{ BlueprintId = '{id}', General = {{ FactionName = 'UEF' }}, Categories = {{ 'MOBILE' }}, Display = {{ UniformScale = 0.05, Mesh = {{ LODs = {{ {{ ShaderName = 'Unit' }} }} }} }} }}");
        let (tank, bare) = (blueprint("uel0201"), blueprint("uel0202"));
        let mesh = scm::tests::tank();
        let paint = solid([200, 40, 30, 255]).unwrap();
        std::fs::write(dir.0.join("units.scd"), crate::scd::tests::zip(&[
            ("units/UEL0201/UEL0201_unit.bp", tank.as_bytes(), false),
            ("units/UEL0201/UEL0201_lod0.scm", &mesh, false),
            ("units/UEL0201/UEL0201_Albedo.dds", &paint, false),
            ("units/UEL0201/UEL0201_SpecTeam.dds", b"no picture", false),
            ("units/UEL0202/UEL0202_unit.bp", bare.as_bytes(), false),
        ])).unwrap();
        let files = Files::of(Vec::new(), vec![crate::scd::Scd::open(&dir.0.join("units.scd")).unwrap()]);
        let sitter = Sitter::read(&files, "UEL0201").unwrap().expect("the tank");
        assert_eq!((sitter.triangles.len(), sitter.scale, sitter.finish), (2, 0.05, Finish::Paint));
        assert!(sitter.paint[0].is_some() && sitter.paint[2].is_none());
        // (Two bare sides: seen from under it and behind, where both face the eye.)
        let portrait = sitter.sit(&Sitting { pitch: -30.0, yaw: 150.0, ..HOW }).unwrap();
        assert!(warmth(&portrait) > 0, "in its own red paint: {}", warmth(&portrait));
        assert!(Sitter::read(&files, "uel0202").unwrap().is_none(), "a unit without its mesh");
        assert!(Sitter::read(&files, "UEL9999").unwrap().is_none(), "no such unit");
    }

    /// Pictures of units of the installed copy, to look at (on this computer only: the game's art): `TA_PORTRAIT_OUT=<dir>
    /// [TA_PORTRAIT_UNITS=UEL0001,URL0402] [TA_PORTRAIT_HEIGHT=480] [TA_PORTRAIT_VIEW=yaw,pitch]`.
    #[test]
    #[ignore = "writes pictures of the installed copy's units"]
    fn portraits_of_the_installed_copy() {
        let Some(out) = std::env::var_os("TA_PORTRAIT_OUT") else { return };
        let Some(install) = crate::install::discover().into_iter().next() else { return };
        let files = Files::own(&install).unwrap();
        let var = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.to_string());
        let units = var("TA_PORTRAIT_UNITS", "UEL0001,URL0001,UAL0001,XSL0001");
        let view = var("TA_PORTRAIT_VIEW", "28,6");
        let (yaw, pitch) = view.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
        let height = var("TA_PORTRAIT_HEIGHT", "480").parse().unwrap();
        std::fs::create_dir_all(&out).unwrap();
        for id in units.split(',') {
            let (light, player) = match id.as_bytes()[1].to_ascii_uppercase() {
                b'E' => ([0.35, 0.72, 1.0], [0.16, 0.36, 0.80]),
                b'R' => ([1.0, 0.30, 0.16], [0.70, 0.08, 0.05]),
                b'A' => ([0.55, 1.0, 0.30], [0.12, 0.55, 0.20]),
                _ => ([1.0, 0.86, 0.48], [0.86, 0.66, 0.14]),
            };
            let started = std::time::Instant::now();
            let Some(sitter) = Sitter::read(&files, id).unwrap() else { println!("{id}: no such unit"); continue };
            let read = started.elapsed();
            let portrait = sitter.sit(&Sitting { height, widest: 1.5, yaw, pitch, light, player }).unwrap();
            println!("{id}: {} triangles, {}x{}, read in {read:.0?}, drawn in {:.0?}, stands at {:?}, {:.1} texels a cell", sitter.triangles.len(), portrait.width, portrait.height, started.elapsed() - read, portrait.foot, portrait.cell);
            let mut file = Vec::new();
            for p in &portrait.pixels {
                file.extend_from_slice(p);
            }
            std::fs::write(std::path::Path::new(&out).join(format!("{id}_{}x{}.rgba", portrait.width, portrait.height)), file).unwrap();
        }
    }
}
