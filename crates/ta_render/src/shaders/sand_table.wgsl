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
    // A battle gathering on it (the loading screen's; all zeros in the menus): how far its light has
    // come over the map (x, 0..1), how far the lamp is down (y, 0..1), how strong the columns of light
    // at its starts stand (z, 0..1) and how many starts there are (w).
    war: vec4<f32>,
    // How far a start's light has to go at the most (x, table units), how far the wave of light is that
    // crosses the map once all of it is lit (y, 0..1; 0 none), and how high the columns stand (z) and
    // how thick (w, 1 as over a whole map).
    wave: vec4<f32>,
    // The battle's fog of war, as the table is left for the battle: how far the light has drawn in to
    // what the player's side sees (x, 0..1; 0 none), what the slab is across and along of the fog's
    // picture (yz); and the place it draws in to (`home`, xyz) and how far off the furthest place is
    // from there (w).
    fog: vec4<f32>,
    home: vec4<f32>,
    // Each start: its foot on the slab (xyz), and how much brighter than the others it is (w); and its
    // colour (rgb, linear).
    starts: array<vec4<f32>, 10>,
    colours: array<vec4<f32>, 10>,
    // The light of the plate's glass and of the marks on it, in a look of the menus that is not TA Reborn's
    // own: its colour at a lightness of 1 (rgb, linear), and how far theirs is turned into it (a, 0..1).
    tone: vec4<f32>,
};

@group(0) @binding(0) var<uniform> table: Table;
// The relief: height (x), the ground's normal across and along (yz) and how open its sky is (w).
@group(0) @binding(1) var field: texture_2d<f32>;
@group(0) @binding(2) var field_sampler: sampler;
// The map's art from above, unlit.
@group(0) @binding(3) var picture: texture_2d<f32>;
@group(0) @binding(4) var picture_sampler: sampler;
// The battle's fog of war over the whole map: in sight (x) and explored (y).
@group(0) @binding(5) var fog_picture: texture_2d<f32>;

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

// ---- A battle gathering --------------------------------------------------------------------

// What is left of the lamp's light with it down: a moonlit room.
const NIGHT = vec3<f32>(0.046, 0.070, 0.122);
// The light's front reaches this much further than the ground's furthest place, and this ragged.
const RAGGED = 0.11;

struct Gathered {
    // What of the lamp's light is here, the light that falls here from the fronts and the columns, and
    // what burns.
    lamp: vec3<f32>,
    falls: vec3<f32>,
    burns: vec3<f32>,
    // How far it is still in the dark (0..1), which start is nearest, how far off it is, and the colour
    // of the light here (its player's, running into another's where their lands meet).
    dark: f32,
    who: i32,
    near: f32,
    colour: vec3<f32>,
};

// How far the front of the light is past a place `near` off its start (table units; under 0: still to
// come). Even as it leaves the column, ragged once it is well on its way.
fn past_it(p: vec2<f32>, near: f32) -> f32 {
    let ragged = (noise(p * 6.5) - 0.5) * RAGGED * 1.5 + (noise(p * 21.0 + 5.0) - 0.5) * RAGGED * 0.5;
    return table.war.x * (table.wave.x + RAGGED + 0.05) - 0.03 - near - ragged * smoothstep(0.0, 0.35, near);
}

