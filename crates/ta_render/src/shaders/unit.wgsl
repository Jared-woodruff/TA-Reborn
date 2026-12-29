// 3DO models (units, 3D features, debris).

struct Affine {
    r0: vec4<f32>,
    r1: vec4<f32>,
    r2: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> pieces: array<Affine>;
@group(1) @binding(1) var textures: texture_2d_array<f32>;
@group(1) @binding(2) var tex_sampler: sampler;
// Reborn's paint and finish (normal XY, roughness, metallic) for every layer (remaster.rs).
@group(1) @binding(3) var reborn_textures: texture_2d_array<f32>;
@group(1) @binding(4) var reborn_physical: texture_2d_array<f32>;
@group(1) @binding(5) var skin_textures: texture_2d_array<f32>;
@group(1) @binding(6) var enemy_skin_textures: texture_2d_array<f32>;
// The skins' liveries (livery.wgsl): the own bank's and the enemy bank's.
@group(1) @binding(7) var<uniform> liveries: Liveries;
// The paint's second bank (model.rs `TEXTURE_BANKS`: a mod's models may name more textures than
// one array holds): its layers are numbered on from SECOND_BANK, the first bank's count (0: one
// bank, and these are stand-ins nothing samples).
@group(1) @binding(8) var textures_2: texture_2d_array<f32>;
@group(1) @binding(9) var reborn_textures_2: texture_2d_array<f32>;
@group(1) @binding(10) var reborn_physical_2: texture_2d_array<f32>;
override SECOND_BANK: u32 = 0u;
// The paint of models with surfaces of their own (model/surfaced.rs): three textures a material
// (its colour, its specular and team colour, its normals), each a layer of the array of 512
// texels a side or of the fine one of 1024, and where each material's are (three words a
// material: a layer, the top bit set for the fine array's; u32's largest where they are not read
// yet: the faces in their colour on average).
@group(1) @binding(11) var surface_paint: texture_2d_array<f32>;
@group(1) @binding(12) var<storage, read> surface_slots: array<u32>;
@group(1) @binding(13) var surface_paint_fine: texture_2d_array<f32>;
// What Reborn's paint is made of close up (model/material.rs), tiled over the models: the layer
// UNIT_PAINT's grain (r), where paint gives way first (g), scratches (b) and smudges (a);
// UNIT_WEATHER's fading (r), where wear gathers (g), streaks (b) and stains (a).
@group(1) @binding(14) var unit_material: texture_2d_array<f32>;
@group(1) @binding(15) var material_sampler: sampler;
const UNIT_PAINT: u32 = 0u;
const UNIT_WEATHER: u32 = 1u;
// How many units of the model a tile of each covers.
const PAINT_TILE: f32 = 14.0;
const WEATHER_TILE: f32 = 56.0;

// A table word's layer (the top bit: of the fine array); and, in its second texture's, the material's
// finish (`ta_formats::surface::Finish`).
const SLOT_LAYER: u32 = 0x1FFFFFFFu;
const LUSTRE: u32 = 1u;
const ENERGY: u32 = 2u;

fn slot_finish(word: u32) -> u32 {
    return (word >> 29u) & 3u;
}

// A texel of a model's own surface's texture, by its table word (`surface_slots`).
fn surface_texel(word: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    if ((word & 0x80000000u) != 0u) {
        return textureSampleGrad(surface_paint_fine, tex_sampler, uv, word & SLOT_LAYER, dx, dy);
    }
    return textureSampleGrad(surface_paint, tex_sampler, uv, word & SLOT_LAYER, dx, dy);
}

// Its first level's texel at `uv`, between texels as the sampler blends them.
fn surface_level0(word: u32, uv: vec2<f32>) -> vec4<f32> {
    if ((word & 0x80000000u) != 0u) {
        return textureSampleLevel(surface_paint_fine, tex_sampler, uv, word & SLOT_LAYER, 0.0);
    }
    return textureSampleLevel(surface_paint, tex_sampler, uv, word & SLOT_LAYER, 0.0);
}

// A model's own surface's texture where it is magnified (`bilinear` its plain lookup): from as
// large as a texel is drawn over a pixel and a half, a Catmull-Rom spline through the four by
// four texels round it (in five bilinear lookups, the corners' small weights left out), kept within
// the two by two nearest's colours, so that the paint's panel lines and edges stay sharp rather
// than blurring over the pixels between texels.
fn surface_sharp(word: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, bilinear: vec4<f32>) -> vec4<f32> {
    let size = select(512.0, 1024.0, (word & 0x80000000u) != 0u);
    // (Texels a pixel: under 1 the texture is magnified.)
    let texels = max(length(dx), length(dy)) * size;
    let sharp = 1.0 - smoothstep(0.45, 0.7, texels);
    if (sharp <= 0.0) {
        return bilinear;
    }
    let p = uv * size - 0.5;
    let base = floor(p);
    let f = p - base;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let at0 = (base - 0.5) / size;
    let at12 = (base + 0.5 + w2 / w12) / size;
    let at3 = (base + 2.5) / size;
    let top = surface_level0(word, vec2<f32>(at12.x, at0.y));
    let left = surface_level0(word, vec2<f32>(at0.x, at12.y));
    let middle = surface_level0(word, at12);
    let right = surface_level0(word, vec2<f32>(at3.x, at12.y));
    let bottom = surface_level0(word, vec2<f32>(at12.x, at3.y));
    let wt = w12.x * w0.y;
    let wl = w0.x * w12.y;
    let wm = w12.x * w12.y;
    let wr = w3.x * w12.y;
    let wb = w12.x * w3.y;
    var c = (top * wt + left * wl + middle * wm + right * wr + bottom * wb) / (wt + wl + wm + wr + wb);
    // (No ringing past the nearest texels: the plain lookup's two by two, at the first level.)
    let near = (base + 0.5) / size;
    let a = surface_level0(word, near);
    let b = surface_level0(word, near + vec2<f32>(1.0 / size, 0.0));
    let e = surface_level0(word, near + vec2<f32>(0.0, 1.0 / size));
    let g = surface_level0(word, near + vec2<f32>(1.0 / size));
    c = clamp(c, min(min(a, b), min(e, g)), max(max(a, b), max(e, g)));
    return mix(bilinear, c, sharp);
}

fn in_second_bank(layer: u32) -> bool {
    return SECOND_BANK != 0u && layer >= SECOND_BANK;
}

// A layer of the paint, the redrawn paint or its finish, from whichever bank holds it.
fn classic_paint(uv: vec2<f32>, layer: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    if (in_second_bank(layer)) {
        return textureSampleGrad(textures_2, tex_sampler, uv, layer - SECOND_BANK, dx, dy);
    }
    return textureSampleGrad(textures, tex_sampler, uv, layer, dx, dy);
}

fn reborn_colour(uv: vec2<f32>, layer: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    if (in_second_bank(layer)) {
        return textureSampleGrad(reborn_textures_2, tex_sampler, uv, layer - SECOND_BANK, dx, dy);
    }
    return textureSampleGrad(reborn_textures, tex_sampler, uv, layer, dx, dy);
}

fn reborn_finish(uv: vec2<f32>, layer: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    if (in_second_bank(layer)) {
        return textureSampleGrad(reborn_physical_2, tex_sampler, uv, layer - SECOND_BANK, dx, dy);
    }
    return textureSampleGrad(reborn_physical, tex_sampler, uv, layer, dx, dy);
}

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) layer: u32,
    @location(4) color: vec4<f32>,
    @location(5) piece: u32,
    @location(6) matrix_base: u32,
    // The player's colour slot in bits 0-7; in bits 24-31 how far it has gone to the burnt-out
    // grey (a dying unit's last pose fading into its wreck: model.rs `TEAM_BURNT_SHIFT`).
    @location(7) team: u32,
    @location(8) flags: u32,
    @location(9) build: f32,
    // Edge wear (see model.rs `worn_edges`): distances to up to four of the face's edges,
    // and how sharp each is (+ convex, - a crease).
    @location(10) edge_dist: vec4<f32>,
    @location(11) edge_weight: vec4<f32>,
    // Battle damage, 0 (whole) to 1 (about to go).
    @location(12) damage: f32,
    // Treads (model.rs `ModelVertex::tread`): how fast u runs as the face goes forward, and
    // how far to the side it is (two numbers, as their bits); of a face that is no track, the
    // bits of its own plane and of its cuts into plates (model/plates.rs). And the unit's
    // travel: how far it has driven and turned.
    @location(13) tread: vec2<u32>,
    @location(14) travel: vec2<f32>,
    // Which pieces' animated textures play (model.rs `DrawInstance::playing`): bit n of x for
    // piece n, of y for piece 32 + n (the pieces past 63 share y's last bit).
    @location(15) playing: vec2<u32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // The texture's layer (low 16 bits; 0xFFFF: none) and, for an animated one, the frame after
    // it (high 16 bits, faded into over the frame's eighth of a second).
    @location(3) @interpolate(flat) layer: u32,
    @location(4) color: vec3<f32>,
    @location(5) @interpolate(flat) flags: u32,
    // How far built (x), battle damage (y); Reborn's tracks running: how much of their fine marks
    // (z) and of their coarse ones (w) shows (they blur away as they pass too fast to follow).
    @location(6) @interpolate(flat) state: vec4<f32>,
    // The position in the piece (model units; x and z moved along by the piece's number, so
    // each piece has its own pattern): what battle damage and the build effect are fixed to.
    @location(7) local: vec3<f32>,
    // 1 when the face's texture is a light (see model.rs).
    @location(8) @interpolate(flat) emissive: u32,
    // Colour-blind colours: the player's colour slot + 1, to tint the white team frame with
    // (0: the texture as it is), in bits 0-7; the player's colour slot in bits 8-15 (a surface's
    // team colour), and in bits 24-31 how far it has gone to the burnt-out grey (`player_colour`).
    @location(9) @interpolate(flat) tint: u32,
    @location(10) edge_dist: vec4<f32>,
    @location(11) @interpolate(flat) edge_weight: vec4<f32>,
    // Where Reborn cuts the face into plates (model/plates.rs `cuts`); which cuts are riveted (bits
    // 0 and 1), whether the face wears a camouflage (bit 2), and whether it is the Core's (bit 3).
    @location(12) @interpolate(flat) plates: vec2<u32>,
    // Authored material factors (roughness, metallic), packed into existing vertex bytes.
    @location(13) material: vec2<f32>,
    // How near a muzzle (x: 1 at it) and how near the ground (y: 1 on it) the place is.
    @location(14) weather: vec2<f32>,
};

// Matches the ordinary player's colours in the game's palette.rs.
fn team_paint(slot: u32) -> vec3<f32> {
    let table = array<vec3<f32>, 10>(
        vec3<f32>(48.0, 92.0, 220.0), vec3<f32>(210.0, 40.0, 30.0),
        vec3<f32>(230.0), vec3<f32>(40.0, 170.0, 60.0),
        vec3<f32>(20.0, 40.0, 140.0), vec3<f32>(130.0, 70.0, 180.0),
        vec3<f32>(240.0, 220.0, 40.0), vec3<f32>(40.0),
        vec3<f32>(120.0, 190.0, 240.0), vec3<f32>(180.0, 170.0, 120.0)
    );
    return srgb_to_linear(table[min(slot, 9u)] / 255.0);
}

// Colour-blind-safe player colours (sRGB), in the order of TA's colour slots; the same table
// as the game's `palette::TEAM_COLORS_CB`.
fn team_cb(slot: u32) -> vec3<f32> {
    var table = array<vec3<f32>, 10>(
        vec3<f32>(0.0, 114.0, 178.0),
        vec3<f32>(230.0, 159.0, 0.0),
        vec3<f32>(240.0, 240.0, 240.0),
        vec3<f32>(0.0, 158.0, 115.0),
        vec3<f32>(86.0, 180.0, 233.0),
        vec3<f32>(204.0, 121.0, 167.0),
        vec3<f32>(240.0, 228.0, 66.0),
        vec3<f32>(35.0, 35.0, 35.0),
        vec3<f32>(213.0, 94.0, 0.0),
        vec3<f32>(150.0, 150.0, 150.0),
    );
    return srgb_to_linear(table[min(slot, 9u)] / 255.0);
}

// The player's colour of slot `slot` (colour-blind or not, as the frame says), gone `burn` (0..1)
// of the way to the burnt-out grey: the dark grey slot's, which a burnt-out wreck wears (the
// game's features.rs `BURNT_TEAM`).
fn player_colour(slot: u32, burn: f32) -> vec3<f32> {
    let blind = frame.detail.w > 0.5;
    let own = select(team_paint(slot), team_cb(slot), blind);
    return mix(own, select(team_paint(7u), team_cb(7u), blind), burn);
}

