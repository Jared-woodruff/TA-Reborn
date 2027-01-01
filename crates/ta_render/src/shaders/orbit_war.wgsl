// What flies over the world seen from orbit and what comes down on it (orbit.rs, orbit/war.rs), laid over the
// world's picture: their light is added to it, their smoke hides it.

// ---- Smoke and fire on its way --------------------------------------------------------------

struct Fire {
    @builtin(position) position: vec4<f32>,
    // How far from the eye (x) and how far across the ribbon (y, -1..1).
    @location(0) at: vec2<f32>,
    @location(1) light: vec4<f32>,
    @location(2) kind: vec4<f32>,
};

@vertex
fn vs_fire(@location(0) at: vec4<f32>, @location(1) light: vec4<f32>, @location(2) kind: vec4<f32>) -> Fire {
    var out: Fire;
    out.position = vec4<f32>(at.xy, 0.0, 1.0);
    out.at = at.zw;
    out.light = light;
    out.kind = kind;
    return out;
}

// How the eye looks through the pixel at `at`.
fn looks(at: vec2<f32>) -> vec3<f32> {
    let to_edge = (at / orbit.size.xy * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);
    return normalize(orbit.ahead.xyz + orbit.right.xyz * (orbit.right.w * to_edge.x) + orbit.up.xyz * (orbit.up.w * to_edge.y));
}

// How much of what is `off` from the eye along `d` is not behind the world.
fn before_the_world(d: vec3<f32>, off: f32) -> f32 {
    let o = orbit.eye.xyz;
    let b = dot(o, d);
    let low = sqrt(max(dot(o, o) - b * b, 0.0));
    if (b >= 0.0 || low >= 1.0) {
        return 1.0;
    }
    let meets = -b - sqrt(max(1.0 - low * low, 0.0));
    return 1.0 - smoothstep(0.0005, 0.0025, off - meets);
}

@fragment
fn fs_fire(in: Fire) -> @location(0) vec4<f32> {
    let there = before_the_world(looks(in.position.xy), in.at.x);
    let v = in.at.y;
    if (in.kind.y < -0.5) {
        // A glow in the air and in the lens.
        let r2 = v * v + in.kind.x * in.kind.x;
        let edge = max(1.0 - r2, 0.0);
        return vec4<f32>(in.light.rgb * there * edge * edge / (1.0 + r2 * 46.0), 0.0);
    }
    // A thread is thickest in its middle; a bell that has opened is a shell, seen brighter where it turns away.
    let a = abs(v);
    let soft = 1.0 - smoothstep(0.55, 1.0, a);
    let thread = exp(-v * v * 4.2) * soft;
    let rim = (a - 0.70) / 0.20;
    let shell = (0.34 * sqrt(max(1.0 - v * v, 0.0)) + 0.44 * exp(-rim * rim)) * (1.0 - smoothstep(0.66, 1.0, a));
    let across = mix(thread, shell, in.kind.y);
    let seed = in.kind.w * 61.0;
    let bent = billows(vec2<f32>(in.kind.x * 2.3 + seed, v * 0.9 - seed), 2, 417u) - 0.5;
    let wisps = billows(vec2<f32>(in.kind.x * 4.5 + seed + bent * 2.0, v * 2.4 + seed + bent * 1.6), 4, 411u);
    let torn = mix(1.0, clamp(3.1 * wisps - 0.75, 0.0, 2.2), in.kind.z);
    let much = there * across * torn;
    return vec4<f32>(in.light.rgb * much, clamp(in.light.a * much, 0.0, 1.0));
}

// ---- Where they come down --------------------------------------------------------------------

// A cloud of fire and dust that stands over the ground, marched through in a measure of its own (1: GREAT of
// the world's radii): its foot at the origin, up along y. What was met high over the world is a shell of light.
const GREAT = 0.0060;

struct Burst {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) which: u32,
    // The air before it: how much of its light comes through, and what the air adds.
    @location(1) @interpolate(flat) through: vec3<f32>,
    @location(2) @interpolate(flat) glow: vec3<f32>,
};