// The light at `p` on the table as a battle gathers there: night, but where a start's light has come.
fn gathered(p: vec2<f32>, normal: vec3<f32>) -> Gathered {
    var out = Gathered(vec3<f32>(1.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0, 0, 1e3, vec3<f32>(0.0));
    let night = table.war.y;
    if (night <= 0.0) {
        return out;
    }
    var next = 1e3;
    var mixed = vec4<f32>(0.0);
    for (var k = 0; k < i32(table.war.w); k++) {
        let d = distance(p, table.starts[k].xz);
        mixed += vec4<f32>(table.colours[k].rgb, 1.0) * exp(-d * 13.0);
        if (d < out.near) {
            next = out.near;
            out.near = d;
            out.who = k;
        } else {
            next = min(next, d);
        }
    }
    let near = out.near;
    let start = table.starts[out.who];
    let own = table.colours[out.who].rgb;
    out.colour = mixed.rgb / max(mixed.a, 1e-30);
    let colour = out.colour;
    let time = table.eye.w;
    let past = past_it(p, near);
    let lit = smoothstep(0.0, 0.035, past);
    out.dark = (1.0 - lit) * night;
    out.lamp = mix(vec3<f32>(1.0), NIGHT, out.dark);
    // The front: thrown ahead of it onto the slopes that face it, dying away behind it, itself burning
    // white and in its player's colour. It is out once it has nowhere left to go.
    let burning = night * smoothstep(0.0, 0.04, table.war.x) * (1.0 - smoothstep(0.965, 1.0, table.war.x));
    let toward = normalize(vec3<f32>(start.x - p.x, 0.10 + 0.5 * near * 0.2, start.z - p.y));
    let facing = max(dot(normal, toward), 0.0);
    let ahead = max(-past, 0.0);
    let behind = max(past, 0.0);
    out.falls = colour * burning * (facing * exp(-ahead * 9.0) * (1.0 - lit) * 1.9 + exp(-behind * 5.5) * lit * 0.85);
    let fire = 0.45 + 1.1 * noise(p * 52.0 + vec2<f32>(time * 0.7, -time * 1.5));
    let edge = exp(-past * past * 30000.0);
    let glow = exp(-abs(past) * 48.0);
    out.burns = burning * fire * (mix(colour, vec3<f32>(1.0, 0.97, 0.90), 0.62) * edge * 2.8 + colour * glow * 0.50);
    // Where two fronts have met they burn on along the line between them.
    let apart = (next - near) * 0.5 + (noise(p * 34.0) - 0.5) * 0.012;
    out.burns += burning * fire * mix(colour, vec3<f32>(1.0, 0.95, 0.86), 0.5) * exp(-apart * apart * 26000.0) * exp(-behind * 7.0) * lit * 1.9;
    // A column's light round its foot, and the rings it sends out.
    let column = table.war.z * night * start.w;
    let beat = fract(time * 0.42 + f32(out.who) * 0.37);
    let off = near / max(table.wave.w, 1e-3);
    let ring = (off - 0.012 - beat * 0.15) / 0.0038;
    out.falls += own * column * (exp(-off * off * 210.0) * 2.6 + exp(-off * 9.0) * 0.22);
    out.burns += own * column * exp(-ring * ring) * (1.0 - beat) * (1.0 - beat) * 1.3;
    // All of it lit: a wave of light runs out over it.
    if (table.wave.y > 0.0) {
        let crest = (near - table.wave.y * (table.wave.x + 0.35)) / 0.085;
        out.falls += vec3<f32>(1.0, 0.94, 0.82) * exp(-crest * crest) * (1.0 - table.wave.y) * 1.5;
    }
    return out;
}

// How much of the light the dark has left at `p` as it comes in from the map's far ends, its edge a ragged
// one, whatever is in sight there (1 all of it; 0 once the light has drawn in).
fn undarkened(p: vec2<f32>) -> f32 {
    if (table.fog.x <= 0.0) {
        return 1.0;
    }
    let left = 1.0 - table.fog.x;
    let edge = 0.03 + 0.22 * left;
    let ragged = (noise(p * 14.0) - 0.5) * edge * 0.8;
    return 1.0 - smoothstep(-edge, edge, distance(p, table.home.xz) + ragged - left * left * (table.home.w + 0.3) + edge * 0.9);
}

// The battle's fog of war on the land at `p`: how much of the light there is left (x: 1 all of it) and how
// well the place is known (y). (What the land lies on is in nobody's sight: `undarkened` alone.)
fn fog_at(p: vec2<f32>) -> vec2<f32> {
    if (table.fog.x <= 0.0) {
        return vec2<f32>(1.0);
    }
    let uv = clamp(p / table.size.xy * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) * table.fog.yz;
    let s = smoothstep(vec2<f32>(0.06), vec2<f32>(0.94), textureSampleLevel(fog_picture, field_sampler, uv, 0.0).xy);
    return vec2<f32>(max(s.x, undarkened(p)), max(s.x, s.y));
}

// What the fog leaves of `c` where it is `fog` ([`fog_at`]): as the battle draws it (`fog_of_war` in
// common.wgsl), its colours drained.
fn fogged(c: vec3<f32>, fog: vec2<f32>) -> vec3<f32> {
    let grey = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let drained = mix(c, grey * vec3<f32>(0.92, 0.98, 1.10), mix(0.88, 0.5, fog.y));
    return mix(drained * mix(0.24, 0.46, fog.y), c, fog.x);
}

// The ground mapped ahead of the light: its squares coming up one after another, `texel` a pixel's size
// there.
fn mapped(p: vec2<f32>, g: Gathered, texel: f32) -> vec3<f32> {
    let side = 0.0625;
    let cell = floor(p / side);
    let own = hash(cell + 31.0);
    let start = table.starts[g.who];
    let reach = table.war.x * (table.wave.x + 0.60) - 0.05 - distance((cell + 0.5) * side, start.xz) - own * 0.30;
    let up = smoothstep(0.0, 0.02, reach) * g.dark;
    let inside = fract(p / side);
    let to_line = min(min(inside.x, 1.0 - inside.x), min(inside.y, 1.0 - inside.y)) * side;
    let rim = clamp((0.0022 - to_line) / max(texel, 1e-5) + 0.5, 0.0, 1.0) * min(1.0, 0.0030 / max(texel, 1e-5));
    let flash = exp(-max(reach, 0.0) * 16.0);
    return g.colour * up * (rim * (0.10 + 0.55 * flash) + 0.012 + 0.16 * flash * own);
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
    let g = gathered(in.place.xz, normal);
    var light = (LAMP * lit + ROOM * (0.55 + 0.45 * normal.y) * sky) * g.lamp;
    // (Ground facing the lit slopes takes some of their light back.)
    light += LAMP * 0.10 * sky * g.lamp + g.falls * (0.4 + 0.6 * sky);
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
        c = mix(c, c * 0.55 + vec3<f32>(0.030, 0.027, 0.018) * g.lamp, line * apart * 0.38 * up);
        // (In the dark they are what the staff's map is read by.)
        c += vec3<f32>(0.026, 0.078, 0.112) * line * apart * g.dark;
    }
    if (table.war.y > 0.0) {
        c += mapped(in.place.xz, g, max(fwidth(in.place.x) + fwidth(in.place.z), 1e-5) * 0.7) + g.burns;
    }
    // The cut's edge catches the lamp.
    let rim = min(min(in.uv.x, 1.0 - in.uv.x) * table.size.x, min(in.uv.y, 1.0 - in.uv.y) * table.size.y) * 2.0;
    c += (paint * 0.5 + 0.03) * (1.0 - smoothstep(0.0, 0.010, rim)) * up * g.lamp;
    return shown(fogged(c, fog_at(in.place.xz)), in.position);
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
    let g = gathered(in.place.xz + vec2<f32>(-0.22, 0.16) * in.place.y, in.normal);
    let light = (LAMP * (lit * 1.05 + 0.26) + ROOM * 0.9) * g.lamp + g.falls * exp(-deep * 7.0);
    return shown(fogged(c * light * (0.42 + 0.58 * foot) + g.burns * exp(-deep * 46.0), fog_at(in.place.xz)), in.position);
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

// The swell's slope: small waves in a few directions, drifting; from near by (`near` 1) finer ones on
// them.
fn swell(p: vec2<f32>, time: f32, near: f32) -> vec2<f32> {
    let a = noise(p * 26.0 + vec2<f32>(time * 0.55, time * 0.21)) - noise(p * 26.0 + vec2<f32>(time * 0.55 + 0.35, time * 0.21));
    let b = noise(p * 26.0 + vec2<f32>(-time * 0.33, time * 0.47) + 40.0) - noise(p * 26.0 + vec2<f32>(-time * 0.33, time * 0.47 + 0.35) + 40.0);
    let c = noise(p * 61.0 - vec2<f32>(time * 0.7, time * 0.4)) - noise(p * 61.0 - vec2<f32>(time * 0.7 + 0.35, time * 0.4));
    let d = noise(p * 61.0 - vec2<f32>(time * 0.2, -time * 0.6) + 17.0) - noise(p * 61.0 - vec2<f32>(time * 0.2, -time * 0.6 + 0.35) + 17.0);
    let wide = vec2<f32>(a + c * 0.6, b + d * 0.6);
    if (near <= 0.0) {
        return wide;
    }
    let q = p * 210.0 + vec2<f32>(time * 0.9, -time * 0.6);
    let r = p * 520.0 - vec2<f32>(time * 1.3, time * 1.1);
    let here = noise(q) + noise(r) * 0.6;
    let fine = vec2<f32>(here - noise(q + vec2<f32>(0.35, 0.0)) - noise(r + vec2<f32>(0.35, 0.0)) * 0.6, here - noise(q + vec2<f32>(0.0, 0.35)) - noise(r + vec2<f32>(0.0, 0.35)) * 0.6);
    return mix(wide, wide * 0.30 + fine * 0.62, near);
}

@fragment
fn fs_sea(in: Sea) -> @location(0) vec4<f32> {
    let close = 1.0 - smoothstep(0.0007, 0.0026, fwidth(in.place.x) + fwidth(in.place.z));
    let fog = fog_at(in.place.xz);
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
        let melt = shown(fogged(glow + gathered(in.place.xz, vec3<f32>(0.0, 1.0, 0.0)).burns, fog), in.position);
        return vec4<f32>(melt.rgb * shore * 0.80, shore * 0.80);
    }
    let slope = swell(in.place.xz, time, close) * 0.42;
    let normal = normalize(vec3<f32>(slope.x, 1.0, slope.y));
    let half_way = normalize(table.lamp.xyz + to_eye);
    let glint = pow(max(dot(normal, half_way), 0.0), 190.0) * 2.4 + pow(max(dot(normal, half_way), 0.0), 26.0) * 0.16;
    let facing = max(dot(normal, to_eye), 0.0);
    let fresnel = 0.03 + 0.97 * pow(1.0 - facing, 5.0);
    let murk = 1.0 - exp(-deep / 34.0);
    let acid = step(1.5, table.sea.y);
    let g = gathered(in.place.xz, normal);
    var c = body * (1.5 + 0.8 * dot(normal, table.lamp.xyz)) * mix(1.0, 1.5, acid) * g.lamp;
    c += ROOM * fresnel * 1.6 * g.lamp + g.falls * (body * 1.6 + 0.030) + g.burns * 0.8;
    // Froth where it laps at the shore.
    let lap = noise(in.place.xz * 42.0 + vec2<f32>(time * 0.25, -time * 0.18));
    let froth = (1.0 - smoothstep(0.6, 4.6 + 3.0 * lap, deep)) * smoothstep(0.0, 0.8, deep) * (0.35 + 0.65 * lap);
    c = mix(c, vec3<f32>(0.62, 0.66, 0.66) * g.lamp, froth * 0.55 * (1.0 - 0.5 * acid));
    let cover = clamp(mix(0.22, 0.66, murk) + fresnel * 0.5 + froth * 0.35 + acid * 0.12, 0.0, 0.94) * shore;
    let e = shown(fogged(c, fog), in.position).rgb;
    // (The lamp's glints are added over whatever shows through.)
    return vec4<f32>(e * cover + LAMP * glint * mix(0.42, 0.20, close) * shore * g.lamp * fog.x, cover);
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
        return shown(fogged(bed(paint, deep) * (LAMP * table.lamp.y + ROOM * 0.8) * gathered(in.place.xz, vec3<f32>(0.0, 1.0, 0.0)).lamp, fog_at(in.place.xz)), in.position);
    }
    let lit = 0.55 + 0.9 * max(dot(in.normal, table.lamp.xyz), 0.0);
    if (table.sea.y > 2.5) {
        let c = body * (1.9 * exp(-deep / 26.0) + 0.55) * (0.8 + 0.4 * noise(in.place.xy * 40.0 + in.place.z * 40.0));
        return vec4<f32>(shown(fogged(c, fog_at(in.place.xz)), in.position).rgb * 0.94, 0.94);
    }
    // Lit from above through the water, dimmer with depth; a bright line along the surface.
    let light = exp(-deep / 46.0);
    let g = gathered(in.place.xz + vec2<f32>(-0.22, 0.16) * in.place.y, in.normal);
    var c = (body * (0.8 + 2.4 * light) * lit + ROOM * 0.10 * light) * g.lamp;
    c += vec3<f32>(0.32, 0.40, 0.42) * exp(-deep / 1.7) * g.lamp + (body * 2.0 + 0.02) * g.falls * light;
    let cover = 0.86;
    return vec4<f32>(shown(fogged(c, fog_at(in.place.xz)), in.position).rgb * cover, cover);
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
    let g = gathered(flat_place, normal);
    out.colour = fogged(leaf * ((LAMP * lit * 1.15 + ROOM * 0.9 * f.w) * g.lamp + g.falls) * shade + g.burns * 0.35 * high, fog_at(flat_place));
    return out;
}

