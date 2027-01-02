// GAF sprites: feature billboards, ground decals (metal patches, painted shadows, scorch
// marks) and additive effect sprites (explosions).
//
// One sprite pixel is one world unit. Billboards face the camera using the frame's billboard
// basis, which for the classic projection is chosen so a billboard reproduces TA's 2D sprite
// exactly; decals lie flat on the ground at the anchor height (again exact in classic view;
// under the perspective camera they are laid on the ground's own triangles, see `vs_laid`).
// Prepended: ground_mesh.wgsl.

struct SpriteFrame {
    // xy = uv min, zw = uv max
    uv: vec4<f32>,
    // xy = size in pixels, zw = origin (anchor pixel)
    geom: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> frames: array<SpriteFrame>;
@group(1) @binding(1) var atlas: texture_2d<f32>;
@group(1) @binding(2) var atlas_sampler: sampler;
// This frame's sprites, for those laid on the ground, and the ground they lie on (see `vs_laid`).
@group(1) @binding(3) var<storage, read> sprites: array<Sprite>;
@group(1) @binding(4) var heightmap: texture_2d<f32>;

// As `SpriteInstance` in sprites.rs, and `VIn` below.
struct Sprite {
    pos: vec3<f32>,
    frame_index: u32,
    params: vec4<f32>,
    tint: vec4<f32>,
};

fn heightmap_cells() -> vec2<i32> {
    return vec2<i32>(textureDimensions(heightmap));
}

struct VIn {
    @builtin(vertex_index) vi: u32,
    @location(0) pos: vec3<f32>,
    @location(1) frame_index: u32,
    // x = alpha, y = scale, z = brightness (HDR multiplier for effects), w = rotation
    @location(2) params: vec4<f32>,
    // rgb tint; a = for additive effects, how much of their light is only light (1: plain light,
    // less: the sprite hides some of what lies behind it; see `additive_color`)
    @location(3) tint: vec4<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) params: vec4<f32>,
    @location(3) tint: vec4<f32>,
    // Height of the sprite's anchor (a billboard's foot on the ground).
    @location(4) @interpolate(flat) anchor_y: f32,
    // The sprite's size (world units: how far an effect fades out over the ground), and its
    // frame's corners in the atlas (uv: min xy, max zw; a magnified effect keeps to them).
    @location(5) @interpolate(flat) extent: f32,
    @location(6) @interpolate(flat) rect: vec4<f32>,
    // A billboard's anchor.
    @location(7) @interpolate(flat) foot: vec3<f32>,
};

