// The world from orbit, what its shaders share (orbit.rs): `orbit.wgsl` the sky and the world itself,
// `orbit_war.wgsl` what flies over it and what comes down on it, and the whole as it is shown (the first two
// into a picture of light, the last out of it, sRGB-encoded as the interface's own are), `orbit_deck.wgsl`
// the clouds the eye falls through at the end. Lengths are in the world's radii, its middle at the origin.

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
    // How far the ground has gone by under the eye (x, radians, less what the pictures' square begins with),
    // and how far through the clouds over its lands the eye is (w): 0 over them, 1 under them.
    gone: vec4<f32>,
    // Towards the moon (xyz), and how much of what flashes is let flash (w, 0..1).
    moon: vec4<f32>,
    // The clouds' light where they part (rgb): in the shade, and what the sun or the moon adds to that.
    shade: vec4<f32>,
    lit: vec4<f32>,
    // What has come down on the world lately: where (xyz) and how long ago (w, seconds; under 0: nothing);
    // and how great it was (x), a number of its own (y, 0..1) and whether it was high over the world (z, 1).
    hits: array<vec4<f32>, 16>,
    great: array<vec4<f32>, 16>,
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

// What light falls on a place where the sun stands so high (`mu`, the sine of it; under 0: it is down): the
// dusk's, which comes up over some ten degrees from the last of the night's blue to the first red. (As much
// of it as there is to the moon's light would be white where the sun is about to rise: it is held back.)
struct Dusk {
    // From all over the sky, and from over the limb alone.
    blue: vec3<f32>,
    rose: vec3<f32>,
};

fn dusk(mu: f32) -> Dusk {
    let down = clamp(mu * 57.3, -24.0, 6.0);
    let blue = exp(min(down + 1.0, 0.0) * 0.36);
    let rose = exp(-pow((down + 1.8) * 0.285, 2.0));
    return Dusk(vec3<f32>(0.044, 0.084, 0.170) * blue, vec3<f32>(0.330, 0.128, 0.050) * rose);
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
