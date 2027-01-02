//! Small shared helpers.

pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The WGSL of the shader file `$name` (`src/shaders/`), built into the game; while the shaders are
/// being written, read from the folder `TA_SHADERS` names instead (see [`source_of`]).
#[macro_export]
#[doc(hidden)]
macro_rules! wgsl {
    ($name:literal) => {
        $crate::util::source_of($name, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/", $name)))
    };
}

/// The text of the shader file `name`: `built_in`, or with `TA_SHADERS=<folder>` that folder's file
/// of the name (`TA_SHADERS=crates/ta_render/src/shaders`: a changed shader seen at the next start,
/// without a rebuild), the built-in one where it has none. (A text read is kept as long as the
/// program runs: a few hundred kilobytes, and only then.)
#[doc(hidden)]
pub fn source_of(name: &str, built_in: &'static str) -> &'static str {
    let Some(folder) = std::env::var_os("TA_SHADERS") else { return built_in };
    match std::fs::read_to_string(std::path::Path::new(&folder).join(name)) {
        Ok(text) => Box::leak(text.into_boxed_str()),
        Err(e) => {
            log::warn!("TA_SHADERS: {name}: {e}; using the built-in one");
            built_in
        }
    }
}

/// Creates a shader module with the shared declarations prepended.
pub fn shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    shader_standalone(device, label, &with_common(source))
}

/// A shader's label as Direct3D 12's compiler (DXC) can have it, which takes it for the name of the file it reads: one
/// with a colon in it is none, and the shader does not compile.
fn file_name(label: &str) -> String {
    label.replace(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c), "_")
}

/// Whether the renderer's shaders read the ray-traced shadows and ambient occlusion (see
/// raytrace.rs): set once, before the renderer makes its pipelines, when the device can trace.
static RAY_TRACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn set_ray_traced(on: bool) {
    RAY_TRACED.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn ray_traced() -> bool {
    RAY_TRACED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether the device's pipelines may be built by several threads at once: every backend's but
/// Direct3D 12's with DXC, whose compiler is one object, not to be used by two threads at once
/// (FXC, which Direct3D 12 falls back on without DXC, is a function keeping nothing between
/// calls: see `Gpu::open`). Set once, before the renderer makes its pipelines.
static SIDE_BY_SIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn set_side_by_side(on: bool) {
    SIDE_BY_SIDE.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether pipelines are built side by side (see [`side_by_side`]).
pub(crate) fn builds_side_by_side() -> bool {
    SIDE_BY_SIDE.load(std::sync::atomic::Ordering::Relaxed) && std::env::var_os("TA_PIPELINES_ONE_BY_ONE").is_none()
}

/// Runs `builds`, each building pipelines, on threads of their own, side by side, where the
/// device's pipelines may be built so ([`set_side_by_side`]): FXC takes seconds over each of the
/// terrain's and the water's shaders, Vulkan's and Metal's drivers a few hundredths, and naga,
/// putting the shaders into their languages, a few more; otherwise one after another, in order.
/// `TA_PIPELINES_ONE_BY_ONE=1`: always one after another.
pub(crate) fn side_by_side<T: Send, const N: usize>(builds: [&(dyn Fn() -> T + Sync); N]) -> [T; N] {
    if !builds_side_by_side() {
        return builds.map(|build| build());
    }
    std::thread::scope(|scope| {
        let threads = builds.map(|build| (build, std::thread::Builder::new().name("pipeline builder".into()).spawn_scoped(scope, build).ok()));
        // (Where no thread could be had, built here.)
        threads.map(|(build, thread)| match thread {
            Some(thread) => thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            None => build(),
        })
    })
}

/// Pipelines made when they are asked for (`LazyLock::force`), and once: the shores' and the plating's,
/// which not every map needs (see [`crate::Renderer::make_ground`]).
pub(crate) type Later<T> = std::sync::LazyLock<T, Box<dyn FnOnce() -> T + Send>>;

/// Runs `work`, building pipelines, and makes each of `laters`: on a thread of its own beside it, where
/// pipelines may be built side by side ([`side_by_side`]), else after it.
pub(crate) fn with_laters<L: Send + Sync, T>(laters: &[&Later<L>], work: impl FnOnce() -> T) -> T {
    std::thread::scope(|scope| {
        for later in laters.iter().copied().filter(|_| builds_side_by_side()) {
            // (Where no thread could be had, made below.)
            let make = || {
                std::sync::LazyLock::force(later);
            };
            let _ = std::thread::Builder::new().name("pipeline builder".into()).spawn_scoped(scope, make);
        }
        let done = work();
        for later in laters {
            std::sync::LazyLock::force(later);
        }
        done
    })
}

/// `source` with the shared frame declarations (`common.wgsl`) prepended.
pub fn with_common(source: &str) -> String {
    with_common_for(source, ray_traced())
}

/// `source` with the shared frame declarations prepended, reading the ray-traced results or not
/// (`rt_visibility`, see raytrace.rs).
pub fn with_common_for(source: &str, ray_traced: bool) -> String {
    let rt = if ray_traced { crate::wgsl!("rt_on.wgsl") } else { crate::wgsl!("rt_off.wgsl") };
    format!("{}\n{}\n{}", crate::wgsl!("common.wgsl"), rt, source)
}

/// `source` with the light of what is neither a unit nor the ground (`surfaces.wgsl`) before it.
pub fn with_surfaces(source: &str) -> String {
    format!("{}\n{}", crate::wgsl!("surfaces.wgsl"), source)
}

/// Creates a shader module without the shared frame declarations.
pub fn shader_standalone(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(&file_name(label)),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

pub fn depth_state(write: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

pub fn write_texture_level(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    level: u32,
    width: u32,
    height: u32,
    data: &[u8],
    bytes_per_pixel: u32,
) {
    write_texture_layer(queue, texture, level, 0, width, height, data, bytes_per_pixel);
}

/// Some rows of a texture as wide as `width`, whole.
pub fn write_texture_rows(queue: &wgpu::Queue, texture: &wgpu::Texture, width: u32, rows: std::ops::Range<u32>, data: &[u8], bytes_per_pixel: u32) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: rows.start, z: 0 }, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * bytes_per_pixel), rows_per_image: None },
        wgpu::Extent3d { width, height: rows.len() as u32, depth_or_array_layers: 1 },
    );
}