fn corner(vi: u32) -> vec2<f32> {
    // Two triangles: (0,0) (1,0) (1,1) / (0,0) (1,1) (0,1)
    let c = array<vec2<f32>, 6>(vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
    return c[vi % 6u];
}

@vertex
fn vs_billboard(in: VIn, @builtin(instance_index) place: u32) -> VOut {
    return standing_vertex(in, place);
}

@vertex
fn vs_effect(in: VIn) -> VOut {
    return billboard_vertex(in, false);
}

// The features kept on the graphics card from frame to frame (kept.rs) hand over from their
// paintings to the 3D models standing in for them as the camera comes close: how each does
// (`HandOver` in kept.rs) and what it goes by (`Sight` in sprites.rs). The frame's own sprites come
// with it worked out, and `sight.kept` is 0 for them.
struct HandOver {
    // The model's middle and its greater size (0: there is no model, the painting stays).
    middle: vec3<f32>,
    size: f32,
    // Its own point of the camera's way down and of its size on the screen (pixels).
    at: f32,
    size_at: f32,
    // What stands there (`Stands` in kept.rs): 0 a tree or a rock, 1 a plant on the ground, 2 a building.
    stands: f32,
    // Pictures shown in turn: how many (the low 16 bits) and which comes first (the high ones).
    frames: u32,
};

struct Sight {
    // Where the eye is (the reflection's frame has its mirror image), and how many pixels a world
    // unit is one unit away from it.
    eye: vec3<f32>,
    scale: f32,
    // How close the camera is to show the models at all, and the plants on the ground among them (and
    // last, the buildings).
    close: f32,
    close_low: f32,
    // The game's clock, in tenths of a second.
    tenths: u32,
    // Whose pictures they are: the frame's own (0), the kept features' (1), the marks on the ground (2).
    kept: u32,
    // The game's clock, in seconds.
    now: f32,
    close_built: f32,
};

@group(1) @binding(5) var<uniform> sight: Sight;
@group(1) @binding(6) var<storage, read> overs: array<HandOver>;

// As `HANDOVER_SPAN` in kept.rs.
const HANDOVER_SPAN: f32 = 0.06;

// How much of a feature its model has taken over (0 to 1, in 256ths): `HandOver::shown` in kept.rs,
// by which the model is drawn.
fn handed_over(o: HandOver) -> f32 {
    if (o.size <= 0.0) {
        return 0.0;
    }
    let pixels = o.size * sight.scale / max(distance(o.middle, sight.eye), 1.0);
    let close = select(select(sight.close, sight.close_low, o.stands > 0.5), sight.close_built, o.stands > 1.5);
    let t = smoothstep(o.at - HANDOVER_SPAN * 0.5, o.at + HANDOVER_SPAN * 0.5, close) * smoothstep(o.size_at - 1.0, o.size_at + 1.0, pixels);
    return round(t * 256.0) / 256.0;
}

// What is left of a mark on the ground as it fades (marks.rs, `Marks::left`): when it was made, how long
// it lasts and how it fades are in the place of a hand-over's middle.
fn faded(mark: HandOver) -> f32 {
    return pow(clamp(1.0 - (sight.now - mark.middle.x) / mark.middle.y, 0.0, 1.0), mark.middle.z);
}

// What is left of the picture at `place` in its buffer: what its model leaves of a feature's, what time
// leaves of a mark (all of the frame's own: what is left of theirs is in their alpha).
fn left_of(place: u32) -> f32 {
    if (sight.kept == 0u) {
        return 1.0;
    }
    if (sight.kept == 2u) {
        return faded(overs[place]);
    }
    return 1.0 - handed_over(overs[place]);
}

// Nothing of a picture: all its corners in one place, out of the view.
fn nowhere() -> VOut {
    var out: VOut;
    out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    return out;
}

// A standing picture, at `place` in its buffer: as much of it as its model leaves (nothing is drawn
// of one all taken over), and of a kept one's pictures the one it shows now.
fn standing_vertex(in: VIn, place: u32) -> VOut {
    var s = in;
    s.params.z *= left_of(place);
    if (s.params.z <= 0.0) {
        return nowhere();
    }
    if (sight.kept != 0u) {
        let frames = overs[place].frames;
        let count = frames & 0xffffu;
        if (count > 1u) {
            s.frame_index += (sight.tenths + (frames >> 16u)) % count;
        }
    }
    return billboard_vertex(s, true);
}

fn billboard_vertex(in: VIn, standing: bool) -> VOut {
    let f = frames[in.frame_index];
    let c = corner(in.vi);
    let px = (c * f.geom.xy - f.geom.zw) * in.params.y; // pixels relative to the anchor
    let rot = in.params.w;
    let cr = cos(rot);
    let sr = sin(rot);
    let p = vec2<f32>(px.x * cr - px.y * sr, px.x * sr + px.y * cr);
    // Screen-down pixels move against the billboard up vector.
    var world = in.pos + frame.billboard_right.xyz * p.x - frame.billboard_up.xyz * p.y;
    let sway = (1.0 - in.tint.a) * frame.wind.z;
    if (standing && sway > 0.0) {
        world += wind_bend(in.pos, max(f.geom.w * in.params.y, 1.0), -p.y) * sway;
    }
    var out: VOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    // Flatten the sprite to its anchor's depth (nudged towards the camera): TA's sprites are
    // painted images, so parts drawn below the anchor must not sink into the ground, while
    // terrain and units in front of the anchor still occlude correctly.
    // Sprites extending far below their anchor (rocks) are ground seen further towards the
    // camera, so take depth from that front-most ground point.
    let below = max(f.geom.y - f.geom.w, 0.0) * in.params.y;
    let ground_down = normalize(vec3<f32>(-frame.billboard_up.x, 0.0, -frame.billboard_up.z) + vec3<f32>(0.0, 0.0, 1e-5));
    let base = in.pos + ground_down * below;
    let to_cam = normalize(frame.camera_pos.xyz - base);
    // What is painted above the anchor stands up off the ground: as near the eye as an upright
    // tree's crown as high as the card shows it would be (nearer by the eye's elevation), so the
    // ground rising behind a tree's foot (a slope facing the eye, a cliff it stands under) does
    // not cut its crown off along a line. (The card's height in the world for its height on it,
    // over the upright's: the card's up and the eye's way as the world's up shares in them.)
    let up = frame.billboard_up.xyz;
    let lift = clamp(to_cam.y / max(normalize(up).y, 0.25), 0.0, 4.0);
    let rise = max(-p.y, 0.0) * length(up) * lift;
    let order = select(0.0, standing_order(in.pos), standing);
    let anchor = frame.view_proj * vec4<f32>(base + to_cam * (6.0 + rise + order), 1.0);
    out.clip.z = anchor.z / anchor.w * out.clip.w;
    out.uv = mix(f.uv.xy, f.uv.zw, c);
    out.world = world;
    out.params = in.params;
    out.tint = in.tint;
    out.anchor_y = in.pos.y;
    out.extent = max(f.geom.x, f.geom.y) * in.params.y;
    out.rect = f.uv;
    out.foot = in.pos;
    return out;
}

// Rock under the classic camera (`SpriteInstance::rock`): TA painted what lies on the ground round a
// spire (its plate, its rubble) and what stands of it in one picture. Flattened to one depth, the
// whole of it was drawn over a unit beside it or in front of it, there on the painted plate. So each
// pixel takes a depth of its own (`fs_rock`).
@vertex
fn vs_rock(in: VIn, @builtin(instance_index) place: u32) -> VOut {
    return standing_vertex(in, place);
}

struct RockOut {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) mask: u32,
    @builtin(frag_depth) depth: f32,
};