@vertex
fn vs_burst(@builtin(vertex_index) index: u32, @builtin(instance_index) which: u32) -> Burst {
    var out: Burst;
    out.which = which;
    let hit = orbit.hits[which];
    out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    if (hit.w < 0.0) {
        return out;
    }
    let aloft = orbit.great[which].z > 0.5;
    let p = hit.xyz;
    let out_ = normalize(p);
    let size = GREAT * orbit.great[which].x;
    let middle = select(p + out_ * size * 0.82, p, aloft);
    let v = middle - orbit.eye.xyz;
    let z = dot(v, orbit.ahead.xyz);
    if (z < 0.01) {
        return out;
    }
    let half_ = size * select(1.32, 2.6, aloft);
    let corner = vec2<f32>(f32(index & 1u) * 2.0 - 1.0, f32((index >> 1u) & 1u) * 2.0 - 1.0);
    let at = vec2<f32>(dot(v, orbit.right.xyz), dot(v, orbit.up.xyz)) + corner * half_;
    out.position = vec4<f32>(at.x / (z * orbit.right.w), at.y / (z * orbit.up.w), 0.0, 1.0);
    let d = normalize(v);
    let b = dot(orbit.eye.xyz, d);
    let top = 1.0 + orbit.air.w * 9.0;
    let air = air_along(orbit.eye.xyz, d, max(-b - sqrt(max(b * b - dot(orbit.eye.xyz, orbit.eye.xyz) + top * top, 0.0)), 0.0), length(v));
    out.through = air.through;
    out.glow = air.glow + (vec3<f32>(1.0) - air.through) * vec3<f32>(0.0042, 0.0078, 0.0155);
    return out;
}

fn mixed3(c: vec3<i32>, seed: u32) -> f32 {
    return mixed(vec2<i32>(c.x + c.z * 157, c.y - c.z * 113), seed);
}

fn noise3(p: vec3<f32>, seed: u32) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(mixed3(i, seed), mixed3(i + vec3<i32>(1, 0, 0), seed), u.x), mix(mixed3(i + vec3<i32>(0, 1, 0), seed), mixed3(i + vec3<i32>(1, 1, 0), seed), u.x), u.y);
    let b = mix(mix(mixed3(i + vec3<i32>(0, 0, 1), seed), mixed3(i + vec3<i32>(1, 0, 1), seed), u.x), mix(mixed3(i + vec3<i32>(0, 1, 1), seed), mixed3(i + vec3<i32>(1, 1, 1), seed), u.x), u.y);
    return mix(a, b, u.z);
}

