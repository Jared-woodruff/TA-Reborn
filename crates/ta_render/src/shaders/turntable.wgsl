// The paint shop (turntable.rs): two steel turntables with a unit on each, the floor they are let into and the
// lamps round it. The discs and the floor are cast here, pixel by pixel, among the units the battle's own shader
// draws; and here are the shade of what stands close over them, and the finish that brings the picture down to
// its size. (common.wgsl comes before this.)

struct Shop {
    // Each stand: xy its middle on the floor (world xz), z how far it has turned (radians), w how much light of
    // its own it has (below 0: there is no such stand).
    stands: array<vec4<f32>, 2>,
    // x a disc's radius, y how far its top stands over the floor, z how wide a pixel is one unit away, w the
    // exposure.
    size: vec4<f32>,
    // The spotlight: xy its middle on the floor, z how much light is left outside it, w how many of the scene's
    // pixels one of the picture's is across.
    spot: vec4<f32>,
    // The ground the shade under the units is kept for: xy its least corner, z its side; w how high over the
    // discs what is looked at reaches.
    under: vec4<f32>,
    // The camera mirrored under the discs.
    mirror: mat4x4<f32>,
};

@group(1) @binding(0) var<uniform> shop: Shop;
@group(1) @binding(1) var mirrored: texture_2d<f32>;
@group(1) @binding(2) var smooth_sampler: sampler;
// The units seen from straight below: how far up the first of them is.
@group(1) @binding(3) var below: texture_depth_2d;
@group(1) @binding(4) var scene: texture_2d<f32>;
@group(1) @binding(5) var scene_depth: texture_depth_2d;

const TAU: f32 = 6.2831853;
const WARM: vec3<f32> = vec3<f32>(1.0, 0.87, 0.68);
const COOL: vec3<f32> = vec3<f32>(0.62, 0.78, 1.0);
// Where the room ends behind the stands, how high its lamps hang (both in radii of a disc), and how far apart
// the tall ones stand along its wall.
const WALL: f32 = 5.6;
const CEILING: f32 = 7.0;
const LAMPS: f32 = 1.9;

struct VOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_whole(@builtin(vertex_index) i: u32) -> VOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: VOut;
    out.pos = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

// ---- The shade under the units ---------------------------------------------------------------

// How open the sky is over each place of the discs and the floor: what stands low over it and near it closes it.
@fragment
fn fs_under(in: VOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(below));
    let texel = shop.under.z / size.x;
    var shut = 0.0;
    var all = 0.0;
    for (var ring = 0; ring < 3; ring++) {
        let reach = shop.size.x * array<f32, 3>(0.07, 0.17, 0.34)[ring];
        for (var i = 0; i < 16; i++) {
            let turn = SHADOW_DISC[i];
            let at = clamp(vec2<i32>(in.pos.xy + turn * reach / texel), vec2<i32>(0), vec2<i32>(size) - 1);
            let up = textureLoad(below, at, 0) * shop.under.w;
            shut += 1.0 - smoothstep(0.1 * reach, 1.15 * reach, up);
            all += 1.0;
        }
    }
    return vec4<f32>(vec3<f32>(1.0 - 0.94 * shut / all), 1.0);
}

// ---- The room ---------------------------------------------------------------------------------

// A line's share of a pixel `wide` across, the pixel's middle `off` from the line's, which is `thick` to either
// side: whole where it covers it, however thin it gets.
fn line(off: f32, thick: f32, wide: f32) -> f32 {
    let r = max(wide, 1e-4) * 0.5;
    return saturate((min(off + r, thick) - max(off - r, -thick)) / (2.0 * r));
}

// How wide a pixel is on level ground `t` away along `d`, measured the way of `m`.
fn wide(t: f32, d: vec3<f32>, m: vec2<f32>) -> f32 {
    let flat = d.xz / max(length(d.xz), 1e-4);
    let along = dot(m, flat) / max(abs(d.y), 0.06);
    let side = m.x * flat.y - m.y * flat.x;
    return t * shop.size.z * sqrt(along * along + side * side);
}