fn xform(m: Affine, p: vec4<f32>) -> vec3<f32> {
    return vec3<f32>(dot(m.r0, p), dot(m.r1, p), dot(m.r2, p));
}

// Whether `piece`'s animated textures play by an instance's `playing` (model.rs `piece_plays`).
fn piece_plays(playing: vec2<u32>, piece: u32) -> bool {
    let p = min(piece, 63u);
    return ((select(playing.x, playing.y, p >= 32u) >> (p & 31u)) & 1u) != 0u;
}

// A vertex's piece's matrix (its `piece`'s low 16 bits). A connector's vertex (model/connectors.rs)
// carries the piece at its other end, plus one, in the high 16 bits: hidden with that piece (its
// matrix zero), it is hidden too, rather than stretched to the world's corner.
fn piece_matrix(base: u32, piece: u32) -> Affine {
    let m = pieces[base + (piece & 0xFFFFu)];
    let other = piece >> 16u;
    if (other != 0u) {
        let o = pieces[base + other - 1u];
        if (all(o.r0 == vec4<f32>(0.0)) && all(o.r1 == vec4<f32>(0.0))) {
            return Affine(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
        }
    }
    return m;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let l = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(l, vec3<f32>(1.0 / 2.4)) - 0.055, l * 12.92, l <= vec3<f32>(0.0031308));
}

// `TA_SHOW_BACKS=1` (model.rs): the models drawn again, their back faces alone, in magenta,
// where they lie in front of what was drawn: every hole a 3D camera looks through into a shell
// shows. (Pushed this far from the eye, so that a face's back lying on it or a hair in front of
// it, a track's or a sheet's, stays behind it.)
override BACKS_PASS: bool = false;
const BACKS_PUSH: f32 = 0.6;

// A flat face's own plane (its normal in its piece), from its bits: model/plates.rs `plane`.
fn face_plane(bits: u32) -> vec3<f32> {
    let c = (vec2<f32>(vec2<u32>(bits & 2047u, (bits >> 11u) & 2047u)) - 1024.0) / 1023.0;
    let z = 1.0 - abs(c.x) - abs(c.y);
    let k = max(-z, 0.0);
    return normalize(vec3<f32>(c + select(vec2<f32>(k), vec2<f32>(-k), c >= vec2<f32>(0.0)), z));
}

// How sharp Reborn takes a fold too shallow for Enhanced Classic to mark (model/plates.rs `FOLD`):
// worn, but too little for a livery's trim to run along it (`livery_trim`).
const FOLD: f32 = 0.28;

@vertex
fn vs_main(in: VIn) -> VOut {
    let m = piece_matrix(in.matrix_base, in.piece);
    let world = xform(m, vec4<f32>(in.pos, 1.0));
    var out: VOut;
    out.clip = frame.view_proj * vec4<f32>(select(world, world + normalize(world - frame.camera_pos.xyz) * BACKS_PUSH, BACKS_PASS), 1.0);
    out.world = world;
    out.normal = xform(m, vec4<f32>(in.normal.xyz, 0.0));
    out.uv = in.uv;
    var layer = in.layer & 0xFFFFu;
    var next = layer;
    let frames = (in.layer >> 16u) & 0xFFu;
    let team = in.team & 255u;
    out.tint = 0u;
    if (layer != 0xFFFFu && frames > 1u) {
        if (frames == 10u && frame.detail.w > 0.5) {
            // Colour-blind colours: the white team's frame (its shades of grey), tinted.
            layer += 2u;
            next = layer;
            out.tint = min(team, 9u) + 1u;
        } else if (frames == 10u) {
            // Team colours: the player's frame.
            layer += min(team, frames - 1u);
            next = layer;
        } else if (piece_plays(in.playing, in.piece & 0xFFFFu)) {
            // Animations (flashing lamps, glows): cycle at 8 frames per second, each frame fading
            // into the next (stepped, a lamp jumped between its shades: it flickered). Only where
            // the unit's script lets them play (TA's `dont-cache`); elsewhere they hold their first
            // frame (a metal maker switched off).
            let step = u32(frame.world.x * 8.0);
            next = layer + (step + 1u) % frames;
            layer += step % frames;
        }
    }
    out.layer = layer | (next << 16u);
    // Bit 0: light, bit 1: a road wheel's hub (Reborn's kit), bit 2: team paint, bit 3: moving
    // tread, bit 4: a physical finish of its own (the roughness and metallic in the vertex:
    // Reborn's tracks and wheels), bit 5: one of TA's faces painted in a palette colour.
    out.emissive = ((in.layer >> 24u) & 23u) | (((in.layer >> 27u) & 1u) << 5u);
    // Bits 6/7/8: a skin's texture, its livery, and the enemy bank (model/skin.rs), changing
    // neither opacity nor geometry.
    out.emissive |= ((in.layer >> 29u) & 7u) << 6u;
    // Bit 9: a model's own surface (no frames, its material's slot for a layer: surfaced.rs),
    // its finish its paint's (bit 4).
    if (layer != 0xFFFFu && frames == 0u) {
        out.emissive |= 512u | 16u;
    }
    out.tint |= (team << 8u) | ((in.team >> 24u) << 24u);
    // (Bit 16: a face in the player's colour, its texture's frame for it or a palette colour of the
    // kind TA gave each player a shade of.)
    out.tint |= select(0u, 0x10000u, (layer != 0xFFFFu && frames == 10u) || (out.emissive & 4u) != 0u);
    // Treads run as the unit drives, the two sides against each other as it turns (a face at
    // x goes forward by the distance less x times the turn); bit 3 wraps the texture. A road
    // wheel's hub turns instead, a radian for each radius of track its rim rolls over.
    out.state = vec4<f32>(in.build, in.damage, 1.0, 1.0);
    let tread = bitcast<vec2<f32>>(in.tread);
    let runs = in.tread.x >= 0x800000u;
    if (runs) {
        let run = tread.x * (in.travel.x - tread.y * in.travel.y);
        // How many of its marks pass a second (the fine ones; the coarse ones are a fifth or a
        // sixth of them), from how fast it drives (bits 16-23 of the flags).
        // (Not on a frame under construction, which stands: its bits are its flare, `FLAG_FLARE_SHIFT`.)
        let speed = select(f32((in.flags >> 16u) & 255u), 0.0, (in.flags & 2u) != 0u) * abs(tread.x);
        var passing = speed * round(in.uv.y * 255.0);
        if ((out.emissive & 2u) != 0u) {
            let c = in.uv - 0.5;
            let s = sin(run);
            let k = cos(run);
            out.uv = vec2<f32>(c.x * k - c.y * s, c.x * s + c.y * k) + 0.5;
            passing = speed * 5.0 / 6.2831853;
        } else {
            out.uv.x += run;
        }
        // (Followed up to about 12 a second, gone past 30.)
        out.state = vec4<f32>(in.build, in.damage, saturate(vec2<f32>(1.65, 1.65) - vec2<f32>(passing, passing * 0.2) / 18.0));
        out.emissive |= 8u;
    }
    out.color = srgb_to_linear(in.color.rgb);
    if ((out.emissive & 4u) != 0u) {
        out.color *= player_colour(team, f32(in.team >> 24u) / 255.0);
    }
    out.material = vec2<f32>(in.normal.w, in.color.a);
    out.flags = in.flags;
    out.local = in.pos + vec3<f32>(31.4 + f32(in.piece & 0xFFFFu) * 13.7, 0.0, 17.2 + f32(in.piece & 0xFFFFu) * 7.3);
    out.edge_dist = in.edge_dist;
    out.edge_weight = in.edge_weight;
    out.plates = vec2<u32>(0u);
    out.weather = vec2<f32>(0.0);
    // What Reborn draws the face by (model/plates.rs), in the bytes its kind leaves unused: a
    // textured face's colour, a plain one's texture coordinates (a track of the kit's uses them,
    // and a surface of its own its colour). Not where a livery lies on TA's own paint, drawn as
    // Enhanced Classic draws it.
    let own_paint = (in.layer & (1u << 30u)) != 0u && livery_original(liveries.banks[select(0u, 1u, (in.layer & (1u << 31u)) != 0u)]);
    if (frame.ao_map.w > 0.5 && !own_paint && (out.emissive & 512u) == 0u) {
        var told = vec3<f32>(0.0);
        if (layer != 0xFFFFu) {
            told = in.color.rgb * 255.0;
        } else if (!runs) {
            let near = u32(in.uv.y * 65535.0 + 0.5);
            told = vec3<f32>(in.uv.x * 65535.0, f32(near >> 8u), f32(near & 255u));
        }
        let flags = u32(told.x + 0.5);
        out.weather = told.yz / 255.0;
        out.edge_weight += select(vec4<f32>(0.0), vec4<f32>(FOLD), (vec4<u32>(flags) & vec4<u32>(1u, 2u, 4u, 8u)) != vec4<u32>(0u));
        if (!runs) {
            // (No plane of its own: a face of a curve, told to the fragments by a bit more.)
            let flat_face = in.tread.x != 0u;
            if (flat_face) {
                out.normal = xform(m, vec4<f32>(face_plane(in.tread.x), 0.0));
            }
            out.plates = vec2<u32>(in.tread.y, (flags >> 4u) | select(16u, 0u, flat_face));
        }
    }
    return out;
}

@vertex
fn vs_shadow(in: VIn) -> @builtin(position) vec4<f32> {
    // Cloaked units cast no shadow (outside the clip volume, so nothing is drawn), nor do the
    // holograms of buildings placed, planned or not yet half built (model.rs
    // `HOLOGRAM_SHADOWLESS`), nor structures remembered where they were last seen.
    if ((in.flags & 68u) != 0u || ((in.flags & 2u) != 0u && in.build < 0.5)) {
        return vec4<f32>(0.0, 0.0, -2.0, 1.0);
    }
    let m = piece_matrix(in.matrix_base, in.piece);
    let world = xform(m, vec4<f32>(in.pos, 1.0));
    return frame.shadow_view_proj * vec4<f32>(world, 1.0);
}

// A model fragment's surface: the face's texture or its palette colour, and its normal;
// with HD surfaces how worn its edge is there and the glow of battle damage.
struct Surface {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    // > 0 on a convex edge (worn to bare metal), < 0 in a crease.
    wear: f32,
    // Light of its own (embers in battle damage).
    glow: vec3<f32>,
    // The paint's own occlusion (1: none); the scene's contact and ray-traced AO come on top.
    occlusion: f32,
    material: vec2<f32>,
    // A model's own surface (surfaced.rs): how strongly a broad, cool sheen shines where the
    // sun's light glances off it towards the eye, as Forged Alliance lights its units' metal (its
    // specular map's green; 0 for every other model).
    sheen: f32,
    // The normal its rim light and its silhouette go by, and in the rain its film of water (see
    // `rain_film`): a model's own surface its face's own, smooth (its normal map's fine relief lit
    // the rim all over it, a haze from every angle, and ran the film white along every bevel); any
    // other model's its shading normal's.
    rim_normal: vec3<f32>,
};

// Width (model units) of the band along an edge that edge wear lightens or darkens.
const EDGE_WIDTH: f32 = 1.1;
// A model's own surface's sheen (`Surface::sheen`): how bright at its strongest, and how broad
// (Forged Alliance's highlights on its units' metal are broad: a power of 2 to 3).
const SHEEN: f32 = 0.5;
const SHEEN_POWER: f32 = 3.0;
const PI: f32 = 3.14159265;
// How deep under the water a submarine looks all over, at the least.
const SUBMERGED: f32 = 14.0;

// What a model surface mirrors in direction `r` (HD surfaces): the sky (its haze and the sun's
// glow near the horizon, the zenith above) and the ground's bounce below; blurred towards the
// plain light around as the surface gets rough.
fn model_env(r: vec3<f32>, rough: f32, ground: vec3<f32>) -> vec3<f32> {
    var sky = frame.ambient.rgb * 1.4;
    if (frame.sky.w > 0.5) {
        sky = mix(haze_color(r), frame.sky_zenith.rgb, smoothstep(0.0, 0.6, r.y));
    }
    // (The horizon blurs as the surface roughens: a painted plate shows no line of it.)
    let blur = rough * 0.6;
    let sharp = mix(ground * 0.8, sky, smoothstep(-0.12 - blur, 0.08 + blur, r.y));
    let dull = mix(ground * 0.8, frame.ambient.rgb * 1.3, 0.5 + 0.5 * r.y);
    return mix(sharp, dull, smoothstep(0.25, 0.85, rough));
}

