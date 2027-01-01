// The clouds over the lands as the eye falls through them at the end (orbit.rs, `Shot::clouds`).

// The deck of cloud over the lands, in its own measure: its heaps stand on a level foot (0) about as high
// as 1, and thin out under it. The eye comes from so far over the foot, ends so far under it, and has gone
// so far on over the ground by then. Under it hang so many thin sheets of shreds, so far apart. Inside,
// where nobody can tell, the eye bends down to the ground by so much.
const DECK_OVER = 5.4;
const DECK_UNDER = -5.6;
const DECK_ON = 14.0;
const DECK_TOP = 1.45;
const DECK_LOW = -0.8;
const DECK_FAR = 130.0;
const SHREDS = 5;
const SHREDS_APART = 0.95;
const BENDS = 0.46;

// How high the heaps stand at `q` (under 0: there is none there).
fn heaps(q: vec2<f32>, octaves: i32) -> f32 {
    let x = (billows(q * 0.45, octaves, 301u) - 0.415) * 3.6;
    return x / (1.0 + 0.42 * max(x, 0.0));
}

// Their picture is another than the world's, and smaller: `seen` is where in the whole a place of it is
// (-1..1, up and to the right).
struct Veil {
    @builtin(position) position: vec4<f32>,
    @location(0) seen: vec2<f32>,
};

@vertex
fn vs_veil(@builtin(vertex_index) index: u32) -> Veil {
    var out: Veil;
    out.seen = vec2<f32>(f32(index & 1u) * 4.0 - 1.0, 1.0 - f32(index >> 1u) * 4.0);
    out.position = vec4<f32>(out.seen, 0.0, 1.0);
    return out;
}

