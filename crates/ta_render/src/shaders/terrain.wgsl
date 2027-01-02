// Terrain: a heightmap mesh textured with TA's painted tiles (see terrain_common.wgsl for the
// bindings and the virtual-image sampling), and the extended ground around the map (the
// "skirt", sky.rs), which shares the fragment shader. Prepended: common.wgsl,
// terrain_common.wgsl, noise.wgsl, water_common.wgsl.

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) art_px: vec2<f32>,
    @location(2) normal: vec3<f32>,
    // Horizontal distance beyond the map edge (0 on the map itself).
    @location(3) beyond: f32,
    // Of a crag (`ROCKWORK`, crags.wgsl) where the light falls on it and how deep in a cleft that is, and how it is shaped
    // and turned there; of the ground nothing.
    @location(4) life_a: vec4<f32>,
    @location(5) life_b: vec4<f32>,
};

// Rocks adrift in space (`SPACE`) have no ground beyond their map's edges, so there `beyond` tells what a place is: 0 its
// rocks, up to 1 at the void's nearest vertices, down to this where something is built across it.
const BUILT: f32 = -1.0;

// How high a corner of the ground's triangles is drawn where the ground is `h` high, seen from a distance (`level`): let down
// a little, so that what lies between it and the next, as even as a board, is nowhere over the ground. Not by the
// water's edge. (`Level::sunk` in ground_mesh.rs.)
fn drawn_height(h: f32, level: u32) -> f32 {
    let sink = LEVEL_SINKS[level];
    return h - select(sink, min(sink, 0.25 * abs(h - params.sea)), params.sea > 0.0);
}

// The corners of the ground's triangles, as ground_mesh.rs names them: the chunk from the fifteenth bit on, which of the
// levels, and which of the chunk's vertices, row by row, those at the foot of its hem after them (`HEM`). What is void in
// space is in no triangle then.
@vertex
fn vs_main(@builtin(vertex_index) named: u32) -> VsOut {
    let chunk = named >> 14u;
    let level = (named >> 12u) & 3u;
    let hangs = (named & 4095u) >= HEM;
    let k = select(named & 4095u, (named & 4095u) - HEM, hangs);
    let side = params.chunk_cells + 1u;
    let across = (params.cells.x + params.chunk_cells - 1u) / params.chunk_cells;
    let cell = min(vec2<u32>(chunk % across, chunk / across) * params.chunk_cells + vec2<u32>(k % side, k / side), params.cells);
    let here = textureLoad(heightmap, min(cell, params.cells - 1u), 0);
    let h = here.r * 255.0;
    // (The land beyond begins at the map's own edges: nothing is let down there.)
    let edge = any(cell == vec2<u32>(0u)) || any(cell == params.cells);
    let drawn = select(drawn_height(h, level), h, edge);

    // (The light goes by the ground as it is, the painting by where it is drawn: TA's camera sees each of its pixels in
    // its own place then, whatever the height.)
    var out: VsOut;
    out.world = vec3<f32>(f32(cell.x) * 16.0, h, f32(cell.y) * 16.0);
    out.clip = frame.view_proj * vec4<f32>(out.world.x, drawn - select(0.0, LEVEL_HEMS[level], hangs), out.world.z, 1.0);
    out.art_px = vec2<f32>(out.world.x, out.world.z - drawn * 0.5);
    out.normal = vec3<f32>(0.0, 1.0, 0.0);
    out.beyond = 0.0;
    // (Marked in the heightmap's second channel: terrain.rs's VOID_MARK, and where something is built across the void
    // BUILT_MARK.)
    if (SPACE && frame.liquid.y > 0.5) {
        out.beyond = select(select(0.0, 1.0, here.g > 1.5), BUILT, here.g > 3.5);
    }
    out.life_a = vec4<f32>(0.0);
    out.life_b = vec4<f32>(0.0);
    return out;
}

// The ground's normal at a fragment: the map's own ground's is read from a picture (its triangles are as large as it is
// even), that of the land beyond and of the crags is their mesh's.
fn own_normal(in: VsOut) -> vec3<f32> {
    if (FAR_LAND || ROCKWORK) {
        return normalize(in.normal);
    }
    return ground_normal(in.world.xz);
}

// Extended ground: one vertex per skirt mesh point (world xz, see sky.rs); height and normal
// from `skirt_vertex` (terrain_common.wgsl).
@vertex
fn vs_skirt(@location(0) xz: vec2<f32>) -> VsOut {
    let v = skirt_vertex(xz);
    let world = vec3<f32>(xz.x, v.height, xz.y);
    var out: VsOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.art_px = vec2<f32>(world.x, world.z - v.height * 0.5);
    out.normal = v.normal;
    out.beyond = v.beyond;
    out.life_a = vec4<f32>(0.0);
    out.life_b = vec4<f32>(0.0);
    return out;
}

struct Rock {
    color: vec3<f32>,
    normal: vec3<f32>,
};

// ---- Walls (perspective camera) -------------------------------------------------------------
//
// TA's art was painted for one oblique view from the south: a steep face turned from it (east,
// west, north, and a single-cell step) only gets a smear of what lay above it in the picture,
// and a steep face towards it was painted dark. Walls are drawn as a material of their own
// instead, in the colours of the ground around: the world's face (`world_walls` in
// terrain_detail.rs: broken crag, a canyon's jointed beds, basalt columns, a metal world's hull)
// stood upright on them, never stretched, at two sizes at once: the great copy's forms lead, the
// fine one gives them their grain.

// A wall's face at a place: how light it is there (a factor on the rock's colour, 1 on average),
// its relief's slope (units of height a unit, a vector in the world) and its height (0 deepest,
// 1 furthest out of the wall).
struct Face {
    light: f32,
    slope: vec3<f32>,
    height: f32,
};

// The slope at either end of a channel of the faces' texture (`SLOPE` in tools/terrain/walls.py),
// and where the faces lie in it (`WALLS` in terrain_detail.rs, after the ten materials).
const FACE_SLOPE: f32 = 2.5;
const FACE_CRAG: f32 = 10.0;
const FACE_STRATA: f32 = 11.0;
const FACE_COLUMNS: f32 = 12.0;
const FACE_HULL: f32 = 13.0;

// The world's face at `world` on a wall that faces `n` (`dwx`, `dwy`: the position's change per
// screen pixel), `fine` of its fine copy (0..1); a hull's where the wall is `built`.
fn wall_face(world: vec3<f32>, n: vec3<f32>, dwx: vec3<f32>, dwy: vec3<f32>, fine: f32, built: bool) -> Face {
    let own = select(detail_world.walls.xyz, vec3<f32>(FACE_HULL, 128.0, 51.0), built);
    // It stands one of four ways round the compass and as steep as a cliff or a mountainside
    // (drawn out down the slope, so that it is not squeezed there): the way that fits most nearly,
    // and, where the next fits nearly as well, that mixed in, the stones that stand out further
    // showing.
    let level = length(n.xz);
    let facing = n.xz / max(level, 1e-4);
    var ways = array<vec2<f32>, 4>(vec2<f32>(0.0, 1.0), vec2<f32>(0.70711, 0.70711), vec2<f32>(1.0, 0.0), vec2<f32>(0.70711, -0.70711));
    // (The cosines of how far the wall's lean is from 72 and from 40 degrees.)
    let leans = vec2<f32>(0.951 * level + 0.309 * n.y, 0.643 * level + 0.766 * n.y);
    var first = 0u;
    var second = 0u;
    var near = -1.0;
    var next = -1.0;
    for (var i = 0u; i < 8u; i++) {
        let k = abs(dot(facing, ways[i % 4u])) * leans[i / 4u];
        if (k > near) {
            next = near;
            second = first;
            near = k;
            first = i;
        } else if (k > next) {
            next = k;
            second = i;
        }
    }
    let down = vec3<f32>(facing.x * n.y, -level, facing.y * n.y);
    let share = 0.5 - 0.5 * smoothstep(0.0, 0.07, near - next);
    var out = Face(0.0, vec3<f32>(0.0), 0.0);
    var total = 0.0;
    for (var j = 0u; j < select(1u, 2u, share > 0.01); j++) {
        let which = select(first, second, j == 1u);
        let along = vec2<f32>(ways[which % 4u].y, -ways[which % 4u].x);
        // (A canyon's beds alike on both, so that they run on level from a cliff to a slope; basalt
        // stands in columns on a cliff only, and lies broken on a slope.)
        let drawn = select(select(1.05, 1.5, which >= 4u), 1.25, own.x == FACE_STRATA);
        let layer = i32(select(own.x, FACE_CRAG, which >= 4u && own.x == FACE_COLUMNS));
        // (Bent slowly, a few units, so that its repeats do not stand in line; a bed of rock stays
        // nearly level, and a hull's beams are straight.)
        let u = dot(world.xz, along);
        let bend = vec2<f32>(7.0 * sin(world.y * 0.024 + u * 0.011), 5.0 * sin(u * 0.0103 + 2.0) + 2.0 * sin(u * 0.031));
        let bent = vec2<f32>(u, -world.y * drawn) + bend * select(1.0, 0.0, PLATED || built);
        let dx = vec2<f32>(dot(dwx.xz, along), -dwx.y * drawn);
        let dy = vec2<f32>(dot(dwy.xz, along), -dwy.y * drawn);
        var light = 1.0;
        var slope = vec2<f32>(0.0);
        var height = 0.0;
        for (var i = 0u; i < select(1u, 2u, fine > 0.0); i++) {
            let size = select(own.y, own.z, i == 1u);
            let k = select(1.0, WALL_FINE * fine, i == 1u);
            let t = textureSampleGrad(detail_maps, detail_sampler, bent / size + select(vec2<f32>(0.0), vec2<f32>(0.37, 0.11), i == 1u), layer, dx / size, dy / size);
            light *= 1.0 + (t.r * 255.0 / 128.0 - 1.0) * k;
            slope += (t.gb * 255.0 - 128.0) / 127.0 * FACE_SLOPE * k;
            height += select(t.a, (t.a - 0.5) * 0.5 * k, i == 1u);
        }
        let w = select(1.0 - share, share, j == 1u) * (0.05 + height * height * height);
        out.light += light * w;
        out.slope += (vec3<f32>(along.x, 0.0, along.y) * slope.x + down * slope.y) * w;
        out.height += height * w;
        total += w;
    }
    return Face(out.light / total, out.slope / total, saturate(out.height / total));
}

// How much of its fine copy a face takes: its grain, not more forms (none that show on a hull,
// whose pipes and plates have one size).
const WALL_FINE: f32 = 0.45;

// A wall of colour `base` facing `n` with the face `face` on it, `ground` the colour of the ground of
// the region, which lies on its ledges (moss, sand, snow; `cover`, how much).
fn wall_surface(n: vec3<f32>, base: vec3<f32>, face: Face, ground: vec3<f32>, cover: f32, reborn: f32) -> Rock {
    let lit = clamp(frame.sun_color.a / 0.35, 0.0, 1.2);
    let normal = normalize(n - (face.slope - n * dot(n, face.slope)) * lit * mix(0.6, 1.0, reborn));
    // (Thinning out towards a ledge's edge and into its cracks: with a hard edge it was
    // camouflage paint.)
    let ledge = smoothstep(0.42, 0.98, normal.y) * smoothstep(0.4, 1.15, face.light) * cover * mix(0.6, 1.0, reborn);
    return Rock(mix(base, ground, ledge) * mix(1.0, face.light, mix(0.7, 1.0, reborn)), normal);
}

// How much of the ledges of a crag at `p` the ground lies on: snow and sand all over them, turf in patches.
fn crag_cover(p: vec3<f32>) -> f32 {
    let turf = smoothstep(-0.05, 0.3, noise_seen(p.xz / 15.0 + vec2<f32>(2.7, 9.1)) + 0.5 * noise_seen(p.xz / 5.3));
    return mix(1.0, turf, min(detail_weight(2u), 1.0));
}

// The stone of a crag set into a hill (crags.rs) at `p`, where it faces `m` (`dx`, `dy`: how `p` changes across a pixel):
// the world's own face, much finer than on the walls, upright on its sides along the way the crag lies (`yaw`); the
// material's grain on its ledges. `open`, how open it lies to the sky.
fn crag_face(p: vec3<f32>, m: vec3<f32>, open: f32, yaw: f32, dx: vec3<f32>, dy: vec3<f32>) -> Face {
    let out = vec2<f32>(sin(yaw), cos(yaw));
    let side = vec2<f32>(out.y, -out.x);
    // (No two stones quite alike.)
    let tone = 1.0 + 0.26 * noise_seen(vec2<f32>(p.x + 0.6 * p.y, p.z - 0.5 * p.y) / 19.0);
    let lies = mix(0.58, 1.3, open) * tone;
    if (m.y > 0.72) {
        let turf = detail_weight(2u) >= 1.0 && crag_cover(p) > 0.5;
        let d = material_detail(select(wall_material(), 2u, turf), p.xz, dx.xz, dy.xz);
        return Face((1.0 + 0.6 * d.x) * lies, vec3<f32>(d.y, 0.0, d.z) * 0.8, 0.5 - d.w);
    }
    let along = select(side, out, abs(dot(m.xz, side)) > abs(dot(m.xz, out)));
    let at = vec2<f32>(dot(p.xz, along), -1.1 * p.y);
    let ax = vec2<f32>(dot(dx.xz, along), -1.1 * dx.y);
    let ay = vec2<f32>(dot(dy.xz, along), -1.1 * dy.y);
    let layer = i32(select(detail_world.walls.x, FACE_CRAG, detail_world.walls.x == FACE_COLUMNS));
    var light = 1.0;
    var slope = vec2<f32>(0.0);
    var height = 0.0;
    for (var i = 0u; i < 2u; i++) {
        let size = select(66.0, 23.0, i == 1u);
        let k = select(0.62, 0.5, i == 1u);
        let t = textureSampleGrad(detail_maps, detail_sampler, at / size + select(vec2<f32>(0.0), vec2<f32>(0.37, 0.11), i == 1u), layer, ax / size, ay / size);
        light *= 1.0 + (t.r * 255.0 / 128.0 - 1.0) * k;
        slope += (t.gb * 255.0 - 128.0) / 127.0 * FACE_SLOPE * k * 0.6;
        height += t.a * 0.5;
    }
    return Face(light * lies, vec3<f32>(along.x, 0.0, along.y) * slope.x + vec3<f32>(0.0, -1.0, 0.0) * slope.y, height);
}

// The world's wall material: plating on metal worlds, volcanic rock on lava worlds, lunar rock
// on the moon's, else rock.
fn wall_material() -> u32 {
    if (detail_world.flags.x > 0.5) {
        return 8u;
    }
    if (detail_weight(7u) >= 1.0) {
        return 7u;
    }
    if (detail_weight(9u) >= 1.0) {
        return 9u;
    }
    return 3u;
}

