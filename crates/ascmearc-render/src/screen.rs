//! The screen: a texture of the output's size in [`HDR_FORMAT`] that a frame is put together in
//! when something reads it back (a frost, a picture kept), and the `present` pass that copies it
//! to the output, under the UI. Bloom's screen pass draws into it, or with bloom off the scene's
//! pass resolves into it; the frosts are drawn over it. A frame with neither does without it.

use super::bloom::{Pass, texture, view};
use super::gpu::Gpu;
use super::pipelines::{HDR_FORMAT, Pipelines};

/// The screen for one size of output.
#[derive(Debug)]
pub(super) struct Screen {
    size: [u32; 2],
    /// The screen, in [`HDR_FORMAT`].
    pub view: wgpu::TextureView,
    /// The screen into the output.
    pub present: Pass,
}

impl Screen {
    pub(super) fn new(
        gpu: &Gpu,
        pipelines: &Pipelines,
        sampler: &wgpu::Sampler,
        size: [u32; 2],
    ) -> Self {
        // A frame may keep a picture of it (`picture.rs`).
        let copied = wgpu::TextureUsages::COPY_SRC;
        let view = view(&texture(gpu, "screen", size, HDR_FORMAT, copied));
        // `present` reads the screen alone, and its target is the output.
        let present = Pass::new(gpu, pipelines, sampler, "present", [&view; 4]);
        Self {
            size,
            view,
            present,
        }
    }

    pub(super) fn size(&self) -> [u32; 2] {
        self.size
    }
}
