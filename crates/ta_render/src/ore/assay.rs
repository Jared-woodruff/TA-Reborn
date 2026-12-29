//! What of a deposit's painting is metal, and what the ground it has stained.
//!
//! TA's artists painted metal the same on every world: a glitter of steel, white and lavender
//! texels, whatever lies round it (grass gone dark, rust, melted ice, purple crystal). So much
//! lavender in so middling and cool a grey is in no world's ground, and tells it apart on all of
//! them but where they painted it through water, or as a smooth pool: there it is what is lighter,
//! greyer or cooler than the painting's own rim. (Which holds for paintings of a mod's own too.)
//!
//! From that come the metal's outline and the painting's, both drawn smooth and told as distances
//! (a texel is a world unit), and the stain's colour with its dither smoothed out, going on under
//! the metal: all that the bed and the metal standing out of it are made from (`grow.rs`).

/// Texels of room round the painting.
pub const MARGIN: usize = 8;
/// How far from an outline its distances are told (world units).
pub const SPREAD: f32 = 8.0;

/// A deposit's painting, told apart.
pub struct Assay {
    /// Texels across and down, [`MARGIN`] all round included.
    pub width: usize,
    pub height: usize,
    /// Where the deposit's place on the ground is among them.
    pub origin: [f32; 2],
    /// How far within the metal's outline each texel's middle lies (less than none outside it).
    pub metal: Vec<f32>,
    /// How far within the outline of all that is painted.
    pub painted: Vec<f32>,
    /// The stain's colour (linear), under the metal what lies round it.
    pub stain: Vec<[f32; 3]>,
    /// How unlike the painting's own rim that is (0..1): TA's artists let the rim pass into the ground.
    pub unlike_rim: Vec<f32>,
    /// The metal's own as painted, texel by texel, over its mean (1: as light and as blue as all
    /// of it is on average); 1 where there is none.
    pub glitter: Vec<[f32; 3]>,
    /// World units square that are metal.
    pub area: f32,
}

/// Values over the painting, a row after the other.
struct Field {
    width: usize,
    height: usize,
    of: Vec<f32>,
}

impl Field {
    fn new(width: usize, height: usize, of: impl FnMut(usize) -> f32) -> Field {
        Field { width, height, of: (0..width * height).map(of).collect() }
    }

    /// Each value the mean of those round it, the nearer the more (Gaussian, `sigma` texels), nothing beyond the edges.
    fn blurred(&self, sigma: f32) -> Field {
        let reach = (sigma * 3.0).ceil() as usize;
        let half: Vec<f32> = (0..=reach).map(|k| (-0.5 * (k as f32 / sigma).powi(2)).exp()).collect();
        let sum = 2.0 * half.iter().sum::<f32>() - 1.0;
        // (Down the rows and turned over, twice: across and down, a whole row at a time.)
        let down = |field: &Field| {
            let (w, h) = (field.width, field.height);
            let mut turned = vec![0.0f32; w * h];
            let mut row = vec![0.0f32; w];
            for y in 0..h {
                row.fill(0.0);
                for from in y.saturating_sub(reach)..=(y + reach).min(h - 1) {
                    let share = half[from.abs_diff(y)] / sum;
                    for (to, v) in row.iter_mut().zip(&field.of[from * w..(from + 1) * w]) { *to += share * v; }
                }
                for (x, v) in row.iter().enumerate() { turned[x * h + y] = *v; }
            }
            Field { width: h, height: w, of: turned }
        };
        down(&down(self))
    }
}

