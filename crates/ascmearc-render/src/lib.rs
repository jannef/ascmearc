// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The engine's renderer: it takes [`Frame`]s and draws them with wgpu (`docs/dev/client.md`, "The
//! engine's renderer"). A crate that wants the seam alone depends on `ascmearc-engine` and compiles
//! none of it.
//!
//! A host makes a [`Gpu`] and a [`Renderer`], then for every frame of the client calls
//! [`Renderer::take`], and [`Renderer::draw`] for each frame it shows, into a texture (a window's
//! surface, or [`Offscreen`] read back as RGBA bytes): the window itself is the host's.
//!
//! **What a frame carries only when it changed stays here** (`store.rs`): the atlases, the
//! consoles' cells, the light, the free glyphs, the glows. So every frame is taken, in
//! order, drawn or not.
//!
//! **The layers, bottom to top**: the map console, the glow's halos, the particles of the layer
//! `under` ([`particles`]), the free glyphs' first part, the particles of the layer `over`, the
//! rest of the free glyphs, the glow's glints (the same instances again), the tint when
//! there is one, the UI console. All in one pass, each over the last with straight alpha, into the
//! output. With bloom or a warp the pass, but for the UI, goes into an HDR texture, and [`bloom`]'s
//! screen pass draws it into the output, read where the warp moves it, dimmed a little about a bright
//! flash ([`exposure`]), with the halos added only over the map's cells in sight (the LOS mask,
//! `sight.wgsl`, which also keeps a glyph's glow, the heat haze, and the glow's halos off the cells
//! out of sight). What reads the picture back, the frosts (`frost.rs`) and a kept picture, has it
//! put together in the screen first (`screen.rs`). The UI is drawn last, untouched. No
//! tonemapping and no depth. The scene's pass has the samples a pixel the frame's [`Multisampling`]
//! asks, the most the adapter offers that is no more ([`Renderer::info`]); its target and pipelines
//! are made anew when that changes (`pipelines.rs`, `Pipelines::resample`).
//!
//! **A kept picture** ([`Frame::keep`], `picture.rs`) is the screen before the frosts; the frames that
//! show it draw it between the free glyphs' two parts.
//!
//! **A lost device** loses everything here: the host makes both anew and asks the client for a
//! whole frame ([`Gpu::lost`]).

pub mod bloom;
#[cfg(test)]
mod burn_tests;
mod bytes;
#[cfg(test)]
mod cast_tests;
mod cell_facts;
mod compose;
#[cfg(test)]
mod compose_tests;
#[cfg(test)]
mod curve_tests;
pub mod exposure;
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
mod picture;
#[cfg(test)]
mod picture_tests;
mod pipelines;
mod screen;
mod shaders;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod sight_tests;
mod sky_shadows;
mod solid;
#[cfg(test)]
mod solid_tests;
mod store;
#[cfg(not(target_arch = "wasm32"))]
pub mod test_gpu;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod warp_tests;

pub use gpu::{Gpu, OFFSCREEN_FORMAT, Offscreen};

use ascmearc_engine::{
    ConsoleParams, Frame, GRID_ANIMS, GpuInfo, GridAnim, LightMode, Multisampling, Picture, Post,
    Rect,
};
use bloom::Bloom;
use cell_facts::{DrawFacts, LightFacts, Plane};
use compose::{Compose, Lit};
use fill_probe::FillProbe;
use frost::Frosts;
use particles::ParticleLayer;
use picture::Kept;
use pipelines::{Layer, Pipelines};
use screen::Screen;
use solid::SolidField;
use store::{Growing, Rows, Texels, Uniform};
use wgpu::{BindGroup, TextureFormat};

