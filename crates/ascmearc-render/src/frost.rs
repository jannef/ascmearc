//! Frosted glass ([`Post::frosts`](ascmearc_engine::Post)): a rectangle of the screen shows what is
//! under it blurred, with a tint over the blur, and the UI console is drawn over it crisp. A menu
//! panel over the title scene is the use.
//!
//! For each frost, over the [`Screen`] as it stands (the scene, the
//! tints, and the frosts before it; no UI): the screen taken to half its size, each texel the
//! mean of four (bloom's `blur` with no reach), blurred across and then down with bloom's
//! `blur` at the frost's sigma ([`blur_size`], at the tight halo's scale), and laid over the
//! screen inside the clip with the tint (`frost.wgsl`). There is no blur of its own and no
//! scissor: the whole half-size screen is blurred, cheap for a menu, and the shader leaves
//! what is outside the clip untouched, so a clip partly or wholly off the screen is no error.
//! The blur's taps reach past the clip, so the scene beyond the edge bleeds into it, as through
//! frosted glass.

use super::bloom::{Pass, Step, TIGHT_SCALE, blur_size, texture, view};
use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{HDR_FORMAT, Pipelines};
use super::screen::Screen;
use super::store::Uniform;
use ascmearc_engine::Frost;

/// The two half-size targets the frosts are blurred through, for one screen, and the passes of
/// each frost a frame has had at most: a uniform can't be rewritten between two draws of one
/// submission, so each frost has its own.
#[derive(Debug)]
pub(super) struct Frosts {
    /// The screen they are drawn over and read: made anew with it.
    screen: wgpu::TextureView,
    size: [u32; 2],
    half: [u32; 2],
    /// The screen taken down, and blurred down again; the blur across.
    targets: [wgpu::TextureView; 2],
    passes: Vec<FrostPasses>,
}

/// One frost's: the screen taken down, the blur across, the blur down, and the frost laid
/// over the screen.
#[derive(Debug)]
struct FrostPasses {
    blurs: [Step; 3],
    params: Uniform,
    group: wgpu::BindGroup,
}

impl Frosts {
    /// The targets for `screen`; the passes are made as frosts come.
    pub(super) fn new(gpu: &Gpu, screen: &Screen) -> Self {
        let storage = wgpu::TextureUsages::STORAGE_BINDING;
        let size = screen.size();
        let half = size.map(|side| side.div_ceil(2).max(1));
        let target = |label| view(&texture(gpu, label, half, HDR_FORMAT, storage));
        Self {
            screen: screen.view.clone(),
            size,
            half,
            targets: [target("frost"), target("frost across")],
            passes: Vec::new(),
        }
    }

    /// Draws `frosts` in order over the screen, the map's cells `cell_height` pixels tall.
    #[expect(clippy::too_many_arguments, reason = "the frame's parts, each once")]
    pub(super) fn run(
        &mut self,
        gpu: &Gpu,
        pipelines: &Pipelines,
        sampler: &wgpu::Sampler,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        frosts: &[Frost],
        cell_height: f32,
    ) {
        let screen = &self.screen;
        let [down, across] = &self.targets;
        while self.passes.len() < frosts.len() {
            // Each blur reads the screen besides its source at the bindings it reads nothing
            // of: none of them is its target.
            let blur = |label, read, target| {
                let views = [screen, read, read, screen];
                let pass = Pass::new(gpu, pipelines, sampler, label, views);
                Step::new(gpu, pipelines, pass, target)
            };
            let params = Uniform::new(&gpu.device, "frost", &bytes::frost(&frosts[0], [0.0; 2]));
            let group = super::group(
                &gpu.device,
                &pipelines.frost_layout,
                &[
                    params.binding(),
                    wgpu::BindingResource::TextureView(down),
                    wgpu::BindingResource::Sampler(sampler),
                ],
            );
            self.passes.push(FrostPasses {
                blurs: [
                    blur("frost down", screen, down),
                    blur("frost across", down, across),
                    blur("frost down again", across, down),
                ],
                params,
                group,
            });
        }

        let [u, v] = self.half.map(|side| 1.0 / side as f32);
        // One screen pixel in the half-size targets' uv: they span the screen as it does, so
        // it is the screen's pixel (half a texel when a side is even, a little more when odd).
        let pixel = self.size.map(|side| 1.0 / side as f32);
        let none = [0.0; 2];
        for (frost, passes) in frosts.iter().zip(&mut self.passes) {
            let blur = blur_size(frost.sigma, cell_height, TIGHT_SCALE);
            let steps = [(none, (1.0, 0)), ([u, 0.0], blur), ([0.0, v], blur)];
            for (blur, (step, (sigma, reach))) in passes.blurs.iter_mut().zip(steps) {
                let params = bytes::bloom([u, v], step, sigma, reach, none, none);
                blur.pass.params.write(gpu, &params);
            }
            (passes.params).write(gpu, &bytes::frost(frost, pixel));

            {
                let mut halos = Step::begin(encoder, frame);
                for blur in &passes.blurs {
                    blur.run(&mut halos, &pipelines.blur);
                }
            }
            let mut draw = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frost"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    ..super::attachment(screen)
                })],
                ..Default::default()
            });
            draw.set_bind_group(0, frame, &[]);
            super::cover(&mut draw, &pipelines.frost, &passes.group);
        }
    }
}