@fragment
fn fs_growth(in: Grown) -> @location(0) vec4<f32> {
    return shown(in.colour, in.position);
}

// ---- The tray ------------------------------------------------------------------------------

struct Box {
    // The middle of its foot's place (xyz) and what it is (w: 0 a rail, 1 a corner's plate).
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
    let corner = in.metal > 0.5;
    var c = select(vec3<f32>(0.118, 0.131, 0.148), vec3<f32>(0.205, 0.226, 0.252), corner);
    let brushed = noise(vec2<f32>((in.place.x + in.place.z) * 26.0, (in.place.y + in.place.x - in.place.z) * 190.0));
    c *= 0.80 + 0.36 * brushed;
    let to_eye = normalize(table.eye.xyz - in.place);
    let half_way = normalize(table.lamp.xyz + to_eye);
    let lit = max(dot(in.normal, table.lamp.xyz), 0.0);
    let shine = pow(max(dot(in.normal, half_way), 0.0), 22.0);
    // The edges worn bright.
    let edge = min(in.span.x - abs(in.face.x), in.span.y - abs(in.face.y));
    let worn = 1.0 - smoothstep(0.0, 0.006, edge);
    // (It stays in the dark: the ground alone is lit.)
    let room = mix(vec3<f32>(1.0), NIGHT * 1.7, table.war.y);
    let light = (LAMP * (lit + 0.16) + ROOM * 0.7) * room + gathered(in.place.xz, in.normal).falls * 0.8;
    var out_light = c * light + c * LAMP * shine * 1.6 * room + c * worn * (0.9 + 1.2 * lit) * room;
    if (corner) {
        // A bolt in the middle of each.
        let r = length(in.face);
        let head = 1.0 - smoothstep(0.017, 0.020, r);
        let ring = smoothstep(0.017, 0.020, r) * (1.0 - smoothstep(0.020, 0.026, r));
        out_light = mix(out_light, vec3<f32>(0.27, 0.29, 0.32) * light * (0.8 + 24.0 * max(-in.face.x - in.face.y, 0.0)), head * step(0.5, in.normal.y));
        out_light *= 1.0 - 0.75 * ring * step(0.5, in.normal.y);
    }
    return shown(out_light * undarkened(in.place.xz), in.position);
}