// Edge wear: a model's convex edges catch the light like the worn paint on a painted
// miniature's edges, and its creases darken, from the distances to the face's edges (see
// model.rs). Where the band is thinner than a pixel (far from the camera) it fades away rather
// than shimmer.
fn edge_wear(dist: vec4<f32>, weight: vec4<f32>) -> f32 {
    let aa = fwidth(dist);
    let visible = saturate(vec4<f32>(EDGE_WIDTH) / max(aa * 1.5, vec4<f32>(1e-4)) - 0.5);
    let band = (1.0 - smoothstep(vec4<f32>(0.0), vec4<f32>(EDGE_WIDTH) + aa, dist)) * visible;
    return clamp(dot(band, weight), -1.0, 1.0);
}

// Rounded edges: within `width` of a convex edge the surface turns towards the face across it,
// as a machined or cast edge does, so every edge catches a thin line of light. The edges'
// distances run straight across a face, so their gradient (from the screen derivatives) points
// in from each edge. Bands thinner than a pixel fade out rather than shimmer.
fn bevelled(n: vec3<f32>, world: vec3<f32>, dist: vec4<f32>, weight: vec4<f32>, width: f32, strength: f32) -> vec3<f32> {
    let dpx = dpdx(world);
    let dpy = dpdy(world);
    let ddx = dpdx(dist);
    let ddy = dpdy(dist);
    let a = dot(dpx, dpx);
    let b = dot(dpx, dpy);
    let c = dot(dpy, dpy);
    let det = a * c - b * b;
    if (abs(det) < 1e-14) {
        return n;
    }
    let visible = saturate(vec4<f32>(width) / max(fwidth(dist) * 2.0, vec4<f32>(1e-4)) - 0.5);
    var out = n;
    for (var k = 0u; k < 4u; k++) {
        let near = 1.0 - saturate(dist[k] / width);
        if (weight[k] <= 0.0 || near <= 0.0) {
            continue;
        }
        let g = ((ddx[k] * c - ddy[k] * b) * dpx + (ddy[k] * a - ddx[k] * b) * dpy) / det;
        let len = length(g);
        if (len < 1e-5) {
            continue;
        }
        out = normalize(out - (g / len) * (near * near * strength * weight[k] * visible[k]));
    }
    return out;
}

// The direction on a face in which a value on it rises fastest, from the screen derivatives of the
// place (`dpx`, `dpy`) and of the value (`fx`, `fy`); none where the face is seen edge-on.
fn up_slope(dpx: vec3<f32>, dpy: vec3<f32>, fx: f32, fy: f32) -> vec3<f32> {
    let a = dot(dpx, dpx);
    let b = dot(dpx, dpy);
    let c = dot(dpy, dpy);
    let det = a * c - b * b;
    if (abs(det) < 1e-14) {
        return vec3<f32>(0.0);
    }
    let g = ((fx * c - fy * b) * dpx + (fy * a - fx * b) * dpy) / det;
    return g / max(length(g), 1e-5);
}

fn hash3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

// Smooth value noise in 3D (0..1).
fn value_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x);
    let b = mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x);
    let c = mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x);
    let d = mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x);
    return mix(mix(a, b, u.y), mix(c, d, u.y), u.z);
}

// Battle damage: soot spreads over the hull as it loses health, in soft patches that grow from
// a noise field fixed to its pieces (so they move with them); badly hurt, it glows through thin
// cracks in the scorch. Returns how scorched the point is (0..1), and adds the embers' light
// to `glow`.
fn battle_damage(local: vec3<f32>, damage: f32, glow: ptr<function, vec3<f32>>) -> f32 {
    if (damage <= 0.02) {
        return 0.0;
    }
    // Two octaves, spread out to cover 0..1 about evenly.
    let raw = value_noise3(local * 0.05) * 0.7 + value_noise3(local * 0.17 + vec3<f32>(17.0)) * 0.3;
    let n = saturate((raw - 0.22) / 0.56);
    let reach = damage * 1.2;
    let scorch = smoothstep(1.0 - reach, 1.0 - reach + 0.28, n);
    if (damage > 0.6) {
        let t = frame.world.x;
        let crack = 1.0 - smoothstep(0.0, 0.026, abs(value_noise3(local * 0.3 + vec3<f32>(5.0, 1.0, 9.0)) - 0.5));
        let flicker = 0.75 + 0.25 * sin(t * 7.0 + local.x * 0.4 + local.z * 0.3);
        *glow += vec3<f32>(1.0, 0.3, 0.05) * 1.1 * crack * smoothstep(0.55, 1.0, scorch) * flicker * saturate((damage - 0.6) * 3.0);
    }
    return scorch;
}

// The surface at a fragment (the texture lookup takes screen-space derivatives, so before
// any discard).
fn mapped_normal(n: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, ux: vec2<f32>, uy: vec2<f32>, texel: vec3<f32>) -> vec3<f32> {
    let det = ux.x * uy.y - ux.y * uy.x;
    if (abs(det) < 1e-10) { return n; }
    let raw_t = (dx * uy.y - dy * ux.y) / det;
    let raw_b = (dy * ux.x - dx * uy.x) / det;
    let projected_t = raw_t - n * dot(n, raw_t);
    if (dot(projected_t, projected_t) < 1e-12) { return n; }
    let t = normalize(projected_t);
    let b = cross(n, t) * select(-1.0, 1.0, dot(cross(n, t), raw_b) >= 0.0);
    let mapped = texel * 2.0 - 1.0;
    return normalize(t * mapped.x + b * mapped.y + n * mapped.z);
}

// Enhanced Classic's paint magnified as TA drew it, each texel crisp, with a pixel's soft edge
// between them rather than the blur of plain filtering (a "sharp bilinear" lookup: the
// coordinate is held at the texel's middle but for its last pixel). Minified, unchanged.
fn crisp_texels(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(textures).xy);
    let t = uv * size;
    // Texels per screen pixel, each way.
    let span = max(abs(dx), abs(dy)) * size;
    if (max(span.x, span.y) >= 1.0) {
        return uv;
    }
    let cell = floor(t);
    let edge = clamp((t - cell - 0.5) / max(span, vec2<f32>(1e-4)), vec2<f32>(-0.5), vec2<f32>(0.5));
    return (cell + 0.5 + edge) / size;
}

// Reborn's packed normal XY (remaster.rs). Byte 128 is exactly flat, on coarse mips and the
// fallback layer too: no lasting half-byte tilt.
fn packed_normal_texel(packed: vec2<f32>) -> vec3<f32> {
    let xy = clamp((packed * 255.0 - 128.0) / 127.0, vec2<f32>(-1.0), vec2<f32>(1.0));
    let z = sqrt(max(1.0 - dot(xy, xy), 0.001));
    return normalize(vec3<f32>(xy, z)) * 0.5 + 0.5;
}

// The marks that show Reborn's tracks running (kit.rs `track`), as a factor on the colour: round
// a track's band its links (u along the band, v the count of them round it), dark gaps between
// them and a deeper one every fifth; on a road wheel's hub (uv across it, turned as the wheel
// rolls) a cap and five lug nuts, one of them bigger. `footprint`: a pixel's size in uv (marks
// finer than a pixel fade into the plain colour); `marks`: how much of the fine marks and of the
// coarse ones shows (both blur away as they pass too fast to follow, the fine ones first).
fn kit_tread(uv: vec2<f32>, wheel: bool, footprint: f32, marks: vec2<f32>) -> f32 {
    if (wheel) {
        let p = (uv - 0.5) * 2.0;
        let w = footprint * 2.0 + 1e-4;
        let sector = 6.2831853 / 5.0;
        let k = round(atan2(p.y, p.x) / sector);
        let nut = vec2<f32>(cos(k * sector), sin(k * sector)) * 0.6;
        let size = select(0.15, 0.24, k == 0.0);
        let nuts = 1.0 - smoothstep(size - w, size + w, length(p - nut));
        let cap = 1.0 - smoothstep(0.26 - w, 0.26 + w, length(p));
        let shows = select(marks.x, marks.y, k == 0.0) * saturate(1.5 - w * 5.0);
        return 1.0 + 0.4 * cap + 0.9 * nuts * shows;
    }
    let links = round(uv.y * 255.0);
    let w = footprint * links + 1e-4;
    // (How far, in links, to the nearest gap, and to the nearest fifth.)
    let gap = 1.0 - smoothstep(0.12 - w, 0.12 + w, abs(fract(uv.x * links + 0.5) - 0.5));
    let fifth = 1.0 - smoothstep(0.1 - w * 0.2, 0.1 + w * 0.2, abs(fract(uv.x * links * 0.2 + 0.5) - 0.5));
    let shows = saturate(1.5 - w * 3.0);
    return 1.0 - 0.45 * gap * marks.x * shows - 0.35 * fifth * marks.y * saturate(1.5 - w * 0.6);
}

// A texture layer's average colour: its smallest mip.
fn texture_mean(layer: u32, reborn: bool) -> vec3<f32> {
    if (in_second_bank(layer)) {
        let l = layer - SECOND_BANK;
        if (reborn) {
            return textureSampleLevel(reborn_textures_2, tex_sampler, vec2<f32>(0.5), l, f32(textureNumLevels(reborn_textures_2) - 1u)).rgb;
        }
        return textureSampleLevel(textures_2, tex_sampler, vec2<f32>(0.5), l, f32(textureNumLevels(textures_2) - 1u)).rgb;
    }
    if (reborn) {
        return textureSampleLevel(reborn_textures, tex_sampler, vec2<f32>(0.5), layer, f32(textureNumLevels(reborn_textures) - 1u)).rgb;
    }
    return textureSampleLevel(textures, tex_sampler, vec2<f32>(0.5), layer, f32(textureNumLevels(textures) - 1u)).rgb;
}

// Where a place in a piece (`local`, its derivatives `dx` and `dy`) falls on the material's maps:
// laid flat on the face from the way it faces most, so the material is as fine on a hull's side
// as on a hinge, and runs on over every face that lies the same way. Down a wall is along v.
struct Laid {
    uv: vec2<f32>,
    dx: vec2<f32>,
    dy: vec2<f32>,
    // 1 on a wall, 0 on a roof or a floor.
    wall: f32,
};

