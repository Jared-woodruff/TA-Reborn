//! Small DSP building blocks shared by the mixer and the music decoder threads.

/// A gain ramp measured in samples, independent of device callback boundaries.
pub(crate) struct GainRamp {
    value: f32,
    target: f32,
    step: f32,
    remaining: u32,
}

impl GainRamp {
    pub(crate) fn new(value: f32) -> Self {
        Self { value, target: value, step: 0.0, remaining: 0 }
    }

    pub(crate) fn set(&mut self, target: f32, frames: u32) {
        if self.target == target { return; }
        self.target = target;
        self.remaining = frames.max(1);
        self.step = (target - self.value) / self.remaining as f32;
    }

    /// Whether it rests at `value`, on its way nowhere else.
    pub(crate) fn is_at(&self, value: f32) -> bool {
        self.remaining == 0 && self.value == value
    }

    #[inline]
    pub(crate) fn next(&mut self) -> f32 {
        if self.remaining != 0 {
            self.remaining -= 1;
            self.value = if self.remaining == 0 { self.target } else { self.value + self.step };
        }
        self.value
    }
}

/// 4-point, 3rd-order Hermite (Catmull-Rom) interpolation between `x1` (t = 0) and `x2` (t = 1).
///
/// Good enough to upsample TA's 11 kHz effects to the device rate without the zipper and
/// aliasing artefacts of nearest-sample playback, and cheap enough for dozens of voices.
#[inline]
pub(crate) fn hermite(x0: f32, x1: f32, x2: f32, x3: f32, t: f32) -> f32 {
    let c1 = 0.5 * (x2 - x0);
    let c2 = x0 - 2.5 * x1 + 2.0 * x2 - 0.5 * x3;
    let c3 = 0.5 * (x3 - x0) + 1.5 * (x1 - x2);
    ((c3 * t + c2) * t + c1) * t + x1
}

/// Streaming sample-rate converter for stereo frames (cubic Hermite).
pub(crate) struct StereoResampler {
    /// Input frames advanced per output frame.
    step: f64,
    /// Read position in `history` (always >= 1 so one frame of look-behind exists).
    pos: f64,
    history: Vec<[f32; 2]>,
    passthrough: bool,
}

impl StereoResampler {
    pub(crate) fn new(input_rate: u32, output_rate: u32) -> StereoResampler {
        // (Never a step of 0: it would never move on. Decoders refuse such rates.)
        StereoResampler {
            step: input_rate.max(1) as f64 / output_rate.max(1) as f64,
            pos: 1.0,
            // One frame of leading silence provides the look-behind for the first real frame.
            history: vec![[0.0; 2]],
            passthrough: input_rate == output_rate,
        }
    }

    /// Converts `input`, appending the produced frames to `out`.
    pub(crate) fn process(&mut self, input: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
        if self.passthrough {
            out.extend_from_slice(input);
            return;
        }
        self.history.extend_from_slice(input);
        loop {
            let i = self.pos as usize;
            if i + 2 >= self.history.len() {
                break;
            }
            let t = (self.pos - i as f64) as f32;
            let [a, b, c, d] = [self.history[i - 1], self.history[i], self.history[i + 1], self.history[i + 2]];
            out.push([hermite(a[0], b[0], c[0], d[0], t), hermite(a[1], b[1], c[1], d[1], t)]);
            self.pos += self.step;
        }
        // Keep the frame before the read position; everything older is consumed.
        let keep_from = (self.pos as usize - 1).min(self.history.len());
        self.history.drain(..keep_from);
        self.pos -= keep_from as f64;
    }

    /// Emits the frames still held back for look-ahead (pads with silence).
    pub(crate) fn finish(&mut self, out: &mut Vec<[f32; 2]>) {
        if !self.passthrough {
            self.process(&[[0.0; 2]; 2], out);
        }
    }
}

/// Peak limiter for the master bus: instant attack (the output never exceeds the threshold),
/// exponential release. Only engages when many loud sounds pile up.
pub(crate) struct Limiter {
    gain: f32,
    release: f32,
    threshold: f32,
}

impl Limiter {
    pub(crate) fn new(sample_rate: u32) -> Limiter {
        let release_seconds = 0.15;
        let release = 1.0 - (-1.0 / (release_seconds * sample_rate.max(1) as f32)).exp();
        Limiter { gain: 1.0, release, threshold: 0.97 }
    }

    /// Current gain reduction factor (1 = none).
    pub(crate) fn gain(&self) -> f32 {
        self.gain
    }

