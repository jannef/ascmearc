//! Bloom, the engine's own (`bloom.wgsl`): with [`Post::bloom`](ascmearc_engine::Post) the scene is
//! drawn into an HDR texture, and what it has brighter than [`BLOOM_THRESHOLD`] is taken at half
//! the size, blurred twice, and added back on top: a tight halo close about the glow
//! ([`BLOOM_SIGMA`], [`BLOOM_GAIN`]) at half the size, and a wide, fainter one
//! ([`BLOOM_WIDE_SIGMA`], [`BLOOM_WIDE_GAIN`]) at a quarter. Each blur is a Gaussian across and
//! then down, its taps taken in linear-filtered pairs. Nothing is tonemapped: every colour within
//! display range stays exactly as it was drawn, and only what glows gains a halo.
//!
//! The halos are added in the **screen pass** (`composite`), one fixed pass from the scene to the
//! screen: the scene times the exposure ([`exposure`](super::exposure)), then the halos, all of it
//! read where the warp ([`Post::warp`](ascmearc_engine::Post)) moves it. The halos show only over
//! the map's cells in sight and off the map: the LOS mask (`sight.wgsl`), applied there, after
//! everything that blurs, so no halo reaches a cell the player does not see. Each term is neutral
//! when nothing glows (an exposure of exactly 1, halos of 0), so such a frame is the same picture
//! as without bloom. The UI is not in the scene: it is drawn over the screen, in the same format
//! the scene was, so neither term touches it, and the screen then goes to the output (`screen.rs`,
//! whose texture it is).
//!
//! Two halos and not one: a thin, very bright line (a lightning bolt) lights the wide one only a
//! little, its light spread thin over a broad blur, so it keeps a crisp core with a close, faint
//! glow; a broad glow (a fireball) fills the wide one and gets a soft surround. One Gaussian wide
//! enough for the fireball washed a band of grey about the bolt.
//!
//! Cheap: the wide halo is smooth, so a quarter of the size loses nothing one could see, and blurs
//! a quarter of the texels with half the reach; paired taps halve every blur's samples. A cell of
//! up to [`BLOOM_FULL_REACH_CELL`] pixels keeps both blurs' whole [`BLOOM_REACH`].
//!
//! It is not the usual chain of ever smaller targets, though two halos of two sizes are a short sum
//! of the kind that chain makes. Both are tied to the cell, so the halo is as large on any display,
//! and kept faint ("effects stay subtle").

use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{EXPOSURE_FORMAT, HDR_FORMAT, Pipelines};
use super::store::Uniform;
use ascmearc_engine::Warp;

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

/// The tallest cell, in framebuffer pixels, whose wide halo still reaches its whole
/// [`BLOOM_REACH`] within [`BLOOM_MAX_REACH`] (the tight one's reaches far past it).
pub const BLOOM_FULL_REACH_CELL: f32 = 80.0;

/// The tight halo's targets are half the output's size.
pub const TIGHT_SCALE: f32 = 0.5;

/// The wide halo's are a quarter.
pub const WIDE_SCALE: f32 = 0.25;

/// A blur's sigma and reach in texels of targets `scale` of the output's size, for a sigma of
/// `sigma` cell heights and a cell `cell_height` framebuffer pixels tall.
pub fn blur_size(sigma: f32, cell_height: f32, scale: f32) -> (f32, u32) {
    let sigma = (sigma * cell_height * scale).max(0.5);
    let reach = (BLOOM_REACH * sigma).ceil() as u32;
    (sigma, reach.clamp(1, BLOOM_MAX_REACH))
}

/// One pass: its parameters and its bind group (the scene and the smaller targets it reads).
#[derive(Debug)]
pub(super) struct Pass {
    pub params: Uniform,
    group: wgpu::BindGroup,
}

/// A compute step of `bloom.wgsl` into a smaller target: what a pass has, and the target.
#[derive(Debug)]
pub(super) struct Step {
    pub pass: Pass,
    target: wgpu::BindGroup,
    /// Its workgroups, of eight by eight texels.
    groups: [u32; 2],
}

