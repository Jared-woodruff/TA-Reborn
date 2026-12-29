//! What a metal world's decks are fitted with: panels of plating, ducts and trenches that run on from panel to
//! panel, fans, hatches, tanks, housings, signs. A part is one panel ([`PANEL`] pixels, four tiles), or two by two.
//! Whatever a part is, along its edges it is framed as every other: any two lie side by side.

use super::super::super::noise::{hash, unit};
use super::super::{Rgb, mix, scale};
use super::Steel;
use super::sheet::{MARGIN, Path, Px, Sheet};

/// A panel's side in pixels, and in tiles.
pub const PANEL: i32 = 128;
pub const TILES: usize = 4;

/// The sides of a panel a duct or a trench runs out of.
pub const EAST: u8 = 1;
pub const WEST: u8 = 2;
pub const NORTH: u8 = 4;
pub const SOUTH: u8 = 8;

/// What a panel is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    /// Plating alone: which laying of it.
    Plates(u8),
    /// Ducts and a trench, out of these sides.
    Lines { ducts: u8, trench: u8 },
    Fan,
    Hatch,
    Tanks,
    Vents,
    Grating,
    Fins,
    /// A machine's housing: which.
    Engine(u8),
    /// A number painted on the deck.
    Sign(u8),
    /// Arrows, to the east or the north.
    Arrows(bool),
    Lift,
    // Two panels by two:
    /// Where a base's first buildings stand.
    Pad,
    Turbine,
    Doors(u8),
    Spheres,
    /// Rows of cells, lit from below.
    Array,
}

impl Part {
    /// Its panels across.
    pub fn panels(self) -> i32 {
        match self {
            Part::Pad | Part::Turbine | Part::Doors(_) | Part::Spheres | Part::Array => 2,
            _ => 1,
        }
    }

    /// How it looks in a district's plates, row by row.
    pub fn draw(self, steel: &Steel, district: usize) -> Vec<Rgb> {
        let side = PANEL * self.panels();
        let seed = steel.seed ^ (district as u32) << 20 ^ self.number() * 0x9e5;
        let mut s = Sheet::new(steel, district, side, side);
        let whole = s.whole();
        s.plating(whole, 40, steel.seed ^ 0xf1);
        frame(&mut s);
        let inner = [8, 8, side - 8, side - 8];
        match self {
            Part::Plates(n) => s.plating(inner, if n % 3 == 0 { 72 } else { 48 }, seed),
            Part::Lines { ducts, trench } => {
                s.plating(inner, 48, seed);
                lines(&mut s, ducts, trench, seed);
            }
            Part::Fan => fan(&mut s, seed),
            Part::Hatch => hatch(&mut s, seed),
            Part::Tanks => tanks(&mut s, seed),
            Part::Vents => vents(&mut s, seed),
            Part::Grating => grating(&mut s, seed),
            Part::Fins => fins(&mut s, seed),
            Part::Engine(n) => engine(&mut s, n, seed),
            Part::Sign(n) => sign(&mut s, n, seed),
            Part::Arrows(east) => arrows(&mut s, east, seed),
            Part::Lift => lift(&mut s, seed),
            Part::Pad => pad(&mut s, seed),
            Part::Turbine => turbine(&mut s, seed),
            Part::Doors(n) => doors(&mut s, n, seed),
            Part::Spheres => spheres(&mut s, seed),
            Part::Array => array(&mut s, seed),
        }
        s.lit(seed)
    }

    /// A number of its own.
    fn number(self) -> u32 {
        match self {
            Part::Plates(n) => 1 + n as u32,
            Part::Lines { ducts, trench } => 0x100 | (ducts as u32) << 4 | trench as u32,
            Part::Fan => 20,
            Part::Hatch => 21,
            Part::Tanks => 22,
            Part::Vents => 23,
            Part::Grating => 24,
            Part::Fins => 25,
            Part::Engine(n) => 30 + n as u32,
            Part::Sign(n) => 40 + n as u32,
            Part::Arrows(e) => 60 + e as u32,
            Part::Lift => 62,
            Part::Pad => 63,
            Part::Turbine => 64,
            Part::Doors(n) => 65 + n as u32,
            Part::Spheres => 80,
            Part::Array => 81,
        }
    }
}

