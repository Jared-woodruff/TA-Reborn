//! A deposit's lode grown from its assay: the picture its bed is drawn from, and the mass of
//! native metal that lies in it.
//!
//! Galena, silver grey with a breath of lavender, breaks along its crystal's planes into blocks and
//! steps at right angles. So does this metal: it is a few grains grown against each other, each cleft
//! its own two ways into blocks that fit together without a gap, every block of a height of its own
//! and all of a grain's tops tilted alike, so that whole grains flash as the eye or the sun goes
//! round them. The blocks are large and high in the heart of the metal, small and low at its edge,
//! and broken off along it; each is as light or as dark as TA painted the metal there.

use glam::{Vec2, vec2};

use super::assay::{Assay, SPREAD};
use super::{SIDE, Vertex};

/// What lies on the ground where a kind of deposit is.
#[derive(Clone, Default)]
pub struct Lode {
    /// Its bed's picture: two of [`SIDE`] texels square, RGBA, a row after the other. The first
    /// is the stain's colour (its root) and how far within the painting's outline it is; the second how
    /// far within the metal's outline, the metal's light and shade there, and how unlike the painting's
    /// rim the stain is (each a byte: a half on the outline, [`SPREAD`] world units either way; light
    /// and shade a half where it is the mean).
    pub bed: Vec<u8>,
    /// World units the picture is across, and its first corner from the deposit's place.
    pub span: f32,
    pub corner: [f32; 2],
    /// The least rectangle round all that is painted, from the deposit's place.
    pub bounds: [f32; 4],
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Numbers that are the same for the same seed.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let word = ((self.0 >> ((self.0 >> 28) + 4)) ^ self.0).wrapping_mul(277_803_737);
        ((word >> 22) ^ word) as f32 / u32::MAX as f32
    }

    fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }
}

/// `of` (told for the middles of the assay's texels) at a place from the deposit's.
fn at<const N: usize>(a: &Assay, p: Vec2, of: impl Fn(usize) -> [f32; N]) -> [f32; N] {
    let place = |v: f32, most: usize| (v - 0.5).clamp(0.0, most as f32 - 1.0);
    let (x, y) = (place(p.x + a.origin[0], a.width), place(p.y + a.origin[1], a.height));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(a.width - 1), (y0 + 1).min(a.height - 1));
    let (tx, ty) = (x.fract(), y.fract());
    let [p00, p10, p01, p11] = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| of(y * a.width + x));
    std::array::from_fn(|k| (p00[k] * (1.0 - tx) + p10[k] * tx) * (1.0 - ty) + (p01[k] * (1.0 - tx) + p11[k] * tx) * ty)
}

/// How light a texel of the metal is painted over its mean.
fn light(a: &Assay, i: usize) -> f32 {
    let c = a.glitter[i];
    0.3 * c[0] + 0.55 * c[1] + 0.15 * c[2]
}

/// A convex outline on the ground, its corners in turn from x towards z.
type Outline = Vec<Vec2>;

/// The part of `outline` on the side of the line through `on` that `away` points away from.
fn cut(outline: &[Vec2], on: Vec2, away: Vec2) -> Outline {
    let mut left = Vec::with_capacity(outline.len() + 1);
    for (k, &p) in outline.iter().enumerate() {
        let q = outline[(k + 1) % outline.len()];
        let (a, b) = ((p - on).dot(away), (q - on).dot(away));
        if a <= 0.0 { left.push(p); }
        if (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0) { left.push(p + (q - p) * (a / (a - b))); }
    }
    left
}

/// The middle of an outline and its area (none of it: no middle).
fn middle(outline: &[Vec2]) -> Option<(Vec2, f32)> {
    let (mut sum, mut area) = (Vec2::ZERO, 0.0);
    for k in 1..outline.len().max(2) - 1 {
        let (a, b, c) = (outline[0], outline[k], outline[k + 1]);
        let twice = (b - a).perp_dot(c - a);
        sum += (a + b + c) / 3.0 * twice;
        area += twice;
    }
    (area > 1e-4).then(|| (sum / area, area / 2.0))
}

