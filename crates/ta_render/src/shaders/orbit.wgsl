// The world from orbit by night, the sun about to come over its limb (orbit.rs): the sky behind it and the
// world itself. Its weather, its lands and its cities' lights are pictures (`crates/ta_render/orbit`, painted
// by tools/orbit/world.py), its clouds marched through as they stand over the ground; the air over it all is
// worked out (orbit_common.wgsl).

@group(1) @binding(0) var pictured: sampler;
// How high the clouds stand (0..1 of CLOUDS_HIGH), how the moon lights them and how the first sun does.
@group(1) @binding(1) var clouds_high: texture_2d<f32>;
@group(1) @binding(2) var clouds_moon: texture_2d<f32>;
@group(1) @binding(3) var clouds_sun: texture_2d<f32>;
// How the moon lights the lands, how far a place is from the shore (a half on it, more inland), and how thick
// its lights are (the square root of it).
@group(1) @binding(4) var land_lit: texture_2d<f32>;
@group(1) @binding(5) var land_shore: texture_2d<f32>;
@group(1) @binding(6) var land_lights: texture_2d<f32>;

// The pictures' square on the ground: how wide it is, and where its corner lies (orbit.rs has them too).
const SIDE = 0.64;
const CORNER = vec2<f32>(-0.31, -0.115);
// How high the highest clouds stand.
const CLOUDS_HIGH = 0.0017;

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

// ---- The world by night --------------------------------------------------------------------

// The place of the ground under `p`: how far to the side of the eye's course it lies, and how far along it.
fn place(p: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(asin(clamp(p.x / length(p), -1.0, 1.0)), atan2(-p.z, p.y) + orbit.gone.x);
}

// Where in the pictures that is (north is up in them).
fn on_it(g: vec2<f32>) -> vec2<f32> {
    let at = (g - CORNER) / SIDE;
    return vec2<f32>(at.x, -at.y);
}

