// What grows low over the ground near the eye and what lies loose on it, looked for a place at a time (see
// undergrowth.rs): what the ground is made of there says what stands on it, in the ground's own colour and light.
// (The ground's own shader comes before this file: `ground_material`, `macro_ground` and the rest are its.
// `PATCH`, `THINGS`, `NEAR`, `REACH`, `BLADES`, `ROOM` and `FIRST` come from undergrowth.rs.)

struct Growth {
    // The view's sides: what lies outside any of them is not seen.
    planes: array<vec4<f32>, 6>,
    // x = how many world units a pixel spans, one unit from the eye
    view: vec4<f32>,
};

// A place kept bare: a burn, a metal deposit, or the ground under a building.
struct Spot {
    // xy = its middle (world xz), zw = how far it reaches along x and along z
    place: vec4<f32>,
    // x = 1 for a round one, y = how bare it is
    what: vec4<f32>,
};

// What stands somewhere (`GrownIn` in undergrowth.wgsl reads it).
struct Thing {
    // xyz = its foot, w = its size
    root: vec4<f32>,
    // Halves, four and four: which way it is turned (its cosine and sine), how much wider its blades are and how
    // tall it is; its colour and how much of the sun it has; the other light on it and how open the sky is; how far
    // the wind bends its tip (xz), how dry it is and its flowers' hue.
    rest: array<u32, 8>,
};

struct Draw {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
};

@group(3) @binding(0) var<uniform> growth: Growth;
@group(3) @binding(1) var<storage, read> places: array<vec2<f32>>;
@group(3) @binding(2) var<storage, read> jobs: array<vec4<i32>>;
@group(3) @binding(3) var<storage, read> spots: array<Spot>;
@group(3) @binding(4) var<storage, read_write> things: array<Thing>;
@group(3) @binding(5) var<storage, read_write> draws: array<Draw>;

const GRASS: u32 = 0u;
const FAR_GRASS: u32 = 1u;
const FERN: u32 = 2u;
const FLOWERS: u32 = 3u;
const STONE: u32 = 4u;

// How much of what may stand on the ground does, `d` units from the eye. (`share_at` in undergrowth.rs.)
fn share_at(d: f32) -> f32 {
    return pow(NEAR / max(d, NEAR), 1.5) * (1.0 - smoothstep(0.8, 1.0, d / REACH));
}

// How much of a guess at the ground is material `m`.
fn share_of(g: GroundMaterial, m: u32) -> f32 {
    return select(0.0, 1.0 - g.mix_b, g.a == m) + select(0.0, g.mix_b, g.b == m);
}

// How bare the ground at `xz` is kept by the spots a patch is told of (`list`: the first, and how many).
fn kept_bare(xz: vec2<f32>, list: i32) -> f32 {
    let first = u32(list) & 0xFFFFu;
    let last = first + (u32(list) >> 16u);
    var bare = 0.0;
    for (var i = first; i < last; i++) {
        let s = spots[i];
        let off = abs(xz - s.place.xy) / max(s.place.zw, vec2<f32>(0.01));
        // (A burn is ragged at its edge, by the thing: see `grown` below.)
        let k = select(step(max(off.x, off.y), 1.0), 1.0 - smoothstep(0.45, 0.85, length(off)), s.what.x > 0.5);
        bare = max(bare, k * s.what.y);
    }
    return bare;
}

fn stand(kind: u32, thing: Thing) {
    let slot = atomicAdd(&draws[kind].instance_count, 1u);
    if (slot >= ROOM[kind]) {
        // (No room for it: the draw is told of no more than there are.)
        atomicSub(&draws[kind].instance_count, 1u);
        return;
    }
    things[FIRST[kind] + slot] = thing;
}

