//! The bind group layouts and the render pipelines, built when the renderer is made but the
//! scene's: each of those when a frame first draws with it, and the rest before the second frame
//! or a run's first ([`Scenes::build`], `Frame::run`). The title's first frame waits only for its
//! own (on software WebGPU each takes a while, all of them tens of seconds), and a run's frames
//! find every one made. There is no shader cache of our own.
//!
//! **The layouts are fixed.** Group 0 is the frame's (`frame.wgsl`: the screen's size and the
//! time), the same for every pipeline. Group 1 is the layer's own: its parameters at binding 0
//! and its textures after them, at the numbers its shader's `@binding`s name. Each entry is
//! visible only to the stages that read it (Metal binds an entry once a stage it is visible to,
//! at every bind group set); `shaders.rs`'s tests check every layout against its shaders.
//!
//! Every scene pipeline (the console, the glow, the particles, the free glyphs, the tint) is built
//! twice: for the output's format, and for [`HDR_FORMAT`], which the scene is drawn into when bloom
//! is on; both at the frame's multisampling's samples a pixel (made anew when it changes:
//! [`Pipelines::resample`]). The lit ones (the map's console, the free glyphs, the particles) are
//! built again for dynamic light, with `lighting.wgsl`'s `REAL_LIGHTS` set
//! ([`Scenes::console_dynamic`], [`Scenes::glyphs_dynamic`], [`Scenes::particles_dynamic`]).

use super::bytes::{GLOW_INSTANCE, GLYPH_INSTANCE};
use super::shaders;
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

/// A scene pipeline for each of the two targets it may draw into, the output's format and
/// [`HDR_FORMAT`]: each built the first time it is asked for.
pub(super) struct Scene {
    output: TextureFormat,
    built: [OnceCell<RenderPipeline>; 2],
    make: Box<dyn Fn(TextureFormat) -> RenderPipeline>,
}

impl std::fmt::Debug for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scene").field("built", &self.built).finish()
    }
}

impl Scene {
    pub(super) fn get(&self, hdr: bool) -> &RenderPipeline {
        let format = if hdr { HDR_FORMAT } else { self.output };
        self.built[usize::from(hdr)].get_or_init(|| (self.make)(format))
    }
}

/// The scene's pipelines, made anew when the multisampling changes ([`Pipelines::resample`]).
#[derive(Debug)]
pub(super) struct Scenes {
    /// The console with basic light: the map in basic light, and the UI.
    pub console: Scene,
    /// The map's console with dynamic light.
    pub console_dynamic: Scene,
    /// The map's console with flat light (the lowest graphics quality).
    pub console_flat: Scene,
    /// The map's painted highlights, a quad a shiny cell over its console (`console.wgsl`'s
    /// `sheen_vertex`), and with dynamic light; flat light has none.
    pub sheens: Scene,
    pub sheens_dynamic: Scene,
    pub glyphs: Scene,
    /// The free glyphs with dynamic light.
    pub glyphs_dynamic: Scene,
    /// The glow's halos under the free glyphs, and its glints over them.
    pub halos: Scene,
    pub glints: Scene,
    pub particles: Scene,
    /// The particles with dynamic light.
    pub particles_dynamic: Scene,
    pub tint: Scene,
}

#[derive(Debug)]
pub(super) struct Pipelines {
    pub frame_layout: BindGroupLayout,
    pub console_layout: BindGroupLayout,
    pub glyphs_layout: BindGroupLayout,
    pub glow_layout: BindGroupLayout,
    pub particles_layout: BindGroupLayout,
    pub tint_layout: BindGroupLayout,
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
    /// The scene's pipelines, at the scene's samples a pixel, and their shaders.
    pub scenes: Scenes,
    modules: SceneModules,
    /// Bloom's compute steps into the smaller targets, and its passes: the exposure, the screen
    /// pass, and the last into the output.
    pub bright: ComputePipeline,
    pub blur: ComputePipeline,
    pub reduce: ComputePipeline,
    pub adapt: RenderPipeline,
    pub composite: RenderPipeline,
    pub present: RenderPipeline,
    /// The UI console over the screen pass's result, at one sample a pixel (a triangle over the
    /// screen gains nothing from more): nothing of bloom touches it.
    pub ui: RenderPipeline,
    /// A frost over the screen, under the UI, at one sample a pixel as the UI is.
    pub frost: RenderPipeline,
}