// The sky a wet surface mirrors in direction `r`: the haze at the horizon, the zenith above.
fn wet_sky(r: vec3<f32>) -> vec3<f32> {
    if (beyond_on()) {
        return mix(haze_color(r), frame.sky_zenith.rgb, smoothstep(0.0, 0.7, r.y));
    }
    return frame.fog.rgb;
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Whether any sea at all is painted about art pixel `px`, by the mean colours of the tiles there (one
// look, where `sea_hued` of the paint itself takes a dozen, and most ground has none).
fn sea_about(px: vec2<f32>) -> bool {
    let land = normalize(frame.shore_land.rgb + vec3<f32>(1e-5));
    let axis = normalize(frame.shore_water.rgb + vec3<f32>(1e-5)) - land;
    let own = normalize(sqrt(art_broad(px, 5.0)) + vec3<f32>(1e-4));
    return dot(own - land, axis) > 0.012 * dot(axis, axis);
}

// How far a painted colour's hue goes from the land's towards the sea's (0..1), as light or as dark as
// it may be: water TA painted, its shallows too. (Another hue altogether, or a sea too grey to have
// one: 0.)
fn sea_hued(c: vec3<f32>) -> f32 {
    let s = sqrt(max(c, vec3<f32>(0.0)));
    let hue = normalize(frame.shore_water.rgb + vec3<f32>(1e-5));
    let land = normalize(frame.shore_land.rgb + vec3<f32>(1e-5));
    let own = s / max(length(s), 1e-4);
    let apart = distance(hue, land);
    return saturate(dot(own - land, hue - land) / max(apart * apart, 1e-4))
        * (1.0 - smoothstep(0.3, 0.45, distance(own, hue))) * smoothstep(0.15, 0.3, apart);
}

// How much a painted colour looks like the painted sea (0..1): far along the beach-to-sea
// colour axis *and* close to it, or deeper still: darker than the sea's colour (the mean of
// the open sea) and of its hue, as TA painted its deepest water (Acid Pools' deep acid, purer
// and darker than that mean); not where the sea's colour is too grey to have a hue.
// `painted_water` only measures the first, on which dark vegetation and rock score as high as
// the sea does. Needs the shoreline colours (`frame.shore_land.a > 0`).
fn painted_sea_likeness(c: vec3<f32>) -> f32 {
    let s = sqrt(max(c, vec3<f32>(0.0)));
    let land = frame.shore_land.rgb;
    let sea = frame.shore_water.rgb;
    let axis = sea - land;
    let t = saturate(dot(s - land, axis) / max(dot(axis, axis), 1e-6));
    let off = distance(s, land + axis * t);
    let along = smoothstep(0.35, 0.7, t) * (1.0 - smoothstep(0.05, 0.1, off));
    // (How light along the sea's colour, and how far from its hue, as chords of unit colours.)
    let k = dot(s, sea) / max(dot(sea, sea), 1e-6);
    let hue = normalize(sea + vec3<f32>(1e-5));
    let apart = distance(s / max(length(s), 1e-4), hue);
    let chroma = smoothstep(0.2, 0.35, distance(hue, vec3<f32>(0.57735)));
    let deeper = smoothstep(0.3, 0.45, k) * (1.0 - smoothstep(1.0, 1.15, k)) * (1.0 - smoothstep(0.17, 0.26, apart)) * chroma;
    return max(along, deeper);
}

// How deep (world units; < 0 on land) the water drawn over the extended ground at `xz`,
// `height` high and `beyond` units past the map (its art `shown`, see `shown_art`), lies there,
// as the water pass decides it (`fs_water_outer`): next to the map by the ground's height, where
// the vertices carry the coast, further out by the per-pixel shoreline (see `beyond_wet`). Under
// the water's level judged where the eye's ray meets the water in front of this ground, by the
// water there (on the map, the map's: the ground's height alone): the coast's band lies just
// under the water, and seen low the ground there is many units further along the ray than the
// surface over it (judged at the ground, along the far side of every bank the water said land
// and the ground sea, a hard dark rim). Above it, at the ground itself: the ray meets no water in
// front of it. (That point's mirror image lies a few units from this one's, `shown.at`, the mirror
// running the map backwards along the axes it flips.)
fn beyond_ground_depth(xz: vec2<f32>, height: f32, beyond: f32, shown: ShownArt) -> f32 {
    let sea = frame.world.y;
    let v = view_dir(vec3<f32>(xz.x, height, xz.y));
    let shift = v.xz * (max(sea - height, 0.0) / max(v.y, 0.05));
    let d = beyond_distance(xz + shift);
    let k = beyond_coast_mix(d);
    if (k <= 0.0) {
        return sea - height;
    }
    let g = beyond_ground_from(shown.at + shift * shown.mirrored, xz + shift, d, shown.far, false);
    let w = beyond_wet_from(g.y, xz + shift, d);
    let ramp = (w - 0.5) * 200.0;
    return mix(sea - height, mix(ramp, min(ramp, max(sea - g.x, 6.0)), smoothstep(0.9, 0.98, w)), k);
}

// Painted ground colour at art pixel `a` (trilinear, `lod`, sharpened by `sharp`).
//
// When the world continues beyond the map, ground whose art pixel lies outside the painted
// image (the strip along the north edge TA never showed, and the extended ground; `xz` =
// world position, `beyond` = world distance from the map, `height` = ground height) shows the
// art `shown` (see `shown_art`: beyond the map, the mirrored ground's own, softening with the
// distance; further out the far land's own colours, `far_color`). Land and sea there follow the
// ground, not the art, where the two disagree (the
// land and sea of the far ground are blurred, its art much less): dry ground painted like the
// sea shows the painted beach, ground under the sea the painted sea bed. The extended ground
// also varies slowly in brightness and gets a little darker and less saturated with distance,
// so the playable area still stands out. Continuous at the image edge and at the map edge.
//
// `depth`: how deep the water lies over it, as the water pass decides it (see
// `beyond_ground_depth`; on the map, under the sea level).
fn ground_albedo(a: vec2<f32>, lod: f32, sharp: f32, xz: vec2<f32>, beyond: f32, height: f32, shown: ShownArt, depth: f32) -> vec3<f32> {
    if (!beyond_on()) {
        return art_sample(a, lod, sharp);
    }
    let size = vec2<f32>(params.tiles * 32u);
    // (Only the dither's finest speckle, here: the HD surfaces calm more, see `seam_calm`.)
    let seam = seam_calm(xz, beyond) * 0.7;
    if (beyond <= 0.0 && all(a >= vec2<f32>(0.0)) && all(a <= size)) {
        let c = art_sample(a, lod, sharp);
        if (seam > 0.0) {
            return mix(c, art_soft(a, 1u), seam);
        }
        return c;
    }
    var c = vec3<f32>(0.0);
    if (shown.far < 1.0) {
        c = shown_color(art_sample(shown.px, max(lod, shown.blur), sharp * (1.0 - saturate(shown.blur))), shown);
        if (seam > 0.0) {
            c = mix(c, shown_color(art_soft(shown.px, 1u), shown), seam);
        }
    }
    if (shown.far > 0.0) {
        // (Under its sea, the sea as the map's is painted round there.)
        let wet = select(0.0, smoothstep(0.5, 6.0, depth), frame.world.y > 0.0);
        var far = vec3<f32>(0.0);
        if (wet < 1.0) {
            // (On a metal world its blocks' own shades vary the plating, not soft patches,
            // which lay over it like smoke.)
            far = far_color(xz, beyond, exp2(lod), select(1.0, 0.25, detail_world.weights[2].x >= 1.5));
        }
        if (wet > 0.0) {
            far = mix(far, far_sea_color(xz, beyond), wet);
        }
        c = mix(c, far, shown.far);
    }
    let sea = frame.world.y;
    // (How much the ground lies under the sea.)
    var under = 0.0;
    if (sea > 0.0) {
        // Under the sea where the water pass draws it (`depth`). (Ground standing out of the water
        // where that is sea, where the mesh's triangles cut the per-pixel shoreline, is painted as
        // the sea: from above it lies on the picture as the sea round it does; seen low it
        // mirrors the sky as the water does, see `ground_color`. Not on lava or mist, which have
        // no such surface to be drawn as: ground standing out of them is dry, never flat paint.)
        var wet = smoothstep(0.5, 6.0, depth);
        var dry = smoothstep(-0.5, 0.5, -depth);
        if (frame.water.w < 0.5 || molten()) {
            wet = min(wet, smoothstep(0.5, 6.0, sea - height));
            dry = max(dry, smoothstep(sea - 0.5, sea + 0.5, height));
        }
        if (frame.shore_land.a > 0.0 && frame.beyond_shore.a > 0.0) {
            var sea_like = painted_sea_likeness(c);
            // (And within a few units of the coast the dark outline TA painted round its islands
            // at the water's edge, darker than its sea: the reflection's painted coast falls a
            // few units beside its heights' (their mips, the art's shift), and the outline lay
            // on the dry bank as a hard dark rim. And on the flats the per-pixel shoreline leaves
            // dry under the water's level (the coast's band, see `skirt_height`): a beach by
            // construction, hundreds of units wide far out, where the art is the painted shallows
            // and sea round the reflected coast, blurred into blue-greys; from low over the sea
            // each far island's flats, seen edge-on, were a dark hairline across the horizon.)
            let outline = painted_water(c) * dry;
            // (Not the far land's flats: its colours are its own, no painted sea to set right.)
            if (beyond > 0.0 && outline > sea_like) {
                let flats = (1.0 - smoothstep(sea - 0.2, sea + 0.2, height)) * (1.0 - shown.far);
                sea_like = mix(sea_like, outline, max(1.0 - smoothstep(2.0, 8.0, -shore_distance(xz)), flats));
            }
            c = mix(c, frame.beyond_shore.rgb, sea_like * dry);
        }
        if (frame.beyond_sea.a > 0.0) {
            c = mix(c, frame.beyond_sea.rgb, (1.0 - painted_water(c)) * wet);
        }
        under = wet;
    }
    if (beyond > 0.0) {
        // (The mirror image's: the far land has patches of its own, see `far_color`.)
        if (shown.far < 1.0) {
            let n = noise(xz / 2600.0) + 0.5 * noise(xz / 1100.0 + vec2<f32>(7.1, 3.3));
            c *= 1.0 + n * 0.3 * smoothstep(0.0, 1800.0, beyond) * (1.0 - shown.far);
        }
        // (A touch at once, over the first few hundred units, so the edge of the playable
        // area reads without a line; then slowly. Only on the land: the sea's surface runs on
        // unbroken, and its bed, seen through it, keeps its tone, so the edge never shows as a
        // band across the sea.)
        let desaturate = mix(1.0, 0.9, smoothstep(0.0, 800.0, beyond)) * mix(1.0, 0.92, smoothstep(800.0, 5000.0, beyond));
        let dim = mix(1.0, 0.9, smoothstep(0.0, 500.0, beyond)) * mix(1.0, 0.92, smoothstep(500.0, 4000.0, beyond));
        c = mix(vec3<f32>(luminance(c)), c, mix(desaturate, 1.0, under)) * mix(dim, 1.0, under);
    }
    return max(c, vec3<f32>(0.0));
}

// How much the painted speckle at world `xz` (`beyond` units past the map) is calmed to the art
// averaged over four pixels, a few pixels either side of the map's edges when the ground runs on
// beyond them as their mirror image: there the reflection's speckle closes up with the map's
// own into a column of kaleidoscope chevrons along the edge. (Further out the reflection is
// moved along the edge, `beyond_art_shift`.)
fn seam_calm(xz: vec2<f32>, beyond: f32) -> f32 {
    let size = map_size_px();
    let inside = min(min(xz.x, xz.y), min(size.x - xz.x, size.y - xz.y));
    return 0.85 * (1.0 - smoothstep(0.0, 12.0, select(inside, beyond, beyond > 0.0)));
}

// HD surfaces, up close: magnified, TA's ground art is a grid of square pixels, reduced to 256
// colours with dithering. A Catmull-Rom spline through the 4×4 art pixels around the sample
// keeps every painted pixel's colour (the sand's grains, the rocks' speckle) but joins them
// with smooth curves instead of square steps, its overshoot clamped to the pixels around. The
// more it is magnified, the more a softer curve takes over that the dither's weave of every
// other pixel does not pass at all (`unwoven`): red and olive threads knitted over Mars, tweed
// over a desert were the ground as first painted, before its colours were reduced. The softer
// curve's slope becomes relief under the dynamic sun.
//
// (How high plating stands, over its alpha's range, beside what the painted light of other ground is
// taken for; see terrain_plating.rs.)
const PLATE_RELIEF: f32 = 2.6;
struct HdGround {
    // As crisp as it was painted, without the dither's weave; and its colours smoothed over a pixel or two.
    color: vec3<f32>,
    soft: vec3<f32>,
    // Luminance gradient (per art pixel) of the smoothed art, or plating's slope.
    grad: vec2<f32>,
    // Local contrast of the painted speckle (standard deviation of the luminance).
    energy: f32,
};

// Catmull-Rom weights for the four texels around fraction `t`.
fn catmull_rom(t: f32) -> vec4<f32> {
    let t2 = t * t;
    let t3 = t2 * t;
    return vec4<f32>(-t3 + 2.0 * t2 - t, 3.0 * t3 - 5.0 * t2 + 2.0, -3.0 * t3 + 4.0 * t2 + t, t3 - t2) * 0.5;
}

// Weights for the four texels around fraction `t` of a smooth curve (a quadratic B-spline drawn
// out by a pixel) whose even weights and odd ones each come to a half, so that what differs from
// one pixel to the next and is alike in every other one averages out wherever it is sampled; and
// their derivatives.
fn unwoven(t: f32) -> vec4<f32> {
    let u = 1.0 - t;
    let m = 0.375 - 0.5 * (0.5 - t) * (0.5 - t);
    return vec4<f32>(0.25 * u * u, 0.25 * u * u + m, 0.25 * t * t + m, 0.25 * t * t);
}

fn unwoven_d(t: f32) -> vec4<f32> {
    return 0.5 * vec4<f32>(t - 1.0, -t, 1.0 - t, t);
}

// Uniform cubic B-spline weights for the four texels around fraction `t`.
fn bspline(t: f32) -> vec4<f32> {
    let u = 1.0 - t;
    return vec4<f32>(u * u * u, 3.0 * t * t * t - 6.0 * t * t + 4.0, -3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0, t * t * t) / 6.0;
}

// The art at `px` as an HD surface: `large` how much it is magnified (0..1), `outlined` how much its shapes are drawn with
// outlines then, and `rounded` how near the eye is to plating, whose seams then run smoothly through the painting's
// pixels, with an edge as sharp as before.
fn hd_ground(px: vec2<f32>, large: f32, outlined: f32, rounded: f32) -> HdGround {
    let p = px - 0.5;
    let base = vec2<i32>(floor(p));
    let f = p - floor(p);
    let bx = unwoven(f.x);
    let by = unwoven(f.y);
    // (Plating near to: a curve through its pixels, not from one to the next, so that a seam drawn slantwise has no steps.)
    let cx = mix(catmull_rom(f.x), bspline(f.x), rounded);
    let cy = mix(catmull_rom(f.y), bspline(f.y), rounded);
    let dx = unwoven_d(f.x);
    let dy = unwoven_d(f.y);
    // (The same weights turned about from each pixel to the next: what alternates.)
    let ax = bx * vec4<f32>(1.0, -1.0, 1.0, -1.0);
    let ay = by * vec4<f32>(1.0, -1.0, 1.0, -1.0);
    var sharp = vec3<f32>(0.0);
    var soft = vec3<f32>(0.0);
    var even = vec3<f32>(0.0);
    var grad = vec2<f32>(0.0);
    var mean = 0.0;
    var darkest = 1e9;
    var lightest = -1e9;
    let block = art_block(base - 1, 3, 0u);
    for (var y = 0; y < 4; y++) {
        var row_sharp = vec3<f32>(0.0);
        var row_soft = vec3<f32>(0.0);
        // (The row's lightness, how it changes along it, and its light's alternating sum; and the plating's height.)
        var row = vec3<f32>(0.0);
        var high = 0.0;
        for (var x = 0; x < 4; x++) {
            let texel = art_block_texel(block, base + vec2<i32>(x - 1, y - 1));
            let light = max(luminance(texel.rgb), 0.0);
            let shade = sqrt(light);
            row_sharp += texel.rgb * cx[x];
            row_soft += texel.rgb * bx[x];
            // (Plating comes with its heights: its seams and bolts stand out, not its stains.)
            let height = texel.a * PLATE_RELIEF;
            row += vec3<f32>(shade * bx[x], select(shade, height, PLATED) * dx[x], light * ax[x]);
            high += height * bx[x];
            darkest = min(darkest, shade);
            lightest = max(lightest, shade);
        }
        sharp += row_sharp * cy[y];
        soft += row_soft * by[y];
        mean += row.x * by[y];
        grad += vec2<f32>(row.y * by[y], select(row.x, high, PLATED) * dy[y]);
        even += vec3<f32>(row.z * by[y], luminance(row_soft) * ay[y], row.z * ay[y]);
    }
    var out: HdGround;
    out.grad = grad;
    out.soft = soft;
    // (Weighed as the soft curve is: it changes smoothly from one pixel to the next, and so does all that goes by it.)
    let level2 = max(luminance(soft), 1e-5);
    out.energy = sqrt(max(level2 - mean * mean, 0.0));
    // What alternates from one pixel to the next, across, down or both ways, is the weave of TA's dither: it
    // is taken out of the sharp curve, and all else the painting has stays at its full strength.
    let wx = cx.x - cx.y + cx.z - cx.w;
    let wy = cy.x - cy.y + cy.z - cy.w;
    // (Judged by how much of all that changes there it is: nearly all of it where TA dithered, less than half where TA
    // drew.)
    let woven = smoothstep(0.45, 0.85, dot(even, even) / (4.0 * level2 * max(out.energy * out.energy, 1e-6)));
    let sharp_light = luminance(sharp);
    let plain = clamp(sharp_light - dot(even, vec3<f32>(wx, wy, wx * wy)) * woven, darkest * darkest, lightest * lightest);
    // (And its colours, magenta beside green: where it is woven they are the soft curve's, and where the sharp one has swung
    // below black and has next to none.)
    let lit = max(sharp, vec3<f32>(0.0));
    let light = luminance(lit);
    let tone = mix(soft / level2, lit / max(light, 1e-5), smoothstep(0.0, 0.3 * level2, light) * (1.0 - woven));
    // And where it is magnified, its light and dark shapes keep an edge a pixel of the screen wide, not one of
    // the painting's: pebbles and cracks with outlines, where they were blots.
    let level = sqrt(level2);
    let spread = max(out.energy, 1e-3);
    let v = (sqrt(max(plain, 1e-5)) - level) / spread;
    let steep = v * mix(1.0, mix(2.4, 6.0, rounded), outlined);
    // (Near to, a plate's stains stay as soft as stains are: only what is as dark against it as a seam has an outline.)
    let lined = outlined * mix(1.0, smoothstep(0.02, 0.06, out.energy), rounded);
    // (Where hardly anything changes, all there is is the dither: the ground's own grain is put there instead.)
    let drawn = select(mix(1.0, smoothstep(0.02, 0.06, out.energy), 0.75 * large), 1.0, PLATED);
    let edged = clamp(level + spread * mix(v, 1.25 * steep / sqrt(1.0 + steep * steep * 0.55), lined) * drawn, darkest, lightest);
    out.color = tone * clamp(edged * edged, 0.2 * plain, 3.0 * plain);
    return out;
}

// The art at mip `lod` through a cubic B-spline: its colours averaged over a few art pixels,
// smoothly (none of a mip's square steps).
fn art_soft(px: vec2<f32>, lod: u32) -> vec3<f32> {
    if (lod >= 2u) {
        return painting_soft(px, max(lod, params.painting_from));
    }
    let p = px / f32(1u << lod) - 0.5;
    let base = vec2<i32>(floor(p));
    let f = p - floor(p);
    let bx = bspline(f.x);
    let by = bspline(f.y);
    var c = vec3<f32>(0.0);
    let block = art_block(base - 1, 3, lod);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            c += art_block_texel(block, base + vec2<i32>(x - 1, y - 1)).rgb * (bx[x] * by[y]);
        }
    }
    return c;
}

// The same where the painting is put together: the card's filter takes the sixteen texels two by two each way
// in four look-ups, each between the texels by their share of the two.
fn painting_soft(px: vec2<f32>, lod: u32) -> vec3<f32> {
    let texel = f32(1u << lod);
    let p = px / texel - 0.5;
    let i = floor(p);
    let bx = bspline(p.x - i.x);
    let by = bspline(p.y - i.y);
    let gx = vec2<f32>(bx.x + bx.y, bx.z + bx.w);
    let gy = vec2<f32>(by.x + by.y, by.z + by.w);
    let x = (i.x + vec2<f32>(-0.5, 1.5) + vec2<f32>(bx.y, bx.w) / gx) * texel;
    let y = (i.y + vec2<f32>(-0.5, 1.5) + vec2<f32>(by.y, by.w) / gy) * texel;
    let l = f32(lod);
    return (painting_at(vec2<f32>(x.x, y.x), l) * gx.x + painting_at(vec2<f32>(x.y, y.x), l) * gx.y) * gy.x
        + (painting_at(vec2<f32>(x.x, y.y), l) * gx.x + painting_at(vec2<f32>(x.y, y.y), l) * gx.y) * gy.y;
}

// The paint `c` without its dither's rainbow: its colours from `wide`, the art averaged round it,
// its brightness, the painted grain and pebbles, kept in part (less of it where the view grazes
// the ground, see `ground_color`).
fn calmed_paint(c: vec3<f32>, wide: vec3<f32>, grazing: f32, reborn: f32) -> vec3<f32> {
    let calm = wide * clamp(luminance(c) / max(luminance(wide), 1e-3), 0.4, 2.0);
    return mix(calm, wide, mix(0.12, 0.42, reborn) + 0.5 * grazing);
}

// The paint `c` in the weather and by night: `weather`.x of its light left, .y of its colour (above
// 1, deepened).
fn weathered(c: vec3<f32>, weather: vec2<f32>) -> vec3<f32> {
    return max(mix(vec3<f32>(luminance(c)), c, weather.y), vec3<f32>(0.0)) * weather.x;
}

// Micro detail finer than the art pixels at art pixel `a`: octaves of gradient noise, each
// fading in only once its features span a few screen pixels (`rho` = art pixels per screen
// pixel), so it never shimmers. x = brightness variation (about ±1), yz = its slope. (The
// finest octave only shows from a unit's own eyes.)
fn micro_detail(a: vec2<f32>, rho: f32) -> vec3<f32> {
    var d = vec3<f32>(0.0);
    let freqs = vec4<f32>(1.1, 2.3, 4.7, 9.8);
    for (var k = 0; k < 4; k++) {
        let f = freqs[k];
        let w = smoothstep(0.45 / f * 1.1, 0.3 / f * 1.1, rho);
        if (w > 0.0) {
            let n = noise_d(a * f + vec2<f32>(f32(k) * 17.3, f32(k) * 5.1));
            d += vec3<f32>(n.x, n.yz * f) * w * (1.0 / f32(k + 1));
        }
    }
    return d * 2.5;
}

// ---- The ground's detail materials (terrain_detail.rs) ------------------------------------------
//
// Up close, TA's painted ground gets the surface it shows: sand, soil, grass, rock, gravel, snow,
// ice, volcanic rock, worn metal or lunar dust (`tools/terrain/detail.py`). At each place the two
// materials that its painted colour, speckle and slope look most like, weighed by what the
// world's ground is made of (`detail_world`), lighten and darken the painted colour with their
// grain and add their relief.

@group(2) @binding(0) var detail_maps: texture_2d_array<f32>;
@group(2) @binding(1) var detail_sampler: sampler;
struct DetailWorld {
    weights: array<vec4<f32>, 3>,
    // x: the walls are metal (1) or rock (0); y: show each place's material (a check); z: how
    // much of the ground's colour round them the walls keep (`world_wall_colour`); w: how light
    // they are kept at the least, a share of the ground round them (`world_wall_lift`).
    flags: vec4<f32>,
    // The world's broad look (WorldLook in terrain_detail.rs): dry, dark and shore (rgb a hue
    // at luminance 1, a its value), strength (xyz theirs, w 1 for dark flows), grade (x
    // desaturation, y value swing, z patch size, w region size).
    look: array<vec4<f32>, 5>,
    // The walls' face (WorldWalls in terrain_detail.rs): x its layer of `detail_maps`, y and z the
    // sizes of its two copies (world units a tile), w how much of the ground lies on its ledges.
    walls: vec4<f32>,
    // x: its ground is TA's own painting (1), or another painter's (0).
    painted: vec4<f32>,
};
@group(2) @binding(2) var<uniform> detail_world: DetailWorld;

