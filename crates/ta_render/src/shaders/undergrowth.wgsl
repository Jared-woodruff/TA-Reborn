// What grew near the eye (undergrowth_grow.wgsl), drawn: its vertices lit as the ground they stand on, its pixels
// no more than their colour. (`REACH` and `BLADES` come from undergrowth.rs.)

struct GrownIn {
    // Its mesh (`GrownVertex` in undergrowth.rs).
    @location(0) spine: vec4<f32>,
    @location(1) side: vec4<f32>,
    @location(2) normal: vec4<f32>,
    @location(3) tone: vec4<f32>,
    // Where and how it stands (`Thing` in undergrowth_grow.wgsl).
    @location(4) root: vec4<f32>,
    @location(5) stance: vec4<f32>,
    @location(6) paint: vec4<f32>,
    @location(7) light: vec4<f32>,
    @location(8) wild: vec4<f32>,
};

struct GrownOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
};

// What colour a meadow's flowers are there: cream, yellow or lilac.
fn petals(hue: f32) -> vec3<f32> {
    let c = mix(vec3<f32>(0.66, 0.63, 0.52), vec3<f32>(0.66, 0.45, 0.05), smoothstep(0.44, 0.5, hue));
    return mix(c, vec3<f32>(0.36, 0.25, 0.52), smoothstep(0.66, 0.72, hue));
}

@vertex
fn vs_undergrowth(in: GrownIn) -> GrownOut {
    let off = in.root.xyz - frame.camera_pos.xyz;
    let far = length(off);
    let up = max(in.spine.w, 0.0);
    // (Some of a tuft's blades are only there from close up: they sink into it before it is drawn without them.)
    let kept = 1.0 - in.side.w * smoothstep(0.6, 1.0, far / BLADES);
    let c = in.stance.x;
    let s = in.stance.y;
    var p = in.spine.xyz * 16.0;
    p.y *= in.stance.w * kept;
    p += in.side.xyz * (4.0 * in.stance.z * kept);
    p = vec3<f32>(c * p.x - s * p.z, p.y, s * p.x + c * p.z) * in.root.w;
    p += vec3<f32>(in.wild.x, -0.35 * length(in.wild.xy), in.wild.y) * up * up;
    let world = in.root.xyz + p;

    let n = normalize(vec3<f32>(c * in.normal.x - s * in.normal.z, in.normal.y, s * in.normal.x + c * in.normal.z));
    let sunward = frame.sun_dir.xyz;
    let ndl = dot(n, sunward);
    let shadow = in.paint.w;
    var paint = in.paint.rgb;
    var sun: vec3<f32>;
    if (in.normal.w > 0.5) {
        // A blade, a frond or a petal: as light as the ground on the whole, dark at its foot among the others, its
        // tip drier; lit from either side, and glowing where the sun stands behind it.
        let l = dot(paint, vec3<f32>(0.2126, 0.7152, 0.0722));
        let dry = saturate(in.wild.z * (0.35 + 0.9 * in.tone.y)) * mix(0.35, 1.0, up);
        paint = mix(paint, l * vec3<f32>(1.62, 1.08, 0.42), 0.6 * dry);
        // (From afar a tuft is one colour, not a speckle.)
        let plain = 0.6 * smoothstep(0.2, 0.9, far / REACH);
        paint *= mix(mix(0.6, 1.36, up) * mix(0.8, 1.2, in.tone.x), 1.0, plain);
        if (in.tone.w > 0.25) {
            // (A petal, or the yellow in the middle of a flower.)
            let head = select(vec3<f32>(0.6, 0.36, 0.04), petals(in.wild.w), in.tone.w > 0.75);
            paint = mix(head, vec3<f32>(0.4), 0.5 * frame.night.a) * mix(0.55, 1.1, in.tone.x);
        }
        let glow = pow(saturate(dot(off / max(far, 1.0), sunward)), 2.0) * up * shadow;
        sun = mix(shadow_fill(), vec3<f32>(1.0), shadow) * mix(0.86, 1.14, abs(ndl)) + glow * vec3<f32>(0.9, 0.95, 0.35);
    } else {
        // A stone: each of its faces as the sun falls on it.
        let lit = max(ndl, 0.0);
        let fill = shade_fill();
        sun = (vec3<f32>(1.0) - fill) * min(lit / max(sunward.y, 0.2), 1.7) * shadow + fill * (0.55 + 0.45 * n.y) * sky_in_shadow(lit, shadow);
        paint *= mix(0.84, 1.16, in.tone.x) * mix(0.5, 1.0, smoothstep(0.25, 0.6, up));
    }
    let lit = paint * (sun * frame.daylight.rgb * (frame.sun_dir.w * in.light.w) + in.light.rgb);
    var out: GrownOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.color = apply_fog(lit, world);
    return out;
}

@fragment
fn fs_undergrowth(in: GrownOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color, 1.0);
}
