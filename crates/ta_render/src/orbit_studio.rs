//! The world from orbit ([`crate::orbit`]) without the game or a window: drawn headless, for the launcher
//! (as `table_studio` draws its maps). Each picture is read back for it to show.

use std::time::Duration;

use anyhow::{Context, Result};

use crate::orbit::{Orbit, Pictures, View};
use crate::table_studio::TablePicture;

pub struct OrbitStudio {
    device: wgpu::Device,
    queue: wgpu::Queue,
    orbit: Orbit,
    pictures: Option<(Pictures, wgpu::Buffer)>,
}

impl OrbitStudio {
    /// Opens the graphics card and makes the world's pipelines: a few tenths of a second, on a worker.
    pub fn new() -> Result<OrbitStudio> {
        let (device, queue) = crate::preview::headless("world from orbit")?;
        let orbit = { let _alone = crate::preview::making_pipelines(); Orbit::new(&device, &queue)? };
        Ok(OrbitStudio { device, queue, orbit, pictures: None })
    }

    /// Whether there is no graphics card, and the processor draws in its place.
    pub fn no_card(&self) -> bool {
        self.device.adapter_info().device_type == wgpu::DeviceType::Cpu
    }

    /// Draws `view`, `size` pixels across and high, and reads the picture back.
    pub fn draw(&mut self, view: &View, size: (u32, u32)) -> Result<TablePicture> {
        let (width, height) = (size.0.max(1), size.1.max(1));
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        if self.pictures.as_ref().is_none_or(|(pictures, _)| pictures.size() != (width, height)) {
            self.pictures = None;
            let pictures = self.orbit.pictures(&self.device, width, height)?;
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("world from orbit readback"), size: row as u64 * height as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false,
            });
            self.pictures = Some((pictures, buffer));
        }
        let Some((pictures, buffer)) = &self.pictures else { anyhow::bail!("nothing to draw into") };
        let world = &pictures.world.texture;
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("world from orbit") });
        self.orbit.draw(&self.queue, &mut encoder, view, pictures, None);
        encoder.copy_texture_to_buffer(world.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(height) } }, world.size());
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(5)) }).context("reading the world's picture")?;
        let bytes = slice.get_mapped_range().context("mapping the world's picture")?;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for line in bytes.chunks_exact(row as usize) {
            rgba.extend_from_slice(&line[..width as usize * 4]);
        }
        drop(bytes);
        buffer.unmap();
        Ok(TablePicture { size: [width as usize, height as usize], rgba })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orbit::Shot;

    /// The launcher's pictures are the game's: opaque, the size asked for, the sun over the limb as it comes
    /// up; and how long it takes to open and to draw one.
    #[test]
    #[ignore = "requires a GPU"]
    fn the_world_is_drawn_without_a_window() {
        let started = std::time::Instant::now();
        let mut studio = OrbitStudio::new().unwrap();
        println!("opened in {:.0} ms", started.elapsed().as_secs_f64() * 1e3);
        let size = (1321, 795);
        let mut light = Vec::new();
        for come in [0.6, 1.0] {
            let view = View::sunrise(&Shot { come, time: 10.0, aspect: size.0 as f32 / size.1 as f32, ..Default::default() });
            let picture = studio.draw(&view, size).unwrap();
            assert_eq!((picture.size, picture.rgba.len()), ([1321, 795], 1321 * 795 * 4));
            assert!(picture.rgba.chunks_exact(4).all(|p| p[3] == 255));
            light.push(picture.rgba.chunks_exact(4).filter(|p| p[..3].iter().all(|&c| c > 240)).count());
            let started = std::time::Instant::now();
            for _ in 0..20 { studio.draw(&view, size).unwrap(); }
            println!("{come} come: {:.1} ms a picture, read back", started.elapsed().as_secs_f64() * 1e3 / 20.0);
        }
        assert!(light[1] > light[0] + 500, "the sun is up: {light:?}");
    }
}