// The layer of noise, and how many cells of its lattice lie across it (`noise_texels` in terrain_detail.rs): `gusts` in
// its red and `noise` in its green, on a lattice that begins again there. One look where working it out takes some
// hundred steps.
const NOISE_LAYER: u32 = 15u;
const NOISE_CELLS: f32 = 64.0;
fn gusts_seen(p: vec2<f32>) -> f32 {
    return textureSampleLevel(detail_maps, detail_sampler, p / NOISE_CELLS, NOISE_LAYER, 0.0).r;
}
fn noise_seen(p: vec2<f32>) -> f32 {
    return textureSampleLevel(detail_maps, detail_sampler, p / NOISE_CELLS, NOISE_LAYER, 0.0).g * 2.0 - 1.0;
}

// Each material's tile (world units), how much its grain lightens and darkens the painted colour,
// and its relief (world units of height over its range). The last of them is no ground's own: the litter
// under trees, which lies where `ground_lies` has a wood's floor.
const LITTER: u32 = 10u;
const LITTER_LAYER: u32 = 14u;
var<private> MATERIAL_TILE: array<f32, 11> = array<f32, 11>(36.0, 18.0, 36.0, 56.0, 40.0, 72.0, 72.0, 26.0, 40.0, 56.0, 36.0);
var<private> MATERIAL_GRAIN: array<f32, 11> = array<f32, 11>(0.65, 0.95, 0.7, 0.85, 0.95, 0.3, 0.45, 0.6, 0.5, 0.65, 0.95);
// (The relief tilts the surface a few tens of degrees at most where the material's texture is
// sharp: sand, soil, grass, gravel and volcanic grit are fine stuff, rock and regolith rougher.)
var<private> MATERIAL_RELIEF: array<f32, 11> = array<f32, 11>(0.5, 0.6, 1.6, 1.0, 1.0, 2.4, 1.4, 0.35, 0.75, 1.0, 1.0);
// How much of the paint's light and shade a material evens out (its own grain stands in): much on
// sand and snow, little on rock, where the painted cracks and ledges are the point.
var<private> MATERIAL_SMOOTH: array<f32, 11> = array<f32, 11>(0.6, 0.3, 0.35, 0.12, 0.2, 0.6, 0.45, 0.2, 0.3, 0.35, 0.5);
// Reborn gives each surface a physical response. Enhanced Classic keeps the painted finish,
// using these same classified details only as restrained, filtered grain.
var<private> MATERIAL_ROUGHNESS: array<f32, 11> = array<f32, 11>(0.9, 0.94, 0.9, 0.8, 0.78, 0.7, 0.29, 0.88, 0.43, 0.95, 0.9);
var<private> MATERIAL_TINT: array<vec3<f32>, 11> = array<vec3<f32>, 11>(
    vec3<f32>(1.04, 1.0, 0.87), vec3<f32>(1.02, 0.95, 0.85), vec3<f32>(0.88, 1.0, 0.78),
    vec3<f32>(0.96, 0.98, 1.02), vec3<f32>(1.0, 0.97, 0.91), vec3<f32>(0.96, 1.01, 1.05),
    vec3<f32>(0.85, 1.01, 1.10), vec3<f32>(0.97, 0.95, 0.95), vec3<f32>(0.92, 0.99, 1.06), vec3<f32>(1.0, 0.99, 0.97),
    vec3<f32>(1.0, 1.0, 1.0),
);

// A wood's floor (`k` of it) in place of the ground's colour `c`: what falls from trees goes brown, and lies in
// their shade.
fn wood_floor(c: vec3<f32>, k: f32) -> vec3<f32> {
    let l = luminance(c);
    return mix(c, mix(c, l * vec3<f32>(1.36, 0.95, 0.52), 0.8) * 0.66, k);
}

fn detail_weight(i: u32) -> f32 {
    return detail_world.weights[i / 4u][i % 4u];
}

struct GroundMaterial {
    a: u32,
    b: u32,
    // How much of the second, and how sure the guess is (0: none applies).
    mix_b: f32,
    sure: f32,
};

// What the ground is made of where its painted colour (averaged over eight art pixels or so,
// linear: the dither's speckle would make the guess speckle too) is `c`, the slope `steep` (0
// level), `stony` how much of a hillside of rock TA painted there and `strand` how much of a beach it
// is (see `ground_color`; loose ground, however grey): scores for each material from the colour's
// lightness, saturation and hue and the slope, times the world's weights; the best two.
fn ground_material(c: vec3<f32>, steep: f32, stony: f32, strand: f32) -> GroundMaterial {
    let s = sqrt(max(c, vec3<f32>(0.0)));
    let l = dot(s, vec3<f32>(0.2126, 0.7152, 0.0722));
    let hi = max(max(s.r, s.g), s.b);
    let lo = min(min(s.r, s.g), s.b);
    let sat = (hi - lo) / max(hi, 1e-3);
    let warm = s.r - s.b;
    let green = s.g - max(s.r, s.b);
    let blue = s.b - s.r;
    var score: array<f32, 10>;
    // Sand: warm and light. Soil: warm and darker. Grass: green.
    score[0] = smoothstep(0.02, 0.12, warm) * smoothstep(0.4, 0.58, l) * (1.0 - smoothstep(0.02, 0.08, green));
    score[1] = smoothstep(0.0, 0.08, warm) * smoothstep(0.1, 0.22, l) * (1.0 - smoothstep(0.42, 0.58, l)) * (1.0 - smoothstep(0.03, 0.1, green));
    score[2] = smoothstep(0.01, 0.07, green);
    // Rock: grey, or steep. Gravel: greyish (only worlds of it weigh it much).
    // (Where a hill of it lies gentler, at its foot and on its shoulders, broken: scree.)
    let scree = stony * (1.0 - smoothstep(0.06, 0.16, steep));
    score[3] = max((1.0 - smoothstep(0.1, 0.3, sat)) * 0.6 + smoothstep(0.3, 0.6, steep), stony * (1.0 - 0.45 * scree));
    score[4] = max((1.0 - smoothstep(0.2, 0.4, sat)) * 0.55, 1.35 * scree);
    // Snow: near white. Ice: light and blue.
    score[5] = smoothstep(0.68, 0.85, l) * (1.0 - smoothstep(0.15, 0.3, sat));
    score[6] = smoothstep(0.02, 0.1, blue) * smoothstep(0.45, 0.7, l);
    // Volcanic rock: dark. Metal and lunar dust: grey (only their worlds weigh them).
    score[7] = 1.0 - smoothstep(0.15, 0.35, l);
    score[8] = 1.0 - smoothstep(0.15, 0.35, sat);
    score[9] = 1.0 - smoothstep(0.12, 0.3, sat);
    // A world's prior is also evidence: painted colored metal is still metal, shaded snow
    // is still snow, and warm lunar dust must not become untreated earth. The colour scores
    // continue to distinguish mixed beaches, vegetation and rock within those worlds.
    score[0] = max(score[0], smoothstep(1.1, 1.4, detail_weight(0u)) * smoothstep(0.32, 0.6, l) * 0.48);
    score[5] = max(score[5], smoothstep(1.0, 1.5, detail_weight(5u)) * (1.0 - smoothstep(0.16, 0.45, sat)) * smoothstep(0.28, 0.6, l) * 0.56);
    score[7] = max(score[7], smoothstep(1.0, 1.5, detail_weight(7u)) * (1.0 - smoothstep(0.45, 0.7, l)) * 0.58);
    score[8] = max(score[8], select(0.0, 0.75, detail_world.flags.x > 0.5));
    score[9] = max(score[9], smoothstep(1.0, 1.6, detail_weight(9u)) * 0.62);
    // (A hillside's red and pale beds are its rock, whatever sand and soil have their colours.)
    score[0] = max(score[0], 0.6 * strand * smoothstep(0.35, 0.55, l)) * (1.0 - 0.75 * stony);
    score[1] = max(score[1], 0.6 * strand * (1.0 - smoothstep(0.35, 0.55, l))) * (1.0 - 0.75 * stony);
    score[3] *= 1.0 - 0.85 * strand;
    var g: GroundMaterial;
    var best = 0.0;
    var second = 0.0;
    for (var i = 0u; i < 10u; i++) {
        let w = score[i] * detail_weight(i);
        if (w > best) {
            second = best;
            g.b = g.a;
            best = w;
            g.a = i;
        } else if (w > second) {
            second = w;
            g.b = i;
        }
    }
    // (By the cube of the scores: the two blend where they score alike, a clear winner keeps its
    // own surface. By the scores themselves, pale sand carried a quarter of the rock's cracks,
    // a net of dried mud over the beaches.)
    let best3 = best * best * best;
    let second3 = second * second * second;
    g.mix_b = second3 / max(best3 + second3, 1e-6);
    g.sure = smoothstep(0.08, 0.35, best);
    // On lava worlds, molten rock (bright and fiery) takes none.
    if (detail_weight(7u) > 0.0) {
        g.sure *= 1.0 - smoothstep(0.7, 0.85, l) * smoothstep(0.3, 0.45, sat);
    }
    return g;
}

// ---- The far land's own ground (perspective camera; see `far_color`) ---------------------------
//
// On most worlds the far land is patches of the map's own colours, its hills its vertices'. On a
// metal world or the moon such patches, soft and grey, read as smoke or cloud lying on the land:
// there it has a surface of its own, lit by the sun, blocks of plating or the moon's craters.

struct FarSurface {
    // How much lighter or darker its ground is (a factor), and its relief's slope along x and z.
    shade: f32,
    slope: vec2<f32>,
};

// A random number (0..1) for cell `c` (whole numbers).
fn cell_hash(c: vec2<f32>) -> f32 {
    return f32(hash_u32((bitcast<u32>(i32(c.x)) * 1597334677u) ^ hash_u32(bitcast<u32>(i32(c.y)) + 2654435769u))) / 4294967295.0;
}

// A metal world's blocks of plating, a cell `size` units a side each (some split in two by a
// lane), standing a random height over the streets between them, at `xz`: x = the height (0..1
// of the tallest), y = the shade of what is there (a block's own, or the street's).
fn plating_at(xz: vec2<f32>, size: f32, edge_w: f32) -> vec2<f32> {
    let c = floor(xz / size);
    var f = xz / size - c;
    let h = cell_hash(c);
    let split = cell_hash(c + vec2<f32>(37.0, 11.0));
    var part = 0.0;
    if (split > 0.55) {
        if (split > 0.78) {
            part = floor(f.x * 2.0);
            f.x = fract(f.x * 2.0);
        } else {
            part = floor(f.y * 2.0);
            f.y = fract(f.y * 2.0);
        }
    }
    let street = mix(0.07, 0.15, fract(split * 7.31));
    let edge = min(min(f.x, f.y), min(1.0 - f.x, 1.0 - f.y)) - street;
    let block = smoothstep(-edge_w, edge_w, edge);
    let own = cell_hash(c + vec2<f32>(part * 53.0 + 5.0, 17.0));
    return vec2<f32>(block * mix(0.15, 1.0, h), mix(0.74, mix(0.86, 1.14, own), block));
}

// The plating at `xz` seen `footprint` units a pixel: blocks of 210 units in districts of 840
// (each a shade of its own), the blocks' sides lit and shaded as the sun has them; faded to their
// mean as a street gets finer than the pixels.
fn far_plating(xz: vec2<f32>, footprint: f32) -> FarSurface {
    var out = FarSurface(1.0, vec2<f32>(0.0));
    let size = 210.0;
    let k = 1.0 - smoothstep(size * 0.06, size * 0.22, footprint);
    let district = 1.0 + 0.12 * (cell_hash(floor(xz / (size * 4.0)) + vec2<f32>(91.0, 7.0)) - 0.5);
    if (k <= 0.0) {
        out.shade = district * 0.95;
        return out;
    }
    // (The blocks' sides a pixel wide or a few units, whichever is wider; their slope from the
    // heights either side of the point, as far apart.)
    let e = max(footprint, 4.0);
    let edge_w = 0.5 * e / size;
    let here = plating_at(xz, size, edge_w);
    let hx = plating_at(xz + vec2<f32>(e, 0.0), size, edge_w).x - plating_at(xz - vec2<f32>(e, 0.0), size, edge_w).x;
    let hz = plating_at(xz + vec2<f32>(0.0, e), size, edge_w).x - plating_at(xz - vec2<f32>(0.0, e), size, edge_w).x;
    // (The tallest blocks 40 units over the streets.)
    out.slope = vec2<f32>(hx, hz) * 40.0 / (2.0 * e) * k;
    out.shade = district * mix(0.95, here.y, k);
    return out;
}

