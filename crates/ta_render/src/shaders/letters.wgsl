// Great letters of steel standing on the battlefield (letters.rs): the credits' names. Plates of
// armour in worn paint, their edges rubbed to the steel, in the battle's own light.

struct Part {
    // A row each of where it is: turned, sized and moved.
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
    // Its paint (linear), and how worn it is.
    paint: vec4<f32>,
    // What its edges and cuts glow with (linear), and how much of that its face does.
    glow: vec4<f32>,
    // How sooty it is; how much of it is there yet, from its foot up; the heights that is told
    // between.
    state: vec4<f32>,
};
@group(1) @binding(0) var<storage, read> parts: array<Part>;
// The units' own worn paint (model/material.rs): the layer 0's grain (r), where paint gives way
// first (g), scratches (b) and smudges (a); 1's fading (r), where wear gathers (g), streaks (b)
// and stains (a).
@group(1) @binding(1) var material: texture_2d_array<f32>;
@group(1) @binding(2) var material_sampler: sampler;
// How many world units a tile of each covers.
const CLOSE_TILE: f32 = 26.0;
const BROAD_TILE: f32 = 95.0;

const FRONT: u32 = 0u;
const EDGE: u32 = 1u;
const SIDE: u32 = 2u;
const BACK: u32 = 3u;
const RIVET: u32 = 4u;
const FRAME: u32 = 5u;
const SEAM: u32 = 6u;

// Bare steel, the primer under the paint, and the rust that runs from it (linear).
const STEEL: vec3<f32> = vec3<f32>(0.33, 0.35, 0.36);
const PRIMER: vec3<f32> = vec3<f32>(0.07, 0.066, 0.058);
const RUST: vec3<f32> = vec3<f32>(0.14, 0.062, 0.026);
// The frame's steel: the interface's conduits', a cold grey-green.
const FRAME_STEEL: vec3<f32> = vec3<f32>(0.062, 0.072, 0.074);

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) at: vec2<f32>,
    @location(3) word: u32,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) at: vec2<f32>,
    @location(3) @interpolate(flat) word: u32,
    // How far up the part's own foot to its head it is (0..1).
    @location(4) up: f32,
};

fn placed(in: VIn) -> VOut {
    let part = parts[in.word & 0xFFFFFu];
    let p = vec4<f32>(in.pos, 1.0);
    let world = vec3<f32>(dot(part.x, p), dot(part.y, p), dot(part.z, p));
    let n = in.normal.xyz;
    var out: VOut;
    out.world = world;
    out.normal = normalize(vec3<f32>(dot(part.x.xyz, n), dot(part.y.xyz, n), dot(part.z.xyz, n)) + vec3<f32>(0.0, 1e-6, 0.0));
    out.at = in.at;
    out.word = in.word;
    out.up = (world.y - part.state.z) / max(part.state.w - part.state.z, 1e-3);
    return out;
}

@vertex
fn vs_main(in: VIn) -> VOut {
    var out = placed(in);
    out.clip = frame.view_proj * vec4<f32>(out.world, 1.0);
    return out;
}

@vertex
fn vs_shadow(in: VIn) -> VOut {
    var out = placed(in);
    out.clip = frame.shadow_view_proj * vec4<f32>(out.world, 1.0);
    return out;
}

// ---- Being built -------------------------------------------------------------------------------

// Whether it is there yet at `up`; over that is the nanolathe's lattice.
fn there(up: f32, part: Part) -> bool {
    return up <= part.state.y * 1.04 - 0.02;
}

// The lattice the nanolathe builds along: how bright it is there (0: nothing but air). Its lines
// run up and across the sheet; every edge of the plate is one.
fn lattice(in: VOut, kind: u32, grid: vec2<f32>, wide: vec2<f32>) -> f32 {
    if (kind == EDGE || kind == SIDE || kind == SEAM) {
        return 1.0;
    }
    let off = abs(fract(grid - 0.5) - 0.5) / max(wide, vec2<f32>(1e-4));
    let line = 1.0 - saturate(min(off.x, off.y) - 0.3);
    return line * 0.7;
}

@fragment
fn fs_shadow(in: VOut) {
    let part = parts[in.word & 0xFFFFFu];
    if (part.state.y < 1.0 && !there(in.up, part)) {
        discard;
    }
}

// ---- What it is made of ------------------------------------------------------------------------

struct Made {
    albedo: vec3<f32>,
    rough: f32,
    metal: f32,
    // How open it lies.
    open: f32,
};