/// The frame between panels: a girder sixteen pixels wide, the panels' edge along its middle, the same round them all
/// and in the same plates, whatever the district.
fn frame(s: &mut Sheet) {
    let cuts = [8, 40, 78, 104, 120];
    let seed = s.steel.seed ^ 0xf2;
    // (None of the lightest among them: the girders would be a pattern of pale bricks over the whole hull.)
    let [a, b, c, _, e] = s.steel.plates[0];
    let plates = std::mem::replace(&mut s.plates, [a, b, c, mix(a, c, 0.5), e]);
    let (w, h) = (s.w, s.h);
    for (at, whole) in [(0, w), (1, h)] {
        // (Those that run south, then those that run east.)
        let mut line = 0;
        while line <= whole {
            for start in (-PANEL..if at == 0 { h } else { w } + PANEL).step_by(PANEL as usize) {
                for (n, c) in cuts.windows(2).enumerate() {
                    let (a, b) = (start + c[0], start + c[1]);
                    let r = if at == 0 { [line - 8, a, line + 8, b] } else { [a, line - 8, b, line + 8] };
                    let seed = hash(n as i32, at, seed);
                    s.plate(r, seed, false);
                    if n % 2 == 0 {
                        s.rivets(r, 0.4, seed);
                    }
                }
                // (Where they cross.)
                let r = if at == 0 { [line - 8, start - 8, line + 8, start + 8] } else { [start - 8, line - 8, start + 8, line + 8] };
                s.plate(r, hash(9, 9, seed), false);
                s.rivets(r, 0.6, hash(9, 9, seed));
            }
            line += whole;
        }
    }
    s.plates = plates;
}

/// The ways ducts or a trench take over a panel, out of the sides `to`: straight on, round a corner, or to the
/// middle, where they meet or end.
fn ways(to: u8, side: f32) -> Vec<Path> {
    let (half, far) = (side / 2.0, side + MARGIN as f32);
    let out = MARGIN as f32;
    match to {
        0 => Vec::new(),
        b if b == EAST | WEST => vec![Path::Line { x: -out, y: half, along_x: true, len: side + 2.0 * out }],
        b if b == NORTH | SOUTH => vec![Path::Line { x: half, y: -out, along_x: false, len: side + 2.0 * out }],
        b if b.count_ones() == 2 => vec![Path::Arc { x: if b & EAST > 0 { side } else { 0.0 }, y: if b & SOUTH > 0 { side } else { 0.0 }, r: half }],
        b => {
            let mut all = Vec::new();
            if b & EAST > 0 {
                all.push(Path::Line { x: half, y: half, along_x: true, len: far - half });
            }
            if b & WEST > 0 {
                all.push(Path::Line { x: -out, y: half, along_x: true, len: half + out });
            }
            if b & NORTH > 0 {
                all.push(Path::Line { x: half, y: -out, along_x: false, len: half + out });
            }
            if b & SOUTH > 0 {
                all.push(Path::Line { x: half, y: half, along_x: false, len: far - half });
            }
            all
        }
    }
}

