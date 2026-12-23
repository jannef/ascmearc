//! The bind group layouts and the render pipelines, built when the renderer is made but the
//! scene's: each of those when a frame first draws with it, and the rest before the second frame
//! or a run's first ([`Pipelines::build`], `Frame::run`). The title's first frame waits only for its
//! own (on software WebGPU each takes a while, all of them tens of seconds), and a run's frames
//! find every one made. There is no shader cache of our own.
//!
//! **The layouts are fixed.** Group 0 is the frame's (`frame.wgsl`: the screen's size and the
//! time), the same for every pipeline. Group 1 is the layer's own: its parameters at binding 0
//! and its textures after them, at the numbers its shader's `@binding`s name. Each entry is
//! visible only to the stages that read it (Metal binds an entry once a stage it is visible to,
//! at every bind group set); `shaders.rs`'s tests check every layout against its shaders.
//!
//! **The scene's pipelines are a table** ([`Pipelines::scene`]): a [`Layer`] is a row, with its
//! recipe in one match. Each is built for the output's format, and for [`HDR_FORMAT`], which the
//! scene is drawn into when bloom is on; both at the frame's multisampling's samples a pixel (made
//! anew when it changes: [`Pipelines::resample`]). The lit ones are built again for dynamic light,
//! with `lighting.wgsl`'s `REAL_LIGHTS` set, and the console for flat light.

use super::bytes::{GLOW_INSTANCE, GLYPH_INSTANCE};
use super::shaders;
use ascmearc_engine::LightMode;
use std::cell::OnceCell;
use wgpu::{
    BindGroupLayout, BindGroupLayoutEntry, BindingType, ComputePipeline, RenderPipeline,
    ShaderStages, TextureFormat,
};

/// A free glyph's attributes, by shader location (`free_glyph.wgsl`'s `Instance`), as
/// `bytes.rs::glyph_instances` writes them.
pub(super) const GLYPH_ATTRIBUTES: [wgpu::VertexAttribute; 13] = wgpu::vertex_attr_array![
    0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4, 4 => Uint32x4,
    5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Uint32x2, 9 => Float32x3, 10 => Uint32x4,
    11 => Float32x4, 12 => Float32x2,
];

/// The scene's format when bloom is on: linear colour, with room past 1.
pub(super) const HDR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// The exposure's one-texel state (`exposure.rs`), in full floats: in half floats a slow step
/// near 1 (a fraction of 0.0005) rounds to no step, and the exposure stuck short of 1.
pub(super) const EXPOSURE_FORMAT: TextureFormat = TextureFormat::Rgba32Float;

/// A layer of the scene: a row of the table of its pipelines ([`Pipelines::scene`]).
#[derive(Clone, Copy, Debug)]
pub(super) enum Layer {
    /// The console: the map's, and in basic light the UI's.
    Console,
    /// The map's painted highlights, a quad a shiny cell over its console (`console.wgsl`'s
    /// `sheen_vertex`); flat light draws none.
    Sheens,
    /// The fire's flames, dabs over the map (`burn.wgsl`'s `dab_vertex`).
    Dabs,
    Glyphs,
    /// The glow's halos under the free glyphs, and its glints over them.
    Halos,
    Glints,
    Particles,
    Tint,
    /// The kept picture (`picture.rs`), and the free glyphs' ink for it.
    Picture,
    Ink,
}

const LAYERS: [Layer; 10] = [
    Layer::Console,
    Layer::Sheens,
    Layer::Dabs,
    Layer::Glyphs,
    Layer::Halos,
    Layer::Glints,
    Layer::Particles,
    Layer::Tint,
    Layer::Picture,
    Layer::Ink,
];
/// In the order the pipelines are made, which counts ([`Pipelines::new`]).
const LIGHTS: [LightMode; 3] = [LightMode::Basic, LightMode::Dynamic, LightMode::Flat];

/// The scene's pipelines, by layer, light, and whether into [`HDR_FORMAT`]: each built the first
/// time it is asked for.
type Scenes = [[[OnceCell<RenderPipeline>; 2]; LIGHTS.len()]; LAYERS.len()];

