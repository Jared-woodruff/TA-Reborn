// A city's buildings (city.rs), after foliage.wgsl in one module: they come, hand over to their paintings
// and are lit as its rocks are. Their surfaces are their own: six pictures without colour, laid on by
// texture coordinates (tools/features/city_textures.py). Of a wall: red how light it is there (half: as
// its colour), green and blue its slope along u and v (half: level), alpha how stained. Of the panes: red
// how light, green how much of it is glass, blue how much of the lamp behind it shows, alpha 0 where there
// is nothing left of them.

const CITY_PLATING: u32 = 2u;
const CITY_RUBBLE: u32 = 3u;
const CITY_STEEL: u32 = 4u;
const CITY_PANES: u32 = 5u;

// How steep a relief is at either end of what its picture holds.
const CITY_SLOPE: f32 = 1.6;
// Bare steel's colour, the glass's, and the lamplight of its windows (linear).
const CITY_STEEL_COLOUR: vec3<f32> = vec3<f32>(0.0612, 0.0666, 0.0648);
const CITY_GLASS: vec3<f32> = vec3<f32>(0.02, 0.032, 0.036);
const CITY_LAMP: vec3<f32> = vec3<f32>(1.6, 1.05, 0.48);

// What each surface is stained with (linear): soot and damp on stone, rust on steel and plating.
fn city_stain(layer: u32) -> vec3<f32> {
    switch layer {
        case 2u: { return vec3<f32>(0.0545, 0.0252, 0.0137); }
        case 3u: { return vec3<f32>(0.0482, 0.0356, 0.0232); }
        case 4u: { return vec3<f32>(0.0887, 0.0273, 0.0116); }
        default: { return vec3<f32>(0.0396, 0.0313, 0.0212); }
    }
}

@vertex
fn vs_city(in: VIn) -> VOut {
    let it = planted(in.i_slot);
    let p = place(in, it);
    var out: VOut;
    out.clip = frame.view_proj * vec4<f32>(p.world, 1.0);
    out.world = p.world;
    out.normal = p.normal;
    out.uv = in.uv;
    out.layer = in.layer;
    out.ao = in.color.r;
    // Its stone's colour comes as the bark's would, its paint's as the leaves'. What lies broken is a
    // little darker than the face it broke from, and a window's frame a good deal.
    var colour = it.bark.rgb;
    switch in.layer {
        case 2u: { colour = it.leaf.rgb; }
        case 3u: { colour *= 0.83; }
        case 4u: { colour = CITY_STEEL_COLOUR; }
        case 5u: { colour *= 0.45; }
        default: {}
    }
    out.tint = vec4<f32>(world_graded(colour), it.leaf.a);
    out.light = world_graded(painted_ground(it.pos));
    out.glow = it.bark.a;
    out.fade = in.i_fade;
    out.lod_range = in.i_lod_range;
    out.foot = it.pos.y;
    out.gloss = in.color.b;
    out.emit = in.color.a;
    out.aux = 0.0;
    return out;
}

@fragment
fn fs_city(in: VOut) -> Covered {
    let duv = vec4<f32>(dpdx(in.uv), dpdy(in.uv));
    let dw = array<vec3<f32>, 2>(dpdx(in.world), dpdy(in.world));
    let mask = detail_mask(in, near_fade(in.world));
    if (mask == 0u) {
        discard;
    }
    return Covered(vec4<f32>(city_colour(in, duv, dw), 1.0), mask);
}

@fragment
fn fs_city_reflection(in: VOut) -> @location(0) vec4<f32> {
    let duv = vec4<f32>(dpdx(in.uv), dpdy(in.uv));
    let dw = array<vec3<f32>, 2>(dpdx(in.world), dpdy(in.world));
    if (!seen_in_water(in.world) || shadow_faded_out(in)) {
        discard;
    }
    return vec4<f32>(city_colour(in, duv, dw), 1.0);
}

// The way a texture coordinate rises over a face of normal `n`, in the world: from how the world (`dw`)
// and that coordinate (`d`) change from one pixel to the next.
fn city_way(n: vec3<f32>, dw: array<vec3<f32>, 2>, d: vec2<f32>) -> vec3<f32> {
    let across = cross(dw[1], n);
    let g = across * d.x + cross(n, dw[0]) * d.y;
    return g * (sign(dot(dw[0], across)) / max(length(g), 1e-20));
}

fn city_colour(in: VOut, duv: vec4<f32>, dw: array<vec3<f32>, 2>) -> vec3<f32> {
    let face = normalize(in.normal);
    let t = textureSampleGrad(layers, layer_sampler, in.uv, in.layer, duv.xy, duv.zw);
    var lit = in;
    // (Its walls are lit from below by the street they stand in, or by a park's grass, of whose green they
    // take half.)
    let ground = mix(vec3<f32>(dot(in.light, vec3<f32>(0.2126, 0.7152, 0.0722))), in.light, 0.5);
    let street = ground * (frame.sun_color.rgb * frame.sun_dir.w * max(frame.sun_dir.y, 0.0) + frame.ambient.rgb);
    // No two walls of a street as clean as each other: patches as broad as a few floors.
    let patch_ = fire_noise(in.world * vec3<f32>(0.021, 0.013, 0.021));
    if (in.layer == CITY_PANES) {
        // (Blown out: the dark of the room behind.)
        let there = 0.06 + 0.94 * t.a;
        lit.gloss = in.gloss * t.g * t.a;
        let albedo = mix(in.tint.rgb, CITY_GLASS, t.g) * (2.0 * t.r * there);
        return shade_over(lit, charred(albedo, in.tint.a), face, false, CITY_LAMP * (in.emit * t.b * t.a * frame.night.a), street);
    }
    let slope = (t.gb - vec2<f32>(0.5)) * (2.0 * CITY_SLOPE);
    let n = normalize(face - city_way(face, dw, duv.xz) * slope.x - city_way(face, dw, duv.yw) * slope.y);
    let stained = saturate(t.a * (0.55 + 0.9 * patch_));
    var albedo = mix(in.tint.rgb * (0.88 + 0.24 * patch_), city_stain(in.layer), stained);
    // The ground's own dust: on what lies broken, and up the foot of every wall.
    let over = above_ground(in.world);
    let foot = 1.0 - smoothstep(0.0, 9.0 + 14.0 * patch_, over);
    let lies = smoothstep(0.5, 0.95, face.y) * (1.0 - smoothstep(10.0, 40.0, over));
    let dust = saturate(0.45 * foot + 0.3 * lies + select(0.0, 0.18, in.layer == CITY_RUBBLE));
    albedo = mix(albedo, in.light, dust) * (2.0 * t.r);
    return shade_over(lit, charred(albedo, in.tint.a), n, false, vec3<f32>(0.0), street);
}