/// A trench with pipes on its floor, and over it three ducts in a bed of their own.
fn lines(s: &mut Sheet, ducts: u8, trench: u8, seed: u32) {
    let side = s.w as f32;
    let steel = s.steel;
    let half = s.w / 2;
    let at = |ways: &[Path], x: f32, y: f32| ways.iter().filter_map(|w| w.at(x, y)).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    if trench > 0 {
        let ways = ways(trench, side);
        let (rim, floor) = (scale(s.plates[3], 1.05), scale(s.plates[2], 0.62));
        s.each(s.whole(), |x, y, p| {
            let Some((d, along)) = at(&ways, x, y) else { return };
            let d = d.abs();
            if d < 15.0 {
                let seam = along.rem_euclid(12.0) < 1.0 || d < 0.5;
                *p = Px { high: if d > 13.0 { -9.0 + (d - 13.0) * 4.0 } else if seam { -10.0 } else { -9.0 }, paint: if seam { steel.dark } else { floor }, glow: 0.0 };
            } else if d < 20.0 {
                *p = Px { high: if d < 16.0 || d > 19.0 { 0.6 } else { 1.6 }, paint: rim, glow: 0.0 };
            }
        });
        for &w in &ways {
            s.pipe(w, -6.0, 3.2, -8.0, steel.pipes[0], 32.0);
            s.pipe(w, 5.0, 2.4, -8.0, steel.pipes[1], 0.0);
        }
        // Bars across it, and a lamp under every other one.
        let bar = scale(s.plates[1], 0.95);
        s.each(s.whole(), |x, y, p| {
            let Some((d, along)) = at(&ways, x, y) else { return };
            let k = (along - 6.0).rem_euclid(32.0);
            if d.abs() < 15.0 && k < 5.0 {
                *p = Px { high: if k < 1.0 || k >= 4.0 { -0.8 } else { 0.0 }, paint: bar, glow: 0.0 };
            } else if d.abs() < 1.6 && (along - 22.0).rem_euclid(64.0) < 3.0 {
                (p.paint, p.glow) = (steel.lamp, 1.0);
            }
        });
        if trench.count_ones() != 2 {
            // Where it ends, or several meet: a well with a hatch in its floor.
            let c = side / 2.0;
            s.block([half - 24, half - 24, half + 24, half + 24], 0.0, 2.0, 2.0, rim);
            s.block([half - 19, half - 19, half + 19, half + 19], 0.0, -10.0, 1.0, floor);
            s.cap(c, c, 12.0, -10.0);
        }
    }
    if ducts > 0 {
        let ways = ways(ducts, side);
        let bed = scale(s.plates[2], 0.8);
        s.each(s.whole(), |x, y, p| {
            let Some((d, along)) = at(&ways, x, y) else { return };
            let d = d.abs();
            if d < 24.0 && p.high > -5.0 {
                let seam = along.rem_euclid(16.0) < 1.0;
                *p = Px { high: if d > 22.5 { -0.4 } else if seam { -2.6 } else { -1.4 }, paint: if seam { steel.dark } else { bed }, glow: 0.0 };
            }
        });
        for &w in &ways {
            for (off, r, paint) in [(-14.0, 5.0, steel.pipes[0]), (1.0, 7.5, steel.pipes[2]), (15.5, 4.0, steel.pipes[1])] {
                s.pipe(w, off, r, 1.0, paint, 0.0);
            }
        }
        // Straps across all three.
        let strap = scale(s.plates[4], 0.9);
        s.each(s.whole(), |x, y, p| {
            let Some((d, along)) = at(&ways, x, y) else { return };
            if d.abs() < 21.5 && along.rem_euclid(32.0) < 4.0 {
                *p = Px { high: (p.high + 1.4).max(2.5), paint: strap, glow: 0.0 };
            }
        });
        match ducts.count_ones() {
            1 => {
                // They end in a housing.
                let r = [half - 30, half - 30, half + 30, half + 30];
                housing(s, r, 8.0, seed);
            }
            2 => {}
            _ => {
                let r = [half - 25, half - 25, half + 25, half + 25];
                s.block(r, 0.0, 10.0, 4.0, s.plates[3]);
                s.rivets(r, 10.0, seed);
                s.cap(side / 2.0, side / 2.0, 14.0, 10.0);
            }
        }
    }
}

/// A machine's housing: a box with a blower and slats on it.
fn housing(s: &mut Sheet, [x0, y0, x1, y1]: [i32; 4], high: f32, seed: u32) {
    let paint = scale(s.plates[(unit(1, 2, seed) * 4.99) as usize], 1.05);
    s.block([x0, y0, x1, y1], 0.0, high, 3.0, paint);
    s.rivets([x0 + 1, y0 + 1, x1 - 1, y1 - 1], high, seed);
    let r = ((x1 - x0).min(y1 - y0) as f32 * 0.27).min(15.0);
    blower(s, x0 as f32 + r + 7.0, y0 as f32 + r + 7.0, r, high);
    let dark = s.steel.dark;
    // Slats along its foot and its east side.
    for r in [[x0 + 7, y1 - 14, x1 - 7, y1 - 6], [x1 - 14, y0 + 7, x1 - 6, y1 - 18]] {
        let wide = r[2] - r[0] > r[3] - r[1];
        s.each(r, |x, y, p| {
            let k = (if wide { x } else { y }) as i32 % 4;
            p.high = high + [0.8, 0.0, -2.0, -2.6][k as usize];
            if k >= 2 {
                p.paint = dark;
            }
        });
    }
}