// What is seen of the world along `d` from `o`: from where the ray comes into the clouds' height (`t0`) to the
// ground it meets, or out of them again (`t1`). `there`: whether there is ground.
fn world(o: vec3<f32>, d: vec3<f32>, t0: f32, t1: f32, there: bool) -> vec4<f32> {
    let time = orbit.ahead.w;
    let flashing = orbit.moon.w;
    let end = o + d * t1;
    let p = normalize(end);
    let g = place(end);
    // How a pixel lies on the ground: so wide, so deep, and which way the eye looks over it.
    let level = clamp(-dot(p, d), 0.004, 1.0);
    let ahead = d - p * dot(p, d);
    let on = normalize(vec2<f32>(p.y, p.z));
    let away = normalize(vec2<f32>(ahead.x / max(length(p.yz), 0.1), ahead.y * on.y - ahead.z * on.x) + vec2<f32>(1e-6, 0.0));
    let aside = vec2<f32>(-away.y, away.x);
    let across = max(t1 * orbit.eye.w, 1e-6);
    let deep = across / level;
    let du = vec2<f32>(aside.x, -aside.y) * across / SIDE;
    let dv = vec2<f32>(away.x, -away.y) * min(deep, across * 16.0) / SIDE;

    // The warheads that came down here: their light on all that is round them, and the nearest of them, which has
    // blown the clouds apart over it.
    var struck = vec3<f32>(0.0);
    var nearest = vec3<f32>(0.0);
    var open = 0.0;
    var ring = 0.0;
    for (var k = 0; k < 16; k++) {
        let age = orbit.hits[k].w;
        let great = max(orbit.great[k].x, 0.1);
        let off = distance(p, orbit.hits[k].xyz) / great;
        if (age < 0.0 || off > 0.075 || orbit.great[k].z > 0.5) {
            continue;
        }
        let hot = mix(vec3<f32>(1.0, 0.30, 0.070), vec3<f32>(1.0, 0.84, 0.64), exp(-age * 1.9));
        let flash = mix(0.30, 1.0, flashing) * exp(-age * 3.2);
        struck += hot * (exp(-off / 0.0036) * (4.2 * flash + 0.95 * exp(-age * 0.62)) + exp(-off / 0.0135) * (0.85 * flash + 0.035 * exp(-age * 0.7)));
        // (A wave of pressure runs out from it over the clouds.)
        let front = 0.0015 + 0.0150 * (1.0 - exp(-age * 0.42));
        let edge = (off - front) / (0.00045 + 0.0011 * (1.0 - exp(-age * 0.5)));
        ring += exp(-edge * edge) * exp(-age * 0.95) * smoothstep(0.05, 0.35, age);
        let wide = 0.0042 * great * (1.0 - exp(-age * 1.6)) * smoothstep(8.3, 5.0, age);
        if (wide > open) {
            open = wide;
            nearest = orbit.hits[k].xyz;
        }
    }

    // What light there is: the moon's, the dusk's and the first sun's, on the clouds sooner than on the ground.
    let mu = dot(p, orbit.sun.xyz);
    let moon = vec3<f32>(0.092, 0.140, 0.262) * smoothstep(-0.05, 0.30, dot(p, orbit.moon.xyz));
    let shine = dusk(mu);
    // (The sun is on the tops before the ground under them has it.)
    let over = 1.0 + 0.5 * CLOUDS_HIGH;
    let sun = orbit.light.rgb * exp(-depth_to_sun(over, mu)) * past_the_ground(over, mu);

    // The clouds, from the height of their highest tops down to the ground: what each step of the way goes
    // through of those that stand there, as they are lit where it meets them.
    let steps = 14;
    let ds = max(t1 - t0, 0.0) / f32(steps);
    let along = vec2<f32>(away.x, -away.y) * max(ds * sqrt(1.0 - level * level), across) / SIDE;
    var clear = 1.0;
    var lies = vec2<f32>(0.0);
    var tops = 0.0;
    var seen = 0.0;
    var moonlit = 0.0;
    var on_them = vec3<f32>(0.0);
    var last = vec4<f32>(on_it(place(o + d * t0)), length(o + d * t0) - 1.0, -1.0);
    for (var i = 1; i <= steps; i++) {
        let q = o + d * (t0 + f32(i) * ds);
        let r = length(q);
        let u = on_it(place(q));
        var high = textureSampleGrad(clouds_high, pictured, u, du, along).r;
        if (open > 0.0) {
            high *= mix(0.12, 1.0, smoothstep(0.55, 1.15, distance(q / r, nearest) / open));
        }
        // How far under the clouds' tops it is there: between this step and the last it came in, or went out.
        let here = vec4<f32>(u, r - 1.0, high * CLOUDS_HIGH - (r - 1.0));
        if (here.w > 0.0 || last.w > 0.0) {
            var some = 1.0;
            var met = mix(last.xy, u, 0.5);
            if (last.w <= 0.0) {
                // (Where it came in, looked for once more between the two.)
                var at = -last.w / max(here.w - last.w, 1e-9);
                let there_ = mix(last.xyz, here.xyz, at);
                let under = textureSampleGrad(clouds_high, pictured, there_.xy, du, du).r * CLOUDS_HIGH - there_.z;
                if (under > 0.0) {
                    at *= -last.w / max(under - last.w, 1e-9);
                } else {
                    at += (1.0 - at) * -under / max(here.w - under, 1e-9);
                }
                met = mix(last.xy, u, at);
                some = 1.0 - at;
            } else if (here.w <= 0.0) {
                some = last.w / max(last.w - here.w, 1e-9);
                met = mix(last.xy, u, some * 0.5);
            }
            // (Thick in the thick of them, a veil where they only just are.)
            let gone = exp(-some * ds / CLOUDS_HIGH * 15.0 * pow(high + 0.02, 1.3));
            let much = clear * (1.0 - gone);
            if (much > 0.004) {
                let by_moon = textureSampleGrad(clouds_moon, pictured, met, du, dv).r;
                let by_sun = textureSampleGrad(clouds_sun, pictured, met, du, dv).r;
                on_them += (moon * (0.020 + 2.05 * pow(by_moon, 2.7)) + shine.blue * (0.30 + 0.35 * by_moon) + shine.rose * (0.06 + 1.25 * pow(by_sun, 1.7))
                    + sun * (0.03 + 0.97 * by_sun) * 0.62 + struck * (0.14 + 0.62 * by_sun)) * much;
                moonlit += by_moon * much;
                lies += met * much;
                tops += high * much;
                seen += much;
            }
            clear *= gone;
            if (clear < 0.01) {
                break;
            }
        }
        last = here;
    }

    var c = vec3<f32>(0.0);
    let uv = on_it(g);
    if (there && clear > 0.004) {
        // Lands and seas.
        let shore = textureSampleGrad(land_shore, pictured, uv, du, dv).r - 0.5;
        let wide = clamp(sqrt(across * min(deep, across * 16.0)) / SIDE * 420.0, 0.010, 0.40);
        let land = smoothstep(-wide, wide, shore);
        let lit = textureSampleGrad(land_lit, pictured, uv, du, dv).r;
        // The sea mirrors the sky over the limb, and the moon in a long path of glitter.
        let fresnel = 0.02 + 0.98 * pow(1.0 - level, 5.0);
        let half_way = normalize(orbit.moon.xyz - d);
        let wind = textureSampleGrad(clouds_high, pictured, uv * 2.3 + 0.31, du * 2.3, dv * 2.3).r;
        let glitter = pow(max(dot(p, half_way), 0.0), mix(420.0, 150.0, wind));
        let shelf = exp(min(shore, 0.0) * 42.0);
        let water = vec3<f32>(0.0011, 0.0027, 0.0062) + vec3<f32>(0.0010, 0.0050, 0.0058) * shelf
            + moon * glitter * 1.10 + (shine.blue + shine.rose) * (0.035 + 0.55 * fresnel);
        let soil = vec3<f32>(1.0, 0.94, 0.86) * lit * (moon * 0.55 + shine.blue * 0.45 + shine.rose * 0.28) + vec3<f32>(0.0016, 0.0018, 0.0022);
        c = mix(water, soil, land);
        // Its people's lights: thick and white in the great cities' middles, amber out along the roads.
        let lamp = textureSampleGrad(land_lights, pictured, uv, du, dv).r;
        let lamps = lamp * lamp;
        let white = smoothstep(0.30, 0.95, lamp);
        let day = smoothstep(-0.10, -0.01, mu);
        let town = mix(vec3<f32>(1.0, 0.56, 0.20), vec3<f32>(1.0, 0.86, 0.66), white) * (lamps * 1.9 + lamp * 0.035) * (1.0 - 0.85 * day);
        // (Dark where a warhead fell.)
        var dark = 1.0;
        for (var k = 0; k < 16; k++) {
            let age = orbit.hits[k].w;
            if (age >= 0.0) {
                let off = distance(p, orbit.hits[k].xyz) / max(orbit.great[k].x, 0.1);
                dark *= 1.0 - smoothstep(0.0, 0.5, age) * smoothstep(0.013, 0.005, off);
            }
        }
        c += town * dark + struck * mix(vec3<f32>(0.020, 0.030, 0.045), vec3<f32>(0.16, 0.13, 0.10), land);
        c *= clear;
    }
    if (seen > 0.0) {
        let u = lies / seen;
        let top = tops / seen;
        // The cities' glow comes up through them, softly.
        let town = max(textureSampleLevel(land_lights, pictured, u, 4.6).r - 0.10, 0.0);
        on_them += vec3<f32>(1.0, 0.50, 0.17) * town * town * (1.0 - 0.45 * top) * 0.80 * seen;
        on_them += (moon * 1.6 + shine.blue + shine.rose + vec3<f32>(0.10, 0.060, 0.035)) * ring * seen;
        // Lightning in the thick of them.
        if (flashing > 0.0 && top > 0.35) {
            on_them += vec3<f32>(0.62, 0.74, 1.0) * lightning(g, time) * (0.3 * seen + 0.9 * moonlit) * flashing * smoothstep(0.35, 0.65, top);
        }
        c += on_them;
    }
    return vec4<f32>(c, clear);
}