/// A texture bloom draws into and reads, in `format`.
pub(super) fn texture(
    gpu: &Gpu,
    label: &str,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub(super) fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// The textures bloom draws through, for one size of output, and its passes: the halos', the
/// exposure's ([`exposure`](super::exposure)), and the screen pass, into the screen
/// ([`Screen`](super::screen::Screen)).
#[derive(Debug)]
pub(super) struct Bloom {
    size: [u32; 2],
    half: [u32; 2],
    quarter: [u32; 2],
    /// The scene, in [`HDR_FORMAT`].
    pub scene: wgpu::TextureView,
    bright: Step,
    /// The tight halo's blur across and down; the overbright part brought to a quarter (a blur
    /// of no reach); the wide halo's blur across and down.
    blurs: [Step; 5],
    /// The quarter-size overbright part averaged down, a sixteenth a pass, until it is at most
    /// [`REDUCED`] a side: each target's size and its step.
    reduces: Vec<([u32; 2], Step)>,
    /// The exposure, one texel each: the last frame's, and this frame's, which `adapt` draws
    /// and the screen pass reads, copied over the last after it.
    exposure: [wgpu::Texture; 2],
    /// This frame's, as the adapt pass's target.
    next: wgpu::TextureView,
    adapt: Pass,
    composite: Pass,
}

/// The exposure's measure is averaged down until it is at most this many texels a side, then
/// read whole by `adapt`.
pub const REDUCED: u32 = 16;

/// The sizes the exposure's measure is averaged down through, from the quarter size `quarter`:
/// none when it is small already.
pub fn reduced_sizes(quarter: [u32; 2]) -> Vec<[u32; 2]> {
    let mut sizes = Vec::new();
    let mut at = quarter;
    while at.iter().any(|&side| side > REDUCED) {
        at = at.map(|side| side.div_ceil(4));
        sizes.push(at);
    }
    sizes
}

impl Bloom {
    /// The targets for an output of `size` pixels.
    pub(super) fn new(
        gpu: &Gpu,
        pipelines: &Pipelines,
        sampler: &wgpu::Sampler,
        size: [u32; 2],
    ) -> Self {
        let none = wgpu::TextureUsages::empty();
        let target = |label: &str, size| view(&texture(gpu, label, size, HDR_FORMAT, none));
        let written = |label: &str, size| {
            let storage = wgpu::TextureUsages::STORAGE_BINDING;
            view(&texture(gpu, label, size, HDR_FORMAT, storage))
        };
        let half = size.map(|side| side.div_ceil(2).max(1));
        let quarter = half.map(|side| side.div_ceil(2).max(1));
        let scene = target("bloom scene", size);
        // The overbright part, the blur across, and the halo, at each size.
        let bright = &written("bloom bright", half);
        let across = &written("bloom tight across", half);
        let tight = &written("bloom tight", half);
        let small = &written("bloom bright quarter", quarter);
        let wide_across = &written("bloom wide across", quarter);
        let wide = &written("bloom wide", quarter);
        let copied = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let exposure = ["exposure last", "exposure"]
            .map(|label| texture(gpu, label, [1, 1], EXPOSURE_FORMAT, copied));
        let [last, next] = exposure.each_ref().map(view);
        // Each pass reads a smaller target it does not draw into (`read`), the composite the
        // wide halo besides (`wide`; the other passes have `read` there again), and the adapt
        // pass and the composite an exposure (`exposure`; the others have the last one).
        let pass = |label: &str,
                    scene: &wgpu::TextureView,
                    read: &wgpu::TextureView,
                    wide: &wgpu::TextureView,
                    exposure: &wgpu::TextureView| {
            Pass::new(
                gpu,
                pipelines,
                sampler,
                label,
                [scene, read, wide, exposure],
            )
        };
        let step = |label: &str, read: &wgpu::TextureView, target: &wgpu::TextureView| {
            let pass = pass(label, &scene, read, read, &last);
            Step::new(gpu, pipelines, pass, target)
        };
        let mut measure = small.clone();
        let mut reduces = Vec::new();
        for at in reduced_sizes(quarter) {
            let target = written("exposure reduced", at);
            reduces.push((at, step("exposure reduce", &measure, &target)));
            measure = target;
        }
        Self {
            size,
            half,
            quarter,
            // The bright step reads only the scene.
            bright: step("bloom bright", across, bright),
            blurs: [
                step("bloom tight across", bright, across),
                step("bloom tight down", across, tight),
                step("bloom quarter", bright, small),
                step("bloom wide across", small, wide_across),
                step("bloom wide down", wide_across, wide),
            ],
            adapt: pass("exposure adapt", &scene, &measure, &measure, &last),
            composite: pass("bloom composite", &scene, tight, wide, &next),
            next,
            reduces,
            exposure,
            scene,
        }
    }

    pub(super) fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The exposure after this frame's step, once [`Bloom::run`] has drawn it.
    pub(super) fn exposure(&self) -> &wgpu::Texture {
        &self.exposure[1]
    }

    /// The passes' parameters for a frame: the map's cells `cell_height` pixels tall, the
    /// screen read where `warp` moves it, and the exposure's step at `rates`
    /// ([`exposure::rates`](super::exposure::rates)). Before [`Bloom::run`].
    pub(super) fn write(
        &mut self,
        gpu: &Gpu,
        cell_height: f32,
        rates: [f32; 2],
        warp: Option<&Warp>,
    ) {
        let texel = |size: [u32; 2]| size.map(|side| 1.0 / side as f32);
        let [u, v] = texel(self.half);
        let [s, t] = texel(self.quarter);
        let write = |pass: &mut Pass, texel, step, (sigma, reach), gain| {
            let params = bytes::bloom(texel, step, sigma, reach, gain, rates);
            pass.params.write(gpu, &params);
        };
        let tight = blur_size(BLOOM_SIGMA, cell_height, TIGHT_SCALE);
        let wide = blur_size(BLOOM_WIDE_SIGMA, cell_height, WIDE_SCALE);
        let none = [0.0; 2];
        write(&mut self.bright.pass, [u, v], none, tight, none);
        write(&mut self.blurs[0].pass, [u, v], [u, 0.0], tight, none);
        write(&mut self.blurs[1].pass, [u, v], [0.0, v], tight, none);
        write(&mut self.blurs[2].pass, [s, t], none, (1.0, 0), none);
        write(&mut self.blurs[3].pass, [s, t], [s, 0.0], wide, none);
        write(&mut self.blurs[4].pass, [s, t], [0.0, t], wide, none);
        let mut source = self.quarter;
        for (size, step) in &mut self.reduces {
            write(&mut step.pass, texel(*size), texel(source), tight, none);
            source = *size;
        }
        write(&mut self.adapt, [1.0; 2], none, tight, none);
        let gain = [BLOOM_GAIN, BLOOM_WIDE_GAIN];
        let (sigma, reach) = tight;
        let params = bytes::composite(texel(self.size), none, sigma, reach, gain, rates, warp);
        self.composite.params.write(gpu, &params);
    }

    /// The passes after the scene was drawn into [`Bloom::scene`], at the parameters
    /// [`Bloom::write`] gave them, the halos kept to the map's cells in sight by `sight` (the
    /// LOS mask's group): the result goes to `screen`.
    pub(super) fn run(
        &self,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        screen: &wgpu::TextureView,
        sight: &wgpu::BindGroup,
    ) {
        {
            let mut halos = Step::begin(encoder, frame);
            self.bright.run(&mut halos, &pipelines.bright);
            for blur in &self.blurs {
                blur.run(&mut halos, &pipelines.blur);
            }
            for (_, reduce) in &self.reduces {
                reduce.run(&mut halos, &pipelines.reduce);
            }
        }
        (self.adapt).draw(encoder, &pipelines.adapt, frame, &self.next);
        let composite = &pipelines.composite;
        (self.composite).draw_with(encoder, composite, frame, screen, Some(sight));
        // This frame's exposure is the next one's last.
        let [last, next] = &self.exposure;
        encoder.copy_texture_to_texture(next.as_image_copy(), last.as_image_copy(), next.size());
    }
}

impl Step {
    /// `pass`'s inputs into `target` (a [`texture`] in [`HDR_FORMAT`] with storage).
    pub(super) fn new(
        gpu: &Gpu,
        pipelines: &Pipelines,
        pass: Pass,
        target: &wgpu::TextureView,
    ) -> Self {
        let size = target.texture().size();
        let out = [wgpu::BindingResource::TextureView(target)];
        Self {
            pass,
            target: super::group(&gpu.device, &pipelines.halo_layout, &out),
            groups: [size.width, size.height].map(|side| side.div_ceil(8)),
        }
    }

    /// The pass a frame's steps run in, one after another.
    pub(super) fn begin<'a>(
        encoder: &'a mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
    ) -> wgpu::ComputePass<'a> {
        let mut steps = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("halos"),
            timestamp_writes: None,
        });
        steps.set_bind_group(0, frame, &[]);
        steps
    }

    pub(super) fn run(&self, steps: &mut wgpu::ComputePass<'_>, pipeline: &wgpu::ComputePipeline) {
        steps.set_pipeline(pipeline);
        steps.set_bind_group(1, &self.pass.group, &[]);
        steps.set_bind_group(2, &self.target, &[]);
        steps.dispatch_workgroups(self.groups[0], self.groups[1], 1);
    }
}