/// A blower in a ring.
fn blower(s: &mut Sheet, cx: f32, cy: f32, r: f32, on: f32) {
    let (rim, blade, dark) = (scale(s.plates[4], 1.1), s.plates[1], s.steel.dark);
    let blades = if r > 30.0 { 11.0 } else if r > 12.0 { 7.0 } else { 5.0 };
    let edge = (r * 0.12).max(1.6);
    s.disc(cx, cy, r, |d, a, p| {
        *p = if d > r - edge {
            Px { high: on + 1.8, paint: rim, glow: 0.0 }
        } else if d < r * 0.22 {
            Px { high: on + 0.6, paint: rim, glow: 0.0 }
        } else {
            let k = (a / std::f32::consts::TAU * blades + d / r * 0.5).rem_euclid(1.0);
            Px { high: on - 1.5 - (r * 0.16).min(6.0) * k, paint: if k > 0.86 { dark } else { scale(blade, 1.0 - 0.45 * k) }, glow: 0.0 }
        };
    });
}

fn fan(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 120, 120], 34, seed);
    let c = 64.0;
    s.stripes([8, 8, 120, 120], seed ^ 5, |x, y| {
        let d = (x - c).hypot(y - c);
        (50.0..55.0).contains(&d) && ((y - c).atan2(x - c) * 4.0 / std::f32::consts::PI).rem_euclid(2.0) < 1.2
    });
    blower(s, c, c, 48.0, 0.5);
    // Two bars across it.
    let bar = s.plates[3];
    for r in [[14, 60, 114, 68], [60, 14, 68, 114]] {
        s.each(r, |x, y, p| {
            let e = if r[2] - r[0] > 50 { (y - r[1] as f32).min(r[3] as f32 - y) } else { (x - r[0] as f32).min(r[2] as f32 - x) };
            *p = Px { high: 2.0 + (e / 1.5).min(1.0), paint: bar, glow: 0.0 };
        });
    }
    s.cap(c, c, 11.0, 3.0);
}

fn hatch(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 120, 120], 40, seed);
    let c = 64.0;
    let (light, dark) = (s.plates[3], s.steel.dark);
    s.disc(c, c, 52.0, |d, a, p| {
        let turn = (a / std::f32::consts::TAU * 16.0).rem_euclid(1.0);
        *p = if d > 48.0 {
            Px { high: 1.8, paint: scale(light, 1.08), glow: 0.0 }
        } else if d > 46.5 || (31.0..32.5).contains(&d) {
            Px { high: -2.4, paint: dark, glow: 0.0 }
        } else if d > 32.5 {
            Px { high: if turn < 0.07 { -1.8 } else { 0.6 }, paint: if turn < 0.07 { dark } else { scale(light, 0.9) }, glow: 0.0 }
        } else {
            Px { high: 2.6, paint: scale(light, 0.98), glow: 0.0 }
        };
    });
    // Its two leaves close in a zigzag.
    s.each([30, 40, 98, 88], |x, y, p| {
        let zig = ((x / 12.0).rem_euclid(2.0) - 1.0).abs() * 12.0 - 6.0;
        if (x - c).hypot(y - c) < 31.0 && (y - c - zig).abs() < 1.1 {
            (p.high, p.paint) = (0.0, dark);
        }
    });
    for x in [18, 94] {
        s.block([x, 54, x + 16, 74], 0.5, 4.5, 2.0, scale(s.plates[1], 1.05));
        s.stripes([x + 2, 56, x + 14, 72], seed ^ 9, |_, _| true);
    }
}

fn tanks(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 120, 120], 40, seed);
    let deck = scale(s.plates[2], 0.72);
    s.block([14, 14, 114, 114], 0.0, -2.0, 1.5, deck);
    for (n, cx) in [32.0, 64.0, 96.0f32].into_iter().enumerate() {
        let paint = scale(s.steel.pipes[n % 3], 1.0);
        let (bare, dark) = (s.plates[3], s.steel.dark);
        s.each([cx as i32 - 14, 18, cx as i32 + 14, 110], |x, y, p| {
            // (A capsule.)
            let y0 = y.clamp(32.0, 96.0);
            let d = (x - cx).hypot(y - y0);
            if d < 13.5 {
                let band = (y - 40.0).rem_euclid(24.0) < 3.0 && (36.0..92.0).contains(&y);
                *p = Px { high: -2.0 + (13.5f32 * 13.5 - d * d).sqrt() * 0.95 + if band { 0.9 } else { 0.0 }, paint: if band { bare } else { paint }, glow: 0.0 };
            } else if d < 15.0 && p.high < -1.5 {
                p.paint = dark;
            }
        });
    }
    for y in [44.0, 84.0] {
        s.pipe(Path::Line { x: 32.0, y, along_x: true, len: 64.0 }, 0.0, 2.6, 6.0, s.steel.pipes[1], 0.0);
    }
    for x in [48.0, 80.0] {
        s.lamp(x, 64.0, 2.0);
    }
}