// The clouds over the lands as the eye falls through them: a sea of them that comes up from under it, the
// thick of it, which closes over everything, and the last shreds, which part on what is down there: it
// shows wherever there is no cloud (what this gives is premultiplied).
@fragment
fn fs_clouds(in: Veil) -> @location(0) vec4<f32> {
    let through = orbit.gone.w;
    let at = in.position.xy;
    let to_edge = in.seen;
    let turned = smoothstep(0.42, 0.62, through);
    let bent = BENDS * turned;
    let ahead = orbit.ahead.xyz * cos(bent) - orbit.up.xyz * sin(bent);
    let over = orbit.up.xyz * cos(bent) + orbit.ahead.xyz * sin(bent);
    let d = normalize(ahead + orbit.right.xyz * (orbit.right.w * to_edge.x) + over * (orbit.up.w * to_edge.y));
    // The deck lies level under the eye, and runs out to the world's limb.
    let r = length(orbit.eye.xyz);
    let up_ = orbit.eye.xyz / r;
    let limb = acos(clamp(1.0 / r, 0.0, 1.0));
    var rises = asin(clamp(dot(d, up_), -1.0, 1.0)) + limb;
    // (Straight down is straight down once it looks there.)
    rises *= select(1.0, mix(1.0, 1.5708 / (1.5708 - limb), turned), rises < 0.0);
    let level = normalize(d - up_ * dot(d, up_));
    let course = vec2<f32>(level.x, -level.z);
    let sun = normalize(vec2<f32>(orbit.sun.x, -orbit.sun.z));
    let rise = sin(rises);
    let run = cos(rises);
    let height = mix(DECK_OVER, DECK_UNDER, through);
    let from_ = vec2<f32>(3.1, through * DECK_ON);

    let sunward = max(dot(course, sun), 0.0);
    let glow = pow(sunward, 18.0) * exp(-abs(rises) * 3.6);
    // (Dawn over them, and under them the light of what is there.)
    let day = smoothstep(0.38, 0.70, through);
    let shade = mix(vec3<f32>(0.021, 0.030, 0.072), orbit.shade.rgb, day);
    let warm = mix(vec3<f32>(0.78, 0.33, 0.115), orbit.lit.rgb, day);
    // (Before that the moon is on them, as on the clouds of the world under them: the dawn only where it comes from.)
    let moonlit = vec3<f32>(0.060, 0.085, 0.118) * (1.0 - day);
    let dawn = mix(smoothstep(-0.2, 1.0, dot(course, sun)) * 0.55, 1.0, day);
    let afar = shade * 0.75 + moonlit * 0.45 + warm * (0.07 * dawn + 0.55 * glow);

    var light = vec3<f32>(0.0);
    var clear = 1.0;
    // The heaps, seen from over them and from among them.
    let there = smoothstep(0.0, 0.22, through) * (1.0 - smoothstep(0.41, 0.49, through));
    if (there > 0.0) {
        var s0 = 0.0;
        var s1 = 0.0;
        if (rise < -1e-3) {
            s0 = max((height - DECK_TOP) / -rise, 0.0);
            s1 = max((height - DECK_LOW) / -rise, 0.0);
        } else if (rise > 1e-3) {
            s0 = max((DECK_LOW - height) / rise, 0.0);
            s1 = max((DECK_TOP - height) / rise, 0.0);
        } else {
            s1 = select(0.0, DECK_FAR, height < DECK_TOP && height > DECK_LOW);
        }
        s1 = min(s1, min(s0 + 8.0, DECK_FAR));
        let near = smoothstep(0.40, 0.47, through);
        if (s1 > s0) {
            let step_ = (s1 - s0) / 14.0;
            let first = fract(52.9829189 * fract(0.06711056 * at.x + 0.00583715 * at.y));
            for (var k = 0; k < 14; k++) {
                let s = s0 + (f32(k) + first) * step_;
                let q = from_ + course * (run * s);
                let y = height + rise * s;
                var deep = heaps(q, 4) - max(y, 0.0) + 1.9 * min(y, 0.0);
                if (deep < -0.36) {
                    continue;
                }
                deep += (billows(q * 1.9 + vec2<f32>(y * 1.1, y * -0.8), 3, 331u) - 0.5) * 0.72;
                var dense = clamp(deep * 2.6, 0.0, 1.0);
                // (Too far off to be told apart, they are an even sheet; from among them only the near show.)
                dense = mix(dense, 0.42, smoothstep(35.0, 110.0, s)) * mix(1.0, 1.0 - smoothstep(3.0, 10.0, s), near);
                if (dense <= 0.0) {
                    continue;
                }
                // Lit from low before the eye: the sides it sees are in the shade, their edges alight.
                let lit = exp(-max(heaps(q + sun * 0.50, 3) - max(y, 0.0) + 0.06, 0.0) * 3.4);
                let edge = 1.0 - dense;
                var c = shade * (0.40 + 0.80 * clamp(y * 0.8, 0.0, 1.0)) + warm * (lit * (0.10 * dawn + 0.50 * glow + 0.22 * day) + edge * edge * (0.05 * dawn + 0.75 * glow)) + moonlit * (0.16 + 1.05 * clamp(y * 1.1 - 0.05, 0.0, 1.0));
                c = mix(c, afar, 1.0 - exp(-max(s - 3.0, 0.0) * 0.045));
                let a = 1.0 - exp(-dense * step_ * 3.0 * there);
                light += c * a * clear;
                clear *= 1.0 - a;
                if (clear < 0.02) {
                    break;
                }
            }
        }
    }
    // The thick of it, where there is nothing else: it comes up over the sky, and goes from under the eye.
    let up_to = clamp(rise * 1.6, -0.6, 1.0);
    let mist = smoothstep(0.0, 0.125, through - 0.335 - 0.035 * up_to) * smoothstep(0.0, 0.20, 0.745 + 0.05 * up_to - through);
    if (mist > 0.0) {
        // (What of it is near rushes by.)
        let q = from_ + course * (run * 1.5);
        let y = height + rise * 1.5;
        let rush = billows(q * 0.62 + vec2<f32>(y * 0.55, y * -0.42), 4, 371u) - 0.5;
        light += (shade * (0.90 + 0.9 * rush) + moonlit * (0.60 + 0.9 * rush) + warm * (0.16 * dawn + 0.50 * glow + 0.34 * rush * dawn)) * mist * clear;
        clear *= 1.0 - mist;
    }
    // Shreds hang under it, sheet under sheet: each goes by as the eye falls through it.
    if (through > 0.46) {
        for (var k = 0; k < SHREDS; k++) {
            let off = height + 0.5 + f32(k) * SHREDS_APART;
            if (off <= 0.0 || rise > -0.05) {
                continue;
            }
            let s = off / -rise;
            let q = (from_ + course * (run * s)) * 0.62 + f32(k) * 7.3;
            let n = billows(q, 5, 341u + u32(k) * 6u);
            let a = smoothstep(0.455 + 0.028 * f32(k), 0.70 + 0.012 * f32(k), n) * smoothstep(0.02, 0.60, off) * (1.0 - smoothstep(4.0, 9.0, s)) * 0.90;
            if (a <= 0.0) {
                continue;
            }
            let before = billows(q + sun * 0.22, 4, 341u + u32(k) * 6u);
            let c = shade * 0.95 + warm * (0.16 + 0.60 * clamp((n - before) * 3.2 + 0.25, 0.0, 1.0));
            light += c * a * clear;
            clear *= 1.0 - a;
        }
    }
    let a = 1.0 - clear;
    return vec4<f32>(shown(light / max(a, 1e-3), at) * a, a);
}

// The clouds' picture as their march leaves it: each pixel's ray sets off from a little further along than
// the next one's, so that their steps are not seen, and that is a grain.
@group(1) @binding(0) var grainy: texture_2d<f32>;

// The clouds without it: nine pixels side by side have set off from everywhere along a step between them, and
// the middle of nine such middles keeps nothing of where each did.
@fragment
fn fs_even(in: Veil) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    let last = vec2<i32>(textureDimensions(grainy)) - 1;
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < 25; k++) {
        let by = vec2<i32>(k % 5 - 2, k / 5 - 2);
        let weight = f32((3 - abs(by.x)) * (3 - abs(by.y)));
        sum += textureLoad(grainy, clamp(at + by, vec2<i32>(0), last), 0) * weight;
    }
    let even = sum / 81.0;
    // (And a hair of noise again: see `shown`.)
    let hair = fract(52.9829189 * fract(0.06711056 * in.position.x + 0.00583715 * in.position.y)) - 0.5;
    return vec4<f32>(clamp(even.rgb + hair * even.a / 255.0, vec3<f32>(0.0), vec3<f32>(1.0)), even.a);
}