impl Pass {
    /// A pass of `bloom.wgsl` that reads `views` at the bindings 1, 2, 4, and 5 (the scene, the
    /// target it reads, the wide halo, the exposure), none of them its target.
    pub(super) fn new(
        gpu: &Gpu,
        pipelines: &Pipelines,
        sampler: &wgpu::Sampler,
        label: &str,
        views: [&wgpu::TextureView; 4],
    ) -> Self {
        let params = Uniform::new(
            &gpu.device,
            label,
            &bytes::bloom([0.0; 2], [0.0; 2], 1.0, 0, [0.0; 2], [1.0; 2]),
        );
        let [scene, read, wide, exposure] = views.map(wgpu::BindingResource::TextureView);
        let group = super::group(
            &gpu.device,
            &pipelines.bloom_layout,
            &[
                params.binding(),
                scene,
                read,
                wgpu::BindingResource::Sampler(sampler),
                wide,
                exposure,
            ],
        );
        Pass { params, group }
    }

    /// One triangle over `target`.
    pub(super) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        frame: &wgpu::BindGroup,
        target: &wgpu::TextureView,
    ) {
        self.draw_with(encoder, pipeline, frame, target, None);
    }

    /// One triangle over `target`, with the screen pass's LOS mask (`sight`, group 2) when the
    /// pipeline reads one.
    pub(super) fn draw_with(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        frame: &wgpu::BindGroup,
        target: &wgpu::TextureView,
        sight: Option<&wgpu::BindGroup>,
    ) {
        let mut draw = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bloom"),
            color_attachments: &[Some(super::attachment(target))],
            ..Default::default()
        });
        draw.set_pipeline(pipeline);
        draw.set_bind_group(0, frame, &[]);
        draw.set_bind_group(1, &self.group, &[]);
        if let Some(sight) = sight {
            draw.set_bind_group(2, sight, &[]);
        }
        draw.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blurs_are_tied_to_the_cell_and_bounded() {
        // A cell 20 pixels tall: 10 half-size texels, 5 quarter-size ones.
        let (sigma, reach) = blur_size(BLOOM_SIGMA, 20.0, TIGHT_SCALE);
        assert!((sigma - 1.4).abs() < 1e-5);
        assert_eq!(reach, 5);
        let (sigma, reach) = blur_size(BLOOM_WIDE_SIGMA, 20.0, WIDE_SCALE);
        assert!((sigma - 4.0).abs() < 1e-5);
        assert_eq!(reach, 12);
        // Before anything is laid out the cell has no size: still a blur that can be drawn.
        assert_eq!(blur_size(BLOOM_SIGMA, 0.0, TIGHT_SCALE), (0.5, 2));
        let wide = blur_size(BLOOM_WIDE_SIGMA, 4000.0, WIDE_SCALE);
        assert_eq!(wide.1, BLOOM_MAX_REACH);
    }

    /// Up to a cell of [`BLOOM_FULL_REACH_CELL`] pixels both blurs reach their whole
    /// [`BLOOM_REACH`]: the halo is not cut short into a faint edge.
    #[test]
    fn the_blurs_reach_their_whole_gaussian_at_tall_cells() {
        for (sigma, scale) in [(BLOOM_SIGMA, TIGHT_SCALE), (BLOOM_WIDE_SIGMA, WIDE_SCALE)] {
            let (texels, reach) = blur_size(sigma, BLOOM_FULL_REACH_CELL, scale);
            assert!(
                reach as f32 >= BLOOM_REACH * texels - 1e-3,
                "{sigma}: {reach}"
            );
        }
    }

    /// The tight halo is the tighter, and the two together stay faint: one strong, wide halo
    /// is rough on the lightning bolt.
    #[test]
    fn the_tight_halo_is_tighter_and_both_are_faint() {
        const { assert!(BLOOM_SIGMA < BLOOM_WIDE_SIGMA) };
        const { assert!(BLOOM_GAIN + BLOOM_WIDE_GAIN < 0.25) };
    }

    /// The exposure's measure is averaged down a sixteenth a pass until `adapt` can read it
    /// whole; a small one is read as it is.
    #[test]
    fn the_exposure_is_measured_down_to_a_few_texels() {
        // 2560x1440: a quarter is 640x360.
        let sizes = reduced_sizes([640, 360]);
        assert_eq!(sizes, [[160, 90], [40, 23], [10, 6]]);
        assert!(reduced_sizes([16, 3]).is_empty());
        assert_eq!(reduced_sizes([17, 1]), [[5, 1]]);
    }
}
