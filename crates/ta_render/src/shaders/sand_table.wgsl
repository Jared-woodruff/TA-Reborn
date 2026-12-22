// The sand table (sand_table.rs): a map as a slab of its own ground, cut from the world and set in
// a steel tray on a turning plate, under a lamp that stands at the viewer's upper left however the
// plate is turned. Everything is laid out in the table's own units (half the map's longer side is
// 1), the map's middle at the origin, x east, y up, z south. The picture it is drawn into holds
// sRGB-encoded colour, as the interface's own do.

struct Table {
    // The table's units to the picture's clip space.
    view: mat4x4<f32>,
    // Where it is seen from (xyz), and the clock (w, seconds).
    eye: vec4<f32>,
    // Towards the lamp (xyz), and the plate's radius (w).
    lamp: vec4<f32>,
    // Half the slab across and along (xy), and the relief's vertices across and along (zw).
    size: vec4<f32>,
    // The earth under the lowest ground (x), what a unit of height stands (y), the lowest height
    // (z) and how far the slab has risen (w, 0..1).
    stand: vec4<f32>,
    // The sea's level (x, as the heights) and kind (y: 0 none, 1 water, 2 acid, 3 lava), how far
    // up the picture a unit of height is painted (z), and whether the picture is a card's (w: the
    // interface's own, its colours as displayed).
    sea: vec4<f32>,
    // The sea's body (rgb, linear), and the step between the ground's contours (a, 0 none).
    body: vec4<f32>,
    // The ground's colour along the cut (rgb, linear), and the highest height (a).
    earth: vec4<f32>,
};

@group(0) @binding(0) var<uniform> table: Table;
// The relief: height (x), the ground's normal across and along (yz) and how open its sky is (w).
@group(0) @binding(1) var field: texture_2d<f32>;
@group(0) @binding(2) var field_sampler: sampler;
// The map's art from above, unlit.
@group(0) @binding(3) var picture: texture_2d<f32>;
@group(0) @binding(4) var picture_sampler: sampler;

const LAMP = vec3<f32>(1.62, 1.50, 1.28);
const ROOM = vec3<f32>(0.30, 0.34, 0.42);

// ---- Shared --------------------------------------------------------------------------------

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn from_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c < vec3<f32>(0.04045));
}