fn laid_flat(local: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> Laid {
    let g = abs(cross(dx, dy));
    // (A face at 45 degrees goes one way all over, rather than by what is left of its digits.)
    if (g.y > max(g.x, g.z) * 1.1) {
        return Laid(local.xz, dx.xz, dy.xz, 0.0);
    }
    if (g.x > g.z * 1.07) {
        return Laid(vec2<f32>(local.z, -local.y), vec2<f32>(dx.z, -dx.y), vec2<f32>(dy.z, -dy.y), 1.0);
    }
    return Laid(vec2<f32>(local.x, -local.y), vec2<f32>(dx.x, -dx.y), vec2<f32>(dy.x, -dy.y), 1.0);
}

// Where a place lies among the plates a big face is cut into (model/plates.rs `cuts`), its edges'
// distances `dist`.
struct Plate {
    // How far the nearest cut is (model units; far off with none).
    gap: f32,
    // Which plate of the face it is on.
    number: f32,
    // How much of the pixel a rivet's head covers, and how much its foot shades.
    rivet: f32,
    foot: f32,
    // How the surface leans there, towards the face's third edge (x) and its second (y): the
    // plates' lips into the cut, the rivets' domes.
    lean: vec2<f32>,
};

// Half the gap between two plates, how wide the lip along it is, and the rivets along it: how far
// in from it, how big (a head's radius) and how far apart, about (model units, four to a metre).
const GAP: f32 = 0.075;
const LIP: f32 = 0.13;
const RIVET_INSET: f32 = 0.5;
const RIVET: f32 = 0.16;
const RIVET_PITCH: f32 = 2.1;

// (The cuts are told as their shares of the way from the first edge to the third, two, and from the
// last to the second, two: 0 none.) `footprint`: a pixel's size on the model.
fn plate_at(cuts: u32, riveted: u32, dist: vec4<f32>, footprint: f32) -> Plate {
    var p = Plate(1e4, 0.0, 0.0, 0.0, vec2<f32>(0.0));
    if (cuts == 0u) {
        return p;
    }
    let at = dist.xw;
    let across = max(dist.xw + dist.zy, vec2<f32>(1e-3));
    let share = unpack4x8unorm(cuts) * (255.0 / 127.0);
    // How far past each cut the place is.
    let past = select(at.xxyy - share * across.xxyy, vec4<f32>(1e4), share == vec4<f32>(0.0));
    let near = vec2<f32>(select(past.x, past.y, abs(past.y) < abs(past.x)), select(past.z, past.w, abs(past.w) < abs(past.z)));
    p.gap = min(abs(near.x), abs(near.y));
    p.number = dot(select(vec4<f32>(0.0), vec4<f32>(1.0, 1.0, 3.0, 3.0), past > vec4<f32>(0.0)), vec4<f32>(1.0));
    // The lips fall into the cut.
    let side = sign(near);
    p.lean = -side * saturate(1.0 - (abs(near) - GAP) / LIP) * 0.55 * saturate(1.5 - footprint / LIP);
    // The rivets' heads, a row either side of each cut that has them.
    let shows = saturate(2.0 * RIVET / footprint - 1.0);
    if (riveted != 0u && shows > 0.0) {
        let first = (riveted & 1u) != 0u;
        let cut = select(near.y, near.x, first);
        let along = select(at.x, at.y, first);
        let span = select(across.x, across.y, first);
        let pitch = span / max(round(span / RIVET_PITCH), 2.0);
        let q = vec2<f32>((fract(along / pitch) - 0.5) * pitch, cut - sign(cut) * RIVET_INSET);
        let r = length(q);
        p.rivet = saturate((RIVET - r) / footprint + 0.5) * shows;
        p.foot = saturate(1.0 - (r - RIVET) / 0.14) * shows * (1.0 - p.rivet);
        let dome = q / RIVET * 0.8 * p.rivet;
        p.lean = mix(p.lean, select(dome.xy, dome.yx, first), p.rivet);
    }
    return p;
}

// How wide a hard outer edge is rubbed to the steel (model units), how far in from it, and from a
// corner, the paint chips, and how far out of a crease dirt gathers.
const RUB: f32 = 0.06;
const CHIPS: f32 = 0.34;
const CORNER: f32 = 1.3;
const GRIME: f32 = 1.6;
// Bare steel (linear), dull and cold: a mid grey, lighter than a dark paint and darker than a pale
// one. And the primer round where it is bared, the rust that runs from it.
const STEEL: vec3<f32> = vec3<f32>(0.185, 0.2, 0.22);
const PRIMER: vec3<f32> = vec3<f32>(0.075, 0.06, 0.052);
const RUST: vec3<f32> = vec3<f32>(0.105, 0.05, 0.024);
// The Core's steel beside the Arm's: redder and browner.
const CORE_STEEL: vec3<f32> = vec3<f32>(1.1, 0.96, 0.86);
// From how much metal on a paint is TA's chrome (`painted_steel` in model.rs), a cold steel on
// either side's models.
const CHROME_METAL: f32 = 0.6;
// How much of its colour a player's paint, matte and a little faded close up, has from a battle's
// height, where it has to tell the sides apart at a glance.
const TEAM_FAR: f32 = 1.15;
// How much further apart the other paints' lights and darks stand from there (a power of how light
// they are, against the middling light MIDDLING): seen small, a smooth paint is flatter than TA's
// crisp dither, and this is as far as they go without shimmering more than it.
const DEPTH_FAR: f32 = 0.12;
const MIDDLING: f32 = 0.22;

// The colour of the ground's dust: a grey earth, a third of the way to the painted ground's own
// colour on average (frame.ground_bounce is what it throws back of the light on it). All the way, a
// foot in the grass took the grass's colour and looked like glass.
fn ground_dust() -> vec3<f32> {
    let earth = vec3<f32>(0.15, 0.125, 0.095);
    if (frame.ground_bounce.a <= 0.0) {
        return earth;
    }
    let light = frame.sun_color.rgb * frame.sun_dir.w * max(frame.sun_dir.y, 0.0) + frame.ambient.rgb;
    return mix(earth, min(frame.ground_bounce.rgb / max(light, vec3<f32>(1e-3)), vec3<f32>(0.6)), 0.35);
}

// Reborn's paint: matte paint on worn steel, over the face's own colour. `close` and `broad` are
// the material's two maps at the place, `aa` how much the edges' distances change over a pixel,
// `footprint` a pixel's size on the model (units), `plate` where it lies among the face's plates,
// `weather` how near a muzzle and the ground it is, `core` whether it is the Core's, `team` whether
// it is in the player's colour, `glazed` whether it is a curve in one of TA's plain colours (a
// reactor's globe, a dome, a missile): a smooth cover the rain washes, no plate; `wear` scales what
// has worn (a livery's).
// The paint's grain and its fading; scratches; streaks down the walls; a hair of steel along the
// hard outer edges where they are rubbed, and chips at their corners, in a ring of primer, where
// the plates meet at an angle and nowhere else; dirt in the creases; the gaps between the plates
// of a big face, and their rivets; soot at the muzzles, dust near the ground. What is finer than a
// pixel goes over into its average rather than shimmer.
fn war_paint(s: ptr<function, Surface>, close: vec4<f32>, broad: vec4<f32>, wall: f32, dist: vec4<f32>, weight: vec4<f32>, aa: vec4<f32>, footprint: f32, plate: Plate, weather: vec2<f32>, core: bool, team: bool, glazed: bool, wear: f32) {
    let worn = wear * select(1.0, 0.35, glazed);
    var albedo = (*s).albedo;
    var rough = (*s).material.x;
    var metal = (*s).material.y;
    let pixel = max(footprint, 1e-4);
    // From a battle's height the eye sees the paint, not the dirt on it: what is a stain or a coat
    // of dust close up takes less and less of its colour with the distance.
    let far = smoothstep(0.1, 0.55, footprint);
    let dirty = worn * (1.0 - 0.6 * far);
    let light = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
    var side = vec3<f32>(1.0);
    if (core) {
        // (Its pale steel keeps its own cold hue: tinted, it was flesh. So does its chrome, its
        // tanks' skirts: tinted, they were planks beside their covers.)
        side = CORE_STEEL;
        let tinted = smoothstep(0.2, 0.5, metal) * (1.0 - smoothstep(0.06, 0.28, light));
        albedo = mix(albedo, light * CORE_STEEL, select(tinted, 0.0, metal > CHROME_METAL) * 0.75);
    }
    if (team) {
        albedo = max(mix(vec3<f32>(light), albedo, mix(1.0, TEAM_FAR, far)), vec3<f32>(0.0));
    }
    // Faded and weathered in broad patches, dulled in small ones, and the grain of the paint; the
    // finish with them: where it is dull the sun spreads, where it is worn smooth it glances. Bare
    // steel has no paint to fade: what is uneven in it is how it shines (blotched as paint is, a
    // tank's covers were stone), and that by less: its whole colour is what it mirrors, and a cover
    // turned to the sun lit up in specks. And a pale paint fades less: the eye sees the same share
    // of the light half as much again on it, and a transport's deck was marble. A glazed cover is
    // clean and smooth all over, its colour deep under a gloss that mirrors the sky a little: uneven
    // as the paint is, a reactor's globe was a ball of plaster.
    let plain = select(smoothstep(0.2, 0.5, metal), 1.0, glazed);
    metal = select(metal, 0.35, glazed);
    let faded = select(1.0 - 0.65 * plain, 0.14, glazed) * (1.0 - 0.5 * smoothstep(0.12, 0.5, light));
    albedo *= 1.0 + ((broad.r - 0.5) * 0.42 + (close.a - 0.5) * 0.17) * faded;
    albedo *= 1.0 + (close.r - 0.5) * 0.5 * faded;
    rough += ((close.a - 0.5) * 0.26 + (broad.r - 0.5) * 0.3) * select(1.0 - 0.6 * plain, 0.25, glazed) - select(0.0, 0.38, glazed);
    // Stains, and what ran down the walls: rust, oil and dust.
    albedo = mix(albedo, albedo * vec3<f32>(0.62, 0.58, 0.54), broad.a * 0.5 * dirty);
    let run = broad.b * wall * dirty * (1.0 - 0.35 * plain);
    albedo = mix(albedo, albedo * vec3<f32>(0.46, 0.4, 0.35) + RUST * select(0.12, 0.3, core), run * 0.65);
    // Dirt gathered in the creases.
    let inside = saturate(1.0 - dist / GRIME) * max(-weight, vec4<f32>(0.0)) * saturate(vec4<f32>(GRIME) / max(aa, vec4<f32>(1e-4)) * 0.5);
    let crease = max(max(inside.x, inside.y), max(inside.z, inside.w));
    let grime = crease * crease * (0.45 + 0.55 * broad.g) * worn;
    albedo = mix(albedo, albedo * vec3<f32>(0.36, 0.33, 0.3), grime);
    rough += grime * 0.15;
    (*s).occlusion *= 1.0 - 0.3 * crease;
    // Scratches: into the paint's own colour, lighter, and to the steel where they are deep.
    let scratch = close.b * worn * (0.3 + 0.7 * broad.g);
    albedo = mix(albedo, albedo * 1.3 + STEEL * 0.12, scratch * 0.7);
    // The hard edges: the paint rubbed off a hair of them, here more, there not at all; and
    // chipped to the steel at the corners, seldom between them.
    // (A glazed cover's halves meet in no edge that wears.)
    let hard = max(weight, vec4<f32>(0.0)) * select(1.0, 0.0, glazed);
    let width = max(aa, vec4<f32>(1e-4));
    let line = saturate((RUB - dist) / width + 0.5) * saturate(2.0 * RUB / width) * hard;
    // (A plate's own edge along a cut is rubbed a little too.)
    let lip = saturate((GAP + RUB - plate.gap) / pixel + 0.5) * saturate(2.0 * RUB / pixel) * 0.45;
    let uneven = smoothstep(0.2, 0.85, broad.g * 0.55 + close.a * 0.45);
    let rub = max(max(max(line.x, line.y), max(line.z, line.w)), lip) * uneven * worn;
    // (Duller on a dark paint, where it would glare.)
    let steel = max(STEEL * side * (0.7 + 0.45 * close.r) * (0.55 + 0.45 * smoothstep(0.0, 0.1, light)), albedo * 1.15 * metal);
    // (Never darker than the paint: on white armour it drew an outline.)
    albedo = mix(albedo, max(steel, albedo * 1.05), rub * 0.7);
    rough = mix(rough, 0.45, rub * 0.7);
    metal = mix(metal, 0.7, rub * 0.7);
    let near = saturate(1.0 - dist / CHIPS) * hard * saturate(vec4<f32>(CHIPS * 0.5) / width);
    let by_corner = saturate(1.0 - dist / CORNER) * hard * saturate(vec4<f32>(CORNER * 0.5) / width);
    let corner = max(max(by_corner.x * by_corner.y, by_corner.y * by_corner.z), max(by_corner.z * by_corner.w, by_corner.w * by_corner.x));
    let outer = max(max(near.x, near.y), max(near.z, near.w));
    let share = saturate(corner * corner * 0.85 * uneven + outer * outer * 0.7 * smoothstep(0.66, 1.0, broad.g)) * worn;
    let soft = clamp(footprint * 2.0, 0.06, 1.0);
    let there = smoothstep(0.02, 0.08, share);
    let bare = saturate((share - close.g) / soft + 0.5) * there;
    let ring = saturate((share + 0.12 - close.g) / soft + 0.5) * there;
    albedo = mix(albedo, mix(albedo * 0.45, PRIMER, 0.6), ring * 0.8);
    albedo = mix(albedo, steel, bare * 0.9);
    rough = mix(rough, 0.45 + 0.2 * close.a, bare);
    metal = mix(metal, 0.7, bare);
    // The rivets, rubbed on their heads, dirt round their feet; the gaps between plates.
    albedo *= 1.0 + 0.18 * plate.rivet - 0.4 * plate.foot;
    let gap = saturate((GAP - plate.gap) / pixel + 0.5) * saturate(2.0 * GAP / pixel);
    albedo = mix(albedo, albedo * 0.12, gap);
    metal *= 1.0 - gap;
    rough = mix(rough, 0.95, gap);
    (*s).occlusion *= 1.0 - 0.6 * gap;
    // Mud and dust thrown up from the ground, thinning out in patches, not in a gradient (which
    // made a foot look like glass fading into the grass), less of it on the player's colour, by
    // which the unit is told, and on a floor (a runway, a landing pad), which is swept: it lay on
    // the ground and was buried. And a muzzle's soot over all.
    let splash = broad.g * 0.75 + close.a * 0.25 + (1.0 - wall) * 0.45;
    let dust = smoothstep(0.0, 0.7, weather.y - 0.2 - splash) * (0.62 - 0.3 * far) * select(1.0, 0.55, team);
    albedo = mix(albedo, ground_dust() * (0.6 + 0.8 * close.r), dust);
    rough = mix(rough, 0.92, dust);
    metal *= 1.0 - dust;
    let soot = smoothstep(0.86, 1.0, weather.x + (broad.g - 0.5) * 0.06 + (close.r - 0.5) * 0.04);
    albedo = mix(albedo, albedo * 0.18 + vec3<f32>(0.006, 0.0055, 0.005), soot * 0.85);
    rough = mix(rough, 0.9, soot);
    metal *= 1.0 - 0.7 * soot;
    let shade = clamp(dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722)) / MIDDLING, 0.1, 3.0);
    (*s).albedo = albedo * select(pow(shade, DEPTH_FAR * far), 1.0, team) * (1.0 + 0.12 * far);
    (*s).material = vec2<f32>(clamp(rough, 0.2, 1.0), metal);
}