#[allow(clippy::too_many_arguments)]
pub fn write_texture_layer(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    level: u32,
    layer: u32,
    width: u32,
    height: u32,
    data: &[u8],
    bytes_per_pixel: u32,
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * bytes_per_pixel), rows_per_image: Some(height) },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn srgb_to_linear_lut() -> [f32; 256] {
    std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0))
}

pub fn linear_to_srgb(c: f32) -> u8 {
    // (On the curve's power part, looked up: see `ByteSteps`.)
    static STEPS: std::sync::LazyLock<ByteSteps> = std::sync::LazyLock::new(|| ByteSteps::new(linear_to_srgb_worked, after(0.003_130_8), 1.0));
    if c > 0.003_130_8 && c <= 1.0 { STEPS.get(c) } else { linear_to_srgb_worked(c) }
}

/// `linear_to_srgb` worked out.
fn linear_to_srgb_worked(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// The least float above `x` (positive).
pub(crate) fn after(x: f32) -> f32 {
    f32::from_bits(x.to_bits() + 1)
}

/// A function from light to a byte that never falls (an sRGB encoding), looked up instead of
/// worked out: its `powf` was most of what the models' paint spends making its mips. The least
/// value drawn as each byte, found once by bisection on the function itself, and the byte at the
/// start of every run of values sharing their top sixteen bits (a run spans less than a byte of
/// the curve); a value's byte is its run's, or the next where the value has reached it. Over
/// `first..=last` (positive) that is the function to the bit, as the tests show for every value
/// there.
pub(crate) struct ByteSteps {
    first: u32,
    /// The least value drawn as each byte or a higher one (infinity: none), and a last infinity.
    least: [f32; 257],
    starts: Vec<u8>,
}

impl ByteSteps {
    pub(crate) fn new(f: impl Fn(f32) -> u8, first: f32, last: f32) -> ByteSteps {
        let (lo, hi) = (first.to_bits(), last.to_bits());
        let mut least = [f32::INFINITY; 257];
        for (byte, least) in least.iter_mut().enumerate().take(256) {
            let (mut a, mut z) = (lo, hi + 1);
            while a < z {
                let mid = a + (z - a) / 2;
                if usize::from(f(f32::from_bits(mid))) >= byte { z = mid } else { a = mid + 1 }
            }
            if a <= hi {
                *least = f32::from_bits(a);
            }
        }
        let starts = (lo >> 16..=hi >> 16).map(|top| f(f32::from_bits((top << 16).max(lo)))).collect();
        ByteSteps { first: lo, least, starts }
    }

    /// The byte for `x`, in `first..=last`.
    #[inline]
    pub(crate) fn get(&self, x: f32) -> u8 {
        let mut byte = usize::from(self.starts[((x.to_bits() >> 16) - (self.first >> 16)) as usize]);
        while x >= self.least[byte + 1] {
            byte += 1;
        }
        byte as u8
    }
}

/// A render target texture plus its default view.
pub struct Target {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Target {
    pub fn new(
        device: &wgpu::Device,
        label: &str,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        samples: u32,
        usage: wgpu::TextureUsages,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Target { texture, view }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shaders_label_is_a_files_name() {
        for label in ["orbit: the war", "terrain_far_dry (crags)", "a/b\\c", "what?"] {
            let name = file_name(label);
            assert!(!name.contains([':', '/', '\\', '?']) && name.len() == label.len(), "{name}");
        }
        assert_eq!(file_name("terrain_far_dry (crags)"), "terrain_far_dry (crags)");
    }

    /// Every float the curve's power part draws, looked up, is the byte worked out; and the rest
    /// (black, the linear part, past white, below black, NaN) are worked out as they were.
    #[test]
    fn srgb_bytes_looked_up_are_those_worked_out() {
        use rayon::prelude::*;
        let (first, last) = (after(0.003_130_8).to_bits(), 1.0f32.to_bits());
        let wrong = (first..=last).into_par_iter().find_any(|&bits| {
            let x = f32::from_bits(bits);
            linear_to_srgb(x) != linear_to_srgb_worked(x)
        });
        assert_eq!(wrong.map(f32::from_bits), None);
        for x in [0.0, -0.0, 0.003_130_8, 1e-30, -1.0, 1.000_000_1, 7.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, f32::MIN_POSITIVE] {
            assert_eq!(linear_to_srgb(x), linear_to_srgb_worked(x), "{x}");
        }
        assert_eq!((linear_to_srgb(0.0), linear_to_srgb(0.5), linear_to_srgb(1.0)), (0, 188, 255));
    }
}