// ---- The plate it turns on -----------------------------------------------------------------

// The glass of the interface's screens (theme.rs's PANEL), linear.
const GLASS = vec3<f32>(0.0017, 0.0031, 0.0011);

// A light of the plate's as the look the table stands in has it: as bright, in that one's colour.
fn toned(c: vec3<f32>) -> vec3<f32> {
    return mix(c, table.tone.rgb * dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), table.tone.a);
}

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
    // A plotting screen: the lamp's pool on dark green glass, which goes on past it as all the interface's does.
    let pool = exp(-dot(p - table.lamp.xz * 0.25, p - table.lamp.xz * 0.25) * 0.42);
    let on_plate = 1.0 - smoothstep(edge - round_texel, edge + round_texel, r);
    let turned = noise(vec2<f32>(r * 140.0, 3.0)) * 0.5 + noise(vec2<f32>(r * 37.0, 7.0)) * 0.5;
    var c = GLASS + vec3<f32>(0.0068, 0.0108, 0.0058) * pool * mix(0.7, 0.86 + 0.28 * turned, on_plate);
    // Its squares in faint green light: an eighth of the map's longer side each.
    let square = p / 0.25;
    let to_line = abs(fract(square - 0.5) - 0.5) * 0.25;
    let grid = max(line(to_line.x, 0.005, texel), line(to_line.y, 0.005, texel));
    c += vec3<f32>(0.0035, 0.0150, 0.0026) * grid * (0.35 + 0.9 * pool);
    // The bearings round its rim, north in cream.
    let bearing = atan2(p.x, -p.y) * 57.2957795;
    let a5 = abs(fract(bearing / 5.0 - 0.5) - 0.5) * 5.0 / 57.2957795 * r;
    let a45 = abs(fract(bearing / 45.0 - 0.5) - 0.5) * 45.0 / 57.2957795 * r;
    let long_tick = step(a45, 0.03);
    let band = smoothstep(plate - mix(0.055, 0.115, long_tick) - round_texel, plate - mix(0.055, 0.115, long_tick) + round_texel, r) * (1.0 - smoothstep(plate - round_texel, plate + round_texel, r));
    let tick = line(mix(a5, a45, long_tick), mix(0.006, 0.012, long_tick), texel) * band;
    c = mix(c, vec3<f32>(0.090, 0.112, 0.060) * (0.30 + pool), tick * 0.85);
    c = mix(c, vec3<f32>(0.018, 0.045, 0.014) * (0.35 + pool), line(r - plate, 0.008, round_texel) * 0.9);
    c = mix(c, vec3<f32>(0.010, 0.026, 0.008) * (0.35 + pool), line(r - (plate - 0.13), 0.005, round_texel) * 0.7);
    // North: an arrowhead on the rim.
    let n = vec2<f32>(p.x, -p.y - (plate - 0.13));
    let head = n.y - 0.012;
    let wide = (0.088 - head) * 0.62;
    let arrow = clamp((wide - abs(n.x)) / texel + 0.5, 0.0, 1.0) * clamp(head / texel + 0.5, 0.0, 1.0);
    c = toned(mix(c, vec3<f32>(0.62, 0.60, 0.38) * (0.40 + 0.75 * pool), arrow));
    // The slab's shade on it: close under it all round, and thrown away from the lamp.
    let up = table.stand.w;
    let rail = table.size.xy + 0.05;
    let off = abs(p) - rail;
    let near = length(max(off, vec2<f32>(0.0))) + min(max(off.x, off.y), 0.0);
    let thrown = abs(p + normalize(table.lamp.xz) * 0.13 * up) - rail;
    let shade = length(max(thrown, vec2<f32>(0.0))) + min(max(thrown.x, thrown.y), 0.0);
    c *= 1.0 - 0.60 * exp(-max(near, 0.0) * 13.0);
    c *= 1.0 - 0.62 * (1.0 - smoothstep(-0.10, 0.12, shade));
    // (The picture's own edges are the glass of the page's screens.)
    c = mix(c, toned(GLASS), smoothstep(1.5, 3.4, r));
    if (table.war.y > 0.0) {
        // The lamp down: its squares and its bearings glow, and the columns' colours lie on it.
        c *= mix(vec3<f32>(1.0), vec3<f32>(0.30, 0.34, 0.36), table.war.y);
        let glow = (grid * 0.50 + tick * 1.5 + line(r - plate, 0.008, round_texel)) * on_plate * exp(-r * 0.55);
        c += toned(vec3<f32>(0.014, 0.070, 0.016)) * glow * table.war.y * (1.0 - 0.8 * exp(-max(near, 0.0) * 9.0));
        for (var k = 0; k < i32(table.war.w); k++) {
            let d = distance(p, table.starts[k].xz);
            c += table.colours[k].rgb * table.war.z * table.war.y * (0.018 + 0.05 * turned * on_plate) * exp(-d * d * 1.3);
        }
    }
    return shown(c * undarkened(p), in.position);
}