/// The map's light, one texel a cell: the compose pass's target, full floats (light is far
/// above 1 by a spell, and the cells' steps must not show).
pub(super) const LIGHT_FORMAT: TextureFormat = TextureFormat::Rgba32Float;
/// The solid field (`solid.rs`): the solid's share (red), the air's density (green), and the
/// heat haze (blue), each 0 to 1, read filtered.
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

/// Group 0, `frame.wgsl`: the frame's parameters (only the vertex stages place things on the
/// screen by it).
pub(super) const FRAME_ENTRIES: &[BindGroupLayoutEntry] = &[uniform(0, V)];

/// `console.wgsl` with `lighting.wgsl` and `burn.wgsl`; the painted highlights' vertex stage
/// reads some of it. From 8 on, the bindings every layer lit by the map shares (`lighting.wgsl`,
/// `light_table.wgsl`, `cell_facts.wgsl`).
pub(super) const CONSOLE_ENTRIES: &[BindGroupLayoutEntry] = &[
    uniform(0, VF),
    texels(1, F),
    filtered(2, F),
    sampler(3, VF),
    uniform(4, VF),
    uniform(5, F),
    texels(6, F),
    filtered(7, V),
    texels(8, VF),
    rows(9, VF),
    texels(10, VF),
    rows(11, VF),
    texels(12, VF),
    filtered(13, F),
    rows(14, F),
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
    rows(9, F),
    texels(10, F),
    rows(11, F),
    rows(18, F),
    rows(20, F),
];

/// `tint.wgsl`.
pub(super) const TINT_ENTRIES: &[BindGroupLayoutEntry] = &[uniform(0, F)];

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

/// What a pipeline draws, apart from its target: its layer's layout (and a third group's, bloom's
/// screen pass's LOS mask), its shader and the shader's two entry points (vertex, fragment), its
/// vertices, and the shader's constants.
struct Recipe<'a> {
    label: &'a str,
    layer: &'a BindGroupLayout,
    after: Option<&'a BindGroupLayout>,
    module: &'a wgpu::ShaderModule,
    entries: [&'a str; 2],
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    topology: wgpu::PrimitiveTopology,
    constants: &'a [(&'a str, f64)],
}

/// A pipeline of `recipe` into a target of `format`, blended by `blend`, at `count` samples a
/// pixel.
fn pipeline(
    device: &wgpu::Device,
    frame_layout: &BindGroupLayout,
    recipe: &Recipe<'_>,
    format: TextureFormat,
    blend: Option<wgpu::BlendState>,
    count: u32,
) -> RenderPipeline {
    let Recipe {
        label,
        layer,
        after,
        module,
        entries,
        buffers,
        topology,
        constants,
    } = *recipe;
    let options = || wgpu::PipelineCompilationOptions {
        constants,
        ..Default::default()
    };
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
            buffers,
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
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

const LIST: wgpu::PrimitiveTopology = wgpu::PrimitiveTopology::TriangleList;
/// The entry points of a layer that covers the screen, and of one of quads.
const SCREEN: [&str; 2] = ["fullscreen", "fragment"];
const QUADS: [&str; 2] = ["vertex", "fragment"];
const SHEEN: [&str; 2] = ["sheen_vertex", "sheen_fragment"];

/// The scene's shaders, compiled once.
#[derive(Debug)]
pub(super) struct SceneModules {
    console: wgpu::ShaderModule,
    glyphs: wgpu::ShaderModule,
    glow: wgpu::ShaderModule,
    particles: wgpu::ShaderModule,
    tint: wgpu::ShaderModule,
}

/// The layouts the scene's pipelines are built on.
struct SceneLayouts<'a> {
    frame: &'a BindGroupLayout,
    console: &'a BindGroupLayout,
    glyphs: &'a BindGroupLayout,
    glow: &'a BindGroupLayout,
    particles: &'a BindGroupLayout,
    tint: &'a BindGroupLayout,
}