fn joined(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// How far `q` is from the cloud's skin `age` seconds in (under 0: inside), its billows left out.
fn skin(q: vec3<f32>, age: f32, rise: f32) -> f32 {
    let out_ = length(q.xz);
    let top = 0.20 + 1.06 * rise;
    let ring = 0.10 + 0.34 * rise;
    let thick = 0.19 + 0.13 * rise;
    let cap = joined(length(vec2<f32>(out_ - ring, (q.y - top) * 1.12)) - thick, length(vec3<f32>(q.x, (q.y - top - 0.10) * 1.45, q.z)) - (ring + 0.10), 0.10);
    let stands = 0.070 + 0.075 * pow(abs(q.y / max(top, 0.1) - 0.45), 2.0) * 4.0;
    let stem = max(out_ - stands, abs(q.y - top * 0.5) - top * 0.5);
    // (It stands on a skirt of what it drew in, low and wide.)
    let wide = 0.20 + 0.42 * (1.0 - exp(-age * 0.9));
    let foot = (length(vec3<f32>(q.x / wide, q.y / 0.13, q.z / wide)) - 1.0) * 0.10;
    return joined(joined(cap, stem, 0.13), foot, 0.12);
}

@fragment
fn fs_burst(in: Burst) -> @location(0) vec4<f32> {
    let hit = orbit.hits[in.which];
    let great = orbit.great[in.which];
    let age = hit.w;
    let d = looks(in.position.xy);
    let p = hit.xyz;
    let out_ = normalize(p);
    let size = GREAT * great.x;
    let from_ = orbit.eye.xyz - p;
    let flashing = mix(0.30, 1.0, orbit.moon.w);
    if (great.z > 0.5) {
        // High over the world: a flash, and what it was goes out into nothing, a cloud of light torn by what flew out of it.
        let along = -dot(from_, d);
        let off = length(from_ + d * along) / size;
        let there = before_the_world(d, along);
        let out_of_it = from_ + d * along;
        let across = vec2<f32>(dot(out_of_it, orbit.right.xyz), dot(out_of_it, orbit.up.xyz)) / size;
        let way = across / max(off, 1e-4);
        let seed = great.y * 50.0;
        let wide = 0.12 + 2.1 * (1.0 - exp(-age * 1.15));
        let old = exp(-age * 1.15);
        // (Further out to one side than to the other: what each of the two brought with it.)
        let leans = vec2<f32>(cos(great.y * 40.0), sin(great.y * 40.0));
        let lobes = 0.66 + 0.24 * dot(way, leans) + 0.46 * (billows(way * 1.5 + seed, 3, 431u) - 0.5) * 2.0;
        let to_edge = off / (wide * clamp(lobes, 0.30, 1.15));
        let wisps = billows(across * (1.7 / wide) + seed, 4, 433u);
        let streaks = pow(billows(way * 7.0 + seed * 1.8, 3, 437u), 3.0) * 4.0;
        let body = exp(-to_edge * to_edge * 1.9) * smoothstep(0.30, 0.72, wisps) + 0.55 * streaks * exp(-to_edge * 2.2);
        let cool = mix(vec3<f32>(0.30, 0.47, 0.95), vec3<f32>(1.0, 0.84, 0.64), exp(-age * 1.9));
        var c = cool * body * 0.34 * old;
        c += vec3<f32>(1.0, 0.93, 0.84) * (exp(-off * off * 46.0 / (1.0 + age * 4.0)) * 10.0 + exp(-off * off * 3.2) * 0.9) * exp(-age * 4.2) * mix(0.3, 1.0, flashing);
        return vec4<f32>(c * there * (1.0 - smoothstep(2.1, 2.6, off)), 0.0);
    }
    // The ray in the cloud's own measure.
    let aside = normalize(cross(d, out_));
    let front = cross(aside, out_);
    let o = vec3<f32>(dot(from_, aside), dot(from_, out_), dot(from_, front)) / size;
    let r = vec3<f32>(dot(d, aside), dot(d, out_), dot(d, front));
    // (All of it lies within this ball.)
    let to_middle = o - vec3<f32>(0.0, 0.80, 0.0);
    let b = dot(to_middle, r);
    let chord = b * b - dot(to_middle, to_middle) + 1.28 * 1.28;
    if (chord <= 0.0) {
        return vec4<f32>(0.0);
    }
    var t = -b - sqrt(chord);
    var t_end = -b + sqrt(chord);
    if (r.y < -1e-4) {
        t_end = min(t_end, (-0.02 - o.y) / r.y);
    }
    let there = before_the_world(d, (-b) * size - size * 1.2);
    let rise = 1.0 - exp(-age * 0.62);
    // (To its skin in strides as long as they may be, then through it in small ones.)
    let steps = 54;
    let pace = 0.042;
    t += pace * fract(52.9829189 * fract(0.06711056 * in.position.x + 0.00583715 * in.position.y));
    // Where the light comes from, in its measure: the dusk from over the limb, and the moon.
    let sun = vec3<f32>(dot(orbit.sun.xyz, aside), dot(orbit.sun.xyz, out_), dot(orbit.sun.xyz, front));
    let low = normalize(vec3<f32>(sun.x, max(sun.y, 0.06), sun.z));
    let moon = normalize(vec3<f32>(dot(orbit.moon.xyz, aside), dot(orbit.moon.xyz, out_), dot(orbit.moon.xyz, front)));
    let mu = dot(out_, orbit.sun.xyz);
    let aloft = 1.0 + size * 1.2;
    let evening = dusk(mu);
    let sunlight = orbit.light.rgb * exp(-depth_to_sun(aloft, mu)) * past_the_ground(aloft, mu) * 0.60 + evening.rose * 1.15;
    let moonlight = vec3<f32>(0.090, 0.132, 0.226) * 1.0;
    let hottest = exp(-age * 0.50);
    // (It does not fade as a whole: it comes apart.)
    let goes = smoothstep(4.4, 8.4, age);
    let seed = great.y * 37.0;
    let top = 0.20 + 1.06 * rise;
    let ring = 0.10 + 0.34 * rise;
    // (It rolls ever slower, and the more the nearer to the middle of its ring.)
    let roll = 2.7 * (1.0 - exp(-age * 0.62));
    let risen_by = 1.05 * (1.0 - exp(-age * 0.42));
    var clear = 1.0;
    var light = vec3<f32>(0.0);
    for (var i = 0; i < steps; i++) {
        if (t > t_end) {
            break;
        }
        let q = o + r * t;
        let near = skin(q, age, rise);
        if (near > 0.24) {
            t += max((near - 0.22) * 0.8, pace);
            continue;
        }
        t += pace;
        // Its billows roll over the ring of the cap, outwards at the top, and up the stem.
        let far = max(length(q.xz), 1e-3);
        let u = vec2<f32>(far - ring, q.y - top);
        let in_cap = smoothstep(0.52, 0.10, length(u));
        let s = sin(roll * in_cap);
        let c_ = cos(roll * in_cap);
        let turned = vec2<f32>(u.x * c_ + u.y * s, u.y * c_ - u.x * s);
        let w = vec3<f32>(q.x / far * (ring + turned.x), turned.y + top - risen_by, q.z / far * (ring + turned.x)) * 4.2 + seed;
        let n = noise3(w, 421u) * 0.55 + noise3(w * 2.15 + 7.1, 422u) * 0.29 + noise3(w * 4.5 - 3.3, 423u) * 0.16;
        let inside = near + (n - 0.5) * (0.46 + 0.52 * goes) + 0.25 * goes;
        // (Thin at its foot, where it lies on the clouds.)
        let thick = smoothstep(0.030, -0.050, inside) * (1.0 - goes * goes) * smoothstep(-0.05, 0.22, q.y);
        if (thick <= 0.002) {
            continue;
        }
        let gone = exp(-thick * pace * 26.0);
        // Hot within: white all over as it comes up, then a dark crust with the fire in its folds.
        let folds = smoothstep(0.42, 0.78, n);
        let young = exp(-age * 1.15);
        let heat = (young * 1.25 + hottest * (0.10 + 1.15 * folds) * clamp(0.9 - near * 2.0, 0.0, 1.5)) * mix(0.50, 1.0, in_cap) * smoothstep(0.0, 0.25, q.y + 0.08);
        let fire = vec3<f32>(1.0, 0.27, 0.050) * heat * heat * 2.3 + vec3<f32>(1.0, 0.70, 0.36) * pow(heat, 5.0) * 2.2;
        let towards = clamp(0.5 + (skin(q + low * 0.16, age, rise) - near) * 3.4, 0.0, 1.0);
        let to_moon = clamp(0.5 + (skin(q + moon * 0.16, age, rise) - near) * 3.4, 0.0, 1.0);
        let dust = vec3<f32>(0.86, 0.80, 0.76) * (sunlight * (0.04 + towards * towards) + evening.blue * 0.45 + moonlight * (0.05 + 1.15 * to_moon * to_moon)) * (1.25 - 0.9 * folds);
        light += (fire + dust) * clear * (1.0 - gone);
        clear *= gone;
        if (clear < 0.02) {
            break;
        }
    }
    light *= mix(1.0, flashing, exp(-age * 2.0));
    return vec4<f32>(light * in.through + in.glow * (1.0 - clear), 1.0 - clear) * there;
}

// ---- The whole as it is shown ----------------------------------------------------------------

@group(1) @binding(0) var light_of_it: texture_2d<f32>;

fn ghost(at: vec2<f32>, middle: vec2<f32>, size: f32) -> f32 {
    let r = length(at - middle) / (size * orbit.size.y);
    return smoothstep(1.0, 0.75, r) * (0.6 + 0.4 * smoothstep(0.5, 0.95, r));
}

// The sun's own glare at pixel `at`, looking along `d`.
fn glare(at: vec2<f32>, d: vec3<f32>) -> vec3<f32> {
    let l = orbit.sun.xyz;
    let z = dot(l, orbit.ahead.xyz);
    if (z <= 0.05 || orbit.seen.w <= 0.0 || max(orbit.seen.r, max(orbit.seen.g, orbit.seen.b)) < 1e-4) {
        return vec3<f32>(0.0);
    }
    let h = orbit.size.y;
    let there = (vec2<f32>(dot(l, orbit.right.xyz) / orbit.right.w, -dot(l, orbit.up.xyz) / orbit.up.w) / z * 0.5 + 0.5) * orbit.size.xy;
    let v = at - there;
    let off = length(v) / h;
    let a = angle_between(d, l) / orbit.sun.w;
    var c = vec3<f32>(1.35 / pow(1.0 + a * a * 0.62, 1.25)) + vec3<f32>(1.0, 0.84, 0.64) * 0.052 / pow(1.0 + off * off * 120.0, 1.3) + vec3<f32>(1.0, 0.70, 0.46) * 0.0011 * exp(-off * 2.4);
    // Streaks off the aperture's blades, and one long one along the horizon.
    let width = 1.2 * h / 1080.0;
    for (var k = 0; k < 3; k++) {
        let angle = 0.4 + f32(k) * 1.0471976;
        let side = dot(v, vec2<f32>(-sin(angle), cos(angle)));
        let fall = 1.0 + off * 13.0;
        c += vec3<f32>(exp(-side * side / (width * width)) * 0.085 / (fall * fall) * smoothstep(0.0, 0.01, off));
    }
    let level = abs(v.y) / h;
    c += vec3<f32>(0.42, 0.66, 1.0) * (exp(-level * 520.0) * 0.11 + exp(-level * 90.0) * 0.020) / (1.0 + pow(abs(v.x) / h * 2.6, 2.6));
    let axis = there - orbit.size.xy * 0.5;
    let middle = orbit.size.xy * 0.5;
    c += vec3<f32>(1.0, 0.55, 0.25) * ghost(at, middle - axis * 0.45, 0.05) * 0.012;
    c += vec3<f32>(0.35, 1.0, 0.55) * ghost(at, middle - axis * 0.80, 0.09) * 0.006;
    c += vec3<f32>(0.45, 0.60, 1.0) * ghost(at, middle - axis * 1.25, 0.14) * 0.005;
    return c * orbit.light.rgb * orbit.seen.rgb * orbit.seen.w;
}

fn light_at(at: vec2<i32>) -> vec4<f32> {
    return textureLoad(light_of_it, clamp(at, vec2<i32>(0), vec2<i32>(orbit.size.xy) - 1), 0);
}

// The light between four of its pixels.
fn light_between(at: vec2<f32>) -> vec3<f32> {
    let p = at - 0.5;
    let whole = floor(p);
    let f = p - whole;
    let w = vec2<i32>(whole);
    return mix(mix(light_at(w).rgb, light_at(w + vec2<i32>(1, 0)).rgb, f.x), mix(light_at(w + vec2<i32>(0, 1)).rgb, light_at(w + vec2<i32>(1, 1)).rgb, f.x), f.y);
}

// How bright that will look, as far as an edge goes.
fn looks_bright(light: vec3<f32>) -> f32 {
    let l = dot(light, vec3<f32>(0.25, 0.60, 0.15)) * orbit.size.z;
    return sqrt(l / (l + 0.35));
}

// The clouds' edges made even: along each edge, not across it. (Each pixel's ray meets them once.)
fn even(at: vec2<f32>) -> vec3<f32> {
    let w = vec2<i32>(at);
    let here = light_at(w);
    if (here.a < 0.02) {
        // (The stars are as they are.)
        return here.rgb;
    }
    let m = looks_bright(here.rgb);
    let a = looks_bright(light_at(w + vec2<i32>(-1, -1)).rgb);
    let b = looks_bright(light_at(w + vec2<i32>(1, -1)).rgb);
    let c = looks_bright(light_at(w + vec2<i32>(-1, 1)).rgb);
    let d = looks_bright(light_at(w + vec2<i32>(1, 1)).rgb);
    let least = min(m, min(min(a, b), min(c, d)));
    let most = max(m, max(max(a, b), max(c, d)));
    if (most - least < max(0.012, most * 0.07)) {
        return here.rgb;
    }
    let way = vec2<f32>((c + d) - (a + b), (a + c) - (b + d));
    let much = max((a + b + c + d) * 0.03, 0.004);
    let along = clamp(way / (min(abs(way.x), abs(way.y)) + much), vec2<f32>(-6.0), vec2<f32>(6.0));
    let near = 0.5 * (light_between(at - along * 0.1667) + light_between(at + along * 0.1667));
    let wider = near * 0.5 + 0.25 * (light_between(at - along * 0.5) + light_between(at + along * 0.5));
    let bright = looks_bright(wider);
    return mix(here.rgb, select(wider, near, bright < least || bright > most), clamp(here.a, 0.0, 1.0));
}

@fragment
fn fs_shown(in: Whole) -> @location(0) vec4<f32> {
    let at = in.position.xy;
    let to_edge = (at / orbit.size.xy * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);
    var light = even(at) + glare(at, looks(at));
    // (The picture's corners a little darker.)
    let corner = to_edge * vec2<f32>(0.62, 0.55);
    light *= 1.0 - 0.42 * smoothstep(0.35, 1.05, dot(corner, corner));
    return vec4<f32>(shown(light, at), 1.0);
}