// The moon's craters: its regolith's own (the detail material's), enlarged into two fields of
// craters some tens and some hundreds of units across, their slopes as steep as the material's
// (the craters enlarged whole), and their floors and rims as dark and light.
fn far_craters(xz: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> FarSurface {
    let a = crater_field(xz, dx, dy, 1100.0, mat2x2<f32>(1.0, 0.0, 0.0, 1.0), vec2<f32>(0.0));
    let b = crater_field(xz, dx, dy, 4300.0, mat2x2<f32>(0.8, 0.6, -0.6, 0.8), vec2<f32>(0.31, 0.67));
    return FarSurface(a.shade * b.shade, a.slope + b.slope);
}

// One field of `far_craters`: the regolith's tile enlarged to `tile` units, turned by `turn` and
// moved by `offset` (of a tile).
fn crater_field(xz: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, tile: f32, turn: mat2x2<f32>, offset: vec2<f32>) -> FarSurface {
    let t = textureSampleGrad(detail_maps, detail_sampler, turn * xz / tile + offset, 9, turn * dx / tile, turn * dy / tile);
    let slope = transpose(turn) * ((t.gb * 255.0 - 128.0) / 127.0) * (512.0 / (6.0 * MATERIAL_TILE[9])) * MATERIAL_RELIEF[9];
    return FarSurface(1.0 + (t.r * 2.0 - 1.0) * 0.3, slope);
}

// The far land's own surface at `xz` (`dx`, `dy`: its change per screen pixel), as its world has
// one: blocks of plating on a metal or urban world, craters on the moon; none elsewhere.
fn far_surface(xz: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> FarSurface {
    if (detail_world.weights[2].x >= 1.5) {
        return far_plating(xz, max(length(dx), length(dy)));
    }
    if (detail_world.weights[2].y >= 1.5) {
        return far_craters(xz, dx, dy);
    }
    return FarSurface(1.0, vec2<f32>(0.0));
}

// Whether a material is all grain: sand, soil, snow, a moon's dust.
fn is_fine(m: u32) -> bool {
    return m == 0u || m == 1u || m == 5u || m == 9u;
}

// Material `m`'s detail at `xz` (world units; `dx`, `dy` their change per screen pixel): the
// brightness it adds (-1..1) and its height's slope along x and z (world units of height per
// world unit, its relief in full).
fn material_detail(m: u32, xz: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let tile = MATERIAL_TILE[m];
    let layer = select(m, LITTER_LAYER, m == LITTER);
    let t = textureSampleGrad(detail_maps, detail_sampler, xz / tile, layer, dx / tile, dy / tile);
    // A copy three times larger and turned lightens and darkens it, so the tiling does not show,
    // and stands in for it, relief and all, where the camera is too far for its own stones.
    // (Sand's is not turned, only a little larger: its ripples keep the wind's direction.)
    let sand = m == 0u;
    var rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    if (sand) {
        rot = mat2x2<f32>(1.0, 0.0, 0.0, 1.0);
    }
    let big = tile * select(select(3.3, 4.3, m == 2u), 1.13, sand);
    let t2 = textureSampleGrad(detail_maps, detail_sampler, rot * xz / big + vec2<f32>(0.37, 0.71), layer, rot * dx / big, rot * dy / big);
    // (Texels of its own to a pixel: from two or so on, it blurs. Not a metal world's plates,
    // which would lie across themselves.)
    let rho = max(length(dx), length(dy));
    let off = select(smoothstep(1.5, 7.0, rho * 512.0 / tile), 0.0, sand || m == 8u);
    var bright = mix(t.r, t2.r, mix(0.35, 0.7, off)) * 2.0 - 1.0;
    // (Stored as the height's change per texel times six; a texel is tile / 512 world units. The
    // copy's stones are as much taller as they are wider, and its slopes are turned back.)
    let steepness = 512.0 / (6.0 * tile) * MATERIAL_RELIEF[m];
    let slope1 = ((t.gb * 255.0 - 128.0) / 127.0) * steepness;
    let slope3 = ((t2.gb * 255.0 - 128.0) / 127.0) * steepness;
    var slope = mix(slope1, slope3 * rot, 0.7 * off);
    var height = mix(t.a, t2.a, 0.7 * off);
    var wild = vec4<f32>(0.0);
    if (sand) {
        wild = vec4<f32>(noise_seen(xz / 47.0), noise_seen(xz / 19.0 + vec2<f32>(3.1, 7.3)), noise_seen(xz / 130.0 + vec2<f32>(5.3, 1.7)), noise_seen(xz / 53.0 + vec2<f32>(7.7, 1.9)));
    } else if (m == 2u) {
        wild.x = noise_seen(xz / 26.0);
    }
    let fines = is_fine(m);
    var grit = 0.0;
    if (fines && rho > 0.2) {
        // From further up than its grains can be told apart: the same picture as much larger, so that there is always a
        // grain as fine as the screen can show.
        // (Straight from its mips: the two are made to lie between the sharpest and the next.)
        let steps = log2(max(rho * 512.0 / tile, 1.0));
        let k = floor(steps);
        let big_a = tile * exp2(k);
        let turned = mat2x2<f32>(0.28, 0.96, -0.96, 0.28) * xz / big_a;
        let g1 = textureSampleLevel(detail_maps, detail_sampler, turned + vec2<f32>(0.19, 0.53), layer, steps - k).r;
        let g2 = textureSampleLevel(detail_maps, detail_sampler, 0.5 * turned + vec2<f32>(0.19, 0.53), layer, 0.0).r;
        grit = (mix(g1, g2, steps - k) * 2.0 - 1.0) * smoothstep(0.2, 0.45, rho);
    }
    if (sand) {
        // Wind ripples: the copy takes over in patches, relief and all, so the crests fork
        // where the two meet and the tiling does not show; in sheltered patches the ripples lie
        // low; and they fade out before a ripple is too narrow on the screen to draw (into
        // corduroy, or a shimmer).
        let swap = smoothstep(-0.12, 0.12, wild.x + 0.5 * wild.y);
        let slope2 = slope3 / 1.13;
        let lie = mix(0.4, 1.0, smoothstep(-0.2, 0.15, wild.z + 0.5 * wild.w));
        let fine = 1.0 - smoothstep(0.15, 0.4, min(length(dx), length(dy)));
        bright = (mix(t.r, t2.r, swap) * 2.0 - 1.0) * mix(0.6, 1.0, lie) * mix(0.5, 1.0, fine);
        slope = mix(slope, slope2, swap) * lie * fine;
        height = mix(t.a, t2.a, swap);
    }
    if (m == 2u) {
        // Turf (its picture a meadow modelled blade by blade, `tools/terrain/turf.py`): up close the
        // blades and the clover, further off the larger copy's tufts, as large as bushes; it stands
        // higher in some patches than in others.
        let turf = saturate(frame.ao.w);
        let growth = mix(0.55, 1.0, smoothstep(-0.35, 0.4, wild.x));
        bright = mix(bright, (mix(t.r, t2.r, mix(0.42, 0.85, off)) * 2.0 - 1.0) * 1.12, turf);
        slope = mix(slope, (slope1 * (1.0 - 0.75 * off) * 0.55 + slope3 * rot * 0.35) * growth, turf);
    }
    // Relief and cavities disappear gradually as the texture footprint grows. This keeps
    // distant gravel, snow crystals and brushed metal from turning into sparkling noise.
    bright = mix(bright, grit, select(0.0, 0.85 * smoothstep(0.2, 0.45, rho), fines));
    let reach = mix(tile, big, off);
    let relief_filter = 1.0 - smoothstep(reach / 48.0, reach / 10.0, rho);
    // (Limited by its length, not per axis: clamped per axis, the steepest texels' normals all
    // snapped to the four diagonals, a grid of scales in the sun.)
    slope *= min(1.0, 0.9 / max(length(slope), 1e-4));
    return vec4<f32>(bright, slope * relief_filter, (0.5 - height) * relief_filter);
}

// `c` drawn `k` of the way towards a tone of the world's look (its tint and value multiplying
// `c`): the art's grain and the details survive, per pixel, and sand stays sand.
fn toward_look(c: vec3<f32>, look: vec4<f32>, k: f32) -> vec3<f32> {
    return mix(c, c * look.rgb * look.a, k);
}

// The world's broad look over colour `c` of the open ground at `xz`: patches of drier and darker ground
// hundreds of units across, the dark ones gathering in hollows (or winding flows), wider regions
// lighter or darker, and a band by the water or the melt. On the map as it was worked out when that was
// loaded (`ground_looks`); it runs on past the map's edge, `beyond` units out (`look_beyond`).
fn macro_ground(c: vec3<f32>, xz: vec2<f32>, footprint: f32, beyond: f32) -> vec3<f32> {
    var k: vec4<f32>;
    if (FAR_LAND && beyond > 0.0) {
        k = look_beyond(xz, footprint, beyond);
    } else {
        k = ground_looks(xz);
    }
    let strength = detail_world.look[3];
    var o = toward_look(c, detail_world.look[0], k.x * strength.x);
    o = toward_look(o, detail_world.look[1], k.y * strength.y);
    o = toward_look(o, detail_world.look[2], k.z * strength.z);
    return o * (1.0 + detail_world.look[4].y * k.w);
}

// The same as `ground_looks` past the map's edge (`footprint` world units a pixel), where the relief's
// terms fade out: as `broad_look` in ground_cover.rs works it out for the map.
fn look_beyond(xz: vec2<f32>, footprint: f32, beyond: f32) -> vec4<f32> {
    let g = detail_world.look[4];
    // Hollows (positive) and crests: the heightmap's coarse mip less a fine one, a difference of
    // Gaussians; the share of the ground under the sea within ten cells or so, not here.
    let uv = (xz / 16.0 + 0.5) / vec2<f32>(params.cells);
    let fade = 1.0 - smoothstep(0.0, 128.0, beyond);
    let fine_h = textureSampleLevel(heightmap, linear_clamp, uv, 1.0);
    let hollow = clamp((textureSampleLevel(heightmap, linear_clamp, uv, 4.0).r - fine_h.r) * 255.0 / 10.0, -1.0, 1.0) * fade;
    let shore = smoothstep(0.02, 0.35, textureSampleLevel(heightmap, linear_clamp, uv, 3.5).g) * saturate(1.0 - fine_h.g) * fade;
    // (Its noise in loops, written once each: see `noise_sum`.)
    let region = noise_sum(array<vec2<f32>, 4>(xz / g.w, xz / (0.45 * g.w) + vec2<f32>(3.7, 1.3), vec2<f32>(0.0), vec2<f32>(0.0)), vec4<f32>(1.0, 0.5, 0.0, 0.0), 2u, 0.0);
    let warp = noise_at(array<vec2<f32>, 4>(xz / (1.6 * g.z) + vec2<f32>(5.1, 2.2), xz / (1.6 * g.z) + vec2<f32>(-3.3, 8.4), vec2<f32>(0.0), vec2<f32>(0.0)), 2u).xy * 0.6 * g.z;
    // (Its finer octave only where it is wide enough on the screen not to shimmer.)
    let fine = 1.0 - smoothstep(0.03 * g.z, 0.1 * g.z, footprint);
    let patches = noise_sum(array<vec2<f32>, 4>((xz + warp) / g.z, (xz + warp) / (0.35 * g.z) + vec2<f32>(1.9, -4.6), vec2<f32>(0.0), vec2<f32>(0.0)), vec4<f32>(1.0, 0.45 * fine, 0.0, 0.0), 2u, 0.0);
    // (Soft-edged: patches fade in over most of their width.)
    var dry = smoothstep(-0.05, 0.4, patches + 0.6 * region - 0.4 * hollow);
    var dark = smoothstep(-0.02, 0.4, -patches - 0.4 * region + 0.7 * hollow);
    if (detail_world.look[3].w > 0.5) {
        let ridge = 1.0 - 2.2 * abs(noise((xz - warp) / (2.2 * g.z) + vec2<f32>(-7.7, 2.9)));
        dark = smoothstep(0.55, 0.95, ridge + 0.12 * hollow + 0.08 * region);
        dry *= 1.0 - dark;
    }
    return vec4<f32>(dry, dark, shore * (1.0 - 0.5 * dark), 0.6 * region + 0.4 * patches);
}

// Each material's colour in the check view (`TA_GROUND_DEBUG=1`).
fn material_check_colour(m: u32) -> vec3<f32> {
    var c = array<vec3<f32>, 11>(
        vec3<f32>(1.0, 0.85, 0.3), vec3<f32>(0.45, 0.25, 0.1), vec3<f32>(0.1, 0.8, 0.1), vec3<f32>(0.5, 0.5, 0.55), vec3<f32>(0.8, 0.4, 0.8),
        vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.3, 0.8, 1.0), vec3<f32>(0.9, 0.1, 0.05), vec3<f32>(0.2, 0.3, 0.9), vec3<f32>(0.75, 0.75, 0.6),
        vec3<f32>(1.0, 0.45, 0.1),
    );
    return c[m];
}

// How a fragment's art is filtered: mip level, sharpening and world units per pixel. From
// screen-space derivatives, so taken before any discard.
struct ArtFilter {
    lod: f32,
    sharp: f32,
    footprint: f32,
    // Art pixels per screen pixel (below 1: magnified), along the more squeezed of the two
    // ways; and how much more squeezed that way is than the other (1 face on; large where the
    // view grazes the ground, as from a unit's own eyes).
    rho: f32,
    aniso: f32,
    // The world position's change per screen pixel, across and down.
    dwx: vec3<f32>,
    dwy: vec3<f32>,
};

fn art_filter(in: VsOut) -> ArtFilter {
    let dx = dpdx(in.art_px);
    let dy = dpdy(in.art_px);
    let rho = max(length(dx), length(dy));
    let least = min(length(dx), length(dy));
    var f: ArtFilter;
    f.lod = clamp(log2(max(rho, 1e-6)), 0.0, 12.0);
    // Only sharpen when magnified (less than one art pixel per screen pixel).
    f.sharp = params.detail * clamp(1.0 - rho, 0.0, 1.0);
    f.footprint = max(length(dpdx(in.world.xz)), length(dpdy(in.world.xz)));
    f.rho = rho;
    f.aniso = rho / max(least, 1e-6);
    f.dwx = dpdx(in.world);
    f.dwy = dpdy(in.world);
    return f;
}

// The ground under a map overlay: the overlay texture's colours, or (mode 2) heights as a
// colour ramp from the map's lowest ground to its highest with a contour line every 16 units
// and a heavier one every 64, anti-aliased by the height's screen-space rate. A line is drawn
// where the ground crosses its level, not over ground lying flat on one (TA's seas lie at 0 for
// acres: the whole floor was blackened, one-unit bumps on it standing out as stripes), and
// none at 0, the lowest ground there is.
fn map_overlay_color(lit: vec3<f32>, world: vec3<f32>, footprint: f32) -> vec3<f32> {
    if (frame.detail.z < 1.5) {
        let uv = world.xz / (vec2<f32>(params.cells) * 16.0);
        let o = textureSampleLevel(map_overlay, linear_clamp, uv, 0.0);
        return mix(lit, o.rgb, o.a);
    }
    let lo = frame.world.y - 32.0;
    let t = saturate((world.y - lo) / 200.0);
    // (Deeper than the ramp's foot, darker down to 0, the lowest ground there can be.)
    let deep = mix(0.55, 1.0, saturate(world.y / max(lo, 1.0)));
    let ramp = deep * mix(mix(vec3<f32>(0.05, 0.25, 0.55), vec3<f32>(0.2, 0.6, 0.25), smoothstep(0.0, 0.35, t)), mix(vec3<f32>(0.75, 0.6, 0.25), vec3<f32>(0.95, 0.95, 0.95), smoothstep(0.65, 1.0, t)), smoothstep(0.3, 0.7, t));
    let rate = max(fwidth(world.y), 1e-3);
    // (Flat ground's height does not change at all across a pixel; TA's gentlest slope is a
    // unit over a 16-unit cell, seen edge-on a few times less.)
    let sloped = smoothstep(0.001, 0.01, fwidth(world.y) / max(footprint, 1e-3));
    let minor_level = round(world.y / 16.0);
    let major_level = round(world.y / 64.0);
    let minor = (1.0 - smoothstep(0.0, rate * 1.2, abs(world.y - minor_level * 16.0))) * sloped * step(0.5, minor_level);
    let major = (1.0 - smoothstep(0.0, rate * 1.6, abs(world.y - major_level * 64.0))) * sloped * step(0.5, major_level);
    var c = mix(lit, ramp * (0.35 + 0.65 * luminance(lit) / max(luminance(lit), 0.05)), 0.6);
    c = mix(c, vec3<f32>(0.02), minor * 0.35 + major * 0.5);
    return c;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return ground_color(in, art_filter(in), false);
}

// How far inside its rock's ragged edge a place in space lies (in shares of the slab's side, below 0 outside): the
// side ends where the stone broke off, further down here than there, not along the cells.
fn rock_edge(in: VsOut) -> f32 {
    let p = in.world.xz + in.world.y * vec2<f32>(0.41, -0.33);
    let at = array<vec2<f32>, 4>(p / 23.0, p / 9.0 + 3.7, p / 3.6 + 8.1, p / 1.5 + 1.3);
    return noise_sum(at, vec4<f32>(0.55, 0.38, 0.17, 0.08), 4u, 0.74) - in.beyond;
}

// The ground of rocks adrift in space.
@fragment
fn fs_space(in: VsOut) -> Covered {
    let art = art_filter(in);
    let edge = rock_edge(in);
    let share = saturate(edge / max(fwidth(edge), 1e-4) + 0.5);
    if (in.beyond > 0.0 && share <= 0.0) {
        discard;
    }
    let all = (1u << SCENE_SAMPLES) - 1u;
    return Covered(ground_color(in, art, false), select(all, handover_mask(in.clip.xy, share, SCENE_SAMPLES), in.beyond > 0.0));
}

// Its depth, for ray tracing.
@fragment
fn fs_space_depth(in: VsOut) {
    if (in.beyond > 0.0 && rock_edge(in) < 0.0) {
        discard;
    }
}

// The ground mirrored in the water (the reflection pass, see reflection.rs): only what lies
// above the water, where the water can show it.
@fragment
fn fs_reflection(in: VsOut) -> @location(0) vec4<f32> {
    let art = art_filter(in);
    if (!seen_in_water(in.world)) {
        discard;
    }
    return ground_color(in, art, true);
}

// How nearly level the view is at `p` (perspective camera): 0 from TA's elevation and the usual
// RTS heights, 1 within a few degrees of the ground. (Both ways: the reflection pass's eye is
// mirrored below the water.)
fn low_view(p: vec3<f32>) -> f32 {
    if (frame.camera_pos.w < 0.5) {
        return 0.0;
    }
    return 1.0 - smoothstep(0.3, 0.6, abs(view_dir(p).y));
}

// ---- The ground in the wind (perspective camera; `Lighting::ground_life`) ------------------------
//
// The painted ground stood still. With the perspective camera, grass, sand and snow move in the
// map's wind (`frame.wind`), carried by `frame.drift` as the gusts over the trees are (`wind_bend`:
// the swell crossing a field is the gust that bends the trees standing in it): over grass cat's
// paws run downwind, patches where the blades bend over and show their paler undersides; sand
// smokes with thin strands of blown grains in the gusts and, now and then, a veil of dust; snow
// drifts as powder. All of it is laid out in the world and carried by the drift, never along the
// wind's heading, which the map rolls anew every eight seconds (a pattern laid out along it swings
// round the map's corner as the wind turns, however slowly it is eased): the strands lie along one
// of sixteen fixed headings, the two nearest the wind's, and a turn of the wind rolls through the
// map as a front, place by place, from the one to the next.
//
// What blows over a place goes by slow fields, hundreds of units across (gusts, the packets of cat's paws, dust), and
// what is fine, the strands and the paws themselves.

// A slow field at `xz`, 0..1 (`gusts`): patches `size` units across carried `carry` times as far as the wind has
// blown, `seed` apart from the others.
fn slow_field(xz: vec2<f32>, carry: f32, size: f32, seed: vec2<f32>) -> f32 {
    return gusts_seen((xz - frame.drift.xy * carry) / size + seed);
}

struct Life {
    // The paint's light and shade, a factor.
    shade: f32,
    // The tone of what blows over the paint (a factor on its colour), and how much it covers.
    tone: vec3<f32>,
    cover: f32,
    // The surface's tilt (its slope along x and z), catching the sun.
    tilt: vec2<f32>,
};

fn still_ground() -> Life {
    return Life(1.0, vec3<f32>(1.0), 0.0, vec2<f32>(0.0));
}

// A sum of lives to start from (`add_life`, `total_life`): where the ground is taken for a mix of
// materials each moves it by its share. The tone is kept as what each covers times its tone.
fn no_life() -> Life {
    return Life(1.0, vec3<f32>(0.0), 0.0, vec2<f32>(0.0));
}

fn add_life(sum: Life, l: Life, share: f32) -> Life {
    return Life(sum.shade + share * (l.shade - 1.0), sum.tone + share * l.cover * l.tone, sum.cover + share * l.cover, sum.tilt + share * l.tilt);
}

fn total_life(sum: Life) -> Life {
    return Life(sum.shade, select(vec3<f32>(1.0), sum.tone / max(sum.cover, 1e-4), sum.cover > 1e-4), sum.cover, sum.tilt);
}

// Sixteen headings, a sixteenth of a turn apart: what waves and strands lie along.
const HEADINGS = array<vec2<f32>, 16>(
    vec2<f32>(1.0, 0.0), vec2<f32>(0.92388, 0.38268), vec2<f32>(0.70711, 0.70711), vec2<f32>(0.38268, 0.92388),
    vec2<f32>(0.0, 1.0), vec2<f32>(-0.38268, 0.92388), vec2<f32>(-0.70711, 0.70711), vec2<f32>(-0.92388, 0.38268),
    vec2<f32>(-1.0, 0.0), vec2<f32>(-0.92388, -0.38268), vec2<f32>(-0.70711, -0.70711), vec2<f32>(-0.38268, -0.92388),
    vec2<f32>(0.0, -1.0), vec2<f32>(0.38268, -0.92388), vec2<f32>(0.70711, -0.70711), vec2<f32>(0.92388, -0.38268),
);

// The two fixed headings the wind lies between, and how far its turn from the first to the second
// has rolled through a place (0 not at all, 1 through): each place turns when the turn passes its
// own mark, marks scattered over the map in patches a few hundred units across.
struct Heading {
    a: vec2<f32>,
    b: vec2<f32>,
    turned: f32,
};

fn wind_heading(xz: vec2<f32>) -> Heading {
    let turns = atan2(frame.wind.y, frame.wind.x) * (16.0 / TAU);
    let base = floor(turns);
    let k = u32(i32(base) & 15);
    let mark = 0.12 + 0.76 * smoothstep(0.15, 0.85, slow_field(xz, 0.0, 260.0, vec2<f32>(6.1, 2.3)));
    return Heading(HEADINGS[k], HEADINGS[(k + 1u) & 15u], smoothstep(mark - 0.1, mark + 0.1, turns - base));
}

// A strand field along heading `d`: soft lines `width` units across and about `length` long, at the
// carried position `at` (0..1).
fn strand_field(at: vec2<f32>, d: vec2<f32>, width: f32, length: f32, seed: vec2<f32>) -> f32 {
    let uv = vec2<f32>(dot(at, d) / length, dot(at, vec2<f32>(-d.y, d.x)) / width) + seed;
    let v = smoothstep(0.5, 0.92, gust_noise(uv));
    return v * v;
}

// Strands of blown grains at `xz`: lines along the wind's heading (the two nearest, where the wind
// is turning), carried `carry` times as far as the wind's drift.
fn strands(xz: vec2<f32>, h: Heading, width: f32, length: f32, carry: f32, seed: vec2<f32>) -> f32 {
    let at = xz - frame.drift.xy * carry;
    var s = 0.0;
    // (The two headings in a loop, `strand_field` written once: see `noise_sum`.)
    for (var j = 0u; j < 2u; j++) {
        if (select((h.turned < 1.0), (h.turned > 0.0), j == 1u)) {
            s += select(1.0 - h.turned, h.turned, j == 1u) * strand_field(at, select(h.a, h.b, j == 1u), width, length, seed);
        }
    }
    return s;
}

// The cat's paws on grass (see `grass_life`): how far across their noise's lattice is (units; the
// patches come out about as wide), and how many times as fast as the wind's drift they are carried
// (some seventy units a second in a moderate wind, a hundred in a gale).
const PAW_SIZE: f32 = 110.0;
const PAW_CARRY: f32 = 70.0;

// Grass: in the gusts (the trees' own, `wind_bend`: the swell crossing a field is the gust bending the
// trees standing in it) cat's paws run downwind, soft patches some hundred units across where the
// blades bend over and show their paler, yellower undersides, in packets with calm between. No rows
// of waves, and nothing laid out along the wind's heading: crests in rows over a whole field read as
// a fault of the screen, and two sets of them crossing while the wind turned (the more often, the
// faster the game runs) as moiré. Gentle: a few hundredths of the paint's
// light at the most, and no tilt (the sun catching rows of leaning blades drew bands of light and
// shade across the field).
fn grass_life(xz: vec2<f32>, footprint: f32, wind: f32) -> Life {
    let swell = smoothstep(0.25, 0.85, slow_field(xz, GUST_CARRY, GUST_SIZE, vec2<f32>(0.0)));
    let packets = 0.3 + 0.7 * smoothstep(0.3, 0.75, slow_field(xz, 0.6 * GUST_CARRY, 190.0, vec2<f32>(8.2, 1.4)));
    // (Two octaves of gradient noise, round where the gusts' value noise drew squares, each turned
    // off the map's axes so that no lattice shows, the finer carried a little faster than the
    // broader, so the patches change shape as they go; a fifth or so of the ground in them.)
    let broad = mat2x2<f32>(0.878, 0.479, -0.479, 0.878) * (xz - frame.drift.xy * PAW_CARRY) / PAW_SIZE;
    let fine = mat2x2<f32>(0.358, -0.934, 0.934, 0.358) * (xz - frame.drift.xy * (1.35 * PAW_CARRY)) / (0.45 * PAW_SIZE);
    let n = 0.65 * noise_seen(broad) + 0.35 * noise_seen(fine + vec2<f32>(7.3, 2.9));
    let paw = smoothstep(0.08, 0.3, n) * packets * (1.0 - smoothstep(12.0, 24.0, footprint));
    let k = 0.5 + 0.5 * min(wind, 1.0);
    var l = still_ground();
    l.shade = 1.0 + k * (0.035 * paw * (0.4 + 0.6 * swell) + 0.012 * (swell - 0.5));
    l.tone = vec3<f32>(1.05, 1.05, 0.9);
    l.cover = 0.3 * k * paw * swell;
    return l;
}

// Sand: strands of blown grains in the gusts, and veils of dust now and then.
fn sand_life(xz: vec2<f32>, h: Heading, footprint: f32, wind: f32) -> Life {
    let gust = smoothstep(0.25, 0.7, slow_field(xz, GUST_CARRY, 0.6 * GUST_SIZE, vec2<f32>(11.0, 3.0)));
    var l = still_ground();
    if (gust <= 0.0) {
        return l;
    }
    let dry = 1.0 - frame.rain.x;
    // Fade fine streaks earlier, before they turn into flickering pixels as the view pulls out.
    let thin = 1.0 - smoothstep(0.2, 0.65, footprint / 5.0);
    // (The long strands and the short in a loop, `strands` written once: see `noise_sum`.)
    var both = vec2<f32>(0.0);
    for (var j = 0u; j < 2u; j++) {
        let s = strands(xz, h, select(5.0, 9.0, j == 1u), select(130.0, 60.0, j == 1u), select(0.85 * GUST_CARRY, 1.3 * GUST_CARRY, j == 1u), select(vec2<f32>(2.7, 8.1), vec2<f32>(6.3, 1.9), j == 1u));
        both = select(both, vec2<f32>(s), vec2<u32>(0u, 1u) == vec2<u32>(j));
    }
    let long_strands = both.x;
    let short_strands = both.y;
    let strand = max(long_strands, 0.6 * short_strands) * gust * thin * (0.6 + 0.4 * wind);
    let veil = smoothstep(0.45, 0.85, slow_field(xz, 0.35 * GUST_CARRY, 170.0, vec2<f32>(5.0, 9.0))) * gust * (1.0 - smoothstep(30.0, 60.0, footprint)) * wind;
    l.tone = vec3<f32>(1.6, 1.48, 1.2);
    // Blown sand stays a faint veil over the painted ground, even in the strongest gusts.
    l.cover = 0.15 * saturate(strand * 1.5 + veil * 0.45) * dry;
    return l;
}

// Snow: powder blown along the surface, finer and longer than sand, and drifts of it in the gusts.
fn snow_life(xz: vec2<f32>, h: Heading, footprint: f32, wind: f32) -> Life {
    let gust = smoothstep(0.25, 0.7, slow_field(xz, GUST_CARRY, 0.7 * GUST_SIZE, vec2<f32>(4.0, 13.0)));
    var l = still_ground();
    if (gust <= 0.0) {
        return l;
    }
    let dry = 1.0 - frame.rain.x;
    let thin = 1.0 - smoothstep(0.4, 1.1, footprint / 7.0);
    // (The long strands and the short in a loop, `strands` written once: see `noise_sum`.)
    var both = vec2<f32>(0.0);
    for (var j = 0u; j < 2u; j++) {
        let s = strands(xz, h, select(7.0, 12.0, j == 1u), select(240.0, 110.0, j == 1u), select(0.7 * GUST_CARRY, 1.1 * GUST_CARRY, j == 1u), select(vec2<f32>(8.3, 1.1), vec2<f32>(1.7, 5.9), j == 1u));
        both = select(both, vec2<f32>(s), vec2<u32>(0u, 1u) == vec2<u32>(j));
    }
    let long_strands = both.x;
    let short_strands = both.y;
    let strand = max(long_strands, 0.6 * short_strands) * gust * thin * (0.6 + 0.4 * wind);
    let veil = smoothstep(0.4, 0.85, slow_field(xz, 0.4 * GUST_CARRY, 210.0, vec2<f32>(2.0, 6.0))) * gust * (1.0 - smoothstep(30.0, 60.0, footprint)) * wind;
    l.shade = 1.0 - 0.06 * gust * min(wind, 1.0) * dry;
    l.tone = vec3<f32>(1.35, 1.4, 1.5);
    l.cover = saturate(strand * 1.7 + veil * 0.5) * dry;
    return l;
}

// How much of the paint is a lamp's, on plating: the purest and brightest colours alone, which the forge
// leaves whole (`lamp` in terrain_plating.rs) as nothing else.
fn lamp_of(paint: vec3<f32>) -> f32 {
    let most = max(paint.r, max(paint.g, paint.b));
    let least = min(paint.r, min(paint.g, paint.b));
    return smoothstep(0.7, 0.92, most) * smoothstep(0.55, 0.8, 1.0 - least / max(most, 1e-3));
}

// The ground's colour at a fragment; `mirror` in the water's reflection (the swash zone's foam,
// a sliver lying on the beach, is left out of it there).
fn ground_color(in: VsOut, art: ArtFilter, mirror: bool) -> vec4<f32> {
    // How far beyond the map the ground lies (0 on the map): only the skirt's shader has ground
    // there (`FAR_LAND`), and the map's leaves out everything beyond it.
    let in_beyond = select(0.0, in.beyond, FAR_LAND);
    let built = SPACE && in.beyond < 0.5 * BUILT;
    var lod = art.lod;
    var sharp = art.sharp;
    let footprint = art.footprint;
    // Art style is independent of projection. HD quality still gates expensive texture
    // reconstruction and relief; the inexpensive palette finish below works at every preset.
    let reborn = saturate(frame.ao.w);
    // (Mirrored in the water the ground is wobbled by the waves: its detail up close, the HD
    // surfaces and materials, is left out there.)
    let finish = select(saturate(frame.detail.x), 0.0, mirror);

    // Under water the painted sea bed catches caustics (fading out towards the waterline, so the
    // painted shoreline stays exactly where it was drawn and the classic view keeps the original
    // art); the water bends it with the waves (see `refracted` in water.wgsl).
    let t = frame.world.x;
    let depth = frame.world.y - in.world.y;
    // (None of it, nor of anything else that comes of the sea, in the shader of ground that has none near: `WATER`.)
    let water_on = WATER && frame.water.w > 0.5;
    // (The extended ground's sea bed only gets them right next to the map.)
    let water_fx = select(0.0, frame.water.w * frame.water_extra.x * (1.0 - smoothstep(16.0, 64.0, in_beyond)), WATER);
    let art_px = in.art_px;
    // The art shown: beyond the map, the mirrored ground's (see `shown_art`), with its detail
    // (materials, HD surfaces, rock, occlusion) as on the map near it, gone where it blurs or the
    // far land takes over (a thousand units or so out).
    let beyond = select(0.0, beyond_distance(in.world.xz), in_beyond > 0.0);
    let shown = shown_art(art_px, in.world.xz, beyond);
    // The shore as drawn: the strand's bare ground on land (`bare`), and out from it, under the water,
    // how deep the bed looks and how much of the strand it is made of. (Not on the deep's bed, further
    // down than any shelf looks, nor in the ground's chunks that have no shore near, whose shader has
    // none of this, see `SHORES`.)
    let above = in.world.y - frame.world.y;
    let shores = SHORES || (shores_drawn() && water_on && !mirror);
    let strand_here = SHORES && in_beyond * 0.45 < FAR_FULL && above < 40.0 && above > -SHELF_BED;
    var shore = Shore(-255.0, vec2<f32>(0.0), 0.0, vec3<f32>(0.0), 0.0, 0.0);
    var tide = Tide(-255.0, 0.0, 0.0, 0.0);
    var seen_depth = depth;
    var shelving = 0.0;
    var by_shore = 0.0;
    var bare = 0.0;
    // (How much of all that is drawn here: all of it on the map, see `shore_measured`.)
    var drawn_here = 0.0;
    // (And how much of the ground under the water is the shelf's bed: not the flank of an isle that
    // falls away under it, as TA's do. The water draws the shelf over those itself; they are the deep's.)
    var on_shelf = 1.0;
    // (How much of what is painted on dry land there is TA's sea and gives way to the strand: its
    // coasts and the heights' differ; and how much stays, water standing on the land.)
    var sea_painted = 0.0;
    var pooled = 0.0;
    var sea_near = false;
    // (Where the strand ends inland, ragged: further up here than there.)
    var edge = 0.0;
    if (strand_here) {
        // (Beyond the map where the eye's ray meets the water in front of this ground, as the depth of
        // that is judged there: see `beyond_ground_depth`.)
        var at = in.world.xz;
        if (in_beyond > 0.0) {
            let v = view_dir(in.world);
            at += v.xz * (max(depth, 0.0) / max(v.y, 0.05));
        }
        shore = shore_at(at);
        sea_near = frame.shore_land.a > 0.0 && shore.out < 48.0 && (shore.out > -110.0 || above < 5.0 || in_beyond > 0.0) && sea_about(shown.px);
        // (Each of all this is worked out only where it tells: the end of the strand about where it
        // ends, and where the sea painted inland of it does; the coves as far up as waves run.)
        if (abs(shore.out + 10.0) < 28.0 || (sea_near && abs(shore.out + 69.0) < 32.0)) {
            edge = 9.0 + 26.0 * noise_seen(in.world.xz / 41.0 + vec2<f32>(6.3, 2.2)) + 11.0 * noise_seen(in.world.xz / 11.0) + 5.0 * noise_seen(in.world.xz / 3.7);
        }
        drawn_here = shore_measured(shore);
        tide.still = shore.out;
        if (shore.out > -48.0 && drawn_here > 0.0) {
            if (shore.out > -22.0) {
                tide = tide_at(in.world.xz, shore, liquid_time(t));
            }
            let bed_depth = shelf_depth(tide.still, shore.gentle);
            on_shelf = 1.0 - smoothstep(3.0, 12.0, depth - bed_depth);
            shelving = shelf_share(tide.still, shore.gentle) * drawn_here * on_shelf;
            seen_depth = max(mix(depth, min(depth, bed_depth), shelving), 0.0);
            by_shore = (1.0 - smoothstep(12.0, 32.0, tide.still)) * drawn_here * on_shelf;
            bare = shore_beach(shore.gentle) * smoothstep(-2.0, 2.0, edge + shore.out) * by_shore;
        }
    }
    var caustic = 0.0;
    // How much the water between the eye and the bed softens it: light scattered in the water
    // blurs the painted bed more the deeper it lies (TA's painted shallows lose their hard
    // outer contours); its fine detail goes too. (Over a sixteenth of the depth, in world units,
    // so only where that is wider than the pixels, and by a mip level or so at most: TA painted
    // its shallows over beds the heights put tens of units down, and blurred by two mip levels
    // on top of the pixels' at every zoom, Gods of War's painted lilac shallows were pink smoke
    // lying on the water rather than a sea floor seen through it.)
    // (All there is of it from 14 units down on: that deep, `DEEP`, nothing of what the bed is made of shows, neither
    // the HD surfaces nor the materials nor its rock.)
    var murk = select(0.0, 1.0, DEEP);
    if (WATER && water_fx > 0.0 && depth > 0.0) {
        if (!DEEP) {
            murk = smoothstep(0.0, 14.0, depth) * water_fx;
        }
        let blur = min(log2(max(depth / 16.0, 1e-3)), lod + select(0.6, 1.2, beyond_on()));
        lod = max(lod, mix(lod, blur, water_fx));
        sharp *= 1.0 - murk;
        // Caustics: focused sunlight on the shallow shelf, strongest a unit or few down, faded
        // out by 26. (None where the water draws a shelf's bed over this one, and their light on it:
        // see `bed_share` in water.wgsl.)
        let hidden = shelving * smoothstep(6.0, 22.0, tide.still);
        let band = smoothstep(0.5, 3.0, seen_depth) * exp(-seen_depth / 10.0) * (1.0 - smoothstep(14.0, 26.0, seen_depth)) * (1.0 - smoothstep(0.0, 0.7, hidden));
        if (band > 0.0) {
            caustic = caustics(in.world.xz, liquid_time(t), footprint, seen_depth) * band * water_fx * (1.0 - 0.4 * shelving);
        }
    }
    // Swash zone: the strip of ground (often painted water) that lies just above sea level gets
    // the same shoreline foam as the water surface continues with beyond the waterline (the
    // painted shoreline only means something on the map and right next to it). Only where the
    // ground lies nearly flat, as a beach does, or where the view looks down on it (see
    // `foam_from_above`): seen from low down, a bank steeper than ~30 degrees stands like a
    // wall, where foam (anchored in world xz) would be drawn as white bars standing up the
    // rock; there the water's own foam at the bank's foot marks the waterline.
    var foam = vec2<f32>(0.0);
    // (And as far under the water as the ground falls across a pixel: with antialiasing a pixel
    // the waterline crosses is shaded once for the ground and once for the water, each at its
    // centre. Where that lay under the water the ground had no foam, so neither had its samples
    // on the land side, which the water does not cover: a dotted line of bare ground ran along
    // the waterline between the ground's surf and the water's.)
    let seam = min(max(abs(art.dwx.y), abs(art.dwy.y)), 2.0);
    // (Where the swash, the low banks and the wet beaches below are drawn, and the distance from
    // the waterline and the slope of the ground they read, each worked out once, for whichever of
    // them asks: see `beyond_ground_from` in terrain_common.wgsl.)
    // (None of it where the shores are drawn.)
    let swash_here = !DEEP && !shores && water_on && frame.water.y > 0.0 && depth <= seam && depth > -13.0 && in_beyond < 64.0 && !mirror;
    let bank_here = !DEEP && !shores && water_on && !molten() && frame.shore_land.a > 0.0 && in_beyond < 64.0 && above > 0.0 && above < 8.0;
    let beach_here = !DEEP && !shores && beyond_on() && water_on && !molten() && in_beyond < 64.0 && above > -0.5 && above < 3.0;
    var waterline = 0.0;
    if (swash_here || bank_here || beach_here) {
        // (The distance from the waterline, as on the water.)
        waterline = shore_distance(in.world.xz);
    }
    var slope = vec2<f32>(0.0);
    if (swash_here || beach_here) {
        slope = ground_gradient(in.world.xz);
    }
    if (swash_here) {
        let rise = max(length(slope), 0.03);
        let above = foam_from_above(view_dir(in.world).y);
        let strip = foam_strip(above);
        let lies = foam_runs_up(rise, above) * smoothstep(-strip, -strip + 1.5, depth);
        if (lies > 0.0 && waterline > -SURF_REACH) {
            let seaward = -slope / rise;
            let band = length(vec2<f32>(dot(seaward, art.dwx.xz), dot(seaward, art.dwy.xz)));
            let f = shore_foam(in.art_px, in.world.xz, waterline, rise, t, FoamPixel(art.dwx.xz, art.dwy.xz, max(band, 0.25 * footprint), above));
            foam = vec2<f32>(f.x * frame.water.y * lies * (1.0 - smoothstep(16.0, 64.0, in_beyond)), f.y);
        }
    }
    var detail_k = art_edge_fade(art_px);
    if (beyond_on()) {
        detail_k = (1.0 - smoothstep(0.25, 1.0, shown.blur)) * (1.0 - shown.far);
    }
    // (How deep the water drawn over this ground lies, see `beyond_ground_depth`.)
    var water_depth = depth;
    if (beyond > 0.0 && frame.world.y > 0.0) {
        water_depth = beyond_ground_depth(in.world.xz, in.world.y, beyond, shown);
        if (strand_here) {
            // (The water lies there where its shore says.)
            water_depth = select(min(water_depth, shore.out), max(water_depth, 0.25 * shore.out), shore.out > 0.0);
        }
    }
    var albedo = ground_albedo(art_px, lod, sharp, in.world.xz, beyond, in.world.y, shown, water_depth);
    // (What TA painted as a beach there stays as painted; its meadow, and the sea it painted over the
    // rim, give way to the strand. Further inland, on ground as low as the sea, the sea's paint is a
    // marsh's pools, Luschaven's: they stand there as painted, and mirror the sky.)
    if (sea_near) {
        // (By the paint round it, a little further out to sea: a painted coast ends in a line of foam
        // and shadow and single blue pixels, which go with the sea.)
        // (Where the strand ends, it ends among stones, not along the painting's own squares.)
        let ragged = (textureSampleLevel(detail_maps, detail_sampler, shown.px / 75.0, 3, 1.0).rg - 0.5) * 22.0;
        let round = sea_hued(art_broad(shown.px + ragged + shore.seaward * shown.mirrored * (9.0 * smoothstep(-70.0, -50.0, shore.out)), 3.0));
        let own = sea_hued(albedo);
        let wet_paint = max(smoothstep(0.03, 0.14, round), smoothstep(0.06, 0.2, own));
        let low = 1.0 - smoothstep(3.0, 5.0, above);
        // (Out under the water too, over the dark line TA drew along its coasts; and everywhere beyond
        // the map, where the mirrored painting's sea and the heights' part further.)
        var near = select((1.0 - smoothstep(16.0, 44.0, tide.still)) * drawn_here * on_shelf, smoothstep(-4.0, 4.0, 60.0 + edge + shore.out), shore.out < 0.0);
        near = max(near, smoothstep(0.0, 160.0, in_beyond) * step(shore.out, 0.0));
        sea_painted = wet_paint * mix(max(1.0 - smoothstep(70.0, 110.0, -shore.out), smoothstep(0.0, 160.0, in_beyond)), near, low) * shore.known;
        pooled = max(smoothstep(0.2, 0.4, round), smoothstep(0.25, 0.5, own) * smoothstep(0.05, 0.15, round)) * low * (1.0 - near) * step(shore.out, 0.0) * shore.known;
        bare = max(bare, sea_painted);
    }
    if (bare > 0.0) {
        // (Painted sea goes whatever has come of its colour by now: beyond the map it is a beach's
        // already, see `ground_albedo`, and up close the painting itself is looked at again.)
        bare = max(bare * smoothstep(0.05, 0.16, distance(sqrt(max(albedo, vec3<f32>(0.0))), sqrt(shore.strand))), sea_painted);
        albedo = mix(albedo, shore.strand, bare);
    }
    // How much of the HD surfaces up close shows (`hd`: see `hd_ground`, and where they are drawn
    // below), and how much their colour comes from the art averaged over a few pixels (`calmed`):
    // very close (a unit's own eyes, the closest zoom) the dither, magnified tenfold and more, is
    // blots of colour; grazing (level ground seen from a unit's eyes) the art is squeezed along the
    // view, and its dither would stretch into stripes of colour that shimmer as the eye moves; and
    // by the map's edges, see `seam_calm`. (`least`: the art's pixels to one of the screen's across
    // the view, the way it is squeezed least.)
    let least = art.rho / max(art.aniso, 1.0);
    let detail_here = finish * detail_k * (1.0 - murk);
    let hd = detail_here * (1.0 - smoothstep(0.3, 1.2, art.rho));
    let close = smoothstep(0.5, 0.12, art.rho);
    let grazing = smoothstep(1.3, 2.8, art.aniso);
    let edge_calm = select(0.0, seam_calm(in.world.xz, beyond), beyond_on());
    let calmed = max(max(close, grazing), edge_calm);
    // Grazing ground past the HD surfaces' reach, still magnified across the view: the paint itself
    // calmed as they are, or its dither lies over the middle distance as a band of red, green and
    // violet streaks. (Averaged over two art pixels, not their four: a metal world's plates keep
    // the seams painted between them. Further out the filter averages it by itself.)
    let streaks = detail_here * grazing * smoothstep(0.3, 1.2, art.rho)
        * (1.0 - smoothstep(0.6, 1.1, least)) * (1.0 - smoothstep(2.0, 3.0, lod));
    if (!AFAR && !DEEP && streaks > 0.0) {
        let soft = mix(shown_color(art_soft(shown.px, 1u), shown), shore.strand, bare);
        albedo = mix(albedo, calmed_paint(albedo, soft, grazing, reborn), streaks);
    }
    // The far land's own surface (see `far_surface`), on its dry ground: its shade here, its
    // relief with the walls' below.
    var far_surf = FarSurface(1.0, vec2<f32>(0.0));
    var far_k = 0.0;
    if (shown.far > 0.0) {
        far_k = shown.far * (1.0 - smoothstep(0.5, 6.0, water_depth) * f32(frame.world.y > 0.0 && water_on));
        if (far_k > 0.0) {
            far_surf = far_surface(in.world.xz, art.dwx.xz, art.dwy.xz);
            albedo *= mix(1.0, far_surf.shade, far_k);
        }
    }
    // Lava worlds: melt TA painted on ground a little above the lava's level (the heightmap's
    // waterline falls short of the painted shore), which the water pass cannot draw: it is drawn
    // here, as the surface is (see `lava_melt`), not left as red paint smeared over the bank.
    var dry_melt = 0.0;
    // (Just beyond the map's edges too, where its land and its painting are mirrored: a lake that runs into the
    // edge ended there in red paint.)
    if (molten() && water_on && frame.shore_land.a > 0.0 && shown.far < 0.25 && depth <= 0.0 && depth > -12.0) {
        dry_melt = lava_melt(shown.px, depth, footprint) * (1.0 - smoothstep(0.0, 0.25, shown.far));
    }
    let painted_albedo = albedo;
    // How close the eye is to TA's paint (Reborn), by how large one of its pixels looks on a screen of 1080 lines (on a finer
    // one it looks smaller, but there are more pixels to draw real ground with: halfway between the two). As a battle opens,
    // and from further up, the painting is the ground: every pebble and crack of it, crisp. `near`, its pixels are as large as
    // pebbles themselves, and the materials' own grain takes the place of theirs, its shapes and strokes still drawn with an
    // edge. `blown_up`, from the closest zooms and a unit's own eyes, those are blots, and the material alone is the ground,
    // in the painting's broad colours.
    let seen_rho = art.rho * sqrt(max(frame.screen.y / 1080.0, 1.0));
    // (And looked at along the ground, as from a unit's eyes: TA painted it to be seen from above, and from low over it the
    // painted stones are smears.)
    let low = 1.0 - smoothstep(0.45, 0.68, view_dir(in.world).y);
    let along = low * smoothstep(0.95, 0.4, art.rho);
    let close_up = max(smoothstep(0.58, 0.34, seen_rho), along);
    var near = reborn * close_up;
    // (Until a pixel of the painting is some three of the screen's, its light and dark still shows under the materials' grain,
    // crisp; from five on, `blotted`, and along the ground, it is blots and smears.)
    let blotted = max(smoothstep(0.34, 0.2, seen_rho), low);
    let blown_up = reborn * max(smoothstep(0.27, 0.12, seen_rho), along);
    // What the night and the rain leave of the paint's light and of its colour (`weathered`): the
    // surfaces drawn close up below, with colours of their own from the art, take the same. (By
    // moonlight colours fade, see daylight.rs.)
    var weather = vec2<f32>(1.0, 1.0 - 0.5 * frame.night.a);
    // Rain (perspective camera): the ground darkens as it soaks, its colours deepening (a film
    // of water scatters less white light off it), and water stands in its low, flat places
    // (puddles: blotches of noise, more of them in hollows and the longer it rains). (Not the
    // sea bed: the water surface has its own rain rings.)
    let wet = frame.rain.x * (1.0 - smoothstep(64.0, 400.0, in_beyond)) * (1.0 - smoothstep(0.0, 0.5, depth) * f32(water_on));
    var puddle = 0.0;
    let n0 = own_normal(in);
    if (!DEEP && wet > 0.0) {
        // (Water stands only on ground near level: a puddle on a hillside, seen across the
        // slope, was a pale sheet lying on it.)
        let flat = 1.0 - smoothstep(0.005, 0.025, 1.0 - n0.y);
        let low = 1.0 - terrain_occlusion(in.world.xz, in_beyond);
        let blotch = 0.55 * noise_seen(in.world.xz / 70.0) + 0.45 * noise_seen(in.world.xz / 23.0 + vec2<f32>(3.1, 7.3));
        // (Grass drinks the rain: few puddles stand in it. Judged by the art's colour over a few
        // of its pixels: by each one's, every greener pixel of the painting holed the puddle, a
        // pepper of dark specks.)
        let around = shown_color(art_broad(shown.px, lod + 2.0), shown);
        let grass = smoothstep(0.02, 0.1, around.g - max(around.r, around.b));
        let pool = blotch * 0.5 + 0.5 + low * 1.6 + (wet - 1.0) * 0.35;
        let gate = flat * smoothstep(0.35, 0.85, wet) * (1.0 - 0.8 * grass);
        puddle = smoothstep(0.6, 0.68, pool) * gate;
        // (Round each, a band of soaked ground.)
        let margin = smoothstep(0.5, 0.6, pool) * gate * (1.0 - puddle);
        weather.x = mix(1.0, 0.68, wet) * mix(1.0, 0.55, puddle) * mix(1.0, 0.8, margin);
        weather.y *= 1.0 + 0.3 * wet * (1.0 - puddle);
    }
    albedo = weathered(albedo, weather);
    // Walls (perspective camera, see `wall_surface`): faces TA's art cannot paint, edge-on to or
    // hidden from its oblique camera (`painted`: n . (0, 2, 1) / 2, 1 on level ground, 0 edge-on),
    // and faces steep whatever their facing. From the bilinear heightmap's slope, so a step a
    // cell wide is measured at its full slope (the vertex normals halve it) and the weight has no
    // seams along the triangles; beyond the map from the mirrored ground's own (at the mip the
    // extended ground's vertices carry there, turned as the mirror turns it: the vertex normals,
    // measured over two cells, halved a step's slope, and the mirrored towers' and cliffs' sides
    // were drawn with the paint stretched down them, not as walls), facing as the face it mirrors.
    // (What the ground lies in: see `ground_lies`. None of it on the far land.)
    let lies = ground_lies(shown.at) * (1.0 - shown.far);
    var n = n0;
    var stretched = 0.0;
    var steep = 0.0;
    var stony = 0.0;
    var rocky = 0.0;
    var painted = 1.0;
    if (beyond_on()) {
        var gs: vec2<f32>;
        if (in_beyond <= 0.0) {
            gs = smooth_gradient(in.world.xz);
        } else if (shown.far < 1.0) {
            // (The far land's own slopes are its vertices'.)
            gs = mip_gradient(shown.at, beyond_lod(beyond)) * shown.mirrored * (1.0 - shown.far);
        } else {
            gs = vec2<f32>(0.0);
        }
        let inv = inverseSqrt(1.0 + dot(gs, gs));
        painted = (1.0 - 0.5 * gs.y * shown.mirrored.y) * inv;
        stretched = 1.0 - smoothstep(0.22, 0.45, painted);
        steep = 1.0 - smoothstep(0.38, 0.6, inv);
        // Gentler slopes are rock too (Reborn) where TA painted them as anything but the map's own
        // plain ground, its grass or its snow: a hillside of stones, in the painting's colours, and
        // where it is gentler still (from ten degrees or so on) ground of rock, not of sand or soil.
        // (Not a metal world's: ramps, with their markings.)
        let slope_k = reborn * (1.0 - smoothstep(0.955, 0.985, inv)) * (1.0 - smoothstep(0.25, 1.0, shown.blur)) * (1.0 - shown.far)
            * (1.0 - detail_world.flags.x);
        stony = slope_k * lies.y;
        // (TA drew its rocks stone by stone, and until the eye is near they are the better ones; our own maps' painter
        // gives them no more than their colours.)
        rocky = stony * (1.0 - smoothstep(0.78, 0.9, inv)) * max(near, 1.0 - detail_world.painted.x);
        n = normalize(mix(n, vec3<f32>(-gs.x, 1.0, -gs.y) * inv, max(max(stretched, steep), rocky)));
    }
    // What lies loose over the ground (Reborn): under trees what falls from them (less of it on worlds with little
    // grass), at the feet of cliffs and round rocks what has come off them; none of it on a slope it would
    // roll down.
    let holds = reborn * smoothstep(0.62, 0.82, n.y) * select(1.0, 0.0, mirror) * (1.0 - detail_world.flags.x) * (1.0 - pooled);
    let wooded = holds * lies.z * mix(0.5, 1.0, min(detail_weight(2u), 1.0)) * (1.0 - bare);
    let rubbly = holds * lies.w;
    var wall = max(max(stretched, steep), rocky);
    // (How much of it the painting is no guide to, neither for its colour nor for its light.)
    // (A crag's colour is the painting's where that is of stone, else the hill's own rock's.)
    let turned = select(max(stretched, steep) / max(wall, 1e-3), mix(1.0, max(stretched, steep), stony), ROCKWORK);
    var wall_share = max(max(stretched * mix(0.8, 1.0, reborn), steep * mix(0.35, 1.0, reborn)), rocky);
    var face = Face(1.0, vec3<f32>(0.0), 0.5);
    let crag_n = normalize(in.life_b.xyz);
    if (ROCKWORK) {
        wall = 1.0;
        wall_share = 1.0;
        face = crag_face(in.life_a.xyz, crag_n, in.life_a.w, in.life_b.w, dpdx(in.life_a.xyz), dpdy(in.life_a.xyz));
    } else if (!DEEP && wall > 0.0) {
        face = wall_face(in.world, n, art.dwx, art.dwy, finish * detail_k, built);
        // Where a wall begins and ends, its own stones say: the furthest out stand in the grass
        // before the rest of the rock does, and the ground lies in between them (as long as the
        // pixels are fine enough to show them, else an even edge).
        let broken = (1.0 - smoothstep(1.5, 5.0, footprint)) * (1.0 - smoothstep(0.25, 1.0, shown.blur));
        let gap = (1.0 - saturate(0.5 + (face.height - 0.5) * 1.8)) * 0.7;
        wall = mix(wall, saturate((wall - gap) / 0.3), broken);
        wall_share = mix(wall_share, saturate((wall_share - gap) / 0.3) , broken);
        face.light = mix(1.0, face.light, 1.0 - smoothstep(0.25, 1.0, shown.blur));
        face.slope *= 1.0 - smoothstep(0.25, 1.0, shown.blur);
    }
    if (far_k > 0.0) {
        n = normalize(n + vec3<f32>(-far_surf.slope.x, 0.0, -far_surf.slope.y) * far_k);
    }
    // The ground's material (see `ground_material`) as the view comes close: by how magnified
    // the art is across the view (seen grazing, as from a unit's own eyes, the ground is near
    // enough to show it, and the anisotropic filter keeps it steady), none past the filter's
    // reach.
    // (On the far land too, judged on its own colours: it has no art of its own.)
    // (`AFAR`: where a pixel spans more of the painting's than that, ground_mesh.rs, nor do the HD surfaces reach as far.)
    var mat_k = 0.0;
    if (!AFAR && !DEEP) {
        mat_k = finish * (1.0 - smoothstep(mix(0.35, 0.55, reborn), mix(1.0, 2.25, reborn), least))
            * (1.0 - smoothstep(6.0, 8.0, art.aniso)) * max(detail_k, shown.far) * (1.0 - wall) * (1.0 - murk) * (1.0 - dry_melt);
    }
    var mat_d = vec4<f32>(0.0);
    var mat_grain = 0.0;
    var mat_smooth = 0.0;
    var mat_check = vec4<f32>(0.0);
    var mat_tint = vec3<f32>(1.0);
    var mat_rough = 0.9;
    var mat_metal = 0.0;
    var mat_ice = 0.0;
    // The painting's colour averaged over a tile's quarter, by which the material is judged; and how much of
    // the ground is turf.
    var seen = painted_albedo;
    var mat_turf = 0.0;
    // How the ground moves in the wind here (perspective camera; see `ground_life`).
    var life = still_ground();
    // How much of the material's relief the pixel still resolves (see `material_detail`).
    var mat_detail_kept = 1.0;
    // Magnified well past its own pixels (the closest zoom, the Archives' stage), TA's paint has
    // no pattern left to keep, only soft blots: Enhanced Classic takes most of Reborn's grain
    // there too, or the ground under a unit is a cloudy smear.
    let grain_style = max(reborn, 0.65 * smoothstep(0.5, 0.15, art.rho));
    // And in Reborn's look the painting's light and shade, a texel of it now many pixels, gives way to
    // the material's own wherever it is magnified: a hillside of rock, a road's gravel, were blots of
    // black and grey as soon as the camera came down to them.
    if (!AFAR && !DEEP && mat_k > 0.0) {
        if (shown.far < 1.0) {
            seen = mix(shown_color(art_soft(shown.px, 3u), shown), painted_albedo, shown.far);
        }
        seen = mix(seen, shore.strand, bare);
        var gm = ground_material(seen, 1.0 - n.y, stony, max(bare, by_shore) * shore_beach(shore.gentle) * smoothstep(-24.0, -4.0, shore.out));
        if (detail_world.flags.y > 0.5) {
            mat_check = vec4<f32>(material_check_colour(gm.a), gm.sure * mat_k);
        }
        mat_k *= max(gm.sure, max(wooded, rubbly)) * (1.0 - pooled);
        // (What lies loose there takes the place of the second material, once there is a good deal of it.)
        let loose = max(wooded, rubbly);
        if (loose > 0.0) {
            let over = select(4u, LITTER, wooded >= rubbly);
            gm.mix_b = select(gm.mix_b * (1.0 - loose / 0.12), smoothstep(0.12, 0.7, loose), loose >= 0.12);
            gm.b = select(gm.b, over, loose >= 0.12);
        }
        if (mat_k > 0.0) {
            // (The second material's mixed in, `material_detail` written once: see `noise_sum`; where they
            // meet, whichever stands higher there: stones out of the turf, turf between the stones.)
            for (var j = 0u; j < select(1u, 2u, gm.mix_b > 0.02); j++) {
                let d = material_detail(select(gm.a, gm.b, j == 1u), in.world.xz, art.dwx.xz, art.dwy.xz);
                if (j == 1u) {
                    let stands = gm.mix_b + (mat_d.w - d.w) * 2.2 * gm.mix_b;
                    gm.mix_b = mix(gm.mix_b, smoothstep(0.2, 0.8, stands), reborn);
                    mat_d = mix(mat_d, d, gm.mix_b);
                } else {
                    mat_d = d;
                }
            }
            let tile_a = MATERIAL_TILE[gm.a];
            mat_detail_kept = 1.0 - smoothstep(tile_a / 48.0, tile_a / 10.0, max(length(art.dwx.xz), length(art.dwy.xz)));
            mat_grain = mix(MATERIAL_GRAIN[gm.a], MATERIAL_GRAIN[gm.b], gm.mix_b);
            mat_smooth = mix(MATERIAL_SMOOTH[gm.a], MATERIAL_SMOOTH[gm.b], gm.mix_b);
            mat_tint = mix(MATERIAL_TINT[gm.a], MATERIAL_TINT[gm.b], gm.mix_b);
            mat_rough = mix(MATERIAL_ROUGHNESS[gm.a], MATERIAL_ROUGHNESS[gm.b], gm.mix_b);
            mat_metal = mix(select(0.0, 0.8, gm.a == 8u), select(0.0, 0.8, gm.b == 8u), gm.mix_b);
            mat_ice = mix(select(0.0, 1.0, gm.a == 6u), select(0.0, 1.0, gm.b == 6u), gm.mix_b);
            mat_turf = mix(select(0.0, 1.0, gm.a == 2u), select(0.0, 1.0, gm.b == 2u), gm.mix_b);
            // (Sooner on grass, sand, earth and snow: all TA drew there is their grain, a net of dark pixels once it is larger
            // than theirs; rock and gravel are drawn stone by stone.)
            let even = max(mat_turf, mix(select(0.0, 1.0, is_fine(gm.a)), select(0.0, 1.0, is_fine(gm.b)), gm.mix_b));
            near = mix(near, reborn * max(smoothstep(0.64, 0.45, seen_rho), along), even);
            // (And on our own maps from any height a part of the way: what their painter wove colours from is all speckle.)
            near = max(near, 0.35 * reborn * (1.0 - detail_world.painted.x));
            // (Less of the painting's under turf, which has its blades, and on our own maps.)
            let covered = mix(0.33, 0.86, max(blotted, 0.4 * max(mat_turf, 1.0 - detail_world.painted.x)));
            mat_smooth = mix(mix(1.0, 0.25, reborn) * mat_smooth, max(mat_smooth, covered), select(near, 0.0, PLATED));
            if (!ROCKWORK && frame.rain.z > 0.0 && mat_k > 0.02) {
                let wind = clamp(length(frame.wind.xy) / 0.8, 0.35, 1.3);
                // (Each material's share of the ground, taken for a mix of two; soil as green as its
                // paint, the dark moss and turf of a meadow taken for bare earth, sways as grass.)
                let tint = sqrt(max(seen, vec3<f32>(0.0)));
                let green = smoothstep(-0.01, 0.04, tint.g - max(tint.r, tint.b));
                let ka = 1.0 - gm.mix_b;
                let kb = gm.mix_b;
                let grass_k = select(0.0, ka, gm.a == 2u) + select(0.0, kb, gm.b == 2u) + green * (select(0.0, ka, gm.a == 1u) + select(0.0, kb, gm.b == 1u));
                let sand_k = select(0.0, ka, gm.a == 0u) + select(0.0, kb, gm.b == 0u);
                let snow_k = select(0.0, ka, gm.a == 5u) + select(0.0, kb, gm.b == 5u);
                var sum = no_life();
                if (grass_k > 0.01) {
                    sum = add_life(sum, grass_life(in.world.xz, footprint, wind), grass_k);
                }
                if (max(sand_k, snow_k) > 0.01) {
                    let h = wind_heading(in.world.xz);
                    if (sand_k > 0.01) {
                        sum = add_life(sum, sand_life(in.world.xz, h, footprint, wind), sand_k);
                    }
                    if (snow_k > 0.01) {
                        sum = add_life(sum, snow_life(in.world.xz, h, footprint, wind), snow_k);
                    }
                }
                life = total_life(sum);
            }
        }
    } else {
        mat_k = 0.0;
    }
    // HD surfaces up close (see `hd_ground`) on the art shown: smooth colour, fine grain,
    // and a relief normal for the relighting below.
    var relief_n = n;
    // (The art averaged over four pixels or so, `art_soft` at mip 2: the HD surfaces' calm and
    // the materials' read it alike, at the same place; looked up once, by whichever asks first.
    // Never negative once looked up.)
    var soft2 = vec3<f32>(-1.0);
    // How speckled the paint is there: a coarser ground, its material's grain as much stronger.
    var speckled = 0.0;
    // (The painting's shapes without its pixels' own grain; below 0 where the HD surfaces do not reach.)
    var drawn_shapes = vec3<f32>(-1.0);
    if (!ROCKWORK && !AFAR && !DEEP && hd > 0.0) {
        let large = smoothstep(0.95, 0.5, art.rho);
        // (Nearer in the painting is looked at through the ground's own relief, a pixel of it this way or that: its
        // shapes, smooth blots by then, have the edges of stones, sand and bark.)
        let g = hd_ground(shown.px + vec2<f32>(mat_d.y, mat_d.z) * select(2.6, 0.0, PLATED) * near * mat_k, large, large * select(mix(0.6 * (1.0 - blotted) * reborn, 1.0, smoothstep(0.42, 0.6, seen_rho)) * (1.0 - low), 1.0, PLATED), select(0.0, close_up, PLATED));
        // (Unwoven, what the paint has of its own is drawn out from what lies round it, as clear as
        // before; where the colour is calmed, the texture comes from the grain below instead:
        // turned up very close, down where the view grazes.)
        soft2 = art_soft(shown.px, 2u);
        // (The paint smoothed, but for where it goes from one thing to another, lighter or darker or of another colour: what
        // the dither does is smaller than that.)
        let fine = sqrt(max(g.soft, vec3<f32>(0.0)));
        let broad = sqrt(max(soft2, vec3<f32>(0.0)));
        let lighter = luminance(fine) - luminance(broad);
        let coloured = fine - broad - lighter;
        let shapes = broad + lighter * smoothstep(0.03, 0.09, abs(lighter)) + coloured * smoothstep(0.07, 0.16, length(coloured));
        drawn_shapes = max(shapes, 0.3 * broad) * max(shapes, 0.3 * broad);
        // (The dither's colours, single pixels of magenta and blue, go; the light and dark of it stays. Nearer, the shapes alone.)
        let hue = drawn_shapes * clamp(luminance(g.color) / max(luminance(drawn_shapes), 1e-4), 0.2, 4.0);
        // (Plating's seams and bolts are as they should be however near: see terrain_plating.rs.)
        let drawn = select(near, 0.0, PLATED);
        // (Enhanced Classic's ground is the painting however near: smooth there, drawn out from what lies round it.)
        let clear = mix(g.color, max(g.soft + (g.soft - soft2) * 0.6, 0.25 * g.soft), close_up * (1.0 - reborn));
        let paint = mix(mix(clear, hue, mix(0.75 * max(reborn, 1.0 - close_up), 1.0, drawn)), drawn_shapes, mix(0.3, 0.8, blotted) * drawn);
        let color_shown = shown_color(paint, shown);
        var color = mix(color_shown, calmed_paint(paint, shown_color(soft2, shown), grazing, reborn), calmed);
        color = weathered(mix(color, shore.strand, bare), weather);
        // Grain as strong as the painted speckle there (smooth painted ground stays smooth);
        // little of it where a material's own shows, and none in Reborn's look, which that covers.
        var micro = vec3<f32>(0.0);
        let own_grain = 1.0 - mix(0.75, 1.0, reborn) * mat_k;
        if (own_grain > 0.02) {
            micro = micro_detail(art_px, art.rho) * g.energy * (1.0 + close * 1.3) * (1.0 - 0.6 * grazing)
                * own_grain * mix(0.3, 0.55, grain_style);
        }
        albedo = mix(albedo, color * (1.0 + micro.x * 0.9), hd);
        // Luminance as height (a bright painted rock face stands out, a dark crack sinks in)
        // plus the grain's own relief, as strong as the relighting of slopes
        // (`terrain_relight`, 0.35 by default); and the material's relief, in place of most of
        // the painted luminance's.
        // (Less where the paint is high-contrast linework, TA's drawn cracks and contour hatching:
        // as grooves lit by the sun they read as a web of scratches.)
        let linework = 1.0 - 0.5 * smoothstep(0.08, 0.2, g.energy);
        let relief = mix(0.75, 1.5 * near, reborn) * linework * hd * clamp(frame.sun_color.a / 0.35, 0.0, 2.0) * (1.0 - mix(0.5, 0.9, near) * mat_k) * (1.0 - wall);
        // (The art's own gradient turned round where the art shown runs backwards, and as
        // subdued as its contrast on the unpainted strip.)
        let slope = g.grad * shown.flip * shown.keep * (1.0 - edge_calm) + micro.yz * 0.15;
        relief_n = normalize(n + vec3<f32>(-slope.x, 0.0, -slope.y) * relief);
        speckled = hd * smoothstep(0.045, 0.14, g.energy) * (1.0 - bare);
    }
    if (!AFAR && !DEEP && mat_k > 0.0) {
        // The material's own grain takes the place of the dither's: the colour from the paint
        // averaged over four art pixels or so (the dither's rainbow gone), its light and shade
        // (and the rain's darkening) evened out only as much as the material calls for; its
        // relief lit as the slopes are (`terrain_relight`).
        var calm = painted_albedo;
        if (shown.far < 1.0) {
            if (soft2.x < 0.0) {
                soft2 = art_soft(shown.px, 2u);
            }
            let drawn = select(soft2, drawn_shapes, drawn_shapes.x >= 0.0);
            calm = mix(shown_color(mix(drawn, soft2, max(max(blown_up, near * mat_turf), 1.0 - reborn)), shown), painted_albedo, shown.far);
            // (Magnified, from further round: the strokes TA drew its boulders and cracks with are smudges
            // of soot and chalk that close, its sand's dither blots of pink and olive, and stone and sand
            // have their own. A meadow keeps more of its patches.)
            calm = mix(calm, seen, mix(0.85 * blown_up, 0.3 * near, mat_turf));
        }
        calm = weathered(mix(calm, shore.strand, bare), weather);
        let calm_l = max(luminance(calm), 1e-3);
        let l = mix(luminance(albedo), calm_l, mat_k * mat_smooth * mix(0.15, 1.0, reborn));
        albedo = mix(albedo, calm / calm_l * l, mat_k * mix(0.12, 0.85, reborn));
        // Preserve the map's broad hue/value patterns and every strategic marking. The
        // physical finish only calms extreme pigments and supplies modest material tint.
        let physical = mix(vec3<f32>(luminance(albedo)), albedo, 0.87) * mat_tint;
        let preserved_value = physical * luminance(albedo) / max(luminance(physical), 1e-3);
        albedo = mix(albedo, preserved_value, reborn * mat_k * 0.72);
        albedo *= max(1.0 + mat_d.x * mat_grain * mat_k * mix(0.16, 0.76, grain_style) * mix(1.0 - 0.8 * speckled * reborn, 1.0 + 0.7 * speckled, max(near, 1.0 - reborn)) * (1.0 + mix(0.9, 0.45, blotted) * near), 0.12);
        albedo *= 1.0 - max(mat_d.w, 0.0) * reborn * mat_k * 0.15;
        let lit = clamp(frame.sun_color.a / 0.35, 0.0, 2.0);
        relief_n = normalize(relief_n + vec3<f32>(-mat_d.y, 0.0, -mat_d.z) * mat_k * lit * mix(0.45, 0.88, grain_style) * (1.0 - 0.8 * speckled * reborn * (1.0 - near)));
        // The ground in the wind: its blades and grains lighten and darken, what blows over it
        // covers the paint, and its tilt catches the sun. (Nothing in the water's reflection or
        // on an airless world; less in Enhanced Classic, which keeps the painted finish.)
        let moving = frame.rain.z * (1.0 - frame.celestial.w) * mix(0.55, 1.0, reborn) * mat_k;
        albedo *= mix(1.0, life.shade, moving);
        albedo = mix(albedo, albedo * life.tone, life.cover * moving);
        relief_n = normalize(relief_n + vec3<f32>(-life.tilt.x, 0.0, -life.tilt.y) * moving * lit);
    }
    if (pooled > 0.0) {
        // (Water has no grain: a pool's colour, not its paint's speckle nor the turf's blades. TA painted it
        // the blue of its sea: here that is the sky it mirrors, over its own dark water, darker out in the
        // middle, with the mud of its bed showing by the edge.)
        let out = sea_hued(art_broad(shown.px, 4.5));
        let water = weathered(shown_color(art_soft(shown.px, 3u), shown), weather);
        let murk = mix(vec3<f32>(0.75, 0.68, 0.4) * luminance(water), water * vec3<f32>(0.5, 0.75, 0.7), smoothstep(0.1, 0.6, out));
        albedo = mix(albedo, murk * mix(0.62, 0.34, smoothstep(0.25, 0.9, out)), pooled);
        relief_n = normalize(mix(relief_n, n, pooled));
    }
    // The world's broad look (Reborn; see `macro_ground`) over its open ground: none on
    // features, roads, markings and hills painted on it, on walls or under the water; and a
    // quiet physical palette (each world's desaturation). Enhanced Classic retains all of the
    // installed painting's original pigments.
    if (reborn > 0.0) {
        // (Past 64 units out, all of it: the art's plain ground is the map's.)
        // (And plating has no features painted on it: soot and rust lie over all of it.)
        var plain = 1.0;
        if (beyond < 64.0 && !PLATED) {
            plain = mix(lies.x, 1.0, smoothstep(0.0, 64.0, beyond));
        }
        let open = reborn * select(plain, 0.0, mirror) * smoothstep(0.55, 0.8, n.y)
            * (1.0 - smoothstep(0.0, 3.0, depth)) * (1.0 - smoothstep(1500.0, 4000.0, beyond));
        if (!DEEP && open > 0.0 && !mirror) {
            albedo = mix(albedo, macro_ground(albedo, in.world.xz, footprint, beyond), open);
        }
        albedo = mix(albedo, vec3<f32>(luminance(albedo)), reborn * detail_world.look[4].x);
        albedo = wood_floor(albedo, wooded);
        albedo = mix(albedo, vec3<f32>(luminance(albedo)) * vec3<f32>(1.03, 1.0, 0.95), 0.45 * rubbly);
    }
    // A low shore seen nearly level: TA painted an island's outline at its rim, so the dry bank
    // below it carries painted sea, magnified down the bank into a band of blue. It shows the
    // painted beach instead, going darker and glossier towards the water. (Fading out past the
    // map's edge as the swash's foam does, and darker only by the waterline: Coast To Coast's
    // beach plains lie a unit or two above the sea far from it, and were darkened to a straight
    // line 64 units past the edge, the mirrored plain beyond it as painted.)
    var shore_wet = 0.0;
    if (bank_here) {
        let bank = low_view(in.world) * (1.0 - smoothstep(5.0, 8.0, above)) * (1.0 - smoothstep(16.0, 64.0, in_beyond));
        if (bank > 0.0) {
            let soft = art_soft(shown.px, 1u);
            let grain = clamp(luminance(albedo) / max(luminance(soft), 1e-3), 0.75, 1.25);
            let sand = frame.shore_land.rgb * frame.shore_land.rgb;
            albedo = mix(albedo, sand * grain, painted_sea_likeness(soft) * bank);
            let by_water = 1.0 - smoothstep(8.0, 24.0, -waterline);
            shore_wet = (1.0 - smoothstep(0.0, 2.5, above)) * by_water * bank;
            albedo *= mix(1.0, 0.6, shore_wet);
        }
    }
    // The swash wets a beach a few units up from the water (perspective camera; TA's own camera
    // keeps the art as painted): darker sand, glossier, its upper edge wandering along the coast.
    // Only on gentle beaches low over the sea, and not where the art paints sea (the water's).
    if (beach_here) {
        let inland = -waterline;
        // (Further up than the swash's foam runs, which covers its first few units.)
        let reach = 8.0 + 5.0 * noise_seen(in.world.xz / 23.0 + vec2<f32>(4.3, 1.1));
        let beach = foam_beach(length(slope));
        let sea = select(0.0, painted_sea_likeness(painted_albedo), frame.shore_land.a > 0.0);
        let soaked = (1.0 - smoothstep(reach * 0.4, reach, inland)) * (1.0 - smoothstep(1.5, 3.0, above)) * beach * (1.0 - sea);
        albedo *= mix(1.0, 0.64, soaked);
        shore_wet = max(shore_wet, soaked);
    }
    if (mat_check.a > 0.0) {
        albedo = mix(vec3<f32>(luminance(albedo)), mat_check.rgb, mat_check.a);
    }

    // How much of it is a lamp's, on plating and in space (not on the sides TA's camera had edge-on, down which the paint
    // is drawn out).
    var lamp = 0.0;
    if ((PLATED || SPACE) && beyond_on()) {
        lamp = lamp_of(painted_albedo) * smoothstep(0.1, 0.3, painted);
        // (Nor on a rock's side below a deck, where the picture shows what hangs under that.)
        if (SPACE && !built) {
            lamp *= 1.0 - wall;
        }
    }

    // Walls: the world's wall material in the ground's colours around, the paint's own light
    // and smears gone (the art averaged over 16 px or so, much less saturated on most worlds,
    // at least three quarters as light as the ground of the region on most worlds: TA painted
    // the faces towards its camera dark, `world_wall_lift`); on a face TA did paint, its painted
    // detail without its shade.
    // Enhanced Classic keeps more of its paint where it painted the face.
    var wall_k = 0.0;
    if (!DEEP && wall > 0.0) {
        let about = shown_color(art_broad(shown.px, 4.5 + shown.blur), shown);
        // (Nor does the sea TA painted over a shore's slope stand on it.)
        let around = shown_color(art_broad(shown.px, 6.0), shown);
        let sea_there = max(sea_painted, select(0.0, smoothstep(0.04, 0.2, max(sea_hued(about), sea_hued(around))) * shore.known, sea_near));
        let wide = mix(about, shore.strand, sea_there);
        let region = shown_color(art_broad(shown.px, 8.0), shown);
        // The ground that lies on its ledges: what is painted round it, not the sea by it.
        var ground = mix(around, shore.strand, sea_there);
        let m = select(wall_material(), 8u, built);
        let keep = detail_world.flags.z;
        var base = mix(vec3<f32>(luminance(wide)), wide, keep) * MATERIAL_TINT[m];
        // (Where TA painted a whole slope near black, its shade, the region is no guide: as
        // light, then, as the map's ground is on average (perspective camera), in the wall
        // material's own tint where scaling the paint up cannot get there, and as much of the
        // ground's average hue as the walls keep of its colour beyond most worlds' (a red
        // world's crater walls red-brown, not grey).)
        let average = frame.ground_bounce.rgb / max(frame.sun_color.rgb * frame.sun_dir.w * max(frame.sun_dir.y, 0.0) + frame.ambient.rgb, vec3<f32>(1e-3));
        let want = detail_world.flags.w * max(luminance(region), luminance(average) * frame.ground_bounce.a);
        ground = mix(ground, average, max(painted_sea_likeness(ground) * frame.shore_land.a, 0.35 * frame.ground_bounce.a));
        base *= clamp(want / max(luminance(base), 1e-3), 1.0, 2.2);
        let hue = mix(vec3<f32>(1.0), average / max(luminance(average), 1e-4), saturate((keep - 0.4) / 0.6) * frame.ground_bounce.a);
        base = mix(MATERIAL_TINT[m] * hue * want, base, smoothstep(0.35, 0.8, luminance(base) / max(want, 1e-3)));
        let own = smoothstep(0.55, 0.8, painted);
        if (!ROCKWORK && own > 0.0) {
            let detail = clamp(luminance(art_sample(shown.px, lod, 0.0)) / max(luminance(art_soft(shown.px, 3u)), 1e-3), 0.6, 1.5);
            base *= mix(1.0, detail, mix(0.7, 0.35, reborn) * own * (1.0 - 0.8 * blown_up));
        }
        // (Where TA's painting is good for the slope, its colours a little calmed.)
        if (turned < 1.0) {
            var paint = mix(shown_color(art_broad(shown.px, mix(2.5, 4.0, blown_up)), shown), shore.strand, sea_there);
            if (ROCKWORK) {
                // (Its hue, not its light and shade: those were the smooth slope's.)
                paint *= clamp(want / max(luminance(paint), 1e-3), 0.7, 2.2);
            }
            base = mix(mix(vec3<f32>(luminance(paint)), paint, 0.85), base, turned);
        }
        var crag_ledge = 1.0;
        if (ROCKWORK) {
            crag_ledge = crag_cover(in.life_a.xyz);
        }
        let rock = wall_surface(select(n, crag_n, ROCKWORK), base, face, ground, select(detail_world.walls.w, 0.0, built) * crag_ledge, reborn);
        wall_k = wall_share * (1.0 - murk);
        // (The lamps in a hull's sides stay where they are painted.)
        wall_k *= 1.0 - lamp;
        albedo = mix(albedo, rock.color, wall_k);
        relief_n = normalize(mix(relief_n, rock.normal, wall_k));
    }

    // TA's art shows each place as its camera saw it from the south: dry ground that camera never
    // saw (the far side of a hill, turned away from it) only gets what lay in front of it in the
    // picture, on a pool's far shore the pool itself. Painted sea there (as first read, before
    // the detail and the rock above re-read the art; near the sea, paint darker than the sea's
    // too: the pool's darkest water, the shadowed rim TA painted along its banks) gives way to
    // what is painted where the ground stands (its art at sea level's offset: the bank or the
    // hillside), or failing that the painted beach's colour, keeping the light and shade the
    // detail gave it.
    // (At any height over the sea, and so in the shader of ground with none near as well.)
    if (!DEEP && frame.water.w > 0.5 && frame.shore_land.a > 0.0 && depth < -1.0 && in_beyond <= 0.0) {
        let unseen = 1.0 - smoothstep(0.7, 0.95, n0.y + 0.5 * n0.z);
        let sea_light = max(luminance(frame.shore_water.rgb * frame.shore_water.rgb), 1e-4);
        // (Not by the melt: a lava world's banks are dark basalt. How near the sea, only where
        // it is asked.)
        let rimmed = select(unseen, 0.0, lava_world());
        var near = 0.0;
        var rim = (1.0 - smoothstep(0.35, 0.7, luminance(painted_albedo) / sea_light)) * rimmed;
        if (rim > 0.0) {
            near = smoothstep(0.1, 0.4, sea_fraction(in.world.xz, 3.0));
            rim *= near;
        }
        let wrong = unseen * max(painted_sea_likeness(painted_albedo), rim) * smoothstep(-1.0, -4.0, depth);
        if (wrong > 0.0) {
            let stand = art_broad(art_px + vec2<f32>(0.0, (in.world.y - frame.world.y) * 0.5), max(lod, 2.0));
            let beach = frame.shore_land.rgb * frame.shore_land.rgb;
            let tone = clamp(luminance(albedo) / max(luminance(painted_albedo), 1e-3), 0.5, 1.6);
            var stand_rim = (1.0 - smoothstep(0.35, 0.7, luminance(stand) / sea_light)) * rimmed;
            if (stand_rim > 0.0 && rim <= 0.0) {
                near = smoothstep(0.1, 0.4, sea_fraction(in.world.xz, 3.0));
            }
            stand_rim *= near;
            albedo = mix(albedo, mix(stand, beach, max(painted_sea_likeness(stand), stand_rim)) * tone, wrong);
        }
    }

    // Ground deep under the sea painted as land (perspective camera): the same, under the water.
    // A beach's steep bank into the deep is painted with what lies above it in the picture (the
    // beach, the bank's face) dozens of units down, and through the water it was a pale sheet
    // over the sea, ending where the painting's sea began. Below the depth of TA's painted
    // shallows it takes the painted sea's colour, as the ground beyond the map does.
    if (water_on && beyond_on() && !molten() && frame.beyond_sea.a > 0.0 && in_beyond <= 0.0 && depth > 12.0) {
        albedo = mix(albedo, frame.beyond_sea.rgb, (1.0 - painted_water(painted_albedo)) * smoothstep(12.0, 30.0, depth));
    }

    // The strand, wet as far up as the waves reach, and on under the water, where its sand is the
    // shelf's (see `shelf_bed`; further out the water's shader draws that).
    if (strand_here && shore.known > 0.0 && shore.out > -22.0) {
        // (Far out, and far down, as the deep's bed, below: further than that no shore is asked for.)
        let deep = max(smoothstep(80.0, 124.0, shore.out), smoothstep(0.6 * SHELF_BED, SHELF_BED, depth));
        let beach = mix(shore_beach(shore.gentle), 0.5, deep);
        let top = -RUN_UP * shore.gentle;
        var n = vec2<f32>(0.0);
        if (tide.still < 4.0) {
            n = vec2<f32>(noise_seen(in.world.xz / 23.0 + vec2<f32>(4.3, 1.1)), noise_seen(in.world.xz / 4.3));
        }
        let soak = mix(3.0, 4.0 + 9.0 * saturate(0.45 + 2.2 * n.x), beach);
        let soaked = smoothstep(top - soak, top - 0.35 * soak, tide.still + 2.5 * n.y * beach) * drawn_here;
        // (And wherever the strand already took the paint's place, above: that lies under water.)
        let bed = step(0.0, shore.out) * max(by_shore, sea_painted) * smoothstep(0.0, 3.0, shore.out + 3.0 * beach) * shore.known;
        if (bed > 0.0) {
            let sand = mix(shelf_bed(in.world.xz, shore.strand, tide.still), albedo, by_shore * beach) * shelf_clear(seen_depth);
            albedo = mix(albedo, sand, bed);
            relief_n = normalize(mix(relief_n, vec3<f32>(0.0, 1.0, 0.0), 0.8 * bed));
            wall_k *= 1.0 - bed;
        }
        albedo *= mix(1.0, wet_strand(beach, mix(tide.still, 26.0, deep)), soaked);
        // (Where a wave ran and drained away the sand shines; not under the water, which does.)
        shore_wet = max(shore_wet, soaked * mix(0.5, 1.6, smoothstep(top - 1.0, top + 2.0, tide.still) * beach) * (1.0 - smoothstep(0.5, 2.0, depth)) * (1.0 - smoothstep(60.0, 120.0, shore.out)));
    } else if (shores && !strand_here && depth > 0.0 && in_beyond * 0.45 < FAR_FULL) {
        // (As dark there as the strand's bed is far out.)
        albedo *= wet_strand(0.5, 26.0);
    }

    // The world's colour grade (Reborn, see `world_graded` in common.wgsl), over the ground's
    // whole palette: open ground, the features and markings painted on it, walls and banks alike.
    albedo = world_graded(albedo);

    // Plating (see terrain_plating.rs): how much of it is bare steel here, by its colour, rather than
    // rust or a marking; the lighter, the cleaner, and the better polished.
    var steel = 0.0;
    if (PLATED) {
        let shade = luminance(albedo);
        steel = (1.0 - smoothstep(0.35, 0.95, (albedo.r - albedo.b) / max(shade, 1e-3))) * (1.0 - wall) * (1.0 - murk) * detail_k * finish;
        mat_metal = 0.8 * steel;
        mat_rough = mix(0.85, mix(0.55, 0.36, smoothstep(0.03, 0.2, shade)), steel);
        mat_k = max(mat_k, steel);
    }

    // The art already contains painted lighting for a flat surface lit from above. Re-light
    // relative to that: flat ground is unchanged, slopes facing the sun brighten, slopes
    // facing away darken, and dynamic shadows are added.
    let l = frame.sun_dir.xyz;
    let ndl = max(dot(relief_n, l), 0.0);
    let flat_ndl = max(l.y, 0.2);
    // (Capped: slopes facing a sun low in the sky would otherwise glare.)
    // (Under water the light reaching the bed is diffused by the water and the waves above it:
    // its slopes stand out less, the deeper it lies.)
    let relight = min(1.0 + frame.sun_color.a * (ndl - flat_ndl) / flat_ndl * (1.0 - 0.8 * murk), 1.7);
    // (No models stand far beyond the map, but the relief's long shadows run on over the ground
    // there; the clouds' shadows reach the horizon.) Ray traced where the depth prepass saw this
    // very ground (raytrace.rs).
    let rt = rt_visibility(in.clip);
    var shadow = 1.0;
    // (Where the light falls on it: a crag stands out of the hill whose colours it has.)
    let stands = select(in.world, in.life_a.xyz, ROCKWORK);
    let faces = select(n, crag_n, ROCKWORK);
    if (rt.traced) {
        shadow = min(mix(1.0, rt.sun, frame.screen.w), terrain_sunlight(stands));
        // (The 3D trees and rocks are not traced: their shadows have a map of their own.)
        if (in_beyond < 96.0) {
            shadow = min(shadow, rt_feature_shadow(stands, faces));
        }
    } else if (in_beyond < 96.0) {
        shadow = shadow_factor(stands, faces);
    } else {
        shadow = terrain_sunlight(in.world);
    }
    if (frame.clouds.x > 0.0) {
        shadow *= cloud_light(stands);
    }
    // (The deeper the bed, the more the water scatters the light into its shadows.)
    shadow = mix(shadow, 1.0, 0.6 * murk);
    // A face turned away from the light gets none of it directly (what light it keeps is the
    // relight's low end: the sky's, and TA painted it dark): a ridge's or a cloud's shadow, or
    // its own in the shadow map, cannot darken it a second time, which crushed such faces to
    // black. (Highlights keep `shadow`.)
    let shaded = mix(1.0, shadow, smoothstep(0.0, 0.05, dot(n, l)));
    // Nor is shade TA painted near black darkened much more by the relighting (as the
    // occlusion below spares painted shadows).
    var relit = max(relight, 0.35);
    if (relit < 1.0) {
        relit = mix(1.0, relit, mix(0.4, 1.0, smoothstep(0.004, 0.035, luminance(albedo))));
    }
    var sun = relit * mix(shadow_fill(), vec3<f32>(1.0), shaded);
    if (wall_k > 0.0) {
        // (The painted ground's light is relative to TA's flat painted lighting; a wall sees
        // the sun as it falls on it, the half of the sky it faces and the ground below it,
        // as light as the map's ground is on average.)
        let fill = shade_fill();
        let sky_view = 0.5 + 0.5 * relief_n.y;
        let ground = frame.ground_bounce.rgb / max(frame.sun_color.rgb * frame.sun_dir.w * max(l.y, 0.0) + frame.ambient.rgb, vec3<f32>(1e-3));
        let deep = sky_in_shadow(ndl, shadow);
        let wall_light = (vec3<f32>(1.0) - fill) * min(ndl / flat_ndl, 1.7) * shadow + fill * sky_view * deep + ground * (0.5 - 0.5 * relief_n.y) * frame.ground_bounce.w;
        sun = mix(sun, wall_light, select(wall_k * turned, 1.0, ROCKWORK));
    }
    sun *= frame.sun_dir.w;
    // Caustics redistribute sunlight (brighter filaments, dimmer cells; same average): light,
    // not paint, so on a saturated bed (Gods of War's lilac) they are paler than it.
    let caustic_k = caustic * 0.9 * shadow * saturate(l.y * 1.5);
    let albedo_sun = max(albedo + mix(albedo, vec3<f32>(luminance(albedo)), 0.4) * caustic_k, vec3<f32>(0.0));
    // Dynamic point lights add to the painted lighting. The time of day colours the light on
    // the painted ground, and at night the sky adds its own (both nothing by TA's light).
    // (Up close they catch the relief of the ground; with ray tracing what stands in the way
    // of the brightest shadows it.)
    // (Bare steel catches their glint as well.)
    let eye = view_dir(stands);
    let lights = point_lights_eval(stands, relief_n, eye, select(0.0, 22.0, steel > 0.0));
    let point = lights.diffuse * rt.point;
    let sunlit = sun * frame.daylight.rgb;
    var lit = albedo_sun * sunlit + albedo * (frame.night.rgb + point);
    // Ambient occlusion (perspective camera): the relief's creases, and whatever stands on the
    // ground around. The art has its lighting painted in, so the relief's occlusion acts less
    // on art that is already dark (painted shadows are not darkened twice); what stands on the
    // ground is not in the painting, so its occlusion acts in full.
    var ao = contact_occlusion(in.world.xz) * rt.ao;
    if (frame.ao.x > 0.0) {
        let painted_light = smoothstep(0.012, 0.12, luminance(albedo));
        var relief = terrain_occlusion(in.world.xz, 0.0);
        if (beyond > 0.0) {
            relief = mix(1.0, terrain_occlusion(shown.at, 0.0), detail_k);
        }
        ao *= mix(1.0, relief, frame.ao.x * mix(0.3, 1.0, painted_light) * (1.0 - 0.5 * wall_k));
    }
    if (ao < 1.0) {
        lit = (albedo_sun * sunlit + albedo * frame.night.rgb) * ao + albedo * point * (0.5 + 0.5 * ao);
    }
    if (PLATED || SPACE) {
        // The hull's lamps shine by themselves, by day as well, and at night as bright as then.
        lit += painted_albedo * lamp * mix(0.45, 1.5, frame.night.a) * (1.0 - murk);
    }
    // Dry surfaces have material response too: broad metal reflections, a restrained ice
    // sheen, and faint dielectric highlights. Finite-width lobes and filtered relief keep
    // this stable during camera movement; no random bright glitter is added to the terrain.
    // (Reflections are taken about a normal bent just enough to face the eye: a facet of the
    // relief turned away from it shows nothing of the sky, it is hidden behind the bumps in front.
    // Without that, every such facet mirrored the sky at full Fresnel, a field of bright specks.)
    var sheet = relief_n;
    if (steel > 0.0) {
        // (Sheet metal is never quite flat: the sheen lies on it in broad, soft patches.)
        let buckled = noise_d(in.world.xz / 27.0).yz * 0.05 * steel;
        sheet += vec3<f32>(buckled.x, 0.0, buckled.y);
    }
    let spec_n = normalize(sheet + eye * max(0.08 - dot(sheet, eye), 0.0));
    if ((PLATED || !(AFAR || DEEP)) && reborn * mat_k > 0.0 && depth <= 0.5) {
        let v = eye;
        let h = normalize(v + frame.sun_dir.xyz);
        // (Relief the pixel no longer resolves roughens the surface instead.)
        let rough = clamp(mat_rough + 0.25 * (1.0 - mat_detail_kept) + 0.1 * abs(mat_d.x), 0.26, 1.0);
        // (Plating's highlight is that of its roughness, tight on clean steel: a broad one lay over the
        // whole view as a veil. And steel mirrors more of the light than its dark paint says.)
        let alpha = rough * rough;
        let exponent = select(mix(72.0, 5.0, alpha), 2.0 / (alpha * alpha) - 2.0, PLATED);
        let f0 = mix(vec3<f32>(0.025), clamp(albedo * select(1.0, 1.1, PLATED), vec3<f32>(0.05), vec3<f32>(0.55)), mat_metal);
        // Bounded: a rough surface's Fresnel rises to no more than its smoothness at grazing
        // (Schlick, roughness-aware), masked by its own bumps (Smith-Schlick); the plain's own
        // grazing sheen from its broad normal.
        let nv = max(dot(spec_n, v), 1e-3);
        let kg = rough * rough * 0.5;
        let g1 = nv / (nv * (1.0 - kg) + kg);
        let f_rough = f0 + (max(vec3<f32>(1.0 - rough), f0) - f0) * pow(saturate(1.0 - nv), 5.0);
        // (Masked too: rough ground does not glow along its crests, where it turns edge-on.)
        let nvp = max(dot(n, v), 1e-3);
        let f_plain = (f0 + (vec3<f32>(1.0) - f0) * pow(saturate(1.0 - nvp), 5.0)) * (nvp / (nvp * (1.0 - kg) + kg));
        let env_f = mix(f_plain, f_rough * g1, saturate(mat_metal / 0.8));
        let environment = wet_sky(reflect(-v, spec_n));
        let lobe = pow(saturate(dot(spec_n, h)), exponent) * (exponent + 2.0) / 30.0 * saturate(dot(spec_n, frame.sun_dir.xyz)) * g1;
        let sheen = env_f * environment * ao * (0.08 + mat_metal * 0.22 + mat_ice * 0.08)
            + f_rough * frame.sun_color.rgb * frame.sun_dir.w * shadow * lobe * (1.0 - rough * 0.5);
        lit = lit * (1.0 - mat_metal * 0.08 * mat_k) + (sheen + lights.specular * rt.point * f0 * 1.6 * steel) * reborn * mat_k;
    }
    // Beyond the map, ground standing out of the water where the water pass draws sea (where the
    // mesh's triangles cut its per-pixel shoreline) is drawn as the water is there: painted as
    // the sea (see `ground_albedo`) and mirroring the sky, as flat as a puddle. (Painted sea alone,
    // seen from low over the sea, was dark wedges sticking out of the banks and dark hairlines
    // across the bright, sky-mirroring water near the horizon.)
    // So too the flats the water leaves dry there under its level (the coast's band, see
    // `skirt_height`), wet sand, as the view grazes them: from low over the sea, seen edge-on as
    // the sea round them mirrors the haze, each far island's flats were a dark line across it.
    // (Not on the far land's: its band lies under the water a vertex spacing or two inland, wide
    // flats that gleamed like the sea round the land standing out of them.)
    var awash = 0.0;
    if (water_on && !molten() && beyond > 0.0) {
        let standing = smoothstep(0.5, 2.0, water_depth) * (1.0 - smoothstep(-0.25, 0.25, depth));
        let flats = smoothstep(-0.5, 0.0, -water_depth) * smoothstep(0.0, 0.25, depth) * (1.0 - smoothstep(0.02, 0.06, view_dir(in.world).y))
            * (1.0 - shown.far);
        awash = max(standing, flats);
        puddle = max(puddle, awash);
    }
    // Wet ground gleams with the sky; puddles mirror it, rain rings spreading over them, and
    // catch the sun.
    pooled *= smoothstep(0.95, 0.985, n.y);
    puddle = max(puddle, pooled);
    let gleam = max(max(wet, shore_wet * 0.3), max(awash, pooled));
    if (!DEEP && gleam > 0.0) {
        let v = view_dir(in.world);
        var rip = rain_ripples(in.world.xz, t, frame.rain.y, footprint);
        if (pooled > 0.0) {
            rip += pool_ripples(in.world.xz, t, footprint) * pooled;
        }
        // (The rings' ripples too fine for the pixels blur the puddle's mirror and its glint
        // instead: a soft sheen, not single white pixels.)
        let alpha2 = 0.00125 + rain_roughness(frame.rain.y, footprint) * puddle;
        let sharpness = 0.5 / alpha2;
        // (A film of water evens out the relief's bumps; the puddles are flat but for the rings.)
        let film = normalize(mix(spec_n, n, 0.75 * smoothstep(0.0, 0.6, gleam)));
        let nn = normalize(mix(film, normalize(vec3<f32>(-rip.x, 1.0, -rip.y)), puddle));
        let r = reflect(-v, nn);
        // (A pool shows a little more of the sky than water does, so that it reads as water from above.)
        let f0 = mix(mix(0.02, 0.05, puddle), 0.13, pooled);
        let wet_rough = mix(0.55, 0.0, puddle);
        // (Masked by its own bumps, Smith-Schlick: soaked earth and grass do not mirror the sky at
        // grazing, where a crest turns edge-on, or every crest would glow like a pane of frosted
        // glass; standing water does.)
        let nv = max(dot(nn, v), 1e-3);
        let kg = wet_rough * wet_rough * 0.5;
        let masking = nv / (nv * (1.0 - kg) + kg);
        let fres = (f0 + (max(1.0 - wet_rough, f0) - f0) * pow(saturate(1.0 - nv), 5.0)) * masking;
        let gloss = mix(0.45 * gleam, 1.0, puddle);
        // (Under the rain's cloud the sun has no disc for them to mirror: its glint fades while
        // it rains, or, spread by the rings over the whole puddle, it laid a flat pale sheet on
        // it; the puddles mirror the grey sky.)
        let glint = frame.sun_color.rgb * frame.sun_dir.w * pow(saturate(dot(r, frame.sun_dir.xyz)), sharpness) * 5.0 * (sharpness + 1.0) / 401.0 * shadow * puddle * (1.0 - 0.85 * frame.rain.y);
        // Fires, explosions and lamps shine in the wet ground: long, bright reflections on the
        // puddles, broad sheens on the soaked earth.
        let mirrored = point_lights_eval(in.world, nn, v, mix(30.0, min(400.0, 2.0 / alpha2), puddle)).specular * mix(0.6, 3.0, puddle) * gleam;
        // Ray traced: the units standing around mirrored in the puddles (a little wobbled by
        // the rain rings), dimly in the soaked earth.
        var sky = wet_sky(r);
        let traced = rt_reflection(in.clip + vec4<f32>(rip * 6.0 * puddle, 0.0, 0.0));
        sky = mix(sky, traced.rgb, traced.a * mix(0.2, 1.0, puddle));
        lit = mix(lit, sky, saturate(fres * gloss)) + glint + mirrored;
    }
    if (foam.x > 0.0) {
        lit = mix(lit, foam_color(shadow, point, foam.y) * mix(1.0, ao, 0.8), foam.x);
    }
    // Lava worlds: the melt lights up the rock around it (its own surface glows in the water
    // pass, so the painted melt below the surface is left alone). Beyond the map the melt
    // nearby is the mirrored ground's.
    if (molten() && water_on && frame.shore_land.a > 0.0 && depth > -80.0 && depth < 1.0) {
        var near = painted_water(art_broad(shown.px, 5.5));
        var around = painted_water(art_broad(shown.px, 7.0));
        if (beyond > 0.0) {
            let w = beyond_wet_from(beyond_ground_from(shown.at, in.world.xz, beyond, shown.far, false).y, in.world.xz, beyond);
            near = mix(near, smoothstep(0.2, 0.6, w), beyond_coast_mix(beyond));
            around = mix(around, w, beyond_coast_mix(beyond));
        }
        lit += albedo * lava_glow(near, around * smoothstep(-80.0, -24.0, depth), t) * (1.0 - dry_melt);
        // (And right beside it the rock itself is red hot.)
        let beside = painted_water(art_broad(shown.px, 3.5));
        lit += lava_heat_color(0.2) * beside * beside * 0.3 * smoothstep(-12.0, -2.0, depth) * (1.0 - dry_melt) * reborn;
    }
    // (Not on walls: melt does not stand on a cliff, whatever the paint stretched up it says.)
    let melt_here = dry_melt * (1.0 - wall);
    if (melt_here > 0.0) {
        // (Its surface at the lava's level on the same line of sight, as the water pass would
        // draw it there: the two meet at the waterline without a seam.)
        let v = view_dir(in.world);
        let at = vec3<f32>(in.world.xz + v.xz * (depth / max(v.y, 0.05)), frame.world.y).xzy;
        // (The art coordinate's change across a pixel: the ground's, (x, z - y/2).)
        let rim = lava_rim(shown.px, art.dwx.xz - vec2<f32>(0.0, 0.5 * art.dwx.y), art.dwy.xz - vec2<f32>(0.0, 0.5 * art.dwy.y));
        let layer = lava_layer(at, shore_distance(at.xz), melt_here, rim * (1.0 - wall), shadow, footprint, t);
        lit = lit * (1.0 - layer.a) + layer.rgb;
    }

    // Map overlays (a player's map view, the editor's height map): over the lit ground on the
    // map itself; beyond it the ground greys out, so the overlay ends where the map does.
    if (frame.detail.z > 0.5) {
        if (in_beyond <= 0.0) {
            lit = map_overlay_color(lit, in.world, art.footprint);
        } else {
            lit = mix(lit, vec3<f32>(luminance(lit) * 0.4), 0.75);
        }
    }

    // Terrain whose art coordinate falls outside the painted image (the strip TA could never
    // scroll to, and beyond the map edges) fades into darkness, unless the world continues
    // beyond the map (the albedo then continues too).
    var faded = lit;
    if (!beyond_on()) {
        faded = mix(frame.fog.rgb * 0.08, lit, art_edge_fade(in.art_px));
    }
    if (in_beyond > 0.0) {
        let f = beyond_fog(in.world, in_beyond);
        let edge = shelf(in.world.xz, in_beyond);
        return vec4<f32>(mix(fog_of_war(faded, in.world), fog_color_at(in.world), f) * edge.y, edge.x);
    }
    return vec4<f32>(apply_fog(faded, stands), 1.0);
}
