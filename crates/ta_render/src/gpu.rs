//! Device, queue and window surface management, and what the card does when its memory runs out.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anyhow::{Context, Result};

use crate::compiling;

/// How many times the graphics card has refused memory since the game started (an allocation it
/// could not make: the buffer or texture comes back invalid, and whatever is drawn with it fails).
/// A battlefield's loading compares it before and after: run short, the load fails cleanly instead
/// of leaving a half-made battlefield (or, before `CheckedBufferInit`, a crash).
static OUT_OF_MEMORY: AtomicU32 = AtomicU32::new(0);

/// The graphics device was lost (its callback, `Gpu::new`): nothing made with it works again.
static DEVICE_LOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the graphics device was lost (to the driver, or to a card out of memory).
pub fn device_lost() -> bool {
    DEVICE_LOST.load(Ordering::Relaxed)
}

/// A window's surface. Dropped once the graphics device was lost ([`device_lost`]) it may still have
/// the frame that was being drawn then: given up, it stays claimed, as wgpu takes none back for a
/// device that is lost, and panics as it destroys the swapchain ("still in use by a SurfaceTexture").
/// The game would crash just where it closes with the reason: that panic is caught, and only logged.
/// (Its pictures go with it: not while pipelines are being made, see compiling.rs.)
pub struct WindowSurface(Option<wgpu::Surface<'static>>);

impl From<wgpu::Surface<'static>> for WindowSurface {
    fn from(surface: wgpu::Surface<'static>) -> Self {
        WindowSurface(Some(surface))
    }
}

impl std::ops::Deref for WindowSurface {
    type Target = wgpu::Surface<'static>;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref().expect("a surface until it is dropped")
    }
}

impl Drop for WindowSurface {
    fn drop(&mut self) {
        let surface = self.0.take();
        if device_lost() {
            unless_short_of_memory(|| drop(surface));
        } else {
            let _alone = compiling::replacing_within(Duration::from_secs(2));
            drop(surface);
        }
    }
}

/// The count of the card's refusals so far (see `OUT_OF_MEMORY`).
pub fn out_of_memory_events() -> u32 {
    OUT_OF_MEMORY.load(Ordering::Relaxed)
}

/// What the game does with an error the card reports outside any error scope: written to the log
/// (with its causes), and a refusal of memory counted. Repeats of one message are written once a
/// second at most with how many there were: an invalid resource drawn every frame would otherwise
/// write thousands of lines a second and slow the game down with them.
pub fn report_uncaptured(e: &wgpu::Error) {
    if matches!(e, wgpu::Error::OutOfMemory { .. }) {
        OUT_OF_MEMORY.fetch_add(1, Ordering::Relaxed);
    }
    let mut msg = e.to_string();
    let mut src = std::error::Error::source(e);
    while let Some(s) = src {
        msg.push_str(&format!("\n  caused by: {s}"));
        src = s.source();
    }
    static LAST: std::sync::Mutex<Option<(String, std::time::Instant, u32)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    let now = std::time::Instant::now();
    match last.as_mut() {
        Some((m, at, repeats)) if *m == msg && now.duration_since(*at).as_secs_f32() < 1.0 => *repeats += 1,
        _ => {
            if let Some((m, _, repeats)) = last.take().filter(|l| l.2 > 0) {
                log::error!("wgpu: the last error again {repeats} more times: {}", m.lines().next().unwrap_or_default());
            }
            log::error!("wgpu: {msg}");
            *last = Some((msg, now, 0));
        }
    }
}

