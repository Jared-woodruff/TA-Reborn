// Metal deposits (ore.rs): native metal in the ground, where TA painted it and in its shape. Each
// is drawn in two parts. Its bed lies on the ground: the stain round the metal, in the painting's
// own colours and grained as ground is, and from afar the metal itself, glittering as painted. In
// it lies the mass: blocks of metal cleft from one another, their edges worn bright, earth in the
// clefts and round their feet. From afar the mass sinks into the bed, which looks the same there.
// (Prepended: noise.wgsl, ground_mesh.wgsl, surfaces.wgsl.)

struct Deposit {
    // xyz: its place; w: how far its metal stands out of the ground (0..1).
    @location(0) at: vec4<f32>,
    // The ground a building takes, from its place: low x and z, high x and z.
    @location(1) taken: vec4<f32>,
    // How far the metal on that is gone (0..1).
    @location(2) gone: f32,
    // Its bed's picture: the first corner from its place (x, z), world units across, its layer.
    @location(3) picture: vec4<f32>,
    // The rectangle round all that is painted, from its place.
    @location(4) bounds: vec4<f32>,
};

// Two layers a kind of deposit (grow.rs): the stain's colour (its root) and how far within the
// painting's outline it is; how far within the metal's, the metal's light and shade there, and how
// unlike the painting's rim the stain is.
@group(1) @binding(0) var beds: texture_2d_array<f32>;
@group(1) @binding(1) var bed_sampler: sampler;
// The map's heights (see ground_mesh.wgsl).
@group(1) @binding(2) var heightmap: texture_2d<f32>;
// World units an outline's distances are told either side of it (assay.rs).
const SPREAD: f32 = 8.0;

// The ground's detail materials (terrain_detail.rs): brightness, the height's slope, height.
@group(2) @binding(0) var detail_maps: texture_2d_array<f32>;
@group(2) @binding(1) var detail_sampler: sampler;
const SOIL: u32 = 1u;
const GRAVEL: u32 = 4u;

// Native metal, as TA paints it on every world: silver, a breath of lavender in it (linear).
const METAL: vec3<f32> = vec3<f32>(0.5, 0.495, 0.575);

fn heightmap_cells() -> vec2<i32> {
    return vec2<i32>(textureDimensions(heightmap));
}

