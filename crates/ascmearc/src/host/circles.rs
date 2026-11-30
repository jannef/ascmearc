//! The Bevy host's circle layer: one dynamic mesh drawn with two materials, under the
//! free-glyph layer (the glyphs' halos, the rings and the polygon) and again over it (the
//! glints on the glyphs). [`present`] puts what the frame carries into them (`Frame::circles`:
//! the quads' vertices, the shader parameters with the school colours, the glowing glyphs'
//! atlas). The map's light flags are read from the map console's material. Nothing here reads
//! the client: only the [`Frame`](crate::frontend::Frame).

use super::Presented;
use super::consoles::{self, ConsoleHandles, ConsoleMaterial};
use super::free_glyphs::quad_indices;
use crate::frontend::{self, CircleVertex};
use bevy::asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, VertexFormat};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{
    AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin,
};

/// Draw order: over the map grid (0), under the free-glyph layer (1).
const LAYER_Z: f32 = 0.5;

/// Draw order of the glints on circled actors' glyphs: over the free-glyph layer (1), under the
/// post tint (1.5) and the UI console.
const TOP_Z: f32 = 1.2;

pub struct CirclesPlugin;

impl Plugin for CirclesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "circles.wesl");
        app.add_plugins(Material2dPlugin::<CircleMaterial>::default())
            .add_systems(Startup, setup.after(consoles::setup))
            .add_systems(PostUpdate, present);
    }
}

/// The circle shader's uniform, laid out by `ShaderType` from the frame's
/// [`frontend::CircleParams`] (`circles.wesl` has the same struct), and `top`, the host's own.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct CircleParams {
    clip_min: Vec2,
    clip_max: Vec2,
    grid_origin: Vec2,
    cell_size: Vec2,
    glyph_slot: u32,
    glyph_pad: u32,
    columns: u32,
    glyph_square: f32,
    halo: f32,
    bloom: f32,
    /// 1 for the pass over the free-glyph layer, which draws the actors' glyphs' glints alone;
    /// 0 for the circles under it.
    top: u32,
    lines: u32,
    schools: [Vec4; 8],
}