fn rising(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The painting with its room: which texels are painted, and their colours as painted (0..1).
struct Painting {
    width: usize,
    height: usize,
    painted: Vec<bool>,
    colour: Vec<[f32; 3]>,
}

/// What the eye takes in over a few texels: how light, how blue, how red, how much lavender.
struct Looks {
    light: Vec<f32>,
    rgb: [Vec<f32>; 3],
    lavender: Vec<f32>,
}

impl Painting {
    /// The mean of `of` over the painted texels round each.
    fn mean(&self, sigma: f32, of: impl Fn([f32; 3]) -> f32) -> Vec<f32> {
        let weight = Field::new(self.width, self.height, |i| self.painted[i] as u32 as f32).blurred(sigma);
        let sum = Field::new(self.width, self.height, |i| if self.painted[i] { of(self.colour[i]) } else { 0.0 }).blurred(sigma);
        sum.of.iter().zip(&weight.of).map(|(s, w)| s / w.max(1e-3)).collect()
    }

    fn looks(&self, sigma: f32) -> Looks {
        Looks {
            light: self.mean(sigma, light),
            rgb: [0, 1, 2].map(|k| self.mean(sigma, |c| c[k])),
            lavender: self.mean(sigma, |c| if c[0].min(c[2]) - c[1] > 0.05 && c[2] > 0.4 { 1.0 } else { 0.0 }),
        }
    }

    fn count(&self, of: &[bool]) -> usize {
        of.iter().filter(|m| **m).count()
    }

    /// The texels with TA's metal round them: its lavender in a cool grey neither dark nor white.
    fn glittering(&self) -> Vec<bool> {
        let l = self.looks(1.25);
        let score = |i: usize| {
            let [r, g, b] = [0, 1, 2].map(|k| l.rgb[k][i]);
            let (cool, warm) = (b - (r + g) / 2.0, r - g);
            rising(0.03, 0.13, l.lavender[i])
                * rising(0.33, 0.43, l.light[i]) * (1.0 - rising(0.76, 0.86, l.light[i]))
                * rising(-0.02, 0.03, cool) * (1.0 - rising(0.16, 0.2, cool))
                * rising(-0.09, -0.06, warm) * (1.0 - rising(0.03, 0.06, warm))
        };
        self.whole((0..self.painted.len()).map(|i| self.painted[i] && score(i) > 0.35).collect(), 0.008)
    }

    /// The texels lighter, greyer or cooler than the painting is along its rim.
    fn standing_out(&self) -> Vec<bool> {
        let l = self.looks(1.3);
        let within = |texels: usize| self.worn(texels);
        let (core, deep) = (within(3), within(5));
        let rim: Vec<usize> = (0..self.painted.len()).filter(|&i| self.painted[i] && !deep[i]).collect();
        let mean = |k: usize| rim.iter().map(|&i| l.rgb[k][i]).sum::<f32>() / rim.len().max(1) as f32;
        let rim = [mean(0), mean(1), mean(2)];
        let spread = |c: [f32; 3]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let cool = |c: [f32; 3]| c[2] - (c[0] + c[1]) / 2.0;
        let out: Vec<f32> = (0..self.painted.len()).map(|i| {
            let c = [0, 1, 2].map(|k| l.rgb[k][i]);
            light(c) - light(rim) + 0.6 * (spread(rim) - spread(c)) + 2.0 * (cool(c) - cool(rim)).max(0.0)
        }).collect();
        let within: Vec<f32> = (0..core.len()).filter(|&i| core[i]).map(|i| out[i]).collect();
        let (low, high) = within.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        // (All of it alike: nothing does.)
        if high - low < 0.04 { return vec![false; core.len()]; }
        let over = parted(&within);
        self.whole((0..core.len()).map(|i| core[i] && out[i] > over).collect(), 0.03)
    }

    /// The painted texels with nothing unpainted `texels` round them (across and down, a step at a time).
    fn worn(&self, texels: usize) -> Vec<bool> {
        let (w, h) = (self.width, self.height);
        let mut left = self.painted.clone();
        for _ in 0..texels {
            left = (0..w * h).map(|i| {
                let (x, y) = (i % w, i / w);
                left[i] && x > 0 && y > 0 && x + 1 < w && y + 1 < h && left[i - 1] && left[i + 1] && left[i - w] && left[i + w]
            }).collect();
        }
        left
    }

    /// `of` without its smallest pieces (specks of five texels, and those under this `share` of the largest) and the
    /// pinholes in the others.
    fn whole(&self, of: Vec<bool>, share: f32) -> Vec<bool> {
        let (piece, sizes) = self.pieces(&of);
        let least = (*sizes.iter().max().unwrap_or(&0) as f32 * share).max(6.0);
        let kept: Vec<bool> = piece.iter().map(|&p| p != 0 && sizes[p as usize] as f32 >= least).collect();
        // (What is painted round the metal is one piece or a few, and large.)
        let (piece, sizes) = self.pieces(&(0..kept.len()).map(|i| self.painted[i] && !kept[i]).collect::<Vec<bool>>());
        kept.iter().zip(&piece).zip(&self.edge()).map(|((kept, p), edge)| *kept || (*p != 0 && !edge && sizes[*p as usize] <= 14)).collect()
    }

    /// The stain's colour (linear) everywhere, told from what is painted round the `metal` and clear of it (its dither
    /// runs a texel over its `edge`): the mean of what lies near (within `sigmas`, in turn), and where there is none near
    /// of what lies farther. `like`: how like the metal each texel is (see `like_metal`), where that is known: specks of
    /// it, too small to count, colour no ground.
    fn stain(&self, metal: &[bool], edge: &[f32], sigmas: &[f32], like: Option<&[f32]>) -> Vec<[f32; 3]> {
        let all = self.painted.len();
        let mut ground = self.open((0..all).map(|i| self.painted[i] && !metal[i] && edge[i] < -1.2).collect());
        if let Some(like) = like {
            let clear: Vec<bool> = ground.iter().zip(like).map(|(ground, like)| *ground && !(*like > 0.3)).collect();
            if self.count(&clear) * 4 > self.count(&ground) { ground = clear; }
        }
        if self.count(&ground) < 8 { ground = (0..all).map(|i| self.painted[i] && !metal[i]).collect(); }
        if self.count(&ground) < 8 { ground.clone_from(&self.painted); }
        let mut stain = vec![[0.0f32; 3]; all];
        let mut told = vec![0.0f32; all];
        for &sigma in sigmas {
            let blurred = |of: &dyn Fn(usize) -> f32| Field::new(self.width, self.height, |i| if ground[i] { of(i) } else { 0.0 }).blurred(sigma).of;
            let weight = blurred(&|_| 1.0);
            let sums = [0, 1, 2].map(|k| blurred(&|i| linear(self.colour[i])[k]));
            for i in 0..all {
                let share = (1.0 - told[i]) * (weight[i] / 0.25).min(1.0);
                if share > 0.0 {
                    for k in 0..3 { stain[i][k] += share * sums[k][i] / weight[i]; }
                    told[i] += share;
                }
            }
        }
        for (c, told) in stain.iter_mut().zip(&told) { *c = c.map(|v| v / told.max(1e-6)); }
        stain
    }

    /// How far each painted texel's colour is on the way from the stain's to the metal's own (0 the one, 1 the other), as
    /// told by its heart; not told (NaN) where the two are much alike. None for metal without a heart.
    fn like_metal(&self, metal: &[bool], edge: &[f32], stain: &[[f32; 3]]) -> Option<Vec<f32>> {
        let heart: Vec<usize> = (0..metal.len()).filter(|&i| metal[i] && edge[i] > 0.7).collect();
        if heart.len() < 12 { return None; }
        let own = [0, 1, 2].map(|k| heart.iter().map(|&i| linear(self.colour[i])[k]).sum::<f32>() / heart.len() as f32);
        let seen = [0, 1, 2].map(|k| self.mean(0.9, |c| linear(c)[k]));
        Some((0..metal.len()).map(|i| {
            let way = [0, 1, 2].map(|k| own[k] - stain[i][k]);
            let long: f32 = way.iter().map(|v| v * v).sum();
            if !self.painted[i] || long < 0.012 { return f32::NAN; }
            (0..3).map(|k| (seen[k][i] - stain[i][k]) * way[k]).sum::<f32>() / long
        }).collect())
    }

    /// `metal` with its outline where the painting's colour is half-way from the stain's to the metal's own (`like`), as
    /// far as two texels from where it was told.
    fn settled(&self, metal: &[bool], edge: &[f32], like: &[f32]) -> Vec<bool> {
        let moved = (0..metal.len()).map(|i| if like[i].is_nan() || edge[i].abs() > 2.0 { metal[i] } else { like[i] > 0.5 }).collect();
        self.whole(moved, 0.008)
    }

    /// What of `of` hangs together with the painting's own rim: no hole within the metal.
    fn open(&self, of: Vec<bool>) -> Vec<bool> {
        let (piece, sizes) = self.pieces(&of);
        let mut open = vec![false; sizes.len()];
        for (piece, edge) in piece.iter().zip(&self.edge()) { open[*piece as usize] |= *piece != 0 && *edge; }
        piece.iter().map(|&p| open[p as usize]).collect()
    }

    /// The painted texels beside unpainted ones.
    fn edge(&self) -> Vec<bool> {
        let deep = self.worn(1);
        self.painted.iter().zip(&deep).map(|(painted, deep)| *painted && !deep).collect()
    }

    /// Which piece of `of` each texel is in (numbered from 1; 0 in none), and how many texels each has.
    fn pieces(&self, of: &[bool]) -> (Vec<u32>, Vec<usize>) {
        let w = self.width;
        let mut piece = vec![0u32; of.len()];
        let mut sizes = vec![0usize];
        for start in 0..of.len() {
            if !of[start] || piece[start] != 0 { continue; }
            let number = sizes.len() as u32;
            let mut open = vec![start];
            piece[start] = number;
            let mut size = 0;
            while let Some(i) = open.pop() {
                size += 1;
                // (The room round the painting is in none: a step from any that is stays on it.)
                for j in [i - 1, i + 1, i - w, i + w] {
                    if of[j] && piece[j] == 0 {
                        piece[j] = number;
                        open.push(j);
                    }
                }
            }
            sizes.push(size);
        }
        (piece, sizes)
    }
}

fn linear(c: [f32; 3]) -> [f32; 3] {
    c.map(crate::util::srgb_to_linear)
}

fn light(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.55 * c[1] + 0.15 * c[2]
}

/// The value that parts `values` in two best (Otsu's: the two means as far apart as can be).
fn parted(values: &[f32]) -> f32 {
    const BINS: usize = 64;
    let (low, high) = values.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    if high <= low { return high; }
    let mut bins = [0.0f32; BINS];
    for v in values { bins[(((v - low) / (high - low) * BINS as f32) as usize).min(BINS - 1)] += 1.0 / values.len() as f32; }
    let middle = |k: usize| low + (k as f32 + 0.5) / BINS as f32 * (high - low);
    let whole: f32 = bins.iter().enumerate().map(|(k, b)| b * middle(k)).sum();
    let (mut weight, mut sum, mut best) = (0.0, 0.0, (0.0, high));
    for (k, b) in bins.iter().enumerate() {
        (weight, sum) = (weight + b, sum + b * middle(k));
        if weight > 1e-6 && weight < 1.0 - 1e-6 {
            let apart = (whole * weight - sum).powi(2) / (weight * (1.0 - weight));
            if apart > best.0 { best = (apart, low + (k as f32 + 1.0) / BINS as f32 * (high - low)); }
        }
    }
    best.1
}

/// How far each texel's middle lies within the outline of `of`, drawn smooth (less than none outside it), as far as
/// [`SPREAD`].
fn distances(width: usize, height: usize, of: &[bool]) -> Vec<f32> {
    // (Over a little under a half: arms two texels wide hold together.)
    const OUTLINE: f32 = 0.43;
    let smooth = Field::new(width, height, |i| of[i] as u32 as f32).blurred(1.0).of;
    let mut far = vec![SPREAD; width * height];
    let mut near = |a: [f32; 2], b: [f32; 2]| {
        let bounds = |k: usize, most: usize| {
            let (low, high) = (a[k].min(b[k]) - SPREAD, a[k].max(b[k]) + SPREAD);
            (low.floor().max(0.0) as usize, (high.ceil().max(0.0) as usize).min(most - 1))
        };
        let ((x0, x1), (y0, y1)) = (bounds(0, width), bounds(1, height));
        let along = [b[0] - a[0], b[1] - a[1]];
        let long = (along[0] * along[0] + along[1] * along[1]).max(1e-9);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let to = [x as f32 - a[0], y as f32 - a[1]];
                let t = ((to[0] * along[0] + to[1] * along[1]) / long).clamp(0.0, 1.0);
                let d = (to[0] - along[0] * t).hypot(to[1] - along[1] * t);
                let known = &mut far[y * width + x];
                *known = known.min(d);
            }
        }
    };
    for y in 0..height - 1 {
        for x in 0..width - 1 {
            // (Round the square between four texels' middles: where the outline crosses its sides.)
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let v = corners.map(|(x, y)| smooth[y * width + x] - OUTLINE);
            let mut crossings = [[0.0f32; 2]; 4];
            let mut n = 0;
            for k in 0..4 {
                let (a, b) = (v[k], v[(k + 1) % 4]);
                if (a > 0.0) != (b > 0.0) {
                    let t = a / (a - b);
                    let (p, q) = (corners[k], corners[(k + 1) % 4]);
                    crossings[n] = [p.0 as f32 + (q.0 as f32 - p.0 as f32) * t, p.1 as f32 + (q.1 as f32 - p.1 as f32) * t];
                    n += 1;
                }
            }
            match n {
                2 => near(crossings[0], crossings[1]),
                4 => { near(crossings[0], crossings[1]); near(crossings[2], crossings[3]); }
                _ => {}
            }
        }
    }
    far.iter().zip(&smooth).map(|(d, s)| if *s > OUTLINE { *d } else { -d }).collect()
}