thread_local! {
    static SHORT_GUARD: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `draw`, unless the card refuses memory to what a library panics for (egui-wgpu's
/// `update_buffers`, when the staging for an interface's vertices is refused): `None` then, and the
/// frame goes without what it would have drawn; the refusal is counted as the card's are. The
/// game's panic hook only logs a panic [`short_of_memory_panic`] says is one of these.
pub fn unless_short_of_memory<T>(draw: impl FnOnce() -> T) -> Option<T> {
    SHORT_GUARD.with(|g| g.set(g.get() + 1));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(draw));
    SHORT_GUARD.with(|g| g.set(g.get().saturating_sub(1)));
    if result.is_err() {
        OUT_OF_MEMORY.fetch_add(1, Ordering::Relaxed);
    }
    result.ok()
}

/// Whether the panic under way is inside [`unless_short_of_memory`] (caught: the card short of
/// memory): a panic hook logs it and says nothing more.
pub fn short_of_memory_panic() -> bool {
    SHORT_GUARD.with(|g| g.get() > 0)
}

/// Whether the card can still make a small buffer mapped for writing (a probe, made and dropped at
/// once). Asked before what makes buffers that way and cannot be told otherwise: egui-wgpu's
/// renderer makes its uniform buffer as wgpu's `create_buffer_init` does, and panics as it does
/// when the card refuses it. A refusal here is the probe's own (in its error scope): not counted.
pub fn can_allocate(device: &wgpu::Device) -> bool {
    // (Every kind of error caught: a refusal can come as more than OutOfMemory, a budget's as a
    // device error; and the probe is no good unless it maps.)
    let scopes = [wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal].map(|f| device.push_error_scope(f));
    let probe = device.create_buffer(&wgpu::BufferDescriptor { label: Some("memory probe"), size: 256, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: true });
    let mapped = probe.get_mapped_range_mut(..).map(drop).map_err(|e| e.to_string());
    // (Popped innermost first.)
    let refused = scopes.into_iter().rev().filter_map(|s| pollster::block_on(s.pop())).next();
    match (&refused, mapped) {
        (None, Ok(())) => {
            probe.unmap();
            true
        }
        (Some(e), _) => {
            log::warn!("graphics memory: the card has none left ({e})");
            false
        }
        (None, Err(e)) => {
            log::warn!("graphics memory: the card has none left ({e})");
            false
        }
    }
}

/// Up to `mb` MB taken from the card in buffers written to (so that it really keeps them), 64 MB
/// at a time and then 1 MB at a time, stopping where it refuses: memory held so that running short
/// of it can be tried (the game's `TA_GPU_BALLAST_MB`).
pub fn take_ballast(device: &wgpu::Device, queue: &wgpu::Queue, mb: u64) -> Vec<wgpu::Buffer> {
    let mut held = Vec::new();
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ballast") });
    let mut left = mb;
    for chunk in [64u64, 1] {
        while left >= chunk {
            let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("ballast"), size: chunk << 20, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            if pollster::block_on(scope.pop()).is_some() {
                break;
            }
            encoder.clear_buffer(&buffer, 0, None);
            held.push(buffer);
            left -= chunk;
        }
    }
    queue.submit([encoder.finish()]);
    held
}

/// A buffer made with its contents, as `wgpu::util::DeviceExt::create_buffer_init` makes it, but
/// without its panic: when the card refuses the memory the buffer comes back invalid, and wgpu's
/// own `expect`s the mapping of it (a battlefield loading on a full card crashed the game). Here
/// the contents are not written then, the failure is logged (the refusal itself is counted where
/// the card reports it, `report_uncaptured`) and the invalid buffer is returned: what draws with it
/// fails as anything else made then does, and the loading that made it fails cleanly.
pub trait CheckedBufferInit {
    fn create_buffer_checked(&self, descriptor: &wgpu::util::BufferInitDescriptor<'_>) -> wgpu::Buffer;
}

impl CheckedBufferInit for wgpu::Device {
    fn create_buffer_checked(&self, descriptor: &wgpu::util::BufferInitDescriptor<'_>) -> wgpu::Buffer {
        if descriptor.contents.is_empty() {
            return self.create_buffer(&wgpu::BufferDescriptor { label: descriptor.label, size: 0, usage: descriptor.usage, mapped_at_creation: false });
        }
        // (As wgpu pads it: a multiple of COPY_BUFFER_ALIGNMENT, and never empty.)
        let unpadded = descriptor.contents.len() as wgpu::BufferAddress;
        let align = wgpu::COPY_BUFFER_ALIGNMENT - 1;
        let padded = ((unpadded + align) & !align).max(wgpu::COPY_BUFFER_ALIGNMENT);
        let buffer = self.create_buffer(&wgpu::BufferDescriptor { label: descriptor.label, size: padded, usage: descriptor.usage, mapped_at_creation: true });
        match buffer.get_mapped_range_mut(..) {
            Ok(mut range) => {
                range.slice(..unpadded as usize).copy_from_slice(descriptor.contents);
                drop(range);
                buffer.unmap();
            }
            Err(e) => log::error!("graphics memory: {} ({padded} bytes) was not made: {e}", descriptor.label.unwrap_or("a buffer")),
        }
        buffer
    }
}

/// The most layers a texture array of the game's may have: the card's own limit, up to this
/// (2,048 on every desktop card). The models' paint, made before the card is open, is made for it
/// ([`crate::model::TexturePaint::suits`]).
pub const MOST_TEXTURE_LAYERS: u32 = 2048;

/// Native APIs used by the game, launcher previews and GPU validation. Metal is the
/// native backend on both Intel and Apple Silicon Macs; Vulkan is not required there.
pub(crate) fn native_backends() -> wgpu::Backends {
    wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL
}

/// The options wgpu's backends open with: the `WGPU_*` environment's, and on Direct3D 12 without
/// `WGPU_DX12_COMPILER`, the shader compiler [`dx12_compiler`] picks.
pub(crate) fn backend_options() -> wgpu::BackendOptions {
    let mut options = wgpu::BackendOptions::from_env_or_default();
    if std::env::var_os("WGPU_DX12_COMPILER").is_none() {
        options.dx12.shader_compiler = dx12_compiler(shipped_dxc());
    }
    options
}

/// The flags that turn backends' debug layers on: the build's in debug builds and the tests,
/// `WGPU_VALIDATION=1`'s in any.
const DEBUG_LAYERS: wgpu::InstanceFlags = wgpu::InstanceFlags::VALIDATION.union(wgpu::InstanceFlags::GPU_BASED_VALIDATION);

/// A wgpu instance as the game opens one: the backends `WGPU_BACKEND` names, else the native
/// ones; the build's flags and the environment's; the game's shader compiler; `budget`, the share
/// of the card's memory it may take (see [`Gpu::new`]). With debug layers on, only the backend the
/// adapter will come from is opened, chosen first on an instance without them as the caller will
/// ask for the adapter (`power`, to draw on `window`): a backend's debug layer, once on, is on for
/// the whole process, and Direct3D 12's, on beside a Vulkan device (NVIDIA's driver), ended the
/// game's native tests with exit code 2173 as their renderers were dropped.
pub(crate) fn open_instance(window: Option<&Arc<dyn wgpu::DisplayAndWindowHandle>>, power: wgpu::PowerPreference, budget: Option<u8>) -> wgpu::Instance {
    opened(window, power, budget).0
}

/// [`open_instance`]'s instance, and the window's surface on it and the adapter, when the
/// instance was opened by trying its backends one at a time ([`by_backend`]): without debug
/// layers. Without them, or with no backend offering an adapter, the instance as it was.
fn opened(window: Option<&Arc<dyn wgpu::DisplayAndWindowHandle>>, power: wgpu::PowerPreference, budget: Option<u8>) -> (wgpu::Instance, Option<(Option<wgpu::Surface<'static>>, wgpu::Adapter)>) {
    let backends = wgpu::Backends::from_env().unwrap_or_else(native_backends);
    let flags = wgpu::InstanceFlags::from_build_config().with_env();
    if chosen_first(backends, flags) {
        return (instance_of(backend_of_adapter(backends, choosing_flags(flags), window, power), flags, budget), None);
    }
    match by_backend(backends, flags, budget, window, power) {
        Some((instance, surface, adapter)) => (instance, Some((surface, adapter))),
        None => (instance_of(backends, flags, budget), None),
    }
}

/// wgpu's backends in the order it opens them and lists their adapters (wgpu-core's
/// `Instance::new` and `Instance::request_adapter`).
const BACKEND_ORDER: [wgpu::Backends; 4] = [wgpu::Backends::VULKAN, wgpu::Backends::METAL, wgpu::Backends::DX12, wgpu::Backends::GL];

/// Where wgpu ranks an adapter of `kind` asked for with `power`: the lowest first and, among
/// equals, the first listed (wgpu-core's `request_adapter` sorts them, stably, by its
/// `get_order`). With no preference it takes the first listed: all of a rank.
fn rank(kind: wgpu::DeviceType, power: wgpu::PowerPreference) -> u8 {
    use wgpu::{DeviceType as D, PowerPreference as P};
    match (power, kind) {
        (P::None, _) | (P::HighPerformance, D::DiscreteGpu) | (P::LowPower, D::IntegratedGpu) => 1,
        (P::HighPerformance, D::IntegratedGpu) | (P::LowPower, D::DiscreteGpu) => 2,
        (_, D::Other) => 3,
        (_, D::VirtualGpu) => 4,
        (_, D::Cpu) => 5,
    }
}

/// The adapter wgpu would take of all the backends', offered a backend at a time in wgpu's order,
/// each backend's own choice (see [`by_backend`]).
struct Best<T> {
    rank: u8,
    chosen: Option<T>,
}

impl<T> Best<T> {
    fn new() -> Self {
        Best { rank: u8::MAX, chosen: None }
    }

    /// A backend's choice, of `rank`: taken over an earlier backend's only when it ranks before it.
    fn offer(&mut self, rank: u8, choice: T) {
        if rank < self.rank {
            self.rank = rank;
            self.chosen = Some(choice);
        }
    }

    /// Whether no later backend can be taken over the choice: it ranks first.
    fn settled(&self) -> bool {
        self.rank == 1
    }
}

/// The instance, the window's surface on it and the adapter, wgpu's choice on an instance of all
/// `backends` (asked with `power`, able to draw on `window`), found by opening their instances one
/// at a time in wgpu's order until one offers an adapter no later one could rank before: wgpu
/// lists the backends' adapters in that order and takes the first of the best rank, and each
/// backend's own choice is the first of its best. The backends passed over are let go. (Direct3D
/// 12 lists its adapters by opening a device on each: when Vulkan offers the discrete card, as
/// it does on Windows with NVIDIA's, AMD's and Intel's drivers, Direct3D 12 is not opened, a
/// quarter of a second of the game's start.) None when none offers an adapter, or `backends`
/// holds one wgpu's order does not.
fn by_backend(backends: wgpu::Backends, flags: wgpu::InstanceFlags, budget: Option<u8>, window: Option<&Arc<dyn wgpu::DisplayAndWindowHandle>>, power: wgpu::PowerPreference) -> Option<(wgpu::Instance, Option<wgpu::Surface<'static>>, wgpu::Adapter)> {
    if !BACKEND_ORDER.iter().fold(backends, |rest, &backend| rest - backend).is_empty() {
        return None;
    }
    let mut best = Best::new();
    for backend in BACKEND_ORDER.into_iter().filter(|&backend| backends.contains(backend)) {
        let instance = instance_of(backend, flags, budget);
        // (A backend whose surface cannot be made offers no adapter able to draw on it, as on an
        // instance of them all.)
        let surface = match window.map(|window| instance.create_surface(window.clone())) {
            Some(Ok(surface)) => Some(surface),
            Some(Err(_)) => continue,
            None => None,
        };
        let options = wgpu::RequestAdapterOptions { power_preference: power, compatible_surface: surface.as_ref(), force_fallback_adapter: false, apply_limit_buckets: false };
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&options)) else { continue };
        best.offer(rank(adapter.get_info().device_type, power), (instance, surface, adapter));
        if best.settled() {
            break;
        }
    }
    best.chosen
}

/// The flags the backend is chosen with: `flags` without the debug layers or the debug names (on
/// Vulkan the names' messenger logs the loader's notes, which the instance kept logs as well).
fn choosing_flags(flags: wgpu::InstanceFlags) -> wgpu::InstanceFlags {
    flags - DEBUG_LAYERS - wgpu::InstanceFlags::DEBUG
}

/// Whether the backend is chosen before the instance opens: with debug layers on and more than
/// one backend to choose from.
fn chosen_first(backends: wgpu::Backends, flags: wgpu::InstanceFlags) -> bool {
    flags.intersects(DEBUG_LAYERS) && backends.bits().count_ones() > 1
}

fn instance_of(backends: wgpu::Backends, flags: wgpu::InstanceFlags, budget: Option<u8>) -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        flags,
        backend_options: backend_options(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds { for_resource_creation: budget, for_device_loss: None },
        display: None,
    })
}

