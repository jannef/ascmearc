//! The particle layer on the GPU (docs/design/particles.md, 4.3): the kinds table and the
//! emitter list in two storage buffers, the cell mask in a texture, and the frame's draws, one
//! instanced draw of one quad for each run of emitters at each level of its kind's chain. There
//! is no vertex buffer and no instance buffer: `particles.wgsl` computes every particle from
//! its instance number.
//!
//! **It holds no limit of its own.** The buffers are as large as the lists a frame hands it,
//! rounded up, and are made anew when a list outgrows them; the budgets are the client's, from
//! its data. It knows only what the device forces: a list past the device's largest storage
//! buffer is cut at its end, and that is logged once.

use super::bytes::{self, EMITTER_ROW, KIND_ROW};
use super::gpu::Gpu;
use super::store::{Texels, Uniform};
use crate::frontend::{self, EmitterRow, KindRow, ParticleDraw, Particles};
use wgpu::{BindGroup, BufferUsages, TextureFormat};

/// A table of rows in a storage buffer that grows to hold what it is given (never shrinks).
#[derive(Debug)]
struct Rows {
    label: &'static str,
    buffer: wgpu::Buffer,
    /// Bytes of one row.
    row: usize,
}

impl Rows {
    /// A table of one row of zeros: a buffer must have something to bind.
    fn new(device: &wgpu::Device, label: &'static str, row: usize) -> Self {
        Self {
            label,
            buffer: Self::create(device, label, row as u64),
            row,
        }
    }

    fn create(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The most rows a table may have on this device.
    fn most(&self, gpu: &Gpu) -> usize {
        let limit = gpu.device.limits().max_storage_buffer_binding_size;
        (limit / self.row as u64) as usize
    }

    /// Replaces the rows (at most [`Rows::most`] of them). True when the buffer is another
    /// one, so the bind group that names it must be made again.
    #[must_use]
    fn set(&mut self, gpu: &Gpu, bytes: &[u8]) -> bool {
        let len = bytes.len() as u64;
        let made = self.buffer.size() < len;
        if made {
            // Room to grow into, in whole rows, and never past what the device binds.
            let rows = (bytes.len() / self.row)
                .next_power_of_two()
                .min(self.most(gpu));
            let size = (rows * self.row) as u64;
            self.buffer = Self::create(&gpu.device, self.label, size.max(len));
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.buffer, 0, bytes);
        }
        made
    }
}

/// The particles: what the frames gave, and the draws they make.
#[derive(Debug)]
pub(super) struct ParticleLayer {
    params: Uniform,
    kinds: Rows,
    emitters: Rows,
    mask: Texels,
    /// One `Draw` of `particles.wgsl` for each of `list`, each at a multiple of `stride` bytes:
    /// the bind group reads the one a draw's offset names.
    draws: wgpu::Buffer,
    stride: u32,
    /// The rows as last given: the draws are made from them.
    kind_rows: Vec<KindRow>,
    emitter_rows: Vec<EmitterRow>,
    chain_depth: u32,
    pub(super) list: Vec<ParticleDraw>,
    /// `None` when a buffer or a texture it names was made anew.
    pub(super) group: Option<BindGroup>,
    /// A list was cut to what the device binds, and the log has said so.
    cut: bool,
}