// What stands round the shop, seen from `p` along `d` (`blur`: as a surface that rough mirrors it): the dark wall
// behind the stands with its tall lamps, and long ones under the ceiling.
fn room(p: vec3<f32>, d: vec3<f32>, blur: f32) -> vec3<f32> {
    let radius = shop.size.x;
    var c = vec3<f32>(0.0065, 0.0066, 0.007);
    if (d.z < -0.02) {
        let q = (p + d * ((-WALL * radius - p.z) / d.z)) / radius;
        // Panels of dark steel, a tall lamp in every other seam.
        let k = q.x / LAMPS + 0.36;
        let off = (fract(k) - 0.5) * LAMPS;
        let half_wide = 0.05;
        let soft = half_wide + blur * 1.3;
        let tall = smoothstep(0.1 - blur, 0.14 + blur, q.y) * (1.0 - smoothstep(3.4 - blur * 2.0, 3.5 + blur * 2.0, q.y));
        let lamp = exp2(-(off / soft) * (off / soft) * 2.0) * half_wide / soft;
        let hue = mix(WARM, COOL, step(0.5, fract(floor(k) * 0.5)) * 0.8);
        let far = 1.0 / (1.0 + q.x * q.x * 0.035);
        let seam = 1.0 - 0.8 * exp2(-abs(fract(k + 0.5) - 0.5) * LAMPS / (0.012 + blur) * 1.5) * step(blur, 0.01);
        c += hue * (exp2(-abs(off) * 3.2) * 0.13 * smoothstep(-0.5, 0.5, q.y)) * far * seam;
        c += hue * (lamp * 2.2 * tall * far);
    }
    if (d.y > 0.02) {
        let q = (p + d * ((CEILING * radius - p.y) / d.y)) / radius;
        let off = abs(abs(q.x) - 1.9);
        let soft = 0.16 + blur * 2.2;
        let long = smoothstep(-6.5, -5.5, q.z) * (1.0 - smoothstep(2.5, 4.5, q.z));
        c += WARM * (exp2(-(off / soft) * (off / soft) * 2.0) * 0.16 / soft * 2.0 * long);
    }
    return c;
}

// What a level surface at `p` mirrors towards `v`: the units over it, by the camera mirrored under the discs, and
// where there are none the room (rgb); smeared by `blur`, up and down the most, as a scuffed floor does.
fn mirror_image(p: vec3<f32>, v: vec3<f32>, blur: f32) -> vec3<f32> {
    let r = vec3<f32>(-v.x, v.y, -v.z);
    // (The floor lies lower than the plane the picture is mirrored in: on, to where its ray crosses that.)
    let q = p + r * (max(-p.y, 0.0) / max(r.y, 0.05));
    let c = shop.mirror * vec4<f32>(q, 1.0);
    let uv = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
    let shape = frame.screen.y / frame.screen.x;
    var sum = vec4<f32>(0.0);
    var all = 0.0;
    for (var j = -3; j <= 3; j++) {
        for (var i = -1; i <= 1; i++) {
            let o = vec2<f32>(f32(i) * 0.55 * shape + f32(j & 1) * 0.2 * shape, f32(j)) * blur;
            let share = exp2(-f32(j * j) * 0.22 - f32(i * i) * 0.5);
            sum += textureSampleLevel(mirrored, smooth_sampler, uv + o, 0.0) * share;
            all += share;
        }
    }
    sum /= all;
    return sum.rgb + room(p, r, blur * 4.5) * (1.0 - saturate(sum.a));
}

// ---- The floor and the discs --------------------------------------------------------------------

struct Stuff {
    albedo: vec3<f32>,
    metal: f32,
    // How even it is: 0 mirrors nothing, 1 is polished.
    gloss: f32,
    normal: vec3<f32>,
    // How much of the room's light gets to it.
    open: f32,
    // Which way it was turned on the lathe (0: it was not): light stands on such steel in two fans.
    lathe: vec3<f32>,
};

