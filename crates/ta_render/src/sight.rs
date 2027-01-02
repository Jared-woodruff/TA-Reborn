//! The viewer's sight on the card: the texture every pass looks the fog of war up in, a texel a vision cell.

use std::ops::Range;

use crate::util;

/// The viewer's sight over the map, a texel a cell, for [`crate::Renderer::set_fog_of_war`].
pub struct FogOfWar<'a> {
    /// Cells per axis.
    pub width: u32,
    pub height: u32,
    /// World units per cell.
    pub cell: f32,
    /// `width × height` cells of four bytes, row-major: how far the cell is in sight, explored,
    /// in radar or sonar range (each 0..255; the game eases them from one state to the next, so
    /// what comes into sight or leaves it fades), and a fourth the shader leaves alone.
    pub texels: &'a [u8],
    /// The rows of cells that changed since it was last set (all of them after none was).
    pub rows: Range<usize>,
}

/// How bright TA's own fog leaves a place by its state in sight, explored and radar range (as
/// `fog_brightness` in common.wgsl; the radar changes nothing): 1 in sight, a half explored, a
/// fifth never seen.
pub fn fog_brightness(sight: f32, explored: f32) -> f32 {
    let known = 0.2 + (0.5 - 0.2) * explored.max(sight);
    known + (1.0 - known) * sight
}

/// A light's colour out of the viewer's sight: grey, as TA shows what blows up in its fog of war (as
/// `drained` in common.wgsl).
pub fn drained(light: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = light;
    let grey = (0.2126 * r + 0.7152 * g + 0.0722 * b) * 0.6 + r.max(g).max(b) * 0.4;
    [grey * 0.92, grey * 0.98, grey * 1.1]
}

/// What the passes are given of the viewer's sight.
pub(crate) struct Sight {
    pub target: util::Target,
    size: (u32, u32),
    /// 1 / world extent of the texture (x and z), whether there is a fog of war, and its mean
    /// brightness (0..1; what the ground beyond the map fades to).
    pub params: [f32; 4],
    /// How bright the fog leaves each row of cells, summed.
    rows: Vec<f32>,
}