/// Of `backends`, the one the adapter comes from on an instance opened with `flags` (all of them
/// when none offers one: the instance then fails as it would have).
fn backend_of_adapter(backends: wgpu::Backends, flags: wgpu::InstanceFlags, window: Option<&Arc<dyn wgpu::DisplayAndWindowHandle>>, power: wgpu::PowerPreference) -> wgpu::Backends {
    let probe = instance_of(backends, flags, None);
    let surface = window.and_then(|window| probe.create_surface(window.clone()).ok());
    let options = wgpu::RequestAdapterOptions { power_preference: power, compatible_surface: surface.as_ref(), force_fallback_adapter: false, apply_limit_buckets: false };
    pollster::block_on(probe.request_adapter(&options)).map_or(backends, |adapter| adapter.get_info().backend.into())
}

/// A window's swapchain format, from those its surface offers in the driver's order: the first
/// plain one with an sRGB twin (`Bgra8Unorm`, `Rgba8Unorm`), the battlefield drawn through its
/// sRGB view (the card encoding its linear light) and the interface into it as it is (egui
/// encoding its own); else the first sRGB one, everything drawn into that; else the first offered.
/// (Not merely the first plain one: a driver may offer one without an sRGB twin first, 10-bit
/// `Rgb10a2Unorm` or 16-bit, and through it the battlefield's linear light goes out unencoded, far
/// too dark, while the interface looks right, as reported under KDE Plasma's Wayland on NVIDIA's
/// driver: issue #201.)
pub fn surface_format(offered: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    offered
        .iter()
        .copied()
        .find(|f| !f.is_srgb() && f.add_srgb_suffix() != *f)
        .or_else(|| offered.iter().copied().find(|f| f.is_srgb()))
        .or_else(|| offered.first().copied())
}

/// Direct3D 12's shader compiler: DXC from `shipped`, the dxcompiler.dll the Windows packages put
/// beside the game's programs (Microsoft's, `installer/windows_package.ps1`), else FXC
/// (d3dcompiler_47.dll, which every Windows has: several times slower over the game's shaders).
/// Never a dxcompiler.dll found along the PATH, as wgpu's own `Auto` would take: one older than
/// 1.8.2502 signs no shaders without a dxil.dll, and Direct3D refuses unsigned ones.
fn dx12_compiler(shipped: Option<std::path::PathBuf>) -> wgpu::Dx12Compiler {
    match shipped {
        Some(path) => wgpu::Dx12Compiler::DynamicDxc { dxc_path: path.to_string_lossy().into_owned() },
        None => wgpu::Dx12Compiler::Fxc,
    }
}

/// The dxcompiler.dll beside the running program, when it is there and loads.
#[cfg(windows)]
fn shipped_dxc() -> Option<std::path::PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join("dxcompiler.dll");
    // SAFETY: loading the library runs its initialisation only, as wgpu's own loading of it does.
    (path.is_file() && unsafe { libloading::Library::new(&path) }.is_ok()).then_some(path)
}