impl ParticleLayer {
    pub(super) fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let stride = device.limits().min_uniform_buffer_offset_alignment;
        Self {
            params: Uniform::new(device, "particles", &bytes::particles(&Default::default())),
            kinds: Rows::new(device, "particle kinds", KIND_ROW),
            emitters: Rows::new(device, "particle emitters", EMITTER_ROW),
            mask: Texels::new(device, "particle mask", TextureFormat::Rg8Uint),
            draws: Self::draws(device, u64::from(stride)),
            stride,
            kind_rows: Vec::new(),
            emitter_rows: Vec::new(),
            chain_depth: 0,
            list: Vec::new(),
            group: None,
            cut: false,
        }
    }

    fn draws(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle draws"),
            size,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Takes what the frame carries of the particles, and makes the draws again when a list
    /// or the chains' depth changed.
    pub(super) fn take(&mut self, gpu: &Gpu, particles: &mut Particles) {
        self.params.write(gpu, &bytes::particles(&particles.params));
        let mut changed = self.chain_depth != particles.params.chain_depth;
        self.chain_depth = particles.params.chain_depth;
        let mut cut = false;
        if let Some(mut kinds) = particles.kinds.take() {
            let most = self.kinds.most(gpu);
            cut |= kinds.len() > most;
            kinds.truncate(most);
            if self.kinds.set(gpu, &bytes::kinds(&kinds)) {
                self.group = None;
            }
            self.kind_rows = kinds;
            changed = true;
        }
        if let Some(mut emitters) = particles.emitters.take() {
            let most = self.emitters.most(gpu);
            cut |= emitters.len() > most;
            emitters.truncate(most);
            if self.emitters.set(gpu, &bytes::emitters(&emitters)) {
                self.group = None;
            }
            self.emitter_rows = emitters;
            changed = true;
        }
        if cut && !self.cut {
            self.cut = true;
            tracing::warn!("a particle list is past the device's largest buffer, and was cut");
        }
        if let Some(mask) = particles.mask.take()
            && self.mask.set(gpu, mask.size, &mask.bits)
        {
            self.group = None;
        }
        if changed {
            self.list =
                frontend::particles::draws(&self.kind_rows, &self.emitter_rows, self.chain_depth);
            self.write_draws(gpu);
        }
    }

    fn write_draws(&mut self, gpu: &Gpu) {
        let stride = self.stride as usize;
        let (kinds, emitters) = (self.kind_rows.len() as u32, self.emitter_rows.len() as u32);
        let mut all = vec![0; self.list.len() * stride];
        for (draw, chunk) in self.list.iter().zip(all.chunks_exact_mut(stride)) {
            let packed = bytes::particle_draw(draw, kinds, emitters);
            chunk[..packed.len()].copy_from_slice(&packed);
        }
        if self.draws.size() < all.len() as u64 {
            let size = (all.len() as u64).next_power_of_two();
            self.draws = Self::draws(&gpu.device, size);
            self.group = None;
        }
        if !all.is_empty() {
            gpu.queue.write_buffer(&self.draws, 0, &all);
        }
    }

    /// Makes the bind group if it was dropped: the layer's own, the smooth atlas and its
    /// sampler, and the map's light and its flags, its point sources and their reach (at
    /// `lighting.wgsl`'s numbers).
    pub(super) fn bind(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        smooth: &Texels,
        sampler: &wgpu::Sampler,
        light: [&Texels; 2],
        (sources, reach): (&Uniform, &Texels),
    ) {
        if self.group.is_some() {
            return;
        }
        let draw = wgpu::BufferBinding {
            buffer: &self.draws,
            offset: 0,
            size: std::num::NonZeroU64::new(
                bytes::particle_draw(&Default::default(), 0, 0).len() as u64
            ),
        };
        let view = super::view;
        let entries = [
            (0, self.params.binding()),
            (1, wgpu::BindingResource::Buffer(draw)),
            (2, self.kinds.buffer.as_entire_binding()),
            (3, self.emitters.buffer.as_entire_binding()),
            (4, view(&self.mask)),
            (6, view(smooth)),
            (7, wgpu::BindingResource::Sampler(sampler)),
            (9, view(light[0])),
            (10, view(light[1])),
            (12, sources.binding()),
            (13, view(reach)),
        ]
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
        self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particles"),
            layout,
            entries: &entries,
        }));
    }

    /// The draw's offset in the draws' buffer.
    pub(super) fn offset(&self, draw: usize) -> u32 {
        draw as u32 * self.stride
    }

    /// Draws one of the two layers: the emitters under the free glyphs' first part, or the
    /// ones over it.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        over: bool,
    ) {
        let Some(group) = &self.group else {
            return;
        };
        let mut set = false;
        for (i, draw) in self.list.iter().enumerate() {
            if draw.over != over || draw.instances == 0 {
                continue;
            }
            if !set {
                pass.set_pipeline(pipeline);
                set = true;
            }
            pass.set_bind_group(1, group, &[self.offset(i)]);
            pass.draw(0..4, 0..draw.instances);
        }
    }
}