fn vents(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 120, 120], 30, seed);
    let dark = s.steel.dark;
    for (n, (x, y)) in [(14, 14), (68, 14), (14, 68), (68, 68)].into_iter().enumerate() {
        let r = [x, y, x + 46, y + 46];
        s.block(r, 0.0, 5.0, 2.5, scale(s.plates[n % 2 + 2], 1.0));
        s.each([x + 6, y + 6, x + 40, y + 40], |px, py, p| {
            let k = if n % 3 == 0 { px } else { py }.rem_euclid(6.0);
            p.high = 5.0 - k * 0.9;
            if k > 4.0 {
                p.paint = dark;
            }
        });
    }
}

fn grating(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 120, 120], 40, seed);
    let dark = s.steel.dark;
    s.block([14, 14, 114, 114], 0.0, 1.4, 1.5, s.plates[3]);
    s.each([19, 19, 109, 109], |_, _, p| *p = Px { high: -9.0, paint: scale(dark, 1.5), glow: 0.0 });
    for (y, r) in [(34.0, 5.0), (50.0, 3.0), (80.0, 6.0), (95.0, 3.0)] {
        s.pipe(Path::Line { x: 19.0, y, along_x: true, len: 90.0 }, 0.0, r, -9.0, s.steel.pipes[(y as usize / 16) % 3], 0.0);
    }
    for x in [40.0, 88.0] {
        s.lamp(x, 65.0, 2.4);
    }
    let bar = scale(s.plates[1], 1.0);
    s.each([19, 19, 109, 109], |x, y, p| {
        let walk = (58.0..70.0).contains(&x);
        if walk || x as i32 % 6 == 1 || y as i32 % 6 == 1 {
            *p = Px { high: if walk && (x as i32 + y as i32) % 4 == 0 { 1.4 } else if walk { 0.8 } else { -0.6 }, paint: bar, glow: 0.0 };
        }
    });
}

fn fins(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 120, 120], 40, seed);
    let (lamp, fin) = (s.steel.lamp, scale(s.plates[1], 0.95));
    s.block([12, 18, 116, 110], 0.0, 3.0, 2.0, s.plates[2]);
    s.each([18, 24, 110, 104], |x, y, p| {
        let k = (x - 18.0).rem_euclid(9.0);
        let end = (y - 24.0).min(104.0 - y);
        *p = if k < 5.0 || end < 3.0 { Px { high: 8.0 - if (1.0..4.0).contains(&k) { 0.0 } else { 0.8 }, paint: fin, glow: 0.0 } } else if hot(x, y, seed) { Px { high: 0.0, paint: lamp, glow: 1.0 } } else { Px { high: 0.0, paint: scale(lamp, 0.6), glow: 0.35 } };
    });
    for y in [40, 84] {
        s.block([12, y, 116, y + 5], 7.0, 2.6, 1.5, s.plates[3]);
    }
}

/// Which of the gaps between a cooler's fins glow brightest.
fn hot(x: f32, y: f32, seed: u32) -> bool {
    unit(((x - 18.0) / 9.0) as i32, (y / 22.0) as i32, seed ^ 0x40) > 0.45
}

