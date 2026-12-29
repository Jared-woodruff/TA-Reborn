// How what is neither a unit nor the ground takes the battle's light: the great letters and the
// words on the ground (letters.wgsl, world_text.wgsl), the metal deposits (ore.wgsl).

// The slope of the ground at `p` (for lighting what lies on it).
fn ground_normal(p: vec2<f32>) -> vec3<f32> {
    let e = 6.0;
    let dx = ground_height(p + vec2<f32>(e, 0.0)) - ground_height(p - vec2<f32>(e, 0.0));
    let dz = ground_height(p + vec2<f32>(0.0, e)) - ground_height(p - vec2<f32>(0.0, e));
    return normalize(vec3<f32>(-dx, 2.0 * e, -dz));
}

// What light reaches `world`, lying on the ground and facing `n`: how much of the sun's or moon's
// gets through the shadows of the units, the relief and the clouds (x); how much of the sky it
// sees (y); whether the point light that lights it most reaches it (z).
fn light_reaching(world: vec3<f32>, n: vec3<f32>, clip: vec4<f32>) -> vec3<f32> {
    let rt = rt_visibility(clip);
    var shadow = 1.0;
    if (rt.traced) {
        shadow = min(min(mix(1.0, rt.sun, frame.screen.w), rt_feature_shadow(world, n)), terrain_sunlight(world));
    } else {
        shadow = shadow_factor(world, n);
    }
    if (frame.clouds.x > 0.0) {
        shadow *= cloud_light(world);
    }
    return vec3<f32>(shadow, contact_occlusion(world.xz) * rt.ao, rt.point);
}

// The light a surface lying in the world takes, as a decal takes it (see `fs_decal` in
// sprite.wgsl), of what reaches it: the sun's or moon's, the sky's fill in the shade, the night's,
// the blasts' and lamps'.
fn lying_light(world: vec3<f32>, n: vec3<f32>, reaching: vec3<f32>) -> vec3<f32> {
    let sun = mix(shadow_fill(), vec3<f32>(1.0), reaching.x) * frame.sun_dir.w * frame.daylight.rgb;
    return (sun + frame.night.rgb) * reaching.y + point_lighting(world, n) * reaching.z;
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

// What a surface mirrors in direction `back`: the sky, or the ground under it dimly.
fn mirrored(back: vec3<f32>) -> vec3<f32> {
    if (frame.sky.w > 0.5) {
        let sky = mix(frame.fog.rgb, frame.sky_zenith.rgb, saturate(back.y * 1.4));
        return mix(frame.ground_bounce.rgb, sky, smoothstep(-0.25, 0.15, back.y));
    }
    return frame.ambient.rgb * 1.3;
}