fn shade(p: vec3<f32>, v: vec3<f32>, s: Stuff) -> vec3<f32> {
    let l = frame.sun_dir.xyz;
    let ndl = max(dot(s.normal, l), 0.0);
    let shadow = shadow_factor(p, s.normal);
    let sun = frame.sun_color.rgb * frame.sun_dir.w;
    let open = s.open * contact_occlusion(p.xz);
    let h = normalize(l + v);
    let lamps = point_lights_eval(p, s.normal, v, 30.0);
    let f0 = mix(vec3<f32>(0.05), s.albedo, s.metal);
    let facing = saturate(dot(s.normal, v));
    let mirrors = f0 + (vec3<f32>(1.0) - f0) * (pow(1.0 - facing, 5.0) * mix(0.25, 1.0, s.gloss));
    let diffuse = s.albedo * (1.0 - 0.93 * s.metal);
    var c = diffuse * (frame.ambient.rgb * open * sky_in_shadow(ndl, shadow) + sun * ndl * shadow * 1.1 + lamps.diffuse * open);
    if (dot(s.lathe, s.lathe) > 0.5) {
        // (Round the disc the grooves face every way, and only where one lies across the light does it stand on
        // it. The lamps have their fans too, fainter.)
        let key = dot(s.lathe, h);
        let left = dot(s.lathe, normalize(v + normalize(vec3<f32>(-0.95, 0.5, -0.75))));
        let right = dot(s.lathe, normalize(v + normalize(vec3<f32>(0.9, 0.45, -0.95))));
        c += s.albedo * sun * shadow * (0.12 + pow(max(1.0 - key * key, 0.0), 22.0) * 0.8 + pow(max(1.0 - key * key, 0.0), 200.0) * 0.9);
        c += s.albedo * open * (WARM * pow(max(1.0 - left * left, 0.0), 60.0) * 0.55 + COOL * pow(max(1.0 - right * right, 0.0), 60.0) * 0.6);
    } else {
        let power = exp2(3.0 + 7.0 * s.gloss);
        c += mirrors * sun * (shadow * ndl * pow(max(dot(s.normal, h), 0.0), power) * (power + 8.0) / 25.0);
        c += mirrors * lamps.specular * open;
    }
    if (s.normal.y > 0.9) {
        c += mirror_image(p, v, mix(0.05, 0.008, s.gloss)) * mirrors * mix(0.35, 1.0, s.gloss) * open;
    } else {
        c += room(p, reflect(-v, s.normal), 0.25) * mirrors * open;
    }
    return c;
}

// The floor: steel plates laid askew, bolted at their corners, scuffed; round the front stand a painted ring.
fn floor_stuff(p: vec3<f32>, d: vec3<f32>, t: f32) -> Stuff {
    let radius = shop.size.x;
    let side = radius * 1.5;
    let turn = mat2x2<f32>(0.8090, 0.5878, -0.5878, 0.8090);
    let g = turn * (p.xz - vec2<f32>(0.31, 0.17) * radius);
    let wx = wide(t, d, vec2<f32>(turn[0].x, turn[1].x));
    let wz = wide(t, d, vec2<f32>(turn[0].y, turn[1].y));
    let cell = floor(g / side);
    let off = (fract(g / side) - 0.5) * side;
    let to_seam = vec2<f32>(side * 0.5) - abs(off);
    let grain = gust_noise(g * 0.09) * 0.6 + gust_noise(g * vec2<f32>(0.9, 0.05) + 40.0) * 0.4;
    let marks = gust_noise(g * vec2<f32>(0.035, 1.6) + cell * 7.0) * gust_noise(g * 0.05 + 9.0);
    let tone = gust_hash(vec2<i32>(cell) + vec2<i32>(300)) * 0.35 + 0.8;
    var s: Stuff;
    s.albedo = vec3<f32>(0.030, 0.0297, 0.0285) * tone * (0.7 + 0.6 * grain);
    s.metal = 0.25;
    s.gloss = clamp(0.74 - 0.5 * marks + (tone - 0.95) * 0.3, 0.2, 0.85);
    s.normal = vec3<f32>(0.0, 1.0, 0.0);
    s.open = 1.0;
    s.lathe = vec3<f32>(0.0);
    // The seams, a lit edge on the side away from the light, and a bolt near each corner.
    let seam = max(line(to_seam.x, 0.32, wx), line(to_seam.y, 0.32, wz));
    let edge = max(line(to_seam.x - 0.62, 0.22, wx), line(to_seam.y - 0.62, 0.22, wz));
    s.albedo = mix(s.albedo * (1.0 + 0.7 * edge), vec3<f32>(0.006), seam);
    s.gloss *= 1.0 - seam;
    let bolt = length(to_seam - vec2<f32>(3.4)) ;
    let wb = max(wx, wz);
    let head = line(bolt, 1.25, wb);
    s.albedo = mix(s.albedo, vec3<f32>(0.075, 0.073, 0.068), head * 0.8);
    s.albedo *= 1.0 - 0.75 * line(bolt - 1.45, 0.25, wb);
    for (var i = 0; i < 2; i++) {
        if (shop.stands[i].w < 0.0) { continue; }
        let rel = p.xz - shop.stands[i].xy;
        let r = length(rel);
        let away = rel / max(r, 1e-3);
        let w = wide(t, d, away);
        // The gap the disc turns in, and the shade its side leaves by it.
        s.open *= 1.0 - 0.8 * exp2(-max(r - radius, 0.0) / (radius * 0.055));
        s.albedo = mix(s.albedo, vec3<f32>(0.004), line(r - radius * 1.02, radius * 0.02, w));
        // A steel collar round it, and past it dashes of worn paint.
        let collar = line(r - radius * 1.075, radius * 0.028, w);
        s.albedo = mix(s.albedo, vec3<f32>(0.11, 0.108, 0.1), collar);
        s.metal = mix(s.metal, 0.8, collar);
        s.gloss = mix(s.gloss, 0.45, collar);
        let around = atan2(rel.x, rel.y) / TAU * 40.0;
        let dash = line((fract(around) - 0.5) * TAU * r / 40.0, TAU * r / 40.0 * 0.29, wide(t, d, vec2<f32>(-away.y, away.x)));
        let ring = line(r - radius * 1.19, radius * 0.024, w) * dash;
        let worn = smoothstep(0.3, 0.7, gust_noise(p.xz * 0.34) * 0.6 + gust_noise(p.xz * 1.3) * 0.4);
        s.albedo = mix(s.albedo, vec3<f32>(0.200, 0.195, 0.130), ring * (0.12 + 0.8 * worn) * 0.8);
        s.metal *= 1.0 - ring * 0.8;
    }
    return s;
}