// What is painted below the anchor, or beside the footprint, lies on the ground: as deep as the ground
// there. The rest stands over the anchor, and hides what is behind it.
@fragment
fn fs_rock(in: VOut) -> RockOut {
    let covered = cutout(in);
    // (The classic view shows the point (x, y, z) at (x, z - y / 2), nearer the eye by 2 y + z.)
    let row = in.world.z - in.world.y * 0.5;
    let up = in.foot.z - in.foot.y * 0.5 - row;
    let size = floor(in.tint.a) - 2.0;
    let half = vec2<f32>(size % 64.0, floor(size / 64.0)) * 8.0;
    var y = in.foot.y;
    for (var i = 0; i < 4; i++) {
        y = ground_height(vec2<f32>(in.world.x, row + y * 0.5));
    }
    var near = 2.5 * y + row + ROCK_LIFT;
    if (up > 0.0 && (abs(in.world.x - in.foot.x) <= half.x || up > half.y)) {
        near = max(near, 2.0 * in.foot.y + in.foot.z + 4.0 * up + standing_order(in.foot));
    }
    let clip = frame.view_proj * vec4<f32>(in.world.x, near * 0.5, 0.0, 1.0);
    return RockOut(covered.color, covered.mask, clip.z / clip.w);
}

// How far over the ground (2 y + z) painted rock lying on it is taken to be: over the ground's own
// triangles, under a unit's hull.
const ROCK_LIFT: f32 = 4.0;

// How much nearer the eye than its place says (world units) the card of what stands at `pos`
// (a tree, a rock) is taken. Trees side by side in a wood stand as far from the eye as each other,
// and painted alike their cards are as deep at every height: which was drawn over the other came
// down to the rounding of the two, and while the camera eased to rest after a move, it changed
// from frame to frame (bunches of trees trading places for seconds). Each card is taken nearer by
// its cell's place in a 4 x 4 pattern of the map's cells (no two neighbours alike), steps far
// over that rounding (hundredths of a unit) and well under what lies between rows.
fn standing_order(pos: vec3<f32>) -> f32 {
    let cell = vec2<i32>(floor(pos.xz / 16.0));
    return f32((cell.x & 3) + 4 * (cell.y & 3)) * STANDING_ORDER_STEP;
}

const STANDING_ORDER_STEP: f32 = 0.25;

// A decal in the classic camera: TA's, flat at its anchor's height. (Under the perspective camera
// it is laid on the ground: `vs_laid`.)
@vertex
fn vs_decal(in: VIn, @builtin(instance_index) place: u32) -> VOut {
    let alpha = in.params.x * left_of(place);
    if (alpha <= 0.0) {
        return nowhere();
    }
    let f = frames[in.frame_index];
    let c = corner(in.vi);
    let px = (c * f.geom.xy - f.geom.zw) * in.params.y;
    // Rotation about the vertical: texture v runs along (-sin r, cos r) on the ground.
    let rot = in.params.w;
    let cr = cos(rot);
    let sr = sin(rot);
    let world = in.pos + vec3<f32>(px.x * cr - px.y * sr, 0.0, px.x * sr + px.y * cr);
    var out: VOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    // (Flat at its anchor's height, where the ground under it rises above that, a painted
    // shadow beside a lava spire on a bump, it was cut off along the heightmap's cells, a
    // ruler-straight edge and corner: its depth is taken nearer the eye, so it lies over the
    // ground as TA drew it.)
    let near = frame.view_proj * vec4<f32>(world + normalize(frame.camera_pos.xyz - world) * CLASSIC_DECAL_LIFT, 1.0);
    out.clip.z = near.z / near.w * out.clip.w;
    out.uv = mix(f.uv.xy, f.uv.zw, c);
    out.world = world;
    out.params = vec4<f32>(alpha, in.params.yzw);
    out.tint = in.tint;
    out.anchor_y = in.pos.y;
    out.extent = max(f.geom.x, f.geom.y) * in.params.y;
    out.rect = f.uv;
    return out;
}

// How far nearer the eye than where it lies a decal's depth is taken in the classic camera (see
// `vs_decal`): more than the ground's bumps under one rise.
const CLASSIC_DECAL_LIFT: f32 = 24.0;

