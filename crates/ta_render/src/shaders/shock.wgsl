// Shock fronts running out over the ground from big blasts (see shocks.rs): a band of dust
// thrown up off the ground, lying on it as a decal would (draped over the hills, kept on the
// water's surface), as wide as the world says (it grows and shrinks with the zoom, as the blast
// does): a rolling front of billows, lit by the sun from where they stand, thinning behind it
// into rays (dust is thrown in jets) and breaking up as it goes, in the ground's own colour; for
// a blast's first moments its light caught along the front; and, with the heat haze, the air it
// pushes out shimmering ahead of it. What stands in front of it hides it.

struct VIn {
    @builtin(vertex_index) vi: u32,
    // x, z: the middle; y: the lowest it lies (the sea's surface); w: the front's radius (world)
    @location(0) centre: vec4<f32>,
    // rgb: the dust's tint on the ground's colour (over 1 lightens it), a: its opacity at the front
    @location(1) dust: vec4<f32>,
    // rgb: light along the front (linear HDR, added), a: the heat of the air it pushes out
    @location(2) glow: vec4<f32>,
    // x: how far the band trails behind its front (world), y: how far through its life (0..1),
    // z: its seed (0..1: where it breaks), w: how much its front wanders round the ring (0..1)
    @location(3) shape: vec4<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) centre: vec4<f32>,
    @location(2) @interpolate(flat) dust: vec4<f32>,
    @location(3) @interpolate(flat) glow: vec4<f32>,
    @location(4) @interpolate(flat) shape: vec4<f32>,
    // 1 where the blast went off over the water (its light runs on over it), else 0
    @location(5) @interpolate(flat) at_sea: f32,
};

// Sides round the band and rows across it; how far over the ground it lies (world units).
const SEGMENTS: u32 = 96u;
const ROWS: u32 = 4u;
const LIFT: f32 = 2.5;
// How far behind its front and ahead of it the band is drawn (times its trail: past them the
// dust and the air are all but gone) and how far the front wanders out at most (times its
// radius).
const BEHIND: f32 = 1.9;
const AHEAD: f32 = 0.85;
const WANDER: f32 = 0.11;
// How dark the dust's shadow is at the front of its roll, for dust of opacity 1.
const SHADOW: f32 = 0.75;

// How far from the middle the band's rows of corners lie: the innermost and the outermost.
fn band_span(centre: vec4<f32>, shape: vec4<f32>) -> vec2<f32> {
    let reach = centre.w * (1.0 - WANDER * shape.w) - shape.x * BEHIND;
    return vec2<f32>(max(reach, 0.0), centre.w * (1.0 + WANDER * shape.w) + shape.x * AHEAD + 2.0);
}

// Where a front's pattern lies in the noise (its seed moves it about). Noise round the ring is
// taken along a circle in the noise's plane, so it closes on itself without a seam.
fn pattern(seed: f32) -> vec2<f32> {
    return vec2<f32>(37.3, 11.9) * seed + vec2<f32>(3.1, 7.7);
}

// How far `world` is ahead of the front (behind it, negative), in trails; `dir` the way out to it.
// The front bulges out and in round the ring: a blast never runs out evenly.
fn ahead_of_front(world: vec3<f32>, dir: vec2<f32>, centre: vec4<f32>, shape: vec4<f32>) -> f32 {
    let o = pattern(shape.z);
    let bulge = (noise(dir * 1.7 + o) * 0.7 + noise(dir * 4.6 + o.yx) * 0.3) * WANDER * shape.w;
    return (length(world.xz - centre.xz) - centre.w * (1.0 + bulge)) / max(shape.x, 1.0);
}

@vertex
fn vs_shock(in: VIn) -> VOut {
    // Each side of each row a quad: x round the ring (this corner's end of the side), y across
    // it (this corner's row of corners).
    let corners = array<vec2<u32>, 6>(vec2(0u, 0u), vec2(1u, 0u), vec2(1u, 1u), vec2(0u, 0u), vec2(1u, 1u), vec2(0u, 1u));
    let quad = in.vi / 6u;
    let c = corners[in.vi % 6u];
    let a = f32(quad % SEGMENTS + c.x) / f32(SEGMENTS) * 6.2831853;
    let span = band_span(in.centre, in.shape);
    let r = mix(span.x, span.y, f32(quad / SEGMENTS + c.y) / f32(ROWS));
    let xz = in.centre.xz + vec2<f32>(cos(a), sin(a)) * r;
    let world = vec3<f32>(xz.x, max(ground_height(xz), in.centre.y) + LIFT, xz.y);
    var out: VOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.centre = in.centre;
    out.dust = in.dust;
    // (A blast's light in the fog of war: dimmer and without its colour, as its particles' is.)
    let fog = fog_on_light(in.centre.xyz);
    out.glow = vec4<f32>(drained(in.glow.rgb, fog.y) * fog.x, in.glow.a);
    out.shape = in.shape;
    out.at_sea = select(0.0, 1.0, ground_height(in.centre.xz) < in.centre.y);
    return out;
}