fn made(in: VOut, part: Part, kind: u32, close: vec4<f32>, broad: vec4<f32>) -> Made {
    var m: Made;
    let worn = part.paint.a;
    let uneven = smoothstep(0.2, 0.85, broad.g * 0.55 + close.a * 0.45);
    let steel = STEEL * (0.72 + 0.5 * close.r);
    m.open = 1.0;
    if (kind == FRAME) {
        m.albedo = FRAME_STEEL * (0.86 + 0.28 * broad.r) * (0.9 + 0.2 * close.r);
        m.albedo = mix(m.albedo, RUST, broad.a * 0.16 * worn);
        // (Its paint gone to the bare steel in places.)
        let bare = smoothstep(0.62, 0.9, broad.g + (close.g - 0.5) * 0.3) * 0.22;
        m.albedo = mix(m.albedo, steel * 0.6, bare);
        m.rough = 0.42 + 0.24 * close.a;
        m.metal = 0.6;
        return m;
    }
    // The paint: faded in broad patches, its grain; what ran down it, and the dirt thrown up at its
    // foot; scratched into its own colour and, deep, to the steel; chipped where it gives way first.
    var paint = part.paint.rgb;
    paint *= 1.0 + ((broad.r - 0.5) * 0.46 + (close.a - 0.5) * 0.16 + (close.r - 0.5) * 0.24) * worn;
    paint = mix(paint, paint * vec3<f32>(0.60, 0.56, 0.50), broad.a * 0.55 * worn);
    paint = mix(paint, paint * vec3<f32>(0.52, 0.47, 0.42) + RUST * 0.12, smoothstep(0.25, 0.9, broad.b) * 0.7 * worn);
    paint *= 1.0 - 0.34 * worn * smoothstep(0.55, 0.0, in.up + (broad.g - 0.5) * 0.5);
    // (Scratches: bright where they are shallow, the steel in the deep ones.)
    let deep = smoothstep(0.45, 0.95, close.b) * smoothstep(0.35, 0.75, broad.g);
    paint = mix(paint, paint * 1.25 + STEEL * 0.08, close.b * 0.55 * worn);
    let chips = max(smoothstep(0.05, 0.0, close.g - (broad.g - 0.72) * 0.9), deep * 0.8) * worn;
    m.albedo = mix(paint, mix(PRIMER, steel, 0.6), chips * 0.88);
    // (Satin where it is rubbed, chalky where it has faded.)
    m.rough = clamp(0.44 + (close.a - 0.5) * 0.26 + (broad.r - 0.5) * 0.34, 0.26, 0.95);
    m.metal = 0.25 + 0.5 * chips;
    if (kind == EDGE || kind == RIVET) {
        // Rubbed to the steel, here more, there less.
        let rub = select(0.42 + 0.5 * uneven, 0.25 + 0.4 * uneven, kind == RIVET) * saturate(0.4 + worn);
        m.albedo = mix(m.albedo * 1.06, steel * 1.25, rub);
        m.rough = mix(m.rough, 0.34, rub);
        m.metal = mix(m.metal, 0.85, rub);
    } else if (kind == SIDE) {
        // Armour's thickness: the paint thinner there, the steel's own colour through it.
        m.albedo = mix(m.albedo * 0.62, steel * 0.55, 0.45 + 0.3 * uneven);
        m.rough = 0.6;
        m.metal = 0.45;
        m.open = 0.92;
    } else if (kind == SEAM) {
        m.albedo = PRIMER * 0.8;
        m.rough = 0.8;
        m.metal = 0.3;
        m.open = 0.45;
    } else if (kind == BACK) {
        m.albedo = mix(PRIMER * 1.6, RUST, broad.a * 0.5) * (0.8 + 0.4 * close.r);
        m.rough = 0.75;
        m.metal = 0.25;
    }
    return m;
}

// How much of the light from `l` a rough surface throws towards `v` (GGX, its shine alone).
fn shine(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>) -> vec3<f32> {
    let h = normalize(l + v);
    let nh = saturate(dot(n, h));
    let nv = max(dot(n, v), 1e-3);
    let nl = saturate(dot(n, l));
    let a = rough * rough;
    let d = nh * nh * (a * a - 1.0) + 1.0;
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let g = 1.0 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let f = f0 + (1.0 - f0) * pow(1.0 - saturate(dot(h, v)), 5.0);
    return f * min(a * a / (3.14159 * d * d) * g * 0.25, 12.0) * nl;
}