/// Metal grown one way: how it lies and is cleft.
#[derive(Clone, Copy)]
struct Grain {
    seed: Vec2,
    /// The first of the two ways it is cleft (the other at a right angle), as an angle.
    turned: f32,
    /// How its blocks' tops rise along x and z.
    slope: Vec2,
    hue: f32,
}

/// What stands between the clefts round it.
struct Block {
    outline: Outline,
    at: Vec2,
    reach: f32,
    /// How high its top is over its middle, and how that rises along x and z.
    high: f32,
    slope: Vec2,
    grain: Grain,
    light: f32,
    own: f32,
}

impl Block {
    fn top(&self, p: Vec2) -> f32 {
        self.high + self.slope.dot(p - self.at)
    }

    fn holds(&self, p: Vec2) -> bool {
        p.distance_squared(self.at) <= self.reach * self.reach
            && (0..self.outline.len()).all(|k| (self.outline[(k + 1) % self.outline.len()] - self.outline[k]).perp_dot(p - self.outline[k]) >= -1e-4)
    }
}

/// How high the metal stands `within` its outline, before a block's own chance, and how steeply it rises there: a
/// mound whose shoulder falls to the ground.
fn stands(within: f32) -> (f32, f32) {
    let left = (-within.max(0.0) / 2.6).exp();
    (0.3 + 3.1 * (1.0 - left), 3.1 / 2.6 * left)
}