// The painted ground's colour at world xz (linear), averaged over its 32 px tiles, as the dust
// particles take it (the map art shows ground point (x, h, z) at art pixel (x, z - h / 2)).
@group(1) @binding(0) var ground_colors: texture_2d<f32>;
@group(1) @binding(1) var ground_sampler: sampler;

fn painted_ground(xz: vec2<f32>, height: f32) -> vec3<f32> {
    let art = vec2<f32>(xz.x, xz.y - height * 0.5);
    let uv = art / (32.0 * vec2<f32>(textureDimensions(ground_colors)));
    return textureSampleLevel(ground_colors, ground_sampler, uv, 0.0).rgb;
}

// Light on the dust, as the dust particles get it: ambient, the sun under the clouds' shadows,
// the fires' and blasts' lights (the blast's own among them) and a lava world's melt; `relit`
// the sun's share on its slopes (1 on the level, its hollows a little darker in the ambient too).
fn dust_light(world: vec3<f32>, relit: f32) -> vec3<f32> {
    var sun = frame.sun_color.rgb * frame.sun_dir.w * 0.45 * relit;
    if (frame.clouds.x > 0.0) {
        sun *= cloud_light(world);
    }
    let ambient = frame.ambient.rgb * 0.8 * mix(1.0, relit, 0.35);
    return ambient + sun + point_lighting_omni(world) * 0.6 + lava_light(world) * 0.6;
}