impl CircleParams {
    fn new(p: frontend::CircleParams, top: u32) -> Self {
        Self {
            clip_min: p.clip_min.into(),
            clip_max: p.clip_max.into(),
            grid_origin: p.grid_origin.into(),
            cell_size: p.cell_size.into(),
            glyph_slot: p.glyph_slot,
            glyph_pad: p.glyph_pad,
            columns: p.columns,
            glyph_square: p.glyph_square,
            halo: p.halo,
            bloom: p.bloom,
            top,
            lines: p.lines,
            schools: p.schools.map(Vec4::from),
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct CircleMaterial {
    #[uniform(0)]
    params: CircleParams,
    /// The map's per-cell flags (`Frame::light`: visible, opaque, occupied), shared with the
    /// map's material.
    #[texture(1, sample_type = "u_int")]
    light_flags: Handle<Image>,
    /// The glowing glyphs' atlas (`Circles::glow`).
    #[texture(2, sample_type = "float", filterable = true)]
    #[sampler(3)]
    glyphs: Handle<Image>,
}

/// [`CircleVertex::shape`].
const ATTRIBUTE_SHAPE: MeshVertexAttribute =
    MeshVertexAttribute::new("CircleShape", 0x5741_524c_0101, VertexFormat::Float32x4);
/// [`CircleVertex::ink`]: per vertex, not a uniform, so the material never changes from frame
/// to frame.
const ATTRIBUTE_INK: MeshVertexAttribute =
    MeshVertexAttribute::new("CircleInk", 0x5741_524c_0107, VertexFormat::Float32x4);
/// [`CircleVertex::under`].
const ATTRIBUTE_UNDER: MeshVertexAttribute =
    MeshVertexAttribute::new("CircleUnder", 0x5741_524c_0109, VertexFormat::Float32x4);
/// [`CircleVertex::tint`].
const ATTRIBUTE_TINT: MeshVertexAttribute =
    MeshVertexAttribute::new("CircleTint", 0x5741_524c_010a, VertexFormat::Float32x4);
/// [`CircleVertex::rings`]: the buffs' and the hexes' circle.
const ATTRIBUTE_RINGS: [MeshVertexAttribute; 2] = [
    MeshVertexAttribute::new("CircleInner", 0x5741_524c_0102, VertexFormat::Uint32x2),
    MeshVertexAttribute::new("CircleOuter", 0x5741_524c_0103, VertexFormat::Uint32x2),
];
/// [`CircleVertex::motion`].
const ATTRIBUTE_MOTION: [MeshVertexAttribute; 2] = [
    MeshVertexAttribute::new(
        "CircleInnerMotion",
        0x5741_524c_0105,
        VertexFormat::Float32x4,
    ),
    MeshVertexAttribute::new(
        "CircleOuterMotion",
        0x5741_524c_0106,
        VertexFormat::Float32x4,
    ),
];

impl Material2d for CircleMaterial {
    fn vertex_shader() -> ShaderRef {
        shader()
    }

    fn fragment_shader() -> ShaderRef {
        shader()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        _pipeline: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            ATTRIBUTE_SHAPE.at_shader_location(2),
            ATTRIBUTE_RINGS[0].at_shader_location(3),
            ATTRIBUTE_RINGS[1].at_shader_location(4),
            ATTRIBUTE_MOTION[0].at_shader_location(5),
            ATTRIBUTE_MOTION[1].at_shader_location(6),
            ATTRIBUTE_INK.at_shader_location(7),
            ATTRIBUTE_UNDER.at_shader_location(8),
            ATTRIBUTE_TINT.at_shader_location(9),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        Ok(())
    }
}

fn shader() -> ShaderRef {
    ShaderRef::Path(
        AssetPath::from_path_buf(embedded_path!("circles.wesl")).with_source("embedded"),
    )
}

/// The layer's one mesh, its two materials (the circles under the free-glyph layer, and the
/// actors' glyphs' glints over it, [`TOP_Z`]), and the glowing glyphs' atlas: the texture of the
/// last [`frontend::GlowAtlas`] a frame carried (one empty texel before the first).
#[derive(Resource, Debug)]
struct LayerHandles {
    mesh: Handle<Mesh>,
    material: Handle<CircleMaterial>,
    top: Handle<CircleMaterial>,
    glow: Handle<Image>,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CircleMaterial>>,
    mut images: ResMut<Assets<Image>>,
    consoles: Res<Assets<ConsoleMaterial>>,
    console_handles: Res<ConsoleHandles>,
) {
    let glow = consoles::cell_texture(&mut images, TextureFormat::Rgba8Unorm);
    let light_flags = consoles
        .get(&console_handles.map)
        .map(|m| m.light_flags.clone())
        .expect("the map's material exists once the console is set up");
    let mesh = meshes.add(circle_mesh(&[]));
    let new = |top: u32| CircleMaterial {
        params: CircleParams {
            top,
            ..CircleParams::default()
        },
        light_flags: light_flags.clone(),
        glyphs: glow.clone(),
    };
    let (material, top) = (materials.add(new(0)), materials.add(new(1)));
    for (material, z) in [(&material, LAYER_Z), (&top, TOP_Z)] {
        commands.spawn((
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, z),
            // Vertices are in framebuffer pixels, not world space, so culling would be wrong.
            NoFrustumCulling,
        ));
    }
    commands.insert_resource(LayerHandles {
        mesh,
        material,
        top,
        glow,
    });
}

/// Puts the frame's circles on the layer: the glyph atlas and the mesh when the frame carries
/// them (taken out of the frame), and the parameters when they differ from the materials'.
fn present(
    mut frame: ResMut<Presented>,
    mut handles: ResMut<LayerHandles>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CircleMaterial>>,
) {
    let layer = &mut frame.0.circles;
    if let Some(atlas) = layer.glow.take() {
        // A new handle, so the materials know to take the new texture.
        let mut image = Image::new(
            consoles::extent(atlas.size),
            TextureDimension::D2,
            atlas.pixels,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        handles.glow = images.add(image);
    }
    for (handle, top) in [(&handles.material, 0), (&handles.top, 1)] {
        let params = CircleParams::new(layer.params, top);
        if let Some(material) = materials.get(handle)
            && (material.params != params || material.glyphs != handles.glow)
            && let Some(mut material) = materials.get_mut(handle)
        {
            material.params = params;
            material.glyphs = handles.glow.clone();
        }
    }
    if let Some(vertices) = layer.vertices.take()
        && let Some(mut mesh) = meshes.get_mut(&handles.mesh)
    {
        *mesh = circle_mesh(&vertices);
    }
}

/// The frame's quads as a Bevy mesh. An empty layer gets one quad of no size, so the mesh is
/// never empty.
fn circle_mesh(vertices: &[CircleVertex]) -> Mesh {
    let vertices = if vertices.is_empty() {
        &[CircleVertex::default(); 4][..]
    } else {
        vertices
    };
    let column = |f: fn(&CircleVertex) -> [f32; 4]| vertices.iter().map(f).collect::<Vec<_>>();
    let rings = |k: usize| vertices.iter().map(|v| v.rings[k]).collect::<Vec<_>>();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        (vertices.iter())
            .map(|v| [v.position[0], v.position[1], 0.0])
            .collect::<Vec<_>>(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vertices.iter().map(|v| v.local).collect::<Vec<_>>(),
    )
    .with_inserted_attribute(ATTRIBUTE_SHAPE, column(|v| v.shape))
    .with_inserted_attribute(ATTRIBUTE_INK, column(|v| v.ink))
    .with_inserted_attribute(ATTRIBUTE_UNDER, column(|v| v.under))
    .with_inserted_attribute(ATTRIBUTE_TINT, column(|v| v.tint))
    .with_inserted_attribute(ATTRIBUTE_RINGS[0], rings(0))
    .with_inserted_attribute(ATTRIBUTE_RINGS[1], rings(1))
    .with_inserted_attribute(ATTRIBUTE_MOTION[0], column(|v| v.motion[0]))
    .with_inserted_attribute(ATTRIBUTE_MOTION[1], column(|v| v.motion[1]))
    .with_inserted_indices(Indices::U32(quad_indices(vertices.len())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn a_circle_is_one_quad_with_its_values_on_every_corner() {
        let corner = CircleVertex {
            shape: [18.0, 1.0, 3.0, 4.0],
            rings: [[5, 6], [7, 8]],
            ..CircleVertex::default()
        };
        let mesh = circle_mesh(&[corner; 8]);
        assert_eq!(mesh.count_vertices(), 8);
        assert_eq!(mesh.indices().map(Indices::len), Some(12));
        let Some(VertexAttributeValues::Float32x4(shape)) = mesh.attribute(ATTRIBUTE_SHAPE) else {
            panic!("shapes are Float32x4");
        };
        assert_eq!(shape[7], [18.0, 1.0, 3.0, 4.0]);
        let Some(VertexAttributeValues::Uint32x2(hexes)) = mesh.attribute(ATTRIBUTE_RINGS[1])
        else {
            panic!("rings are Uint32x2");
        };
        assert_eq!(hexes[0], [7, 8]);
        assert_eq!(circle_mesh(&[]).count_vertices(), 4, "never empty");
    }

    #[test]
    fn the_uniform_is_the_frames_with_the_pass() {
        let frame = frontend::CircleParams {
            glyph_slot: 60,
            lines: 1,
            schools: [[0.5, 0.25, 0.125, 1.0]; 8],
            ..frontend::CircleParams::default()
        };
        let top = CircleParams::new(frame, 1);
        assert_eq!((top.glyph_slot, top.top, top.lines), (60, 1, 1));
        assert_eq!(top.schools[7], Vec4::new(0.5, 0.25, 0.125, 1.0));
    }
}