/// The metal's blocks.
fn cleft(a: &Assay, dice: &mut Dice) -> Vec<Block> {
    let origin = Vec2::from(a.origin);
    let place = |i: usize| vec2((i % a.width) as f32 + 0.5, (i / a.width) as f32 + 0.5) - origin;
    let texels: Vec<usize> = (0..a.metal.len()).filter(|&i| a.metal[i] > 0.0).collect();
    if texels.is_empty() { return Vec::new(); }
    let (low, high) = texels.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), &i| (l.min(place(i)), h.max(place(i))));
    let (low, high) = (low - 1.6, high + 1.6);
    // (A great lode's blocks are larger, not many times as many.)
    let size = (a.area / 1300.0).sqrt().clamp(0.85, 1.6);

    let mut grains: Vec<Grain> = Vec::new();
    let wanted = (a.area / (75.0 * size * size)).clamp(2.0, 16.0) as usize;
    let apart = (a.area / wanted as f32).sqrt() * 0.7;
    for tried in 0..wanted * 30 {
        if grains.len() == wanted { break; }
        let seed = place(texels[((dice.roll() * texels.len() as f32) as usize).min(texels.len() - 1)]);
        // (Fewer than wanted where there is no more room between them.)
        if tried > 0 && grains.iter().any(|g| g.seed.distance(seed) < apart) { continue; }
        let slope = Vec2::from_angle(dice.within(0.0, std::f32::consts::TAU)) * dice.within(0.06, 0.42);
        grains.push(Grain { seed, turned: dice.roll() * std::f32::consts::FRAC_PI_2, slope, hue: dice.roll() });
    }

    let mut blocks = Vec::new();
    for g in &grains {
        let mut outline = vec![low, vec2(high.x, low.y), high, vec2(low.x, high.y)];
        for other in grains.iter().filter(|other| other.seed != g.seed) { outline = cut(&outline, (g.seed + other.seed) / 2.0, other.seed - g.seed); }
        // Cleft in two, and what is left of it again, until every piece is as small as it should be.
        let mut open = vec![outline];
        while let Some(outline) = open.pop() {
            let Some((at_, area)) = middle(&outline) else { continue };
            let reach = outline.iter().map(|p| p.distance(at_)).fold(0.0, f32::max);
            let within = at(a, at_, |i| [a.metal[i]])[0];
            // (All of it off the metal.)
            if within < -reach { continue; }
            let ways = [Vec2::from_angle(g.turned), Vec2::from_angle(g.turned).perp()];
            let across = ways.map(|w| {
                let (l, h) = outline.iter().map(|p| p.dot(w)).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
                (l, h)
            });
            let longest = usize::from(across[1].1 - across[1].0 > across[0].1 - across[0].0);
            let long = across[longest].1 - across[longest].0;
            // (Where the metal ends, small enough to be broken off along its outline.)
            let most = if within < reach { 2.6 } else { (2.0 + 0.5 * within).min(5.6) * dice.within(0.7, 1.3) } * size.max(1.0);
            if long > most {
                let share = dice.within(0.34, 0.66);
                // (Mostly along its ways; now and then it broke askew.)
                let askew = if dice.roll() < 0.35 { 0.5 } else { 0.08 };
                let way = (ways[longest] + ways[1 - longest] * dice.within(-askew, askew)).normalize();
                let on = at_ + way * (across[longest].0 + long * share - at_.dot(ways[longest]));
                open.push(cut(&outline, on, way));
                open.push(cut(&outline, on, -way));
                continue;
            }
            let to = |d: Vec2| at(a, at_ + d, |i| [a.metal[i]])[0];
            let inward = vec2(to(vec2(1.0, 0.0)) - to(vec2(-1.0, 0.0)), to(vec2(0.0, 1.0)) - to(vec2(0.0, -1.0))) / 2.0;
            // Broken off where the outline crosses it.
            let (mut outline, mut at_, mut reach, mut area) = (outline, at_, reach, area);
            if within < reach && inward.length() > 0.25 {
                let way = inward.normalize();
                outline = cut(&outline, at_ - way * within / inward.length().max(0.6), -way);
                let Some((middle, left)) = middle(&outline) else { continue };
                (at_, area) = (middle, left);
                reach = outline.iter().map(|p| p.distance(at_)).fold(0.0, f32::max);
            } else if within < 0.0 {
                continue;
            }
            if area < 0.15 { continue; }
            // At the edge all much alike, in the heart each of a height of its own; its top falls off towards the metal's
            // edge, and never to the ground.
            let within = at(a, at_, |i| [a.metal[i]])[0].max(0.0);
            let heart = (within / 4.0).min(1.0);
            let (stands, rises) = stands(within);
            let mut high = stands * size * (1.0 + dice.within(-0.36, 0.26) * (0.3 + 0.7 * heart));
            if dice.roll() < 0.12 * heart { high *= dice.within(1.15, 1.4); }
            let own = 0.08 + 0.1 * heart;
            let slope = g.slope * (0.4 + 0.6 * heart) + inward * rises * 0.8 * size + vec2(dice.within(-own, own), dice.within(-own, own));
            let slope = slope * (0.85 * high / (slope.length() * reach).max(1e-3)).min(1.0);
            let own = dice.roll();
            blocks.push(Block { light: at(a, at_, |i| [light(a, i)])[0], outline, at: at_, reach, high, slope, grain: *g, own });
        }
    }
    // Splinters of it in the stain round it, the farther out the fewer.
    let mut strewn = (a.area / 110.0).clamp(2.0, 14.0) as usize;
    for _ in 0..strewn * 12 {
        if strewn == 0 { break; }
        let at_ = vec2(dice.within(low.x - 5.0, high.x + 5.0), dice.within(low.y - 5.0, high.y + 5.0));
        let within = at(a, at_, |i| [a.metal[i]])[0];
        if !(-6.5..-1.3).contains(&within) || dice.roll() > 1.0 + within * 0.14 || at(a, at_, |i| [a.painted[i]])[0] < 1.5 { continue; }
        let (turned, half) = (dice.roll() * std::f32::consts::FRAC_PI_2, vec2(dice.within(0.4, 1.0), dice.within(0.3, 0.65)));
        let (x, z) = (Vec2::from_angle(turned) * half.x, Vec2::from_angle(turned).perp() * half.y);
        let mut outline = vec![at_ - x - z, at_ + x - z, at_ + x + z, at_ - x + z];
        // (Broken off at a corner.)
        let away = Vec2::from_angle(dice.within(0.0, std::f32::consts::TAU));
        outline = cut(&outline, at_ + away * half.y * dice.within(0.3, 0.9), away);
        let Some((at_, _)) = middle(&outline) else { continue };
        let slope = Vec2::from_angle(dice.within(0.0, std::f32::consts::TAU)) * dice.within(0.1, 0.45);
        let grain = Grain { seed: at_, turned, slope, hue: dice.roll() };
        blocks.push(Block { reach: half.length() + 0.1, outline, at: at_, high: dice.within(0.25, 0.6), slope, grain, light: dice.within(0.6, 1.0), own: dice.roll() });
        strewn -= 1;
    }
    blocks
}