// What lies flat on the ground under the perspective camera: the decals (scorch and tread marks,
// painted shadows, plants pressed flat) and the features TA painted lying (cars, pipes, barriers,
// ruins; see `painted_lying` in sprites.rs), whose paintings, made from its camera high above, are
// laid where TA showed them, north up. Each is drawn on the ground's own triangles, a cell of it at
// a time (`cells_under` in sprites.rs tells which): the picture is found for the ground, not the
// ground for the picture's corners, so that no part of it cuts into a slope or hangs over one. What
// of a cell lies beyond the picture's edge is left out by `within`.
@vertex
fn vs_laid(@builtin(vertex_index) vi: u32, @location(0) sprite: u32, @location(1) packed_cell: u32) -> VOut {
    let s = sprites[sprite];
    let alpha = s.params.x * left_of(sprite);
    if (alpha <= 0.0) {
        return nowhere();
    }
    let f = frames[s.frame_index];
    let at = mesh_corner(vec2<i32>(vec2<u32>(packed_cell & 0xffffu, packed_cell >> 16u)), vi);
    var world = vec3<f32>(f32(at.x) * 16.0, height_at(at), f32(at.y) * 16.0);
    // As far off the ground as its anchor is, a finger's breadth; what floats on the sea stays there.
    let over = s.pos.y - mesh_height(s.pos.xz);
    if (over > 2.0 && abs(s.pos.y - frame.world.y) < 1.0) {
        world.y = s.pos.y;
    } else {
        world.y += clamp(over, 0.1, 0.4);
    }
    // Where on the picture it is: `vs_decal`'s turn undone.
    let d = world.xz - s.pos.xz;
    let cr = cos(s.params.w);
    let sr = sin(s.params.w);
    let px = vec2<f32>(d.x * cr + d.y * sr, d.y * cr - d.x * sr) / s.params.y + f.geom.zw;
    var out: VOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.uv = mix(f.uv.xy, f.uv.zw, px / f.geom.xy);
    out.world = world;
    out.params = vec4<f32>(alpha, s.params.yzw);
    out.tint = s.tint;
    out.anchor_y = s.pos.y;
    out.extent = max(f.geom.x, f.geom.y) * s.params.y;
    out.rect = f.uv;
    return out;
}

// How much of the pixel at `uv` lies within its picture (`rect`), for one laid on the ground: a
// ramp a pixel wide along its edge. (`wide`: how much uv the pixel spans.)
fn within(uv: vec2<f32>, wide: vec2<f32>, rect: vec4<f32>) -> f32 {
    let edge = min(uv - rect.xy, rect.zw - uv) / max(wide, vec2<f32>(1e-9)) + 0.5;
    return clamp(min(edge.x, edge.y), 0.0, 1.0);
}

// Shrunk sprites (several of their texels to a pixel: the map editor's overview, the far zoom).
// The atlas has no mips, so one tap a pixel would show every few texels and drop the rest: thin
// lines broke into dots and specks, crawling as the view moved. Instead `n` bilinear taps
// across the pixel's footprint in the frame (`dx`, `dy`: the uv a pixel spans, so the ground's
// slant is followed), averaged, their alpha weighting the colour (the transparent texels round
// a painting carry no dark fringe in) and kept to the frame's `rect` (a neighbour's texels
// never bleed in: off the frame is transparent). Up to `FOOTPRINT_TAPS` a side; at 1:1 (TA's
// classic camera) a single tap, as before.
const FOOTPRINT_TAPS: f32 = 4.0;

fn footprint_taps(dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(atlas, 0));
    return clamp(ceil(vec2<f32>(length(dx * size), length(dy * size)) - 0.25), vec2<f32>(1.0), vec2<f32>(FOOTPRINT_TAPS));
}

fn footprint(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, rect: vec4<f32>, n: vec2<f32>) -> vec4<f32> {
    let half = 0.5 / vec2<f32>(textureDimensions(atlas, 0));
    var rgb = vec3<f32>(0.0);
    var a = 0.0;
    for (var j = 0; j < i32(n.y); j++) {
        for (var i = 0; i < i32(n.x); i++) {
            let o = (vec2<f32>(f32(i), f32(j)) + 0.5) / n - 0.5;
            let p = uv + dx * o.x + dy * o.y;
            if (all(p >= rect.xy) && all(p <= rect.zw)) {
                let s = textureSampleLevel(atlas, atlas_sampler, clamp(p, rect.xy + half, rect.zw - half), 0.0);
                rgb += s.rgb * s.a;
                a += s.a;
            }
        }
    }
    return vec4<f32>(rgb / max(a, 1e-4), a / (n.x * n.y));
}