// The stain's colour as the bed's picture has it (`root`), its grain `speck` lighter or darker: in
// the world's colour grade, and greyer by night, as the ground is.
fn stained(root: vec3<f32>, speck: f32) -> vec3<f32> {
    let c = world_graded(root * root * (1.0 + 0.6 * speck));
    return mix(c, vec3<f32>(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.5 * frame.night.a);
}

// Whether `at` (from the deposit's place) is on the ground its building takes, and how far what
// stood there is gone.
fn gone_at(at: vec2<f32>, taken: vec4<f32>, gone: f32) -> f32 {
    return select(0.0, gone, all(at > taken.xy) && all(at < taken.zw));
}

// What is left of the light at `world` under the water over it: less the deeper, and more and more
// of the water's hue; its last, of the sun as a light with a place: the waves break it up.
fn under_water(world: vec3<f32>) -> vec4<f32> {
    let deep = max(frame.world.y - world.y, 0.0);
    let hue = frame.water_color.rgb / max(max(frame.water_color.r, frame.water_color.g), max(frame.water_color.b, 1e-3));
    return vec4<f32>(mix(hue * 0.75 + 0.22, vec3<f32>(1.0), exp(-deep * 0.05)), exp(-deep * 0.35));
}

// Metal of colour `metal` at `world`, facing `n`, its surface `rough`; `open`: how open it lies;
// `reaching`: what light reaches it (see `light_reaching`).
fn metal_light(world: vec3<f32>, n: vec3<f32>, metal: vec3<f32>, rough_in: f32, open: f32, reaching: vec3<f32>) -> vec3<f32> {
    let l = frame.sun_dir.xyz;
    let v = view_dir(world);
    // Wet from the rain: darker, and it shines.
    let albedo = metal * (1.0 - 0.15 * frame.rain.x);
    let rough = mix(rough_in, 0.22, 0.6 * frame.rain.x);
    let ndl = dot(n, l);
    let shadow = reaching.x;
    let sky = frame.ambient.rgb * mix(vec3<f32>(1.0), frame.daylight.rgb, 0.6);
    let ground = frame.ambient.rgb * vec3<f32>(0.75, 0.62, 0.5);
    var ambient = mix(ground, sky, n.y * 0.5 + 0.5);
    if (frame.ground_bounce.a > 0.0) {
        ambient = mix(ambient, sky_and_ground_light(n, ground), frame.ground_bounce.a);
    }
    ambient *= sky_in_shadow(ndl, shadow) * reaching.y;
    let sun = frame.sun_color.rgb * frame.sun_dir.w;
    let points = point_lighting(world, n) * reaching.z;
    // (Metal scatters little: it is what it mirrors.)
    var c = albedo * 0.26 * ((ambient + frame.night.rgb) * open + sun * max(ndl, 0.0) * shadow * mix(0.35, 1.0, open) + points);
    // (Its flash in the sun: bright, and no lamp.)
    let water = under_water(world);
    c += sun * shadow * min(shine(n, v, l, rough, albedo), vec3<f32>(1.7)) * open * water.a;
    let nv = saturate(dot(n, v));
    let fresnel = albedo + (max(vec3<f32>(1.0 - rough), albedo) - albedo) * pow(1.0 - nv, 5.0);
    let back = reflect(-v, n);
    // (The sky round the sun is lighter than away from it.)
    let toward = 0.42 + 0.9 * pow(saturate(dot(back, l) * 0.5 + 0.5), 3.0);
    c += mirrored(back) * toward * fresnel * (1.0 - 0.5 * rough) * open * open * reaching.y * mix(0.5, 1.0, shadow);
    return (c + point_lighting(world, normalize(n + v * 0.6)) * albedo * 0.5 * reaching.z * open) * water.rgb;
}

// ---- The mass -----------------------------------------------------------------------------------

struct Corner {
    // From the deposit's place, over the ground there; and the middle of its block.
    @location(5) pos: vec3<f32>,
    @location(6) foot: vec2<f32>,
    // The way its face looks; w: how open that lies.
    @location(7) normal: vec4<f32>,
    // How far the side of its face is; how far what is across that lies under it (over it: less
    // than none).
    @location(8) edge: vec2<f32>,
    // Along the face towards that side.
    @location(9) away: vec4<f32>,
    // Its block's light over the metal's mean (halved), its grain's hue and the way that is cleft
    // (of a right angle), and a number of its own.
    @location(10) look: vec4<f32>,
};

// (All of it taken where the face covers the pixel: read at the pixel's middle beside a face seen
// nearly edge on, its values run far out of their range, and one such pixel glared like a lamp.)
struct MassOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec4<f32>,
    // `Corner.edge`, and how high over the ground it is.
    @location(2) @interpolate(perspective, centroid) edge: vec3<f32>,
    @location(3) @interpolate(perspective, centroid) away: vec3<f32>,
    @location(4) @interpolate(flat) look: vec4<f32>,
    // Where on its bed's picture.
    @location(5) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(6) @interpolate(flat) layer: u32,
};

// How deep a block sinks to be gone: the highest there are.
const SUNK: f32 = 7.0;