// ---- The columns of light over a battle's starts, and the embers its fronts throw up ----------

struct Column {
    @builtin(position) position: vec4<f32>,
    // How far across it off its middle (x) and up it (y), in table units as over a whole map.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) who: u32,
    // How strong it stands.
    @location(2) @interpolate(flat) strong: f32,
};

const COLUMN_WIDE = 0.16;

@vertex
fn vs_column(@builtin(vertex_index) index: u32, @builtin(instance_index) who: u32) -> Column {
    let corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0));
    var corner = corners;
    let c = corner[index % 6u];
    let start = table.starts[who].xyz;
    // (It stands upright, its face to the viewer.)
    let to_eye = normalize(table.eye.xz - start.xz + vec2<f32>(1e-4, 0.0));
    let thick = max(table.wave.w, 1e-3);
    let p = start + vec3<f32>(to_eye.y, 0.0, -to_eye.x) * c.x * COLUMN_WIDE * thick + vec3<f32>(0.0, c.y * table.wave.z, 0.0);
    var out: Column;
    out.position = table.view * vec4<f32>(p, 1.0);
    out.at = vec2<f32>(c.x * COLUMN_WIDE, c.y * table.wave.z / thick);
    out.who = who;
    out.strong = table.war.z * table.starts[who].w * fog_at(start.xz).x;
    return out;
}