// How far off the paint is read by its grain (of the texture's width): a camouflage's patches,
// sprayed on, and a plate's painted lines, straight but for their finest wear.
const SPRAY: f32 = 0.012;
const BRUSH: f32 = 0.005;

// A model's own surface (Supreme Commander's units: model/surfaced.rs) as it is finished: what light falls on, how it
// takes it, and what shines by itself.
struct SurfacedFinish {
    albedo: vec3<f32>,
    // Roughness and metalness.
    material: vec2<f32>,
    glow: vec3<f32>,
};

// What it is finished from: its paint (sRGB) and specular map's texel and that blurred over some six texels round it,
// the player's colour, burnt out as far as `burnt`, how squarely it faces the eye (1 square on), and its material's
// finish (`slot_finish`).
struct SurfacedPaint {
    paint: vec3<f32>,
    map: vec4<f32>,
    wide: vec4<f32>,
    player: vec3<f32>,
    burnt: f32,
    squarely: f32,
    finish: u32,
};

// How far cold greys lose their cast; the paint's level where its painted highlights start rising
// on a shoulder, and how steeply they rise past it; and how bright the gloss map's outlines wear it.
const SURFACED_GREYS: f32 = 0.75;
const SURFACED_KNEE: f32 = 0.12;
const SURFACED_SHOULDER: f32 = 0.6;
const SURFACED_GAIN: f32 = 0.95;
const SURFACED_EDGES: f32 = 0.45;
// What mirrors its surroundings is so much brighter than its paint, a cool silver, and so much brighter where it wears
// the player's colour, and so much of a metal, this rough (Forged Alliance adds the sky it mirrors and a broad, cool
// highlight to the light on its paint: the Aeon's is a dark grey, and they shine).
const MIRROR_SILVER: vec3<f32> = vec3<f32>(2.7, 2.9, 2.9);
const MIRROR_COLOUR: f32 = 1.9;
const MIRROR_METAL: f32 = 0.68;
const MIRROR_ROUGH: f32 = 0.31;
// Black chrome (a lustre's hull, the Seraphim's: a mirror over a near black paint): what it has beyond its paint; and
// how much of the light its paint takes (Forged Alliance shows it the shadows' cool light alone, never the sun).
const LUSTRE_CHROME: vec3<f32> = vec3<f32>(0.03, 0.038, 0.044);
const LUSTRE_SHADE: vec3<f32> = vec3<f32>(0.27, 0.27, 0.4);

// How well a surface mirrors its surroundings, by its specular map's red.
fn mirroring(red: f32) -> f32 {
    return smoothstep(0.3, 0.9, red);
}

// The player's colour as a surface wears it: on matte paint as bright as Forged Alliance lights it (its light multiplies
// the colour as it does the paint, which the converter has brightened), if no brighter than a white paint; polished,
// a little darker, as TA's units wear it.
fn worn(player: vec3<f32>, mirror: f32) -> vec3<f32> {
    let most = max(max(player.r, player.g), max(player.b, 0.01));
    return player * mix(min(1.5, 0.9 / most), 0.85, mirror);
}

// The player's colour laid on a paint (sRGB) as Forged Alliance lays it, in the measure both are painted in (blended as
// light is, a panel marked by half was pale grey), and polished as far as it mirrors its surroundings.
fn laid_on(paint: vec3<f32>, player: vec3<f32>, mark: f32, mirror: f32) -> vec3<f32> {
    let colour = srgb_to_linear(mix(paint, linear_to_srgb(worn(player, mirror)), mark));
    // (Ever less the brighter the paint is: the Galactic Colossus' white armour burnt out.)
    let polished = colour * mix(MIRROR_SILVER, vec3<f32>(MIRROR_COLOUR), mark);
    return mix(colour, polished / (1.0 + 0.6 * polished), mirror);
}

// The player's colour as a play of light, not a paint (the Seraphim's lines), by how squarely the surface faces the eye:
// near white seen square on, the colour as it turns, with a paler band beside it (red's towards orange, green's towards
// teal, blue's towards cyan), deep where it stands slantwise, and bright again at a hull's edges. (Never out: whose unit
// it is shows from everywhere. And a black player's lines are a dull gold, or nobody saw them on a black hull.)
fn lustre(player: vec3<f32>, squarely: f32) -> vec3<f32> {
    let turned = pow(1.0 - saturate(squarely), 0.6);
    let near = 1.0 - smoothstep(0.24, 0.5, turned);
    let far = smoothstep(0.66, 0.88, turned);
    let hot = 1.0 - smoothstep(0.02, 0.14, turned);
    let band = vec2<f32>(turned - 0.2, turned - 0.88) / vec2<f32>(0.05, 0.06);
    let pale = exp(-band.x * band.x) + exp(-band.y * band.y);
    let level = dot(player, vec3<f32>(0.2126, 0.7152, 0.0722));
    let own = player + vec3<f32>(0.11, 0.075, 0.035) * (1.0 - smoothstep(0.02, 0.08, level));
    let beside = own + vec3<f32>(0.0, 0.5 * own.r + 0.75 * own.b, 0.75 * own.g);
    return mix(own, beside, 0.6 * pale) * (0.3 + near + 0.6 * far) + (own * 0.4 + vec3<f32>(0.5)) * hot * 0.5;
}

// A lustre's finish: black chrome under the player's colour as light.
fn lustrous(base: vec3<f32>, p: SurfacedPaint, rough: f32) -> SurfacedFinish {
    var f: SurfacedFinish;
    let mirror = mirroring(p.map.r) * (1.0 - p.burnt);
    let light = lustre(p.player, p.squarely) * p.map.a * (1.0 - p.burnt);
    f.albedo = (base * LUSTRE_SHADE + LUSTRE_CHROME * mirror) * (1.0 - 0.6 * p.map.a) + light * 0.4;
    f.glow = light * 0.5;
    f.material = vec2<f32>(mix(mix(rough, 0.2, mirror), 0.9, p.burnt), mirror * 0.92);
    return f;
}

// Reborn's finish.
fn surfaced_finish(p: SurfacedPaint) -> SurfacedFinish {
    var f: SurfacedFinish;
    let paint = srgb_to_linear(p.paint);
    let team = p.map.a;
    // What mirrors its surroundings is polished metal, in its paint's tint, the player's colour's too (the Aeon's).
    let mirror = mirroring(p.map.r) * (1.0 - p.burnt);
    // The gloss map's outlines (glossier than round about): the panels' edges, where Forged
    // Alliance's highlights catch, worn to bare metal; the rest is paint, as glossy as the gloss
    // map is round about (its outlines left out: they glittered all over every panel).
    let edge = saturate((p.map.g - p.wide.g) * 3.0) * (1.0 - team) * (1.0 - mirror) * (1.0 - p.burnt);
    let lum = dot(paint, vec3<f32>(0.2126, 0.7152, 0.0722));
    let hi = max(max(paint.r, paint.g), paint.b);
    let chroma = (hi - min(min(paint.r, paint.g), paint.b)) / max(hi, 1e-3);
    // Cold greys lose most of their cast (the UEF's blue-grey becomes gunmetal; the Cybran's warm black stays as it is),
    // coloured paint keeps it; the paint's own painted highlights (its sheen streaked over the panels, which under
    // Reborn's light read as frost) rise on a shoulder, so the light shines on the metal itself.
    // (Saturation reckoned in light's own measure, where a grey's cast is half again its painted
    // one: the UEF's paint about 0.36.)
    let cold = smoothstep(0.0, 0.2, (paint.b - paint.r) / max(hi, 1e-3));
    var base = mix(paint, vec3<f32>(lum), SURFACED_GREYS * cold * (1.0 - smoothstep(0.3, 0.7, chroma)));
    let shouldered = select(lum, SURFACED_KNEE + (lum - SURFACED_KNEE) * SURFACED_SHOULDER, lum > SURFACED_KNEE);
    base *= SURFACED_GAIN * shouldered / max(lum, 1e-4);
    let gloss = saturate(p.wide.g * 1.4);
    if (p.finish == LUSTRE) {
        return lustrous(base, p, mix(0.7, 0.4, gloss));
    }
    base = laid_on(linear_to_srgb(base), p.player, team, mirror);
    base = mix(base, base * 1.3 + vec3<f32>(0.02), edge * SURFACED_EDGES);
    // Matte paint (as glossy as the gloss map says round about), its edges smoother, polished
    // metal smoothest; soot rough.
    let rough = mix(mix(mix(0.8, 0.46, gloss), 0.3, edge * 0.8), MIRROR_ROUGH, mirror);
    f.albedo = base;
    f.glow = vec3<f32>(0.0);
    f.material = vec2<f32>(mix(rough, 0.9, p.burnt), max(mirror * MIRROR_METAL, edge * 0.75) * (1.0 - p.burnt));
    return f;
}

// Enhanced Classic's finish: Forged Alliance's paint as it is.
fn surfaced_as_painted(p: SurfacedPaint) -> SurfacedFinish {
    var f: SurfacedFinish;
    let rough = mix(0.82, 0.2, p.map.g);
    if (p.finish == LUSTRE) {
        return lustrous(srgb_to_linear(p.paint), p, rough);
    }
    let mirror = mirroring(p.map.r) * (1.0 - p.burnt);
    f.albedo = laid_on(p.paint, p.player, p.map.a, mirror);
    f.glow = vec3<f32>(0.0);
    f.material = vec2<f32>(mix(rough, MIRROR_ROUGH, mirror), mirror * MIRROR_METAL);
    return f;
}

// The lights that run through a great hull (the CZAR's), where its paint is cut out: waves of them passing along it,
// and sparks among them.
fn running_lights(uv: vec2<f32>) -> vec3<f32> {
    let t = frame.world.x;
    let waves = value_noise3(vec3<f32>(uv * vec2<f32>(22.0, 14.0) - vec2<f32>(t * 0.45, t * 0.07), t * 0.1));
    let sparks = value_noise3(vec3<f32>(uv * 150.0 + vec2<f32>(t * 1.3, -t * 0.3), t * 0.9));
    return vec3<f32>(0.2, 0.7, 1.0) * (0.12 + 1.5 * smoothstep(0.42, 0.8, waves) + 0.9 * smoothstep(0.55, 0.9, sparks));
}