@vertex
fn vs_mass(d: Deposit, in: Corner) -> MassOut {
    let standing = d.at.w * (1.0 - gone_at(in.foot, d.taken, d.gone));
    var out: MassOut;
    if (standing <= 0.0) {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    let xz = d.at.xz + in.pos.xz;
    let high = in.pos.y - (1.0 - standing) * SUNK;
    out.world = vec3<f32>(xz.x, mesh_height(xz) + high, xz.y);
    out.clip = frame.view_proj * vec4<f32>(out.world, 1.0);
    // (Lying on a slope, its tops rise with it.)
    var n = in.normal.xyz;
    if (n.y > 0.2) {
        let ground = ground_normal(d.at.xz + in.foot);
        n = normalize(n / n.y + vec3<f32>(ground.x, 0.0, ground.z) / ground.y);
    }
    out.normal = vec4<f32>(n, in.normal.w);
    out.edge = vec3<f32>(in.edge, high);
    out.away = in.away.xyz;
    out.look = in.look;
    out.uv = (in.pos.xz - d.picture.xy) / d.picture.z;
    out.layer = u32(d.picture.w);
    return out;
}

// Fine steps across a face where it is cleft, at the distance `s` along what they are crossed by, no two as
// far apart: how they tilt it there.
fn stepped(s: f32, footprint: f32) -> f32 {
    let cell = floor(s);
    let r = f32(hash_u32(bitcast<u32>(i32(cell)))) / 4294967295.0;
    let wide = max(0.06, footprint * 1.4);
    let d = (s - cell - 0.25 - 0.5 * fract(r * 57.3)) / wide;
    return select(0.0, d * exp(-d * d) * (0.02 / wide), r < 0.5);
}

@fragment
fn fs_mass(in: MassOut) -> @location(0) vec4<f32> {
    // (Every derivative, and what needs one, first.)
    let xz = in.world.xz;
    let pixel = max(abs(dpdx(in.edge.x)), abs(dpdy(in.edge.x)));
    let footprint = max(length(dpdx(in.world)), length(dpdy(in.world)));
    let stain_here = textureSample(beds, bed_sampler, in.uv, in.layer);
    let gravel = textureSample(detail_maps, detail_sampler, xz / 19.0, GRAVEL);
    let soil = textureSample(detail_maps, detail_sampler, vec2<f32>(xz.x * 0.8 + xz.y * 0.6, xz.y * 0.8 - xz.x * 0.6) / 17.0, SOIL);
    let face = normalize(in.normal.xyz);
    let own = in.look.w;
    let side = max(in.edge.x, 0.0);

    // Its edges are worn round and bright where they stand free.
    let wide = 0.1 + 0.16 * own;
    let close = 1.0 - smoothstep(0.4, 1.1, pixel / wide);
    let bared = smoothstep(0.02, 0.4, in.edge.y);
    let worn = smoothstep(wide * (0.5 + 1.1 * soil.a), 0.0, side) * bared * close;
    // Here and there it is cleft a little further, along both its ways.
    let turned = in.look.z * 1.5708;
    let along = vec2<f32>(cos(turned), sin(turned));
    let athwart = vec2<f32>(-along.y, along.x);
    let high_up = in.world.y * step(abs(face.y), 0.5);
    let steps = along * stepped(dot(xz, along) * 0.9 + high_up + own * 61.0, footprint * 0.9)
        + athwart * stepped(dot(xz, athwart) * 0.7 - high_up + own * 83.0, footprint * 0.7);
    let pitted = ((soil.gb * 255.0 - 128.0) / 127.0) * 0.1;
    let n = normalize(face + in.away * worn * 0.85 + vec3<f32>(steps.x - pitted.x, 0.0, steps.y - pitted.y));

    // The clefts between the blocks, dark where the next stands higher.
    let cleft = exp(-side / 0.5) * saturate(0.2 - in.edge.y * 1.3) * step(in.edge.y, 0.02);
    let open = saturate(in.normal.w) * (1.0 - 0.75 * cleft);
    let hue = mix(vec3<f32>(0.95, 1.0, 1.04), vec3<f32>(1.03, 0.98, 1.02), in.look.y);
    let painted = mix(1.0, in.look.x * 2.0, 0.6);
    let tone = painted * (0.72 + 0.56 * fract(own * 7.3)) * (1.0 + 0.35 * worn) * (0.9 + 0.2 * soil.r);
    let metal = METAL * hue * tone;
    let rough = 0.27 + 0.16 * fract(own * 9.1) + 0.14 * (soil.a - 0.5) - 0.05 * worn + 0.08 * (1.0 - close);

    let reaching = light_reaching(in.world, face, in.clip);
    var c = metal_light(in.world, n, metal, rough, open, reaching);
    // Earth round its feet, in its clefts and on what lies low between the others.
    let high = in.edge.z + (gravel.a - 0.5) * 0.5 + (soil.a - 0.5) * 1.2 - cleft * 0.9;
    let sunken = smoothstep(0.9, 0.6, in.normal.w) * step(0.5, face.y) * (0.3 + 0.7 * soil.a);
    let earth = max(1.0 - smoothstep(0.0, 0.55, high), sunken * 0.6) * 0.92;
    if (earth > 0.0) {
        let speck = (gravel.r * 2.0 - 1.0) * 0.4 + (soil.r * 2.0 - 1.0) * 0.8;
        let stain = stained(stain_here.rgb, speck) * 0.8;
        c = mix(c, stain * lying_light(in.world, normalize(mix(vec3<f32>(0.0, 1.0, 0.0), face, 0.5)), reaching) * mix(0.5, 1.0, open) * under_water(in.world).rgb, earth);
    }
    return vec4<f32>(apply_fog(c, in.world), 1.0);
}

// ---- The bed ------------------------------------------------------------------------------------

struct BedOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Where on its picture, and how far from the deposit's place (world units).
    @location(1) uv: vec2<f32>,
    @location(2) off: vec2<f32>,
    @location(3) @interpolate(flat) span: f32,
    @location(4) @interpolate(flat) layer: u32,
    // How far its metal stands out, and what a building takes of it.
    @location(5) @interpolate(flat) standing: f32,
    @location(6) @interpolate(flat) taken: vec4<f32>,
    @location(7) @interpolate(flat) gone: f32,
};

