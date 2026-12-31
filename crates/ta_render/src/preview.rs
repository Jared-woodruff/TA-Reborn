//! A small, headless studio for launcher skin previews. It shares the battle's mesh,
//! material, shader and portrait finishing path; no window, terrain or battle is created.

use anyhow::{Context, Result, ensure};
use glam::Mat4;
use ta_formats::{gaf::Gaf, image::Palette, model3do::Model3do};

use crate::{FrameResources, frame_group, model::{ModelId, ModelRenderer, TextureLibrary},
    portrait::{PortraitRequest, PortraitStudio, StudioSettings}, storage_entry, texture_entry, turntable::{Exhibit, Set, Shop, Shot}, util};

pub mod parade;

pub struct PreviewModel {
    pub unit: String,
    pub object: String,
    pub model: Model3do,
    /// Finished standing pose from the caller's script sandbox; hidden pieces are zero.
    pub pieces: Option<Vec<Mat4>>,
    /// It stands on land (`UnitDef::stands_on_land`): pictured without what its model reaches
    /// under the ground, as the game's portraits are.
    pub ground: bool,
}

/// Premultiplied sRGB RGBA, ready for an egui colour image (the same convention as portraits).
pub struct PreviewImage {
    pub size: u32,
    pub rgba: Vec<u8>,
}

/// A picture of the paint shop (`crate::turntable`): opaque sRGB RGBA, row by row.
pub struct ShopPicture {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    /// How tall the taller of its units is: the [`Shot::tall`] that shows them best.
    pub tall: f32,
}

pub struct UnitStudio {
    device: wgpu::Device,
    queue: wgpu::Queue,
    frame_layout: wgpu::BindGroupLayout,
    frame: wgpu::BindGroup,
    portrait: PortraitStudio,
    models: Option<ModelRenderer>,
    subjects: Vec<(ModelId, Vec<Mat4>, bool)>,
    /// Whether the units are Reborn's ([`UnitStudio::set_art_style`]).
    reborn: bool,
    readback: Option<(u64, wgpu::Buffer)>,
    /// The paint shop, once a picture of it was asked for, and what its pictures are read back through.
    shop: Option<Shop>,
    shop_readback: Option<wgpu::Buffer>,
}

/// A picture read back from the graphics card (`size` pixels, its width a multiple of 64), by way of
/// `buffer`, kept for the next one as large.
pub(crate) fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, buffer: &mut Option<(u64, wgpu::Buffer)>, picture: &wgpu::Texture, size: [u32; 2]) -> Result<Vec<u8>> {
    let padded = size[0] * 4; // Widths are multiples of 64: every row is copy-aligned.
    let bytes = u64::from(padded) * u64::from(size[1]);
    if buffer.as_ref().is_none_or(|(old, _)| *old != bytes) {
        *buffer = Some((bytes, device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("preview readback"), size: bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false,
        })));
    }
    let buffer = &buffer.as_ref().expect("created above").1;
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("preview readback") });
    encoder.copy_texture_to_buffer(picture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer,
        layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(size[1]) } },
        wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 });
    queue.submit(Some(encoder.finish()));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(5)) })
        .context("reading the unit preview")?;
    let read = slice.get_mapped_range().context("mapping the unit preview")?.to_vec();
    buffer.unmap();
    Ok(read)
}

/// Held by a studio while it makes its pipelines: the launcher has two of them, each on a thread of its
/// own, and Direct3D 12's compiler makes one at a time (`util::side_by_side`).
pub(crate) fn making_pipelines() -> std::sync::MutexGuard<'static, ()> {
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A graphics device of `what`'s own, with no window: for pictures that are read back.
pub(crate) fn headless(what: &str) -> Result<(wgpu::Device, wgpu::Queue)> {
    let instance = crate::gpu::open_instance(None, wgpu::PowerPreference::HighPerformance, None);
    // (The card the game draws on, as `Gpu::new` asks for it: low power took a computer's
    // integrated graphics beside its graphics card, and their driver, not the game's.)
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: None,
        force_fallback_adapter: false, apply_limit_buckets: false,
    // (wgpu tells of every kind of driver it did not ask, too: that is for the log.)
    })).inspect_err(|error| log::warn!("{what}: {error}")).map_err(|_| anyhow::anyhow!("no suitable graphics adapter found"))?;
    let info = adapter.get_info();
    log::info!("{what} GPU: {} ({:?}, {:?}, driver {})", info.name, info.backend, info.device_type, info.driver_info);
    let supported = adapter.limits();
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some(what),
        required_features: adapter.features() & (wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES | wgpu::Features::TEXTURE_COMPRESSION_BC),
        required_limits: wgpu::Limits { max_texture_array_layers: supported.max_texture_array_layers.min(2048),
            max_storage_buffer_binding_size: supported.max_storage_buffer_binding_size, max_buffer_size: supported.max_buffer_size, ..Default::default() },
        ..Default::default()
    })).context("opening the preview graphics device")
}

