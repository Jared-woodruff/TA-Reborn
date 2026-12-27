// A world at war, seen from orbit by night with the sun about to come over its limb: what the game
// starts with (orbit.rs). One picture the size of the window, all of it worked out here: the stars,
// the air round the world lit from behind, its lands by night with their cities' lights and the
// fighting on them, the sun and the lens's glare (fs_orbit); and over it the trails of the missiles
// that cross it (vs_arc). Lengths are in the world's radii, its middle at the origin. The picture it
// is drawn into holds sRGB-encoded colour, as the interface's own do.

const STRIKES = 10;

struct Orbit {
    // The picture's right and up (xyz) and half its width and height at a distance of 1 (w); where it
    // looks (xyz) and the clock (w, seconds); where from (xyz) and the angle a pixel is (w).
    right: vec4<f32>,
    up: vec4<f32>,
    ahead: vec4<f32>,
    eye: vec4<f32>,
    // Towards the sun (xyz) and its disc's radius (w, radians); its light (rgb) and how much brighter
    // than that its disc is (w).
    sun: vec4<f32>,
    light: vec4<f32>,
    // The air: its depth straight up in each colour (rgb) and the height it thins over (w); the haze's
    // depth (x), how far it leans the light forward (y) and the height it thins over (z).
    air: vec4<f32>,
    haze: vec4<f32>,
    // How much of the sun the eye sees, in each colour (rgb), and how strong the lens's glare is (w).
    seen: vec4<f32>,
    // The picture's size (xy, pixels), its exposure (z) and how much of a war there is (w, 0..1).
    size: vec4<f32>,
    // The world's own axes (xyz): its ground turns under the eye. How far through the clouds over its
    // lands the eye is (east's w): 0 over them, 1 under them.
    east: vec4<f32>,
    north: vec4<f32>,
    // The missiles: where each rose from (xyz) and how far it is (w: 0..1 on its way, over 1 since it
    // came down, under 0 not yet); where it comes down (xyz) and how high it goes (w); how long ago it
    // came down or was shot down (x, seconds; under 0 not yet), how bright its trail is (y), whether it
    // was shot down (z) and how far on its way it ended (w); and where in the picture that was (xy,
    // pixels), how many pixels a radius of the world is there (z) and whether it is seen (w).
    from_: array<vec4<f32>, 10>,
    to: array<vec4<f32>, 10>,
    came: array<vec4<f32>, 10>,
    burst: array<vec4<f32>, 10>,
    // Towards the moon (xyz), and how much of what flashes is let flash (w, 0..1).
    moon: vec4<f32>,
    // The clouds' light where they part (rgb): in the shade, and what the sun or the moon adds to that.
    shade: vec4<f32>,
    lit: vec4<f32>,
};

@group(0) @binding(0) var<uniform> orbit: Orbit;

// ---- Shared --------------------------------------------------------------------------------

fn mixed(c: vec2<i32>, seed: u32) -> f32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h & 0xffffffu) / 16777216.0;
}

fn noise(p: vec2<f32>, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(mixed(i, seed), mixed(i + vec2<i32>(1, 0), seed), u.x), mix(mixed(i + vec2<i32>(0, 1), seed), mixed(i + vec2<i32>(1, 1), seed), u.x), u.y);
}

// Noise in octaves, each turned from the last (0..1, about a half).
fn billows(at: vec2<f32>, octaves: i32, seed: u32) -> f32 {
    var p = at;
    var sum = 0.0;
    var weight = 0.5;
    for (var k = 0; k < octaves; k++) {
        sum += noise(p, seed + u32(k)) * weight;
        p = vec2<f32>(p.x * 1.616 - p.y * 1.212, p.x * 1.212 + p.y * 1.616) + 17.3;
        weight *= 0.5;
    }
    return sum / (1.0 - 2.0 * weight);
}

fn angle_between(a: vec3<f32>, b: vec3<f32>) -> f32 {
    return atan2(length(cross(a, b)), dot(a, b));
}