fn engine(s: &mut Sheet, n: u8, seed: u32) {
    s.plating([8, 8, 120, 120], 32, seed);
    let turn = n % 2 == 1;
    let at = |r: [i32; 4]| if turn { [r[1], r[0], r[3], r[2]] } else { r };
    let r = at([16, 20, 74, 108]);
    housing(s, r, 10.0, seed);
    let small = at([82, 24, 112, 56]);
    s.block(small, 0.0, 7.0, 2.0, scale(s.plates[1], 1.05));
    s.rivets(small, 7.0, seed ^ 3);
    let other = at([82, 72, 112, 104]);
    s.block(other, 0.0, 5.0, 2.0, scale(s.steel.pipes[2], 0.95));
    let k = at([88, 78, 106, 98]);
    s.each(k, |x, y, p| {
        if (if turn { y } else { x }) as i32 % 4 < 2 {
            p.high -= 2.4;
        }
    });
    for (off, r) in [(40.0, 3.0), (88.0, 4.0)] {
        let line = if turn { Path::Line { x: off, y: 70.0, along_x: false, len: 14.0 } } else { Path::Line { x: 70.0, y: off, along_x: true, len: 14.0 } };
        s.pipe(line, 0.0, r, 4.0, s.steel.pipes[0], 0.0);
    }
    let [x0, y0, ..] = at([97, 64, 0, 0]);
    s.lamp(x0 as f32, y0 as f32, 2.2);
}

/// The figures 0 to 9, five squares by seven.
const FIGURES: [[u8; 7]; 10] = [
    [0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111],
    [0b00110, 0b01110, 0b00110, 0b00110, 0b00110, 0b00110, 0b00110],
    [0b11111, 0b00001, 0b00001, 0b11111, 0b10000, 0b10000, 0b11111],
    [0b11111, 0b00001, 0b00001, 0b01111, 0b00001, 0b00001, 0b11111],
    [0b10001, 0b10001, 0b10001, 0b11111, 0b00001, 0b00001, 0b00001],
    [0b11111, 0b10000, 0b10000, 0b11111, 0b00001, 0b00001, 0b11111],
    [0b11111, 0b10000, 0b10000, 0b11111, 0b10001, 0b10001, 0b11111],
    [0b11111, 0b00001, 0b00001, 0b00011, 0b00110, 0b00110, 0b00110],
    [0b11111, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b11111],
    [0b11111, 0b10001, 0b10001, 0b11111, 0b00001, 0b00001, 0b11111],
];

/// Whether (x, y) lies in the figure `n`, its corner at (x0, y0), its squares `k` pixels.
fn figure(n: u8, x0: f32, y0: f32, k: f32, x: f32, y: f32) -> bool {
    let (c, r) = ((x - x0) / k, (y - y0) / k);
    if !(0.0..5.0).contains(&c) || !(0.0..7.0).contains(&r) {
        return false;
    }
    // (Stencilled: a gap through its sides.)
    FIGURES[n as usize % 10][r as usize] >> (4 - c as u32) & 1 == 1 && !((c - 2.5).abs() < 0.22 && (r < 1.0 || r >= 6.0))
}

fn sign(s: &mut Sheet, n: u8, seed: u32) {
    // Large plain plates, so that the figures read.
    s.plate([8, 8, 64 + 6, 120], seed, false);
    s.plate([64 + 6, 8, 120, 120], seed ^ 1, false);
    s.rivets([8, 8, 70, 120], 0.6, seed);
    s.rivets([70, 8, 120, 120], 0.6, seed ^ 1);
    let mark = s.steel.mark;
    s.mark([8, 8, 120, 120], mark, seed ^ 2, |x, y| figure(n / 10, 19.0, 26.0, 8.0, x, y) || figure(n % 10, 69.0, 26.0, 8.0, x, y));
    s.stripes([14, 92, 114, 104], seed ^ 3, |_, _| true);
}

fn arrows(s: &mut Sheet, east: bool, seed: u32) {
    s.plating([8, 8, 120, 120], 56, seed);
    let mark = s.steel.mark;
    s.mark([12, 12, 116, 116], mark, seed ^ 2, |x, y| {
        let (along, off) = if east { (x, (y - 64.0).abs()) } else { (128.0 - y, (x - 64.0).abs()) };
        off < 34.0 && (along + off - 30.0).rem_euclid(30.0) < 12.0 && (16.0..112.0).contains(&along) && along + off > 34.0 && along + off < 124.0
    });
}

fn lift(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 120, 120], 60, seed);
    s.stripes([14, 14, 114, 114], seed ^ 1, |x, y| x < 22.0 || y < 22.0 || x > 106.0 || y > 106.0);
    let dark = s.steel.dark;
    s.each([23, 23, 105, 105], |_, _, p| *p = Px { high: -2.4, paint: dark, glow: 0.0 });
    s.plating([25, 25, 104, 104], 40, seed ^ 7);
    for (x, y) in [(18.0, 18.0), (110.0, 18.0), (18.0, 110.0), (110.0, 110.0)] {
        s.lamp(x, y, 2.6);
    }
}

