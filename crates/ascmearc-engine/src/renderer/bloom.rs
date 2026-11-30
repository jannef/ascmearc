//! Bloom, the engine's own (`bloom.wgsl`; #2227): with [`Post::bloom`](crate::frontend::Post)
//! the scene is drawn into an HDR texture, and what it has brighter than [`BLOOM_THRESHOLD`]
//! is taken at half the size, blurred by a Gaussian of about a cell across and then down, and
//! added back on top. Nothing is tonemapped: every colour within display range stays exactly
//! as it was drawn, and only what glows gains a halo.
//!
//! It is not Bevy's bloom (a chain of ever smaller targets) and does not try to match it pixel
//! for pixel: it is one blur of one size, tied to the cell so the halo is as large on any
//! display, and kept faint ("effects stay subtle").

use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{HDR_FORMAT, Pipelines};
use super::store::Uniform;

/// Colours up to this bloom nothing: display white. Mirrored in `bloom.wgsl`.
pub const BLOOM_THRESHOLD: f32 = 1.0;

/// The blur's sigma, in cell heights: the halo is soft within a third of a cell and gone
/// within about one ([`BLOOM_REACH`] sigmas), so a glowing glyph's neighbours stay readable.
pub const BLOOM_SIGMA: f32 = 0.33;

/// How far the blur reaches, in sigmas: past this the Gaussian adds nothing one could see.
pub const BLOOM_REACH: f32 = 3.0;

/// The most texels the blur reaches either side, whatever the cell: the cost of a very large
/// cell stays bounded (the blur is then cut short of [`BLOOM_REACH`]).
pub const BLOOM_MAX_REACH: u32 = 48;

/// How much of the blurred overbright light is added back: faint.
pub const BLOOM_GAIN: f32 = 0.25;

/// The blur's sigma and reach in texels of the half-size targets, for a cell `cell_height`
/// framebuffer pixels tall.
pub fn blur_size(cell_height: f32) -> (f32, u32) {
    let sigma = (BLOOM_SIGMA * cell_height * 0.5).max(0.5);
    let reach = (BLOOM_REACH * sigma).ceil() as u32;
    (sigma, reach.clamp(1, BLOOM_MAX_REACH))
}

/// One pass: its parameters and its bind group (the scene and the half-size target it reads).
#[derive(Debug)]
struct Pass {
    params: Uniform,
    group: wgpu::BindGroup,
}

/// The textures bloom draws through, for one size of output, and its four passes.
#[derive(Debug)]
pub(super) struct Bloom {
    size: [u32; 2],
    half: [u32; 2],
    /// The scene, in [`HDR_FORMAT`].
    pub scene: wgpu::TextureView,
    /// The two half-size targets: the overbright part and the blur go from one to the other.
    halves: [wgpu::TextureView; 2],
    bright: Pass,
    across: Pass,
    down: Pass,
    composite: Pass,
}

impl Bloom {
    /// The targets for an output of `size` pixels.
    pub(super) fn new(
        gpu: &Gpu,
        pipelines: &Pipelines,
        sampler: &wgpu::Sampler,
        size: [u32; 2],
    ) -> Self {
        let target = |label: &str, [width, height]: [u32; 2]| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let half = size.map(|side| side.div_ceil(2).max(1));
        let scene = target("bloom scene", size);
        let halves = [target("bloom half a", half), target("bloom half b", half)];
        // Each pass reads the half-size target it does not draw into.
        let pass = |label: &str, read: &wgpu::TextureView| {
            let params = Uniform::new(
                &gpu.device,
                label,
                &bytes::bloom([0.0; 2], [0.0; 2], 1.0, 0, 0.0),
            );
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &pipelines.bloom_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: params.binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&scene),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(read),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            });
            Pass { params, group }
        };
        Self {
            size,
            half,
            bright: pass("bloom bright", &halves[1]),
            across: pass("bloom across", &halves[0]),
            down: pass("bloom down", &halves[1]),
            composite: pass("bloom composite", &halves[0]),
            scene,
            halves,
        }
    }

    pub(super) fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The passes after the scene was drawn into [`Bloom::scene`]: the result goes to `output`.
    pub(super) fn run(
        &self,
        gpu: &Gpu,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        output: &wgpu::TextureView,
        cell_height: f32,
    ) {
        let (sigma, reach) = blur_size(cell_height);
        let texel = |size: [u32; 2]| size.map(|side| 1.0 / side as f32);
        let [u, v] = texel(self.half);
        let write = |pass: &Pass, texel, step, gain| {
            let params = bytes::bloom(texel, step, sigma, reach, gain);
            pass.params.write(gpu, &params);
        };
        write(&self.bright, [u, v], [0.0; 2], 0.0);
        write(&self.across, [u, v], [u, 0.0], 0.0);
        write(&self.down, [u, v], [0.0, v], 0.0);
        write(&self.composite, texel(self.size), [0.0; 2], BLOOM_GAIN);
        for (pass, pipeline, target) in [
            (&self.bright, &pipelines.bright, &self.halves[0]),
            (&self.across, &pipelines.blur, &self.halves[1]),
            (&self.down, &pipelines.blur, &self.halves[0]),
            (&self.composite, &pipelines.composite, output),
        ] {
            let mut draw = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom"),
                color_attachments: &[Some(super::attachment(target))],
                ..Default::default()
            });
            draw.set_pipeline(pipeline);
            draw.set_bind_group(0, frame, &[]);
            draw.set_bind_group(1, &pass.group, &[]);
            draw.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blur_is_about_a_cell_and_bounded() {
        // A cell 20 pixels tall: 10 half-size texels.
        let (sigma, reach) = blur_size(20.0);
        assert!((sigma - 3.3).abs() < 1e-5);
        assert_eq!(reach, 10);
        // Before anything is laid out the cell has no size: still a blur that can be drawn.
        assert_eq!(blur_size(0.0), (0.5, 2));
        assert_eq!(blur_size(4000.0).1, BLOOM_MAX_REACH);
    }
}