/// A console: its parameters, its cells' facts, and its shiny cells. Its light is the map's
/// ([`Compose`]), or none at all on the UI ([`Renderer::unlit`]).
#[derive(Debug)]
struct ConsoleLayer {
    params: Uniform,
    cells: Plane,
    /// The shiny cells ([`Cells::shiny`](ascmearc_engine::Cells::shiny)), a highlight draw's
    /// instance each.
    shiny: Growing,
    /// The burn mask's parameters and field (the map's: the UI's stays off).
    burn: Uniform,
    burn_field: Texels,
    /// The cells of the field with a look, a flames' draw's instance each ([`bytes::burning`]),
    /// and how many dabs a cell has at most (0: none are drawn).
    burning: Growing,
    dabs: u32,
}

impl ConsoleLayer {
    fn new(device: &wgpu::Device) -> Self {
        let params = bytes::console(&Default::default());
        Self {
            params: Uniform::new(device, "console params", &params),
            cells: Plane::new::<DrawFacts>(device, "console cells"),
            shiny: Growing::new("shiny cells", wgpu::BufferUsages::VERTEX),
            burn: Uniform::new(device, "burn", &bytes::burn(&Default::default())),
            burn_field: Texels::new(device, "burn field", TextureFormat::Rgba32Float),
            burning: Growing::new("burning cells", wgpu::BufferUsages::VERTEX),
            dabs: 0,
        }
    }
}

/// The bind groups that name what is made anew when it grows or is resized. **One rule**: when
/// any of it was, all of them are made again ([`Renderer::bind`]).
#[derive(Debug)]
#[cfg_attr(test, derive(Clone, PartialEq))]
struct Groups {
    map: BindGroup,
    ui: BindGroup,
    glyphs: BindGroup,
    particles: BindGroup,
    /// The LOS mask of bloom's screen pass (`sight.wgsl`).
    sight: BindGroup,
    glow: BindGroup,
    /// The passes' before the scene's.
    compose: [BindGroup; 2],
    solid: [BindGroup; 2],
    sky_shadows: [BindGroup; 2],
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
    /// `None` when something one of them names was made anew.
    groups: Option<Groups>,
    /// The glyph atlas: the 1:1 bitmap, the supersampled one, and the distance field.
    crisp: Texels,
    smooth: Texels,
    sdf: Texels,
    anim_table: Uniform,
    /// The consoles' colour decode (`cell_facts::srgb_table`).
    srgb_table: wgpu::Buffer,
    map: ConsoleLayer,
    ui: ConsoleLayer,
    /// The map's light, made on the GPU from the game's (`compose.rs`).
    compose: Compose,
    /// The map's solid cells and the solid field made from them (`solid.rs`).
    solid: SolidField,
    /// The sky's shadows of the glyphs (`sky_shadows.rs`).
    sky_shadows: sky_shadows::SkyShadows,
    /// The UI's light: none, one unlit texel and a cell of each plane of light facts.
    unlit: (Texels, [Plane; 3]),
    glyph_params: Uniform,
    /// The free glyphs, one instance each ([`bytes::GLYPH_INSTANCE`] bytes).
    glyph_instances: Growing,
    /// The looks the free glyphs name ([`bytes::GLYPH_LOOK`] bytes a row).
    glyph_looks: Rows,
    sky: Texels,
    /// The free glyphs of the first part: the particles of the layer `over` are drawn after
    /// them.
    glyph_split: u32,
    particles: ParticleLayer,
    /// The fill probe while it runs ([`Frame::measure_fill`]).
    probe: Option<FillProbe>,
    glow_params: Uniform,
    /// The glows, one instance each ([`bytes::GLOW_INSTANCE`] bytes).
    glow_instances: Growing,
    glow_atlas: Texels,
    /// Where the map console is, for the LOS mask of bloom's screen pass (`sight.wgsl`).
    sight_params: Uniform,
    /// One uniform and bind group for each tint a frame has had at most: a uniform can't be
    /// rewritten between two draws of one submission.
    tints: Vec<(Uniform, BindGroup)>,
    /// The last frame's post-processing, its visual time, and its map console's parameters.
    post: Post,
    time: f32,
    map_params: ConsoleParams,
    /// The visual time of the last frame drawn, for the exposure's step: `None` before
    /// the first, after a frame drawn without bloom, and when bloom's targets were made anew.
    drawn: Option<f32>,
    /// Bloom's targets, made when a frame first has bloom or a warp and again when the size
    /// changes.
    bloom: Option<Bloom>,
    /// The screen, made when a frame first has a frost or is kept and again when the size
    /// changes; the frosts' targets, made when a frame first has a frost and again with it.
    screen: Option<Screen>,
    frosts: Option<Frosts>,
    /// The next frame drawn keeps its picture ([`Frame::keep`]), and the one kept.
    keep: bool,
    kept: Option<Kept>,
    /// The output's format, and what the scene's pass draws into when it has more than one
    /// sample a pixel.
    output: TextureFormat,
    samples: Option<Multisampled>,
    /// Whether every scene pipeline is to be made before the next draw: a frame was drawn, or
    /// a run is under way ([`Frame::run`]). Until then a frame makes only those it draws with.
    all: bool,
    /// The multisampling this adapter can draw the scene with, and the one it is drawn with.
    offered: Vec<Multisampling>,
    multisampling: Multisampling,
}

