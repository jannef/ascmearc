//! The engine's renderer: it takes [`Frame`]s and draws them with wgpu (#2227;
//! `docs/dev/client.md`, "The engine's renderer"). Behind the crate's `renderer` feature, so
//! a crate that depends on this one for the seam alone does not compile it.
//!
//! A host makes a [`Gpu`] and a [`Renderer`], then for every frame of the client calls
//! [`Renderer::take`], and [`Renderer::draw`] for each frame it shows. For now the only target
//! is a texture ([`Offscreen`], read back as RGBA bytes): there is no window and no winit here
//! yet.
//!
//! **What a frame carries only when it changed stays here** (`store.rs`): the atlases, the
//! consoles' cells, the light, the free glyphs, the glow's quads. So every frame is taken, in
//! order, drawn or not.
//!
//! **The layers, bottom to top**: the map console, the glow's halos, the particles of the layer
//! `under` ([`particles`]), the free glyphs' first part, the particles of the layer `over`, the
//! rest of the free glyphs, the glow's glints (the same quads again, `top` set), the tint when
//! there is one, the UI console. All in one pass, each over the last with straight alpha, into
//! the output. With bloom the pass, but for the UI, goes into an HDR texture, and [`bloom`]'s
//! screen pass dims it a little about a bright flash ([`exposure`]) and adds the halos, into
//! the screen (`screen.rs`), read where the warp moves it, the halos only over the map's cells
//! in sight (the LOS mask, `sight.wgsl`, which also keeps a glyph's glow, the heat haze, and the
//! glow's halos off the cells out of sight); with a warp and no bloom the same
//! screen pass without halos or exposure (`warp.rs`); with frosts alone the pass goes into the
//! screen itself. The
//! frosts (`frost.rs`) are drawn over the screen, the UI over them, untouched, and the whole
//! goes to the output. No tonemapping and no depth. The scene's pass has the samples a pixel the
//! frame's [`Multisampling`] asks (four by default), the most the adapter offers that is no more
//! ([`Renderer::info`]); its target and pipelines are made anew when that changes
//! (`pipelines.rs`, `Pipelines::resample`).
//!
//! **A lost device** loses everything here: the host makes both anew and asks the client for a
//! whole frame ([`Gpu::lost`]).

pub mod bloom;
#[cfg(test)]
mod burn_tests;
mod bytes;
#[cfg(test)]
mod curve_tests;
pub mod exposure;
mod exposure_watch;
mod fill_probe;
mod frost;
mod gpu;
#[cfg(test)]
mod lit_glyph_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod particle_tests;
mod particles;
mod pipelines;
mod screen;
mod shaders;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod sight_tests;
mod store;
#[cfg(test)]
pub(crate) mod test_gpu;
#[cfg(test)]
pub(crate) mod tests;
mod warp;
#[cfg(test)]
mod warp_tests;

pub use gpu::{Gpu, OFFSCREEN_FORMAT, Offscreen};

use crate::frontend::{
    Frame, GRID_ANIMS, GpuInfo, GridAnim, Light, Multisampling, ParticleParams, Post,
};
use bloom::Bloom;
use exposure_watch::ExposureWatch;
use fill_probe::FillProbe;
use frost::Frosts;
use particles::ParticleLayer;
use pipelines::Pipelines;
use screen::Screen;
use store::{Growing, Rows, Texels, Uniform};
use warp::Warped;
use wgpu::{BindGroup, TextureFormat};

/// A console: its parameters, its four per-cell textures, and its light (one unlit texel each
/// on the UI, which has none): the grid, its flags, and dynamic light's point sources and their
/// reach (no sources and one texel in basic light).
#[derive(Debug)]
struct ConsoleLayer {
    params: Uniform,
    glyphs: Texels,
    fg: Texels,
    bg: Texels,
    anims: Texels,
    light: Texels,
    light_flags: Texels,
    light_sources: Uniform,
    light_reach: Texels,
    /// The burn mask's parameters and field (the map's: the UI's stays off).
    burn: Uniform,
    burn_field: Texels,
    /// `None` when a texture it names was made anew.
    group: Option<BindGroup>,
}