/// The faces of `blocks[k]` that are seen: its top, and its sides where what is across them is lower.
fn faces(blocks: &[Block], k: usize, vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>) {
    /// The longest a side is before it is told in parts (each has one neighbour).
    const PART: f32 = 2.4;
    let b = &blocks[k];
    let snorm = |v: [f32; 4]| v.map(|v| (v.clamp(-1.0, 1.0) * 127.0).round() as i8);
    let unorm = |v: [f32; 4]| v.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    let look = unorm([b.light * 0.5, b.grain.hue, b.grain.turned / std::f32::consts::FRAC_PI_2, b.own]);
    let up = glam::vec3(-b.slope.x, 1.0, -b.slope.y).normalize();
    // Its sides in parts, each with what is across it; and how open its top lies: the less, the higher that is.
    let mut parts = Vec::new();
    let (mut round, mut over) = (0.0, 0.0);
    for (k, &from) in b.outline.iter().enumerate() {
        let to = b.outline[(k + 1) % b.outline.len()];
        let long = from.distance(to);
        if long < 1e-3 { continue; }
        let along = (to - from) / long;
        let out = vec2(along.y, -along.x);
        let many = (long / PART).ceil() as usize;
        for part in 0..many {
            let [p, q] = [part, part + 1].map(|n| from + along * long * n as f32 / many as f32);
            let across = (p + q) / 2.0 + out * 0.07;
            let there = blocks.iter().find(|other| other.holds(across)).map(|other| other.top(across));
            let step = b.top((p + q) / 2.0) - there.unwrap_or(-0.3);
            round += p.distance(q);
            over += p.distance(q) * (-step).clamp(0.0, 2.0);
            parts.push((p, q, out, there, step));
        }
    }
    let open = 1.0 - 0.32 * over / f32::max(round, 1e-3);
    let mut corner = |p: Vec2, high: f32, normal: glam::Vec3, open: f32, side: f32, step: f32, away: glam::Vec3| {
        vertices.push(Vertex {
            pos: [p.x, high, p.y],
            foot: b.at.to_array(),
            normal: snorm([normal.x, normal.y, normal.z, open]),
            edge: [side, step],
            away: snorm([away.x, away.y, away.z, 0.0]),
            look,
        });
        vertices.len() as u32 - 1
    };
    for (p, q, out, there, step) in parts {
        // (The side as the top has it: rising with it.)
        let away = glam::vec3(out.x, b.slope.dot(out), out.y).normalize();
        let side = (p - b.at).dot(out).max(1e-3);
        let first = corner(b.at, b.high, up, open, side, step, away);
        corner(q, b.top(q), up, open, 0.0, step, away);
        corner(p, b.top(p), up, open, 0.0, step, away);
        indices.extend([first, first + 1, first + 2]);
        if step > 0.03 {
            let normal = glam::vec3(out.x, 0.0, out.y);
            let [ph, qh] = [p, q].map(|p| b.top(p));
            let foot = there.map_or(-1.4, |there| there - 0.5).min(ph).min(qh);
            // (Dark at its foot.)
            let deep = |high: f32| (1.0 - (high - foot) * 0.3).clamp(0.3, 0.75);
            let first = corner(p, ph, normal, 1.0, 0.0, step, glam::Vec3::Y);
            corner(q, qh, normal, 1.0, 0.0, step, glam::Vec3::Y);
            corner(q, foot, normal, deep(qh), qh - foot, step, glam::Vec3::Y);
            corner(p, foot, normal, deep(ph), ph - foot, step, glam::Vec3::Y);
            indices.extend([0, 1, 2, 0, 2, 3].map(|n| first + n));
        }
    }
}