fn model_surface(in: VOut, front: bool) -> Surface {
    var s: Surface;
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    s.albedo = in.color;
    s.normal = n;
    s.wear = 0.0;
    s.glow = vec3<f32>(0.0);
    s.occlusion = 1.0;
    s.material = in.material;
    s.sheen = 0.0;
    s.rim_normal = n;
    // (Derivatives of the unwrapped coordinates, so a running tread's wrap leaves no seam.)
    let duv_x = dpdx(in.uv);
    let duv_y = dpdy(in.uv);
    let position_x = dpdx(in.world);
    let position_y = dpdy(in.world);
    // (And of the place in the piece, and the edges' distances, for a livery.)
    let local_x = dpdx(in.local);
    let local_y = dpdy(in.local);
    let edges_x = dpdx(in.edge_dist);
    let edges_y = dpdy(in.edge_dist);
    let edge_aa = abs(edges_x) + abs(edges_y);
    let edges = edge_wear(in.edge_dist, in.edge_weight);
    let layer = in.layer & 0xFFFFu;
    let next = in.layer >> 16u;
    let footprint = max(length(local_x), length(local_y));
    // (How far an animated texture has faded into its next frame.)
    let fading = select(0.0, fract(frame.world.x * 8.0), next != layer);
    // Reborn's redrawn paint in its style; but a livery laid over TA's own paint (Heritage's)
    // shows the paint as TA drew it there too.
    let painted = (in.emissive & 128u) != 0u;
    let bank = liveries.banks[select(0u, 1u, (in.emissive & 256u) != 0u)];
    let reborn_paint = frame.ao_map.w > 0.5 && !(painted && livery_original(bank));
    // What Reborn's paint is made of there (not a lamp's glass, nor a surface of its own).
    let steel = reborn_paint && (in.emissive & 513u) == 0u;
    var close = vec4<f32>(0.5, 1.0, 0.0, 0.5);
    var broad = vec4<f32>(0.5, 0.5, 0.0, 0.0);
    var wall = 0.0;
    var plate = Plate(1e4, 0.0, 0.0, 0.0, vec2<f32>(0.0));
    if (steel) {
        plate = plate_at(in.plates.x, in.plates.y & 3u, in.edge_dist, max(footprint, 1e-4));
        let laid = laid_flat(in.local, local_x, local_y);
        // (Each plate weathered on its own: the wear stops at its edges.)
        let own = plate.number * vec2<f32>(0.381, 0.617);
        close = textureSampleGrad(unit_material, material_sampler, laid.uv / PAINT_TILE + own, UNIT_PAINT, laid.dx / PAINT_TILE, laid.dy / PAINT_TILE);
        broad = textureSampleGrad(unit_material, material_sampler, laid.uv / WEATHER_TILE + own, UNIT_WEATHER, laid.dx / WEATHER_TILE, laid.dy / WEATHER_TILE);
        wall = laid.wall;
    }
    if ((in.emissive & 512u) != 0u) {
        // A model's own surface: its material's colour, the player's colour where its specular
        // map's alpha says, its gloss and mirroring (green and red), its lights (blue), and its
        // normal map's relief (x in alpha, y in green). Not read yet: its colour on average.
        let words = vec3<u32>(surface_slots[layer * 3u], surface_slots[layer * 3u + 1u], surface_slots[layer * 3u + 2u]);
        if (all(words != vec3<u32>(0xFFFFFFFFu))) {
            let paint = surface_texel(words.x, in.uv, duv_x, duv_y);
            var p: SurfacedPaint;
            p.map = surface_texel(words.y, in.uv, duv_x, duv_y);
            let relief = surface_texel(words.z, in.uv, duv_x, duv_y);
            p.burnt = f32(in.tint >> 24u) / 255.0;
            p.player = player_colour((in.tint >> 8u) & 255u, p.burnt);
            p.finish = slot_finish(words.y);
            let lit = 1.0 - f32(in.flags >> 24u) / 255.0;
            // (Direct3D's way: x along u, y along v, down the picture.)
            let xy = vec2<f32>(relief.a, relief.g) * 2.0 - 1.0;
            let z = sqrt(max(1.0 - dot(xy, xy), 0.0));
            s.normal = mapped_normal(n, position_x, position_y, duv_x, duv_y, vec3<f32>(xy, z) * 0.5 + 0.5);
            p.squarely = dot(s.normal, normalize(frame.camera_pos.xyz - in.world));
            var f: SurfacedFinish;
            if (reborn_paint) {
                // Reborn's: its paint sharp where it is magnified, finished as Reborn finishes
                // TA's (see `surfaced_finish`), lit as every model is (no sheen of Forged
                // Alliance's: its cool highlight over the paint read as frost).
                p.paint = surface_sharp(words.x, in.uv, duv_x, duv_y, paint).rgb;
                p.wide = surface_texel(words.y, in.uv, duv_x * 6.0, duv_y * 6.0);
                f = surfaced_finish(p);
            } else {
                p.paint = paint.rgb;
                f = surfaced_as_painted(p);
                // (Its sheen where it is painted rather than polished: polished metal shines as
                // metal does. A burnt-out wreck's sooted paint shines no more.)
                s.sheen = p.map.g * (1.0 - mirroring(p.map.r)) * (1.0 - p.burnt);
            }
            s.albedo = f.albedo;
            s.material = f.material;
            s.glow += (f.albedo * p.map.b * 2.5 + f.glow) * lit;
            if (p.finish == ENERGY) {
                s.glow += running_lights(in.uv) * (1.0 - paint.a) * (1.0 - p.burnt) * lit;
            }
        }
    } else if (layer != 0xFFFFu) {
        let uv = select(in.uv, vec2<f32>(fract(in.uv.x), in.uv.y), (in.emissive & 8u) != 0u);
        if ((in.emissive & 64u) != 0u) {
            if ((in.emissive & 256u) != 0u) {
                s.albedo = textureSampleGrad(enemy_skin_textures, tex_sampler, uv, layer, duv_x, duv_y).rgb;
            } else {
                s.albedo = textureSampleGrad(skin_textures, tex_sampler, uv, layer, duv_x, duv_y).rgb;
            }
        } else if (reborn_paint) {
            // (Read a hair off, by the grain: the paint's edges come out sprayed at the grain's
            // fineness, not blurred between the texture's texels.)
            let off = uv + vec2<f32>(close.r - 0.5, close.a - 0.5) * select(BRUSH, SPRAY, (in.plates.y & 4u) != 0u);
            var colour = reborn_colour(off, layer, duv_x, duv_y);
            var finish = reborn_finish(uv, layer, duv_x, duv_y);
            if (fading > 0.0) {
                colour = mix(colour, reborn_colour(uv, next, duv_x, duv_y), fading);
                finish = mix(finish, reborn_finish(uv, next, duv_x, duv_y), fading);
            }
            s.albedo = colour.rgb;
            s.occlusion *= colour.a;
            s.material = finish.ba;
            s.normal = mapped_normal(n, position_x, position_y, duv_x, duv_y, packed_normal_texel(finish.rg));
        } else {
            let texel = crisp_texels(uv, duv_x, duv_y);
            s.albedo = classic_paint(texel, layer, duv_x, duv_y).rgb;
            if (fading > 0.0) {
                s.albedo = mix(s.albedo, classic_paint(texel, next, duv_x, duv_y).rgb, fading);
            }
        }
    } else if ((in.emissive & 8u) != 0u) {
        // Reborn's tracks running: the band's links, a road wheel's lug nuts.
        s.albedo *= kit_tread(in.uv, (in.emissive & 2u) != 0u, max(length(duv_x), length(duv_y)), in.state.zw);
    }
    // (TA's own paint under a livery, Heritage's, is as Enhanced Classic draws it, its edges rounded
    // in a fine line too; Reborn's plates meet in hard ones, see `war_paint`.)
    let reborn = reborn_paint;
    // TA's palette colours were chosen for its own light, often near white for the lit side of
    // a shaded part (a dish's back, a dome): under Reborn's sun they would blow out to blank
    // white. Their brighter shades come down, the darker ones hardly.
    // (A face's paint before its mottle: what a livery reads its light and dark against.)
    var mean = s.albedo;
    if ((in.emissive & 32u) != 0u) {
        if (reborn) {
            s.albedo /= 1.0 + 0.6 * dot(s.albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
        }
        mean = s.albedo;
        // They are painted metal as much as the textured faces round them: Enhanced Classic's
        // wear a faint mottle of weather (fixed to the piece), TA's flat colour worn a little as
        // its edges are; Reborn's are of its material as every face is (`war_paint`).
        if (!reborn) {
            let mottle = value_noise3(in.local * 0.22) * 0.65 + value_noise3(in.local * 0.9 + vec3<f32>(7.1)) * 0.35;
            s.albedo *= 1.0 + (mottle - 0.5) * 0.08;
        }
    }
    // A skin's livery (livery.wgsl, model/skin.rs): its paint over the face's, trim along the
    // convex edges, worn through to the metal and dirtied as much as it says.
    var worn = 1.0;
    if (painted) {
        let l = bank;
        if (layer != 0xFFFFu) {
            mean = texture_mean(layer, reborn_paint);
        }
        let trim = select(0.0, livery_trim(in.edge_dist, in.edge_weight, edge_aa), l.trim.w > 0.5);
        s.albedo = livery_paint(l, s.albedo, mean, in.local, cross(local_x, local_y), footprint, trim);
        s.material = livery_material(l, s.material);
        let bare = livery_chips(l, in.local, in.edge_dist, in.edge_weight, edge_aa);
        // (Bare steel, brushed bright.)
        s.albedo = mix(s.albedo, vec3<f32>(0.46, 0.45, 0.43) * (0.8 + 0.4 * livery_noise(in.local * 1.7)), bare);
        s.material = mix(s.material, vec2<f32>(0.36, 0.6), bare);
        let dirt = livery_grime(l, in.local, saturate(-edges), saturate(-n.y));
        s.albedo = mix(s.albedo, s.albedo * vec3<f32>(0.45, 0.41, 0.36) + vec3<f32>(0.010, 0.009, 0.007), dirt);
        s.material = vec2<f32>(mix(s.material.x, 0.92, dirt * 0.6), s.material.y * (1.0 - dirt * 0.5));
        // (Reborn's own wear below it, as much as the livery's up to Reborn's.)
        worn = min(l.weather.x * 2.0, 1.0);
    }
    if (!reborn) {
        s.normal = bevelled(s.normal, in.world, in.edge_dist, in.edge_weight, 0.28, 0.7);
    }
    if ((in.tint & 255u) > 0u) {
        // The white frame's brightest shade (about 230 of 255) becomes the player's colour.
        s.albedo = s.albedo / 0.79 * team_cb((in.tint & 255u) - 1u);
    }
    // Art direction is independent of camera and the terrain's HD-surface preference: Enhanced
    // Classic keeps the original paint, its edges a little lighter; Reborn's is painted steel.
    if (steel) {
        war_paint(&s, close, broad, wall, in.edge_dist, in.edge_weight, edge_aa, footprint, plate, in.weather, (in.plates.y & 8u) != 0u, (in.tint & 0x10000u) != 0u, (in.emissive & 32u) != 0u && (in.plates.y & 16u) != 0u, worn);
        if (any(plate.lean != vec2<f32>(0.0))) {
            // (Towards the third edge and the second: against the first's and the last's distance.)
            let to_third = up_slope(position_x, position_y, edges_x.x, edges_y.x);
            let to_second = up_slope(position_x, position_y, edges_x.w, edges_y.w);
            s.normal = normalize(s.normal + to_third * plate.lean.x + to_second * plate.lean.y);
        }
    } else if (!reborn) {
        let wear = edges * 0.38 * worn;
        s.wear = wear;
        s.albedo = s.albedo * (1.0 + 0.36 * max(wear, 0.0)) + vec3<f32>(0.018) * max(wear, 0.0);
        s.albedo *= 1.0 + 0.55 * min(wear, 0.0);
    }
    if (in.state.y > 0.02) {
        var glow = vec3<f32>(0.0);
        let scorch = battle_damage(in.local, in.state.y, &glow);
        s.albedo = mix(s.albedo, s.albedo * 0.28 + vec3<f32>(0.014, 0.011, 0.008), scorch * 0.88);
        s.wear *= 1.0 - scorch;
        s.sheen *= 1.0 - scorch;
        s.glow += glow;
    }
    return s;
}

// A model under construction (`in.state.x` of it done): the nano-lathe builds it up from the
// ground, unevenly (the front wanders with a noise fixed to its pieces). What is built is the
// model as lit (`lit`); the front being lathed glows in the stream's colour `tint`; what is not
// built yet is a dim hologram of itself: its form still shaded, a lattice of glowing lines and
// a fresnel rim in that colour, faint scan lines drifting up it.
// `fw`: the screen derivatives (fwidth) of the piece position and of the height.
fn under_construction(lit: vec3<f32>, in: VOut, n: vec3<f32>, v: vec3<f32>, tint: vec3<f32>, scan: f32, fw: vec4<f32>) -> vec3<f32> {
    let above = in.world.y - ground_height(in.world.xz);
    let threshold = 0.02 + 0.95 * (saturate(above / 56.0) * 0.75 + value_noise3(in.local * 0.09) * 0.25);
    let width = max(fw.w / 56.0 * 0.75 + length(fw.xyz) * 0.09 * 0.25, 0.004);
    let done = smoothstep(threshold - width, threshold + width, in.state.x);
    let front = 1.0 - smoothstep(0.0, 0.025 + width, abs(in.state.x - threshold));
    // The lattice: where the surface crosses planes 6 model units apart along each axis.
    let q = in.local / 6.0;
    let d = abs(fract(q + 0.5) - 0.5);
    let w = max(fw.xyz / 6.0 * 1.2, vec3<f32>(1e-4));
    let lines = 1.0 - smoothstep(vec3<f32>(0.0), w, d);
    let lattice = max(max(lines.x, lines.y), lines.z);
    let rim = pow(1.0 - saturate(abs(dot(n, v))), 3.0);
    let form = dot(lit, vec3<f32>(0.2126, 0.7152, 0.0722));
    let hologram = tint * (0.05 + form * 0.35 + rim * 0.55 + lattice * 0.7 + scan * 0.06);
    return mix(hologram, lit, done) + tint * front * 2.2;
}

// How much of a cloaked unit (only its own side sees it) is drawn: a third or so, more towards
// its edges so the silhouette reads, rippling like heat haze. A building's plan is a steadier
// hologram, half there.
fn cloak_share(in: VOut, n: vec3<f32>) -> f32 {
    let v = normalize(frame.camera_pos.xyz - in.world);
    let edge = pow(saturate(1.0 - dot(n, v)), 2.0);
    if ((in.flags & 2u) != 0u) {
        return 0.42 + 0.3 * edge;
    }
    let ripple = sin(in.local.y * 0.35 + frame.world.x * 5.0 + in.world.x * 0.05) * 0.5 + 0.5;
    return 0.22 + 0.35 * edge + 0.1 * ripple;
}

// (Its samples: all of them, but a cloaked unit's or a planned building's share, see
// `handover_mask`: multisampled, a translucent veil rather than a screen door.)
@fragment
fn fs_main(in: VOut, @builtin(front_facing) front: bool) -> Covered {
    // (A portrait of a unit standing on land: nothing of it under the ground, model.rs
    // `FLAG_ABOVE_GROUND`.)
    if ((in.flags & 128u) != 0u && in.world.y < 0.0) {
        discard;
    }
    let surface = model_surface(in, front);
    var out: Covered;
    out.color = shade_model(in, surface, in.flags);
    out.mask = 0xFFFFFFFFu;
    if ((in.flags & 4u) != 0u) {
        out.mask = handover_mask(in.clip.xy, cloak_share(in, surface.normal), SCENE_SAMPLES);
        if (out.mask == 0u) {
            discard;
        }
    }
    // (A structure remembered, a little less there than one that is.)
    if ((in.flags & 64u) != 0u) {
        out.mask = handover_mask(in.clip.xy, 0.86, SCENE_SAMPLES);
        if (out.mask == 0u) {
            discard;
        }
    }
    return out;
}

@fragment
fn fs_backs() -> @location(0) vec4<f32> {
    return vec4<f32>(8.0, 0.0, 8.0, 1.0);
}

// Models mirrored in the water (the reflection pass, see reflection.rs): only what stands above
// it where the water can show it, and without the selection highlight.
@fragment
fn fs_reflection(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let surface = model_surface(in, front);
    if (!seen_in_water(in.world) || ((in.flags & 4u) != 0u && handover_mask(in.clip.xy, cloak_share(in, surface.normal), 1u) == 0u)) {
        discard;
    }
    return shade_model(in, surface, in.flags & ~1u);
}

// A Blinn-Phong exponent widened as the specular anti-aliasing widens a GGX highlight: the
// exponent's roughness (alpha squared about 2 / (power + 2)) grown by `widen`.
fn widened_power(power: f32, widen: f32) -> f32 {
    return max(2.0 / (2.0 / (power + 2.0) + widen) - 2.0, 1.0);
}

// What the flashes and fires round a unit throw on it all together: as they add up to a knee a
// single shot or blast stays under, then ever less, to LIGHT_KNEE + LIGHT_ROOM at the most, in
// their own hue. (Added up freely, a dozen shots at once lit a hull many times over, and it
// burnt out to white for a frame or two.)
const LIGHT_KNEE: f32 = 1.2;
const LIGHT_ROOM: f32 = 1.4;

fn held_light(light: vec3<f32>) -> vec3<f32> {
    let l = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    let over = max(l - LIGHT_KNEE, 0.0);
    return light * (min(l, LIGHT_KNEE) + over / (1.0 + over / LIGHT_ROOM)) / max(l, 1e-4);
}

// How thin a film of rain water lies on a model's own surface, against TA's models (see
// `rain_film`).
const SURFACED_FILM: f32 = 0.35;

// What a film of rain water on a model's own surface (Supreme Commander's) mirrors towards the eye
// `v` (rgb), and how much of it (a: Fresnel's share, thinned); `shade_model` lays it on as wet as
// the world is. On TA's models the film lies on the shading normal, the paint's relief, and
// mirrors the sky all round. Here it lies on the face (`face`), as water levels the relief:
// Forged Alliance's normal maps are baked from finer models and turn a fifth of the UEF land
// factory's texels more than 44 degrees off its faces, so on them the film was grazing, near
// white, along every bevel and panel line. It mirrors the ground below the horizon, as the
// paint's own reflection does (seen from above, a building's sides mirrored the bright haze), and
// it is laid thinner over the dark paint, as the selection's lift is: as strong as on TA's paint,
// an even sheen of the sky washed it out to frost, the whiter as a shower passed and the sky
// cleared.
fn rain_film(face: vec3<f32>, v: vec3<f32>, ground: vec3<f32>) -> vec4<f32> {
    let r = reflect(-v, face);
    let sky_col = select(frame.fog.rgb, mix(frame.fog.rgb, frame.sky_zenith.rgb, saturate(r.y * 1.5)), frame.sky.w > 0.5);
    let fresnel = 0.03 + 0.97 * pow(saturate(1.0 - dot(face, v)), 5.0);
    return vec4<f32>(mix(ground * 0.8, sky_col, smoothstep(-0.12, 0.08, r.y)), fresnel * SURFACED_FILM);
}

// Lit colour of a model fragment; `flags` = the instance's flags (see model.rs).
fn shade_model(in: VOut, surface: Surface, flags: u32) -> vec4<f32> {
    // (Derivatives for the build effect, taken while every pixel runs alike.)
    let fw = vec4<f32>(fwidth(in.local), fwidth(in.world.y));
    let style = select(0.30, 1.0, frame.ao_map.w > 0.5);
    // (Reborn's painted steel is matte: no lacquer, a lower rim. A surface of its own, Supreme
    // Commander's, is lit as it was.)
    let matte = style > 0.5 && (in.emissive & 512u) == 0u;
    // Wet from the rain: darker, and shinier (below).
    let wet = frame.rain.x;
    let albedo = surface.albedo * (1.0 - 0.18 * wet);
    let v = normalize(frame.camera_pos.xyz - in.world);
    // A normal the paint's relief or a bevel turns away from the eye (a face seen edge-on) is
    // bent back to just face it: turned away, its highlight and its Fresnel ran to their
    // brightest along the outline, a pixel here and there.
    let n = normalize(surface.normal + v * max(0.05 - dot(surface.normal, v), 0.0));
    // Specular anti-aliasing (geometric, after Kaplanyan and Tokuyoshi): where the normal turns
    // within a pixel (the paint's panel lines, a gap between plates, a bevelled edge, a rivet,
    // a small part's curve) a highlight narrower than the pixel lit it in some frames and missed
    // it in others as the unit or the camera moved, and edges and rivets glittered. Each
    // highlight is widened by as much as the normal varies over the pixel (squared roughness
    // grows by it), so it spreads to what the pixel can show, dimmer but steady.
    let dndx = dpdx(n);
    let dndy = dpdy(n);
    let widen = min(0.5 * (dot(dndx, dndx) + dot(dndy, dndy)), 0.18);
    let l = frame.sun_dir.xyz;
    let ndl = max(dot(n, l), 0.0);
    // Ray traced where the depth prepass saw this very surface (raytrace.rs).
    let rt = rt_visibility(in.clip);
    var shadow = 1.0;
    if (rt.traced) {
        shadow = min(min(mix(1.0, rt.sun, frame.screen.w), rt_feature_shadow(in.world, n)), terrain_sunlight(in.world));
    } else {
        shadow = shadow_factor(in.world, n);
    }
    if (frame.clouds.x > 0.0) {
        shadow *= cloud_light(in.world);
    }

    // Hemisphere ambient: cool sky from above, warm bounce from the ground. It takes on the
    // colour of the light on the painted ground (dusk's warmth, the moon's blue; nothing by
    // TA's own light), so models stand in the same light as the ground around them.
    let sky = frame.ambient.rgb * mix(vec3<f32>(1.0), frame.daylight.rgb, 0.6);
    var ground = frame.ambient.rgb * vec3<f32>(0.75, 0.62, 0.5);
    var ambient = mix(ground, sky, n.y * 0.5 + 0.5);
    if (frame.ground_bounce.a > 0.0) {
        ambient = mix(ambient, sky_and_ground_light(n, ground), frame.ground_bounce.a);
    }
    // On lava worlds the melt glows on the hull from below (and metal mirrors it).
    let lava = lava_light(in.world);
    ambient += lava_on(lava, n);
    ground += lava;

    // Metal-ish Blinn-Phong highlight, strongest on bright (painted metal) texels and on edges
    // worn to bare metal.
    let h = normalize(l + v);
    let spec_mask = 0.25 + 0.75 * smoothstep(0.1, 0.6, dot(albedo, vec3<f32>(0.333))) + 0.8 * max(surface.wear, 0.0);
    let spec = pow(max(dot(n, h), 0.0), widened_power(48.0, widen)) * 0.55 * spec_mask * (1.0 + 1.5 * wet);
    // Rim light keeps silhouettes readable against busy terrain (a model's own surface by its
    // faces' own normals: `Surface::rim_normal`).
    let surfaced = (in.emissive & 512u) != 0u;
    let rim = pow(saturate(1.0 - dot(select(n, normalize(surface.rim_normal), surfaced), v)), 4.0) * 0.25;

    let sun = frame.sun_color.rgb * frame.sun_dir.w;
    // Dynamic point lights (explosions, muzzle flashes, lasers): diffuse plus a metal glint.
    var pl = point_lights_eval(in.world, n, v, widened_power(32.0, widen));
    pl.diffuse = held_light(pl.diffuse * rt.point);
    pl.specular = held_light(pl.specular * rt.point);
    // Near the ground, whatever stands there (the model's own footprint included) hides part
    // of the sky: the ambient light fades, direct light a little (perspective camera).
    var ao = rt.ao * surface.occlusion;
    if (frame.ao.z > 0.0) {
        ao *= near_ground_occlusion(in.world, in.world.y - ground_height(in.world.xz), 8.0);
    }
    let direct = 0.5 + 0.5 * ao;
    // (The sky's light alone: as deep as the shadows are set.)
    ao *= sky_in_shadow(ndl, shadow);
    var color = albedo * (ambient * ao + (sun * ndl * shadow * 1.1 + pl.diffuse) * direct)
        + (sun * spec * shadow + pl.specular * spec_mask * 0.5) * direct + ambient * rim * ao;
    // HD surfaces: bright painted metal mirrors the sky above and the ground below (Fresnel:
    // most at grazing angles).
    if (style > 0.0) {
        let r = reflect(-v, n);
        var sky_col = frame.ambient.rgb * 1.4;
        if (frame.sky.w > 0.5) {
            sky_col = mix(frame.fog.rgb, frame.sky_zenith.rgb, saturate(r.y * 1.5));
        }
        let env = mix(ground * 0.8, sky_col, smoothstep(-0.25, 0.2, r.y));
        let fresnel = 0.04 + 0.96 * pow(saturate(1.0 - dot(n, v)), 5.0);
        color += env * spec_mask * fresnel * 0.6 * style * mix(0.5, 1.0, shadow) * ao;
    }
    // HD surfaces: physically based light. What the surface is made of is read from its paint:
    // pale, neutral texels and edges worn bright are bare metal (it mirrors in its own colour),
    // coloured ones paint under a lacquer, near-black ones rubber and shadowed detail. GGX
    // highlights with Smith visibility and Schlick's Fresnel; the sky and the ground mirrored,
    // blurred by roughness.
    if (style > 0.0) {
        let lum = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
        let hi_c = max(max(albedo.r, albedo.g), albedo.b);
        let chroma = (hi_c - min(min(albedo.r, albedo.g), albedo.b)) / max(hi_c, 1e-3);
        let physical = (in.emissive & 16u) != 0u || (frame.ao_map.w > 0.5 && (in.layer & 0xFFFFu) != 0xFFFFu);
        let metal = select(saturate(smoothstep(0.2, 0.48, lum) * (1.0 - smoothstep(0.08, 0.3, chroma)) + max(surface.wear, 0.0) * 0.9), saturate(surface.material.y + max(surface.wear, 0.0) * 0.35), physical);
        let dark = 1.0 - smoothstep(0.02, 0.1, lum);
        let rough = clamp(select(mix(mix(0.5, 0.27, metal), 0.85, dark), surface.material.x, physical) * (1.0 - 0.45 * wet), 0.08, 1.0);
        let f0 = mix(vec3<f32>(0.04), albedo * 1.15, metal);
        let diffuse = albedo * (1.0 - 0.72 * metal);
        let a2 = min(rough * rough * rough * rough + widen, 1.0);
        let a = sqrt(a2);
        let nh = saturate(dot(n, h));
        let nv = max(dot(n, v), 1e-3);
        let vh = saturate(dot(v, h));
        let dd = nh * nh * (a2 - 1.0) + 1.0;
        let ggx = a2 / (PI * dd * dd);
        let k = a * 0.5;
        let vis = 0.25 / ((nv * (1.0 - k) + k) * (ndl * (1.0 - k) + k));
        let fres = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
        // (Capped well below the brightest a pinpoint could reach: the anti-aliasing above
        // widens what a pixel cannot show, and what it can show needs no more to read as a
        // glint; brighter, a texel's sparkle bloomed into a blinking halo.)
        let highlight = min(ggx * vis, 30.0) * fres * ndl;
        let env_f = f0 + (max(vec3<f32>(1.0 - rough), f0) - f0) * pow(saturate(1.0 - nv), 5.0);
        var env = model_env(reflect(-v, n), sqrt(a), ground);
        if (matte && surface.material.y > CHROME_METAL) {
            // (A dull sheet of steel shows the sky as light more than as blue: mirrored whole, a
            // tank's covers were ice beside its hull.)
            env = mix(env, vec3<f32>(dot(env, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.7);
        }
        // Ray traced: the units and buildings around mirrored in smooth metal and paint (one
        // ray a pixel: on rougher surfaces, which would blur them, it would only sparkle). None in
        // Reborn's steel, dull all over: worn smoother in patches, wet above all, it showed them in
        // those patches alone, as grain. (With no other surface about, the rays are not traced:
        // lib.rs's `model_reflections`.)
        if (!matte) {
            let mirrored = rt_reflection(in.clip);
            env = mix(env, mirrored.rgb, mirrored.a * (1.0 - smoothstep(0.15, 0.5, rough)));
        }
        // A satin lacquer over the paint: a second, faint highlight (military paint, not a
        // toy's gloss).
        let coat = select((1.0 - metal) * (1.0 - dark) * 0.08, 0.0, matte);
        let ca2 = 0.006;
        let cd = nh * nh * (ca2 - 1.0) + 1.0;
        let clear = min(ca2 / (PI * cd * cd), 120.0) * 0.25 * (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * ndl * coat;
        var pbr = diffuse * ambient * ao
            + (sun * (diffuse * ndl * 1.1 + highlight + clear) * shadow + pl.diffuse * diffuse + pl.specular * mix(vec3<f32>(0.3), min(albedo * 1.7, vec3<f32>(1.0)), metal)) * direct
            + env * env_f * mix(0.45, 1.0, metal) * ao * mix(0.55, 1.0, shadow)
            + ambient * rim * ao * select(0.6, 0.35, matte);
        color = mix(color, pbr, style);
    }
    // A model's own surface: the broad, cool sheen Forged Alliance lights its units' metal with
    // (as strong as its specular map's green says), where the sun glances off towards the eye.
    if (surface.sheen > 0.0) {
        let glance = pow(saturate(dot(reflect(-l, n), v)), SHEEN_POWER);
        color += sun * vec3<f32>(0.6, 0.78, 0.95) * (glance * surface.sheen * SHEEN * shadow * direct);
    }
    // A film of rain water mirrors the sky on every surface (on a model's own, see `rain_film`).
    if (wet > 0.0) {
        let r = reflect(-v, n);
        var sky_col = select(frame.fog.rgb, mix(frame.fog.rgb, frame.sky_zenith.rgb, saturate(r.y * 1.5)), frame.sky.w > 0.5);
        var fresnel = 0.03 + 0.97 * pow(saturate(1.0 - dot(n, v)), 5.0);
        if (surfaced) {
            let film = rain_film(normalize(surface.rim_normal), v, ground);
            sky_col = film.rgb;
            fresnel = film.a;
        }
        color += sky_col * fresnel * 0.5 * wet * ao;
    }
    // Embers of battle damage glow by themselves.
    color += surface.glow;

    // Hit: a hot flash on the hull, brightest along the silhouette (bits 8-15 of the flags).
    let hit = f32((flags >> 8u) & 0xFFu) / 255.0;
    if (hit > 0.0) {
        color += vec3<f32>(1.0, 0.6, 0.3) * hit * (0.18 + rim * 6.0);
    }
    // Paralysed: electric blue crawling over the hull in bands, along the silhouette most, and
    // fine arcs running across it.
    if ((flags & 32u) != 0u) {
        let t = frame.world.x;
        let crawl = sin(in.local.y * 0.9 + in.local.x * 0.6 - t * 7.0) * sin(in.local.z * 0.8 - in.local.y * 0.3 + t * 4.5);
        let k = 0.3 + 0.7 * crawl * crawl;
        let arc = pow(saturate(1.0 - abs(sin(in.local.x * 0.45 + in.local.z * 0.35 + sin(in.local.y * 0.7 + t * 3.0) * 1.5 + t * 9.0))), 28.0);
        color += vec3<f32>(0.3, 0.62, 1.0) * k * (0.35 + rim * 6.0) + vec3<f32>(0.55, 0.8, 1.0) * arc * 1.6;
    }
    // Lights (lamps, beacons, glows) shine by themselves: their bright texels as bright as their
    // paint whatever light falls on them, and a little over in HDR for the bloom, their pattern
    // kept (not washed out to white by the sun and the glow added up). Only while the unit
    // works: switched off, unpowered or stunned, they are paint (bits 24-31 of the flags, how far
    // they are out, model.rs `FLAG_LIGHTS_OUT_SHIFT`).
    if ((in.emissive & 1u) != 0u) {
        let lum = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
        let shines = smoothstep(0.08, 0.45, lum) * (1.0 - f32(flags >> 24u) / 255.0);
        color = mix(color, albedo, 0.7 * shines) + albedo * shines * mix(0.35, 0.25, style);
    }
    if ((flags & 2u) != 0u) {
        // Under construction the nano-lathe builds the model up behind a glowing front, what is
        // not built yet a hologram of itself (see `under_construction`). A placement ghost or a
        // plan is all hologram, its shape read in its own light: faces turned to the sun
        // brighter, those away dimmer, its outline bright; and fine scan lines, each a pixel's
        // soft line, climb it.
        let t = frame.world.x;
        var tint = vec3<f32>(0.2, 1.0, 0.35);
        if ((flags & 8u) != 0u) {
            tint = vec3<f32>(1.0, 0.15, 0.1);
        }
        // Colour-blind marks: blue where it may go, orange where not.
        if (frame.detail.w > 0.5) {
            tint = select(vec3<f32>(0.25, 0.65, 1.0), vec3<f32>(1.0, 0.5, 0.0), (flags & 8u) != 0u);
        }
        // A frame just laid on its site flares once, its lattice and outline brighter, fading
        // (bits 16-23: model.rs `FLAG_FLARE_SHIFT`).
        tint *= 1.0 + 1.5 * f32((flags >> 16u) & 255u) / 255.0;
        let rise = in.local.y * 0.15 - t * 1.5;
        let width = max(fwidth(rise), 1e-4);
        let scan = 1.0 - smoothstep(0.04, 0.04 + width * 1.5, abs(fract(rise + 0.5) - 0.5));
        if (in.state.x > 0.0) {
            color = under_construction(color, in, n, v, tint, scan, fw);
        } else {
            let form = 0.3 + 0.55 * max(dot(n, l), 0.0) + 0.15 * (n.y * 0.5 + 0.5);
            let outline = pow(saturate(1.0 - dot(n, v)), 2.5);
            color = tint * (form * 0.75 + outline * 0.9 + scan * 0.45 * saturate(1.0 - width * 4.0)) * 1.3;
        }
    }
    // Where it stands in a sea of water (a hull, a pontoon, a wading unit's legs): wet and darker
    // for a unit or two above the waterline, and a ragged line of foam lapping at it, rising and
    // falling a little with the swell (the collar of foam on the water round it is in water.wgsl).
    let lap = in.world.y - frame.world.y;
    if (frame.water.w > 0.5 && frame.water_extra.y < 0.5 && (flags & 22u) == 0u && lap > -0.6 && lap < 2.5 && ground_height(in.world.xz) < frame.world.y - 0.5) {
        let t = frame.world.x;
        let swell = 0.3 * sin(t * 1.6 + dot(in.world.xz, vec2<f32>(0.19, 0.13))) + 0.5 * (value_noise3(vec3<f32>(in.world.xz * 0.3, t * 0.45)) - 0.5);
        let rise = lap - swell;
        color *= 1.0 - 0.3 * (1.0 - smoothstep(0.0, 2.0, rise));
        // (Broken into flecks and gaps, a few tenths of a unit tall where it is thickest; from far
        // off as thin as the pixel can show it, and fainter.)
        let gaps = value_noise3(vec3<f32>(in.world.xz * 0.45, t * 0.5));
        let fleck = value_noise3(vec3<f32>(in.world.xz * 1.4 + 7.0, t * 1.1));
        let width = mix(0.08, 0.35, smoothstep(0.3, 0.8, gaps));
        let line = (1.0 - smoothstep(width * 0.4, width + fw.w, abs(rise - 0.05))) * min(1.0, 0.5 / (fw.w + 0.1)) * smoothstep(0.45, 0.75, gaps) * mix(0.35, 1.0, fleck);
        let foam = vec3<f32>(0.84, 0.87, 0.89) * (ambient * ao + sun * saturate(l.y) * mix(0.35, 1.0, shadow));
        color = mix(color, foam, line * 0.55 * min(frame.water.y, 1.0));
    }
    // Below the surface of a sea of water a model sinks into the water's colour with depth:
    // hulls under their waterline; submarines (flag 16) all of them, running as dim shapes as
    // in TA. (Over TA's painted sea beds the water surface itself stays mostly clear, so the
    // model does it.)
    var below = frame.world.y - in.world.y;
    if ((flags & 16u) != 0u) {
        below = max(below, SUBMERGED);
    }
    if (frame.water.w > 0.5 && frame.water_extra.y < 0.5 && below > 0.0) {
        // (A submarine sinks into it as in TA; anything else on the sea bed stays readable, its
        // shape and its player's colour, at most two thirds lost however deep. The water takes
        // a share at once, though: a hull a unit or two under its waterline is already in it.)
        var murk = max((1.0 - exp(-below * 0.045)) * 0.66, 0.2 * (1.0 - exp(-below * 0.8)));
        if ((flags & 16u) != 0u) {
            murk = (1.0 - exp(-below * 0.085)) * 0.9;
        }
        let deep = frame.water_color.rgb * frame.ambient.rgb * 0.7;
        color = mix(color, deep, murk);
    }
    if ((flags & 1u) != 0u) {
        // Selected / hovered: gentle team-neutral highlight on the silhouette (over a model's own
        // surface, its dark paint showing through: a flat lift over all of it washed it out).
        color += vec3<f32>(0.12, 0.16, 0.12) * (select(0.5, 0.15, surfaced) + rim * 4.0);
    }
    if ((flags & 64u) != 0u) {
        // A structure the viewer saw and no longer sees, remembered where it stood: a cool grey
        // memory of it rather than the thing itself (the fog of war dims it further), a faint scan
        // climbing it as a hologram's does.
        let grey = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
        color = mix(color, vec3<f32>(grey) * vec3<f32>(0.8, 0.94, 1.14), 0.4) * 0.92;
        color *= 1.0 - 0.07 * (0.5 + 0.5 * sin(in.world.y * 0.8 - frame.world.x * 1.2));
    }
    if ((flags & 4u) != 0u) {
        // Cloaked (only its own side sees it), and a building's plan: drawn in part (see
        // `cloak_share`), in a cool shimmer brightest at its edges so the silhouette still reads.
        let edge = pow(saturate(1.0 - dot(n, v)), 2.0);
        color = mix(color * 0.5, vec3<f32>(0.55, 0.8, 1.2), 0.35 + 0.4 * edge);
    }
    return vec4<f32>(apply_fog(color, in.world), 1.0);
}