impl UnitStudio {
    pub fn new() -> Result<Self> {
        let (device, queue) = headless("unit preview")?;
        // This headless path does not request ray queries or create a battle renderer.
        util::set_ray_traced(false);
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("preview frame layout"), entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
                storage_entry(3), storage_entry(4), texture_entry(5),
                wgpu::BindGroupLayoutEntry { binding: 6, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                texture_entry(7), texture_entry(8), texture_entry(9),
            ],
        });
        let portrait = { let _alone = making_pipelines(); PortraitStudio::with_device(&device) };
        let depth = util::Target::new(&device, "preview shadow dummy", 1, 1, util::DEPTH_FORMAT, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let dummy = util::Target::new(&device, "preview map dummy", 1, 1, wgpu::TextureFormat::Rgba8Unorm, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let comparison = device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
        let lights = device.create_buffer(&wgpu::BufferDescriptor { label: Some("preview light dummy"), size: 128,
            usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let grid = device.create_buffer(&wgpu::BufferDescriptor { label: Some("preview grid dummy"), size: 16,
            usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let frame = frame_group(&device, "preview frame", &frame_layout, &FrameResources {
            frame_buffer: portrait.frame_buffer(), shadow_view: &depth.view, shadow_sampler: &comparison,
            light_buffer: &lights, light_grid_buffer: &grid, los_view: &dummy.view, los_sampler: &sampler,
            occlusion_view: &dummy.view, cloud_view: &dummy.view, ground_view: &dummy.view, rt_views: None,
        });
        Ok(Self { device, queue, frame_layout, frame, portrait, models: None, subjects: Vec::new(), reborn: true, readback: None, shop: None, shop_readback: None })
    }

    /// Replaces the bounded scene. The caller keeps its source data for a later skin change.
    pub fn set_skin(&mut self, gafs: &[Gaf], palette: &Palette, skin: &ta_skins::Pack, subjects: &[PreviewModel]) -> Result<()> {
        self.load(gafs, palette, skin, subjects, false)
    }

    /// As [`UnitStudio::set_skin`], for an editor: every unit takes a livery (the skin's, or
    /// Reborn's own colours without one), which [`UnitStudio::set_livery`] then changes from
    /// one picture to the next.
    pub fn set_skin_for_editing(&mut self, gafs: &[Gaf], palette: &Palette, skin: &ta_skins::Pack, subjects: &[PreviewModel]) -> Result<()> {
        self.load(gafs, palette, skin, subjects, true)
    }

    /// The livery the units are painted with (none: Reborn's own): one small write, the models
    /// as they are. Faces painted only by a skin made for editing, or with a livery of its own.
    pub fn set_livery(&mut self, livery: Option<&ta_skins::Livery>) -> Result<()> {
        let models = self.models.as_ref().context("preview models have not been loaded")?;
        models.textures.set_liveries(&self.queue, livery, livery);
        Ok(())
    }

    fn load(&mut self, gafs: &[Gaf], palette: &Palette, skin: &ta_skins::Pack, subjects: &[PreviewModel], editing: bool) -> Result<()> {
        ensure!(!subjects.is_empty() && subjects.len() <= 8, "a preview needs one to eight models");
        // (The last units' renderer, for its pipelines. Its paint, that of a pair, is let go once the next is made.)
        let last = self.models.take();
        self.subjects.clear();
        // (Only the subjects' textures: a few dozen layers to redraw, not the whole install's.)
        let used: std::collections::HashSet<String> = subjects.iter().flat_map(|s| crate::model::drawn_textures(&s.model)).collect();
        let textures = if editing {
            TextureLibrary::new_for_liveries(&self.device, &self.queue, gafs, palette, Some(skin), Some(&used))
        } else {
            TextureLibrary::new_with_skin(&self.device, &self.queue, gafs, palette, Some(skin), Some(&used))
        };
        let mut models = match last {
            Some(last) => last.for_others(&self.device, textures),
            None => Err(Box::new(textures)),
        }
        .unwrap_or_else(|textures| {
            let _alone = making_pipelines();
            ModelRenderer::new(&self.device, &self.frame_layout, util::HDR_FORMAT, 1, *textures)
        });
        for subject in subjects {
            let id = models.library.add_unit(&subject.unit, &subject.object, &subject.model, &models.textures, palette);
            if let Some(pieces) = &subject.pieces {
                ensure!(pieces.len() == models.library.info(id).pieces.len(), "preview pose must match its model");
            }
            self.subjects.push((id, subject.pieces.clone().unwrap_or_else(|| models.library.info(id).rest_pose()), subject.ground));
        }
        self.models = Some(models);
        Ok(())
    }

    /// Draws the units in Reborn's style from here on, or in Enhanced Classic (`false`).
    pub fn set_art_style(&mut self, reborn: bool) { self.reborn = reborn; }

    /// Explicit requests only: no internal animation loop or GPU work while the page is idle.
    pub fn render(&mut self, yaw: f32, size: u32) -> Result<Vec<PreviewImage>> {
        let size = size.clamp(128, 384).div_ceil(64) * 64;
        let models = self.models.as_mut().context("preview models have not been loaded")?;
        let rotation = Mat4::from_rotation_y(if yaw.is_finite() { yaw } else { 0.0 });
        let mut images = Vec::with_capacity(self.subjects.len());
        for (i, (model, rest, ground)) in self.subjects.iter().enumerate() {
            let pieces: Vec<_> = rest.iter().map(|m| rotation * *m).collect();
            let picture = self.portrait.render_model(&self.device, &self.queue, models, &self.frame,
                &PortraitRequest { model: *model, pieces: &pieces, team: if i == 0 { 0 } else { 1 }, size, ground: *ground },
                StudioSettings { samples: 1, art_reborn: self.reborn, colour_blind: false, hd: 1.0, exposure: 1.0, frame_scale: 0.80 })
                .context("the model has no visible surfaces")?;
            images.push(PreviewImage { size, rgba: read_back(&self.device, &self.queue, &mut self.readback, &picture, [size, size])? });
        }
        Ok(images)
    }

    /// The first two units on the paint shop's turntables, as `shot` has them, `size` pixels across and high, each
    /// made of `fine` times `fine` (1 or 2).
    pub fn shop(&mut self, shot: &Shot, size: (u32, u32), fine: u32) -> Result<ShopPicture> {
        let models = self.models.as_mut().context("preview models have not been loaded")?;
        let exhibits: Vec<_> = self.subjects.iter().take(2).filter_map(|(model, pieces, ground)| {
            let corners = models.library.corners(*model).filter_map(|(piece, p)| pieces.get(piece as usize).filter(|m| **m != Mat4::ZERO).map(|m| m.transform_point3(p)));
            Some(Exhibit { model: *model, pieces, ground: *ground, set: Set::new(corners, *ground)? })
        }).collect();
        ensure!(!exhibits.is_empty(), "the model has no visible surfaces");
        let tall = exhibits.iter().map(|exhibit| exhibit.set.tall).fold(0.0, f32::max);
        if self.shop.is_none() {
            let _alone = making_pipelines();
            self.shop = Some(Shop::new(&self.device, &self.queue, &self.frame_layout));
        }
        let shop = self.shop.as_mut().expect("made above");
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("paint shop") });
        let picture = shop.draw(&self.device, &self.queue, &mut encoder, models, self.reborn, &exhibits, shot, size, fine);
        let (width, height) = (picture.width(), picture.height());
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let bytes = u64::from(row) * u64::from(height);
        if self.shop_readback.as_ref().is_none_or(|buffer| buffer.size() != bytes) {
            self.shop_readback = Some(self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("paint shop readback"), size: bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false }));
        }
        let buffer = self.shop_readback.as_ref().expect("made above");
        encoder.copy_texture_to_buffer(picture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(height) } }, picture.size());
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(5)) }).context("reading the paint shop's picture")?;
        let read = slice.get_mapped_range().context("mapping the paint shop's picture")?;
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for line in read.chunks_exact(row as usize) { rgba.extend_from_slice(&line[..width as usize * 4]); }
        drop(read);
        buffer.unmap();
        Ok(ShopPicture { size: [width as usize, height as usize], rgba, tall })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Explicit GPU smoke test: validates actual rendered skin/material changes, rotation,
    /// and stable repeated static frames, independently of launcher screenshot timing.
    #[test]
    #[ignore = "requires a GPU and the locally installed original game"]
    fn installed_skin_preview_rotates_and_changes_materials() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let mut vfs = ta_vfs::Vfs::new(); vfs.mount_game_dir(&root, "base").unwrap();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let gafs: Vec<_> = vfs.list("textures", Some("gaf"), false).iter()
            .filter_map(|p| vfs.read_opt(p).and_then(|b| Gaf::parse(&b).ok())).collect();
        let pair = |names: [&str; 2]| names.map(|name| PreviewModel {
            unit: name.into(), object: name.into(), pieces: None, ground: true,
            model: Model3do::parse(&vfs.read(&format!("objects3d/{name}.3do")).unwrap()).unwrap(),
        });
        let subjects = pair(["ARMSTUMP", "CORRAID"]);
        let mut studio = UnitStudio::new().unwrap();
        let mut previous: Option<Vec<PreviewImage>> = None;
        let mut pictures = std::collections::BTreeMap::new();
        for id in ta_skins::builtin_ids() {
            let pack = ta_skins::load(id, std::path::Path::new(".")).unwrap();
            studio.set_skin(&gafs, &palette, &pack, &subjects).unwrap();
            let images = studio.render(0.0, 320).unwrap();
            assert_eq!(images.len(), 2);
            for (index, image) in images.iter().enumerate() {
                let visible = image.rgba.chunks_exact(4).filter(|px| px[3] > 128).count();
                assert!(visible > 1000, "{id} model {index} was not rendered");
                if let Some(before) = &previous { assert_ne!(before[index].rgba, image.rgba, "{id}: skin material must change"); }
                if let Some(folder) = std::env::var_os("TA_PREVIEW_SHOTS") {
                    let folder = std::path::PathBuf::from(folder); std::fs::create_dir_all(&folder).unwrap();
                    image::save_buffer(folder.join(format!("{}-{index}.png", id.replace(':', "-"))), &image.rgba,
                        image.size, image.size, image::ColorType::Rgba8).unwrap();
                }
            }
            let still = studio.render(0.0, 320).unwrap();
            assert_eq!(images[0].rgba, still[0].rgba, "static previews must be stable");
            let turned = studio.render(0.65, 320).unwrap();
            assert_ne!(images[0].rgba, turned[0].rgba, "preview must rotate the actual model");
            pictures.insert(id, images.iter().map(|i| i.rgba.clone()).collect::<Vec<_>>());
            previous = Some(images);
        }
        // An editor's models: without a livery they are Reborn's to the pixel; given one, the
        // game's picture of it, with no models made again.
        let reborn = ta_skins::load("reborn", std::path::Path::new(".")).unwrap();
        studio.set_skin_for_editing(&gafs, &palette, &reborn, &subjects).unwrap();
        let same: Vec<_> = studio.render(0.0, 320).unwrap().into_iter().map(|i| i.rgba).collect();
        assert!(same == pictures["reborn"], "an editor's preview without a livery is Reborn's");
        for id in ["builtin:desert", "builtin:ceremonial"] {
            studio.set_livery(ta_skins::builtin_livery(id).as_ref()).unwrap();
            let painted: Vec<_> = studio.render(0.0, 320).unwrap().into_iter().map(|i| i.rgba).collect();
            assert!(painted == pictures[id], "{id} painted live is {id} as loaded");
        }
        studio.set_livery(None).unwrap();
        let back: Vec<_> = studio.render(0.0, 320).unwrap().into_iter().map(|i| i.rgba).collect();
        assert!(back == pictures["reborn"]);
        // Other units after them, on the pipelines there are: as in a studio of their own, to the pixel.
        let bots = pair(["ARMPW", "CORAK"]);
        let drawn = |studio: &mut UnitStudio| {
            studio.set_skin_for_editing(&gafs, &palette, &reborn, &bots).unwrap();
            studio.render(0.4, 320).unwrap().into_iter().map(|i| i.rgba).collect::<Vec<_>>()
        };
        let after = drawn(&mut studio);
        assert!(after != pictures["reborn"] && after == drawn(&mut UnitStudio::new().unwrap()), "units after others look as they do alone");
    }

    /// Units on the paint shop's turntables, to look at (at rest, without their scripts' poses): `TA_SHOP_OUT=<dir>`
    /// for the pictures, `TA_SHOP_SKINS=reborn,builtin:desert`, `TA_SHOP_UNITS=ARMSTUMP,CORRAID`,
    /// `TA_SHOP_SIZE=520x450`, `TA_SHOP_SHOTS="turned,turned,round,pitch,behind[,tall];..."` (radians, half turns;
    /// without the last, as tall as the units are).
    #[test]
    #[ignore = "requires a GPU and the locally installed original game"]
    fn installed_units_in_the_paint_shop() {
        let root = std::env::var_os("TA_REBORN_GAME_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:/GOG Games/Total Annihilation".into());
        let word = |name: &str, or: &str| std::env::var(name).unwrap_or_else(|_| or.into());
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_game_dir(&root, "base").unwrap();
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let gafs: Vec<_> = vfs.list("textures", Some("gaf"), false).iter().filter_map(|p| vfs.read_opt(p).and_then(|b| Gaf::parse(&b).ok())).collect();
        let units = word("TA_SHOP_UNITS", "ARMSTUMP,CORRAID");
        let subjects: Vec<_> = units.split(',').map(|name| PreviewModel { unit: name.into(), object: name.into(), pieces: None, ground: true,
            model: Model3do::parse(&vfs.read(&format!("objects3d/{name}.3do")).unwrap()).unwrap() }).collect();
        let size = word("TA_SHOP_SIZE", "520x450");
        let (w, h) = size.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).expect("a width and a height");
        let shots: Vec<Shot> = word("TA_SHOP_SHOTS", "0.65,-0.8,0,0.4,0").split(';').map(|shot| {
            let of: Vec<f32> = shot.split(',').map(|figure| figure.trim().parse().unwrap()).collect();
            Shot { turned: [of[0], of[1]], round: of[2], pitch: of[3], behind: of[4], tall: of.get(5).copied().unwrap_or(-1.0) }
        }).collect();
        let mut studio = UnitStudio::new().unwrap();
        for id in word("TA_SHOP_SKINS", "reborn").split(',') {
            studio.set_skin(&gafs, &palette, &ta_skins::load(id, std::path::Path::new(".")).unwrap(), &subjects).unwrap();
            let tall = studio.shop(&shots[0], (w, h), 2).unwrap().tall;
            println!("{id}: {tall:.2} tall");
            for (at, shot) in shots.iter().enumerate() {
                let shot = &Shot { tall: if shot.tall < 0.0 { tall } else { shot.tall }, ..*shot };
                let started = std::time::Instant::now();
                let picture = studio.shop(shot, (w, h), 2).unwrap();
                println!("{id} {at}: {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(picture.size, [w as usize, h as usize]);
                assert!(picture.rgba.chunks_exact(4).all(|px| px[3] == 255), "opaque");
                assert!(studio.shop(shot, (w, h), 2).unwrap().rgba == picture.rgba, "the same again");
                if let Some(folder) = std::env::var_os("TA_SHOP_OUT") {
                    std::fs::create_dir_all(&folder).unwrap();
                    image::save_buffer(std::path::Path::new(&folder).join(format!("{}_{at}.png", id.replace(':', "-"))), &picture.rgba, w, h, image::ColorType::Rgba8).unwrap();
                }
            }
        }
    }
}
