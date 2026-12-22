//! A radar scope in its steel rim, for the Multiplayer page listening on the network: green glass
//! with its range rings, the sweep going round, and a blip for each battle heard, lit as the sweep
//! passes over it. Dark, without a sweep, while it cannot listen.

use egui::{Color32, Painter, Pos2, Shape, Stroke, pos2, vec2};
use std::f32::consts::TAU;

use crate::theme::*;

/// How long the sweep takes to go round (seconds).
pub const ROUND: f64 = 3.6;
/// How much of the glass behind the sweep still glows (radians).
const TRAIL: f32 = 1.75;

/// A battle on the scope: its bearing (radians, clockwise from north) and how far out it is (0, the
/// middle, to 1, the rim).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blip {
    pub bearing: f32,
    pub out: f32,
}

impl Blip {
    /// The blip of a battle at `address`: a bearing of its own, further out the longer its answer
    /// takes (`ms`; half way while that is not known).
    pub fn of(address: &std::net::SocketAddr, ms: Option<u16>) -> Blip {
        // (FNV-1a: the same place on the scope every time the page is opened.)
        let hash = address.to_string().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
        let bearing = (hash >> 40) as f32 / (1u64 << 24) as f32 * TAU;
        let out = ms.map_or(0.5, |ms| 0.26 + 0.58 * (f32::from(ms).max(1.0).ln() / 300f32.ln()).min(1.0));
        Blip { bearing, out }
    }

    /// How brightly it glows with the sweep at `sweep`: full as it passes, fading until it comes
    /// round again, and never quite out.
    fn lit(self, sweep: f32) -> f32 {
        let since = (sweep - self.bearing).rem_euclid(TAU) / TAU;
        0.25 + 0.75 * (-since * 3.2).exp()
    }
}

/// Where the sweep points at `time` (seconds).
pub fn sweep_at(time: f64) -> f32 {
    (time.rem_euclid(ROUND) / ROUND) as f32 * TAU
}

fn toward(c: Pos2, bearing: f32, r: f32) -> Pos2 {
    c + vec2(bearing.sin(), -bearing.cos()) * r
}

/// A ring between two circles round `c`, coloured by the direction its metal faces.
fn ring(c: Pos2, inner: f32, outer: f32, colour: impl Fn(f32) -> Color32) -> Shape {
    const N: u32 = 72;
    let mut mesh = egui::Mesh::default();
    for k in 0..=N {
        let a = k as f32 / N as f32 * TAU;
        let colour = colour(a);
        mesh.colored_vertex(toward(c, a, inner), colour);
        mesh.colored_vertex(toward(c, a, outer), colour);
        if k < N {
            let i = 2 * k;
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 3, i + 2);
        }
    }
    Shape::mesh(mesh)
}

/// A disc round `c` from `middle` to `edge`.
fn disc(c: Pos2, r: f32, middle: Color32, edge: Color32) -> Shape {
    const N: u32 = 64;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, middle);
    for k in 0..=N {
        mesh.colored_vertex(toward(c, k as f32 / N as f32 * TAU, r), edge);
        if k < N {
            mesh.add_triangle(0, k + 1, k + 2);
        }
    }
    Shape::mesh(mesh)
}

