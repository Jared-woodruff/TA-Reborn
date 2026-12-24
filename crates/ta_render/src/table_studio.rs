//! The sand table without a battle or a window: a map's lit relief drawn headless, for the launcher,
//! whose own interface is drawn by other means. Each picture is read back for it to show.

use std::sync::Arc;

use anyhow::{Context, Result};

use crate::sand_table::{self, Gathering, Ground, Laid, SandTable, Sight};
use crate::util::Target;

pub struct TableStudio {
    device: wgpu::Device,
    queue: wgpu::Queue,
    table: SandTable,
    /// The maps on the card, the one drawn last at the end: a few, so that going back and forth
    /// between them (a page's, a dialog's, those of small pictures drawn in between) lays none again.
    laid: Vec<(Arc<Ground>, Laid)>,
    picture: Option<(Target, wgpu::Buffer)>,
}

/// How many maps stay on the card.
const LAID: usize = 3;

/// A picture of the table: premultiplied sRGB RGBA, row by row, as an egui colour image takes it.
pub struct TablePicture {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

impl TableStudio {
    /// Opens the graphics card and makes the table's pipelines: a few tenths of a second, on a worker.
    pub fn new() -> Result<TableStudio> {
        let (device, queue) = crate::preview::headless("map relief")?;
        let table = { let _alone = crate::preview::making_pipelines(); SandTable::new(&device)? };
        Ok(TableStudio { device, queue, table, laid: Vec::new(), picture: None })
    }

    /// Draws `ground` seen by `sight` (`gathering`: a battle on it), `size` pixels across and high,
    /// its water having moved for `time` seconds; and reads the picture back.
    pub fn draw(&mut self, ground: &Arc<Ground>, sight: &Sight, gathering: Option<&Gathering>, size: (u32, u32), time: f32) -> Result<TablePicture> {
        match self.laid.iter().position(|(g, _)| Arc::ptr_eq(g, ground)) {
            Some(at) => {
                let last = self.laid.remove(at);
                self.laid.push(last);
            }
            None => {
                self.laid.drain(..self.laid.len().saturating_sub(LAID - 1));
                let laid = self.table.lay(&self.device, &self.queue, ground)?;
                self.laid.push((ground.clone(), laid));
            }
        }
        let (width, height) = (size.0.max(1), size.1.max(1));
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        if self.picture.as_ref().is_none_or(|(t, _)| (t.texture.width(), t.texture.height()) != (width, height)) {
            self.picture = None;
            let target = sand_table::picture(&self.device, width, height)?;
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("map relief readback"), size: row as u64 * height as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false,
            });
            self.picture = Some((target, buffer));
        }
        let (Some((target, buffer)), Some((_, laid))) = (&self.picture, self.laid.last()) else { anyhow::bail!("nothing to draw") };
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("map relief") });
        self.table.draw(&self.device, &self.queue, &mut encoder, laid, sight, gathering, target, time, None)?;
        encoder.copy_texture_to_buffer(target.texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(height) } }, target.texture.size());
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(5)) }).context("reading the map's picture")?;
        let bytes = slice.get_mapped_range().context("mapping the map's picture")?;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for line in bytes.chunks_exact(row as usize) {
            rgba.extend_from_slice(&line[..width as usize * 4]);
        }
        drop(bytes);
        buffer.unmap();
        Ok(TablePicture { size: [width as usize, height as usize], rgba })
    }

    /// Whether `ground` is on the card already: its next picture is drawn at once.
    pub fn has(&self, ground: &Arc<Ground>) -> bool {
        self.laid.iter().any(|(laid, _)| Arc::ptr_eq(laid, ground))
    }

    /// Whether there is no graphics card, and the processor draws in its place.
    pub fn no_card(&self) -> bool {
        self.device.adapter_info().device_type == wgpu::DeviceType::Cpu
    }

    /// Takes the maps off the card (their pictures no longer wanted for a while).
    pub fn clear(&mut self) {
        self.laid.clear();
        self.picture = None;
    }
}