@fragment
fn fs_column(in: Column) -> @location(0) vec4<f32> {
    let x = abs(in.at.x);
    let high = in.at.y;
    let up = high * table.wave.w / table.wave.z;
    let time = table.eye.w;
    let own = f32(in.who) * 7.31;
    let colour = table.colours[in.who].rgb;
    // Threads of light running down it, a white core in a sheath of its colour.
    let threads = 0.55 + 0.9 * noise(vec2<f32>(in.at.x * 150.0 + own, high * 5.2 + time * 1.7)) * noise(vec2<f32>(in.at.x * 60.0 - own, high * 17.0 + time * 3.1));
    // (It opens as it meets the ground.)
    let open = 1.0 + 1.6 * exp(-high * 52.0);
    let core = exp(-x * x / (0.0000220 * open));
    let sheath = exp(-x / (0.0110 * open)) * threads;
    let air = exp(-x / (0.040 * open)) * 0.15;
    // (Its glow in the air comes off the foot at a slant: the ground, lit round it, cuts none of it off.)
    let clear = smoothstep(0.0, 1.0, high / (x * 1.5 + 0.004));
    let fade = pow(max(1.0 - up, 0.0), 1.6) * clear * smoothstep(COLUMN_WIDE, COLUMN_WIDE * 0.6, x);
    let light = (mix(colour, vec3<f32>(1.0), 0.78) * core * 1.15 + colour * (sheath * 0.62 + air)) * fade * in.strong;
    return vec4<f32>(1.0 - exp(-light * 1.6), 0.0);
}