// A disc's top: steel turned on a lathe, eight slots to bolt a piece down by, and round it a ring of worn grey-green
// plate with a line for every five degrees.
fn disc_stuff(i: i32, p: vec3<f32>, d: vec3<f32>, t: f32) -> Stuff {
    let radius = shop.size.x;
    let rel = p.xz - shop.stands[i].xy;
    let r = max(length(rel), 1e-3);
    let away = rel / r;
    let round_it = vec2<f32>(-away.y, away.x);
    let q = r / radius;
    let w = wide(t, d, away) / radius;
    let around = atan2(rel.x, rel.y) - shop.stands[i].z;
    let wa = wide(t, d, round_it) / radius;
    var s: Stuff;
    // (The grooves, each a little brighter or darker than the next; where they are finer than a pixel, none.)
    let fine = saturate(1.6 - w * 90.0);
    let groove = gust_hash(vec2<i32>(i32(q * 72.0), 11)) - 0.5;
    let band = gust_noise(vec2<f32>(q * 13.0, 3.0)) - 0.5;
    let wear = gust_noise(rel * 0.21 + 17.0) * 0.6 + gust_noise(rel * 0.9 + 5.0) * 0.4;
    s.albedo = vec3<f32>(0.305, 0.30, 0.285) * (1.0 + groove * 0.34 * fine + band * 0.3) * (0.82 + 0.3 * wear);
    s.metal = 0.92;
    s.gloss = 0.4;
    s.normal = vec3<f32>(0.0, 1.0, 0.0);
    s.open = 1.0;
    s.lathe = vec3<f32>(round_it.x, 0.0, round_it.y);
    // The slots.
    let eighth = TAU / 8.0;
    let a = around - round(around / eighth) * eighth;
    let across = sin(a) * q;
    let long = line(q * cos(a) - 0.64, 0.2, w);
    let slot = line(across, 0.0125, wa) * long;
    let lip = max(line(across - 0.0185, 0.006, wa), line(across + 0.0185, 0.006, wa)) * long;
    s.albedo = mix(s.albedo * (1.0 + 0.55 * lip), vec3<f32>(0.012), slot);
    s.metal = mix(s.metal, 0.1, slot);
    // The ring, between two fine grooves: painted, its paint worn to the steel in places.
    let plate = smoothstep(0.868 - w, 0.868 + w, q) * (1.0 - smoothstep(0.962 - w, 0.962 + w, q));
    let worn = smoothstep(0.52, 0.72, gust_noise(rel * 0.55 + 31.0) * 0.6 + gust_noise(rel * 1.9 + 3.0) * 0.4);
    s.albedo = mix(s.albedo, vec3<f32>(0.135, 0.158, 0.118) * (0.8 + 0.4 * wear), plate * (1.0 - 0.55 * worn));
    s.metal = mix(s.metal, 0.35, plate * (1.0 - worn));
    let fifth = TAU / 72.0;
    let mark = round(around / fifth);
    let off = sin(around - mark * fifth) * q;
    let sixth = (i32(mark) % 6 + 6) % 6;
    let length_of = select(select(0.016, 0.026, sixth == 3), 0.04, sixth == 0);
    let tick = line(off, select(0.0032, 0.0052, sixth == 0), wa) * line(q - (0.955 - length_of), length_of, w);
    s.albedo = mix(s.albedo, vec3<f32>(0.62, 0.60, 0.42), tick * plate * (1.0 - 0.6 * worn));
    let cuts = max(line(q - 0.866, 0.0045, w), line(q - 0.964, 0.0045, w));
    s.albedo = mix(s.albedo, vec3<f32>(0.012), cuts);
    // Its rim, broken off to a bright edge.
    let rim = smoothstep(0.984 - w, 0.984 + w, q);
    s.normal = normalize(vec3<f32>(away.x * 0.75 * rim, 1.0, away.y * 0.75 * rim));
    s.albedo = mix(s.albedo, vec3<f32>(0.42, 0.41, 0.39), rim);
    s.lathe *= 1.0 - rim;
    return s;
}