#[cfg(not(windows))]
fn shipped_dxc() -> Option<std::path::PathBuf> {
    None
}

/// Whether wgpu's Direct3D 12 backend compiles shaders with FXC given `compiler` (with `Auto`,
/// from `WGPU_DX12_COMPILER=auto`, as wgpu decides: DXC where a dxcompiler.dll loads).
fn dx12_compiles_with_fxc(compiler: &wgpu::Dx12Compiler) -> bool {
    match compiler {
        wgpu::Dx12Compiler::Fxc => true,
        wgpu::Dx12Compiler::Auto => !dxcompiler_loads(),
        _ => false,
    }
}

#[cfg(windows)]
fn dxcompiler_loads() -> bool {
    // SAFETY: loading the library runs its initialisation only, as wgpu's own check does.
    unsafe { libloading::Library::new("dxcompiler.dll") }.is_ok()
}

#[cfg(not(windows))]
fn dxcompiler_loads() -> bool {
    false
}

pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The window's surface, shared with the presenters [`Gpu::loading_clone`] makes: when it is
    /// lost it is made again from `window` (see [`Gpu::acquire`]), the new one theirs too.
    surface: Arc<Mutex<WindowSurface>>,
    window: Arc<dyn wgpu::DisplayAndWindowHandle>,
    pub config: wgpu::SurfaceConfiguration,
    /// The swapchain format viewed as sRGB so shaders can write linear values.
    pub view_format: wgpu::TextureFormat,
    /// The device traces rays (hardware ray tracing, asked for and supported; see raytrace.rs).
    pub ray_tracing: bool,
    /// The graphics draw in tiles kept on the chip (Metal: Apple's own chips), where a target a
    /// pass leaves unkept never goes out to memory (see `Renderer::render`).
    pub tiled: bool,
    /// A real swapchain frame has been queued for presentation (not an offscreen photo).
    presented: bool,
    /// A suboptimal frame remains valid until presentation. Reconfigure only before
    /// acquiring the next frame, after that texture has been presented or dropped.
    needs_reconfigure: bool,
    /// What the window's surface was last configured as, shared with the presenters
    /// [`Gpu::loading_clone`] makes (see [`Gpu::open`]).
    surface_ready: Arc<SurfaceReady>,
}

/// What a window's surface was last configured as, by whichever of its presenters did it; none
/// before the first, which a thread can wait for (see [`Gpu::open`]).
#[derive(Default)]
struct SurfaceReady {
    configured: Mutex<Option<wgpu::SurfaceConfiguration>>,
    changed: std::sync::Condvar,
    /// How many times it was configured.
    #[cfg(test)]
    times: std::sync::atomic::AtomicU32,
}

impl SurfaceReady {
    fn lock(&self) -> MutexGuard<'_, Option<wgpu::SurfaceConfiguration>> {
        self.configured.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn set(&self, config: &wgpu::SurfaceConfiguration) {
        *self.lock() = Some(config.clone());
        #[cfg(test)]
        self.times.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.changed.notify_all();
    }

    fn is_set(&self) -> bool {
        self.lock().is_some()
    }

    fn is(&self, config: &wgpu::SurfaceConfiguration) -> bool {
        self.lock().as_ref() == Some(config)
    }

    fn wait(&self) {
        let mut configured = self.lock();
        while configured.is_none() {
            configured = self.changed.wait(configured).unwrap_or_else(|p| p.into_inner());
        }
    }
}

impl Gpu {
    /// Opens the graphics card for `window` and configures its surface. With `ray_tracing`, and
    /// when the card traces rays in hardware, the device can trace them (see raytrace.rs).
    pub fn new(window: impl wgpu::DisplayAndWindowHandle + 'static, width: u32, height: u32, vsync: bool, ray_tracing: bool) -> Result<Self> {
        let gpu = Self::open(window, width, height, vsync, ray_tracing)?;
        gpu.configure_surface();
        Ok(gpu)
    }