struct Ember {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

@vertex
fn vs_ember(@builtin(vertex_index) index: u32, @builtin(instance_index) ember: u32) -> Ember {
    let corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    var corner = corners;
    let c = corner[index % 6u];
    let seed = vec2<f32>(f32(ember) * 0.7317, f32(ember % 97u) * 1.913);
    let uv = vec2<f32>(hash(seed), hash(seed + 41.0));
    let p = across(uv);
    let g = gathered(p, vec3<f32>(0.0, 1.0, 0.0));
    let own = hash(seed + 83.0);
    // Thrown up as the front passes it, and out a little way behind it.
    let age = past_it(p, g.near) / (0.10 + 0.24 * own);
    let alive = step(0.0, age) * step(age, 1.0) * table.war.y * (1.0 - smoothstep(0.985, 1.0, table.war.x));
    let time = table.eye.w;
    let rise = (1.0 - (1.0 - age) * (1.0 - age)) * (0.05 + 0.15 * own * own);
    let ground = stands(max(field_at(uv).x, select(-1e6, table.sea.x, table.sea.y > 0.5)), 1.0);
    let sway = vec2<f32>(sin(time * (1.3 + own) + own * 40.0), cos(time * (1.1 + own * 0.7) + own * 17.0)) * 0.012 * age;
    let middle = vec3<f32>(p.x + sway.x, ground + rise, p.y + sway.y);
    let to_eye = normalize(table.eye.xyz - middle);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    let over = cross(to_eye, right);
    let size = mix(0.0040, 0.0014, age) * (0.6 + 0.8 * own) * alive;
    var out: Ember;
    out.position = table.view * vec4<f32>(middle + (right * c.x + over * c.y) * size, 1.0);
    out.at = c;
    out.colour = mix(vec3<f32>(1.0, 0.95, 0.85), table.colours[g.who].rgb, clamp(age * 1.5, 0.0, 1.0)) * (1.0 - age) * (0.7 + 0.5 * sin(time * 9.0 + own * 60.0));
    return out;
}

@fragment
fn fs_ember(in: Ember) -> @location(0) vec4<f32> {
    let glow = exp(-dot(in.at, in.at) * 3.2);
    return vec4<f32>(in.colour * glow, 0.0);
}