fn pad(s: &mut Sheet, seed: u32) {
    let c = 128.0;
    // (An octagon.)
    let far = |x: f32, y: f32| (x - c).abs().max((y - c).abs()).max(((x - c).abs() + (y - c).abs()) * std::f32::consts::FRAC_1_SQRT_2);
    s.plating([8, 8, 248, 248], 56, seed);
    s.stripes([8, 8, 248, 248], seed ^ 1, |x, y| (102.0..113.0).contains(&far(x, y)));
    let (dark, light) = (s.steel.dark, s.plates[3]);
    s.each([8, 8, 248, 248], |x, y, p| {
        let d = far(x, y);
        if (100.0..102.0).contains(&d) || (113.0..114.5).contains(&d) {
            *p = Px { high: -2.0, paint: dark, glow: 0.0 };
        } else if (72.0..76.0).contains(&d) {
            *p = Px { high: 1.4, paint: light, glow: 0.0 };
        } else if d < 100.0 && (x as i32 / 4 + y as i32 / 4) % 2 == 0 && (x as i32 + y as i32) % 4 == 0 && p.high > -1.5 {
            p.high += 0.8;
        }
    });
    let mark = s.steel.mark;
    s.mark([8, 8, 248, 248], mark, seed ^ 2, |x, y| {
        let d = (x - c).hypot(y - c);
        let (dx, dy) = ((x - c).abs(), (y - c).abs());
        (44.0..50.0).contains(&d) || (dx.min(dy) < 3.0 && (52.0..70.0).contains(&dx.max(dy)))
    });
    s.cap(c, c, 18.0, 0.0);
    for k in 0..8 {
        let a = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
        s.lamp(c + a.cos() * 92.0, c + a.sin() * 92.0, 3.0);
    }
}

fn turbine(s: &mut Sheet, seed: u32) {
    let c = 128.0;
    s.plating([8, 8, 248, 248], 40, seed);
    s.stripes([8, 8, 248, 248], seed ^ 1, |x, y| (109.0..116.0).contains(&(x - c).hypot(y - c)));
    let (rim, blade, dark) = (scale(s.plates[3], 1.08), s.plates[1], s.steel.dark);
    let lamp = s.steel.lamp;
    s.disc(c, c, 108.0, |d, a, p| {
        *p = if d > 98.0 {
            let k = (a / std::f32::consts::TAU * 36.0).rem_euclid(1.0);
            Px { high: if k < 0.12 { 1.0 } else { 3.0 }, paint: rim, glow: 0.0 }
        } else if d < 30.0 {
            Px { high: 2.0 + (900.0 - d * d).max(0.0).sqrt() * 0.4, paint: rim, glow: 0.0 }
        } else if d > 95.0 {
            // (Light from under the blades' rim, between its brackets.)
            if (a / std::f32::consts::TAU * 24.0).rem_euclid(1.0) < 0.62 { Px { high: -8.0, paint: lamp, glow: 1.0 } } else { Px { high: -8.0, paint: scale(lamp, 0.4), glow: 0.5 } }
        } else {
            let k = (a / std::f32::consts::TAU * 17.0 + d / 62.0).rem_euclid(1.0);
            Px { high: -2.0 - 9.0 * k, paint: if k > 0.9 { dark } else { scale(blade, 1.05 - 0.5 * k) }, glow: 0.0 }
        };
    });
    for k in 0..3 {
        let (sin, cos) = (k as f32 * std::f32::consts::TAU / 3.0 + 0.6).sin_cos();
        s.each([20, 20, 236, 236], |x, y, p| {
            let (dx, dy) = (x - c, y - c);
            let (along, off) = (dx * cos + dy * sin, (dy * cos - dx * sin).abs());
            if (28.0..100.0).contains(&along) && off < 6.0 {
                *p = Px { high: 4.0 + (6.0 - off).min(2.0), paint: rim, glow: 0.0 };
            }
        });
    }
    s.cap(c, c, 17.0, 12.0);
}