    /// Opens the graphics card for `window` as [`Gpu::new`] does, its surface not configured yet:
    /// its first configuration takes the driver a third of a second (NVIDIA's, on Vulkan), which
    /// one thread can spend while another builds the renderer with the device. Configured by
    /// [`Gpu::configure_surface`] (or by the first [`Gpu::acquire`]); until it is, nothing may
    /// submit work to the queue (wgpu fails a configuration whose wait for the queue sees another
    /// thread submit): a thread that will waits for it first, [`Gpu::wait_for_surface`].
    pub fn open(window: impl wgpu::DisplayAndWindowHandle + 'static, width: u32, height: u32, vsync: bool, ray_tracing: bool) -> Result<Self> {
        // (`TA_GPU_BUDGET=<percent>`: the card refuses what would take the game past that share of
        // the memory the system gives it, as a full card does; for trying the game short of memory.
        // Without it the system lends the card ordinary memory when its own runs out, slowly.)
        let budget = std::env::var("TA_GPU_BUDGET").ok().and_then(|v| v.parse::<u8>().ok());
        let dx12_fxc = dx12_compiles_with_fxc(&backend_options().dx12.shader_compiler);
        // (The window kept: a surface lost is made again from it.)
        let window: Arc<dyn wgpu::DisplayAndWindowHandle> = Arc::new(window);
        let power = wgpu::PowerPreference::HighPerformance;
        let (instance, chosen) = opened(Some(&window), power, budget);
        let (surface, adapter) = match chosen {
            Some((Some(surface), adapter)) => (surface, adapter),
            _ => {
                let surface = instance.create_surface(window.clone()).context("creating window surface")?;
                let options = wgpu::RequestAdapterOptions { power_preference: power, compatible_surface: Some(&surface), force_fallback_adapter: false, apply_limit_buckets: false };
                let adapter = pollster::block_on(instance.request_adapter(&options)).context("no suitable GPU adapter found")?;
                (surface, adapter)
            }
        };
        let info = adapter.get_info();
        log::info!("GPU: {} ({:?}, driver {})", info.name, info.backend, info.driver_info);
        let fxc = info.backend == wgpu::Backend::Dx12 && dx12_fxc;
        if info.backend == wgpu::Backend::Dx12 {
            log::info!("Direct3D 12 compiles shaders with {}", if fxc { "FXC (d3dcompiler_47.dll)" } else { "DXC (dxcompiler.dll)" });
        }
        crate::util::set_side_by_side(info.backend != wgpu::Backend::Dx12 || fxc);

        let supported = adapter.limits();
        let required_limits = wgpu::Limits {
            max_texture_dimension_2d: supported.max_texture_dimension_2d.min(16384),
            max_texture_array_layers: supported.max_texture_array_layers.min(MOST_TEXTURE_LAYERS),
            max_storage_buffer_binding_size: supported.max_storage_buffer_binding_size,
            max_buffer_size: supported.max_buffer_size,
            ..wgpu::Limits::default()
        };
        // (Adapter-specific format features allow 2x and 8x antialiasing where supported.)
        // (Block-compressed textures: the paint of models with surfaces of their own, read as
        // it is stored; without them it is decoded first, model/surfaced.rs.)
        let wanted = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES | wgpu::Features::TEXTURE_COMPRESSION_BC;
        let features = adapter.features() & wanted;
        // Ray tracing: ray queries (still experimental in wgpu), their limits, and more textures
        // per shader stage than the default 16 (the traced results join the frame's bindings,
        // which brings the water's pipeline, reading the scene behind it too, to 18).
        let can_trace = adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) && supported.max_sampled_textures_per_shader_stage >= 18;
        if ray_tracing && !can_trace {
            log::info!("ray tracing: not supported by this graphics card");
        }
        let traced = ray_tracing && can_trace;
        let request = |traced: bool| wgpu::DeviceDescriptor {
            label: Some("ta device"),
            required_features: if traced { features | wgpu::Features::EXPERIMENTAL_RAY_QUERY } else { features },
            required_limits: if traced {
                wgpu::Limits { max_sampled_textures_per_shader_stage: supported.max_sampled_textures_per_shader_stage.min(32), ..required_limits.clone() }
                    .using_acceleration_structure_values(supported.clone())
            } else {
                required_limits.clone()
            },
            // SAFETY: ray queries are the one experimental feature asked for; the renderer uses
            // them as wgpu's own ray query examples do (see raytrace.rs).
            experimental_features: if traced { unsafe { wgpu::ExperimentalFeatures::enabled() } } else { wgpu::ExperimentalFeatures::disabled() },
            ..Default::default()
        };
        // (Should the card refuse the device with ray tracing, it opens without.)
        let (device, queue, traced) = match pollster::block_on(adapter.request_device(&request(traced))) {
            Ok((d, q)) => (d, q, traced),
            Err(e) if traced => {
                log::warn!("ray tracing: the graphics card refused it ({e}); starting without");
                let (d, q) = pollster::block_on(adapter.request_device(&request(false))).context("creating GPU device")?;
                (d, q, false)
            }
            Err(e) => return Err(e).context("creating GPU device"),
        };
        if traced {
            log::info!("ray tracing: on");
        }
        device.on_uncaptured_error(Arc::new(|e| report_uncaptured(&e)));
        // (A device lost, to the driver or a full card: everything made with it after is invalid.)
        device.set_device_lost_callback(|reason, message| {
            DEVICE_LOST.store(true, Ordering::Relaxed);
            log::error!("wgpu: the graphics device was lost ({reason:?}): {message}");
        });

        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .context("surface is not supported by the adapter")?;
        let caps = surface.get_capabilities(&adapter);
        // A plain swapchain format, the battlefield drawn through its sRGB view (`surface_format`).
        let base = surface_format(&caps.formats).unwrap_or(config.format);
        config.format = base;
        let view_format = base.add_srgb_suffix();
        if view_format != base {
            config.view_formats = vec![view_format];
        }
        log::info!("window: {base:?}, the battlefield drawn as {view_format:?} (offered: {:?})", caps.formats);
        if !view_format.is_srgb() {
            log::warn!("window: no format with an sRGB view offered: the battlefield may look too dark");
        }
        config.present_mode = if vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync };
        config.desired_maximum_frame_latency = 2;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;

        let tiled = adapter.get_info().backend == wgpu::Backend::Metal;
        let surface = Arc::new(Mutex::new(WindowSurface::from(surface)));
        let surface_ready = Arc::default();
        Ok(Gpu { instance, adapter, device, queue, surface, window, config, view_format, ray_tracing: traced, tiled, presented: false, needs_reconfigure: false, surface_ready })
    }

    /// Configures the window's surface if it never was (see [`Gpu::open`]).
    pub fn configure_surface(&self) {
        if !self.surface_ready.is_set() {
            self.configure();
        }
    }

    /// Whether the window's surface has been configured (see [`Gpu::open`]).
    pub fn surface_configured(&self) -> bool {
        self.surface_ready.is_set()
    }

    /// Waits until the window's surface has been configured, on another thread (see
    /// [`Gpu::open`]): before anything that submits work to the queue.
    pub fn wait_for_surface(&self) {
        self.surface_ready.wait();
    }

    /// Configures the window's surface with this presenter's configuration, but not while the driver makes
    /// pipelines (compiling.rs): then it is not, yet. (The first time there are no old pictures to go, and it is done
    /// beside the renderer's making: [`Gpu::open`].)
    fn configure(&self) -> bool {
        let alone = compiling::replacing();
        if alone.is_none() && self.surface_ready.is_set() {
            return false;
        }
        log::debug!("the window's surface: {} x {}, {:?}", self.config.width, self.config.height, self.config.present_mode);
        self.surface().configure(&self.device, &self.config);
        self.surface_ready.set(&self.config);
        true
    }

    /// Configures the window's surface where it is not what this presenter's configuration makes
    /// it (or is due to be: `needs_reconfigure`), now or, while the driver makes pipelines, with the first frame after
    /// ([`Gpu::acquire`]). A window tells its size again when it is shown, and the renderer is given it at the end of
    /// every load, mostly the size it has: configured for that each time, the driver replaced the window's pictures
    /// four times in the game's start, while the loader had it compile shaders on other threads. Now and then, on a
    /// busy computer, NVIDIA's never came back from that, or lost the device (compiling.rs).
    fn fit_surface(&mut self) {
        if std::mem::take(&mut self.needs_reconfigure) || !self.surface_ready.is(&self.config) {
            self.needs_reconfigure = !self.configure();
        }
    }

    /// A lightweight presenter for the same window while the renderer is constructed
    /// on a worker. GPU handles and the surface are shared (a surface lost and made again by
    /// either is the new one for both); configuration and presentation tracking are
    /// independent. Only one owner may acquire, configure or present the surface at a time.
    /// During loading that is the main-thread loading screen: the worker may create
    /// resources and upload data, but must not touch the swapchain.
    /// Resize the renderer to the window's current dimensions when handing it back.
    pub fn loading_clone(&self) -> Self {
        Self {
            instance: self.instance.clone(),
            adapter: self.adapter.clone(),
            device: self.device.clone(),
            queue: self.queue.clone(),
            surface: self.surface.clone(),
            window: self.window.clone(),
            config: self.config.clone(),
            view_format: self.view_format,
            ray_tracing: self.ray_tracing,
            tiled: self.tiled,
            presented: false,
            needs_reconfigure: false,
            surface_ready: self.surface_ready.clone(),
        }
    }

    /// The window's surface (see `surface`).
    fn surface(&self) -> MutexGuard<'_, WindowSurface> {
        self.surface.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.fit_surface();
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        self.config.present_mode = if vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync };
        self.fit_surface();
    }

    /// Whether a window frame has been rendered and queued for presentation. A hidden
    /// startup window can be shown now; skipped frames and offscreen renders do not count.
    pub fn has_presented(&self) -> bool {
        self.presented
    }

    /// Queues a completed swapchain frame and records that this presenter has drawn.
    pub fn present(&mut self, frame: wgpu::SurfaceTexture) {
        self.queue.present(frame);
        self.presented = true;
    }

    /// Acquires the next swapchain image, reconfiguring on recoverable errors, and making the
    /// surface again from the window when it was lost. None where there is none to draw on now: this frame is skipped.
    pub fn acquire(&mut self) -> Option<wgpu::SurfaceTexture> {
        if std::mem::take(&mut self.needs_reconfigure) || !self.surface_ready.is_set() {
            self.needs_reconfigure = !self.configure();
            if self.needs_reconfigure {
                return None;
            }
        }
        // (The surface let go before what follows locks it again.)
        let current = self.surface().get_current_texture();
        match current {
            wgpu::CurrentSurfaceTexture::Success(t) => Some(t),
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                // wgpu forbids configuring while an acquired texture is alive. This frame
                // can still be drawn; rebuild on the next acquire after it has been released.
                self.needs_reconfigure = true;
                Some(t)
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.needs_reconfigure = !self.configure();
                None
            }
            // (Configured again, a lost surface stays lost: on Vulkan the window showed no
            // frame again, frozen or black.)
            wgpu::CurrentSurfaceTexture::Lost => {
                self.remake_surface();
                None
            }
            other => {
                log::debug!("skipping frame: {other:?}");
                None
            }
        }
    }

    /// Makes the window's surface again and configures it once the lost one is gone (its
    /// swapchain held the window); tried again at the next frame if it cannot be made.
    fn remake_surface(&mut self) {
        // (Not while the driver makes pipelines: with the next frame, which finds it lost again.)
        let Some(_alone) = compiling::replacing() else { return };
        match self.instance.create_surface(self.window.clone()) {
            Ok(surface) => {
                let mut shared = self.surface();
                *shared = surface.into();
                shared.configure(&self.device, &self.config);
                self.surface_ready.set(&self.config);
                log::warn!("graphics: the window's surface was lost and has been made again");
            }
            Err(e) => log::error!("graphics: the window's surface was lost and could not be made again: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's format has an sRGB twin for the battlefield to be drawn through, whatever the
    /// driver offers first (one without, the battlefield is far too dark: issue #201); an sRGB one
    /// if none has, else the first offered.
    #[test]
    fn the_window_takes_a_format_with_an_srgb_view() {
        use wgpu::TextureFormat as F;
        // (What drivers offer on Windows and X11: as before.)
        assert_eq!(surface_format(&[F::Bgra8UnormSrgb, F::Bgra8Unorm, F::Rgba8UnormSrgb, F::Rgba8Unorm]), Some(F::Bgra8Unorm));
        assert_eq!(surface_format(&[F::Bgra8Unorm, F::Bgra8UnormSrgb]), Some(F::Bgra8Unorm));
        // A format without an sRGB twin first: passed over.
        assert_eq!(surface_format(&[F::Rgb10a2Unorm, F::Bgra8UnormSrgb, F::Bgra8Unorm]), Some(F::Bgra8Unorm));
        assert_eq!(surface_format(&[F::Rgba16Float, F::Rgb10a2Unorm, F::Rgba8Snorm, F::Rgba8Unorm, F::Rgba8UnormSrgb]), Some(F::Rgba8Unorm));
        // Only an sRGB one with a twin: drawn into as it is.
        assert_eq!(surface_format(&[F::Rgb10a2Unorm, F::Bgra8UnormSrgb]), Some(F::Bgra8UnormSrgb));
        // None: the first.
        assert_eq!(surface_format(&[F::Rgb10a2Unorm, F::Rgba16Float]), Some(F::Rgb10a2Unorm));
        assert_eq!(surface_format(&[]), None);
    }

    /// Direct3D 12 compiles with the dxcompiler.dll shipped beside the game, by its own path (never
    /// one found along the PATH), and with FXC without it.
    #[test]
    fn direct3d_12_compiles_with_the_shipped_dxc_else_fxc() {
        let shipped = std::path::PathBuf::from(r"C:\Games\TA Reborn\dxcompiler.dll");
        match dx12_compiler(Some(shipped.clone())) {
            wgpu::Dx12Compiler::DynamicDxc { dxc_path } => assert_eq!(std::path::Path::new(&dxc_path), shipped),
            other => panic!("expected the shipped DXC, got {other:?}"),
        }
        assert!(matches!(dx12_compiler(None), wgpu::Dx12Compiler::Fxc));
        assert!(!dx12_compiles_with_fxc(&dx12_compiler(Some(shipped))));
        assert!(dx12_compiles_with_fxc(&dx12_compiler(None)));
    }

    /// The backend is chosen before the instance opens when, and only when, debug layers are on
    /// and there is more than one backend: Direct3D 12's debug layer is never on beside a device of
    /// another backend (the native tests' exit code 2173), and a release build opens them all.
    #[test]
    fn debug_layers_open_on_the_backend_drawn_with_alone() {
        use wgpu::{Backends, InstanceFlags};
        let both = Backends::DX12 | Backends::VULKAN;
        assert!(chosen_first(both, InstanceFlags::debugging()));
        assert!(chosen_first(native_backends(), InstanceFlags::debugging()));
        assert!(chosen_first(both, InstanceFlags::GPU_BASED_VALIDATION));
        assert!(!chosen_first(both, InstanceFlags::empty()), "a release build opens them all, as it did");
        assert!(!chosen_first(both, InstanceFlags::DEBUG), "labels and names alone turn no debug layer on");
        assert!(!chosen_first(Backends::VULKAN, InstanceFlags::debugging()), "one backend: nothing to choose");
        assert!(!choosing_flags(InstanceFlags::all()).intersects(DEBUG_LAYERS | InstanceFlags::DEBUG), "chosen without them");
        assert!(choosing_flags(InstanceFlags::all()).contains(InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER), "what bears on the adapters offered is kept");
    }

    /// Opened a backend at a time, the adapter is the one wgpu takes of all the backends' at once:
    /// the first of the best rank of them all, listed in wgpu's order (its `get_order` and a stable
    /// sort), for each power preference and every way three backends may offer up to two adapters
    /// each, of any kinds; and the backends after the one it comes from are opened only while one
    /// of them could still be taken.
    #[test]
    fn the_adapter_chosen_a_backend_at_a_time_is_wgpus_choice_of_them_all() {
        use wgpu::{DeviceType as D, PowerPreference as P};
        // (wgpu-core 30.0.1, instance.rs, `request_adapter`'s.)
        fn get_order(device_type: D, prefer_integrated_gpu: bool) -> u8 {
            match device_type {
                D::DiscreteGpu if prefer_integrated_gpu => 2,
                D::IntegratedGpu if prefer_integrated_gpu => 1,
                D::DiscreteGpu => 1,
                D::IntegratedGpu => 2,
                D::Other => 3,
                D::VirtualGpu => 4,
                D::Cpu => 5,
            }
        }
        // wgpu's choice of adapters listed in its order: (backend, its adapter) of the first taken.
        fn wgpus(listed: &[(usize, usize, D)], power: P) -> Option<(usize, usize)> {
            let mut sorted = listed.to_vec();
            match power {
                P::LowPower => sorted.sort_by_key(|a| get_order(a.2, true)),
                P::HighPerformance => sorted.sort_by_key(|a| get_order(a.2, false)),
                P::None => {}
            }
            sorted.first().map(|&(backend, adapter, _)| (backend, adapter))
        }
        let kinds = [D::Other, D::IntegratedGpu, D::DiscreteGpu, D::VirtualGpu, D::Cpu];
        for power in [P::None, P::LowPower, P::HighPerformance] {
            for kind in kinds {
                let order = match power { P::LowPower => get_order(kind, true), P::HighPerformance => get_order(kind, false), P::None => 1 };
                assert_eq!(rank(kind, power), order, "{power:?} {kind:?}");
            }
        }
        let mut offers: Vec<Vec<D>> = vec![vec![]];
        offers.extend(kinds.iter().map(|&k| vec![k]));
        offers.extend(kinds.iter().flat_map(|&a| kinds.iter().map(move |&b| vec![a, b])));
        let mut checked = 0;
        for power in [P::None, P::LowPower, P::HighPerformance] {
            for a in &offers {
                for b in &offers {
                    for c in &offers {
                        let backends = [a, b, c];
                        let listed: Vec<(usize, usize, D)> = backends.iter().enumerate().flat_map(|(i, list)| list.iter().enumerate().map(move |(j, &kind)| (i, j, kind))).collect();
                        let taken = wgpus(&listed, power);
                        // A backend at a time: each one's own choice (wgpu's of its adapters alone).
                        let mut best = Best::new();
                        let mut opened = 0;
                        for (i, list) in backends.iter().enumerate() {
                            opened += 1;
                            let own: Vec<(usize, usize, D)> = list.iter().enumerate().map(|(j, &kind)| (i, j, kind)).collect();
                            if let Some((i, j)) = wgpus(&own, power) {
                                best.offer(rank(list[j], power), (i, j));
                                if best.settled() {
                                    break;
                                }
                            }
                        }
                        assert_eq!(best.chosen, taken, "{power:?} {backends:?}");
                        let unbeaten = taken.filter(|&(i, j)| rank(backends[i][j], power) == 1);
                        assert_eq!(opened, unbeaten.map_or(3, |(i, _)| i + 1), "{power:?} {backends:?}");
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 3 * 31 * 31 * 31);
    }

    /// The card's refusals of memory reported outside an error scope are counted (a battlefield's
    /// loading fails cleanly on them), its other errors not.
    #[test]
    fn refused_memory_is_counted() {
        let before = out_of_memory_events();
        report_uncaptured(&wgpu::Error::OutOfMemory { source: Box::new(std::io::Error::other("no room")) });
        report_uncaptured(&wgpu::Error::OutOfMemory { source: Box::new(std::io::Error::other("no room")) });
        report_uncaptured(&wgpu::Error::Internal { source: Box::new(std::io::Error::other("other")), description: "other".into() });
        // (Other tests may report too: at least these two.)
        assert!(out_of_memory_events() >= before + 2);
    }

    /// A buffer the card cannot make is returned unmade, without the panic of wgpu's own
    /// `create_buffer_init` (which crashed the game when a battlefield loaded on a full card); one it
    /// can make holds its contents.
    #[test]
    #[ignore = "requires a GPU; run with --ignored"]
    fn a_buffer_the_card_cannot_make_is_no_crash() {
        let instance = open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("GPU adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("GPU device");
        // Larger than the device makes buffers: invalid from the start, as one refused for want of
        // memory is (its error caught here, where a test has no handler to log it).
        let too_big = vec![7u8; (device.limits().max_buffer_size + 4) as usize];
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let _unmade = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("too big"), contents: &too_big, usage: wgpu::BufferUsages::VERTEX });
        assert!(pollster::block_on(scope.pop()).is_some(), "the card refused it");
        drop(too_big);
        // One it can make: its contents, read back.
        let contents: Vec<u8> = (0..10u8).collect();
        let made = device.create_buffer_checked(&wgpu::util::BufferInitDescriptor { label: Some("made"), contents: &contents, usage: wgpu::BufferUsages::COPY_SRC });
        let read = device.create_buffer(&wgpu::BufferDescriptor { label: Some("read"), size: 12, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_buffer_to_buffer(&made, 0, &read, 0, 12);
        queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |r| r.expect("readback"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        assert_eq!(&read.get_mapped_range(..).expect("mapped")[..10], &contents[..]);
    }

    /// The probe says yes on a card with room, and leaves nothing behind.
    #[test]
    #[ignore = "requires a GPU; run with --ignored"]
    fn a_card_with_room_can_allocate() {
        let instance = open_instance(None, wgpu::PowerPreference::default(), None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("GPU adapter");
        let (device, _queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("GPU device");
        assert!(can_allocate(&device));
        assert!(can_allocate(&device), "twice");
    }

    /// On a hidden window (`WGPU_BACKEND=vulkan` tries Vulkan): a surface made again, as one lost
    /// is, draws at once, for the loading screen's presenter sharing it too (the lost one gone:
    /// its swapchain held the window); and it is configured only for what changes: a window that
    /// tells its size again, or a renderer handed back at the size the loading screen had, leaves
    /// it as it is ([`Gpu::fit_surface`]). And (one window a process: winit makes one event loop)
    /// the renderer made on it fills the ground map again when a change of world draws the
    /// ground again, as the map editor's change of planet does. At the end the card is lost with a
    /// frame claimed: no crash.
    #[cfg(windows)]
    #[test]
    #[ignore = "requires a GPU and a window; run with --ignored"]
    #[allow(deprecated)]
    fn a_surface_made_again_draws_and_a_change_of_world_fills_the_ground_map_again() {
        use ta_formats::tnt::{FEATURE_NONE, FEATURE_VOID, TILE_SIZE, TntMap};
        use winit::platform::windows::EventLoopBuilderExtWindows;
        let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().expect("event loop");
        let attributes = winit::window::Window::default_attributes().with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(640, 480));
        let window = Arc::new(event_loop.create_window(attributes).expect("window"));
        let mut gpu = Gpu::new(window.clone(), 640, 480, true, false).expect("GPU");
        let frame = gpu.acquire().expect("a frame");
        gpu.present(frame);
        let mut loading = gpu.loading_clone();
        // As `acquire` does when the surface is lost.
        gpu.remake_surface();
        let frame = gpu.acquire().expect("a frame on the surface made again");
        gpu.present(frame);
        let times = |gpu: &Gpu| gpu.surface_ready.times.load(std::sync::atomic::Ordering::Relaxed);
        let before = times(&gpu);
        loading.resize(640, 480);
        assert_eq!(times(&gpu), before, "the size it has");
        let frame = loading.acquire().expect("the loading screen's presenter draws on it too");
        loading.present(frame);
        loading.resize(600, 400);
        assert_eq!(times(&gpu), before + 1, "another size");
        gpu.resize(600, 400);
        gpu.set_vsync(true);
        assert_eq!(times(&gpu), before + 1, "handed back as the loading screen left it");
        gpu.set_vsync(false);
        assert_eq!(times(&gpu), before + 2, "shown another way");
        gpu.set_vsync(true);
        // While a thread makes a pipeline the surface is left as it is, and nothing drawn; it is the new size with the
        // first frame after.
        let (begun, begins) = std::sync::mpsc::channel();
        let (end, ends) = std::sync::mpsc::channel::<()>();
        let work = std::thread::spawn(move || {
            let _making = compiling::making();
            begun.send(()).unwrap();
            ends.recv().unwrap();
        });
        begins.recv().unwrap();
        let before = times(&gpu);
        gpu.resize(640, 480);
        assert!(gpu.acquire().is_none() && gpu.acquire().is_none(), "nothing to draw on yet");
        assert_eq!(times(&gpu), before, "the surface replaced while a pipeline was made");
        end.send(()).unwrap();
        work.join().unwrap();
        let frame = gpu.acquire().expect("a frame of the new size");
        assert_eq!((times(&gpu), frame.texture.width()), (before + 1, 640));
        gpu.present(frame);
        drop(loading);
        // A rock west of x = 32 in the void.
        let (w, h) = (64u32, 64u32);
        let void = |i: usize| i as u32 % w >= 32;
        let map = TntMap {
            width: w,
            height: h,
            sea_level: 0,
            tiles: vec![Box::new([0u8; TILE_SIZE * TILE_SIZE]), Box::new([120u8; TILE_SIZE * TILE_SIZE])],
            tile_map: vec![0; (w / 2 * h / 2) as usize],
            heights: (0..(w * h) as usize).map(|i| if void(i) { 0 } else { 100 }).collect(),
            features: (0..(w * h) as usize).map(|i| if void(i) { FEATURE_VOID } else { FEATURE_NONE }).collect(),
            feature_names: Vec::new(),
            minimap: Default::default(),
            flags: Vec::new(),
        };
        let mut renderer = crate::Renderer::with_gpu(gpu, 640, 480, crate::RendererOptions::default()).expect("renderer");
        let greys: Vec<u8> = (0..=255u8).flat_map(|i| [i, i, i, 0]).collect();
        renderer.load_map(&map, &ta_formats::image::Palette::parse(&greys).unwrap());
        let fill = |renderer: &mut crate::Renderer| {
            let mut encoder = renderer.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            renderer.terrain_shadow.update(&renderer.gpu.queue, &mut encoder, glam::Vec3::new(0.4, 0.8, 0.3), false);
            renderer.gpu.queue.submit([encoder.finish()]);
        };
        fill(&mut renderer);
        assert!(!renderer.terrain_shadow.will_fill(), "the ground map is filled");
        renderer.set_ground_world("Asteroid Belt", false);
        assert!(renderer.terrain_shadow.will_fill(), "in space, the ground drawn again: the ground map to be filled again");
        fill(&mut renderer);
        renderer.set_ground_world("Asteroid Belt", false);
        assert!(!renderer.terrain_shadow.will_fill(), "the same world: nothing drawn again");
        renderer.set_ground_world("Metal", false);
        assert!(renderer.terrain_shadow.will_fill(), "a metal world's ground, drawn again");
        // Its void, painted black, is open: a deck painted over it closes it, and black opens it again.
        let deck: Vec<u16> = (0..w / 2 * h / 2).map(|i| (i % (w / 2) >= w / 4) as u16).collect();
        let mut paint = |tiles: &[u16], x0: u32, x1: u32| renderer.terrain.as_mut().unwrap().update_tiles(&renderer.gpu.queue, tiles, x0, 4, x1, 20);
        assert!(!paint(&deck, 2, 10), "nothing painted over the void");
        assert!(!paint(&deck, 16, 20), "a strip of the deck: most of the void still black");
        assert!(paint(&deck, 16, 30), "the deck");
        assert!(!paint(&deck, 16, 30), "the same again");
        assert!(paint(&map.tile_map, 16, 30), "black again");
        // Last, the card lost with a frame claimed, which is given up: the surface goes without a crash,
        // and the game can say why it closes ([`WindowSurface`]). (Not polled, which would let the frame
        // go, and nobody polls a device that is lost; so the word of it is given here.)
        let frame = renderer.gpu.acquire().expect("a frame");
        renderer.gpu.device.destroy();
        DEVICE_LOST.store(true, Ordering::Relaxed);
        drop(frame);
        drop(renderer);
    }
}