/// What a target starts from: black, black without ink, white, or what is there.
const BLACK: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
const CLEAR: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
const WHITE: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::WHITE);
const KEPT: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Load;

/// A colour attachment that starts from `load`.
fn attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    }
}

/// A pass into `target`, with the frame's group bound.
fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    target: wgpu::RenderPassColorAttachment<'_>,
    frame: &BindGroup,
) -> wgpu::RenderPass<'a> {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(target)],
        ..Default::default()
    });
    pass.set_bind_group(0, frame, &[]);
    pass
}

/// The texture the scene's pass draws into, of several samples a pixel (the frame's
/// [`Multisampling`]); the pass resolves it into its target and keeps none of it. One for a size
/// and a format, made again when either changes, and dropped when the multisampling does.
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
        let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        // Only where the adapter says it saves memory (Apple's GPUs keep it in the tiles alone).
        // Never on the web, where some browsers know neither the usage nor the question.
        if cfg!(not(target_arch = "wasm32"))
            && device.adapter_info().transient_saves_memory == Some(true)
        {
            usage |= wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
        }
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
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            size: [width, height],
            format,
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }

    /// The attachment that draws into `target`, which starts from `load`, through `samples`, or straight into it with one
    /// sample a pixel.
    fn attachment<'a>(
        samples: Option<&'a Self>,
        target: &'a wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) -> wgpu::RenderPassColorAttachment<'a> {
        let Some(samples) = samples else {
            return attachment(target, load);
        };
        let mut color = attachment(&samples.view, load);
        color.resolve_target = Some(target);
        color.ops.store = wgpu::StoreOp::Discard;
        color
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

/// The pixels of a target of `size` whose centres lie in `clip`: the first's column and row, and
/// how many columns and rows.
fn covered(clip: Rect, size: [u32; 2]) -> [u32; 4] {
    let edge = |at: f32, side: u32| ((at - 0.5).ceil().max(0.0) as u32).min(side);
    let [x, y] = [0, 1].map(|i| edge(clip.min[i], size[i]));
    let [right, bottom] = [0, 1].map(|i| edge(clip.max[i], size[i]));
    [x, y, right.saturating_sub(x), bottom.saturating_sub(y)]
}

/// Has the draws after it cover `clip` alone, in a target of `size`. The map's layers share one;
/// what is drawn after them sets its own, so none is cut by another's.
fn clip(pass: &mut wgpu::RenderPass<'_>, clip: Rect, size: [u32; 2]) {
    let [x, y, width, height] = covered(clip, size);
    pass.set_scissor_rect(x, y, width, height);
}

/// Has the draws after it cover the map's grid and two cells round it alone, what its pixels read,
/// in a target of `size` with `texels` a cell, whose cells before the grid are `before`.
fn around(
    pass: &mut wgpu::RenderPass<'_>,
    before: [u32; 2],
    grid: [u32; 2],
    (size, texels): ([u32; 2], u32),
) {
    let first = [0, 1].map(|i| (before[i].saturating_sub(2) * texels).min(size[i]));
    let end = [0, 1].map(|i| ((before[i] + grid[i] + 2) * texels).min(size[i]));
    let [width, height] = [0, 1].map(|i| end[i].saturating_sub(first[i]));
    pass.set_scissor_rect(first[0], first[1], width, height);
}

/// Draws the instances of `buffer` that `part` names (cut to the ones there are), of `stride`
/// bytes each, in order: each a quad, a strip of four vertices its shader makes.
fn quads(
    pass: &mut wgpu::RenderPass<'_>,
    pipeline: &wgpu::RenderPipeline,
    layer: &BindGroup,
    (buffer, stride): (&Growing, usize),
    part: std::ops::Range<u32>,
) {
    let Some(instances) = buffer.slice() else {
        return;
    };
    let count = (buffer.len() / stride as u64) as u32;
    let part = part.start.min(count)..part.end.min(count);
    if part.is_empty() {
        return;
    }
    pass.set_pipeline(pipeline);
    pass.set_bind_group(1, layer, &[]);
    pass.set_vertex_buffer(0, instances);
    pass.draw(0..4, part);
}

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
        let anims = bytes::anims(&[GridAnim::default(); GRID_ANIMS]);
        Self {
            gpu: gpu.clone(),
            frame_params,
            frame_group,
            groups: None,
            crisp: Texels::new(device, "atlas", TextureFormat::R8Unorm),
            smooth: Texels::new(device, "smooth atlas", TextureFormat::R8Unorm),
            sdf: Texels::new(device, "atlas distances", TextureFormat::R8Unorm),
            anim_table: Uniform::new(device, "animations", &anims),
            srgb_table: cell_facts::srgb_table(device),
            map: ConsoleLayer::new(device),
            ui: ConsoleLayer::new(device),
            compose: Compose::new(device),
            solid: SolidField::new(device),
            sky_shadows: sky_shadows::SkyShadows::new(device),
            unlit: (
                Texels::new(device, "no light", pipelines::LIGHT_FORMAT),
                [
                    Plane::new::<u32>(device, "no light flags"),
                    Plane::new::<LightFacts>(device, "no light facts"),
                    Plane::new::<[u32; 4]>(device, "no light reach"),
                ],
            ),
            glyph_params: Uniform::new(
                device,
                "glyphs",
                &bytes::glyphs(&Default::default(), &Default::default()),
            ),
            glyph_instances: Growing::new("glyph instances", wgpu::BufferUsages::VERTEX),
            glyph_looks: Rows::new(device, "glyph looks", bytes::GLYPH_LOOK),
            sky: Texels::new(device, "sky", TextureFormat::R8Unorm),
            glyph_split: 0,
            particles: ParticleLayer::new(gpu),
            probe: None,
            glow_params: Uniform::new(
                device,
                "glow",
                &bytes::glow(&Default::default(), &Default::default()),
            ),
            glow_instances: Growing::new("glow instances", wgpu::BufferUsages::VERTEX),
            glow_atlas: Texels::new(device, "glow atlas", TextureFormat::Rgba8Unorm),
            sight_params: Uniform::new(device, "sight", &bytes::sight(&Default::default())),
            tints: Vec::new(),
            post: Post::default(),
            time: 0.0,
            map_params: ConsoleParams::default(),
            drawn: None,
            bloom: None,
            screen: None,
            frosts: None,
            keep: false,
            kept: None,
            output,
            samples: None,
            all: false,
            offered,
            multisampling,
            sampler,
            pipelines,
        }
    }

    /// The adapter, with the multisampling the renderer can draw the scene with on it: what a
    /// host tells the client ([`InputEvent::Gpu`](ascmearc_engine::InputEvent::Gpu)).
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
        if self.keep
            && let Some(Picture { params, .. }) = &frame.picture
        {
            // The frame to keep was never drawn (a hidden window, a capture of a later one):
            // drawn now, for its picture alone.
            let size = [0, 1].map(|i| ((params.texel[i] * params.span[i]).round() as u32).max(1));
            let used = wgpu::TextureUsages::empty();
            let unseen = bloom::texture(&self.gpu, "unseen", size, self.output, used);
            self.draw(&bloom::view(&unseen), size);
        }
        let gpu = &self.gpu;
        // Something a bind group names was made anew.
        let mut made = false;
        if let Some(atlas) = frame.atlas.take() {
            made |= self.crisp.set(gpu, atlas.crisp.size, &atlas.crisp.pixels);
            made |= (self.smooth).set(gpu, atlas.smooth.size, &atlas.smooth.pixels);
            made |= self.sdf.set(gpu, atlas.sdf.size, &atlas.sdf.pixels);
            self.sky_shadows.atlas_changed();
        }
        if let Some(anims) = frame.anims.take() {
            self.anim_table.write(gpu, &bytes::anims(&anims));
        }
        for (map, layer, console) in [
            (true, &mut self.map, &mut frame.map),
            (false, &mut self.ui, &mut frame.ui),
        ] {
            layer.params.write(gpu, &bytes::console(&console.params));
            if let Some(cells) = console.cells.take() {
                made |= layer.cells.set(gpu, cells.size, &cell_facts::draw(&cells));
                let words = cells.shiny.as_flattened().iter();
                let shiny: Vec<u8> = words.flat_map(|w| w.to_ne_bytes()).collect();
                layer.shiny.set(gpu, &shiny);
                self.sky_shadows.stale |= map;
            }
        }
        if let Some(light) = frame.light.take() {
            made |= self.compose.take(gpu, &light);
        }
        made |= (self.compose).params(gpu, &frame.light_params);

        if let Some(solid) = frame.solid.take() {
            self.sky_shadows.stale = true;
            made |= self.solid.take(gpu, &solid);
            self.sky_shadows.casters = self.solid.cells.size.iter().product();
        }
        let map = &frame.map.params;
        (self.solid).place(gpu, map);
        let sky = &frame.light_params.sky;
        let on = frame.light_params.shadows.is_some();
        (self.sky_shadows).take(sky, on, map);
        (self.sight_params).write(gpu, &bytes::sight(map));
        self.map_params = *map;

        let burn = &mut frame.burn;
        self.map.burn.write(gpu, &bytes::burn(&burn.params));
        let dabs = burn.params.dabs.ceil() as u32;
        self.map.dabs = if burn.params.on { dabs } else { 0 };
        if let Some(field) = burn.field.take() {
            self.map.burning.set(gpu, &bytes::burning(&field));
            made |= (self.map.burn_field).set(gpu, field.size, &field.texels);
        }

        let glow = &mut frame.glow;
        self.glow_params.write(gpu, &bytes::glow(&glow.params, map));
        if let Some(atlas) = glow.atlas.take() {
            made |= self.glow_atlas.set(gpu, atlas.size, &atlas.pixels);
        }
        if let Some(instances) = glow.instances.take() {
            (self.glow_instances).set(gpu, &bytes::glow_instances(&instances));
        }

        made |= self.particles.take(gpu, &mut frame.particles, map);

        let glyphs = &mut frame.glyphs;
        self.glyph_split = glyphs.split;
        self.glyph_params
            .write(gpu, &bytes::glyphs(&glyphs.params, map));
        if let Some(sky) = glyphs.sky.take() {
            made |= self.sky.set(gpu, sky.size, &sky.pixels);
        }
        if let Some(instances) = glyphs.instances.take() {
            (self.glyph_instances).set(gpu, &bytes::glyph_instances(&instances));
        }
        // The title's dabs outnumber a run's free glyphs many times over.
        self.glyph_instances.settle(gpu);
        if let Some(looks) = glyphs.looks.take() {
            made |= self.glyph_looks.set(gpu, &bytes::glyph_looks(&looks));
        }
        if made {
            self.groups = None;
        }

        self.keep = frame.keep;
        if let Some(picture) = &mut frame.picture {
            // None kept (the graphics were lost): bare paper.
            let kept = self.kept.get_or_insert_with(|| Kept::new(gpu, [1, 1]));
            kept.take(gpu, &self.pipelines, &self.sampler, picture);
        } else {
            self.kept = None;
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
        self.time = frame.time;
        self.all |= frame.run;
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
        self.pipelines.resample(samples);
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
            lit: self.compose.lit(),
            map: self.map_params,
            hdr: self.post.bloom,
            output: self.output,
            samples: self.multisampling.samples(),
        };
        self.probe = Some(FillProbe::new(&self.gpu, inputs));
    }

    /// Steps the fill probe a frame's `dt` after the last step, if it runs: a host calls it
    /// once a tick, drawn or not. Its answer when it has one, for the client's input
    /// ([`InputEvent::FillMeasured`](ascmearc_engine::InputEvent::FillMeasured)).
    pub fn fill_measured(&mut self, dt: std::time::Duration) -> Option<Option<f32>> {
        let probe = self.probe.as_mut()?;
        let pipeline = (self.pipelines).scene(Layer::Particles, LightMode::Basic, probe.hdr());
        let answer = probe.step(&self.gpu, pipeline, dt);
        if answer.is_some() {
            self.probe = None;
        }
        answer
    }

    /// Every bind group of [`Groups`], naming what there is now.
    fn bind(&self) -> Groups {
        let (device, pipelines) = (&self.gpu.device, &self.pipelines);
        let (crisp, smooth, sampler) = (&self.crisp, &self.smooth, &self.sampler);
        let sampler = || wgpu::BindingResource::Sampler(sampler);
        let lit = self.compose.lit();
        // The UI has no light: unlit, and the map's table, which nothing of it reads.
        let (light, [flags, cells, reach]) = &self.unlit;
        let unlit = Lit {
            light,
            flags,
            cells,
            reach,
            ..lit
        };
        let console = |layer: &ConsoleLayer, lit: Lit<'_>| {
            let mut entries = vec![
                (0, layer.params.binding()),
                (1, view(crisp)),
                (2, view(smooth)),
                (3, sampler()),
                (4, self.anim_table.binding()),
                (5, layer.burn.binding()),
                (6, view(&layer.burn_field)),
                (7, view(&self.sdf)),
                (12, view(&self.compose.taken)),
                (13, view(&self.solid.field)),
                (14, self.solid.cells.binding()),
                (15, layer.cells.binding()),
                (16, view(&self.sky_shadows.buffer)),
                (19, self.srgb_table.as_entire_binding()),
            ];
            entries.extend(lit.bindings());
            group_at(device, &pipelines.console_layout, &entries)
        };
        let glyphs = {
            let mut entries = vec![
                (0, self.glyph_params.binding()),
                (1, view(crisp)),
                (2, view(smooth)),
                (3, sampler()),
                (4, view(&self.sky)),
                (5, view(&self.sdf)),
                (6, self.glyph_looks.buffer.as_entire_binding()),
                (12, view(&self.compose.taken)),
                (13, view(&self.solid.field)),
                (14, self.solid.cells.binding()),
                (15, self.map.cells.binding()),
                (16, view(&self.sky_shadows.buffer)),
            ];
            entries.extend(lit.bindings());
            group_at(device, &pipelines.glyphs_layout, &entries)
        };
        let glow = [
            (0, self.glow_params.binding()),
            (1, view(&self.glow_atlas)),
            (2, sampler()),
            (9, self.compose.flags.binding()),
        ];
        let (layout, solid) = (&pipelines.particles_layout, &self.solid);
        let particles = (self.particles).group(device, layout, smooth, &self.sampler, lit, solid);
        Groups {
            map: console(&self.map, lit),
            ui: console(&self.ui, unlit),
            glyphs,
            particles,
            sight: group(
                device,
                &pipelines.sight_layout,
                &[self.sight_params.binding(), self.compose.flags.binding()],
            ),
            glow: group_at(device, &pipelines.glow_layout, &glow),
            compose: self.compose.groups(device, pipelines),
            solid: self.solid.groups(device, pipelines),
            sky_shadows: self.sky_shadows.groups(
                device,
                pipelines,
                [smooth, &self.sdf],
                &self.sampler,
                [&self.solid.cells, &self.map.cells],
                &self.compose,
            ),
        }
    }

    /// Draws what was last taken into `target`, a view of `size` framebuffer pixels in the
    /// format the renderer was made for. A host draws nothing before it has told the client
    /// the surface's size (`frontend/layers.rs`): the frames before that have nothing laid out.
    pub fn draw(&mut self, target: &wgpu::TextureView, size: [u32; 2]) {
        if std::mem::replace(&mut self.all, true) {
            self.pipelines.build();
        }
        let screen = size.map(|side| side as f32);
        (self.frame_params).write(&self.gpu, &bytes::frame(screen, self.time));
        if (self.sky_shadows).resize(&self.gpu.device, size, &self.smooth) || self.groups.is_none()
        {
            self.groups = Some(self.bind());
        }
        let bloom = self.post.bloom;
        let warp = self.post.warp.as_ref();
        // The scene in a texture of its own, and the screen pass from it.
        let composited = bloom || warp.is_some();
        if composited && self.bloom.as_ref().is_none_or(|b| b.size() != size) {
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
        if let Some(made) = self.bloom.as_mut().filter(|_| composited) {
            made.write(&self.gpu, bloom, self.map_params.cell_size[1], rates, warp);
        }
        let composited = self.bloom.as_ref().filter(|_| composited);
        let frosted = !self.post.frosts.is_empty();
        let read_back = frosted || self.keep;
        if read_back && self.screen.as_ref().is_none_or(|s| s.size() != size) {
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
        let screen = self.screen.as_ref().filter(|_| read_back);
        // Glow off, no warp, and nothing read back: everything straight into the output.
        let hdr = composited.is_some() || screen.is_some();
        let format = if hdr {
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
        let Some(groups) = &self.groups else {
            return;
        };

        let mut encoder =
            (self.gpu.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let (gpu, frame) = (&self.gpu, &self.frame_group);
        let pipelines = &self.pipelines;
        let light = &groups.compose;
        let relit = (self.compose).run(pipelines, &mut encoder, frame, light, self.time);
        (self.solid).run(pipelines, &mut encoder, frame, &groups.solid);
        let shadows = &groups.sky_shadows;
        (self.sky_shadows).run(gpu, pipelines, &mut encoder, frame, shadows, relit);
        {
            let scene = match (composited, screen) {
                (Some(bloom), _) => &bloom.scene,
                (None, Some(screen)) => &screen.view,
                (None, None) => target,
            };
            let scene = Multisampled::attachment(samples, scene, if hdr { CLEAR } else { BLACK });
            let mut pass = begin(&mut encoder, "scene", scene, frame);
            let mode = self.compose.mode;
            let pipeline = |layer| pipelines.scene(layer, mode, hdr);
            let (glow, glows) = (&groups.glow, (&self.glow_instances, bytes::GLOW_INSTANCE));
            let (min, max) = (self.map_params.clip_min, self.map_params.clip_max);
            clip(&mut pass, Rect { min, max }, size);
            cover(&mut pass, pipeline(Layer::Console), &groups.map);
            // The map's painted highlights over it, a quad a shiny cell; flat light has none.
            if mode != LightMode::Flat
                && let Some(shiny) = self.map.shiny.slice()
            {
                pass.set_pipeline(pipeline(Layer::Sheens));
                pass.set_vertex_buffer(0, shiny);
                pass.draw(0..4, 0..(self.map.shiny.len() / 8) as u32);
            }
            quads(&mut pass, pipeline(Layer::Halos), glow, glows, 0..u32::MAX);
            // The particles about the free glyphs' first part: the layer `under` beneath it
            // (and so beneath the creatures), the layer `over` above it and under the rest.
            let (glyph, particle) = (pipeline(Layer::Glyphs), pipeline(Layer::Particles));
            let glyphs = &groups.glyphs;
            let instances = (&self.glyph_instances, bytes::GLYPH_INSTANCE);
            let (specks, split) = (&groups.particles, self.glyph_split);
            if let Some(picture) = self.kept.as_ref().and_then(|k| k.group.as_ref()) {
                // The kept picture between the two parts, each with its particles over it.
                quads(&mut pass, glyph, glyphs, instances, 0..split);
                (self.particles).draw(&mut pass, particle, specks, false);
                cover(&mut pass, pipeline(Layer::Picture), picture);
                quads(&mut pass, glyph, glyphs, instances, split..u32::MAX);
                (self.particles).draw(&mut pass, particle, specks, true);
            } else {
                (self.particles).draw(&mut pass, particle, specks, false);
                quads(&mut pass, glyph, glyphs, instances, 0..split);
                (self.particles).draw(&mut pass, particle, specks, true);
                // The fire's flames under the glyphs of the second part, a draw for each cell's
                // first dab, second, and so on.
                if let Some(cells) = self.map.burning.slice().filter(|_| self.map.dabs > 0) {
                    pass.set_pipeline(pipeline(Layer::Dabs));
                    pass.set_bind_group(1, &groups.map, &[]);
                    pass.set_vertex_buffer(0, cells);
                    for k in 0..self.map.dabs {
                        pass.draw(4 * k..4 * k + 4, 0..(self.map.burning.len() / 8) as u32);
                    }
                }
                quads(&mut pass, glyph, glyphs, instances, split..u32::MAX);
            }
            if self.keep {
                quads(
                    &mut pass,
                    pipeline(Layer::Ink),
                    glyphs,
                    instances,
                    0..u32::MAX,
                );
            }
            quads(&mut pass, pipeline(Layer::Glints), glow, glows, 0..u32::MAX);
            for ((_, tint), at) in self.tints.iter().zip(&self.post.tints) {
                clip(&mut pass, at.clip, size);
                cover(&mut pass, pipeline(Layer::Tint), tint);
            }
            if !hdr {
                pass.set_scissor_rect(0, 0, size[0], size[1]);
                let ui = pipelines.scene(Layer::Console, LightMode::Basic, hdr);
                cover(&mut pass, ui, &groups.ui);
            }
        }
        if let Some(made) = composited.filter(|_| bloom) {
            made.run(pipelines, &mut encoder, frame);
        }
        if let Some(screen) = screen {
            if let Some(bloom) = composited {
                let target = attachment(&screen.view, BLACK);
                let mut pass = begin(&mut encoder, "bloom to screen", target, frame);
                pass.set_bind_group(2, &groups.sight, &[]);
                cover(
                    &mut pass,
                    &pipelines.composite_screen,
                    &bloom.composite.group,
                );
            }
            if std::mem::take(&mut self.keep) {
                let kept = Kept::new(&self.gpu, size);
                let (from, to) = (screen.view.texture(), &kept.texture);
                encoder.copy_texture_to_texture(
                    from.as_image_copy(),
                    to.as_image_copy(),
                    to.size(),
                );
                self.kept = Some(kept);
                // The exposure is in the picture: the next frame's starts anew.
                self.drawn = None;
            }
            if let Some(frosts) = self.frosts.as_mut().filter(|_| frosted) {
                frosts.run(
                    &self.gpu,
                    pipelines,
                    &self.sampler,
                    &mut encoder,
                    frame,
                    &self.post.frosts,
                    self.map_params.cell_size[1],
                );
            }
        }
        if hdr {
            // The UI over it all, and out of it: the exposure dims none of it, no halo is drawn
            // from it, and no frost blurs it.
            let mut pass = begin(&mut encoder, "output", attachment(target, BLACK), frame);
            if let Some(screen) = screen {
                cover(&mut pass, &pipelines.present, &screen.present.group);
            } else if let Some(bloom) = composited {
                pass.set_bind_group(2, &groups.sight, &[]);
                cover(&mut pass, &pipelines.composite, &bloom.composite.group);
            }
            cover(&mut pass, &pipelines.ui, &groups.ui);
        }
        self.gpu.queue.submit([encoder.finish()]);
    }
}