fn lit(in: VOut, m_in: Made, part: Part, kind: u32, close: vec4<f32>, broad: vec4<f32>) -> vec3<f32> {
    var m = m_in;
    let l = frame.sun_dir.xyz;
    let v = view_dir(in.world);
    let n = normalize(in.normal);
    // Soot, more of it near what burnt it: thick where dirt gathers.
    let soot = saturate(part.state.x * 1.6 - 0.6 * (1.0 - broad.g) - 0.3 * close.r);
    m.albedo = mix(m.albedo, vec3<f32>(0.018, 0.016, 0.014), soot * 0.9);
    m.rough = mix(m.rough, 0.92, soot);
    m.metal *= 1.0 - soot;
    // Wet from the rain: darker, and it shines.
    m.albedo *= 1.0 - 0.18 * frame.rain.x;
    m.rough = mix(m.rough, 0.22, 0.6 * frame.rain.x * saturate(n.y + 0.6));
    if (frame.night.a > 0.0) {
        m.albedo = mix(m.albedo, vec3<f32>(dot(m.albedo, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.35 * frame.night.a);
    }
    var shadow = shadow_factor(in.world, n);
    if (frame.clouds.x > 0.0) {
        shadow *= cloud_light(in.world);
    }
    let ndl = dot(n, l);
    let sky = frame.ambient.rgb * mix(vec3<f32>(1.0), frame.daylight.rgb, 0.6);
    let ground = frame.ambient.rgb * vec3<f32>(0.75, 0.62, 0.5);
    var ambient = mix(ground, sky, n.y * 0.5 + 0.5);
    if (frame.ground_bounce.a > 0.0) {
        ambient = mix(ambient, sky_and_ground_light(n, ground), frame.ground_bounce.a);
    }
    ambient *= sky_in_shadow(ndl, shadow);
    let above = above_ground(in.world);
    var open = m.open;
    if (frame.ao.z > 0.0) {
        open *= near_ground_occlusion(in.world, above, 14.0);
    }
    let sun = frame.sun_color.rgb * frame.sun_dir.w;
    let f0 = mix(vec3<f32>(0.04), m.albedo * 1.6, m.metal);
    let body = m.albedo * (1.0 - 0.6 * m.metal);
    var color = body * (ambient * open + sun * max(ndl, 0.0) * shadow * 1.1 + point_lighting(in.world, n) + lava_on(lava_light(in.world), n) + melt_glow(in.world, n, above) * open + frame.night.rgb * open);
    // What it mirrors: the sun, and the sky and the ground dimly.
    color += sun * shadow * shine(n, v, l, m.rough, f0) * open;
    let back = reflect(-v, n);
    var env = frame.ambient.rgb * 1.3;
    if (frame.sky.w > 0.5) {
        env = mix(frame.fog.rgb, frame.sky_zenith.rgb, saturate(back.y * 1.4));
        env = mix(frame.ground_bounce.rgb, env, smoothstep(-0.25, 0.15, back.y));
    }
    let nv = saturate(dot(n, v));
    let fresnel = f0 + (max(vec3<f32>(1.0 - m.rough), f0) - f0) * pow(1.0 - nv, 5.0);
    color += env * fresnel * (1.0 - 0.55 * m.rough) * open;
    // Lights beside it on the bare steel.
    color += point_lighting(in.world, normalize(n + v * 0.6)) * f0 * m.metal * 0.8;
    // Its cuts and edges glowing, and its face by as much as told.
    let edge = kind == EDGE || kind == SEAM || kind == SIDE;
    color += part.glow.rgb * select(part.glow.a, select(1.0, 0.55, kind == SIDE), edge);
    return color;
}

struct Looked {
    close: vec4<f32>,
    broad: vec4<f32>,
    grid: vec2<f32>,
    wide: vec2<f32>,
};

// (Every derivative before anything is left out.)
fn looked(at: vec2<f32>) -> Looked {
    var out: Looked;
    out.close = textureSample(material, material_sampler, at / CLOSE_TILE, 0);
    out.broad = textureSample(material, material_sampler, at / BROAD_TILE, 1);
    out.grid = at / 7.0;
    out.wide = fwidth(out.grid);
    return out;
}

fn colour(in: VOut, look: Looked) -> vec4<f32> {
    let part = parts[in.word & 0xFFFFFu];
    let kind = in.word >> 20u;
    if (part.state.y < 1.0 && !there(in.up, part)) {
        // Not there yet: the lattice, flickering a little, the brighter the nearer the work is.
        let bright = lattice(in, kind, look.grid, look.wide);
        if (part.state.y <= 0.0 || bright < 0.35) {
            return vec4<f32>(0.0);
        }
        let near = exp(-max(in.up - part.state.y, 0.0) * 5.0);
        let flicker = 0.75 + 0.25 * sin(frame.world.x * 23.0 + in.at.x * 0.7 + in.at.y * 1.3);
        return vec4<f32>(vec3<f32>(0.10, 1.0, 0.16) * bright * flicker * (0.25 + 2.2 * near), 1.0);
    }
    var c = lit(in, made(in, part, kind, look.close, look.broad), part, kind, look.close, look.broad);
    if (part.state.y < 1.0) {
        // The line the work is at.
        c += vec3<f32>(0.25, 2.6, 0.4) * smoothstep(0.05, 0.0, abs(in.up - part.state.y));
    }
    return vec4<f32>(apply_fog(c, in.world), 1.0);
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let c = colour(in, looked(in.at));
    if (c.a == 0.0) {
        discard;
    }
    return c;
}

@fragment
fn fs_reflection(in: VOut) -> @location(0) vec4<f32> {
    let look = looked(in.at);
    if (!seen_in_water(in.world)) {
        discard;
    }
    let c = colour(in, look);
    if (c.a == 0.0) {
        discard;
    }
    return c;
}
