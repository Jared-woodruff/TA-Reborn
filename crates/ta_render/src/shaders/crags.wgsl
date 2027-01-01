// The crags set into a map's hills (crags.rs), joined to the ground's own shader (`ROCKWORK` in terrain.wgsl): a crag's
// colours are those of the hill behind it, so each of its places is told where on the hill that is.

struct Crags {
    // The eye, and the world units a pixel spans one unit from it.
    eye: vec4<f32>,
    // How far they have come out of their hills (x, 0 to 1); how high one is on the screen (pixels) as it begins to (y)
    // and when it is out (z).
    comes: vec4<f32>,
};

struct Crag {
    at: vec3<f32>,
    yaw: f32,
    scale: vec3<f32>,
    // How much the hill rises for a unit across.
    steep: f32,
    // The hill's foot and its brink, along the way it falls here: where, and how high.
    foot: vec2<f32>,
    brink: vec2<f32>,
    low: f32,
    high: f32,
    // How much its tops rise for a unit back into the hill, and how tall it is in all.
    lean: f32,
    tall: f32,
};

// How far before its middle a model's front stands; how much of its height one that is still in its hill stands lower, and
// how far back it is (`FRONT`, `SINKS` and `RETIRES` in crags.rs).
const CRAG_FRONT: f32 = 9.0;
const CRAG_SINKS: f32 = 0.35;
const CRAG_RETIRES: f32 = 26.0;

@group(3) @binding(0) var<uniform> crags: Crags;
@group(3) @binding(1) var<storage, read> crag_list: array<Crag>;

struct CragIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    // x: how open it lies.
    @location(2) look: vec4<f32>,
    @location(3) slot: u32,
};

// Where a crag's point stands. (`CragsSeen` in crags.rs tells the game the same: what climbs there goes with it.)
fn crag_point(c: Crag, pos: vec3<f32>) -> vec3<f32> {
    let s = sin(c.yaw);
    let k = cos(c.yaw);
    let q = pos * c.scale + vec3<f32>(0.0, c.lean * max((CRAG_FRONT - pos.z) * c.scale.z, 0.0), 0.0);
    let pixels = c.tall / max(crags.eye.w * distance(crags.eye.xyz, c.at), 1e-4);
    let back = 1.0 - crags.comes.x * smoothstep(crags.comes.y, crags.comes.z, pixels);
    return c.at + vec3<f32>(q.x * k + q.z * s, q.y - back * CRAG_SINKS * c.tall, q.z * k - q.x * s) - vec3<f32>(s, 0.0, k) * (back * CRAG_RETIRES * c.scale.z);
}

@vertex
fn vs_crag(in: CragIn) -> VsOut {
    let c = crag_list[in.slot];
    let s = sin(c.yaw);
    let k = cos(c.yaw);
    let p = crag_point(c, in.pos);
    // The place of the hill at its height, straight behind it: between the hill's foot and its brink, where that is steep.
    let level = clamp(p.y, mix(c.low, c.high, 0.14), mix(c.low, c.high, 0.86));
    let axis = mix(c.foot, c.brink, (level - c.low) / max(c.high - c.low, 1.0));
    let side = vec2<f32>(k, -s);
    let straight = axis + side * dot(p.xz - axis, side);
    let hill = straight + vec2<f32>(s, k) * clamp((smooth_height(straight) - level) / max(c.steep, 0.3), -14.0, 14.0);
    let shape = in.normal.xyz / max(c.scale, vec3<f32>(0.05));
    let own = shape + vec3<f32>(0.0, 0.0, select(0.0, c.lean * shape.y, in.pos.z < CRAG_FRONT));
    let gs = smooth_gradient(hill);
    var out: VsOut;
    out.clip = frame.view_proj * vec4<f32>(p, 1.0);
    // (For its colours it is that place; the light falls on it where it stands: `life_a`, and as it is shaped: `life_b`.)
    out.world = vec3<f32>(hill.x, p.y, hill.y);
    out.art_px = vec2<f32>(hill.x, hill.y - level * 0.5);
    out.normal = normalize(vec3<f32>(-gs.x, 1.0, -gs.y));
    out.beyond = 0.0;
    // (Dark where it goes into the ground.)
    let over = p.y - smooth_height(p.xz);
    out.life_a = vec4<f32>(p, in.look.x * mix(0.55, 1.0, smoothstep(-1.0, 7.0, over)));
    out.life_b = vec4<f32>(normalize(vec3<f32>(own.x * k + own.z * s, own.y, own.z * k - own.x * s)), c.yaw);
    return out;
}

// Its depth alone, before the ground is drawn: see `Crags::draw_depth`.
@vertex
fn vs_crag_depth(in: CragIn) -> @builtin(position) vec4<f32> {
    return frame.view_proj * vec4<f32>(crag_point(crag_list[in.slot], in.pos), 1.0);
}

@fragment
fn fs_crag_depth() {
}

@vertex
fn vs_crag_shadow(in: CragIn) -> @builtin(position) vec4<f32> {
    return frame.shadow_view_proj * vec4<f32>(crag_point(crag_list[in.slot], in.pos), 1.0);
}