// How bright the lightning under the clouds at `g` is now.
fn lightning(g: vec2<f32>, time: f32) -> f32 {
    let side = 0.0125;
    let base = vec2<i32>(floor(g / side - 0.5));
    var bolt = 0.0;
    for (var k = 0; k < 4; k++) {
        let cell = base + vec2<i32>(k & 1, k >> 1u);
        let turn = time * (0.22 + 0.45 * mixed(cell, 231u)) + mixed(cell, 232u) * 9.0;
        let round = i32(floor(turn));
        if (mixed(cell + vec2<i32>(round * 13, round * 7), 233u) > 0.24) {
            continue;
        }
        let shot = fract(turn);
        let off = g - (vec2<f32>(cell) + 0.3 + 0.4 * vec2<f32>(mixed(cell + round, 234u), mixed(cell - round, 235u))) * side;
        bolt += (exp(-dot(off, off) / 0.0000060) * 0.8 + exp(-dot(off, off) / 0.000040) * 0.35) * exp(-shot * 15.0) * (0.55 + 0.45 * cos(shot * 110.0));
    }
    return bolt;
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
    // How near the ray comes to the world's middle, and where it meets its air, its clouds and its ground.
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
    let on_ground = select(0.0, clamp(past + 0.5, 0.0, 1.0), b < 0.0);
    let clouds = 1.0 + CLOUDS_HIGH;
    let to_the_clouds = clouds * clouds - low * low;
    // (How much of it is the world or its clouds: their edges are made even as it is shown.)
    var solid = 0.0;
    if (on_ground < 1.0) {
        var behind = sky(d);
        let a = angle_between(d, orbit.sun.xyz);
        let r = min(a / orbit.sun.w, 1.0);
        let round = clamp((orbit.sun.w - a) / max(orbit.eye.w, 1e-6) + 0.5, 0.0, 1.0);
        behind += orbit.light.rgb * orbit.light.w * round * (1.0 - 0.55 * (1.0 - sqrt(max(1.0 - r * r, 0.0))));
        let air = air_along(o, d, t0, t1);
        // (The upper air's own faint light, a thin line all along the limb.)
        let over = (low - 1.0 - 0.0165) / 0.0016;
        behind += vec3<f32>(0.30, 0.62, 0.34) * exp(-over * over) * 0.011;
        var through = behind * air.through + air.glow;
        // The clouds' tops that stand over the limb, before the light behind them.
        if (b < 0.0 && to_the_clouds > 0.0) {
            let half_chord = sqrt(to_the_clouds);
            let tops = world(o, d, max(-b - half_chord, 0.0), -b + half_chord, false);
            through = through * tops.a + tops.rgb * air.through;
            solid = 1.0 - tops.a;
        }
        light += through * (1.0 - on_ground);
    }
    if (on_ground > 0.0) {
        let meets = max(-b - sqrt(max(1.0 - low * low, 0.0)), 0.0);
        let begins = max(-b - sqrt(max(to_the_clouds, 0.0)), 0.0);
        let air = air_along(o, d, t0, meets);
        // (And what the moon lights of the air before the far ground.)
        let veil = (vec3<f32>(1.0) - air.through) * vec3<f32>(0.0042, 0.0078, 0.0155);
        light += (world(o, d, begins, meets, true).rgb * air.through + air.glow + veil) * on_ground;
    }
    return vec4<f32>(light, max(solid, on_ground));
}