// The light that reaches the eye as the interface shows it: a soft shoulder, sRGB, and a hair of
// noise against bands in the table's dark falls.
fn shown(light: vec3<f32>, at: vec4<f32>) -> vec4<f32> {
    let c = light * 1.07 * (1.0 + light * 0.05) / (1.0 + light * 0.50);
    let e = select(1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c < vec3<f32>(0.0031308));
    let grain = fract(52.9829189 * fract(0.06711056 * at.x + 0.00583715 * at.y)) - 0.5;
    return vec4<f32>(clamp(e + grain / 255.0, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// How far the ground at `uv` has risen (as `Sight::risen`): the middle first, then out to the
// corners.
fn risen(uv: vec2<f32>) -> f32 {
    let t = clamp(table.stand.w * 1.6 - length(uv - 0.5) * 0.8485, 0.0, 1.0);
    return 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
}

fn field_at(uv: vec2<f32>) -> vec4<f32> {
    let n = table.size.zw;
    return textureSampleLevel(field, field_sampler, (clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * (n - 1.0) + 0.5) / n, 0.0);
}

fn stands(height: f32, up: f32) -> f32 {
    return up * (table.stand.x + (height - table.stand.z) * table.stand.y);
}

fn across(uv: vec2<f32>) -> vec2<f32> {
    return (uv - 0.5) * 2.0 * table.size.xy;
}

// How much of the lamp reaches `p` past the ground between them (0..1, soft at a shadow's edge),
// looked for in `steps` strides, each `more` times the last and a little.
fn lamplight(p: vec3<f32>, steps: i32, more: f32) -> f32 {
    var open = 1.0;
    var far = 0.016;
    let top = stands(table.earth.a, 1.0);
    for (var k = 0; k < steps; k++) {
        let q = p + table.lamp.xyz * far;
        let uv = q.xz / (2.0 * table.size.xy) + 0.5;
        if (q.y > top || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
            break;
        }
        let gap = q.y - stands(field_at(uv).x, risen(uv));
        open = min(open, 0.5 + gap / (far * 0.16 + 0.006));
        far = far * more + 0.008;
    }
    return smoothstep(0.0, 1.0, open);
}

// The bed's paint seen through `deep` of the sea over it: dimmed, and taking on the sea's colour.
// (TA paints its seas on their beds, some in pure blue: quieter here, as `quiet` in the CPU's own
// half has it, or a table of sea is a slab of blue paint.)
fn bed(paint: vec3<f32>, deep: f32) -> vec3<f32> {
    let murk = 1.0 - exp(-max(deep, 0.0) / 28.0);
    let grey = dot(paint, vec3<f32>(0.2126, 0.7152, 0.0722));
    let royal = clamp((0.40 - paint.g / max(paint.b, 1e-4)) / 0.24, 0.0, 1.0) * murk;
    let quiet = mix(paint, vec3<f32>(0.46, 1.05, 2.10) * grey, 0.72 * royal);
    return mix(quiet, table.body.rgb * 0.8, murk * 0.55) * mix(1.0, 0.66, murk);
}

// ---- The ground ----------------------------------------------------------------------------

struct Ground {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) drape: vec2<f32>,
    // Height, how far risen, the lamp's light past the ground, how open the sky is.
    @location(3) about: vec4<f32>,
};

@vertex
fn vs_ground(@builtin(vertex_index) index: u32) -> Ground {
    let n = vec2<u32>(table.size.zw);
    let cell = vec2<u32>(index % n.x, index / n.x);
    let uv = vec2<f32>(cell) / vec2<f32>(max(n, vec2<u32>(2u)) - 1u);
    let f = textureLoad(field, vec2<i32>(cell), 0);
    let up = risen(uv);
    let flat_place = across(uv);
    let p = vec3<f32>(flat_place.x, stands(f.x, up) + 0.001, flat_place.y);
    var out: Ground;
    out.position = table.view * vec4<f32>(p, 1.0);
    out.place = p;
    out.uv = uv;
    // (TA's art shows ground of height h painted h / 2 further north.)
    out.drape = vec2<f32>(uv.x, uv.y - f.x * table.sea.z * up);
    out.about = vec4<f32>(f.x, up, lamplight(p + vec3<f32>(0.0, 0.004, 0.0), 20, 1.13), f.w);
    return out;
}

@fragment
fn fs_ground(in: Ground) -> @location(0) vec4<f32> {
    var paint = textureSample(picture, picture_sampler, in.drape).rgb;
    let f = field_at(in.uv);
    let steps = in.about.x / max(table.body.a, 1.0);
    let width = fwidth(steps);
    if (table.sea.w > 0.5) {
        paint = from_srgb(paint);
    }
    let up = in.about.y;
    let normal = normalize(vec3<f32>(f.y, 1.0, f.z) * vec3<f32>(up, 1.0, up));
    let sky = mix(1.0, f.w, up);
    let lit = max(dot(normal, table.lamp.xyz), 0.0) * mix(1.0, in.about.z, up);
    var light = LAMP * lit + ROOM * (0.55 + 0.45 * normal.y) * sky;
    // (Ground facing the lit slopes takes some of their light back.)
    light += LAMP * 0.10 * sky;
    var c = paint * light;
    let sea = table.sea.x;
    let kind = table.sea.y;
    if (kind > 0.5) {
        if (in.about.x < sea) {
            // The bed, dimmed by the water over it (the sea itself is drawn over it).
            c = bed(paint, (sea - in.about.x) * up) * light;
        } else if (kind > 2.5) {
            // A lava sea lights the rock standing over it from below.
            let near = exp(-(in.about.x - sea) / 22.0);
            c += (paint * 0.8 + 0.02) * table.body.rgb * near * 2.4 * up;
        }
    }
    // The heights' contours, as on a staff's map: drawn thin, and only where they are apart.
    if (table.body.a > 0.0 && in.about.x > sea * step(0.5, kind)) {
        let line = 1.0 - clamp(abs(fract(steps - 0.5) - 0.5) / max(width, 1e-4), 0.0, 1.0);
        let apart = 1.0 - smoothstep(0.16, 0.42, width);
        c = mix(c, c * 0.55 + vec3<f32>(0.030, 0.027, 0.018), line * apart * 0.38 * up);
    }
    // The cut's edge catches the lamp.
    let rim = min(min(in.uv.x, 1.0 - in.uv.x) * table.size.x, min(in.uv.y, 1.0 - in.uv.y) * table.size.y) * 2.0;
    c += (paint * 0.5 + 0.03) * (1.0 - smoothstep(0.0, 0.010, rim)) * up;
    return shown(c, in.position);
}

// ---- The cut sides -------------------------------------------------------------------------

struct Side {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec3<f32>,
    // How far along the cut (x), the ground's top there (y), the ground's height (z).
    @location(1) cut: vec3<f32>,
    @location(2) @interpolate(flat) normal: vec3<f32>,
    @location(3) uv: vec2<f32>,
};

// A side of the slab: `corner` 0..3 of the strip's step `at` along side `side` (north, south, west,
// east). (Along the shorter sides the steps past the end fall together.)
fn side_place(index: u32, side: u32, wet: bool) -> Side {
    let n = vec2<u32>(table.size.zw);
    let along = select(n.y, n.x, side < 2u);
    let step_at = index / 6u;
    let corner = array<vec2<u32>, 6>(vec2<u32>(0u, 0u), vec2<u32>(1u, 0u), vec2<u32>(0u, 1u), vec2<u32>(0u, 1u), vec2<u32>(1u, 0u), vec2<u32>(1u, 1u));
    var corners = corner;
    let c = corners[index % 6u];
    let at = min(step_at + c.x, along - 1u);
    let share = f32(at) / f32(max(along, 2u) - 1u);
    var uv = vec2<f32>(share, 0.0);
    var normal = vec3<f32>(0.0, 0.0, -1.0);
    if (side == 1u) {
        uv = vec2<f32>(share, 1.0);
        normal = vec3<f32>(0.0, 0.0, 1.0);
    } else if (side == 2u) {
        uv = vec2<f32>(0.0, share);
        normal = vec3<f32>(-1.0, 0.0, 0.0);
    } else if (side == 3u) {
        uv = vec2<f32>(1.0, share);
        normal = vec3<f32>(1.0, 0.0, 0.0);
    }
    let cell = vec2<i32>(round(uv * (table.size.zw - 1.0)));
    let height = textureLoad(field, cell, 0).x;
    let up = risen(uv);
    let ground = stands(height, up) + 0.001;
    var top = ground;
    var foot = 0.0;
    if (wet) {
        foot = ground;
        top = max(ground, stands(table.sea.x, up));
    }
    let y = select(foot, top, c.y == 0u);
    let flat_place = across(uv);
    var out: Side;
    out.place = vec3<f32>(flat_place.x, y, flat_place.y);
    out.position = table.view * vec4<f32>(out.place, 1.0);
    out.cut = vec3<f32>(select(flat_place.y, flat_place.x, side < 2u) + f32(side) * 7.3, top, height);
    out.normal = normal;
    out.uv = uv;
    return out;
}

@vertex
fn vs_side(@builtin(vertex_index) index: u32, @builtin(instance_index) side: u32) -> Side {
    return side_place(index, side, false);
}

@fragment
fn fs_side(in: Side) -> @location(0) vec4<f32> {
    let along = in.cut.x;
    let deep = max(in.cut.y - in.place.y, 0.0);
    // The beds lie level, a little bent; each its own stone, a dark seam under some.
    let bend = noise(vec2<f32>(along * 1.9, 3.1)) * 0.050 + noise(vec2<f32>(along * 6.7, 8.4)) * 0.014;
    let bed = (in.place.y + bend) / 0.037 + 0.35 * noise(vec2<f32>(along * 0.8, 21.0));
    let k = floor(bed);
    let into = fract(bed);
    let stone = hash(vec2<f32>(k, 4.0));
    let warm = mix(vec3<f32>(0.115, 0.082, 0.052), vec3<f32>(0.225, 0.172, 0.112), stone);
    var c = mix(warm, table.earth.rgb * (0.45 + 0.55 * stone), 0.42);
    c *= 1.0 - 0.42 * (1.0 - smoothstep(0.0, 0.22, into)) * step(0.35, hash(vec2<f32>(k, 9.0)));
    let grit = noise(vec2<f32>(along, in.place.y) * vec2<f32>(95.0, 150.0));
    c *= 0.74 + 0.52 * grit;
    // Stones set in it.
    let cobble = noise(vec2<f32>(along * 38.0, in.place.y * 62.0 + k * 5.0));
    c = mix(c, c * 1.7, smoothstep(0.80, 0.90, cobble));
    // The soil under the turf follows the ground.
    let turf = 0.012 + 0.010 * noise(vec2<f32>(along * 24.0, 2.0));
    let soil = 1.0 - smoothstep(turf * 0.55, turf, deep);
    c = mix(c, table.earth.rgb * 0.34, soil * 0.85);
    if (table.sea.y > 2.5) {
        // Rock with fire in its joints under a lava world.
        let vein = abs(noise(vec2<f32>(along * 9.0, in.place.y * 26.0)) - 0.5);
        c = c * 0.55 + table.body.rgb * (1.0 - smoothstep(0.0, 0.035, vein)) * 0.55;
    }
    let lit = max(dot(in.normal, table.lamp.xyz), 0.0);
    let foot = smoothstep(0.0, 0.16, in.place.y);
    let light = LAMP * (lit * 1.05 + 0.26) + ROOM * 0.9;
    return shown(c * light * (0.42 + 0.58 * foot), in.position);
}

// ---- The sea -------------------------------------------------------------------------------

struct Sea {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn vs_sea(@builtin(vertex_index) index: u32) -> Sea {
    // (In squares, so that it rises with the ground: the middle first.)
    let square = index / 6u;
    let corners = array<vec2<u32>, 6>(vec2<u32>(0u, 0u), vec2<u32>(1u, 0u), vec2<u32>(0u, 1u), vec2<u32>(0u, 1u), vec2<u32>(1u, 0u), vec2<u32>(1u, 1u));
    var corner = corners;
    let at = vec2<u32>(square % 24u, square / 24u) + corner[index % 6u];
    let uv = vec2<f32>(at) / 24.0;
    let flat_place = across(uv);
    var out: Sea;
    out.place = vec3<f32>(flat_place.x, stands(table.sea.x, risen(uv)), flat_place.y);
    out.position = table.view * vec4<f32>(out.place, 1.0);
    out.uv = uv;
    return out;
}

// The swell's slope: small waves in a few directions, drifting.
fn swell(p: vec2<f32>, time: f32) -> vec2<f32> {
    let a = noise(p * 26.0 + vec2<f32>(time * 0.55, time * 0.21)) - noise(p * 26.0 + vec2<f32>(time * 0.55 + 0.35, time * 0.21));
    let b = noise(p * 26.0 + vec2<f32>(-time * 0.33, time * 0.47) + 40.0) - noise(p * 26.0 + vec2<f32>(-time * 0.33, time * 0.47 + 0.35) + 40.0);
    let c = noise(p * 61.0 - vec2<f32>(time * 0.7, time * 0.4)) - noise(p * 61.0 - vec2<f32>(time * 0.7 + 0.35, time * 0.4));
    let d = noise(p * 61.0 - vec2<f32>(time * 0.2, -time * 0.6) + 17.0) - noise(p * 61.0 - vec2<f32>(time * 0.2, -time * 0.6 + 0.35) + 17.0);
    return vec2<f32>(a + c * 0.6, b + d * 0.6);
}

@fragment
fn fs_sea(in: Sea) -> @location(0) vec4<f32> {
    let deep = table.sea.x - field_at(in.uv).x;
    let shore = smoothstep(0.0, 2.5, deep);
    let time = table.eye.w;
    let to_eye = normalize(table.eye.xyz - in.place);
    let body = table.body.rgb;
    if (table.sea.y > 2.5) {
        // Molten rock: a dark crust drifting, cracked bright.
        let p = in.place.xz * 9.0 + vec2<f32>(time * 0.030, time * 0.018);
        let warp = vec2<f32>(noise(p * 1.7), noise(p * 1.7 + 9.0));
        let crust = noise(p * 1.6 + warp * 1.4) * 0.65 + noise(p * 4.6 - warp) * 0.35;
        let crack = 1.0 - smoothstep(0.0, 0.16, abs(crust - 0.5));
        let glow = body * (0.75 + 2.6 * crack * crack) * (0.86 + 0.14 * sin(time * 0.9 + in.place.x * 4.0));
        let melt = shown(glow, in.position);
        return vec4<f32>(melt.rgb * shore * 0.80, shore * 0.80);
    }
    let slope = swell(in.place.xz, time) * 0.42;
    let normal = normalize(vec3<f32>(slope.x, 1.0, slope.y));
    let half_way = normalize(table.lamp.xyz + to_eye);
    let glint = pow(max(dot(normal, half_way), 0.0), 190.0) * 2.4 + pow(max(dot(normal, half_way), 0.0), 26.0) * 0.16;
    let facing = max(dot(normal, to_eye), 0.0);
    let fresnel = 0.03 + 0.97 * pow(1.0 - facing, 5.0);
    let murk = 1.0 - exp(-deep / 34.0);
    let acid = step(1.5, table.sea.y);
    var c = body * (1.5 + 0.8 * dot(normal, table.lamp.xyz)) * mix(1.0, 1.5, acid);
    c += ROOM * fresnel * 1.6;
    // Froth where it laps at the shore.
    let lap = noise(in.place.xz * 42.0 + vec2<f32>(time * 0.25, -time * 0.18));
    let froth = (1.0 - smoothstep(0.6, 4.6 + 3.0 * lap, deep)) * smoothstep(0.0, 0.8, deep) * (0.35 + 0.65 * lap);
    c = mix(c, vec3<f32>(0.62, 0.66, 0.66), froth * 0.55 * (1.0 - 0.5 * acid));
    let cover = clamp(mix(0.22, 0.66, murk) + fresnel * 0.5 + froth * 0.35 + acid * 0.12, 0.0, 0.94) * shore;
    let e = shown(c, in.position).rgb;
    // (The lamp's glints are added over whatever shows through.)
    return vec4<f32>(e * cover + LAMP * glint * 0.42 * shore, cover);
}

@vertex
fn vs_sea_side(@builtin(vertex_index) index: u32, @builtin(instance_index) side: u32) -> Side {
    return side_place(index, side, true);
}

@fragment
fn fs_sea_side(in: Side) -> @location(0) vec4<f32> {
    let deep = max(in.cut.y - in.place.y, 0.0) / max(table.stand.y, 1e-5);
    let body = table.body.rgb;
    if (dot(in.normal, table.eye.xyz - in.place) < 0.0 && table.sea.y < 2.5) {
        // The far sides, seen through the surface: as the bed goes on, so that no edge shows.
        let paint = textureSampleLevel(picture, picture_sampler, clamp(in.uv, vec2<f32>(0.004), vec2<f32>(0.996)), 3.0).rgb;
        return shown(bed(paint, deep) * (LAMP * table.lamp.y + ROOM * 0.8), in.position);
    }
    let lit = 0.55 + 0.9 * max(dot(in.normal, table.lamp.xyz), 0.0);
    if (table.sea.y > 2.5) {
        let c = body * (1.9 * exp(-deep / 26.0) + 0.55) * (0.8 + 0.4 * noise(in.place.xy * 40.0 + in.place.z * 40.0));
        return vec4<f32>(shown(c, in.position).rgb * 0.94, 0.94);
    }
    // Lit from above through the water, dimmer with depth; a bright line along the surface.
    let light = exp(-deep / 46.0);
    var c = body * (0.8 + 2.4 * light) * lit + ROOM * 0.10 * light;
    c += vec3<f32>(0.32, 0.40, 0.42) * exp(-deep / 1.7);
    let cover = 0.86;
    return vec4<f32>(shown(c, in.position).rgb * cover, cover);
}

// ---- What grows and stands on it -----------------------------------------------------------

struct Growth {
    // Where (xy, 0..1 across the map), how far it reaches (z) and how high it stands (w).
    @location(0) at: vec4<f32>,
    // Its colour (rgb, linear), and whether it comes to a point (a: a conifer 1, a crown 0.5, a
    // stone 0).
    @location(1) colour: vec4<f32>,
};

struct Grown {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec3<f32>,
};

@vertex
fn vs_growth(@builtin(vertex_index) index: u32, growth: Growth) -> Grown {
    let up = risen(growth.at.xy);
    let f = field_at(growth.at.xy);
    // Eight sides, each a foot, a shoulder and the top: nine corners a side.
    let side = index / 9u;
    let which = index % 9u;
    let rings = array<vec2<u32>, 9>(vec2<u32>(0u, 0u), vec2<u32>(0u, 1u), vec2<u32>(1u, 0u), vec2<u32>(1u, 0u), vec2<u32>(0u, 1u), vec2<u32>(1u, 1u), vec2<u32>(1u, 0u), vec2<u32>(1u, 1u), vec2<u32>(2u, 0u));
    var ring = rings;
    let r = ring[which];
    let own = hash(growth.at.xy * 913.0);
    let a = own * 6.2831853 + f32(side + r.y) * 0.78539816;
    let point = growth.colour.a;
    var out_at = 1.0;
    var high = 0.0;
    if (r.x == 0u) {
        out_at = mix(0.72, 1.0, point);
        high = mix(0.0, 0.14, step(0.25, point));
    } else if (r.x == 1u) {
        out_at = mix(0.86, 0.52, point);
        high = mix(0.62, 0.52, point);
    } else {
        out_at = 0.0;
        high = 1.0;
    }
    let grown = smoothstep(0.55, 1.0, up);
    let flat_place = across(growth.at.xy);
    let ground = stands(f.x, up);
    let p = vec3<f32>(flat_place.x + cos(a) * growth.at.z * out_at * grown, ground + growth.at.w * high * grown, flat_place.y + sin(a) * growth.at.z * out_at * grown);
    // (Lit as a round crown is: by where on it a corner is.)
    let normal = normalize(vec3<f32>(cos(a) * out_at, 0.35 + high * 0.9, sin(a) * out_at));
    let lamp = lamplight(vec3<f32>(flat_place.x, ground + growth.at.w * 0.6, flat_place.y), 8, 1.55);
    let lit = max(dot(normal, table.lamp.xyz), 0.0) * lamp;
    let shade = mix(0.42, 1.0, high);
    // (A wood's green, not its paint's: TA's trees are painted in pure greens. And no two alike.)
    let grey = dot(growth.colour.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let leaf = mix(growth.colour.rgb, vec3<f32>(1.02, 1.05, 0.52) * grey, 0.55 * step(0.25, point)) * mix(0.72, 1.12, fract(own * 37.0));
    var out: Grown;
    out.position = table.view * vec4<f32>(p, 1.0);
    out.colour = leaf * (LAMP * lit * 1.15 + ROOM * 0.9 * f.w) * shade;
    return out;
}

@fragment
fn fs_growth(in: Grown) -> @location(0) vec4<f32> {
    return shown(in.colour, in.position);
}

// ---- The tray ------------------------------------------------------------------------------

struct Box {
    // The middle of its foot's place (xyz) and its metal (w: 0 steel, 1 brass).
    @location(0) at: vec4<f32>,
    @location(1) reach: vec4<f32>,
};

struct Boxed {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) metal: f32,
    // How far from its nearest edges it is, on the face (table units).
    @location(3) face: vec2<f32>,
    @location(4) @interpolate(flat) span: vec2<f32>,
};

@vertex
fn vs_box(@builtin(vertex_index) index: u32, box_in: Box) -> Boxed {
    let corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    var corner = corners;
    let c = corner[index % 6u];
    let face = index / 6u;
    var local = vec3<f32>(c.x, 1.0, c.y);
    var normal = vec3<f32>(0.0, 1.0, 0.0);
    var span = box_in.reach.xz;
    if (face == 1u || face == 2u) {
        let s = select(-1.0, 1.0, face == 1u);
        local = vec3<f32>(c.x, c.y, s);
        normal = vec3<f32>(0.0, 0.0, s);
        span = box_in.reach.xy;
    } else if (face == 3u || face == 4u) {
        let s = select(-1.0, 1.0, face == 3u);
        local = vec3<f32>(s, c.y, c.x);
        normal = vec3<f32>(s, 0.0, 0.0);
        span = box_in.reach.zy;
    }
    var out: Boxed;
    out.place = box_in.at.xyz + local * box_in.reach.xyz;
    out.position = table.view * vec4<f32>(out.place, 1.0);
    out.normal = normal;
    out.metal = box_in.at.w;
    out.face = c * span;
    out.span = span;
    return out;
}

@fragment
fn fs_box(in: Boxed) -> @location(0) vec4<f32> {
    let brass = in.metal > 0.5;
    var c = select(vec3<f32>(0.150, 0.145, 0.130), vec3<f32>(0.46, 0.31, 0.10), brass);
    let brushed = noise(vec2<f32>((in.place.x + in.place.z) * 26.0, (in.place.y + in.place.x - in.place.z) * 190.0));
    c *= 0.80 + 0.36 * brushed;
    let to_eye = normalize(table.eye.xyz - in.place);
    let half_way = normalize(table.lamp.xyz + to_eye);
    let lit = max(dot(in.normal, table.lamp.xyz), 0.0);
    let shine = pow(max(dot(in.normal, half_way), 0.0), 22.0);
    // The edges worn bright.
    let edge = min(in.span.x - abs(in.face.x), in.span.y - abs(in.face.y));
    let worn = 1.0 - smoothstep(0.0, 0.006, edge);
    let light = LAMP * (lit + 0.16) + ROOM * 0.7;
    var out_light = c * light + c * LAMP * shine * 1.6 + c * worn * (0.9 + 1.2 * lit);
    if (brass) {
        // A bolt in the middle of each corner plate.
        let r = length(in.face);
        let head = 1.0 - smoothstep(0.017, 0.020, r);
        let ring = smoothstep(0.017, 0.020, r) * (1.0 - smoothstep(0.020, 0.026, r));
        out_light = mix(out_light, vec3<f32>(0.30, 0.29, 0.26) * light * (0.8 + 24.0 * max(-in.face.x - in.face.y, 0.0)), head * step(0.5, in.normal.y));
        out_light *= 1.0 - 0.75 * ring * step(0.5, in.normal.y);
    }
    return shown(out_light, in.position);
}

// ---- The plate it turns on -----------------------------------------------------------------

struct Plate {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec2<f32>,
};

@vertex
fn vs_plate(@builtin(vertex_index) index: u32) -> Plate {
    let corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    var corner = corners;
    let p = corner[index % 6u] * 9.0;
    var out: Plate;
    out.position = table.view * vec4<f32>(p.x, 0.0, p.y, 1.0);
    out.place = p;
    return out;
}

// How much of a line `width` wide `d` off covers the pixel, `texel` the pixel's size there.
fn line(d: f32, width: f32, texel: f32) -> f32 {
    return clamp((width * 0.5 - abs(d)) / max(texel, 1e-5) + 0.5, 0.0, 1.0) * min(1.0, width / max(texel, 1e-5) + 0.25);
}

@fragment
fn fs_plate(in: Plate) -> @location(0) vec4<f32> {
    let p = in.place;
    let r = length(p);
    let texel = max(fwidth(p.x) + fwidth(p.y), 1e-5) * 0.7;
    let round_texel = max(fwidth(r), 1e-5);
    let plate = table.lamp.w;
    let edge = plate + 0.03;
    // The lamp's pool on dark steel, falling away to the room's dark.
    let pool = exp(-dot(p - table.lamp.xz * 0.25, p - table.lamp.xz * 0.25) * 0.30);
    var steel = vec3<f32>(0.0170, 0.0163, 0.0140) + vec3<f32>(0.048, 0.045, 0.038) * pool;
    // (Turned on a lathe: rings, faintly, and the light lying across them.)
    let on_plate = 1.0 - smoothstep(edge - round_texel, edge + round_texel, r);
    let turned = noise(vec2<f32>(r * 140.0, 3.0)) * 0.5 + noise(vec2<f32>(r * 37.0, 7.0)) * 0.5;
    let away = normalize(p + vec2<f32>(1e-4, 0.0));
    let across_it = abs(dot(away, normalize(table.lamp.xz)));
    steel *= mix(0.62, 0.90 + 0.26 * turned + 0.38 * pow(across_it, 6.0), on_plate);
    var c = steel;
    // Its engraved squares: an eighth of the map's longer side each.
    let square = p / 0.25;
    let to_line = abs(fract(square - 0.5) - 0.5) * 0.25;
    let grid = max(line(to_line.x, 0.004, texel), line(to_line.y, 0.004, texel));
    c = mix(c, c * 0.35 + vec3<f32>(0.004), grid * on_plate * 0.75 * (1.0 - smoothstep(1.52, 1.56, r)));
    // The bearings round its rim, north in brass.
    let bearing = atan2(p.x, -p.y) * 57.2957795;
    let a5 = abs(fract(bearing / 5.0 - 0.5) - 0.5) * 5.0 / 57.2957795 * r;
    let a45 = abs(fract(bearing / 45.0 - 0.5) - 0.5) * 45.0 / 57.2957795 * r;
    let long_tick = step(a45, 0.03);
    let band = smoothstep(plate - mix(0.055, 0.115, long_tick) - round_texel, plate - mix(0.055, 0.115, long_tick) + round_texel, r) * (1.0 - smoothstep(plate - round_texel, plate + round_texel, r));
    let tick = line(mix(a5, a45, long_tick), mix(0.006, 0.012, long_tick), texel) * band;
    c = mix(c, vec3<f32>(0.21, 0.195, 0.155) * (0.35 + pool), tick * 0.85);
    c = mix(c, c * 0.3, line(r - plate, 0.010, round_texel) * 0.8);
    c = mix(c, c * 0.35, line(r - (plate - 0.13), 0.005, round_texel) * 0.6);
    c += vec3<f32>(0.10, 0.095, 0.08) * line(r - edge + 0.008, 0.012, round_texel) * (0.3 + pool);
    // North: a brass arrowhead on the rim.
    let n = vec2<f32>(p.x, -p.y - (plate - 0.13));
    let head = n.y - 0.012;
    let wide = (0.088 - head) * 0.62;
    let arrow = clamp((wide - abs(n.x)) / texel + 0.5, 0.0, 1.0) * clamp(head / texel + 0.5, 0.0, 1.0);
    c = mix(c, vec3<f32>(0.80, 0.53, 0.16) * (0.45 + 0.75 * pool), arrow);
    // The slab's shade on it: close under it all round, and thrown away from the lamp.
    let up = table.stand.w;
    let rail = table.size.xy + 0.05;
    let off = abs(p) - rail;
    let near = length(max(off, vec2<f32>(0.0))) + min(max(off.x, off.y), 0.0);
    let thrown = abs(p + normalize(table.lamp.xz) * 0.13 * up) - rail;
    let shade = length(max(thrown, vec2<f32>(0.0))) + min(max(thrown.x, thrown.y), 0.0);
    c *= 1.0 - 0.60 * exp(-max(near, 0.0) * 13.0);
    c *= 1.0 - 0.62 * (1.0 - smoothstep(-0.10, 0.12, shade));
    // (The picture's own edges fall into the dark of the page's wells.)
    c *= 1.0 - 0.75 * smoothstep(1.5, 3.4, r);
    return shown(c, in.position);
}