struct Whole {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_whole(@builtin(vertex_index) index: u32) -> Whole {
    var out: Whole;
    out.position = vec4<f32>(f32(index & 1u) * 4.0 - 1.0, 1.0 - f32(index >> 1u) * 4.0, 0.0, 1.0);
    return out;
}

// ---- The sky -------------------------------------------------------------------------------

// The stars towards `d`: one at most in each square of a cube's faces round the eye; a few bright, more
// less so, and a dust of those that only just show.
fn stars(d: vec3<f32>) -> vec3<f32> {
    let a = abs(d);
    var uv = d.xy / a.z;
    var face = select(4u, 5u, d.z > 0.0);
    if (a.x >= a.y && a.x >= a.z) {
        uv = d.yz / a.x;
        face = select(0u, 1u, d.x > 0.0);
    } else if (a.y >= a.z) {
        uv = d.xz / a.y;
        face = select(2u, 3u, d.y > 0.0);
    }
    var sum = vec3<f32>(0.0);
    let px = max(orbit.eye.w, 1e-5) * max(orbit.size.y / 1000.0, 1.0);
    for (var layer = 0u; layer < 3u; layer++) {
        let across = select(select(150.0, 64.0, layer == 1u), 23.0, layer == 0u);
        let cell = vec2<i32>(floor(uv * across));
        let seed = face * 7u + layer * 91u + 3u;
        let place = (vec2<f32>(cell) + 0.15 + 0.7 * vec2<f32>(mixed(cell, seed), mixed(cell, seed + 1u))) / across;
        let luck = mixed(cell, seed + 2u);
        var flux = 0.085 * pow(luck, 6.0);
        var size = 0.92;
        if (layer == 1u) {
            flux = 0.60 * pow(luck, 9.0);
            size = 1.0;
        } else if (layer == 0u) {
            flux = 3.2 * pow(luck, 11.0);
            size = 1.05 + 0.5 * luck * luck * luck;
        }
        let off = (uv - place) / (px * size);
        let warm = mixed(cell, seed + 3u);
        let colour = mix(vec3<f32>(0.62, 0.77, 1.0), vec3<f32>(1.0, 0.76, 0.52), smoothstep(0.50, 1.0, warm));
        sum += colour * flux * exp(-dot(off, off) * 0.95);
    }
    return sum;
}

// The sky behind everything: the stars, and the galaxy's own band across it, its dust before it.
fn sky(d: vec3<f32>) -> vec3<f32> {
    let pole = vec3<f32>(0.395, -0.908, 0.143);
    let ahead = normalize(vec3<f32>(-0.06, -0.18, -0.98) - pole * dot(vec3<f32>(-0.06, -0.18, -0.98), pole));
    let off = dot(d, pole);
    let along = vec2<f32>(atan2(dot(d, cross(pole, ahead)), dot(d, ahead)), off);
    let bend = billows(along * 7.0 + 21.0, 3, 45u) - 0.5;
    let line_ = off + bend * 0.085;
    let cloud = billows(along * vec2<f32>(7.0, 15.0) + 3.0 + bend, 5, 40u);
    let lane = billows(along * vec2<f32>(9.0, 27.0) - 8.0 + bend * 1.6, 5, 60u);
    let band = exp(-line_ * line_ * 120.0);
    let halo = exp(-off * off * 20.0);
    let dust = smoothstep(0.44, 0.66, lane) * exp(-line_ * line_ * 420.0);
    let core = exp(-(along.x - 0.10) * (along.x - 0.10) * 9.0);
    let gas = (band * (0.35 + 1.1 * core) * pow(cloud * 1.45, 2.6) + halo * 0.10 * cloud) * (1.0 - 0.88 * dust);
    let colour = mix(vec3<f32>(0.27, 0.42, 0.80), vec3<f32>(0.92, 0.72, 0.60), smoothstep(0.25, 1.0, band * (0.40 + 0.80 * core)));
    return stars(d) * (0.60 + 1.1 * band) * (1.0 - 0.75 * dust) + colour * gas * 0.050;
}

// ---- The air (as space_common.wgsl's, for one world) ---------------------------------------

struct Air {
    glow: vec3<f32>,
    through: vec3<f32>,
};

fn chapman(x: f32, mu: f32) -> f32 {
    let c = sqrt(1.5707963 * x);
    if (mu >= 0.0) {
        return c / ((c - 1.0) * mu + 1.0);
    }
    let x0 = x * sqrt(max(1.0 - mu * mu, 0.0));
    let c0 = sqrt(1.5707963 * x0);
    return 2.0 * c0 * exp(min(x - x0, 60.0)) - c / ((c - 1.0) * (-mu) + 1.0);
}

fn past_the_ground(r: f32, mu: f32) -> f32 {
    if (mu >= 0.0) {
        return 1.0;
    }
    return smoothstep(0.9988, 1.0012, r * sqrt(max(1.0 - mu * mu, 0.0)));
}

fn depth_to_sun(r: f32, mu: f32) -> vec3<f32> {
    let h = max(r - 1.0, 0.0);
    let clear = orbit.air.rgb * exp(-h / orbit.air.w) * chapman(r / orbit.air.w, mu);
    return clear + orbit.haze.x * 1.11 * exp(-h / orbit.haze.z) * chapman(r / orbit.haze.z, mu);
}

fn air_along(o: vec3<f32>, d: vec3<f32>, t0: f32, t1: f32) -> Air {
    let l = orbit.sun.xyz;
    let beta_r = orbit.air.rgb / orbit.air.w;
    let beta_m = orbit.haze.x / orbit.haze.z;
    let steps = 18;
    let ds = max(t1 - t0, 0.0) / f32(steps);
    var tau = vec3<f32>(0.0);
    var sum_r = vec3<f32>(0.0);
    var sum_m = vec3<f32>(0.0);
    for (var i = 0; i < steps; i++) {
        let p = o + d * (t0 + (f32(i) + 0.5) * ds);
        let r = length(p);
        let h = max(r - 1.0, 0.0);
        let dr = exp(-h / orbit.air.w);
        let dm = exp(-h / orbit.haze.z);
        let ext = beta_r * dr + vec3<f32>(beta_m * dm * 1.11);
        let mu = dot(p, l) / r;
        let there = past_the_ground(r, mu);
        if (there > 0.0) {
            let att = exp(-(tau + ext * (ds * 0.5) + depth_to_sun(r, mu))) * there;
            sum_r += dr * att * ds;
            sum_m += dm * att * ds;
        }
        tau += ext * ds;
    }
    let nu = dot(d, l);
    let g = orbit.haze.y;
    let rayleigh = 0.0596831 * (1.0 + nu * nu);
    let mie = 0.1193662 * (1.0 - g * g) * (1.0 + nu * nu) / ((2.0 + g * g) * pow(max(1.0 + g * g - 2.0 * g * nu, 1e-4), 1.5));
    return Air(3.14159265 * orbit.light.rgb * (beta_r * sum_r * rayleigh + beta_m * sum_m * mie), exp(-tau));
}

// ---- The world by night --------------------------------------------------------------------

// The lights in squares of `side` at ground place `g`: a point of light in some of them (as many as
// `many` says, 0..1), `across` a pixel's width on the ground there and `level` how level the ground is
// seen (its depth in the picture is drawn together by it), `away` the way the eye looks over it. Too far
// off to be told apart they are what they come to together.
fn lights(g: vec2<f32>, side: f32, many: f32, across: f32, level: f32, away: vec2<f32>, seed: u32) -> f32 {
    let deep = across / level;
    let mean = many * 0.35 * min(across * deep * 4.4 / (side * side), 0.75);
    let one = smoothstep(0.30, 0.90, deep / side);
    if (one >= 1.0) {
        return mean;
    }
    let at = g / side;
    let base = vec2<i32>(floor(at - 0.5));
    var sum = 0.0;
    for (var k = 0; k < 4; k++) {
        let cell = base + vec2<i32>(k & 1, k >> 1u);
        if (mixed(cell, seed) > many) {
            continue;
        }
        let place = (vec2<f32>(cell) + 0.1 + 0.8 * vec2<f32>(mixed(cell, seed + 1u), mixed(cell, seed + 2u))) * side;
        let off = g - place;
        let there = vec2<f32>(dot(off, away) * level, dot(off, vec2<f32>(-away.y, away.x))) / across;
        sum += exp(-dot(there, there) * 0.72) * (0.10 + 1.5 * pow(mixed(cell, seed + 3u), 5.0));
    }
    return mix(sum, mean, one);
}

// The town in square `c` of a net of them: its place (xy, in squares) and its size (z, 0..1; most are small).
fn town(c: vec2<i32>) -> vec3<f32> {
    let luck = mixed(c, 301u);
    return vec3<f32>(vec2<f32>(c) + 0.18 + 0.64 * vec2<f32>(mixed(c, 302u), mixed(c, 303u)), luck * luck * luck);
}

// Where people live: how thick their lights are (x), how near a town's middle (y), the roads between
// the towns (z) and how much of the light is white (w).
fn people(g: vec2<f32>) -> vec4<f32> {
    let at = g / 0.0235 + (vec2<f32>(noise(g * 150.0, 304u), noise(g * 150.0 + 9.0, 305u)) - 0.5) * 0.34;
    let cell = vec2<i32>(floor(at));
    var out = vec4<f32>(0.0);
    for (var k = 0; k < 9; k++) {
        let c = cell + vec2<i32>(k % 3 - 1, k / 3 - 1);
        let a = town(c);
        let v = at - a.xy;
        let r = length(v);
        let size = 0.040 + 0.17 * a.z;
        let near = exp(-r / size);
        out.x += near * (0.45 + 1.1 * a.z);
        out.y += exp(-r * r / (size * size * 0.55)) * (0.10 + a.z);
        out.w += near * mixed(c, 306u);
        for (var n = 0; n < 3; n++) {
            let b = town(c + vec2<i32>(select(1, 0, n == 1), select(1, 0, n == 0)));
            let ab = b.xy - a.xy;
            let off = length(v - ab * clamp(dot(v, ab) / dot(ab, ab), 0.0, 1.0));
            out.z = max(out.z, exp(-off * off / 0.00022) * smoothstep(0.03, 0.40, a.z + b.z));
        }
    }
    return out;
}

// The storm on this side of the world: where its eye is on the ground's plane, and how wide it is.
const STORM = vec2<f32>(-0.066, 0.006);
const STORM_WIDE = 0.030;

fn turned(v: vec2<f32>, s: f32, c: f32) -> vec2<f32> {
    return vec2<f32>(v.x * c - v.y * s, v.x * s + v.y * c);
}

// The ground at `p` (on the world, unit), seen along `d` from `t` off, the air's light on it left out.
fn ground(p: vec3<f32>, d: vec3<f32>, t: f32) -> vec3<f32> {
    let time = orbit.ahead.w;
    let flashing = orbit.moon.w;
    let out_ = cross(orbit.east.xyz, orbit.north.xyz);
    let local = vec3<f32>(dot(p, orbit.east.xyz), dot(p, orbit.north.xyz), dot(p, out_));
    // (All of it that is ever seen lies well within a half turn of the middle of this plane.)
    let g = local.xy / max(local.z, 0.05);
    let level = max(-dot(p, d), 0.004);
    let ahead = d - p * dot(p, d);
    let away = normalize(vec2<f32>(dot(ahead, orbit.east.xyz), dot(ahead, orbit.north.xyz)) + vec2<f32>(1e-5, 0.0));
    let aside = vec2<f32>(-away.y, away.x);
    let across = max(t * orbit.eye.w, 1e-6);
    let deep = across / level;
    let far = smoothstep(0.0009, 0.0045, deep);

    // Clouds: two winds' worth, and the storm that draws them round its eye. What stands higher
    // towards the moon shades them.
    let from_eye = (g - STORM) / STORM_WIDE;
    let out_of_it = length(from_eye);
    let turn = 5.4 * exp(-out_of_it * 0.95) + time * 0.016 * exp(-out_of_it * 1.2);
    let s = sin(turn);
    let c_ = cos(turn);
    let q = STORM + turned(from_eye, s, c_) * STORM_WIDE;
    let bend = vec2<f32>(billows(q * 13.0 + time * 0.002, 3, 71u), billows(q * 13.0 - 5.0, 3, 83u)) - 0.5;
    let blown = q * vec2<f32>(20.0, 29.0) + bend * 3.2 + vec2<f32>(time * 0.005, 0.0);
    let wisps = billows(blown, 7, 97u);
    let to_moon = turned(normalize(vec2<f32>(dot(orbit.moon.xyz, orbit.east.xyz), dot(orbit.moon.xyz, orbit.north.xyz))), s, c_);
    let relief = clamp(0.40 + (wisps - billows(blown + to_moon * 0.16, 7, 97u)) * 6.0, 0.0, 1.0);
    let storm = exp(-out_of_it * out_of_it * 0.55);
    let sheet = 0.075 * (billows(g * 7.0 + 11.0, 2, 89u) - 0.5);
    let cover = wisps + sheet + storm * 0.21 - 0.60 * smoothstep(0.19, 0.06, out_of_it);
    let cloud = smoothstep(0.470, 0.66, cover);

    // Lands and seas, and the people on the low land.
    let height = billows(g * 10.5 + vec2<f32>(4.1, 7.3), 7, 7u);
    let land = smoothstep(0.494, 0.504, height);
    let lowland = land * (1.0 - smoothstep(0.575, 0.66, height));
    let folk = people(g) * vec4<f32>(lowland, lowland, lowland, 1.0);
    let many = clamp(folk.x * 1.15, 0.0, 0.95);
    var city = 0.0;
    if (many + folk.z > 0.012) {
        city = lights(g, 0.0021, many * 0.42, across, level, away, 131u) * 1.45
            + lights(g, 0.00098, many, across, level, away, 151u) * 0.80
            + lights(g, 0.00050, clamp(many * many * 1.7 + folk.z * 0.62, 0.0, 1.0), across, level, away, 161u) * 0.42;
    }
    let white = smoothstep(0.35, 0.85, folk.w / max(folk.x, 0.02) * 0.45);
    let lamps = mix(vec3<f32>(1.0, 0.60, 0.25), vec3<f32>(0.92, 0.90, 0.86), white * 0.75);
    let lit = lamps * (city * 0.92 + folk.y * 0.16 + many * many * 0.035);

    // The war: fronts burning across the lands, the guns along them flashing.
    let war = orbit.size.w;
    let field = billows(g * 9.0 + 41.0, 4, 201u) - 0.5;
    let fought = smoothstep(0.44, 0.60, noise(g * 8.0 + 3.7, 202u)) * land * war;
    let front = exp(-field * field / 0.000030) * fought;
    let smoke = exp(-field * field / 0.00065) * fought;
    var guns = vec3<f32>(0.0);
    if (smoke > 0.02) {
        let side = 0.0030;
        let base = vec2<i32>(floor(g / side - 0.5));
        for (var k = 0; k < 4; k++) {
            let cell = base + vec2<i32>(k & 1, k >> 1u);
            let turn_ = time * (0.40 + 0.9 * mixed(cell, 211u)) + mixed(cell, 212u) * 7.0;
            let round = i32(floor(turn_));
            let shot = fract(turn_);
            if (mixed(cell + vec2<i32>(round * 17, round * 5), 213u) > 0.66) {
                continue;
            }
            let place = (vec2<f32>(cell) + 0.15 + 0.7 * vec2<f32>(mixed(cell + round, 214u), mixed(cell - round, 215u))) * side;
            let off = g - place;
            let there = vec2<f32>(dot(off, away) * level, dot(off, aside)) / across;
            let heat = mix(0.35, exp(-shot * 9.0) * smoothstep(0.0, 0.03, shot), flashing);
            let colour = mix(vec3<f32>(1.0, 0.60, 0.24), vec3<f32>(0.50, 0.82, 1.0), step(0.84, mixed(cell, 216u)));
            guns += colour * heat * (exp(-dot(there, there) * 0.34) * 3.6 + exp(-dot(off, off) / (side * side * 0.055)) * 0.34);
        }
    }
    let embers = pow(noise(g * 1250.0 + time * 0.05, 217u), 5.0) * (1.0 - far) + 0.16;
    let burning = vec3<f32>(1.0, 0.34, 0.08) * front * embers * 1.5 + guns * smoothstep(0.02, 0.30, smoke);

    // Lightning in the thick of the clouds.
    var bolt = 0.0;
    if (cover > 0.56 && flashing > 0.0) {
        let side = 0.0125;
        let base = vec2<i32>(floor(g / side - 0.5));
        for (var k = 0; k < 4; k++) {
            let cell = base + vec2<i32>(k & 1, k >> 1u);
            let turn_ = time * (0.25 + 0.55 * mixed(cell, 231u)) + mixed(cell, 232u) * 9.0;
            let round = i32(floor(turn_));
            if (mixed(cell + vec2<i32>(round * 13, round * 7), 233u) > 0.26 + 0.40 * storm) {
                continue;
            }
            let shot = fract(turn_);
            let off = g - (vec2<f32>(cell) + 0.3 + 0.4 * vec2<f32>(mixed(cell + round, 234u), mixed(cell - round, 235u))) * side;
            bolt += exp(-dot(off, off) / 0.0000135) * exp(-shot * 13.0) * (0.55 + 0.45 * cos(shot * 95.0));
        }
        bolt *= flashing;
    }

    // The warheads that came down here: the light they throw, and the ring that runs out from them.
    var lit_up = vec3<f32>(0.0);
    for (var k = 0; k < STRIKES; k++) {
        let age = orbit.came[k].x;
        if (age < 0.0 || age > 6.0 || orbit.came[k].z > 0.5) {
            continue;
        }
        let off = distance(p, orbit.to[k].xyz);
        let hot = mix(vec3<f32>(1.0, 0.36, 0.09), vec3<f32>(1.0, 0.88, 0.72), exp(-age * 2.2));
        let flash = mix(0.35, 1.0, flashing) * exp(-age * 3.2);
        lit_up += hot * (exp(-off / 0.0085) * (3.4 * flash + 0.95 * exp(-age * 0.9)) + exp(-off / 0.034) * 0.55 * flash);
        let ring = (off - 0.003 - 0.026 * (1.0 - exp(-age * 1.05))) / (0.00055 + 0.0011 * age);
        lit_up += vec3<f32>(1.0, 0.70, 0.44) * exp(-ring * ring) * 1.6 * exp(-age * 1.75);
    }

    // What light the night has: the moon's, and its long glitter on the water.
    let moon = vec3<f32>(0.41, 0.57, 1.10) * (0.24 + 0.76 * smoothstep(0.02, 0.42, dot(p, orbit.moon.xyz)));
    let half_way = normalize(orbit.moon.xyz - d);
    let wind = billows(g * vec2<f32>(38.0, 64.0) + bend * 2.0, 4, 241u);
    let glitter = pow(max(dot(p, half_way), 0.0), 170.0) * (0.45 + 1.1 * smoothstep(0.30, 0.72, wind));
    let water = vec3<f32>(0.0008, 0.0022, 0.0054) + moon * glitter * 0.100;
    let rough = clamp(0.5 + (height - billows(g * 10.5 + vec2<f32>(4.1, 7.3) + to_moon * 0.05, 5, 7u)) * 9.0, 0.0, 1.0);
    let soil = moon * vec3<f32>(0.0350, 0.0250, 0.0185) * (0.22 + 1.25 * rough) + vec3<f32>(1.0, 0.45, 0.16) * smoke * 0.030;
    var c = mix(water, soil, land) + lit + burning + lit_up * mix(vec3<f32>(0.025, 0.035, 0.05), vec3<f32>(0.115, 0.10, 0.085), land);
    let thick = 0.30 + 1.0 * smoothstep(0.47, 0.80, cover);
    let on_clouds = moon * 0.118 * (0.13 + 1.35 * relief) * thick
        + lamps * (folk.x * 0.020 + folk.y * 0.045)
        + vec3<f32>(1.0, 0.42, 0.14) * smoke * 0.06
        + lit_up * 0.30 * (0.30 + 1.1 * relief)
        + vec3<f32>(0.60, 0.74, 1.0) * bolt * (0.35 + 0.95 * wisps) * 0.95;
    c = mix(c, on_clouds + (lit + burning) * 0.16, cloud * 0.95);

    // The first sun on it, low over the ground, on the clouds' tops above all.
    let mu = dot(p, orbit.sun.xyz);
    let dawn = exp(-depth_to_sun(1.0015, mu)) * past_the_ground(1.0015, mu) * smoothstep(-0.055, 0.03, mu);
    c += orbit.light.rgb * dawn * (max(mu, 0.0) + 0.050) * mix(mix(vec3<f32>(0.02, 0.05, 0.09), vec3<f32>(0.16, 0.14, 0.10), land), vec3<f32>(0.85), cloud) * 0.8;
    return c;
}

// ---- Fire over it --------------------------------------------------------------------------

// What the missiles that have ended look like at pixel `at`: a fireball standing on the ground where one
// came down, a burst and its shell in space where one was shot down.
fn bursts(at: vec2<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let flashing = mix(0.35, 1.0, orbit.moon.w);
    for (var k = 0; k < STRIKES; k++) {
        let age = orbit.came[k].x;
        if (age < 0.0 || age > 4.0 || orbit.burst[k].w <= 0.0) {
            continue;
        }
        let px = orbit.burst[k].z;
        let v = at - orbit.burst[k].xy;
        if (orbit.came[k].z < 0.5) {
            let size = max((0.0007 + 0.0017 * (1.0 - exp(-age * 2.4))) * px, 1.5);
            let r = (v + vec2<f32>(0.0, size * (0.5 + 0.60 * min(age, 2.5)))) / size;
            let near = exp(-dot(r, r) * 0.75);
            if (near > 0.004) {
                let boil = billows(r * 1.15 + vec2<f32>(f32(k) * 9.7, age * 0.9), 4, 251u);
                let body = smoothstep(0.26, 0.62, near * (0.42 + 1.15 * boil));
                let heat = exp(-age * 1.15) * mix(0.45 + 1.1 * boil, 1.0, exp(-age * 4.0));
                let hot = mix(vec3<f32>(1.0, 0.22, 0.04), vec3<f32>(1.0, 0.90, 0.74), clamp(heat * 1.25 - 0.12, 0.0, 1.0));
                c += hot * mix(body, near, 0.15 + 0.85 * exp(-age * 1.6)) * 6.0 * heat * heat;
            }
            c += vec3<f32>(1.0, 0.80, 0.58) * (0.42 * flashing * exp(-age * 4.2) + 0.030 * exp(-age * 1.4)) / (1.0 + dot(r, r) * 0.32);
        } else {
            let size = max((0.0006 + 0.0011 * (1.0 - exp(-age * 5.0))) * px, 1.3);
            let r = v / size;
            let blue = mix(vec3<f32>(0.30, 0.55, 1.0), vec3<f32>(0.86, 0.95, 1.0), exp(-age * 3.0));
            c += blue * (exp(-dot(r, r)) * 6.0 * exp(-age * 3.6) + 0.30 * flashing * exp(-age * 5.0) / (1.0 + dot(r, r) * 0.22));
            let shell = (length(v) - (0.0012 + 0.0115 * (1.0 - exp(-age * 1.5))) * px) / (0.8 + 1.7 * age);
            c += vec3<f32>(0.42, 0.68, 1.0) * (exp(-shell * shell) * 0.34 + smoothstep(0.0, -9.0, shell) * 0.022) * exp(-age * 1.9);
            let star = abs(v) / max(orbit.size.y / 1080.0, 0.6);
            c += vec3<f32>(0.70, 0.86, 1.0) * (exp(-star.y * 1.5 - star.x * 0.055) + exp(-star.x * 1.5 - star.y * 0.085)) * 1.1 * flashing * exp(-age * 7.0);
        }
    }
    return c;
}

// ---- The lens ------------------------------------------------------------------------------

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

// The light as the interface shows it: bright light runs out into white, and a hair of noise keeps the
// dark falls from banding.
fn shown(light: vec3<f32>, at: vec2<f32>) -> vec3<f32> {
    let x = light * orbit.size.z;
    let most = max(x.r, max(x.g, x.b));
    let paler = mix(x, vec3<f32>(most), 0.32 * smoothstep(0.8, 5.0, most));
    let c = 1.0 - exp(-paler * (1.0 + 0.25 * paler));
    let e = select(1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c < vec3<f32>(0.0031308));
    let grain = fract(52.9829189 * fract(0.06711056 * at.x + 0.00583715 * at.y)) - 0.5;
    return clamp(e + grain * 1.6 / 255.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// ---- The picture ---------------------------------------------------------------------------

@fragment
fn fs_orbit(in: Whole) -> @location(0) vec4<f32> {
    let at = in.position.xy;
    let to_edge = (at / orbit.size.xy * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);
    let d = normalize(orbit.ahead.xyz + orbit.right.xyz * (orbit.right.w * to_edge.x) + orbit.up.xyz * (orbit.up.w * to_edge.y));
    let o = orbit.eye.xyz;
    let b = dot(o, d);
    let c = dot(o, o);
    // How near the ray comes to the world's middle, and where it meets its air and its ground.
    let low = sqrt(max(c - b * b, 0.0));
    let top = 1.0 + orbit.air.w * 9.0;
    var light = vec3<f32>(0.0);
    let to_the_air = top * top - low * low;
    var t0 = 0.0;
    var t1 = 0.0;
    if (to_the_air > 0.0) {
        let half_chord = sqrt(to_the_air);
        t0 = max(-b - half_chord, 0.0);
        t1 = max(-b + half_chord, 0.0);
    }
    // (The limb's edge antialiased over a pixel.)
    let past = (1.0 - low) / max(-b * orbit.eye.w, 1e-6);
    let on_it = select(0.0, clamp(past + 0.5, 0.0, 1.0), b < 0.0);
    if (on_it < 1.0) {
        var behind = sky(d);
        let a = angle_between(d, orbit.sun.xyz);
        let r = min(a / orbit.sun.w, 1.0);
        let round = clamp((orbit.sun.w - a) / max(orbit.eye.w, 1e-6) + 0.5, 0.0, 1.0);
        behind += orbit.light.rgb * orbit.light.w * round * (1.0 - 0.55 * (1.0 - sqrt(max(1.0 - r * r, 0.0))));
        let air = air_along(o, d, t0, t1);
        // (The upper air's own faint light, a thin line all along the limb.)
        let over = (low - 1.0 - 0.0165) / 0.0016;
        behind += vec3<f32>(0.30, 0.62, 0.34) * exp(-over * over) * 0.011;
        light += (behind * air.through + air.glow) * (1.0 - on_it);
    }
    if (on_it > 0.0) {
        let meets = max(-b - sqrt(max(1.0 - low * low, 0.0)), 0.0);
        let p = normalize(o + d * meets);
        let air = air_along(o, d, t0, meets);
        // (And what the moon lights of the air before the far ground.)
        let veil = (vec3<f32>(1.0) - air.through) * vec3<f32>(0.0042, 0.0078, 0.0155);
        light += (ground(p, d, meets) * air.through + air.glow + veil) * on_it;
    }
    light += bursts(at) + glare(at, d);
    // (The picture's corners a little darker.)
    let corner = to_edge * vec2<f32>(0.62, 0.55);
    light *= 1.0 - 0.42 * smoothstep(0.35, 1.05, dot(corner, corner));
    return vec4<f32>(shown(light, at), 1.0);
}

// ---- Through the clouds --------------------------------------------------------------------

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
    let through = orbit.east.w;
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
    let afar = shade * 0.75 + warm * (0.07 + 0.55 * glow);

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
                var c = shade * (0.40 + 0.80 * clamp(y * 0.8, 0.0, 1.0)) + warm * (lit * (0.10 + 0.50 * glow + 0.22 * day) + edge * edge * (0.05 + 0.75 * glow));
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
        light += (shade * (0.90 + 0.9 * rush) + warm * (0.16 + 0.50 * glow + 0.34 * rush)) * mist * clear;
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

// ---- The missiles' trails ------------------------------------------------------------------

struct Trail {
    @builtin(position) position: vec4<f32>,
    // How far across it (-1..1) and along it (0 its end, 1 the missile).
    @location(0) at: vec2<f32>,
    @location(1) bright: f32,
    // How much of the sun is on it, and what is left of its fire as it widens.
    @location(2) sun: f32,
    @location(3) thin: f32,
};

const STEPS = 56u;

fn on_its_way(k: u32, s: f32) -> vec3<f32> {
    let a = orbit.from_[k].xyz;
    let b = orbit.to[k].xyz;
    let whole = acos(clamp(dot(a, b), -1.0, 1.0));
    let there = (a * sin((1.0 - s) * whole) + b * sin(s * whole)) / max(sin(whole), 1e-4);
    return normalize(there) * (1.0 + orbit.to[k].w * 4.0 * s * (1.0 - s));
}

fn in_picture(p: vec3<f32>) -> vec3<f32> {
    let v = p - orbit.eye.xyz;
    let z = dot(v, orbit.ahead.xyz);
    return vec3<f32>(vec2<f32>(dot(v, orbit.right.xyz) / orbit.right.w, dot(v, orbit.up.xyz) / orbit.up.w) / max(z, 1e-4), z);
}

@vertex
fn vs_arc(@builtin(vertex_index) index: u32, @builtin(instance_index) k: u32) -> Trail {
    let corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0));
    var corner = corners;
    let c = corner[index % 6u];
    let head = clamp(orbit.from_[k].w, 0.0, orbit.came[k].w);
    let part = index / 6u;
    let along = min((f32(part) + c.y) / f32(STEPS), 1.0);
    // (Close steps by the missile, where it is bright.)
    let end = max(head - 0.70, 0.0);
    let s = mix(end, head, 1.0 - (1.0 - along) * (1.0 - along));
    let p = on_its_way(k, s);
    let q = in_picture(p);
    let next = in_picture(on_its_way(k, s + 0.004));
    let step_ = (next.xy - q.xy) * orbit.size.xy;
    let side = normalize(vec2<f32>(-step_.y, step_.x) + vec2<f32>(1e-6, 0.0));
    let scale = max(orbit.size.y / 1080.0, 0.7);
    // Out of the world's shadow the sun is on its smoke, which spreads where there is no air to hold it.
    let sunward = dot(p, orbit.sun.xyz);
    let off_axis = length(p - orbit.sun.xyz * sunward);
    let lit = select(smoothstep(0.9990, 1.0130, off_axis), 1.0, sunward > 0.0);
    let old = 1.0 - s / max(head, 1e-3);
    let spread = 6.5 * pow(old, 0.8) * lit * smoothstep(1.004, 1.030, length(p));
    let wide = (1.7 + spread + 3.6 * smoothstep(0.965, 1.0, along)) * scale;
    // (One quad more past the missile rounds its light off.)
    let past = select(0.0, c.y, part == STEPS);
    let on = normalize(step_ + vec2<f32>(1e-6, 0.0)) * past * wide * 1.6;
    // Behind the world it is not seen.
    let o = orbit.eye.xyz;
    let d = normalize(p - o);
    let b = dot(o, d);
    let low = sqrt(max(dot(o, o) - b * b, 0.0));
    let hidden = select(0.0, 1.0 - smoothstep(0.9994, 1.0004, low), -b < distance(p, o));
    var out: Trail;
    let flies = step(0.0, orbit.from_[k].w) * step(0.02, q.z);
    out.position = vec4<f32>(q.xy + (side * c.x * wide + on) * 2.0 / orbit.size.xy, 0.0, 1.0) * vec4<f32>(flies, flies, 1.0, 1.0);
    out.at = vec2<f32>(c.x, along + past);
    out.bright = orbit.came[k].y * (1.0 - hidden) * flies;
    out.sun = lit;
    out.thin = 1.7 / (1.7 + spread * 0.55);
    return out;
}

@fragment
fn fs_arc(in: Trail) -> @location(0) vec4<f32> {
    let past = max(in.at.y - 1.0, 0.0) * 1.6;
    let across = exp(-(in.at.x * in.at.x + past * past) * 3.4);
    let near = min(in.at.y, 1.0);
    let hot = smoothstep(0.955, 1.0, near);
    let ember = vec3<f32>(1.0, 0.50, 0.22) * pow(near, 5.0) * 0.75;
    let plume = vec3<f32>(1.0, 0.86, 0.70) * pow(near, 0.9) * 0.58 * in.sun * in.thin;
    let c = (ember + plume + vec3<f32>(0.20, 0.22, 0.27) * pow(near, 1.6) * 0.40 + vec3<f32>(1.0, 0.88, 0.70) * hot * 3.4) * across * in.bright;
    return vec4<f32>(1.0 - exp(-c * 1.4), 0.0);
}