#[derive(Debug)]
pub(super) struct Pipelines {
    pub frame_layout: BindGroupLayout,
    pub console_layout: BindGroupLayout,
    pub glyphs_layout: BindGroupLayout,
    pub glow_layout: BindGroupLayout,
    pub particles_layout: BindGroupLayout,
    pub tint_layout: BindGroupLayout,
    pub picture_layout: BindGroupLayout,
    pub bloom_layout: BindGroupLayout,
    pub halo_layout: BindGroupLayout,
    /// Bloom's screen pass's third group: the LOS mask (`sight.wgsl`).
    pub sight_layout: BindGroupLayout,
    pub frost_layout: BindGroupLayout,
    pub modulate_layout: BindGroupLayout,
    pub compose_layout: BindGroupLayout,
    /// The compose pass's two draws (`compose_light.wgsl`): the lights' modulation, and the
    /// map's light.
    pub modulate: RenderPipeline,
    pub compose: RenderPipeline,
    pub compose_sky: RenderPipeline,
    /// The solid field's passes (`solid.wgsl`): the air spread over the cells, and the field.
    pub air_layout: BindGroupLayout,
    pub air: RenderPipeline,
    pub solid_layout: BindGroupLayout,
    pub solid: RenderPipeline,
    /// The sky's shadows' passes (`sky_shadow.wgsl`): the profiles, and the casters' quads.
    pub sky_profile_layout: BindGroupLayout,
    pub sky_profile: RenderPipeline,
    pub sky_shadow_layout: BindGroupLayout,
    pub sky_shadow: RenderPipeline,
    pub drop_shadow: RenderPipeline,
    /// The scene's pipelines, and what they are built from: their shaders, the output's format,
    /// and the scene's samples a pixel.
    scenes: Scenes,
    modules: SceneModules,
    device: wgpu::Device,
    output: TextureFormat,
    samples: u32,
    /// Bloom's compute steps into the smaller targets, and its passes: the exposure, the screen
    /// pass, into the output and into the screen (`screen.rs`), and the screen into the output.
    pub bright: ComputePipeline,
    pub blur: ComputePipeline,
    pub reduce: ComputePipeline,
    pub adapt: RenderPipeline,
    pub composite: RenderPipeline,
    pub composite_screen: RenderPipeline,
    pub present: RenderPipeline,
    /// The UI console over the screen pass's result in the output, at one sample a pixel (a
    /// triangle over the screen gains nothing from more): nothing of bloom touches it.
    pub ui: RenderPipeline,
    /// A frost over the screen, under the UI, at one sample a pixel as the UI is.
    pub frost: RenderPipeline,
}

/// The map's light, one texel a cell: the compose pass's target, full floats (light is far
/// above 1 by a spell, and the cells' steps must not show).
pub(super) const LIGHT_FORMAT: TextureFormat = TextureFormat::Rgba32Float;
/// The solid field (`solid.rs`): the solid's share (red), the air's density (green), the
/// heat haze (blue), and the solid's share more widely (alpha), each 0 to 1, read filtered.
pub(super) const SOLID_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// The air on each cell and the heat haze over it (`solid.rs`), 0 to 1 in the steps the
/// client's air and heat came in.
pub(super) const AIR_FORMAT: TextureFormat = TextureFormat::Rg8Unorm;

/// The glyphs' profiles along the sun's way (`sky_shadows.rs`): where a strip's ink starts and
/// ends, in cells.
pub(super) const SKY_PROFILE_FORMAT: TextureFormat = TextureFormat::Rg16Float;

/// The glyphs' shadows: the share of the light kept under the sky's shadows, each channel's,
/// and under the drop shadows, each blended to the least.
pub(super) const SKY_SHADOW_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// The lights' modulation, one texel a light.
pub(super) const MODS_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

const V: ShaderStages = ShaderStages::VERTEX;
const F: ShaderStages = ShaderStages::FRAGMENT;
const VF: ShaderStages = ShaderStages::VERTEX_FRAGMENT;
const C: ShaderStages = ShaderStages::COMPUTE;
const FC: ShaderStages = F.union(C);

