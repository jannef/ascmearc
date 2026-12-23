//! The particle layer on the GPU (docs/design/particles.md, 4.3): the kinds table and the emitter
//! list in two storage buffers, the cell mask in a plane of cell facts, and the frame's draws, one
//! instanced draw of one quad for each run of emitters at each level of its kind's chain, with
//! their numbers in a third storage buffer. There is no vertex buffer and no instance buffer:
//! `particles.wgsl` computes every particle from its instance number, and finds its draw's row by
//! the draw's first vertex, so the bind group is set once for a layer's draws.
//!
//! **It holds no limit of its own.** The buffers are as large as the lists a frame hands it,
//! rounded up, and are made anew when a list outgrows them; the budgets are the client's, from
//! its data. It knows only what the device forces: a list past the device's largest storage
//! buffer is cut at its end, and that is logged once.

use super::bytes::{self, DRAW_ROW, EMITTER_ROW, KIND_ROW};
use super::cell_facts::Plane;
use super::compose::Lit;
use super::gpu::Gpu;
use super::solid::SolidField;
use super::store::{Rows, Texels, Uniform};
use ascmearc_engine::{
    self as frontend, ConsoleParams, EmitterRow, KindRow, ParticleDraw, Particles,
};
use wgpu::BindGroup;

/// The particles: what the frames gave, and the draws they make.
#[derive(Debug)]
pub(super) struct ParticleLayer {
    params: Uniform,
    kinds: Rows,
    emitters: Rows,
    mask: Plane,
    /// One `Draw` of `particles.wgsl` for each of `list`.
    draws: Rows,
    /// The rows as last given: the draws are made from them.
    kind_rows: Vec<KindRow>,
    emitter_rows: Vec<EmitterRow>,
    chain_depth: u32,
    pub(super) list: Vec<ParticleDraw>,
    /// A list was cut to what the device binds, and the log has said so.
    cut: bool,
}

impl ParticleLayer {
    pub(super) fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        Self {
            params: Uniform::new(
                device,
                "particles",
                &bytes::particles(&Default::default(), &Default::default()),
            ),
            kinds: Rows::new(device, "particle kinds", KIND_ROW),
            emitters: Rows::new(device, "particle emitters", EMITTER_ROW),
            mask: Plane::new::<u16>(device, "particle mask"),
            draws: Rows::new(device, "particle draws", DRAW_ROW),
            kind_rows: Vec::new(),
            emitter_rows: Vec::new(),
            chain_depth: 0,
            list: Vec::new(),
            cut: false,
        }
    }

    /// Takes what the frame carries of the particles, over the map console `map`, and makes the
    /// draws again when a list or the chains' depth changed. True when a buffer the group names
    /// was made anew.
    #[must_use]
    pub(super) fn take(
        &mut self,
        gpu: &Gpu,
        particles: &mut Particles,
        map: &ConsoleParams,
    ) -> bool {
        let mut made = false;
        self.params
            .write(gpu, &bytes::particles(&particles.params, map));
        let mut changed = self.chain_depth != particles.params.chain_depth;
        self.chain_depth = particles.params.chain_depth;
        let mut cut = false;
        if let Some(mut kinds) = particles.kinds.take() {
            let most = self.kinds.most(gpu);
            cut |= kinds.len() > most;
            kinds.truncate(most);
            made |= self.kinds.set(gpu, &bytes::kinds(&kinds));
            self.kind_rows = kinds;
            changed = true;
        }
        if let Some(mut emitters) = particles.emitters.take() {
            let most = self.emitters.most(gpu);
            cut |= emitters.len() > most;
            emitters.truncate(most);
            made |= self.emitters.set(gpu, &bytes::emitters(&emitters));
            self.emitter_rows = emitters;
            changed = true;
        }
        if cut && !self.cut {
            self.cut = true;
            tracing::warn!("a particle list is past the device's largest buffer, and was cut");
        }
        if let Some(mask) = particles.mask.take() {
            made |= self.mask.set(gpu, mask.size, &mask.bits);
        }
        if changed {
            self.list =
                frontend::particles::draws(&self.kind_rows, &self.emitter_rows, self.chain_depth);
            let (kinds, emitters) = (self.kind_rows.len() as u32, self.emitter_rows.len() as u32);
            made |= (self.draws).set(gpu, &bytes::particle_draws(&self.list, kinds, emitters));
        }
        made
    }

    /// The bind group: the layer's own, the smooth atlas and its sampler, and the map's light
    /// ([`Lit`]).
    pub(super) fn group(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        smooth: &Texels,
        sampler: &wgpu::Sampler,
        lit: Lit<'_>,
        solid: &SolidField,
    ) -> BindGroup {
        let view = super::view;
        let mut entries = vec![
            (0, self.params.binding()),
            (1, self.draws.buffer.as_entire_binding()),
            (2, self.kinds.buffer.as_entire_binding()),
            (3, self.emitters.buffer.as_entire_binding()),
            (4, view(smooth)),
            (5, wgpu::BindingResource::Sampler(sampler)),
            (13, view(&solid.field)),
            (14, solid.cells.binding()),
            (17, self.mask.binding()),
        ];
        entries.extend(lit.bindings());
        super::group_at(device, layout, &entries)
    }

    /// The vertices of draw `draw`: its quad's four, numbered from four times its row in the
    /// draws' table, which the shader reads its row by.
    pub(super) fn vertices(draw: usize) -> std::ops::Range<u32> {
        let first = draw as u32 * 4;
        first..first + 4
    }

    /// Draws one of the two layers: the emitters under the free glyphs' first part, or the
    /// ones over it.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        group: &BindGroup,
        over: bool,
    ) {
        let mut set = false;
        for (i, draw) in self.list.iter().enumerate() {
            if draw.over != over || draw.instances == 0 {
                continue;
            }
            if !set {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, group, &[]);
                set = true;
            }
            pass.draw(Self::vertices(i), 0..draw.instances);
        }
    }
}