    #[inline]
    pub(crate) fn process(&mut self, frame: &mut [f32; 2]) {
        let peak = frame[0].abs().max(frame[1].abs());
        let needed = if peak > self.threshold { self.threshold / peak } else { 1.0 };
        self.gain = (self.gain + (1.0 - self.gain) * self.release).min(needed);
        frame[0] *= self.gain;
        frame[1] *= self.gain;
    }
}

/// The coefficient a one-pole low-pass cutting off above `hertz` has at `rate` frames a second
/// (0 where `hertz` is 0: no filter).
pub(crate) fn lowpass(hertz: f32, rate: f32) -> f32 {
    if hertz <= 0.0 || rate <= 0.0 {
        return 0.0;
    }
    1.0 - (-std::f32::consts::TAU * hertz / rate).exp()
}

/// The world as heard from inside a unit, close by: its lows and its highs lifted, as a sound's are
/// the nearer it is.
pub(crate) struct Hull {
    /// How far the player is in: 0 (outside, nothing changed) to 1.
    closed: GainRamp,
    ramp_frames: u32,
    /// The coefficients of the lows' band (above `RUMBLE`, below `LOWS`) and of where the highs start.
    rumble: f32,
    lows: f32,
    highs: f32,
    /// Each channel's filters: the rumble's, the lows' and what is under the highs.
    state: [[f32; 3]; 2],
}

impl Hull {
    /// The lows lifted: from `RUMBLE` hertz (TA's 8-bit sounds sit off centre, which lifted with
    /// them would thump at each start and end) to `LOWS`, by `LOWS_LIFT` more than they are.
    const RUMBLE: f32 = 30.0;
    const LOWS: f32 = 170.0;
    const LOWS_LIFT: f32 = 2.0;
    /// The highs lifted, above this many hertz, by `HIGHS_LIFT` more than they are.
    const HIGHS: f32 = 2000.0;
    const HIGHS_LIFT: f32 = 1.2;
    /// Seconds it takes to come close, and to go.
    const CLOSING: f32 = 0.3;

    pub(crate) fn new(sample_rate: u32) -> Hull {
        let rate = sample_rate.max(1) as f32;
        Hull {
            closed: GainRamp::new(0.0),
            ramp_frames: Self::ramp_frames(sample_rate),
            rumble: lowpass(Self::RUMBLE, rate),
            lows: lowpass(Self::LOWS, rate),
            highs: lowpass(Self::HIGHS, rate),
            state: [[0.0; 3]; 2],
        }
    }

    pub(crate) fn ramp_frames(sample_rate: u32) -> u32 {
        (Self::CLOSING * sample_rate as f32) as u32
    }

    pub(crate) fn close(&mut self, closed: bool) {
        self.closed.set(if closed { 1.0 } else { 0.0 }, self.ramp_frames);
    }

    /// Filters interleaved stereo frames in place (as they are, while the player is outside).
    pub(crate) fn process(&mut self, stereo: &mut [f32]) {
        if self.closed.is_at(0.0) {
            // (In again, it starts from silence: nothing of the last ride is left in it.)
            self.state = [[0.0; 3]; 2];
            return;
        }
        for frame in stereo.as_chunks_mut::<2>().0 {
            let closed = self.closed.next();
            for (x, s) in frame.iter_mut().zip(self.state.iter_mut()) {
                s[0] += self.rumble * (*x - s[0]);
                s[1] += self.lows * (*x - s[1]);
                s[2] += self.highs * (*x - s[2]);
                *x += closed * (Self::LOWS_LIFT * (s[1] - s[0]) + Self::HIGHS_LIFT * (*x - s[2]));
            }
        }
    }
}

/// How near a sound of the world is heard from inside a unit, on top of what [`Hull`] does to them
/// all: the air between takes its highs, nearness gives it body, and the player's own gun has the most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tone {
    /// The coefficient of the air's low-pass (1: nothing taken).
    pub air: f32,
    /// The lows lifted, by this much more than they are, in the bang a sound begins with.
    pub body: f32,
    /// How loud the sound rings on once its bang is over (1: as loud as it is).
    pub ring: f32,
}