/// A deposit's painting (RGBA, transparent where nothing is painted) told apart, `origin` being where on it the deposit
/// is on the ground. None for a painting with nothing on it, or next to nothing (Mars's glyphs: a texel in two corners;
/// they are painted on the maps themselves).
pub fn assay(width: usize, height: usize, rgba: &[u8], origin: [f32; 2]) -> Option<Assay> {
    let (w, h) = (width + 2 * MARGIN, height + 2 * MARGIN);
    let mut p = Painting { width: w, height: h, painted: vec![false; w * h], colour: vec![[0.0; 3]; w * h] };
    for (i, texel) in rgba.as_chunks::<4>().0.iter().enumerate().take(width * height) {
        if texel[3] > 127 {
            let at = (i / width + MARGIN) * w + i % width + MARGIN;
            p.painted[at] = true;
            p.colour[at] = [0, 1, 2].map(|k| texel[k] as f32 / 255.0);
        }
    }
    let painted = p.count(&p.painted);
    if painted < 16 { return None; }

    let least = (painted as f32 * 0.04) as usize;
    let mut metal = p.glittering();
    if p.count(&metal) < least { metal = p.standing_out(); }
    // (A painting all of one colour, say: its middle.)
    if p.count(&metal) < least.max(1) {
        let mut texels = 3;
        metal = p.worn(texels);
        while p.count(&metal) > painted / 3 { texels += 1; metal = p.worn(texels); }
        if p.count(&metal) == 0 { metal = p.painted.clone(); }
    }

    // Its outline and the stain round it; and with those, where between the two their colours meet.
    // (The stain's light and shade as near as they are painted, its hue from farther round: TA's dither is of every
    // colour, which the eye takes in as one.)
    let mut edge = distances(w, h, &metal);
    const NEAR: [f32; 4] = [1.4, 3.5, 9.0, 30.0];
    let mut stain = p.stain(&metal, &edge, &NEAR, None);
    let mut specks = None;
    if let Some(like) = p.like_metal(&metal, &edge, &stain) {
        metal = p.settled(&metal, &edge, &like);
        edge = distances(w, h, &metal);
        // (Told against what lies a few texels round: a speck is its own next neighbour.)
        specks = p.like_metal(&metal, &edge, &p.stain(&metal, &edge, &NEAR[1..], None));
        stain = p.stain(&metal, &edge, &NEAR, specks.as_deref());
    }
    for (near, round) in stain.iter_mut().zip(&p.stain(&metal, &edge, &[4.5, 30.0], specks.as_deref())) {
        *near = round.map(|v| v * light(*near) / light(*round).max(1e-4));
    }

    let painting = distances(w, h, &p.painted);
    // (As the eye tells them apart: by their roots.)
    let root = |c: [f32; 3]| c.map(f32::sqrt);
    let rim: Vec<usize> = (0..w * h).filter(|&i| p.painted[i] && painting[i] < 3.0 && edge[i] < -1.2).collect();
    let rim = [0, 1, 2].map(|k| rim.iter().map(|&i| root(stain[i])[k]).sum::<f32>() / rim.len().max(1) as f32);
    let unlike_rim = stain.iter().map(|&c| rising(0.03, 0.15, (0..3).map(|k| (root(c)[k] - rim[k]).abs()).fold(0.0, f32::max))).collect();

    // The metal's own light and shade.
    let texels: Vec<usize> = (0..w * h).filter(|&i| metal[i]).collect();
    let mean = [0, 1, 2].map(|k| texels.iter().map(|&i| linear(p.colour[i])[k]).sum::<f32>() / texels.len().max(1) as f32);
    let mut glitter = vec![[1.0f32; 3]; w * h];
    for &i in &texels {
        let c = linear(p.colour[i]);
        glitter[i] = [0, 1, 2].map(|k| (c[k] / mean[k].max(1e-3)).clamp(0.15, 3.0));
    }
    Some(Assay {
        width: w,
        height: h,
        origin: [origin[0] + MARGIN as f32, origin[1] + MARGIN as f32],
        area: texels.len() as f32,
        painted: painting,
        metal: edge,
        stain,
        unlike_rim,
        glitter,
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A painting as TA painted them: metal's glitter where `metal` says, `ground` round it (dithered), in a round of
    /// `radius` texels.
    pub fn painted(side: usize, radius: f32, ground: [u8; 3], metal: impl Fn(f32, f32) -> bool) -> Vec<u8> {
        // (TA's own few: steel, greys, lavender, white.)
        const METAL: [[u8; 3]; 8] = [[107, 143, 163], [131, 131, 131], [187, 147, 195], [155, 203, 223], [119, 75, 143], [171, 171, 171], [187, 159, 223], [231, 199, 235]];
        let middle = side as f32 / 2.0;
        let mut out = Vec::with_capacity(side * side * 4);
        for i in 0..side * side {
            let (x, y) = ((i % side) as f32 + 0.5 - middle, (i / side) as f32 + 0.5 - middle);
            // (As even as a dither is, and in no stripes.)
            let roll = (i as u32 ^ (i as u32 >> 7)).wrapping_mul(0x7feb_352d);
            let roll = (roll ^ (roll >> 15)).wrapping_mul(0x846c_a68b) >> 16;
            if x.hypot(y) > radius { out.extend([0; 4]); continue; }
            let c = if metal(x, y) { METAL[roll as usize % METAL.len()] } else { ground.map(|v| v.saturating_add((roll % 24) as u8)) };
            out.extend([c[0], c[1], c[2], 255]);
        }
        out
    }

    /// Whatever the ground's colour, the metal is told from it: nearly all of it, and hardly anything else.
    #[test]
    fn metal_is_told_from_every_ground() {
        let star = |x: f32, y: f32| x.hypot(y) < 9.0 || (x.abs() < 3.0 && y.abs() < 20.0);
        // (Grass, rust, sand, moon, ice, crystal, lava rock.)
        for ground in [[20, 60, 10], [110, 40, 20], [200, 185, 140], [110, 110, 100], [20, 40, 70], [80, 40, 100], [30, 20, 18]] {
            let a = assay(60, 60, &painted(60, 28.0, ground, star), [30.0, 30.0]).expect("something is painted");
            let (mut right, mut wrong, mut all) = (0, 0, 0);
            for i in 0..a.width * a.height {
                let (x, y) = ((i % a.width) as f32 + 0.5 - a.origin[0], (i / a.width) as f32 + 0.5 - a.origin[1]);
                let is = star(x, y);
                all += is as u32;
                right += (is && a.metal[i] > 0.0) as u32;
                wrong += (!is && a.metal[i] > 1.0) as u32;
            }
            assert!(right * 100 >= all * 75, "{ground:?}: {right} of {all}");
            assert!(wrong * 100 <= all * 10, "{ground:?}: {wrong} beside {all}");
            // The stain under the metal is the ground's colour, not the metal's.
            let middle = a.stain[a.origin[1] as usize * a.width + a.origin[0] as usize].map(|v| crate::util::linear_to_srgb(v) as i32);
            assert!((0..3).all(|k| (middle[k] - ground[k] as i32 - 11).abs() < 14), "{ground:?}: {middle:?}");
        }
    }

    /// The installed game's deposits (and those of the mod `TA_TEST_MOD=<mod folder>`), each as painted, its metal's
    /// outline over it, the stain without the metal, and the bed, pictured into `TA_ORE_OUT` (`TA_ORE_NAMES=a,b`: those
    /// whose names begin so).
    #[test]
    #[ignore = "requires the locally installed original game"]
    fn installed_deposits_told_apart() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let module = std::env::var("TA_TEST_MOD").ok().map(|dir| ta_vfs::mods::read_mod(std::path::Path::new(&dir)).unwrap().expect("a mod's folder"));
        let vfs = ta_vfs::mods::mount(Some(&root), None, &module.iter().collect::<Vec<_>>(), &|m| m.manifest.id.clone()).vfs;
        let palette = ta_formats::image::Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let wanted = std::env::var("TA_ORE_NAMES").unwrap_or_default().to_ascii_lowercase();
        let mut found = std::collections::BTreeMap::new();
        for path in vfs.list("features", Some("tdf"), true) {
            let doc = ta_formats::tdf::parse_bytes(&vfs.read(&path).unwrap());
            for s in &doc.sections {
                let said = |key: &str| s.get(key).unwrap_or("").trim().to_ascii_lowercase();
                let number = |key: &str| said(key).parse::<f32>().unwrap_or(0.0);
                let deposit = said("category") == "metal" || number("metal") > 0.0 && number("indestructible") > 0.0 && number("height") <= 8.0;
                let name = s.name.to_ascii_lowercase();
                if deposit && wanted.split(',').any(|w| name.starts_with(w)) { found.insert(name, (said("filename"), said("seqname"))); }
            }
        }
        const ACROSS: usize = 4;
        const SCALE: u32 = 3;
        let mut row: Vec<image::RgbImage> = Vec::new();
        let mut sheet = 0;
        let mut save = |row: &mut Vec<image::RgbImage>| {
            let Some(out) = std::env::var_os("TA_ORE_OUT").filter(|_| !row.is_empty()) else { return row.clear() };
            let (w, h) = (row.iter().map(|p| p.width()).max().unwrap(), row.iter().map(|p| p.height()).max().unwrap());
            let mut all = image::RgbImage::from_pixel((w + 6) * ACROSS as u32, (h + 6) * row.len().div_ceil(ACROSS) as u32, image::Rgb([24, 24, 24]));
            for (k, p) in row.iter().enumerate() { image::imageops::replace(&mut all, p, ((k % ACROSS) as u32 * (w + 6)).into(), ((k / ACROSS) as u32 * (h + 6)).into()); }
            all.save(std::path::Path::new(&out).join(format!("deposits_{sheet}.png"))).unwrap();
            sheet += 1;
            row.clear();
        };
        let mut gafs = std::collections::HashMap::new();
        for (name, (file, sequence)) in &found {
            let gaf = gafs.entry(file.clone()).or_insert_with(|| vfs.read_opt(&format!("anims/{file}.gaf")).and_then(|b| ta_formats::gaf::Gaf::parse(&b).ok()));
            let Some(frame) = gaf.as_ref().and_then(|g| g.entry(sequence)?.frames.first()) else { println!("{name}: no picture"); continue };
            let (w, h) = (frame.image.width as usize, frame.image.height as usize);
            let rgba: Vec<u8> = frame.image.pixels.iter().zip(&frame.image.opaque).flat_map(|(&p, &on)| if on { palette.rgba(p) } else { [0; 4] }).collect();
            let start = std::time::Instant::now();
            let Some(a) = assay(w, h, &rgba, [frame.origin_x as f32, frame.origin_y as f32]) else { println!("{name}: nothing painted"); continue };
            let lode = super::super::grow(&a, 1);
            println!("{name}: {w} × {h}, metal {:.0}, {} faces, {:.1?}", a.area, lode.vertices.len() / 4, start.elapsed());
            let mut p = image::RgbImage::from_pixel(a.width as u32 * SCALE * 3, a.height as u32 * SCALE, image::Rgb([40, 40, 44]));
            let shown = |c: [f32; 3]| image::Rgb(c.map(crate::util::linear_to_srgb));
            for (x, y, pixel) in p.enumerate_pixels_mut() {
                let (panel, x, y) = (x / (a.width as u32 * SCALE), x / SCALE % a.width as u32, y / SCALE);
                let i = (y * a.width as u32 + x) as usize;
                let on = x as usize >= MARGIN && y as usize >= MARGIN && (x as usize) < MARGIN + w && (y as usize) < MARGIN + h;
                let own = if on { (y as usize - MARGIN) * w + x as usize - MARGIN } else { 0 };
                let painted = on && rgba[own * 4 + 3] > 0;
                let own = [rgba[own * 4], rgba[own * 4 + 1], rgba[own * 4 + 2]];
                match panel {
                    0 | 1 if !painted => {}
                    0 => *pixel = image::Rgb(own),
                    1 => *pixel = if a.metal[i] > 0.0 { image::Rgb(own) } else { image::Rgb([(own[0] / 4).max(20), own[1] / 4, own[2] / 4]) },
                    _ if a.painted[i] < 0.0 => {}
                    _ => *pixel = if a.metal[i] > 0.0 { shown(a.glitter[i].map(|v| v * 0.3)) } else { shown(a.stain[i]) },
                }
            }
            row.push(p);
            if row.len() == ACROSS * 6 { save(&mut row); }
        }
        save(&mut row);
    }

    /// Metal painted through water has none of its lavender: it is what is lighter and greyer than the rim.
    #[test]
    fn metal_under_water_stands_out_from_its_rim() {
        let mut painting = painted(60, 28.0, [10, 50, 110], |_, _| false);
        for (i, texel) in painting.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = ((i % 60) as f32 - 29.5, (i / 60) as f32 - 29.5);
            if x.hypot(y) < 10.0 { *texel = [90, 130, 160, 255]; }
        }
        let a = assay(60, 60, &painting, [30.0, 30.0]).unwrap();
        assert!((a.area - 314.0).abs() < 60.0, "{}", a.area);
        assert!(a.metal[a.origin[1] as usize * a.width + a.origin[0] as usize] > 6.0);
    }

    /// Paintings with nothing to tell apart still come to something, and those with next to nothing on them to nothing.
    #[test]
    fn a_plain_painting_has_metal_in_its_middle() {
        let plain: Vec<u8> = [120u8, 90, 60, 255].repeat(40 * 40);
        let a = assay(40, 40, &plain, [20.0, 20.0]).unwrap();
        assert!(a.area > 0.0 && a.area < 40.0 * 40.0 * 0.4, "{}", a.area);
        assert!(assay(8, 8, &[0; 8 * 8 * 4], [4.0, 4.0]).is_none());
        let mut dot = vec![0u8; 5 * 5 * 4];
        dot[4 * 12..4 * 13].copy_from_slice(&[200, 200, 200, 255]);
        assert!(assay(5, 5, &dot, [2.0, 2.0]).is_none());
        // (As small as one may be.)
        assert!(assay(4, 4, &[200u8; 4 * 4 * 4], [2.0, 2.0]).is_some_and(|a| a.area > 0.0));
    }

    /// Distances are a circle's own, within and without.
    #[test]
    fn distances_are_a_circles() {
        let of: Vec<bool> = (0..40 * 40).map(|i| ((i % 40) as f32 - 20.0).hypot((i / 40) as f32 - 20.0) <= 10.0).collect();
        let d = distances(40, 40, &of);
        for (x, y) in [(20, 20), (20, 12), (27, 20), (20, 33), (30, 30)] {
            let want = (10.35 - ((x as f32) - 20.0).hypot(y as f32 - 20.0)).clamp(-SPREAD, SPREAD);
            assert!((d[y * 40 + x] - want).abs() < 0.6, "{x},{y}: {} for {want}", d[y * 40 + x]);
        }
    }
}