@fragment
fn fs_shock(in: VOut) -> @location(0) vec4<f32> {
    let rel = in.world.xz - in.centre.xz;
    let d = length(rel);
    let dir = rel / max(d, 1e-3);
    let side = vec2<f32>(-dir.y, dir.x);
    let trail = max(in.shape.x, 1.0);
    let age = in.shape.y;
    let rough = in.shape.w;
    let o = pattern(in.shape.z);
    let u = ahead_of_front(in.world, dir, in.centre, in.shape);
    // (Far ahead of the front or far behind it: nothing, whatever the billows do.)
    if (u > 1.1 || u < -2.2) {
        discard;
    }
    // Billows of dust riding out with the front: noise in polar terms (round the ring, and across
    // it with the trail), turning over as it goes; with their slopes, for the light. (Through the
    // noise q moves round the ring s / d a world unit, and across it -1.3 / trail.)
    let s = 6.0 - u * 1.3;
    let q = dir * s + o + vec2<f32>(age * 1.3, -age * 0.9);
    let n1 = noise_d(q);
    let n2 = noise_d(q * 2.1 + o.yx);
    let n3 = noise_d(q * 4.4 + o * 1.3);
    let billow = n1.x + 0.5 * n2.x + 0.25 * n3.x;
    let gq = n1.yz + 1.05 * n2.yz + 1.1 * n3.yz;
    let billow_slope = dir * (dot(gq, dir) * -1.3 / trail) + side * (dot(gq, side) * s / max(d, 1.0));
    // Soft round its front (quicker ahead of it than behind it), the billows pushing it out and
    // in: no edge anywhere, and nothing left inside it but the dust going out in rays.
    let v = u + billow * 0.55 * rough;
    let k = select(1.0 / 0.65, 1.0 / 0.25, v > 0.0);
    let band = exp(-(v * k) * (v * k));
    if (band < 0.003) {
        discard;
    }
    // Behind its front the dust goes out in rays (a blast throws it in jets), more so as it thins;
    // thinner here and thicker there round the ring, the thin parts going first.
    let rays = noise(dir * 24.0 + o * 2.3 - vec2<f32>(u * 0.3)) + 0.5 * noise(dir * 53.0 + o.yx * 3.1);
    let behind = smoothstep(0.0, -1.2, u) * (0.6 + 0.4 * age);
    let streaked = mix(1.0, saturate(0.55 + rays * 2.2), behind);
    let patches = saturate(0.75 + noise(dir * 2.3 + o.yx * 1.7) * 1.4);
    let density = band * streaked * patches * saturate(0.8 + billow * 0.9);
    let thin = age * 0.3;
    let cover = saturate((density - thin) / (1.0 - thin));
    // Its light: the band a roll of dust (its outer side facing out, its inner side in) about as
    // tall as half its trail, the billows' bumps on it, lit by the sun from where it stands.
    let height = 0.5 * trail;
    let slope = dir * (-2.0 * k * k * v * band * height / trail) + billow_slope * (0.5 * height * band);
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let sun = frame.sun_dir.xyz;
    let relit = clamp(1.0 + 1.2 * (dot(n, sun) - sun.y), 0.45, 1.6);
    // The dust: the ground's colour greyer and pulled towards a mid tone (as the dust particles
    // take it), tinted, lit as they are but for the slopes, then under the fog of war and the haze
    // (`apply_fog`'s, split: the haze goes over its shadow and its light too, below).
    let painted = painted_ground(in.world.xz, in.world.y - LIFT);
    let grey = mix(painted, vec3<f32>(dot(painted, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.35);
    let albedo = in.dust.rgb * mix(grey, vec3<f32>(0.42), 0.4);
    let hazed = fog_factor(in.world);
    let haze = fog_color_at(in.world);
    let color = mix(fog_of_war(albedo * dust_light(in.world, relit), in.world), haze, hazed);
    // (No dust off the water or a lava sea, nor the light it would catch; but light alone runs on
    // over it, an EMP's pulse, and a blast's that went off over it.)
    let dry = saturate((ground_height(in.world.xz) - in.centre.y + 3.0) / 6.0);
    let alpha = clamp(in.dust.a * cover * dry, 0.0, 1.0);
    // Its shadow on the ground under it and beside it, away from the sun (the dust over a point
    // lies towards the sun from it, as far as the roll stands tall over the ground): over pale
    // sand, where dust of the sand's own colour hardly shows, its shadow does. Smooth: the roll's
    // band without its billows, as thick round the ring as the dust is here.
    let caster = in.world.xz + sun.xz / max(sun.y, 0.25) * (0.5 * height);
    let uc = (length(caster - in.centre.xz) - length(rel) + u * trail) / trail;
    let kc = select(1.0 / 0.65, 1.0 / 0.25, uc > 0.0);
    let shadow = SHADOW * in.dust.a * dry * exp(-(uc * kc) * (uc * kc)) * patches * saturate(frame.sun_dir.w);
    // The light along the front (only where the dust is: a broken front catches it broken).
    let caught = select(1.0, dry, in.dust.a > 0.0 && in.at_sea < 0.5);
    let glow = in.glow.rgb * cover * caught * exp(min(u, 0.0) * 3.0) * (1.0 - hazed);
    if (alpha < 0.002 && shadow < 0.002 && all(glow < vec3<f32>(0.002))) {
        discard;
    }
    // Over the picture (premultiplied), the light added; the shadow darkens what is under the dust
    // (as a black layer under it would), the haze in front of it as it is in front of the ground:
    // the ground under it is hazed already, so as the shadow takes the ground's light away the
    // haze's goes back in (far off, all haze, it leaves no mark).
    let shaded = shadow * (1.0 - alpha);
    return vec4<f32>(color * alpha + haze * (hazed * shaded) + glow, alpha + shaded);
}

// The air a front pushes out (drawn with the heat haze, with the hot air of the blasts, see
// heat.rs): heat along the front, a little ahead of its dust, for the composite to shimmer the
// picture through; far fronts less (the shimmer is measured in pixels, as the heat sources' is).
@fragment
fn fs_shock_air(in: VOut) -> @location(0) vec4<f32> {
    let rel = in.world.xz - in.centre.xz;
    let dir = rel / max(length(rel), 1e-3);
    let w = (ahead_of_front(in.world, dir, in.centre, in.shape) - 0.05) / 0.4;
    let far = min(1.0, 900.0 / max(distance(frame.camera_pos.xyz, in.world), 1.0));
    let amount = in.glow.a * exp(-w * w) * frame.heat.x * far;
    if (amount < 0.002) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, amount);
}