@compute @workgroup_size(64)
fn cs_grow(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) k: u32) {
    let job = jobs[group.x];
    let index = u32(job.z) + k;
    let rank = (f32(index) + 0.5) / THINGS;
    // The patch's places are the same in every patch, turned, mirrored and shifted round by its own number.
    let own = hash_u32(bitcast<u32>(job.x) ^ hash_u32(bitcast<u32>(job.y) + 0x9E3779B9u));
    var p = places[index];
    p = select(p, p.yx, (own & 1u) != 0u);
    p.x = select(p.x, 1.0 - p.x, (own & 2u) != 0u);
    p.y = select(p.y, 1.0 - p.y, (own & 4u) != 0u);
    p = fract(p + vec2<f32>(f32((own >> 8u) & 0xFFu), f32((own >> 16u) & 0xFFu)) / 256.0);
    let xz = (vec2<f32>(job.xy) + p) * PATCH;
    if (any(xz < vec2<f32>(10.0)) || any(xz > frame.world.zw - 10.0)) {
        return;
    }
    let dice = vec4<f32>(hash_u32x4(vec4<u32>(own + index * 4u) + vec4<u32>(0u, 1u, 2u, 3u)) >> vec4<u32>(8u)) / 16777216.0;

    let foot = vec3<f32>(xz.x, mesh_height(xz), xz.y);
    let d = distance(foot, frame.camera_pos.xyz);
    // The last in rank go first with the distance, and shrink as they go; and nothing stands right before the eye.
    var grown = saturate(11.0 - 10.0 * rank / max(share_at(d), 1e-4)) * smoothstep(9.0, 16.0, d);
    let water_on = frame.water.w > 0.5;
    if (grown <= 0.02 || (water_on && foot.y < frame.world.y + 1.2)) {
        return;
    }
    for (var i = 0; i < 6; i++) {
        if (dot(growth.planes[i].xyz, foot + vec3<f32>(0.0, 2.5, 0.0)) + growth.planes[i].w < -7.0) {
            return;
        }
    }
    let bare = kept_bare(xz, job.w);
    grown *= saturate(1.0 - 1.6 * bare + 0.6 * dice.w * step(bare, 0.99));
    if (grown <= 0.02) {
        return;
    }

    // What the ground is there: as its own shader has it (`ground_color` in terrain.wgsl), up close.
    let gs = smooth_gradient(xz);
    let level = inverseSqrt(1.0 + dot(gs, gs));
    let n = vec3<f32>(-gs.x, 1.0, -gs.y) * level;
    let lies = ground_lies(xz);
    let looks = ground_looks(xz);
    let px = surface_art_px(xz, foot.y);
    let seen = painting_at(px, 3.0);
    let stony = (1.0 - smoothstep(0.955, 0.985, level)) * lies.y;
    let shore = shore_at(xz);
    // (Nothing grows on a beach, nor where TA's sea was painted on its land.)
    let inland = smoothstep(16.0, 44.0, -shore.out);
    let g = ground_material(seen, 1.0 - level, stony, 0.0);
    let tint = sqrt(max(seen, vec3<f32>(0.0)));
    let green = smoothstep(-0.01, 0.04, tint.g - max(tint.r, tint.b));
    let sand = share_of(g, 0u);
    let soil = share_of(g, 1u) * (1.0 - green);
    let turf = share_of(g, 2u) + share_of(g, 1u) * green;
    let rock = share_of(g, 3u);
    let gravel = share_of(g, 4u);
    let snow = share_of(g, 5u);
    let cinder = share_of(g, 7u);
    let dust = share_of(g, 9u);

    // How much of each kind of thing there is about (its chance of standing on this place).
    let clumps = noise_at(array<vec2<f32>, 4>(xz / 41.0, xz / 13.0 + vec2<f32>(5.3, 1.7), xz / 97.0 + vec2<f32>(-3.1, 8.2), xz / 19.0 + vec2<f32>(2.9, -6.4)), 4u);
    let thick = 0.5 + 1.5 * clumps.x + 1.1 * clumps.y;
    // (On the map's plain ground, and wherever else TA painted it green: up its hills too, but on no cliff.)
    let plain = smoothstep(0.35, 0.75, lies.x);
    let gentle = smoothstep(0.7, 0.82, level) * inland * g.sure;
    let open = plain * gentle;
    let grassy = max(plain, smoothstep(0.015, 0.05, tint.g - max(tint.r, tint.b)) * (1.0 - stony)) * gentle;
    let wood = lies.z * min(detail_weight(2u), 1.0);
    let loose = smoothstep(0.62, 0.8, level) * smoothstep(4.0, 12.0, -shore.out);
    let stones = loose * max(0.5 * lies.w * smoothstep(0.1, 0.7, thick),
        plain * smoothstep(0.35, 0.75, thick) * (0.13 * gravel + 0.12 * rock + 0.1 * cinder + 0.09 * dust + 0.02 * sand + 0.025 * soil));
    let ferns = open * wood * 0.42 * smoothstep(0.35, 0.8, 0.5 + 1.8 * clumps.w);
    let meadow = grassy * turf * mix(1.0, 0.3, wood) * smoothstep(-0.05, 0.5, thick - 0.25 * looks.x);
    let blooms = meadow * (1.0 - wood) * (1.0 - 0.7 * looks.x) * 0.34 * smoothstep(0.1, 0.3, clumps.z) * smoothstep(0.4, 0.7, 0.5 + 1.6 * clumps.w);
    // (Where little grows, it grows together: tussocks here and there, and nothing between them.)
    let straw = open * (0.8 * soil + 0.42 * sand + 0.1 * snow + 0.1 * gravel) * smoothstep(0.84, 1.16, thick + 0.6 * clumps.w);
    var pick = dice.x;
    var kind = GRASS;
    if (pick < stones) {
        kind = STONE;
    } else if (pick < stones + ferns) {
        kind = FERN;
    } else if (pick < stones + ferns + blooms) {
        kind = FLOWERS;
    } else if (pick >= stones + ferns + blooms + max(meadow - blooms, 0.0) + straw) {
        return;
    }
    let dry = pick >= stones + ferns + meadow && kind == GRASS;

    // The ground's colour round it, the same way as the ground comes by it.
    let weather = vec2<f32>(mix(1.0, 0.68, frame.rain.x), (1.0 - 0.5 * frame.night.a) * (1.0 + 0.3 * frame.rain.x));
    var c = weathered(painting_at(px, 2.5), weather);
    let l0 = max(luminance(c), 1e-4);
    let physical = mix(vec3<f32>(l0), c, 0.87) * mix(MATERIAL_TINT[g.a], MATERIAL_TINT[g.b], g.mix_b);
    c = mix(c, physical * l0 / max(luminance(physical), 1e-4), 0.72);
    c = mix(c, macro_ground(c, xz, 1.0, 0.0), lies.x * smoothstep(0.55, 0.8, level));
    c = mix(c, vec3<f32>(luminance(c)), detail_world.look[4].x);
    if (kind != FERN) {
        c = wood_floor(c, wood * 0.7);
    }
    var size = 1.0;
    var tall = 1.0;
    var dryness = 0.0;
    if (kind == STONE) {
        // Many small ones, and here and there a large one, under a cliff above all.
        size = mix(0.4, 0.95, dice.y) + (0.5 + 1.6 * lies.w) * pow(dice.z, 5.0);
        tall = mix(0.62, 1.0, fract(dice.y * 7.3));
        c = mix(c, vec3<f32>(luminance(c)) * vec3<f32>(1.04, 1.0, 0.94), 0.3) * mix(0.8, 1.2, fract(dice.z * 5.1));
    } else if (kind == FERN) {
        // (Greener than the brown it stands on, and in the trees' shade.)
        let l = luminance(c);
        size = mix(0.7, 1.35, dice.y);
        tall = mix(0.8, 1.15, dice.z);
        c = mix(c, l * vec3<f32>(0.72, 1.28, 0.42), 0.6) * 0.92;
        dryness = 0.25 * looks.x;
    } else {
        size = mix(0.62, 1.12, dice.y) * mix(0.8, 1.15, saturate(thick));
        tall = mix(0.75, 1.15, dice.z);
        dryness = saturate(0.1 + 0.75 * looks.x + 0.5 * clumps.x);
        if (dry) {
            // (Straw, bleached: paler than the earth it stands on, or it would look green there; darker than snow.)
            let l = luminance(c);
            c = mix(c, mix(vec3<f32>(1.44, 1.0, 0.46) * 1.3, vec3<f32>(1.2, 1.0, 0.74) * 0.3, snow) * l, 0.78);
            dryness = mix(0.5, 0.12, snow);
            size *= 1.3;
        }
    }
    c = world_graded(c);

    // And its light: the slope's, its shadows, the sky's share and the lights' about.
    let sunward = frame.sun_dir.xyz;
    let flat_ndl = max(sunward.y, 0.2);
    let relit = clamp(1.0 + frame.sun_color.a * (max(dot(n, sunward), 0.0) - flat_ndl) / flat_ndl, 0.35, 1.7);
    let world = foot + n;
    let shadow = mix(1.0, shadow_factor(world, n) * cloud_light(world), smoothstep(0.0, 0.05, dot(n, sunward)));
    let ao = contact_occlusion(xz) * mix(1.0, terrain_occlusion(xz, 0.0), frame.ao.x * mix(0.3, 1.0, smoothstep(0.012, 0.12, luminance(c))));
    let other = frame.night.rgb * ao + point_lighting(world, n) * (0.5 + 0.5 * ao);
    if (kind != STONE) {
        c *= relit;
    }

    // (Blades no narrower than a pixel, or they would sparkle as the eye moves.)
    size *= grown;
    let widen = clamp(growth.view.x * d / (0.36 * max(size, 0.2)), 1.0, 4.0);
    if (kind == GRASS && d > BLADES) {
        kind = FAR_GRASS;
    }
    // (Still with the ground's own life: with reduced motion.)
    let bend = wind_bend(foot, 5.0 * size, 5.0 * size) * (5.0 * min(frame.wind.z, frame.rain.z));
    let angle = dice.w * TAU;
    var thing: Thing;
    thing.root = vec4<f32>(foot, size);
    thing.rest = array<u32, 8>(
        pack2x16float(vec2<f32>(cos(angle), sin(angle))), pack2x16float(vec2<f32>(widen, tall)),
        pack2x16float(c.rg), pack2x16float(vec2<f32>(c.b, shadow)),
        pack2x16float(other.rg), pack2x16float(vec2<f32>(other.b, ao)),
        pack2x16float(bend.xz), pack2x16float(vec2<f32>(dryness, saturate(0.5 + 1.6 * clumps.z * sign(clumps.x) + 0.25 * (dice.z - 0.5)))),
    );
    stand(kind, thing);
}