const fn entry(binding: u32, visibility: ShaderStages, ty: BindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

const fn uniform(binding: u32, stages: ShaderStages) -> BindGroupLayoutEntry {
    entry(
        binding,
        stages,
        BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

/// A storage buffer the shaders read: a table of rows, or a plane of cell facts.
const fn rows(binding: u32, stages: ShaderStages) -> BindGroupLayoutEntry {
    entry(
        binding,
        stages,
        BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

const fn texture(
    binding: u32,
    stages: ShaderStages,
    sample_type: wgpu::TextureSampleType,
) -> BindGroupLayoutEntry {
    entry(
        binding,
        stages,
        BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    )
}

/// A texture read by texel (`textureLoad`): coverage, colours, light.
const fn texels(binding: u32, stages: ShaderStages) -> BindGroupLayoutEntry {
    let filterable = false;
    texture(
        binding,
        stages,
        wgpu::TextureSampleType::Float { filterable },
    )
}

/// A texture read through a filtering sampler.
const fn filtered(binding: u32, stages: ShaderStages) -> BindGroupLayoutEntry {
    let filterable = true;
    texture(
        binding,
        stages,
        wgpu::TextureSampleType::Float { filterable },
    )
}

const fn sampler(binding: u32, stages: ShaderStages) -> BindGroupLayoutEntry {
    entry(
        binding,
        stages,
        BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    )
}

/// Group 0, `frame.wgsl`: the frame's parameters.
pub(super) const FRAME_ENTRIES: &[BindGroupLayoutEntry] = &[uniform(0, VF)];

/// `console.wgsl` with `lighting.wgsl` and `burn.wgsl`; the painted highlights' vertex stage
/// reads some of it. From 8 on, the bindings every layer lit by the map shares (`lighting.wgsl`,
/// `light_table.wgsl`, `cell_facts.wgsl`).
pub(super) const CONSOLE_ENTRIES: &[BindGroupLayoutEntry] = &[
    uniform(0, VF),
    texels(1, F),
    filtered(2, F),
    sampler(3, VF),
    uniform(4, VF),
    uniform(5, VF),
    texels(6, VF),
    filtered(7, VF),
    texels(8, VF),
    rows(9, VF),
    texels(10, VF),
    rows(11, VF),
    texels(12, VF),
    filtered(13, F),
    rows(14, VF),
    rows(15, VF),
    texels(16, VF),
    rows(18, V),
    rows(19, VF),
    rows(20, VF),
];

/// `sky_shadow.wgsl`'s profiles.
pub(super) const SKY_PROFILE_ENTRIES: &[BindGroupLayoutEntry] =
    &[uniform(0, F), filtered(1, F), sampler(2, F)];

/// `sky_shadow.wgsl`'s quads, with the cells' light flags, solid facts, and drawing facts.
pub(super) const SKY_SHADOW_ENTRIES: &[BindGroupLayoutEntry] = &[
    uniform(0, VF),
    texels(1, VF),
    texels(2, F),
    texels(3, F),
    filtered(4, F),
    sampler(5, F),
    rows(9, F),
    rows(14, VF),
    rows(15, VF),
];

/// `solid.wgsl`: the field's; the air's pass takes the first two.
pub(super) const SOLID_ENTRIES: &[BindGroupLayoutEntry] =
    &[uniform(0, F), rows(14, F), texels(1, F)];

/// `free_glyph.wgsl` with `lighting.wgsl`: a glyph is lit in the vertex stage.
pub(super) const GLYPHS_ENTRIES: &[BindGroupLayoutEntry] = &[
    uniform(0, VF),
    texels(1, F),
    filtered(2, F),
    sampler(3, VF),
    texels(4, F),
    filtered(5, VF),
    rows(6, V),
    texels(8, V),
    rows(9, V),
    texels(10, V),
    rows(11, VF),
    texels(12, V),
    filtered(13, V),
    rows(14, V),
    rows(15, V),
    texels(16, V),
    rows(18, V),
    rows(20, V),
];

/// `glow.wgsl`.
pub(super) const GLOW_ENTRIES: &[BindGroupLayoutEntry] =
    &[uniform(0, VF), filtered(1, F), sampler(2, F), rows(9, F)];

/// `particles.wgsl` with `lighting.wgsl`: a particle is placed and lit in the vertex stage, and
/// kept off the walls by the solid field.
pub(super) const PARTICLES_ENTRIES: &[BindGroupLayoutEntry] = &[
    uniform(0, VF),
    rows(1, V),
    rows(2, V),
    rows(3, V),
    filtered(4, F),
    sampler(5, F),
    texels(8, V),
    rows(9, V),
    texels(10, V),
    rows(11, V),
    filtered(13, F),
    rows(14, F),
    rows(17, VF),
    // The rest of the light facts, which `Lit` binds for every layer lit by the map.
    rows(18, ShaderStages::NONE),
    rows(20, V),
];

/// `compose_light.wgsl::modulate` with `light_table.wgsl`.
pub(super) const MODULATE_ENTRIES: &[BindGroupLayoutEntry] = &[uniform(0, F), rows(11, F)];

/// `compose_light.wgsl::compose` with `light_table.wgsl`.
pub(super) const COMPOSE_ENTRIES: &[BindGroupLayoutEntry] = &[
    uniform(0, F),
    rows(1, F),
    rows(9, F),
    texels(10, F),
    rows(11, F),
    rows(18, F),
    rows(20, F),
];

/// `tint.wgsl`.
pub(super) const TINT_ENTRIES: &[BindGroupLayoutEntry] = &[uniform(0, F)];

/// `picture.wgsl`.
pub(super) const PICTURE_ENTRIES: &[BindGroupLayoutEntry] =
    &[uniform(0, F), filtered(1, F), sampler(2, F), texels(3, F)];

/// `bloom.wgsl`.
pub(super) const BLOOM_ENTRIES: &[BindGroupLayoutEntry] = &[
    uniform(0, FC),
    texels(1, FC),
    filtered(2, FC),
    sampler(3, FC),
    filtered(4, F),
    texels(5, F),
];

/// The target of a compute step of `bloom.wgsl`, group 2.
pub(super) const HALO_ENTRIES: &[BindGroupLayoutEntry] = &[entry(
    0,
    C,
    BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: HDR_FORMAT,
        view_dimension: wgpu::TextureViewDimension::D2,
    },
)];

/// `sight.wgsl` in bloom's screen pass (`composite`), group 2.
pub(super) const SIGHT_ENTRIES: &[BindGroupLayoutEntry] = &[uniform(0, F), rows(1, F)];

/// `frost.wgsl`.
pub(super) const FROST_ENTRIES: &[BindGroupLayoutEntry] =
    &[uniform(0, F), filtered(1, F), sampler(2, F)];

/// A pipeline: its layer's layout (and a third group's, bloom's screen pass's LOS mask), its
/// shader and the shader's two entry points (vertex, fragment), its vertices, the shader's
/// constants, and its target's format, blending, and samples a pixel.
struct Recipe<'a> {
    label: &'a str,
    layer: &'a BindGroupLayout,
    after: Option<&'a BindGroupLayout>,
    module: &'a wgpu::ShaderModule,
    entries: [&'a str; 2],
    buffer: Option<wgpu::VertexBufferLayout<'a>>,
    topology: wgpu::PrimitiveTopology,
    constants: &'a [(&'a str, f64)],
    format: TextureFormat,
    blend: Option<wgpu::BlendState>,
    write_mask: wgpu::ColorWrites,
    count: u32,
}

impl<'a> Recipe<'a> {
    /// A triangle over the whole target, which it replaces, at one sample a pixel.
    fn cover(
        label: &'a str,
        layer: &'a BindGroupLayout,
        module: &'a wgpu::ShaderModule,
        fragment: &'a str,
        format: TextureFormat,
    ) -> Self {
        Self {
            label,
            layer,
            after: None,
            module,
            entries: ["fullscreen", fragment],
            buffer: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            constants: &[],
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
            count: 1,
        }
    }

    /// Quads instead, each a strip of four vertices.
    fn quads(self, entries: [&'a str; 2], buffer: Option<wgpu::VertexBufferLayout<'a>>) -> Self {
        Self {
            entries,
            buffer,
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..self
        }
    }

    /// Over what is there, in straight alpha.
    fn over(self) -> Self {
        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        Self { blend, ..self }
    }

    fn build(self, device: &wgpu::Device, frame_layout: &BindGroupLayout) -> RenderPipeline {
        let Self {
            label,
            layer,
            after,
            module,
            entries,
            buffer,
            topology,
            constants,
            format,
            blend,
            write_mask,
            count,
        } = self;
        let options = || wgpu::PipelineCompilationOptions {
            constants,
            ..Default::default()
        };
        let buffers: Vec<_> = buffer.map(Some).into_iter().collect();
        let groups = [Some(frame_layout), Some(layer), after];
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &groups[..2 + usize::from(after.is_some())],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(entries[0]),
                compilation_options: options(),
                buffers: &buffers,
            },
            // The layers are flat and drawn in order: no culling, no depth.
            primitive: wgpu::PrimitiveState {
                topology,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entries[1]),
                compilation_options: options(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// The scene's shaders, compiled once.
#[derive(Debug)]
struct SceneModules {
    console: wgpu::ShaderModule,
    glyphs: wgpu::ShaderModule,
    glow: wgpu::ShaderModule,
    particles: wgpu::ShaderModule,
    tint: wgpu::ShaderModule,
    picture: wgpu::ShaderModule,
}

/// The vertex buffer of a layer of instances, `stride` bytes each.
fn instances(stride: usize, attributes: &[wgpu::VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: stride as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes,
    }
}

const GLOW_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x2, 1 => Float32x4, 2 => Float32x4, 3 => Uint32,
];
const SHINY_ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Uint16x4];

impl Pipelines {
    /// Compiles the shaders and builds every pipeline but the scene's, which are for an output of
    /// format `output`, at `samples` a pixel.
    ///
    /// The order they are made in, here and in [`LIGHTS`], is a measured one: another cost about
    /// 1 µs a frame on the GPU (#4094), the cause unknown. Measure before changing it.
    pub(super) fn new(device: &wgpu::Device, output: TextureFormat, samples: u32) -> Self {
        let layout = |label: &str, entries: &[BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let frame_layout = layout("frame", FRAME_ENTRIES);
        let console_layout = layout("console", CONSOLE_ENTRIES);
        let glyphs_layout = layout("free glyphs", GLYPHS_ENTRIES);
        let glow_layout = layout("glow", GLOW_ENTRIES);
        let particles_layout = layout("particles", PARTICLES_ENTRIES);
        let tint_layout = layout("tint", TINT_ENTRIES);
        let picture_layout = layout("picture", PICTURE_ENTRIES);
        let bloom_layout = layout("bloom", BLOOM_ENTRIES);
        let halo_layout = layout("halo", HALO_ENTRIES);
        let sight_layout = layout("sight", SIGHT_ENTRIES);
        let frost_layout = layout("frost", FROST_ENTRIES);
        let modulate_layout = layout("light modulation", MODULATE_ENTRIES);
        let compose_layout = layout("light compose", COMPOSE_ENTRIES);
        let air_layout = layout("air cells", &SOLID_ENTRIES[..2]);
        let solid_layout = layout("solid field", SOLID_ENTRIES);
        let sky_profile_layout = layout("sky shadow profiles", SKY_PROFILE_ENTRIES);
        let sky_shadow_layout = layout("sky shadows", SKY_SHADOW_ENTRIES);

        let module = |label: &str, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let modules = SceneModules {
            console: module("console", shaders::console()),
            glyphs: module("free glyphs", shaders::free_glyph()),
            glow: module("glow", shaders::glow()),
            particles: module("particles", shaders::particles()),
            tint: module("tint", shaders::tint()),
            picture: module("picture", shaders::picture()),
        };
        let bloom = module("bloom", shaders::bloom());
        let frost = module("frost", shaders::frost());
        let light = module("compose light", shaders::compose_light());
        let field = module("solid field", shaders::solid());
        let sky = module("sky shadows", shaders::sky_shadow());
        let halo_steps = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("halo"),
            bind_group_layouts: &[Some(&frame_layout), Some(&bloom_layout), Some(&halo_layout)],
            immediate_size: 0,
        });
        let step = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&halo_steps),
                module: &bloom,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let build = |recipe: Recipe<'_>| recipe.build(device, &frame_layout);
        let pass = |label, layer, module, fragment, format| {
            build(Recipe::cover(label, layer, module, fragment, format))
        };
        // Over the screen pass's result.
        let over = |label, layer, module, format| {
            build(Recipe::cover(label, layer, module, "fragment", format).over())
        };
        let composite = |label, format, write_mask| {
            let after = Some(&sight_layout);
            let cover = Recipe::cover(label, &bloom_layout, &bloom, "composite", format);
            build(Recipe {
                after,
                write_mask,
                ..cover
            })
        };
        // The least light any caster leaves a pixel.
        let least = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Min,
        };
        let least = Some(wgpu::BlendState {
            color: least,
            alpha: least,
        });
        let shadow = |label, entries| {
            let recipe = Recipe::cover(label, &sky_shadow_layout, &sky, "", SKY_SHADOW_FORMAT);
            build(Recipe {
                blend: least,
                ..recipe.quads(entries, None)
            })
        };
        let (mods, map_light) = (MODS_FORMAT, LIGHT_FORMAT);
        Self {
            scenes: Scenes::default(),
            modulate: pass(
                "light modulation",
                &modulate_layout,
                &light,
                "modulate",
                mods,
            ),
            compose: pass(
                "light compose",
                &compose_layout,
                &light,
                "compose",
                map_light,
            ),
            compose_sky: pass(
                "light taken",
                &compose_layout,
                &light,
                "compose_sky",
                map_light,
            ),
            air: pass("air cells", &air_layout, &field, "spread", AIR_FORMAT),
            solid: pass("solid field", &solid_layout, &field, "field", SOLID_FORMAT),
            sky_profile: pass(
                "sky shadow profiles",
                &sky_profile_layout,
                &sky,
                "profile",
                SKY_PROFILE_FORMAT,
            ),
            sky_shadow: shadow("sky shadows", ["shadow_vertex", "shadow_fragment"]),
            drop_shadow: shadow("drop shadows", ["drop_vertex", "drop_fragment"]),
            bright: step("bright"),
            blur: step("blur"),
            reduce: step("reduce"),
            adapt: pass(
                "exposure adapt",
                &bloom_layout,
                &bloom,
                "adapt",
                EXPOSURE_FORMAT,
            ),
            // The scene's alpha is the glyphs' ink, and the output is opaque.
            composite: composite("bloom composite", output, wgpu::ColorWrites::COLOR),
            composite_screen: composite("bloom to screen", HDR_FORMAT, wgpu::ColorWrites::ALL),
            present: pass("bloom present", &bloom_layout, &bloom, "present", output),
            ui: over("ui console", &console_layout, &modules.console, output),
            frost: over("frost", &frost_layout, &frost, HDR_FORMAT),
            modules,
            device: device.clone(),
            output,
            samples,
            frame_layout,
            console_layout,
            glyphs_layout,
            glow_layout,
            particles_layout,
            tint_layout,
            picture_layout,
            bloom_layout,
            halo_layout,
            sight_layout,
            frost_layout,
            modulate_layout,
            compose_layout,
            air_layout,
            solid_layout,
            sky_profile_layout,
            sky_shadow_layout,
        }
    }

    /// The scene's pipeline of `layer` for a map lit in `mode`, into [`HDR_FORMAT`] if `hdr`, else
    /// into the output.
    pub(super) fn scene(&self, layer: Layer, mode: LightMode, hdr: bool) -> &RenderPipeline {
        let light = match (layer, mode) {
            (Layer::Console, _) => mode,
            // Lit a vertex at a time: in flat light as in basic.
            (Layer::Sheens | Layer::Glyphs | Layer::Particles, LightMode::Dynamic) => mode,
            _ => LightMode::Basic,
        };
        let built = &self.scenes[layer as usize][light as usize][usize::from(hdr)];
        built.get_or_init(|| self.build_scene(layer, light, hdr))
    }

    fn build_scene(&self, layer: Layer, light: LightMode, hdr: bool) -> RenderPipeline {
        let format = if hdr { HDR_FORMAT } else { self.output };
        let cover = |label, layer, module| Recipe::cover(label, layer, module, "fragment", format);
        let (m, quads) = (&self.modules, ["vertex", "fragment"]);
        let console = |label| cover(label, &self.console_layout, &m.console);
        let glow = |label, fragment| {
            let glows = instances(GLOW_INSTANCE, &GLOW_ATTRIBUTES);
            cover(label, &self.glow_layout, &m.glow).quads(["vertex", fragment], Some(glows))
        };
        let recipe = match layer {
            Layer::Console => console("console"),
            Layer::Sheens => {
                let shiny = instances(8, &SHINY_ATTRIBUTES);
                console("highlights").quads(["sheen_vertex", "sheen_fragment"], Some(shiny))
            }
            Layer::Dabs => {
                let cells = instances(8, &SHINY_ATTRIBUTES);
                console("flames").quads(["dab_vertex", "dab_fragment"], Some(cells))
            }
            Layer::Glyphs | Layer::Ink => cover("free glyphs", &self.glyphs_layout, &m.glyphs)
                .quads(quads, Some(instances(GLYPH_INSTANCE, &GLYPH_ATTRIBUTES))),
            Layer::Halos => glow("glow halos", "halo"),
            Layer::Glints => glow("glow glints", "glints"),
            // No vertex buffer: a particle is an instance of one quad, made in the shader (most
            // instances are of no particle alive, and cost their vertices alone).
            Layer::Particles => {
                cover("particles", &self.particles_layout, &m.particles).quads(quads, None)
            }
            Layer::Tint => cover("tint", &self.tint_layout, &m.tint),
            Layer::Picture => cover("picture", &self.picture_layout, &m.picture),
        };
        let constants: &[(&str, f64)] = match light {
            LightMode::Flat => &[("FLAT_LIGHT", 1.0)],
            LightMode::Basic => &[],
            LightMode::Dynamic => &[("REAL_LIGHTS", 1.0)],
        };
        let mut recipe = Recipe {
            constants,
            count: self.samples,
            ..recipe.over()
        };
        // The scene's alpha is the glyphs' ink, for a kept picture: the map's, and in a frame that
        // is kept the free glyphs' over it, and the flames'. Nothing else adds to it.
        let inked = [constants, &[("INK_ALPHA", 1.0)]].concat();
        match layer {
            Layer::Console if hdr => (recipe.constants, recipe.blend) = (&inked, None),
            Layer::Console | Layer::Dabs => {}
            Layer::Ink => {
                (recipe.constants, recipe.write_mask) = (&inked, wgpu::ColorWrites::ALPHA);
            }
            _ => recipe.write_mask = wgpu::ColorWrites::COLOR,
        }
        recipe.build(&self.device, &self.frame_layout)
    }

    /// Builds every pipeline of the scene not yet asked for.
    pub(super) fn build(&self) {
        for layer in LAYERS {
            for mode in LIGHTS {
                self.scene(layer, mode, false);
                self.scene(layer, mode, true);
            }
        }
    }

    /// Has the scene's pipelines built again, at `samples` a pixel; the layouts, and everything
    /// bound with them, stay.
    pub(super) fn resample(&mut self, samples: u32) {
        (self.samples, self.scenes) = (samples, Scenes::default());
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::{drawn, frame};
    use crate::{Frame, OFFSCREEN_FORMAT, Renderer};

    /// The first frame waits only for the scene pipelines it draws with, and the second finds
    /// every one made; a run's frames always do.
    #[test]
    #[ignore = "renders a frame: run locally with --ignored"]
    fn the_first_frame_builds_its_own_scene_pipelines_and_the_second_all() {
        let Some(gpu) = crate::test_gpu::shared() else {
            return;
        };
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        let built = |renderer: &Renderer| {
            let scenes = renderer.pipelines.scenes.iter().flatten().flatten();
            scenes.filter(|p| p.get().is_some()).count()
        };
        assert_eq!(built(&renderer), 0);
        // Into each of the two targets: the console in the three lights, the highlights, the free
        // glyphs, and the particles in two, and the flames, the halos, the glints, the tint, the
        // kept picture, and the ink in one.
        let all = 2 * (3 + 3 * 2 + 6);
        renderer.take(&mut frame());
        drawn(&gpu, &mut renderer, [16; 2]);
        let first = built(&renderer);
        assert!(0 < first && first < all, "{first} of {all}");
        drawn(&gpu, &mut renderer, [16; 2]);
        assert_eq!(built(&renderer), all);

        // A run's first frame is the renderer's first: it finds every one made.
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut Frame {
            run: true,
            ..frame()
        });
        drawn(&gpu, &mut renderer, [16; 2]);
        assert_eq!(built(&renderer), all);
    }
}