fn doors(s: &mut Sheet, n: u8, seed: u32) {
    s.plating([8, 8, 248, 248], 40, seed);
    let dark = s.steel.dark;
    s.block([20, 20, 236, 236], 0.0, 2.0, 2.0, s.plates[3]);
    s.each([28, 28, 228, 228], |_, _, p| *p = Px { high: -3.0, paint: dark, glow: 0.0 });
    // Two leaves, ribbed, their edges striped.
    for (x0, x1) in [(30, 127), (129, 226)] {
        s.block([x0, 30, x1, 226], -3.0, 3.6, 2.0, scale(s.plates[1], 1.05));
        s.each([x0 + 6, 38, x1 - 6, 218], |_, y, p| {
            let k = (y - 38.0).rem_euclid(30.0);
            p.high += if k < 5.0 { 2.4 } else if k < 6.0 || k > 29.0 { -0.8 } else { 0.0 };
        });
    }
    s.stripes([113, 32, 143, 224], seed ^ 1, |x, _| !(126.0..130.0).contains(&x));
    let mark = s.steel.mark;
    s.mark([36, 44, 112, 212], mark, seed ^ 2, |x, y| figure(n % 10, 44.0, 82.0, 12.0, x, y));
    s.mark([144, 44, 222, 212], mark, seed ^ 2, |x, y| figure(n / 10, 152.0, 82.0, 12.0, x, y));
    for y in [24.0, 232.0] {
        for x in [60.0, 128.0, 196.0] {
            s.lamp(x, y, 2.6);
        }
    }
}

fn spheres(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 248, 248], 44, seed);
    let steel = s.steel;
    let (rim, dark) = (s.plates[3], steel.dark);
    for (n, (cx, cy)) in [(76.0, 76.0), (180.0, 76.0), (76.0, 180.0), (180.0, 180.0f32)].into_iter().enumerate() {
        let paint = mix(steel.pipes[n % 3], s.plates[4], 0.35);
        s.disc(cx, cy, 47.0, |d, a, p| {
            *p = if d > 42.0 {
                Px { high: 1.6, paint: rim, glow: 0.0 }
            } else {
                let seam = (d - 28.0).abs() < 0.7 || (d > 8.0 && (a / std::f32::consts::TAU * 8.0).rem_euclid(1.0) * d < 2.0);
                Px { high: (42.0f32 * 42.0 - d * d).sqrt() * 0.62 - if seam { 1.2 } else { 0.0 }, paint: if seam { mix(paint, dark, 0.6) } else { paint }, glow: 0.0 }
            };
        });
        s.cap(cx, cy, 8.0, 25.0);
    }
    for line in [Path::Line { x: 118.0, y: 76.0, along_x: true, len: 20.0 }, Path::Line { x: 118.0, y: 180.0, along_x: true, len: 20.0 }, Path::Line { x: 76.0, y: 118.0, along_x: false, len: 20.0 }, Path::Line { x: 180.0, y: 118.0, along_x: false, len: 20.0 }] {
        s.pipe(line, -5.0, 4.0, 4.0, steel.pipes[0], 0.0);
        s.pipe(line, 6.0, 3.0, 4.0, steel.pipes[1], 0.0);
    }
    s.lamp(128.0, 128.0, 4.0);
}

fn array(s: &mut Sheet, seed: u32) {
    s.plating([8, 8, 248, 248], 40, seed);
    let (lamp, frame) = (s.steel.lamp, s.plates[3]);
    s.block([14, 14, 242, 242], 0.0, 2.0, 2.0, frame);
    for j in 0..4 {
        for i in 0..4 {
            let (x, y) = (20 + i * 55, 20 + j * 55);
            s.each([x, y, x + 50, y + 50], |px, py, p| {
                let (dx, dy) = (px - x as f32 - 25.0, py - y as f32 - 25.0);
                // (A cell with its corners off.)
                let d = dx.abs().max(dy.abs()).max((dx.abs() + dy.abs()) * 0.72);
                *p = if d > 23.0 {
                    Px { high: 2.0, paint: frame, glow: 0.0 }
                } else if d > 20.5 {
                    if unit(i, j, seed) > 0.3 { Px { high: -2.0, paint: lamp, glow: 1.0 } } else { Px { high: -2.0, paint: scale(lamp, 0.35), glow: 0.4 } }
                } else {
                    let groove = (d % 7.0) < 1.0;
                    Px { high: 3.0 - 0.06 * d - if groove { 1.4 } else { 0.0 }, paint: scale(frame, 0.78), glow: 0.0 }
                };
            });
        }
    }
}