impl ConsoleLayer {
    fn new(device: &wgpu::Device) -> Self {
        let params = bytes::console(&Default::default());
        Self {
            params: Uniform::new(device, "console params", &params),
            glyphs: Texels::new(device, "console glyphs", TextureFormat::Rgba8Uint),
            fg: Texels::new(device, "console fg", TextureFormat::Rgba8UnormSrgb),
            bg: Texels::new(device, "console bg", TextureFormat::Rgba8UnormSrgb),
            anims: Texels::new(device, "console anims", TextureFormat::Rgba8Uint),
            light: Texels::new(device, "light", TextureFormat::Rgba32Float),
            light_flags: Texels::new(device, "light flags", TextureFormat::Rgba8Uint),
            light_sources: Uniform::new(
                device,
                "light sources",
                &bytes::light_sources([0.0; 3], &[]),
            ),
            light_reach: Texels::new(device, "light reach", TextureFormat::Rg32Uint),
            burn: Uniform::new(device, "burn", &bytes::burn(&Default::default())),
            burn_field: Texels::new(device, "burn field", TextureFormat::Rgba32Float),
            group: None,
        }
    }
}

/// Draws the client's frames. Everything a frame gave it is kept until a later frame replaces
/// it; the pipelines are built once, in [`Renderer::new`].
#[derive(Debug)]
pub struct Renderer {
    gpu: Gpu,
    pipelines: Pipelines,
    /// Linear filtering, clamped: the smooth atlas, the glowing glyphs' atlas, bloom's targets.
    sampler: wgpu::Sampler,
    frame_params: Uniform,
    frame_group: BindGroup,
    /// The glyph atlas: the 1:1 bitmap, the supersampled one, and the distance field.
    crisp: Texels,
    smooth: Texels,
    sdf: Texels,
    anim_table: Uniform,
    map: ConsoleLayer,
    ui: ConsoleLayer,
    /// The map's last light was dynamic ([`Light::Sources`](crate::frontend::Light)): the map
    /// and the particles are drawn with the pipelines that sum its point sources.
    dynamic: bool,
    glyph_params: Uniform,
    /// The free glyphs, one instance each ([`bytes::GLYPH_INSTANCE`] bytes).
    glyph_instances: Growing,
    /// The looks the free glyphs name ([`bytes::GLYPH_LOOK`] bytes a row).
    glyph_looks: Rows,
    sky: Texels,
    glyph_group: Option<BindGroup>,
    /// The free glyphs of the first part: the particles of the layer `over` are drawn after
    /// them.
    glyph_split: u32,
    particles: ParticleLayer,
    /// The last frame's particle parameters (the fill probe reads its atlas's).
    particle_params: ParticleParams,
    /// The fill probe while it runs ([`Frame::measure_fill`]).
    probe: Option<FillProbe>,
    /// The glow's two draws: the halos under the free glyphs, the glints over them.
    glow_params: [Uniform; 2],
    glow_quads: Quads,
    glow_atlas: Texels,
    glow_groups: Option<[BindGroup; 2]>,
    /// The LOS mask of bloom's screen pass (`sight.wgsl`): where the map console is, and its
    /// light flags; the group `None` when the flags' texture was made anew.
    sight_params: Uniform,
    sight_group: Option<BindGroup>,
    /// One uniform and bind group for each tint a frame has had at most: a uniform can't be
    /// rewritten between two draws of one submission.
    tints: Vec<(Uniform, BindGroup)>,
    /// The indices of the glow's quads.
    indices: Growing,
    /// The last frame's post-processing, its visual time, and the map's cell height.
    post: Post,
    time: f32,
    cell_height: f32,
    /// The visual time of the last frame drawn, for the exposure's step: `None` before
    /// the first, after a frame drawn without bloom, and when bloom's targets were made anew.
    drawn: Option<f32>,
    /// Bloom's targets, made when a frame first wants them and again when the size changes.
    bloom: Option<Bloom>,
    /// Whether bloom's exposure eases ([`Renderer::exposure_easing`]).
    exposure_watch: ExposureWatch,
    /// The screen, made when a frame first has bloom or a frost and again when the size
    /// changes; the frosts' targets, made when a frame first has a frost and again with it.
    screen: Option<Screen>,
    frosts: Option<Frosts>,
    /// The warp's scene and screen pass without bloom, made when a frame first has a warp and
    /// no bloom, and again when the size changes.
    warped: Option<Warped>,
    /// The output's format, and what the scene's pass draws into when it has more than one
    /// sample a pixel.
    output: TextureFormat,
    samples: Option<Multisampled>,
    /// The multisampling this adapter can draw the scene with, and the one it is drawn with.
    offered: Vec<Multisampling>,
    multisampling: Multisampling,
}

