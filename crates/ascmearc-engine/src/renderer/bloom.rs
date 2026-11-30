//! Bloom, the engine's own (`bloom.wgsl`; #2227): with [`Post::bloom`](crate::frontend::Post)
//! the scene is drawn into an HDR texture, and what it has brighter than [`BLOOM_THRESHOLD`]
//! is taken at half the size, blurred twice, and added back on top: a tight halo close about
//! the glow ([`BLOOM_SIGMA`], [`BLOOM_GAIN`]) and a wide, fainter one ([`BLOOM_WIDE_SIGMA`],
//! [`BLOOM_WIDE_GAIN`]). Each blur is a Gaussian across and then down. Nothing is tonemapped:
//! every colour within display range stays exactly as it was drawn, and only what glows gains
//! a halo.
//!
//! Two halos and not one (#2255): a thin, very bright line (a lightning bolt) lights the wide
//! one only a little, its light spread thin over a broad blur, so it keeps a crisp core with a
//! close, faint glow; a broad glow (a fireball) fills the wide one and gets a soft surround.
//! One Gaussian wide enough for the fireball washed a band of grey about the bolt.
//!
//! It is not Bevy's bloom (a chain of ever smaller targets) and does not try to match it pixel
//! for pixel, though two halos of two sizes are a short sum of the kind that chain makes. Both
//! are tied to the cell, so the halo is as large on any display, and kept faint ("effects stay
//! subtle").

use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{HDR_FORMAT, Pipelines};
use super::store::Uniform;

/// Colours up to this bloom nothing: display white. Mirrored in `bloom.wgsl`.
pub const BLOOM_THRESHOLD: f32 = 1.0;

/// The tight halo's sigma, in cell heights: a few pixels at any usual cell, so a glowing
/// glyph's own shape stays sharp and its neighbours readable.
pub const BLOOM_SIGMA: f32 = 0.14;

/// How much of the tight halo is added: faint.
pub const BLOOM_GAIN: f32 = 0.06;

/// The wide halo's sigma, in cell heights: a soft surround reaching two or three cells.
pub const BLOOM_WIDE_SIGMA: f32 = 0.8;

/// How much of the wide halo is added: faint, and seen only about broad glows.
pub const BLOOM_WIDE_GAIN: f32 = 0.08;

/// How far a blur reaches, in sigmas: past this the Gaussian adds nothing one could see.
pub const BLOOM_REACH: f32 = 3.0;

/// The most texels a blur reaches either side, whatever the cell: the cost of a very large
/// cell stays bounded (the blur is then cut short of [`BLOOM_REACH`]).
pub const BLOOM_MAX_REACH: u32 = 48;

/// A blur's sigma and reach in texels of the half-size targets, for a sigma of `sigma` cell
/// heights and a cell `cell_height` framebuffer pixels tall.
pub fn blur_size(sigma: f32, cell_height: f32) -> (f32, u32) {
    let sigma = (sigma * cell_height * 0.5).max(0.5);
    let reach = (BLOOM_REACH * sigma).ceil() as u32;
    (sigma, reach.clamp(1, BLOOM_MAX_REACH))
}

/// One pass: its parameters and its bind group (the scene and the half-size targets it reads).
#[derive(Debug)]
struct Pass {
    params: Uniform,
    group: wgpu::BindGroup,
}

/// The textures bloom draws through, for one size of output, and its six passes.
#[derive(Debug)]
pub(super) struct Bloom {
    size: [u32; 2],
    half: [u32; 2],
    /// The scene, in [`HDR_FORMAT`].
    pub scene: wgpu::TextureView,
    /// The four half-size targets: the overbright part, a blur across (each halo's in turn),
    /// the tight halo, and the wide one.
    halves: [wgpu::TextureView; 4],
    bright: Pass,
    /// The tight halo's blur across and down, then the wide one's.
    blurs: [Pass; 4],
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
        let halves = [
            target("bloom bright", half),
            target("bloom across", half),
            target("bloom tight", half),
            target("bloom wide", half),
        ];
        // Each pass reads a half-size target it does not draw into (`read`), and the composite
        // the wide halo besides (`wide`; the other passes have `read` there again).
        let pass = |label: &str, read: &wgpu::TextureView, wide: &wgpu::TextureView| {
            let params = Uniform::new(
                &gpu.device,
                label,
                &bytes::bloom([0.0; 2], [0.0; 2], 1.0, 0, [0.0; 2]),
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
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(wide),
                    },
                ],
            });
            Pass { params, group }
        };
        let [bright, across, tight, wide] = &halves;
        Self {
            size,
            half,
            // The bright pass reads only the scene.
            bright: pass("bloom bright", across, across),
            blurs: [
                pass("bloom tight across", bright, bright),
                pass("bloom tight down", across, across),
                pass("bloom wide across", bright, bright),
                pass("bloom wide down", across, across),
            ],
            composite: pass("bloom composite", tight, wide),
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
        let texel = |size: [u32; 2]| size.map(|side| 1.0 / side as f32);
        let [u, v] = texel(self.half);
        let write = |pass: &Pass, texel, step, (sigma, reach), gain| {
            let params = bytes::bloom(texel, step, sigma, reach, gain);
            pass.params.write(gpu, &params);
        };
        let tight = blur_size(BLOOM_SIGMA, cell_height);
        let wide = blur_size(BLOOM_WIDE_SIGMA, cell_height);
        let none = [0.0; 2];
        write(&self.bright, [u, v], none, tight, none);
        write(&self.blurs[0], [u, v], [u, 0.0], tight, none);
        write(&self.blurs[1], [u, v], [0.0, v], tight, none);
        write(&self.blurs[2], [u, v], [u, 0.0], wide, none);
        write(&self.blurs[3], [u, v], [0.0, v], wide, none);
        let gain = [BLOOM_GAIN, BLOOM_WIDE_GAIN];
        write(&self.composite, texel(self.size), none, tight, gain);
        let [bright, across, tight, wide] = &self.halves;
        for (pass, pipeline, target) in [
            (&self.bright, &pipelines.bright, bright),
            (&self.blurs[0], &pipelines.blur, across),
            (&self.blurs[1], &pipelines.blur, tight),
            (&self.blurs[2], &pipelines.blur, across),
            (&self.blurs[3], &pipelines.blur, wide),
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
    fn the_blurs_are_tied_to_the_cell_and_bounded() {
        // A cell 20 pixels tall: 10 half-size texels.
        let (sigma, reach) = blur_size(BLOOM_SIGMA, 20.0);
        assert!((sigma - 1.4).abs() < 1e-5);
        assert_eq!(reach, 5);
        let (sigma, reach) = blur_size(BLOOM_WIDE_SIGMA, 20.0);
        assert!((sigma - 8.0).abs() < 1e-5);
        assert_eq!(reach, 24);
        // Before anything is laid out the cell has no size: still a blur that can be drawn.
        assert_eq!(blur_size(BLOOM_SIGMA, 0.0), (0.5, 2));
        assert_eq!(blur_size(BLOOM_WIDE_SIGMA, 4000.0).1, BLOOM_MAX_REACH);
    }

    /// The tight halo is the tighter, and the two together stay faint (#2255: the owner found
    /// one strong, wide halo rough on the lightning bolt).
    #[test]
    fn the_tight_halo_is_tighter_and_both_are_faint() {
        const { assert!(BLOOM_SIGMA < BLOOM_WIDE_SIGMA) };
        const { assert!(BLOOM_GAIN + BLOOM_WIDE_GAIN < 0.25) };
    }
}