// A magnified sprite's colour at `uv` (fewer than one of its texels to a pixel: a tree or rock
// next to a unit's own eyes): TA's dithered painting, enlarged, would show its pixels as blots.
// A cubic through the four by four texels round the sample instead, a sharp one (Catmull-Rom,
// held to the middle texels' range against ringing) mixed with a smoothing one (B-spline), as
// the ground's HD surfaces do.
fn hd_sprite(uv: vec2<f32>, rect: vec4<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(atlas, 0));
    let p = uv * size - 0.5;
    let base = vec2<i32>(floor(p));
    let f = p - floor(p);
    let c2 = f * f;
    let c3 = c2 * f;
    let cx = vec4<f32>(-c3.x + 2.0 * c2.x - f.x, 3.0 * c3.x - 5.0 * c2.x + 2.0, -3.0 * c3.x + 4.0 * c2.x + f.x, c3.x - c2.x) * 0.5;
    let cy = vec4<f32>(-c3.y + 2.0 * c2.y - f.y, 3.0 * c3.y - 5.0 * c2.y + 2.0, -3.0 * c3.y + 4.0 * c2.y + f.y, c3.y - c2.y) * 0.5;
    let u = 1.0 - f;
    let bx = vec4<f32>(u.x * u.x * u.x, 3.0 * c3.x - 6.0 * c2.x + 4.0, -3.0 * c3.x + 3.0 * c2.x + 3.0 * f.x + 1.0, c3.x) / 6.0;
    let by = vec4<f32>(u.y * u.y * u.y, 3.0 * c3.y - 6.0 * c2.y + 4.0, -3.0 * c3.y + 3.0 * c2.y + 3.0 * f.y + 1.0, c3.y) / 6.0;
    // A cubic reads two texels either side, but atlas padding is only one texel. Clamp to
    // this painting's texels so a neighbouring frame cannot colour its magnified outline.
    let lo_texel = vec2<i32>(floor(rect.xy * size + 0.5));
    let hi_texel = vec2<i32>(floor(rect.zw * size + 0.5)) - 1;
    var sharp = vec3<f32>(0.0);
    var soft = vec3<f32>(0.0);
    var lo = vec3<f32>(1e9);
    var hi = vec3<f32>(-1e9);
    var around = vec3<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let q = clamp(base + vec2<i32>(x - 1, y - 1), lo_texel, hi_texel);
            let t = textureLoad(atlas, q, 0).rgb;
            sharp += t * (cx[x] * cy[y]);
            soft += t * (bx[x] * by[y]);
            around += t;
            if (x == 1 || x == 2) && (y == 1 || y == 2) {
                lo = min(lo, t);
                hi = max(hi, t);
            }
        }
    }
    let c = mix(clamp(sharp, lo, hi), soft, 0.45);
    // TA's palette dither scatters single texels of other hues (blue, yellow and red flecks in a
    // grey) through the colours it mixes; enlarged, they would be blots of colour. Their light
    // stays, and their hue goes most of the way to that of the texels round them.
    let lum = vec3<f32>(0.2126, 0.7152, 0.0722);
    let mean = around / 16.0;
    let calm = max(vec3<f32>(dot(c, lum)) + mean - vec3<f32>(dot(mean, lum)), vec3<f32>(0.0));
    return mix(c, calm, 0.8);
}

// Opaque-ish billboards: alpha tested so they write depth and need no sorting. Their
// alpha is the distance to the outline (0.5 on it; see `SpriteAtlas::add_gaf_outlined`):
// each pixel's samples inside it are drawn (`outline_mask`), so multisampling smooths the edge.
@fragment
fn fs_cutout(in: VOut) -> Covered {
    return cutout(in);
}

fn cutout(in: VOut) -> Covered {
    var t = textureSample(atlas, atlas_sampler, in.uv);
    // Shrunk, the texels the pixel covers (see `footprint`).
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let taps = footprint_taps(dx, dy);
    if (taps.x * taps.y > 1.0) {
        t = footprint(in.uv, dx, dy, in.rect, taps);
    }
    let slope = vec2<f32>(dpdx(t.a), dpdy(t.a));
    // Magnified (see `hd_sprite`): how many of its texels a pixel spans.
    let texels = fwidth(in.uv * vec2<f32>(textureDimensions(atlas, 0)));
    let magnified = smoothstep(0.7, 0.3, max(texels.x, texels.y));
    // Right in front of the eye (a unit's own view among the trees), a painted sprite would
    // fill the picture: it fades away within a couple of dozen units of the eye (sample by
    // sample, smoothly where the picture is multisampled; else it goes at the last).
    var near = 1.0;
    if (frame.camera_pos.w > 0.5) {
        near = smoothstep(12.0, 46.0, distance(in.world, frame.camera_pos.xyz));
    }
    // Handing over to the 3D tree or rock standing in for it (`SpriteInstance::shown`): the
    // samples the model has not taken (see `handover_mask`).
    let taken = 1.0 - in.params.z;
    var mask = ((1u << SCENE_SAMPLES) - 1u) & ~handover_mask(in.clip.xy, taken, SCENE_SAMPLES);
    if (SCENE_SAMPLES > 1u) {
        mask &= outline_mask(t.a - 0.5, slope);
        if (near < 1.0) {
            mask &= handover_mask(in.clip.xy, mix(taken, 1.0, near), SCENE_SAMPLES);
        }
    } else if (near <= 0.0 || t.a - 0.5 <= -0.5 * max(abs(slope.x) + abs(slope.y), 0.0001)) {
        // (With one sample, every pixel the outline touches.)
        mask = 0u;
    }
    if (mask == 0u) {
        discard;
    }
    if (magnified > 0.0) {
        t = vec4<f32>(mix(t.rgb, hd_sprite(in.uv, in.rect), magnified), t.a);
    }
    return Covered(cutout_color(in, t), mask);
}

