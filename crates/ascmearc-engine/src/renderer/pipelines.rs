//! The bind group layouts and the render pipelines, all built once when the renderer is made:
//! nothing is compiled while frames are drawn, and there is no shader cache of our own.
//!
//! **The layouts are fixed.** Group 0 is the frame's (`frame.wgsl`: the screen's size and the
//! time), the same for every pipeline. Group 1 is the layer's own: its parameters at binding 0
//! and its textures after them, at the numbers its shader's `@binding`s name.
//!
//! Every scene pipeline (the console, the glow, the particles, the free glyphs, the tint) is
//! built twice: for
//! the output's format, and for [`HDR_FORMAT`], which the scene is drawn into when bloom is on;
//! both with [`SAMPLES`] samples a pixel. The lit ones (the map's console, the particles) are
//! built again for dynamic light, with `lighting.wgsl`'s `REAL_LIGHTS` set
//! ([`Pipelines::console_dynamic`], [`Pipelines::particles_dynamic`]): either mode of light is
//! a pipeline ready when the renderer is made.

use super::bytes::{GLOW_VERTEX, GLYPH_INSTANCE};
use super::shaders;
use wgpu::{BindGroupLayout, BindGroupLayoutEntry, BindingType, RenderPipeline, TextureFormat};

/// A free glyph's attributes, by shader location (`free_glyph.wgsl`'s `Instance`): the
/// corners, the turn, the colour, the glyph, the three bands, the morph, and the shape, as
/// `bytes.rs::glyph_instances` writes them.
pub(super) const GLYPH_ATTRIBUTES: [wgpu::VertexAttribute; 11] = wgpu::vertex_attr_array![
    0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4, 4 => Uint32x4,
    5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Uint32x2, 9 => Float32x4, 10 => Float32x2,
];

/// The scene's format when bloom is on: linear colour, with room past 1.
pub(super) const HDR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// The exposure's one-texel state (`exposure.rs`), in full floats: in half floats a slow step
/// near 1 (a fraction of 0.0005) rounds to no step, and the exposure stuck short of 1.
pub(super) const EXPOSURE_FORMAT: TextureFormat = TextureFormat::Rgba32Float;

/// Samples a pixel of the scene's pass: 4. The layers' shaders run once a pixel either way;
/// what it buys is the edge of a quad that lies off the pixel grid (a lightning bolt's turned
/// segments, slanting rain): a pixel a quad partly covers gets that part of it, so two segments
/// that meet between pixel centres leave no gap.
pub(super) const SAMPLES: u32 = 4;

/// A scene pipeline for each of the two targets it may draw into.
#[derive(Debug)]
pub(super) struct Scene {
    plain: RenderPipeline,
    hdr: RenderPipeline,
}

impl Scene {
    pub(super) fn get(&self, hdr: bool) -> &RenderPipeline {
        if hdr { &self.hdr } else { &self.plain }
    }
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
    pub frost_layout: BindGroupLayout,
    /// The console with basic light: the map in basic light, and the UI.
    pub console: Scene,
    /// The map's console with dynamic light.
    pub console_dynamic: Scene,
    pub glyphs: Scene,
    pub glow: Scene,
    pub particles: Scene,
    /// The particles with dynamic light.
    pub particles_dynamic: Scene,
    pub tint: Scene,
    /// Bloom's passes: into the smaller targets, the exposure's two, the screen pass, and the
    /// last into the output.
    pub bright: RenderPipeline,
    pub blur: RenderPipeline,
    pub reduce: RenderPipeline,
    pub adapt: RenderPipeline,
    pub composite: RenderPipeline,
    pub present: RenderPipeline,
    /// The UI console over the screen pass's result, at one sample a pixel (a triangle over the
    /// screen gains nothing from more): nothing of bloom touches it.
    pub ui: RenderPipeline,
    /// A frost over the screen, under the UI, at one sample a pixel as the UI is.
    pub frost: RenderPipeline,
}

fn entry(binding: u32, ty: BindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    }
}