/// The scope round `c`, its glass `r` points across from the middle to the rim: glowing (`on`, 0
/// to 1), the sweep at `sweep` (none: at rest, its blips all lit) and `blips` on it.
pub fn scope(painter: &Painter, c: Pos2, r: f32, on: f32, sweep: Option<f32>, blips: &[Blip]) {
    let rim = (r * 0.09).clamp(3.0, 9.0);
    let glow = |colour: Color32, a: f32| colour.gamma_multiply((a * on).clamp(0.0, 1.0));
    // Its shadow, the steel rim (lit from the north-west), the bezel's inner edge.
    painter.add(disc(c + vec2(1.0, 2.5), r + rim + 3.0, Color32::from_black_alpha(150), Color32::TRANSPARENT));
    painter.circle_filled(c, r + rim + 1.0, Color32::from_rgb(12, 12, 11));
    let steel = |face: f32| move |a: f32| {
        let lit = 0.5 + 0.5 * face * (a + 0.8).cos();
        Color32::from_rgb(52, 52, 49).lerp_to_gamma(Color32::from_rgb(168, 167, 158), lit * lit)
    };
    painter.add(ring(c, r + rim * 0.45, r + rim, steel(1.0)));
    painter.add(ring(c, r, r + rim * 0.45, steel(-1.0)));
    painter.add(disc(c, r, Color32::from_rgb(15, 17, 14).lerp_to_gamma(Color32::from_rgb(16, 50, 26), on), Color32::from_rgb(8, 9, 8).lerp_to_gamma(Color32::from_rgb(5, 18, 10), on)));

    // Range rings, the cross, the bearings round the rim.
    let line = |a: f32| Stroke::new(1.0, GREEN.gamma_multiply(a * (0.25 + 0.75 * on)));
    for k in 1..=3 {
        painter.circle_stroke(c, r * k as f32 / 3.4, line(0.20));
    }
    if r > 30.0 {
        for a in [0.0, 0.25, 0.5, 0.75] {
            painter.line_segment([toward(c, a * TAU, r * 0.04), toward(c, a * TAU, r * 0.97)], line(0.14));
        }
        for k in 0..36 {
            let long = k % 3 == 0;
            let a = k as f32 / 36.0 * TAU;
            painter.line_segment([toward(c, a, r * if long { 0.93 } else { 0.96 }), toward(c, a, r * 0.99)], line(if long { 0.5 } else { 0.28 }));
        }
    }

    // The sweep: the glass glowing behind it, brightest at its edge.
    if let Some(sweep) = sweep.filter(|_| on > 0.0) {
        const N: u32 = 40;
        let mut fan = egui::Mesh::default();
        for k in 0..=N {
            let t = k as f32 / N as f32;
            let a = sweep - TRAIL * (1.0 - t);
            fan.colored_vertex(c, glow(GREEN, 0.30 * t * t));
            fan.colored_vertex(toward(c, a, r * 0.985), glow(GREEN, 0.42 * t * t));
            if k < N {
                fan.add_triangle(2 * k, 2 * k + 1, 2 * k + 3);
            }
        }
        painter.add(Shape::mesh(fan));
        painter.line_segment([c, toward(c, sweep, r * 0.985)], Stroke::new((r * 0.02).clamp(1.2, 2.2), glow(Color32::from_rgb(190, 255, 170), 0.9)));
    }
    let bright = Color32::from_rgb(214, 255, 190);
    for blip in blips {
        let lit = sweep.map_or(1.0, |s| blip.lit(s));
        let at = toward(c, blip.bearing, r * blip.out);
        let size = (r * 0.034).clamp(1.8, 4.0);
        painter.add(disc(at, size * 4.2, glow(GREEN, 0.55 * lit), Color32::TRANSPARENT));
        painter.circle_filled(at, size, glow(bright, 0.3 + 0.7 * lit));
    }
    painter.circle_filled(c, (r * 0.022).clamp(1.2, 2.4), glow(bright, 0.9));

    // The light on the glass, along its upper left.
    if r > 30.0 {
        let mut shine = egui::Mesh::default();
        const N: u32 = 24;
        for k in 0..=N {
            let t = k as f32 / N as f32;
            let a = -1.75 + 1.9 * t;
            let fade = (t * std::f32::consts::PI).sin();
            shine.colored_vertex(toward(c, a, r * 0.95), Color32::from_white_alpha((26.0 * fade) as u8));
            shine.colored_vertex(toward(c, a, r * (0.95 - 0.22 * fade)), Color32::TRANSPARENT);
            if k < N {
                let i = 2 * k;
                shine.add_triangle(i, i + 1, i + 2);
                shine.add_triangle(i + 1, i + 3, i + 2);
            }
        }
        painter.add(Shape::mesh(shine));
    }
}

/// A mast sending (hosting) or a plug going home (joining), drawn round `c` at `scale` times 20
/// points: the marks of the page's two cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Mast,
    Link,
}

pub fn mark(painter: &Painter, mark: Mark, c: Pos2, scale: f32, colour: Color32) {
    let p = |x: f32, y: f32| pos2(c.x + x * scale, c.y + y * scale);
    let s = Stroke::new(1.7 * scale, colour);
    match mark {
        Mark::Mast => {
            // Its legs and brace, the lamp at its top, the waves to both sides.
            painter.add(Shape::line(vec![p(-5.0, 9.0), p(0.0, -4.0), p(5.0, 9.0)], s));
            painter.line_segment([p(-3.0, 4.2), p(3.0, 4.2)], Stroke::new(1.3 * scale, colour));
            painter.circle_filled(p(0.0, -5.4), 2.0 * scale, colour);
            for (r, a) in [(5.0f32, 1.0), (8.6, 0.65)] {
                for side in [-1.0f32, 1.0] {
                    let arc: Vec<Pos2> = (0..=10).map(|k| {
                        let a = -0.85 + 1.7 * k as f32 / 10.0;
                        p(side * r * a.cos(), -5.4 + r * a.sin())
                    }).collect();
                    painter.add(Shape::line(arc, Stroke::new(1.5 * scale, colour.gamma_multiply(a))));
                }
            }
        }
        Mark::Link => {
            // Two links of a chain, one through the other.
            let link = |x: f32, y: f32| {
                let (c, s) = (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);
                (0..28).map(|k| {
                    let a = k as f32 / 28.0 * TAU;
                    // (A stadium: a circle's halves apart along its length.)
                    let (u, v) = (a.cos() * 3.4 + a.cos().signum() * 2.4, a.sin() * 3.4);
                    p(x + u * c + v * s, y - u * s + v * c)
                }).collect::<Vec<Pos2>>()
            };
            painter.add(Shape::closed_line(link(-3.2, 3.2), s));
            painter.add(Shape::closed_line(link(3.2, -3.2), s));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A battle keeps its place on the scope, further out the longer it takes to answer, and glows
    /// as the sweep passes over it, fading till it comes round again.
    #[test]
    fn a_battle_is_a_blip_lit_by_the_sweep() {
        let at = |port| std::net::SocketAddr::from(([192, 168, 1, 20], port));
        let near = Blip::of(&at(7890), Some(1));
        let far = Blip::of(&at(7890), Some(180));
        assert_eq!(near.bearing, far.bearing);
        assert!(near.out < far.out && far.out < 1.0 && Blip::of(&at(7890), Some(9000)).out < 0.9);
        assert_ne!(Blip::of(&at(7891), None).bearing, near.bearing, "each its own bearing");
        let lit = |after: f32| near.lit(near.bearing + after);
        assert!(lit(0.0) > 0.99 && lit(0.5) > lit(2.0) && lit(2.0) > lit(6.0) && lit(6.0) >= 0.25);
        assert_eq!(sweep_at(0.0), 0.0);
        assert!((sweep_at(ROUND * 10.5) - TAU / 2.0).abs() < 1e-3);
    }
}