// A billboard's lit colour for its atlas texel `t`.
fn cutout_color(in: VOut, t: vec4<f32>) -> vec4<f32> {
    // Sprites carry TA's painted lighting; apply dynamic shadowing lightly for integration,
    // and let nearby point lights (fires, explosions) light them up.
    var shadow = shadow_factor(in.world, vec3<f32>(0.0, 1.0, 0.0));
    if (frame.clouds.x > 0.0) {
        shadow *= cloud_light(in.world);
    }
    var light = mix(shadow_fill() * 1.3, vec3<f32>(1.0), shadow) * frame.sun_dir.w * frame.daylight.rgb + frame.night.rgb + point_lighting_omni(in.world) * 0.8 + lava_light(in.world) * 0.6;
    // The foot of a tree or rock darkens where it meets the ground (perspective camera).
    if (frame.ao.z > 0.0) {
        light *= near_ground_occlusion(in.world, in.world.y - in.anchor_y, 10.0);
    }
    // (In the world's colour grade, as the ground and its 3D stand-in, see `world_graded`;
    // darker when wet from the rain.)
    var albedo = world_graded(t.rgb * in.tint.rgb) * (1.0 - 0.15 * frame.rain.x);
    // By moonlight colours fade, as on the ground (see daylight.rs).
    if (frame.night.a > 0.0) {
        albedo = mix(albedo, vec3<f32>(dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.5 * frame.night.a);
    }
    let lit = albedo * light;
    return vec4<f32>(apply_fog(lit, in.world), 1.0);
}

// Translucent decals (premultiplied alpha): painted shadows, scorch marks, metal patches.
@fragment
fn fs_decal(in: VOut) -> @location(0) vec4<f32> {
    // (Laid on the ground, its cells reach past the picture's edges.)
    var t = textureSample(atlas, atlas_sampler, clamp(in.uv, in.rect.xy, in.rect.zw));
    let edge = within(in.uv, fwidth(in.uv), in.rect);
    // Shrunk, the texels the pixel covers (see `footprint`).
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let taps = footprint_taps(dx, dy);
    let shrunk = taps.x * taps.y > 1.0;
    if (shrunk) {
        t = footprint(in.uv, dx, dy, in.rect, taps);
    }
    // Magnified, TA's paintings as the billboards' (see `hd_sprite`).
    let texels = fwidth(in.uv * vec2<f32>(textureDimensions(atlas, 0)));
    let magnified = smoothstep(0.7, 0.3, max(texels.x, texels.y));
    if (magnified > 0.0) {
        t = vec4<f32>(mix(t.rgb, hd_sprite(in.uv, in.rect), magnified), t.a);
    }
    // (The face of the ground under it, taken while every pixel runs alike.)
    let face = cross(dpdx(in.world), dpdy(in.world));
    var a = t.a * in.params.x;
    var c: vec3<f32>;
    if (frame.camera_pos.w > 0.5) {
        a *= edge;
        // Seen edge on (ground falling away beyond a crest), a painting of a texel to a world
        // unit is all stretched texels, a smear of its palette across the ground, whose own
        // detail holds up: it fades as the ground turns from the eye.
        a *= smoothstep(0.02, 0.12, abs(dot(normalize(face), view_dir(in.world))));
        if (a <= 0.004) {
            discard;
        }
        // (Perspective camera.) TA's palette dither in the painting (a metal patch's pastel
        // flecks): its light kept, its hue most of the way to the mean round it. (Shrunk, the
        // footprint has averaged it already.)
        let texel = 1.0 / vec2<f32>(textureDimensions(atlas, 0));
        var around = vec4<f32>(t.rgb * t.a, t.a);
        if (!shrunk) {
            around = vec4<f32>(0.0);
            for (var k = 0; k < 4; k++) {
                let o = vec2<f32>(select(-0.75, 0.75, (k & 1) == 1), select(-0.75, 0.75, k >= 2));
                let s = textureSampleLevel(atlas, atlas_sampler, in.uv + o * texel, 0.0);
                around += vec4<f32>(s.rgb * s.a, s.a);
            }
        }
        let lum = vec3<f32>(0.2126, 0.7152, 0.0722);
        let calm = around.rgb / max(around.a, 1e-4);
        var albedo = t.rgb * in.tint.rgb;
        albedo = mix(albedo, calm * in.tint.rgb * clamp(dot(t.rgb, lum) / max(dot(calm, lum), 1e-4), 0.4, 2.0), 0.7);
        // In the world's colour grade, as the ground it lies on (see `world_graded`).
        albedo = world_graded(albedo);
        // Lit as the ground it lies on: the units' and buildings' shadows (ray traced or the
        // shadow map), the relief's and the clouds', the sky's fill in the shade; darker under
        // and between the things standing on it; in the haze.
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let rt = rt_visibility(in.clip);
        var shadow = 1.0;
        if (rt.traced) {
            shadow = min(min(mix(1.0, rt.sun, frame.screen.w), rt_feature_shadow(in.world, up)), terrain_sunlight(in.world));
        } else {
            shadow = shadow_factor(in.world, up);
        }
        if (frame.clouds.x > 0.0) {
            shadow *= cloud_light(in.world);
        }
        let sun = mix(shadow_fill(), vec3<f32>(1.0), shadow) * frame.sun_dir.w * frame.daylight.rgb;
        let ao = contact_occlusion(in.world.xz) * rt.ao;
        c = fog_of_war(albedo * ((sun + frame.night.rgb) * ao + point_lighting(in.world, up) * rt.point), in.world);
    } else {
        c = fog_of_war(world_graded(t.rgb * in.tint.rgb) * (frame.sun_dir.w * frame.daylight.rgb + frame.night.rgb + point_lighting(in.world, vec3<f32>(0.0, 1.0, 0.0))), in.world);
    }
    // Into the distance haze as the ground under it (a dark mark would otherwise darken it).
    c = mix(c, fog_color_at(in.world), fog_factor(in.world));
    return vec4<f32>(c * a, a);
}

// A magnified effect's colour and coverage at `uv` (fewer than one of its texels to a pixel:
// TA's explosions seen up close, the classic camera zoomed in): a cubic B-spline through the
// 4 × 4 texels round the sample, premultiplied (the transparent ones round a painting carry no
// dark fringe in), kept to its own frame `rect` and the transparent texel round it. TA's
// dithering melts into smooth shading and its on/off outline into a soft edge, instead of
// bilinear blocks with stair-stepped edges.
fn hd_effect(uv: vec2<f32>, rect: vec4<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(atlas, 0));
    let p = uv * size - 0.5;
    let base = vec2<i32>(floor(p));
    let f = p - floor(p);
    let c2 = f * f;
    let c3 = c2 * f;
    let u = 1.0 - f;
    let bx = vec4<f32>(u.x * u.x * u.x, 3.0 * c3.x - 6.0 * c2.x + 4.0, -3.0 * c3.x + 3.0 * c2.x + 3.0 * f.x + 1.0, c3.x) / 6.0;
    let by = vec4<f32>(u.y * u.y * u.y, 3.0 * c3.y - 6.0 * c2.y + 4.0, -3.0 * c3.y + 3.0 * c2.y + 3.0 * f.y + 1.0, c3.y) / 6.0;
    let lo = vec2<i32>(floor(rect.xy * size + 0.5)) - 1;
    let hi = vec2<i32>(floor(rect.zw * size + 0.5));
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let t = textureLoad(atlas, clamp(base + vec2<i32>(x - 1, y - 1), lo, hi), 0);
            sum += vec4<f32>(t.rgb * t.a, t.a) * (bx[x] * by[y]);
        }
    }
    return vec4<f32>(sum.rgb / max(sum.a, 1e-4), sum.a);
}

