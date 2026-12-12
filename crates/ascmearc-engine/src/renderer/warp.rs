//! The screen pass without bloom, for the warp ([`Post::warp`](crate::frontend::Post)): with
//! bloom off and a warp set, the scene is drawn into a texture of its own here, and bloom's
//! `composite` brings it to the screen (`screen.rs`) with no halos (one black texel) and an
//! exposure of exactly 1 (one texel of 1), so it is the scene as drawn, read where the warp
//! moves it. With bloom on, bloom's own screen pass reads the warp and nothing here is made;
//! with no warp, nothing here runs.

use super::bloom::{Pass, texture, view};
use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{EXPOSURE_FORMAT, HDR_FORMAT, Pipelines};
use crate::frontend::Warp;

/// The scene and its screen pass for one size of output.
#[derive(Debug)]
pub(super) struct Warped {
    size: [u32; 2],
    /// The scene, in [`HDR_FORMAT`].
    pub scene: wgpu::TextureView,
    composite: Pass,
}

impl Warped {
    pub(super) fn new(
        gpu: &Gpu,
        pipelines: &Pipelines,
        sampler: &wgpu::Sampler,
        size: [u32; 2],
    ) -> Self {
        let none = wgpu::TextureUsages::empty();
        let scene = view(&texture(gpu, "warp scene", size, HDR_FORMAT, none));
        // wgpu gives a new texture zeros: no halo. The exposure is cleared to 1 once.
        let halo = view(&texture(gpu, "warp no halo", [1, 1], HDR_FORMAT, none));
        let one = view(&texture(
            gpu,
            "warp exposure",
            [1, 1],
            EXPOSURE_FORMAT,
            none,
        ));
        let mut encoder =
            (gpu.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("warp exposure"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
                ..super::attachment(&one)
            })],
            ..Default::default()
        });
        gpu.queue.submit([encoder.finish()]);
        let composite = Pass::new(
            gpu,
            pipelines,
            sampler,
            "warp composite",
            [&scene, &halo, &halo, &one],
        );
        Self {
            size,
            scene,
            composite,
        }
    }

    pub(super) fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The pass's parameters for a frame: the scene read where `warp` moves it. Before
    /// [`Warped::run`].
    pub(super) fn write(&mut self, gpu: &Gpu, warp: &Warp) {
        let texel = self.size.map(|side| 1.0 / side as f32);
        let none = [0.0; 2];
        let params = bytes::composite(texel, none, 1.0, 0, none, [1.0; 2], Some(warp));
        self.composite.params.write(gpu, &params);
    }

    /// The scene, read as [`Warped::write`] said, into `screen`; `sight` is the LOS mask's group,
    /// which the pass binds (it has no halos to mask).
    pub(super) fn run(
        &self,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        screen: &wgpu::TextureView,
        sight: &wgpu::BindGroup,
    ) {
        let composite = &pipelines.composite;
        (self.composite).draw_with(encoder, composite, frame, screen, Some(sight));
    }
}