/// A colour attachment that starts from black.
fn attachment(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            store: wgpu::StoreOp::Store,
        },
    }
}

/// The texture the scene's pass draws into, of several samples a pixel (the frame's
/// [`Multisampling`]); the pass resolves it into its target. One for a size and a format, made
/// again when either changes, and dropped when the multisampling does.
#[derive(Debug)]
struct Multisampled {
    size: [u32; 2],
    format: TextureFormat,
    view: wgpu::TextureView,
}

impl Multisampled {
    fn new(
        device: &wgpu::Device,
        [width, height]: [u32; 2],
        format: TextureFormat,
        samples: u32,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene samples"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        Self {
            size: [width, height],
            format,
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }
}

fn view(texels: &Texels) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::TextureView(&texels.view)
}

/// A bind group of `resources` at bindings 0, 1, 2, and so on.
fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> BindGroup {
    let numbered: Vec<_> = (0..).zip(resources.iter().cloned()).collect();
    group_at(device, layout, &numbered)
}

/// A bind group of each resource at its binding.
fn group_at(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &[(u32, wgpu::BindingResource<'_>)],
) -> BindGroup {
    let entries: Vec<_> = (resources.iter())
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

/// Draws a layer that covers the screen: one triangle, its shader deciding every pixel.
fn cover(pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, layer: &BindGroup) {
    pass.set_pipeline(pipeline);
    pass.set_bind_group(1, layer, &[]);
    pass.draw(0..3, 0..1);
}

/// Draws a layer of quads, four vertices each, in order; an empty layer draws nothing.
fn quads(
    pass: &mut wgpu::RenderPass<'_>,
    pipeline: &wgpu::RenderPipeline,
    layer: &BindGroup,
    vertices: &Quads,
    indices: &Growing,
) {
    let (Some(buffer), Some(indices)) = (vertices.buffer.slice(), indices.slice()) else {
        return;
    };
    pass.set_pipeline(pipeline);
    pass.set_bind_group(1, layer, &[]);
    pass.set_vertex_buffer(0, buffer);
    pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..vertices.count() * 6, 0, 0..1);
}

/// Draws the free glyphs that `part` names (cut to the ones there are), in order: an instance
/// each, its quad the six corners of the triangles `0 1 2` and `0 2 3` (`free_glyph.wgsl`).
fn some_glyphs(
    pass: &mut wgpu::RenderPass<'_>,
    pipeline: &wgpu::RenderPipeline,
    layer: &BindGroup,
    instances: &Growing,
    part: std::ops::Range<u32>,
) {
    let Some(buffer) = instances.slice() else {
        return;
    };
    let count = (instances.len() / bytes::GLYPH_INSTANCE as u64) as u32;
    let part = part.start.min(count)..part.end.min(count);
    if part.is_empty() {
        return;
    }
    pass.set_pipeline(pipeline);
    pass.set_bind_group(1, layer, &[]);
    pass.set_vertex_buffer(0, buffer);
    pass.draw(0..6, part);
}

/// A quad layer's vertices, and how many bytes one is.
#[derive(Debug)]
struct Quads {
    buffer: Growing,
    vertex: usize,
}

impl Quads {
    fn new(label: &'static str, vertex: usize) -> Self {
        Self {
            buffer: Growing::new(label, wgpu::BufferUsages::VERTEX),
            vertex,
        }
    }

    /// The quads in the buffer.
    fn count(&self) -> u32 {
        (self.buffer.len() / (4 * self.vertex as u64)) as u32
    }
}

const QUAD_INDICES: u64 = 6 * size_of::<u32>() as u64;

impl Renderer {
    /// A renderer whose output has the format `output` (an [`Offscreen`]'s is
    /// [`OFFSCREEN_FORMAT`]). Compiles the shaders and builds every pipeline; nothing is drawn
    /// until a frame is taken.
    pub fn new(gpu: &Gpu, output: TextureFormat) -> Self {
        let device = &gpu.device;
        let offered = gpu.multisampling(&[pipelines::HDR_FORMAT, output]);
        let multisampling = Multisampling::default().within(&offered);
        let pipelines = Pipelines::new(device, output, multisampling.samples());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let frame_params = Uniform::new(device, "frame", &bytes::frame([1.0; 2], 0.0));
        let frame_group = group(device, &pipelines.frame_layout, &[frame_params.binding()]);
        let glow_params =
            [0, 1].map(|top| Uniform::new(device, "glow", &bytes::glow(&Default::default(), top)));
        let anims = bytes::anims(&[GridAnim::default(); GRID_ANIMS]);
        Self {
            gpu: gpu.clone(),
            frame_params,
            frame_group,
            crisp: Texels::new(device, "atlas", TextureFormat::R8Unorm),
            smooth: Texels::new(device, "smooth atlas", TextureFormat::R8Unorm),
            sdf: Texels::new(device, "atlas distances", TextureFormat::R8Unorm),
            anim_table: Uniform::new(device, "animations", &anims),
            map: ConsoleLayer::new(device),
            ui: ConsoleLayer::new(device),
            dynamic: false,
            glyph_params: Uniform::new(device, "glyphs", &bytes::glyphs(&Default::default())),
            glyph_instances: Growing::new("glyph instances", wgpu::BufferUsages::VERTEX),
            glyph_looks: Rows::new(device, "glyph looks", bytes::GLYPH_LOOK),
            sky: Texels::new(device, "sky", TextureFormat::R8Unorm),
            glyph_group: None,
            glyph_split: 0,
            particles: ParticleLayer::new(gpu),
            particle_params: ParticleParams::default(),
            probe: None,
            glow_params,
            glow_quads: Quads::new("glow quads", bytes::GLOW_VERTEX),
            glow_atlas: Texels::new(device, "glow atlas", TextureFormat::Rgba8Unorm),
            glow_groups: None,
            sight_params: Uniform::new(device, "sight", &bytes::sight(&Default::default())),
            sight_group: None,
            tints: Vec::new(),
            indices: Growing::new("quad indices", wgpu::BufferUsages::INDEX),
            post: Post::default(),
            time: 0.0,
            cell_height: 0.0,
            drawn: None,
            bloom: None,
            exposure_watch: ExposureWatch::new(gpu),
            screen: None,
            frosts: None,
            warped: None,
            output,
            samples: None,
            offered,
            multisampling,
            sampler,
            pipelines,
        }
    }

    /// The adapter, with the multisampling the renderer can draw the scene with on it: what a
    /// host tells the client ([`InputEvent::Gpu`](crate::frontend::InputEvent::Gpu)).
    pub fn info(&self) -> GpuInfo {
        GpuInfo {
            multisampling: self.offered.clone(),
            ..self.gpu.info.clone()
        }
    }

    /// Takes what the frame carries: the parameters, which every frame has, and whatever else
    /// it has because it changed, out of the frame and into the textures and buffers. Every
    /// frame of the client is given here, in order, whether or not it is drawn.
    pub fn take(&mut self, frame: &mut Frame) {
        let gpu = &self.gpu;
        if let Some(atlas) = frame.atlas.take() {
            let crisp = self.crisp.set(gpu, atlas.crisp.size, &atlas.crisp.pixels);
            let smooth = (self.smooth).set(gpu, atlas.smooth.size, &atlas.smooth.pixels);
            if crisp || smooth {
                (self.map.group, self.ui.group, self.glyph_group) = (None, None, None);
                self.particles.group = None;
            }
            if self.sdf.set(gpu, atlas.sdf.size, &atlas.sdf.pixels) {
                (self.map.group, self.ui.group, self.glyph_group) = (None, None, None);
            }
        }
        if let Some(anims) = frame.anims.take() {
            self.anim_table.write(gpu, &bytes::anims(&anims));
        }
        for (layer, console) in [
            (&mut self.map, &mut frame.map),
            (&mut self.ui, &mut frame.ui),
        ] {
            layer.params.write(gpu, &bytes::console(&console.params));
            if let Some(cells) = console.cells.take() {
                let made = [
                    layer.glyphs.set(gpu, cells.size, &cells.glyphs),
                    layer.fg.set(gpu, cells.size, &cells.fg),
                    layer.bg.set(gpu, cells.size, &cells.bg),
                    layer.anims.set(gpu, cells.size, &cells.anims),
                ];
                if made.contains(&true) {
                    layer.group = None;
                }
            }
        }
        if let Some(light) = frame.light.take() {
            let grid = light.grid();
            let values = self.map.light.set(gpu, grid.size, &grid.light);
            let flags = (self.map.light_flags).set(gpu, grid.size, &grid.flags);
            let reach = match &light {
                Light::Grid(_) => {
                    let none = bytes::light_sources([0.0; 3], &[]);
                    self.map.light_sources.write(gpu, &none);
                    (self.map.light_reach).set(gpu, [1, 1], &[0; 8])
                }
                Light::Sources(sources) => {
                    let lights = bytes::light_sources(sources.uv_tint, &sources.lights);
                    self.map.light_sources.write(gpu, &lights);
                    (self.map.light_reach).set(gpu, grid.size, &sources.reach)
                }
            };
            self.dynamic = matches!(light, Light::Sources(_));
            if values || flags || reach {
                // The glow and the LOS mask read the map's flags too, and the particles and the
                // free glyphs all of it (their light, and shape light).
                (self.map.group, self.glow_groups, self.glyph_group) = (None, None, None);
                (self.particles.group, self.sight_group) = (None, None);
            }
        }

        (self.sight_params).write(gpu, &bytes::sight(&frame.map.params));

        let burn = &mut frame.burn;
        self.map.burn.write(gpu, &bytes::burn(&burn.params));
        if let Some(field) = burn.field.take()
            && self.map.burn_field.set(gpu, field.size, &field.texels)
        {
            self.map.group = None;
        }

        let glow = &mut frame.glow;
        for (top, params) in (0..).zip(&mut self.glow_params) {
            params.write(gpu, &bytes::glow(&glow.params, top));
        }
        if let Some(atlas) = glow.atlas.take()
            && self.glow_atlas.set(gpu, atlas.size, &atlas.pixels)
        {
            self.glow_groups = None;
        }
        if let Some(vertices) = glow.vertices.take() {
            (self.glow_quads.buffer).set(gpu, &bytes::glow_vertices(&vertices));
        }

        self.particle_params = frame.particles.params;
        self.particles.take(gpu, &mut frame.particles);

        let glyphs = &mut frame.glyphs;
        self.glyph_split = glyphs.split;
        self.glyph_params.write(gpu, &bytes::glyphs(&glyphs.params));
        if let Some(sky) = glyphs.sky.take()
            && self.sky.set(gpu, sky.size, &sky.pixels)
        {
            self.glyph_group = None;
        }
        if let Some(instances) = glyphs.instances.take() {
            (self.glyph_instances).set(gpu, &bytes::glyph_instances(&instances));
        }
        // The title's dabs outnumber a run's free glyphs many times over (#3335).
        self.glyph_instances.settle(gpu);
        if let Some(looks) = glyphs.looks.take()
            && self.glyph_looks.set(gpu, &bytes::glyph_looks(&looks))
        {
            self.glyph_group = None;
        }

        let quads = self.glow_quads.count();
        if u64::from(quads) * QUAD_INDICES > self.indices.len() {
            self.indices.set(gpu, &bytes::quad_indices(quads));
        }

        self.post = std::mem::take(&mut frame.post);
        for (i, tint) in self.post.tints.iter().enumerate() {
            let packed = bytes::tint(tint);
            if let Some((params, _)) = self.tints.get_mut(i) {
                params.write(gpu, &packed);
            } else {
                let params = Uniform::new(&gpu.device, "tint", &packed);
                let group = group(
                    &gpu.device,
                    &self.pipelines.tint_layout,
                    &[params.binding()],
                );
                self.tints.push((params, group));
            }
        }
        self.time = frame.map.params.time;
        self.cell_height = frame.map.params.cell_size[1];
        let multisampling = frame.multisampling.within(&self.offered);
        if multisampling != self.multisampling {
            self.resample(multisampling);
        }
        if frame.measure_fill {
            self.measure_fill();
        }
    }

    /// Builds the scene's pipelines for `multisampling`, its target made anew at the next draw;
    /// a fill probe that runs starts again with them.
    fn resample(&mut self, multisampling: Multisampling) {
        self.multisampling = multisampling;
        let samples = multisampling.samples();
        (self.pipelines).resample(&self.gpu.device, self.output, samples);
        self.samples = None;
        if self.probe.is_some() {
            self.measure_fill();
        }
    }

    /// Starts the fill probe (`fill_probe.rs`), anew if it was running: the host steps it with
    /// [`Renderer::fill_measured`].
    fn measure_fill(&mut self) {
        let inputs = fill_probe::Inputs {
            frame_layout: &self.pipelines.frame_layout,
            particles_layout: &self.pipelines.particles_layout,
            smooth: &self.smooth,
            sampler: &self.sampler,
            light: [&self.map.light, &self.map.light_flags],
            sources: (&self.map.light_sources, &self.map.light_reach),
            params: self.particle_params,
            hdr: self.post.bloom,
            output: self.output,
            samples: self.multisampling.samples(),
        };
        self.probe = Some(FillProbe::new(&self.gpu, inputs));
    }

    /// Steps the fill probe a frame's `dt` after the last step, if it runs: a host calls it
    /// once a tick, drawn or not. Its answer when it has one, for the client's input
    /// ([`InputEvent::FillMeasured`](crate::frontend::InputEvent::FillMeasured)).
    pub fn fill_measured(&mut self, dt: std::time::Duration) -> Option<Option<f32>> {
        let probe = self.probe.as_mut()?;
        let pipeline = self.pipelines.scenes.particles.get(probe.hdr());
        let answer = probe.step(&self.gpu, pipeline, dt);
        if answer.is_some() {
            self.probe = None;
        }
        answer
    }

    /// Whether bloom's exposure (eye adaptation, [`exposure`]) eases on the GPU, when that
    /// changed: a host asks once a tick, drawn or not, and tells the client with
    /// [`InputEvent::ExposureEasing`](crate::frontend::InputEvent::ExposureEasing). Read back
    /// from the frames drawn, a frame or two late, never waited for (`exposure_watch.rs`).
    pub fn exposure_easing(&mut self) -> Option<bool> {
        self.exposure_watch.step(&self.gpu, self.post.bloom)
    }

    /// The bind groups that were dropped because a texture they named was made anew.
    fn bind(&mut self) {
        let device = &self.gpu.device;
        let (crisp, smooth, sampler) = (&self.crisp, &self.smooth, &self.sampler);
        let sampler = || wgpu::BindingResource::Sampler(sampler);
        for layer in [&mut self.map, &mut self.ui] {
            layer.group.get_or_insert_with(|| {
                group_at(
                    device,
                    &self.pipelines.console_layout,
                    &[
                        (0, layer.params.binding()),
                        (1, view(crisp)),
                        (2, view(&layer.glyphs)),
                        (3, view(&layer.fg)),
                        (4, view(&layer.bg)),
                        (5, view(&layer.anims)),
                        (6, view(smooth)),
                        (7, sampler()),
                        (8, self.anim_table.binding()),
                        (9, view(&layer.light)),
                        (10, view(&layer.light_flags)),
                        (12, layer.light_sources.binding()),
                        (13, view(&layer.light_reach)),
                        (14, layer.burn.binding()),
                        (15, view(&layer.burn_field)),
                    ],
                )
            });
        }
        self.glyph_group.get_or_insert_with(|| {
            group_at(
                device,
                &self.pipelines.glyphs_layout,
                &[
                    (0, self.glyph_params.binding()),
                    (1, view(crisp)),
                    (2, view(smooth)),
                    (3, sampler()),
                    (4, view(&self.sky)),
                    (5, view(&self.sdf)),
                    (6, self.glyph_looks.buffer.as_entire_binding()),
                    (9, view(&self.map.light)),
                    (10, view(&self.map.light_flags)),
                    (12, self.map.light_sources.binding()),
                    (13, view(&self.map.light_reach)),
                ],
            )
        });
        self.particles.bind(
            device,
            &self.pipelines.particles_layout,
            smooth,
            &self.sampler,
            [&self.map.light, &self.map.light_flags],
            (&self.map.light_sources, &self.map.light_reach),
        );
        self.sight_group.get_or_insert_with(|| {
            group(
                device,
                &self.pipelines.sight_layout,
                &[self.sight_params.binding(), view(&self.map.light_flags)],
            )
        });
        self.glow_groups.get_or_insert_with(|| {
            [0, 1].map(|top: usize| {
                group(
                    device,
                    &self.pipelines.glow_layout,
                    &[
                        self.glow_params[top].binding(),
                        view(&self.map.light_flags),
                        view(&self.glow_atlas),
                        sampler(),
                    ],
                )
            })
        });
    }

    /// Draws what was last taken into `target`, a view of `size` framebuffer pixels in the
    /// format the renderer was made for. A host draws nothing before it has told the client
    /// the surface's size (`frontend/layers.rs`): the frames before that have nothing laid out.
    pub fn draw(&mut self, target: &wgpu::TextureView, size: [u32; 2]) {
        let screen = size.map(|side| side as f32);
        (self.frame_params).write(&self.gpu, &bytes::frame(screen, self.time));
        self.bind();
        let bloom = self.post.bloom;
        if bloom && self.bloom.as_ref().is_none_or(|b| b.size() != size) {
            self.bloom = Some(Bloom::new(&self.gpu, &self.pipelines, &self.sampler, size));
            // Its exposure is new: no step from an old one, its target at once.
            self.drawn = None;
        }
        // The exposure's step: the visual time since the last frame drawn (none the first time,
        // and with a frozen clock: the target at once).
        let dt = self.drawn.map_or(0.0, |drawn| self.time - drawn);
        // A frame drawn without bloom leaves no time: the next with bloom is at its target at
        // once, not a step from a dip a flash left before bloom was turned off.
        self.drawn = bloom.then_some(self.time);
        let rates = exposure::rates(dt);
        let warp = self.post.warp.as_ref();
        if let Some(bloom) = self.bloom.as_mut().filter(|_| bloom) {
            bloom.write(&self.gpu, self.cell_height, rates, warp);
        }
        let bloom = self.bloom.as_ref().filter(|_| bloom);
        let frosted = !self.post.frosts.is_empty();
        // A warp without bloom: a screen pass of its own.
        if bloom.is_none()
            && let Some(warp) = warp
        {
            let warped = match &mut self.warped {
                Some(warped) if warped.size() == size => warped,
                warped => {
                    let (gpu, pipelines) = (&self.gpu, &self.pipelines);
                    warped.insert(Warped::new(gpu, pipelines, &self.sampler, size))
                }
            };
            warped.write(&self.gpu, warp);
        }
        let warped = self.warped.as_ref().filter(|_| bloom.is_none()).zip(warp);
        let screened = bloom.is_some() || frosted || warped.is_some();
        if screened && self.screen.as_ref().is_none_or(|s| s.size() != size) {
            let screen = Screen::new(&self.gpu, &self.pipelines, &self.sampler, size);
            self.screen = Some(screen);
            self.frosts = None;
        }
        if let Some(screen) = &self.screen
            && frosted
            && self.frosts.is_none()
        {
            self.frosts = Some(Frosts::new(&self.gpu, screen));
        }
        // Glow off with no frost and no warp: no screen, everything straight into the output.
        let screen = self.screen.as_ref().filter(|_| screened);
        let format = if screen.is_some() {
            pipelines::HDR_FORMAT
        } else {
            self.output
        };
        let count = self.multisampling.samples();
        if count == 1 {
            self.samples = None;
        } else if (self.samples.as_ref()).is_none_or(|s| s.size != size || s.format != format) {
            let made = Multisampled::new(&self.gpu.device, size, format, count);
            self.samples = Some(made);
        }
        let samples = self.samples.as_ref();
        let (Some(map), Some(ui), Some(glyphs), Some(glows), Some(sight)) = (
            &self.map.group,
            &self.ui.group,
            &self.glyph_group,
            &self.glow_groups,
            &self.sight_group,
        ) else {
            return;
        };

        let mut encoder =
            (self.gpu.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let hdr = screen.is_some();
            let scene = match (bloom, warped, screen) {
                (Some(bloom), _, _) => &bloom.scene,
                (None, Some((warped, _)), _) => &warped.scene,
                (None, None, Some(screen)) => &screen.view,
                (None, None, None) => target,
            };
            // With one sample a pixel, straight into the scene's target.
            let color = match samples {
                Some(samples) => wgpu::RenderPassColorAttachment {
                    resolve_target: Some(scene),
                    ..attachment(&samples.view)
                },
                None => attachment(scene),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(color)],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            let pipelines = &self.pipelines.scenes;
            let glow = pipelines.glow.get(hdr);
            let (glow_quads, indices) = (&self.glow_quads, &self.indices);
            let (map_console, free_glyphs, particles) = if self.dynamic {
                let p = pipelines;
                (&p.console_dynamic, &p.glyphs_dynamic, &p.particles_dynamic)
            } else {
                (&pipelines.console, &pipelines.glyphs, &pipelines.particles)
            };
            cover(&mut pass, map_console.get(hdr), map);
            quads(&mut pass, glow, &glows[0], glow_quads, indices);
            // The particles about the free glyphs' first part: the layer `under` beneath it
            // (and so beneath the creatures), the layer `over` above it and under the rest.
            let (glyph, particle) = (free_glyphs.get(hdr), particles.get(hdr));
            let (instances, split) = (&self.glyph_instances, self.glyph_split);
            self.particles.draw(&mut pass, particle, false);
            some_glyphs(&mut pass, glyph, glyphs, instances, 0..split);
            self.particles.draw(&mut pass, particle, true);
            some_glyphs(&mut pass, glyph, glyphs, instances, split..u32::MAX);
            quads(&mut pass, glow, &glows[1], glow_quads, indices);
            for (_, tint) in self.tints.iter().take(self.post.tints.len()) {
                cover(&mut pass, pipelines.tint.get(hdr), tint);
            }
            if !hdr {
                cover(&mut pass, pipelines.console.get(hdr), ui);
            }
        }
        if let Some(screen) = screen {
            let (pipelines, frame) = (&self.pipelines, &self.frame_group);
            if let Some(bloom) = bloom {
                bloom.run(pipelines, &mut encoder, frame, &screen.view, sight);
                self.exposure_watch.copy(&mut encoder, bloom.exposure());
            } else if let Some((warped, _)) = warped {
                warped.run(pipelines, &mut encoder, frame, &screen.view, sight);
            }
            if let Some(frosts) = self.frosts.as_mut().filter(|_| frosted) {
                frosts.run(
                    &self.gpu,
                    &self.pipelines,
                    &self.sampler,
                    &mut encoder,
                    &self.frame_group,
                    &self.post.frosts,
                    self.cell_height,
                );
            }
            // The UI over the screen pass's result and the frosts: the exposure dims none of
            // it, no halo is drawn from it, and no frost blurs it.
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ui"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                        ..attachment(&screen.view)
                    })],
                    ..Default::default()
                });
                pass.set_bind_group(0, &self.frame_group, &[]);
                cover(&mut pass, &self.pipelines.ui, ui);
            }
            screen.present(&self.pipelines, &mut encoder, &self.frame_group, target);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.exposure_watch.submitted();
    }
}