// A disc's side: knurled steel.
fn side_stuff(i: i32, p: vec3<f32>, d: vec3<f32>, t: f32) -> Stuff {
    let rel = p.xz - shop.stands[i].xy;
    let away = normalize(rel);
    let around = (atan2(rel.x, rel.y) - shop.stands[i].z) / TAU * 180.0;
    let w = t * shop.size.z / max(abs(dot(away, normalize(d.xz))), 0.15) / shop.size.x * 180.0 / TAU;
    let knurl = mix(0.5, line(fract(around) - 0.5, 0.27, w), saturate(1.4 - w));
    var s: Stuff;
    s.albedo = vec3<f32>(0.13, 0.127, 0.118) * (0.35 + 1.1 * knurl);
    s.metal = 0.7;
    s.gloss = 0.35;
    s.normal = vec3<f32>(away.x, 0.0, away.y);
    s.open = 0.35 + 0.65 * smoothstep(-shop.size.y, 0.0, p.y);
    s.lathe = vec3<f32>(0.0);
    return s;
}

struct Ground {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_ground(in: VOut) -> Ground {
    let ndc = vec2<f32>(in.pos.x / frame.screen.x * 2.0 - 1.0, 1.0 - in.pos.y / frame.screen.y * 2.0);
    let ahead = frame.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let eye = frame.camera_pos.xyz;
    let d = normalize(ahead.xyz / ahead.w - eye);
    let radius = shop.size.x;
    var out: Ground;
    out.depth = 1.0;
    // The nearest of the discs' tops, their sides, the floor and the wall.
    var best = 1e9;
    var kind = 0;
    var which = 0;
    if (d.y < -1e-4) {
        let top = -eye.y / d.y;
        let p = eye + d * top;
        for (var i = 0; i < 2; i++) {
            if (shop.stands[i].w < 0.0) { continue; }
            let c = shop.stands[i].xy;
            if (distance(p.xz, c) <= radius) {
                best = top;
                kind = 1;
                which = i;
            } else {
                let o = eye.xz - c;
                let a = dot(d.xz, d.xz);
                let b = dot(o, d.xz);
                let inside = b * b - a * (dot(o, o) - radius * radius);
                if (inside > 0.0) {
                    let hit = (-b - sqrt(inside)) / a;
                    let y = eye.y + d.y * hit;
                    if (hit > 0.0 && hit < best && y <= 0.0 && y >= -shop.size.y) {
                        best = hit;
                        kind = 2;
                        which = i;
                    }
                }
            }
        }
        let low = (-shop.size.y - eye.y) / d.y;
        if (low < best && (eye + d * low).z > -WALL * radius) {
            best = low;
            kind = 3;
        }
    }
    if (kind == 0) {
        out.colour = vec4<f32>(room(eye, d, 0.0), 1.0);
        return out;
    }
    let p = eye + d * best;
    var s: Stuff;
    if (kind == 1) {
        s = disc_stuff(which, p, d, best);
    } else if (kind == 2) {
        s = side_stuff(which, p, d, best);
    } else {
        s = floor_stuff(p, d, best);
    }
    out.colour = vec4<f32>(shade(p, -d, s), 1.0);
    let clip = frame.view_proj * vec4<f32>(p, 1.0);
    out.depth = clip.z / clip.w;
    return out;
}

// ---- The finish -----------------------------------------------------------------------------------

// As the battle's picture: identity below 0.8, a smooth shoulder above it (post.wgsl).
fn tonemap(c: vec3<f32>) -> vec3<f32> {
    let peak = max(max(c.r, c.g), c.b);
    if (peak <= 0.8) {
        return c;
    }
    let mapped = 0.8 + 0.2 * (1.0 - exp(-(peak - 0.8) / 0.2));
    return mix(c * (mapped / peak), vec3<f32>(mapped), saturate((peak - 1.0) / 6.0) * 0.6);
}

// How much of its light a place keeps: all of it under the spotlight, over the stand in front, and round the other
// as much as that has of its own.
fn spotted(p: vec3<f32>) -> f32 {
    let radius = shop.size.x;
    var lit = 1.0 - smoothstep(1.0, 2.1, distance(p.xz, shop.spot.xy) / radius);
    for (var i = 0; i < 2; i++) {
        let own = shop.stands[i].w;
        if (own > 0.0) {
            lit = max(lit, own * (1.0 - smoothstep(0.9, 1.7, distance(p.xz, shop.stands[i].xy) / radius)));
        }
    }
    return mix(shop.spot.z, 1.0, lit);
}

// The spotlight's beam in the hall's air, along the way from the camera to `p`: as wide as the stand at its foot,
// narrower up to the lamp over it.
fn beam(p: vec3<f32>) -> f32 {
    let radius = shop.size.x;
    let eye = frame.camera_pos.xyz;
    var light = 0.0;
    for (var i = 0; i < 8; i++) {
        let at = mix(eye, p, 0.45 + 0.55 * (f32(i) + 0.5) / 8.0);
        let up = at.y / (radius * 6.5);
        if (up < -0.02 || up > 1.0) { continue; }
        let across = distance(at.xz, shop.spot.xy) / (radius * mix(1.35, 0.12, up));
        light += (1.0 - smoothstep(0.2, 1.0, across)) * mix(0.7, 2.6, up);
    }
    return light / 8.0;
}

// The scene brought down to the picture's size, each pixel under the spotlight by its own place; tone mapped,
// darker towards the corners, in sRGB (with a grain of a level or less, or the dark floor would lie in bands).
@fragment
fn fs_finish(in: VOut) -> @location(0) vec4<f32> {
    let n = i32(shop.spot.w);
    let corner = vec2<i32>(in.pos.xy) * n;
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < n * n; k++) {
        let at = corner + vec2<i32>(k % n, k / n);
        let c = max(textureLoad(scene, at, 0).rgb, vec3<f32>(0.0));
        let depth = textureLoad(scene_depth, at, 0);
        let ndc = vec2<f32>((f32(at.x) + 0.5) / frame.screen.x * 2.0 - 1.0, 1.0 - (f32(at.y) + 0.5) / frame.screen.y * 2.0);
        let world = frame.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
        // (Each brought under white before they are put together: a spark on an edge does not eat the edge.)
        let p = world.xyz / world.w;
        sum += tonemap((c * spotted(p) + WARM * (beam(p) * 0.028)) * shop.size.w);
    }
    let from_middle = (in.pos.xy * f32(n) / frame.screen.xy - 0.5) * 2.0;
    let rgb = saturate(sum / f32(n * n) * (1.0 - 0.42 * smoothstep(0.55, 1.5, length(from_middle))));
    let encoded = select(1.055 * pow(rgb, vec3<f32>(1.0 / 2.4)) - 0.055, rgb * 12.92, rgb <= vec3<f32>(0.0031308));
    let grain = (fract(52.9829189 * fract(dot(in.pos.xy, vec2<f32>(0.06711056, 0.00583715)))) - 0.5) / 255.0;
    return vec4<f32>(saturate(encoded + grain), 1.0);
}