impl Tone {
    /// As it is.
    pub(crate) const PLAIN: Tone = Tone { air: 1.0, body: 0.0, ring: 1.0 };
    /// Nearer than this (in half view widths) the air takes nothing; at `FAR` nothing is heard.
    const NEAR: f32 = 0.25;
    const FAR: f32 = 2.0;
    /// Where the air cuts a sound off, in hertz, at `NEAR` (above all TA's sounds hold) and at `FAR`.
    const OPEN: f32 = 9000.0;
    const DULL: f32 = 600.0;
    /// The lows lifted right beside the player, and in the player's own gun as its weight goes to 1.
    const NEAR_BODY: f32 = 0.5;
    const OWN_BODY: f32 = 2.4;
    /// How loud the player's own gun rings on after its bang: about as loud as from outside, the
    /// hull's lift and all. (TA's cannon sounds rumble on for two seconds; lifted as the bang is,
    /// they ran from one shot into the next.)
    const OWN_RING: f32 = 0.5;

    /// A sound's `away` half view widths from the player's ears, or the player's own gun's, of
    /// this `weight` (0 to 1).
    pub(crate) fn heard(away: f32, weight: Option<f32>, rate: f32) -> Tone {
        if let Some(w) = weight {
            let w = if w.is_finite() { w.clamp(0.0, 1.0) } else { 0.0 };
            let body = Self::NEAR_BODY + (Self::OWN_BODY - Self::NEAR_BODY) * w;
            return Tone { air: 1.0, body, ring: Self::OWN_RING };
        }
        let far = ((away - Self::NEAR) / (Self::FAR - Self::NEAR)).clamp(0.0, 1.0);
        let air = if far > 0.0 { lowpass(Self::OPEN * (Self::DULL / Self::OPEN).powf(far), rate) } else { 1.0 };
        Tone { air, body: Self::NEAR_BODY * (1.0 - far), ring: 1.0 }
    }
}

/// Gives one sound its [`Tone`], easing from one to the next.
pub(crate) struct ToneFilter {
    air: GainRamp,
    body: GainRamp,
    ring: GainRamp,
    /// How much of the bang is left, 1 to 0: whole for `hold` frames more, then `fade` of it left a frame.
    bang: f32,
    hold: u32,
    fade: f32,
    rumble: f32,
    lows: f32,
    /// Each channel's: the air's two poles, the rumble's and the lows'.
    state: [[f32; 4]; 2],
}

impl ToneFilter {
    /// The lows lifted, in hertz (from `Hull::RUMBLE`): lower than the hull's, for the weight under them.
    const LOWS: f32 = 110.0;

    /// Seconds a sound's bang lasts, and those it then takes to fade to about a third.
    const BANG: f32 = 0.15;
    const FADE: f32 = 0.2;

    /// For a sound begun `age` frames ago (`None`: a loop, which is all bang and never rings out).
    pub(crate) fn new(tone: Tone, sample_rate: u32, age: Option<u32>) -> ToneFilter {
        let rate = sample_rate.max(1) as f32;
        let (hold, faded) = ((Self::BANG * rate) as u32, Self::FADE * rate);
        let fade = if age.is_some() { (-1.0 / faded).exp() } else { 1.0 };
        let age = age.unwrap_or(0);
        ToneFilter {
            air: GainRamp::new(tone.air),
            body: GainRamp::new(tone.body),
            ring: GainRamp::new(tone.ring),
            bang: (-(age.saturating_sub(hold) as f32) / faded).exp(),
            hold: hold.saturating_sub(age),
            fade,
            rumble: lowpass(Hull::RUMBLE, rate),
            lows: lowpass(Self::LOWS, rate),
            state: [[0.0; 4]; 2],
        }
    }

    pub(crate) fn set(&mut self, tone: Tone, frames: u32) {
        self.air.set(tone.air, frames);
        self.body.set(tone.body, frames);
        self.ring.set(tone.ring, frames);
    }

