// The ground's heights exactly as its mesh is drawn, for what lies on it cell by cell. (Whoever takes
// this in has the map's heights as `heightmap`, and says how many cells it has: `heightmap_cells`.)

// Height of heightmap vertex `c` as the ground is drawn (cells are 16 px; clamped at the map
// edges): TA's heights smoothed within a tolerance (terrain_surface.rs), not whole units.
fn height_at(c: vec2<i32>) -> f32 {
    let cc = clamp(c, vec2<i32>(0), heightmap_cells() - 1);
    return textureLoad(heightmap, cc, 0).r * 255.0;
}

// Whether a cell with corner heights h00, h10, h01, h11 is split along its (1,0)-(0,1)
// diagonal rather than (0,0)-(1,1): a steep cell (corners 16 units or more apart) is split
// along the diagonal whose ends differ less, so a slope running across the other diagonal
// is drawn as the straight slope it is, not as a step a cell (a cliff's lip running from
// south-west to north-east was a staircase). Gentle ground keeps the one split.
// (`split_flipped` in terrain.rs and mapgen's `Field::sample_tri` are the same rule.)
fn split_flipped(h00: f32, h10: f32, h01: f32, h11: f32) -> bool {
    let range = max(max(h00, h10), max(h01, h11)) - min(min(h00, h10), min(h01, h11));
    return range >= 16.0 && abs(h10 - h01) < abs(h00 - h11);
}

// The heightmap's vertex that vertex `vi` (0 to 5) of cell `origin`'s two triangles is at: they are
// split along the diagonal `split_flipped` picks. (Both splits wind the same way.)
fn mesh_corner(origin: vec2<i32>, vi: u32) -> vec2<i32> {
    let flipped = split_flipped(height_at(origin), height_at(origin + vec2<i32>(1, 0)), height_at(origin + vec2<i32>(0, 1)), height_at(origin + vec2<i32>(1, 1)));
    var corners = array<vec2<i32>, 6>(vec2<i32>(0, 0), vec2<i32>(1, 1), vec2<i32>(1, 0), vec2<i32>(0, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    if (flipped) {
        corners = array<vec2<i32>, 6>(vec2<i32>(0, 0), vec2<i32>(0, 1), vec2<i32>(1, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    }
    return min(origin + corners[vi], heightmap_cells());
}

// Ground height exactly as the terrain mesh interpolates it, at fraction `t` of a cell with
// those corner heights (HeightField::sample on the CPU matches this).
fn cell_height(h00: f32, h10: f32, h01: f32, h11: f32, t: vec2<f32>) -> f32 {
    if (split_flipped(h00, h10, h01, h11)) {
        if (t.x + t.y <= 1.0) {
            return h00 + (h10 - h00) * t.x + (h01 - h00) * t.y;
        }
        return h11 + (h01 - h11) * (1.0 - t.x) + (h10 - h11) * (1.0 - t.y);
    }
    if (t.x >= t.y) {
        return h00 + (h10 - h00) * t.x + (h11 - h10) * t.y;
    }
    return h00 + (h11 - h01) * t.x + (h01 - h00) * t.y;
}

// Ground height exactly as the terrain mesh interpolates it.
fn mesh_height(xz: vec2<f32>) -> f32 {
    let f = xz / 16.0;
    let c = floor(f);
    let i = vec2<i32>(c);
    return cell_height(height_at(i), height_at(i + vec2<i32>(1, 0)), height_at(i + vec2<i32>(0, 1)), height_at(i + vec2<i32>(1, 1)), f - c);
}