fn uniform(binding: u32) -> BindGroupLayoutEntry {
    entry(
        binding,
        BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

/// A uniform one draw of several reads its own part of: the draw gives the offset.
fn uniform_part(binding: u32) -> BindGroupLayoutEntry {
    entry(
        binding,
        BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: None,
        },
    )
}

/// A table of rows the shaders read.
fn rows(binding: u32) -> BindGroupLayoutEntry {
    entry(
        binding,
        BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

fn texture(binding: u32, sample_type: wgpu::TextureSampleType) -> BindGroupLayoutEntry {
    entry(
        binding,
        BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    )
}

/// A texture read by texel (`textureLoad`): coverage, colours, light.
fn texels(binding: u32) -> BindGroupLayoutEntry {
    let filterable = false;
    texture(binding, wgpu::TextureSampleType::Float { filterable })
}

/// A texture read through a filtering sampler.
fn filtered(binding: u32) -> BindGroupLayoutEntry {
    let filterable = true;
    texture(binding, wgpu::TextureSampleType::Float { filterable })
}

/// A texture of bytes read as integers.
fn uints(binding: u32) -> BindGroupLayoutEntry {
    texture(binding, wgpu::TextureSampleType::Uint)
}

fn sampler(binding: u32) -> BindGroupLayoutEntry {
    entry(
        binding,
        BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    )
}

impl Pipelines {
    /// Compiles the shaders and builds every pipeline, for an output of format `output`.
    pub(super) fn new(device: &wgpu::Device, output: TextureFormat) -> Self {
        let layout = |label: &str, entries: &[BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let frame_layout = layout("frame", &[uniform(0)]);
        // `console.wgsl` and `lighting.wgsl`: the parameters, the crisp atlas, the four per-cell
        // textures, the smooth atlas and its sampler, the animation table, the light, its flags,
        // the point sources, and their reach; `burn.wgsl`: the burn mask's parameters and its
        // field.
        let console_layout = layout(
            "console",
            &[
                uniform(0),
                texels(1),
                uints(2),
                texels(3),
                texels(4),
                uints(5),
                filtered(6),
                sampler(7),
                uniform(8),
                texels(9),
                uints(10),
                uniform(12),
                uints(13),
                uniform(14),
                texels(15),
            ],
        );
        // `free_glyph.wgsl`: the parameters, the two atlases, the sampler, the sky mask, the
        // atlas's distance field.
        let glyphs_layout = layout(
            "free glyphs",
            &[
                uniform(0),
                texels(1),
                filtered(2),
                sampler(3),
                texels(4),
                filtered(5),
            ],
        );
        // `glow.wgsl`: the parameters, the map's light flags, the glowing glyphs' atlas.
        let glow_layout = layout("glow", &[uniform(0), uints(1), filtered(2), sampler(3)]);
        // `particles.wgsl` and `lighting.wgsl`: the parameters, the draw's own, the kinds, the
        // emitters, the cell mask, the smooth atlas and its sampler, the light, its flags, the
        // point sources, and their reach.
        let particles_layout = layout(
            "particles",
            &[
                uniform(0),
                uniform_part(1),
                rows(2),
                rows(3),
                uints(4),
                filtered(6),
                sampler(7),
                texels(9),
                uints(10),
                uniform(12),
                uints(13),
            ],
        );
        let tint_layout = layout("tint", &[uniform(0)]);
        // `bloom.wgsl`: the parameters, the scene, the smaller target read, its sampler, the
        // wide halo (`composite`), and the exposure (`adapt`, `composite`).
        let bloom_layout = layout(
            "bloom",
            &[
                uniform(0),
                texels(1),
                filtered(2),
                sampler(3),
                filtered(4),
                texels(5),
            ],
        );
        // `frost.wgsl`: the parameters, the blurred screen, its sampler.
        let frost_layout = layout("frost", &[uniform(0), filtered(1), sampler(2)]);

        let module = |label: &str, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let build_with = |label: &str,
                          layer: &BindGroupLayout,
                          module: &wgpu::ShaderModule,
                          entries: [&str; 2],
                          buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                          format: TextureFormat,
                          blend: Option<wgpu::BlendState>,
                          count: u32,
                          topology: wgpu::PrimitiveTopology,
                          constants: &[(&str, f64)]| {
            let options = || wgpu::PipelineCompilationOptions {
                constants,
                ..Default::default()
            };
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(&frame_layout), Some(layer)],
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
        };
        let build = |label: &str,
                     layer: &BindGroupLayout,
                     module: &wgpu::ShaderModule,
                     entries: [&str; 2],
                     buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                     format: TextureFormat,
                     blend: Option<wgpu::BlendState>,
                     count: u32,
                     topology: wgpu::PrimitiveTopology| {
            build_with(
                label,
                layer,
                module,
                entries,
                buffers,
                format,
                blend,
                count,
                topology,
                &[],
            )
        };
        // A layer over what is below it: straight alpha; `dynamic` sets `REAL_LIGHTS`.
        let scene_with = |label: &str,
                          layer: &BindGroupLayout,
                          module: &wgpu::ShaderModule,
                          entries: [&str; 2],
                          buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                          topology: wgpu::PrimitiveTopology,
                          dynamic: bool| {
            let over = Some(wgpu::BlendState::ALPHA_BLENDING);
            let constants: &[(&str, f64)] = if dynamic {
                &[("REAL_LIGHTS", 1.0)]
            } else {
                &[]
            };
            let one = |format| {
                build_with(
                    label, layer, module, entries, buffers, format, over, SAMPLES, topology,
                    constants,
                )
            };
            Scene {
                plain: one(output),
                hdr: one(HDR_FORMAT),
            }
        };
        let scene = |label: &str,
                     layer: &BindGroupLayout,
                     module: &wgpu::ShaderModule,
                     entries: [&str; 2],
                     buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                     topology: wgpu::PrimitiveTopology| {
            scene_with(label, layer, module, entries, buffers, topology, false)
        };

        let glow_attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Float32x3,
        ];
        let vertices = |stride: usize, step_mode, attributes| {
            [Some(wgpu::VertexBufferLayout {
                array_stride: stride as u64,
                step_mode,
                attributes,
            })]
        };
        let (each_vertex, each_instance) =
            (wgpu::VertexStepMode::Vertex, wgpu::VertexStepMode::Instance);

        let console_module = module("console", shaders::console());
        let glyphs_module = module("free glyphs", shaders::free_glyph());
        let glow_module = module("glow", shaders::glow());
        let particles_module = module("particles", shaders::particles());
        let tint_module = module("tint", shaders::tint());
        let bloom_module = module("bloom", shaders::bloom());
        let frost_module = module("frost", shaders::frost());
        const LIST: wgpu::PrimitiveTopology = wgpu::PrimitiveTopology::TriangleList;
        let screen = ["fullscreen", "fragment"];
        let quads = ["vertex", "fragment"];
        let pass = |label: &str, fragment: &str, format: TextureFormat| {
            let entries = ["fullscreen", fragment];
            // No blending: each pass replaces its target (the exposure's full floats blend not).
            let replace = None;
            build(
                label,
                &bloom_layout,
                &bloom_module,
                entries,
                &[],
                format,
                replace,
                1,
                LIST,
            )
        };
        Self {
            console: scene(
                "console",
                &console_layout,
                &console_module,
                screen,
                &[],
                LIST,
            ),
            console_dynamic: scene_with(
                "console, dynamic light",
                &console_layout,
                &console_module,
                screen,
                &[],
                LIST,
                true,
            ),
            glyphs: scene(
                "free glyphs",
                &glyphs_layout,
                &glyphs_module,
                quads,
                // A glyph an instance: the shader makes its quad's six corners.
                &vertices(GLYPH_INSTANCE, each_instance, &GLYPH_ATTRIBUTES),
                LIST,
            ),
            glow: scene(
                "glow",
                &glow_layout,
                &glow_module,
                quads,
                &vertices(GLOW_VERTEX, each_vertex, &glow_attributes),
                LIST,
            ),
            // No vertex buffer: a particle is an instance of one quad, made in the shader, as
            // a strip of four vertices (most instances are of no particle alive, and cost
            // their vertices alone).
            particles: scene(
                "particles",
                &particles_layout,
                &particles_module,
                quads,
                &[],
                wgpu::PrimitiveTopology::TriangleStrip,
            ),
            particles_dynamic: scene_with(
                "particles, dynamic light",
                &particles_layout,
                &particles_module,
                quads,
                &[],
                wgpu::PrimitiveTopology::TriangleStrip,
                true,
            ),
            tint: scene("tint", &tint_layout, &tint_module, screen, &[], LIST),
            bright: pass("bloom bright", "bright", HDR_FORMAT),
            blur: pass("bloom blur", "blur", HDR_FORMAT),
            reduce: pass("exposure reduce", "reduce", HDR_FORMAT),
            adapt: pass("exposure adapt", "adapt", EXPOSURE_FORMAT),
            composite: pass("bloom composite", "composite", HDR_FORMAT),
            present: pass("bloom present", "present", output),
            ui: build(
                "ui console",
                &console_layout,
                &console_module,
                screen,
                &[],
                HDR_FORMAT,
                Some(wgpu::BlendState::ALPHA_BLENDING),
                1,
                LIST,
            ),
            frost: build(
                "frost",
                &frost_layout,
                &frost_module,
                screen,
                &[],
                HDR_FORMAT,
                Some(wgpu::BlendState::ALPHA_BLENDING),
                1,
                LIST,
            ),
            frame_layout,
            console_layout,
            glyphs_layout,
            glow_layout,
            particles_layout,
            tint_layout,
            bloom_layout,
            frost_layout,
        }
    }
}