// The ground's cells a bed may lie on, along each side.
const CELLS: u32 = 16u;

// The ground's own cells under the deposit, their two triangles split as they are drawn
// (`vs_main` in terrain.wgsl): laid on the ground any other way it sank into it here and there.
@vertex
fn vs_bed(@builtin(vertex_index) vi: u32, d: Deposit) -> BedOut {
    let first = vec2<i32>(floor((d.at.xz + d.bounds.xy) / 16.0));
    let last = vec2<i32>(ceil((d.at.xz + d.bounds.zw) / 16.0));
    let q = vi / 6u;
    let origin = first + vec2<i32>(vec2<u32>(q % CELLS, q / CELLS));
    var out: BedOut;
    if (any(origin >= last) || any(origin < vec2<i32>(0)) || any(origin >= heightmap_cells())) {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    let flipped = split_flipped(height_at(origin), height_at(origin + vec2<i32>(1, 0)), height_at(origin + vec2<i32>(0, 1)), height_at(origin + vec2<i32>(1, 1)));
    var corners = array<vec2<i32>, 6>(vec2<i32>(0, 0), vec2<i32>(1, 1), vec2<i32>(1, 0), vec2<i32>(0, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    if (flipped) {
        corners = array<vec2<i32>, 6>(vec2<i32>(0, 0), vec2<i32>(0, 1), vec2<i32>(1, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    }
    let cell = min(origin + corners[vi % 6u], heightmap_cells());
    let world = vec3<f32>(f32(cell.x) * 16.0, height_at(cell), f32(cell.y) * 16.0);
    out.world = world;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.off = world.xz - d.at.xz;
    out.uv = (out.off - d.picture.xy) / d.picture.z;
    out.span = d.picture.z;
    out.layer = u32(d.picture.w);
    out.standing = d.at.w;
    out.taken = d.taken;
    out.gone = d.gone;
    return out;
}

// The metal's flashes at world `xz`: in some of the cells a few units across, a facet tilted at
// random (and swaying a little over time) that mirrors the light `l` into the eye `v`. A flash is
// a couple of pixels across at the least (`footprint`: world units a pixel), the same light
// spread wider and dimmer, not a single pixel clipped to white that pops as the eye moves; it
// is taken from its own cell and the three nearest round the point, so none is cut off at a
// cell's edge. Too small to see from farther away: a faint, even glitter then. Returns its
// strength (times the sun's light).
fn glints(xz: vec2<f32>, v: vec3<f32>, l: vec3<f32>, footprint: f32) -> f32 {
    let t = frame.world.x;
    let cell = 3.0;
    let p = xz / cell;
    let half = normalize(l + v);
    // From far away: the mean of the flashes, a faint glitter.
    let even = pow(saturate(half.y), 6.0) * 0.11;
    let fine = 1.0 - smoothstep(0.27, 0.4, footprint / cell);
    if (fine <= 0.0) {
        return even;
    }
    let r = max(0.12, 1.75 * footprint / cell);
    let side = select(vec2<i32>(1), vec2<i32>(-1), fract(p) < vec2<f32>(0.5));
    let base = vec2<i32>(floor(p));
    var flashes = 0.0;
    for (var k = 0; k < 4; k++) {
        let c = base + vec2<i32>(k & 1, k >> 1u) * side;
        var h = bitcast<u32>(c.x) * 73856093u ^ bitcast<u32>(c.y) * 19349663u ^ 0x9e3779b9u;
        h = (h ^ (h >> 16u)) * 0x7feb352du;
        h = (h ^ (h >> 15u)) * 0x846ca68bu;
        h = h ^ (h >> 16u);
        let r1 = f32(h & 255u) / 255.0;
        let r2 = f32((h >> 8u) & 255u) / 255.0;
        if (fract(r1 * 7.13 + r2 * 3.7) > 0.45) {
            continue;
        }
        let r3 = f32((h >> 16u) & 255u) / 255.0;
        let r4 = f32((h >> 24u) & 255u) / 255.0;
        let d = length(p - (vec2<f32>(c) + 0.3 + vec2<f32>(r1, r2) * 0.4)) / r;
        let q = saturate(1.0 - d * d);
        let spot = q * q * (0.12 / r) * (0.12 / r);
        let tilt = vec2<f32>(r3, r4) * 2.0 - 1.0 + 0.25 * vec2<f32>(sin(t * 0.7 + r1 * 6.3), cos(t * 0.9 + r2 * 6.3));
        let facet = normalize(vec3<f32>(tilt.x * 0.6, 1.0, tilt.y * 0.6));
        flashes += spot * pow(saturate(dot(facet, half)), 50.0) * 10.0;
    }
    return mix(even, flashes, fine);
}

@fragment
fn fs_bed(in: BedOut) -> @location(0) vec4<f32> {
    // (Every derivative, and what needs one, first.)
    let xz = in.world.xz;
    let footprint = max(length(dpdx(xz)), length(dpdy(xz)));
    let first = textureSample(beds, bed_sampler, in.uv, in.layer);
    let second = textureSample(beds, bed_sampler, in.uv, in.layer + 1u);
    let gravel = textureSample(detail_maps, detail_sampler, xz / 19.0, GRAVEL);
    let soil = textureSample(detail_maps, detail_sampler, vec2<f32>(xz.x * 0.8 + xz.y * 0.6, xz.y * 0.8 - xz.x * 0.6) / 31.0, SOIL);
    let broad = textureSample(detail_maps, detail_sampler, vec2<f32>(xz.x * 0.6 - xz.y * 0.8, xz.y * 0.6 + xz.x * 0.8) / 83.0, SOIL).a;
    // (Nothing of it beyond its picture: the ground's cells reach out of that.)
    let inside = step(max(abs(in.uv.x - 0.5), abs(in.uv.y - 0.5)), 0.5);
    let painted = (first.a - 0.5) * 2.0 * SPREAD;
    let metal_in = (second.r - 0.5) * 2.0 * SPREAD;

    // The stain: the painting's colour with the ground's own grain, its edge as broken as that.
    let cover = smoothstep(-0.6, 4.6, painted + (gravel.a - 0.5) * 0.7 + (soil.a - 0.5) * 1.8 + (broad - 0.45) * 6.0) * inside;
    let stood = in.standing * (1.0 - gone_at(in.off, in.taken, in.gone));
    let ragged = metal_in + (gravel.a - 0.5) * 1.2 + (soil.a - 0.5) * 1.6;
    let soft = max(footprint * 0.6, 0.25);
    // The metal, where its mass does not stand on it.
    let bare = smoothstep(-soft, soft, ragged) * inside * (1.0 - smoothstep(0.5, 0.95, stood));
    // (Fainter where it is as the painting's rim, which TA let pass into the ground; and under water,
    // whose own colour TA painted round it.)
    let water = under_water(in.world);
    let alpha = max(cover * mix(0.45, 0.95, second.b) * mix(0.3, 1.0, water.a), bare);
    if (alpha < 0.004) {
        discard;
    }

    let n = ground_normal(xz);
    let reaching = light_reaching(in.world, n, in.clip);
    let l = frame.sun_dir.xyz;
    // The metal stands over the ground round it: its shadow, and the dark at its foot.
    let toward = l.xz / max(l.y, 0.35) * 1.6 / in.span;
    let before = (textureSampleLevel(beds, bed_sampler, in.uv + toward, in.layer + 1u, 0.0).r - 0.5) * 2.0 * SPREAD;
    let hidden_sun = smoothstep(-0.6, 1.2, before) * mix(0.3, 0.85, stood);
    let foot = mix(1.0, smoothstep(-0.5, 4.5, -metal_in) * 0.5 + 0.5, mix(0.6, 1.0, stood));

    let speck = (gravel.r * 2.0 - 1.0) * 0.4 + (soil.r * 2.0 - 1.0) * 0.8;
    let stain = stained(first.rgb, speck);
    let slope = ((gravel.gb * 255.0 - 128.0) / 127.0) * 0.35 + ((soil.gb * 255.0 - 128.0) / 127.0) * 0.7;
    let relief = clamp(1.0 - dot(slope, l.xz) / max(l.y, 0.3), 0.45, 1.6);
    var c = stain * relief * foot * lying_light(in.world, n, vec3<f32>(reaching.x * (1.0 - hidden_sun), reaching.y, reaching.z)) * water.rgb;

    if (bare > 0.0) {
        let up = normalize(n - vec3<f32>(slope.x, 0.0, slope.y) * 0.5);
        // (The painting's own light and shade.)
        let tone = mix(1.0, second.g * 2.0, 0.75);
        var m = metal_light(in.world, up, METAL * tone, 0.5, 0.92, reaching);
        let sun = frame.sun_color.rgb * frame.sun_dir.w * reaching.x;
        m += sun * vec3<f32>(0.95, 0.93, 1.0) * glints(xz, view_dir(in.world), l, footprint) * water.a;
        c = mix(c, m, bare);
    }
    return vec4<f32>(apply_fog(c, in.world) * alpha, alpha);
}