impl Sight {
    /// None yet: a texel of white.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Sight {
        let target = Self::texture(device, 1, 1);
        util::write_texture_rows(queue, &target.texture, 1, 0..1, &[255; 4], 4);
        Sight { target, size: (1, 1), params: [0.0; 4], rows: Vec::new() }
    }

    fn texture(device: &wgpu::Device, width: u32, height: u32) -> util::Target {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        // (A test reads it back.)
        let usage = if cfg!(test) { usage | wgpu::TextureUsages::COPY_SRC } else { usage };
        util::Target::new(device, "fog of war", width, height, wgpu::TextureFormat::Rgba8Unorm, 1, usage)
    }

    /// The sight there is now (none: everything is in it). True when it has another texture than it
    /// had, for the groups that hold it.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, fog: Option<FogOfWar<'_>>) -> bool {
        let Some(fog) = fog.filter(|f| f.width > 0 && f.height > 0 && f.texels.len() >= (f.width * f.height * 4) as usize) else {
            self.params = [0.0; 4];
            return false;
        };
        let (height, row) = (fog.height as usize, fog.width as usize * 4);
        let anew = self.size != (fog.width, fog.height);
        if anew {
            (self.target, self.size) = (Self::texture(device, fog.width, fog.height), (fog.width, fog.height));
        }
        let mut rows = fog.rows.start.min(height)..fog.rows.end.min(height);
        if anew || self.rows.len() != height {
            self.rows = vec![0.0; height];
            rows = 0..height;
        }
        if !rows.is_empty() {
            util::write_texture_rows(queue, &self.target.texture, fog.width, rows.start as u32..rows.end as u32, &fog.texels[rows.start * row..rows.end * row], 4);
        }
        for y in rows {
            self.rows[y] = fog.texels[y * row..(y + 1) * row].chunks_exact(4).map(|c| fog_brightness(c[0] as f32 / 255.0, c[1] as f32 / 255.0)).sum();
        }
        let across = |cells: u32| 1.0 / (cells as f32 * fog.cell).max(1.0);
        self.params = [across(fog.width), across(fog.height), 1.0, self.rows.iter().sum::<f32>() / (fog.width * fog.height) as f32];
        anew
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tas_own_fog_leaves_a_half_explored_and_a_fifth_never_seen() {
        // (As `fog_brightness` in common.wgsl: the radar changes nothing here.)
        assert_eq!(fog_brightness(1.0, 1.0), 1.0, "in sight, as lit");
        assert_eq!(fog_brightness(0.0, 1.0), 0.5, "explored: a half");
        assert!((fog_brightness(0.0, 0.0) - 0.2).abs() < 1e-6, "never seen: a fifth");
        // Between the states it goes smoothly, and what is in sight is explored too.
        assert!((fog_brightness(0.5, 0.0) - (0.35 + 0.65 * 0.5)).abs() < 1e-6);
        assert_eq!(fog_brightness(1.0, 0.0), 1.0);
        assert!(crate::tests::shader_source_has("fn fog_brightness(s: vec3<f32>)", "mix(mix(FOG_UNEXPLORED, FOG_EXPLORED, max(s.y, s.x)), 1.0, s.x)"), "the shader's own");
    }

    #[test]
    fn light_out_of_sight_is_grey() {
        // (A flame: neither as dark as its luminance makes it, nor as bright as its red.)
        let [r, g, b] = drained([1.0, 0.3, 0.04]);
        assert!(r < g && g < b && b - r < 0.2 * g, "a cool grey: {r} {g} {b}");
        assert!((0.45..0.75).contains(&g), "{g}");
        // White stays as bright as it was.
        assert!((drained([1.0; 3])[1] - 0.98).abs() < 1e-5);
        // (As the shaders have it.)
        for line in ["mix(dot(light, vec3<f32>(0.2126, 0.7152, 0.0722)), max(light.r, max(light.g, light.b)), 0.4)", "mix(light, grey * vec3<f32>(0.92, 0.98, 1.1), share)"] {
            assert!(crate::tests::shader_source_has("fn drained(light: vec3<f32>, share: f32)", line), "{line}");
        }
    }

    /// Given only the rows that changed, the card has the whole of it, and the ground beyond the map its
    /// brightness; another map's, or the first after none, is taken whole whatever is said to have changed.
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn gpu_the_rows_that_changed_are_enough() {
        let (device, queue) = crate::preview::headless("the fog's test").unwrap();
        let mut sight = Sight::new(&device, &queue);
        // (Pictures are read back in widths of 64 texels.)
        let there = |sight: &Sight, w: u32, h: u32| crate::preview::read_back(&device, &queue, &mut None, &sight.target.texture, [w, h]).unwrap();
        assert_eq!(sight.params, [0.0; 4], "none yet: all of it in sight");
        let (w, h) = (64, 20);
        let mut texels: Vec<u8> = (0..w * h * 4).map(|i| (i * 7 % 251) as u8).collect();
        let mean = |texels: &[u8]| texels.chunks(4).map(|c| fog_brightness(c[0] as f32 / 255.0, c[1] as f32 / 255.0)).sum::<f32>() / (texels.len() / 4) as f32;
        let set = |sight: &mut Sight, texels: &[u8], w: u32, h: u32, rows: Range<usize>| sight.set(&device, &queue, Some(FogOfWar { width: w, height: h, cell: 32.0, texels, rows }));
        assert!(set(&mut sight, &texels, w, h, 3..5), "a texture of its own");
        assert!(there(&sight, w, h) == texels, "whole at first");
        for rows in [4..9, 0..1, 19..20, 0..20] {
            texels[rows.start * 256..rows.end * 256].iter_mut().for_each(|t| *t = t.wrapping_mul(3).wrapping_add(11));
            assert!(!set(&mut sight, &texels, w, h, rows.clone()), "the same texture");
            assert!(there(&sight, w, h) == texels, "{rows:?}");
            let [x, z, on, bright] = sight.params;
            assert_eq!((x, z, on), (1.0 / 2048.0, 1.0 / 640.0, 1.0));
            assert!((bright - mean(&texels)).abs() < 1e-4, "{rows:?}: {bright}");
        }
        assert!(!set(&mut sight, &texels, w, h, 7..7) && there(&sight, w, h) == texels, "nothing changed");
        let other = vec![90; 128 * 8 * 4];
        assert!(set(&mut sight, &other, 128, 8, 0..0) && there(&sight, 128, 8) == other, "another map's, whole");
        assert!(!sight.set(&device, &queue, None) && sight.params == [0.0; 4], "none any more");
    }
}