    #[inline]
    pub(crate) fn process(&mut self, frame: [&mut f32; 2]) {
        if self.hold > 0 {
            self.hold -= 1;
        } else {
            self.bang = if self.bang > 1e-4 { self.bang * self.fade } else { 0.0 };
        }
        if self.air.is_at(1.0) && self.body.is_at(0.0) && self.ring.is_at(1.0) {
            // (Where the sound is, for the filters to go on from without a click.)
            for (x, s) in frame.into_iter().zip(self.state.iter_mut()) { *s = [*x; 4]; }
            return;
        }
        let (air, body, ring) = (self.air.next(), self.body.next() * self.bang, self.ring.next());
        let level = ring + (1.0 - ring) * self.bang;
        for (x, s) in frame.into_iter().zip(self.state.iter_mut()) {
            s[0] += air * (*x - s[0]);
            s[1] += air * (s[0] - s[1]);
            s[2] += self.rumble * (s[1] - s[2]);
            s[3] += self.lows * (s[1] - s[3]);
            *x = level * (s[1] + body * (s[3] - s[2]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How loud a tone of `freq` hertz is inside, against how loud it is outside.
    fn through(hull: &mut Hull, freq: f32) -> f32 {
        let level = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let outside: Vec<f32> = sine(48_000, freq, 48_000).iter().flat_map(|f| [f[0], f[0]]).collect();
        let mut inside = outside.clone();
        hull.process(&mut inside);
        level(&inside[48_000..]) / level(&outside[48_000..])
    }

    #[test]
    fn inside_a_hull_the_lows_and_the_highs_are_lifted() {
        let mut hull = Hull::new(48_000);
        assert_eq!(through(&mut hull, 4_000.0), 1.0, "open: as it is outside");
        hull.close(true);
        let (low, high) = (through(&mut hull, 90.0), through(&mut hull, 4_000.0));
        assert!(low > 1.8, "the lows felt: {low}");
        assert!(high > 1.6, "the highs too: {high}");
        let middle = through(&mut hull, 700.0);
        assert!(middle > 0.9 && middle < 1.5, "the middle about as it was: {middle}");
        // Steadily off centre, a sound is not lifted.
        let mut off = vec![0.5; 96_000];
        hull.process(&mut off);
        assert!(off[95_000] < 0.51, "{}", off[95_000]);
        hull.close(false);
        through(&mut hull, 90.0);
        assert_eq!(through(&mut hull, 90.0), 1.0, "open again: as it is outside");
    }

    #[test]
    fn a_hull_closes_and_opens_without_a_click() {
        let mut hull = Hull::new(48_000);
        let mut tone: Vec<f32> = sine(48_000, 100.0, 48_000).iter().flat_map(|f| [f[0], f[0]]).collect();
        let steepest = |x: &[f32]| x.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        let before = steepest(&tone);
        for (i, block) in tone.chunks_mut(960).enumerate() {
            if i % 25 == 0 { hull.close(i % 50 == 0); }
            hull.process(block);
        }
        assert!(steepest(&tone) < before * 4.0, "no step in the wave");
    }

    #[test]
    fn hermite_passes_through_samples_and_lines() {
        assert_eq!(hermite(1.0, 2.0, 3.0, 4.0, 0.0), 2.0);
        assert_eq!(hermite(1.0, 2.0, 3.0, 4.0, 1.0), 3.0);
        assert!((hermite(1.0, 2.0, 3.0, 4.0, 0.25) - 2.25).abs() < 1e-6);
    }

    fn sine(rate: u32, freq: f32, frames: usize) -> Vec<[f32; 2]> {
        (0..frames)
            .map(|i| {
                let s = (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin();
                [s, -s]
            })
            .collect()
    }

    #[test]
    fn resampler_preserves_length_and_tone_across_chunks() {
        let input = sine(44_100, 1000.0, 44_100);
        let mut rs = StereoResampler::new(44_100, 48_000);
        let mut out = Vec::new();
        for chunk in input.chunks(1152) {
            rs.process(chunk, &mut out);
        }
        rs.finish(&mut out);
        assert!((out.len() as i64 - 48_000).abs() <= 2, "{} frames", out.len());
        // Compare with the ideal 1 kHz sine at 48 kHz.
        let ideal = sine(48_000, 1000.0, out.len());
        let err: f32 =
            out[10..47_000].iter().zip(&ideal[10..47_000]).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
        assert!(err < 0.01, "max error {err}");
        assert!(out.iter().all(|f| (f[0] + f[1]).abs() < 1e-6), "channels stay independent");
    }

    #[test]
    fn passthrough_copies() {
        let input = sine(48_000, 440.0, 100);
        let mut rs = StereoResampler::new(48_000, 48_000);
        let mut out = Vec::new();
        rs.process(&input, &mut out);
        rs.finish(&mut out);
        assert_eq!(out, input);
    }

    #[test]
    fn limiter_bounds_output_and_recovers() {
        let mut lim = Limiter::new(48_000);
        let mut loud = [3.0, -2.0];
        lim.process(&mut loud);
        assert!(loud[0].abs() <= 0.97 + 1e-6 && loud[1].abs() <= 0.97);
        for _ in 0..48_000 {
            let mut quiet = [0.1, 0.1];
            lim.process(&mut quiet);
        }
        assert!(lim.gain() > 0.99);
    }
}