/// The lode of a deposit painted as `a` tells; the same for the same `seed`.
pub fn grow(a: &Assay, seed: u32) -> Lode {
    let origin = Vec2::from(a.origin);
    let span = (a.width.max(a.height) as f32).max(SIDE as f32);
    let corner = vec2(a.width as f32, a.height as f32) / 2.0 - origin - Vec2::splat(span / 2.0);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let far = |d: f32| byte(0.5 + d / (2.0 * SPREAD));
    let mut bed = Vec::with_capacity(SIDE * SIDE * 8);
    for layer in 0..2 {
        for i in 0..SIDE * SIDE {
            let p = corner + (vec2((i % SIDE) as f32, (i / SIDE) as f32) + 0.5) * (span / SIDE as f32);
            // (Beyond the assay's own edge nothing is painted.)
            let q = p + origin;
            let beyond = (-q).max(q - vec2(a.width as f32, a.height as f32)).max_element().max(0.0);
            if layer == 0 {
                let [r, g, b, d] = at(a, p, |i| [a.stain[i][0], a.stain[i][1], a.stain[i][2], a.painted[i]]);
                bed.extend([byte(r.sqrt()), byte(g.sqrt()), byte(b.sqrt()), far(d - beyond)]);
            } else {
                let [d, l, unlike] = at(a, p, |i| [a.metal[i], light(a, i), a.unlike_rim[i]]);
                bed.extend([far(d - beyond), byte(l / 2.0), byte(unlike), 255]);
            }
        }
    }
    let texels = || (0..a.painted.len()).filter(|&i| a.painted[i] > 0.0).map(|i| vec2((i % a.width) as f32, (i / a.width) as f32) - origin);
    let (low, high) = (texels().fold(Vec2::MAX, Vec2::min) - 1.0, texels().fold(Vec2::MIN, Vec2::max) + 2.0);
    let mut lode = Lode { bed, span, corner: corner.to_array(), bounds: [low.x, low.y, high.x, high.y], ..Default::default() };
    let blocks = cleft(a, &mut Dice(seed ^ 0x9e37_79b9));
    for k in 0..blocks.len() { faces(&blocks, k, &mut lode.vertices, &mut lode.indices); }
    lode
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ore::assay::{assay, tests::painted};

    fn on_star(p: Vec2) -> bool {
        p.length() < 11.0 || (p.x.abs() < 3.0 && p.y.abs() < 22.0)
    }

    fn star() -> Assay {
        assay(60, 60, &painted(60, 28.0, [30, 60, 20], |x, y| on_star(vec2(x, y))), [30.0, 30.0]).unwrap()
    }

    /// The blocks fill the metal and nothing else, without a gap and without one lying in another.
    #[test]
    fn blocks_fill_the_metal() {
        let a = star();
        let blocks = cleft(&a, &mut Dice(7));
        let holding = |p: Vec2| blocks.iter().filter(|b| b.holds(p)).count();
        let (mut metal, mut covered, mut off, mut twice, mut tried) = (0, 0, 0, 0, 0);
        for i in 0..120 * 120 {
            let p = (vec2((i % 120) as f32, (i / 120) as f32) + 0.5) / 2.0 - 30.0;
            let (within, held) = (at(&a, p, |i| [a.metal[i]])[0], holding(p));
            tried += 1;
            metal += (within > 0.8) as u32;
            covered += (within > 0.8 && held > 0) as u32;
            // (But for the splinters.)
            off += (within < -1.0 && within > -1.3 && held > 0) as u32;
            twice += (held > 1) as u32;
        }
        assert!(covered * 100 >= metal * 99, "{covered} of {metal}");
        assert!(off * 200 < metal, "{off} beside {metal}");
        assert!(twice * 200 < tried, "{twice} of {tried} in two at once");
        assert!((80..700).contains(&blocks.len()), "{}", blocks.len());
    }

    /// Their faces look out and are the right way round, low, and on what is painted.
    #[test]
    fn faces_look_out() {
        let a = star();
        let lode = grow(&a, 3);
        assert!((1_500..30_000).contains(&lode.vertices.len()), "{}", lode.vertices.len());
        for v in &lode.vertices {
            assert!(v.pos[1] > -1.5 && v.pos[1] < 6.9, "{v:?}");
            assert!(v.edge[0] >= 0.0 && v.edge.iter().all(|e| e.is_finite()), "{v:?}");
            assert!(at(&a, vec2(v.pos[0], v.pos[2]), |i| [a.painted[i]])[0] > 0.0, "off the painting: {v:?}");
        }
        for t in lode.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|k| glam::Vec3::from(lode.vertices[k as usize].pos));
            let n = glam::Vec3::from(lode.vertices[t[0] as usize].normal.first_chunk::<3>().unwrap().map(f32::from)).normalize();
            assert!(n.y > -0.01, "looking down: {n}");
            let out = (b - a).cross(c - a);
            assert!(out.length() < 1e-4 || out.normalize().dot(n) > 0.9, "a face the wrong way round: {} for {n}", out.normalize());
        }
    }

    /// The bed's picture: metal in its heart, the stain's own colour round it, nothing at its corners; and the same
    /// seed grows the same lode.
    #[test]
    fn a_bed_is_drawn_from_the_assay() {
        let a = star();
        let lode = grow(&a, 3);
        assert_eq!(lode.bed.len(), SIDE * SIDE * 8);
        let texel = |layer: usize, p: Vec2| {
            let t = (p - Vec2::from(lode.corner)) / (lode.span / SIDE as f32);
            let i = (layer * SIDE * SIDE + t.y as usize * SIDE + t.x as usize) * 4;
            [lode.bed[i], lode.bed[i + 1], lode.bed[i + 2], lode.bed[i + 3]]
        };
        assert!(texel(1, Vec2::ZERO)[0] > 240);
        assert!(texel(1, vec2(20.0, 0.0))[0] < 40);
        assert!(texel(0, vec2(20.0, 0.0))[3] > 200);
        assert_eq!(texel(0, vec2(40.0, 40.0))[3], 0);
        let green = texel(0, vec2(16.0, 6.0));
        assert!(green[1] > green[0] + 15 && green[1] > green[2] + 15, "{green:?}");
        let [x0, y0, x1, y1] = lode.bounds;
        assert!((-31.0..=-27.0).contains(&x0) && (-31.0..=-27.0).contains(&y0) && (27.0..=31.0).contains(&x1) && (27.0..=31.0).contains(&y1), "{:?}", lode.bounds);
        let again = grow(&a, 3);
        assert!(again.bed == lode.bed && again.vertices == lode.vertices && again.indices == lode.indices);
        assert_ne!(grow(&a, 4).vertices[0].foot, lode.vertices[0].foot);
    }

    /// A painting wider than the picture is drawn smaller, all of it still there.
    #[test]
    fn a_large_painting_fits_its_picture() {
        let a = assay(200, 90, &painted(200, 80.0, [90, 60, 30], |x, y| x.hypot(y) < 30.0)[..200 * 90 * 4], [100.0, 60.0]).unwrap();
        let lode = grow(&a, 1);
        assert_eq!(lode.span, 216.0);
        assert!(lode.bounds[0] >= lode.corner[0] && lode.bounds[2] <= lode.corner[0] + lode.span);
    }

    /// What is cut off an outline is all that lies beyond the line.
    #[test]
    fn a_cut_takes_what_lies_beyond_it() {
        let square = vec![vec2(0.0, 0.0), vec2(2.0, 0.0), vec2(2.0, 2.0), vec2(0.0, 2.0)];
        let (at, area) = middle(&cut(&square, vec2(0.5, 0.0), vec2(1.0, 0.0))).unwrap();
        assert!((area - 1.0).abs() < 1e-5 && (at - vec2(0.25, 1.0)).length() < 1e-5, "{at} {area}");
        assert!(middle(&cut(&square, vec2(-1.0, 0.0), vec2(1.0, 0.0))).is_none());
        assert_eq!(cut(&square, vec2(5.0, 0.0), vec2(1.0, 0.0)), square);
    }
}