// Features painted lying (see `vs_laid`): their outline smooth (its alpha is the distance to
// it, as a billboard's), their paint enlarged as a billboard's, and lit as the ground they lie
// on: the sun past the models' shadows, the relief's and the clouds', the sky's fill in the
// shade, the lamps and fires round them, and darker under and between what stands about.
@fragment
fn fs_lying(in: VOut) -> @location(0) vec4<f32> {
    var t = textureSample(atlas, atlas_sampler, clamp(in.uv, in.rect.xy, in.rect.zw));
    let edge = within(in.uv, fwidth(in.uv), in.rect);
    // Shrunk, the texels the pixel covers (see `footprint`).
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let taps = footprint_taps(dx, dy);
    if (taps.x * taps.y > 1.0) {
        t = footprint(in.uv, dx, dy, in.rect, taps);
    }
    let coverage = clamp((t.a - 0.5) / max(fwidth(t.a), 0.0001) + 0.5, 0.0, 1.0) * in.params.x * edge;
    if (coverage <= 0.0) {
        discard;
    }
    let texels = fwidth(in.uv * vec2<f32>(textureDimensions(atlas, 0)));
    let magnified = smoothstep(0.7, 0.3, max(texels.x, texels.y));
    if (magnified > 0.0) {
        t = vec4<f32>(mix(t.rgb, hd_sprite(in.uv, in.rect), magnified), t.a);
    }
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let rt = rt_visibility(in.clip);
    var shadow = 1.0;
    if (rt.traced) {
        shadow = min(min(mix(1.0, rt.sun, frame.screen.w), rt_feature_shadow(in.world, up)), terrain_sunlight(in.world));
    } else {
        shadow = shadow_factor(in.world, up);
    }
    if (frame.clouds.x > 0.0) {
        shadow *= cloud_light(in.world);
    }
    let sun = mix(shadow_fill(), vec3<f32>(1.0), shadow) * frame.sun_dir.w * frame.daylight.rgb;
    let point = point_lighting(in.world, up) * rt.point;
    let ao = contact_occlusion(in.world.xz) * rt.ao;
    // (In the world's colour grade, as the ground it lies on, see `world_graded`.)
    var albedo = world_graded(t.rgb * in.tint.rgb) * (1.0 - 0.15 * frame.rain.x);
    // By moonlight colours fade, as on the ground (see daylight.rs).
    if (frame.night.a > 0.0) {
        albedo = mix(albedo, vec3<f32>(dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.5 * frame.night.a);
    }
    let lit = albedo * ((sun + frame.night.rgb) * ao + point * (0.5 + 0.5 * ao));
    return vec4<f32>(apply_fog(lit, in.world) * coverage, coverage);
}

// Additive HDR effects (explosions, muzzle flashes).
@fragment
fn fs_additive(in: VOut) -> @location(0) vec4<f32> {
    var t = textureSample(atlas, atlas_sampler, in.uv);
    let slope = fwidth(in.uv);
    if (in.tint.a < 0.0) {
        return solid_color(in, within(in.uv, slope, in.rect));
    }
    let texels = slope * vec2<f32>(textureDimensions(atlas, 0));
    let magnified = smoothstep(0.7, 0.3, max(texels.x, texels.y));
    if (magnified > 0.0) {
        t = mix(t, hd_effect(in.uv, in.rect), magnified);
    }
    return additive_color(in, t);
}

// A square of one colour, no light (`SpriteInstance::solid`): it hides what lies behind it, its edges
// as fine as the screen shows them. (Out of sight it dims and loses its colour as light does.)
fn solid_color(in: VOut, edge: f32) -> vec4<f32> {
    let fog = fog_on_light(in.world);
    let a = in.params.x * fog.x * edge;
    return vec4<f32>(drained(in.tint.rgb, fog.y) * in.params.z * a, a);
}

fn additive_color(in: VOut, t: vec4<f32>) -> vec4<f32> {
    // (Out of sight, light dims and loses its colour as the GPU's particles' does.)
    let fog = fog_on_light(in.world);
    var a = t.a * in.params.x * fog.x;
    // Soft (perspective camera): a flash or glow at the ground fades out where its quad meets
    // it (over a quarter of its size), instead of ending along the straight line where the
    // ground in front passes over its flattened depth.
    if (frame.heat.y > 0.0) {
        a *= smoothstep(0.0, max(frame.heat.y, in.extent * 0.25), above_ground(in.world));
    }
    // Fireballs (perspective camera) hide part of what lies behind them, so over pale ground
    // they stay the colour of fire instead of adding up to white.
    var cover = 0.0;
    if (frame.camera_pos.w > 0.5) {
        cover = (1.0 - in.tint.a) * a;
    }
    return vec4<f32>(drained(t.rgb * in.tint.rgb, fog.y) * in.params.z * a, cover);
}

// Alpha-blended billboards (smoke, dust): premultiplied, lit by ambient + sun.
@fragment
fn fs_smoke(in: VOut) -> @location(0) vec4<f32> {
    return smoke_color(in, textureSample(atlas, atlas_sampler, in.uv));
}

fn smoke_color(in: VOut, t: vec4<f32>) -> vec4<f32> {
    var a = t.a * in.params.x;
    // Smoke glows with the fires and explosions around it.
    var sun = frame.sun_color.rgb * frame.sun_dir.w * 0.45;
    if (frame.clouds.x > 0.0) {
        sun *= cloud_light(in.world);
    }
    let light = frame.ambient.rgb * 0.8 + sun + point_lighting_omni(in.world) * 0.6 + lava_light(in.world) * 0.6;
    // Soft particles (perspective camera): smoke thins out as it meets the ground instead of
    // being cut off where the ground passes in front of it.
    if (frame.heat.y > 0.0) {
        a *= smoothstep(0.0, frame.heat.y, above_ground(in.world));
    }
    let c = t.rgb * in.tint.rgb * light * in.params.z;
    return vec4<f32>(apply_fog(c, in.world) * a, a);
}

// ---- Mirrored in the water (the reflection pass, see reflection.rs) ------------------------
// The billboards, effects and smoke above the water, where the water can show them. The frame's
// billboard basis is turned over for this pass, so sprites hang upside down from their mirrored
// anchor.

@fragment
fn fs_cutout_reflection(in: VOut) -> @location(0) vec4<f32> {
    let t = textureSample(atlas, atlas_sampler, in.uv);
    // Handing over to its 3D model (`SpriteInstance::shown`; see `handover_dither`).
    if (t.a < 0.5 || !seen_in_water(in.world) || handover_dither(in.clip.xy) < 1.0 - in.params.z) {
        discard;
    }
    return cutout_color(in, t);
}

@fragment
fn fs_additive_reflection(in: VOut) -> @location(0) vec4<f32> {
    let t = textureSample(atlas, atlas_sampler, in.uv);
    if (!seen_in_water(in.world)) {
        discard;
    }
    if (in.tint.a < 0.0) {
        return solid_color(in, 1.0);
    }
    return additive_color(in, t);
}

@fragment
fn fs_smoke_reflection(in: VOut) -> @location(0) vec4<f32> {
    let t = textureSample(atlas, atlas_sampler, in.uv);
    if (!seen_in_water(in.world)) {
        discard;
    }
    return smoke_color(in, t);
}