impl Scenes {
    /// The scene's pipelines at `samples` a pixel, for an output of format `output` and for
    /// [`HDR_FORMAT`], none built yet.
    fn new(
        device: &wgpu::Device,
        (layouts, modules): (&SceneLayouts<'_>, &SceneModules),
        output: TextureFormat,
        samples: u32,
    ) -> Self {
        // A layer over what is below it, in straight alpha, with `lighting.wgsl`'s `constants`.
        let scene_with = |label: &'static str,
                          layer: &BindGroupLayout,
                          module: &wgpu::ShaderModule,
                          entries: [&'static str; 2],
                          buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
                          topology: wgpu::PrimitiveTopology,
                          constants: &'static [(&'static str, f64)]| {
            let (device, frame) = (device.clone(), layouts.frame.clone());
            let (layer, module, buffers) = (layer.clone(), module.clone(), buffers.to_vec());
            let make = move |format| {
                let recipe = Recipe {
                    label,
                    layer: &layer,
                    after: None,
                    module: &module,
                    entries,
                    buffers: &buffers,
                    topology,
                    constants,
                };
                let over = Some(wgpu::BlendState::ALPHA_BLENDING);
                pipeline(&device, &frame, &recipe, format, over, samples)
            };
            Scene {
                output,
                built: Default::default(),
                make: Box::new(make),
            }
        };
        let scene = |label: &'static str,
                     layer: &BindGroupLayout,
                     module: &wgpu::ShaderModule,
                     entries: [&'static str; 2],
                     buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
                     topology: wgpu::PrimitiveTopology| {
            scene_with(label, layer, module, entries, buffers, topology, &[])
        };

        const GLOW_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x4, 2 => Float32x4, 3 => Uint32,
        ];
        const SHINY_ATTRIBUTES: [wgpu::VertexAttribute; 1] =
            wgpu::vertex_attr_array![0 => Uint16x4];
        let instances = |stride: usize, attributes: &'static _| {
            [Some(wgpu::VertexBufferLayout {
                array_stride: stride as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes,
            })]
        };
        let glyph_instances = instances(GLYPH_INSTANCE, &GLYPH_ATTRIBUTES);
        let glow_instances = instances(GLOW_INSTANCE, &GLOW_ATTRIBUTES);
        let shiny = instances(8, &SHINY_ATTRIBUTES);

        let SceneModules {
            console: console_module,
            glyphs: glyphs_module,
            glow: glow_module,
            particles: particles_module,
            tint: tint_module,
        } = modules;
        let console = layouts.console;
        let dynamic: &'static [(&str, f64)] = &[("REAL_LIGHTS", 1.0)];
        let strip = wgpu::PrimitiveTopology::TriangleStrip;
        Self {
            console: scene("console", console, console_module, SCREEN, &[], LIST),
            console_dynamic: scene_with(
                "console, dynamic light",
                console,
                console_module,
                SCREEN,
                &[],
                LIST,
                dynamic,
            ),
            console_flat: scene_with(
                "console, flat light",
                console,
                console_module,
                SCREEN,
                &[],
                LIST,
                &[("FLAT_LIGHT", 1.0)],
            ),
            sheens: scene("highlights", console, console_module, SHEEN, &shiny, strip),
            sheens_dynamic: scene_with(
                "highlights, dynamic light",
                console,
                console_module,
                SHEEN,
                &shiny,
                strip,
                dynamic,
            ),
            glyphs: scene(
                "free glyphs",
                layouts.glyphs,
                glyphs_module,
                QUADS,
                &glyph_instances,
                strip,
            ),
            glyphs_dynamic: scene_with(
                "free glyphs, dynamic light",
                layouts.glyphs,
                glyphs_module,
                QUADS,
                &glyph_instances,
                strip,
                dynamic,
            ),
            halos: scene(
                "glow halos",
                layouts.glow,
                glow_module,
                ["vertex", "halo"],
                &glow_instances,
                strip,
            ),
            glints: scene(
                "glow glints",
                layouts.glow,
                glow_module,
                ["vertex", "glints"],
                &glow_instances,
                strip,
            ),
            // No vertex buffer: a particle is an instance of one quad, made in the shader, as
            // a strip of four vertices (most instances are of no particle alive, and cost
            // their vertices alone).
            particles: scene(
                "particles",
                layouts.particles,
                particles_module,
                QUADS,
                &[],
                strip,
            ),
            particles_dynamic: scene_with(
                "particles, dynamic light",
                layouts.particles,
                particles_module,
                QUADS,
                &[],
                strip,
                dynamic,
            ),
            tint: scene("tint", layouts.tint, tint_module, SCREEN, &[], LIST),
        }
    }

    /// Builds every pipeline not yet asked for.
    pub(super) fn build(&self) {
        for scene in self.all() {
            scene.get(false);
            scene.get(true);
        }
    }

    fn all(&self) -> [&Scene; 12] {
        let Self {
            console,
            console_dynamic,
            console_flat,
            sheens,
            sheens_dynamic,
            glyphs,
            glyphs_dynamic,
            halos,
            glints,
            particles,
            particles_dynamic,
            tint,
        } = self;
        [
            console,
            console_dynamic,
            console_flat,
            sheens,
            sheens_dynamic,
            glyphs,
            glyphs_dynamic,
            halos,
            glints,
            particles,
            particles_dynamic,
            tint,
        ]
    }
}

