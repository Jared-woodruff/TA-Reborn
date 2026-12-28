// The tube's picture made smaller, from the battle's frame to it and from each of its copies to the next
// (tube.rs): every pixel the mean of what it covers.

struct Way {
    // The part taken: its corner and its size.
    at: vec2<f32>,
    size: vec2<f32>,
    // How far apart the samples of a pixel are.
    tap: vec2<f32>,
    pad: vec2<f32>,
};
@group(0) @binding(0) var above: texture_2d<f32>;
@group(0) @binding(1) var above_sampler: sampler;
@group(0) @binding(2) var<uniform> way: Way;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) k: u32) -> VOut {
    let at = vec2<f32>(f32((k << 1u) & 2u), f32(k & 2u));
    var out: VOut;
    out.clip = vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
    out.uv = at;
    return out;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let uv = way.at + in.uv * way.size;
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        let off = vec2<f32>(f32(k & 1u), f32(k >> 1u)) - 0.5;
        sum += textureSampleLevel(above, above_sampler, uv + off * way.tap, 0.0).rgb;
    }
    return vec4<f32>(sum * 0.25, 1.0);
}
