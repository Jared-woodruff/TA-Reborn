//! What a film needs beside its battles (the room of 1997, the world from orbit) made away from the frames: the
//! graphics driver takes a second or more over their pipelines the first time it meets them, and the picture would stand
//! still for it. A [`Workshop`] makes them on any thread; the renderer it is of puts them up
//! ([`Renderer::put_up_room`](crate::Renderer::put_up_room), [`Renderer::put_up_space`](crate::Renderer::put_up_space)).

use crate::gpu::Gpu;
use crate::{room, space};

#[derive(Clone)]
pub struct Workshop {
    device: wgpu::Device,
    queue: wgpu::Queue,
    samples: u32,
}

/// The room, made.
pub struct MadeRoom(pub(crate) room::RoomRenderer);

/// A space scene, made.
pub struct MadeSpace(pub(crate) space::SpaceRenderer);

impl Workshop {
    pub(crate) fn new(gpu: &Gpu, samples: u32) -> Workshop {
        Workshop { device: gpu.device.clone(), queue: gpu.queue.clone(), samples }
    }

    pub fn room(&self, scene: &room::RoomScene) -> MadeRoom {
        MadeRoom(room::RoomRenderer::new(&self.device, &self.queue, scene, self.samples))
    }

    pub fn space(&self, scene: &space::SpaceScene) -> anyhow::Result<MadeSpace> {
        Ok(MadeSpace(space::SpaceRenderer::new(&self.device, &self.queue, scene, self.samples)?))
    }
}