impl Pipelines {
    /// Compiles the shaders and builds every pipeline, for an output of format `output`, the
    /// scene's at `samples` a pixel.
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
        };
        let bloom_module = module("bloom", shaders::bloom());
        let frost_module = module("frost", shaders::frost());
        let pass_after = |label: &str, fragment: &str, format, after| {
            let recipe = Recipe {
                label,
                layer: &bloom_layout,
                after,
                module: &bloom_module,
                entries: ["fullscreen", fragment],
                buffers: &[],
                topology: LIST,
                constants: &[],
            };
            // No blending: each pass replaces its target (the exposure's full floats blend not).
            pipeline(device, &frame_layout, &recipe, format, None, 1)
        };
        let pass = |label: &str, fragment: &str, format| pass_after(label, fragment, format, None);
        let halo_steps = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("halo"),
            bind_group_layouts: &[Some(&frame_layout), Some(&bloom_layout), Some(&halo_layout)],
            immediate_size: 0,
        });
        let step = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&halo_steps),
                module: &bloom_module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        // Over the screen pass's result, at one sample a pixel.
        let screen = |label: &str, layer: &BindGroupLayout, module: &wgpu::ShaderModule| {
            let recipe = Recipe {
                label,
                layer,
                after: None,
                module,
                entries: SCREEN,
                buffers: &[],
                topology: LIST,
                constants: &[],
            };
            let over = Some(wgpu::BlendState::ALPHA_BLENDING);
            pipeline(device, &frame_layout, &recipe, HDR_FORMAT, over, 1)
        };
        let compose_module = module("compose light", shaders::compose_light());
        let light = |label: &str, layer: &BindGroupLayout, fragment: &str, format| {
            let recipe = Recipe {
                label,
                layer,
                after: None,
                module: &compose_module,
                entries: ["fullscreen", fragment],
                buffers: &[],
                topology: LIST,
                constants: &[],
            };
            pipeline(device, &frame_layout, &recipe, format, None, 1)
        };
        let modulate = light(
            "light modulation",
            &modulate_layout,
            "modulate",
            MODS_FORMAT,
        );
        let compose = light("light compose", &compose_layout, "compose", LIGHT_FORMAT);
        let compose_sky = light("light taken", &compose_layout, "compose_sky", LIGHT_FORMAT);
        let solid_module = module("solid field", shaders::solid());
        let solid = |label, layer, entry, format| {
            let recipe = Recipe {
                label,
                layer,
                after: None,
                module: &solid_module,
                entries: ["fullscreen", entry],
                buffers: &[],
                topology: LIST,
                constants: &[],
            };
            pipeline(device, &frame_layout, &recipe, format, None, 1)
        };
        let air = solid("air cells", &air_layout, "spread", AIR_FORMAT);
        let solid = solid("solid field", &solid_layout, "field", SOLID_FORMAT);
        let sky_module = module("sky shadows", shaders::sky_shadow());
        let sky = |label, layer, entries, topology, format, blend| {
            let recipe = Recipe {
                label,
                layer,
                after: None,
                module: &sky_module,
                entries,
                buffers: &[],
                topology,
                constants: &[],
            };
            pipeline(device, &frame_layout, &recipe, format, blend, 1)
        };
        let sky_profile = sky(
            "sky shadow profiles",
            &sky_profile_layout,
            ["fullscreen", "profile"],
            LIST,
            SKY_PROFILE_FORMAT,
            None,
        );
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
        let strip = wgpu::PrimitiveTopology::TriangleStrip;
        let sky_shadow = sky(
            "sky shadows",
            &sky_shadow_layout,
            ["shadow_vertex", "shadow_fragment"],
            strip,
            SKY_SHADOW_FORMAT,
            least,
        );
        let drop_shadow = sky(
            "drop shadows",
            &sky_shadow_layout,
            ["drop_vertex", "drop_fragment"],
            strip,
            SKY_SHADOW_FORMAT,
            least,
        );
        let layouts = SceneLayouts {
            frame: &frame_layout,
            console: &console_layout,
            glyphs: &glyphs_layout,
            glow: &glow_layout,
            particles: &particles_layout,
            tint: &tint_layout,
        };
        let scenes = Scenes::new(device, (&layouts, &modules), output, samples);
        Self {
            scenes,
            bright: step("bright"),
            blur: step("blur"),
            reduce: step("reduce"),
            adapt: pass("exposure adapt", "adapt", EXPOSURE_FORMAT),
            composite: pass_after(
                "bloom composite",
                "composite",
                HDR_FORMAT,
                Some(&sight_layout),
            ),
            present: pass("bloom present", "present", output),
            ui: screen("ui console", &console_layout, &modules.console),
            frost: screen("frost", &frost_layout, &frost_module),
            modules,
            frame_layout,
            console_layout,
            glyphs_layout,
            glow_layout,
            particles_layout,
            tint_layout,
            bloom_layout,
            halo_layout,
            sight_layout,
            frost_layout,
            modulate_layout,
            compose_layout,
            modulate,
            compose,
            compose_sky,
            air_layout,
            air,
            solid_layout,
            solid,
            sky_profile_layout,
            sky_profile,
            sky_shadow_layout,
            sky_shadow,
            drop_shadow,
        }
    }

    /// Builds the scene's pipelines again at `samples` a pixel, for an output of format
    /// `output`; the layouts, and everything bound with them, stay.
    pub(super) fn resample(&mut self, device: &wgpu::Device, output: TextureFormat, samples: u32) {
        let layouts = SceneLayouts {
            frame: &self.frame_layout,
            console: &self.console_layout,
            glyphs: &self.glyphs_layout,
            glow: &self.glow_layout,
            particles: &self.particles_layout,
            tint: &self.tint_layout,
        };
        self.scenes = Scenes::new(device, (&layouts, &self.modules), output, samples);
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
            let scenes = renderer.pipelines.scenes.all();
            let built = scenes.iter().flat_map(|scene| &scene.built);
            (
                built.filter(|p| p.get().is_some()).count(),
                2 * scenes.len(),
            )
        };
        assert_eq!(built(&renderer).0, 0);
        renderer.take(&mut frame());
        drawn(&gpu, &mut renderer, [16; 2]);
        let (first, all) = built(&renderer);
        assert!(0 < first && first < all, "{first} of {all}");
        drawn(&gpu, &mut renderer, [16; 2]);
        assert_eq!(built(&renderer), (all, all));

        // A run's first frame is the renderer's first: it finds every one made.
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut Frame {
            run: true,
            ..frame()
        });
        drawn(&gpu, &mut renderer, [16; 2]);
        assert_eq!(built(&renderer), (all, all));
    }
}
