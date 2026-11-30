//! The Bevy host's glow layer: one dynamic mesh drawn with two materials, under the free-glyph
//! layer (the glyphs' halos) and again over it (the glints on the glyphs). [`present`] puts what
//! the frame carries into them (`Frame::glow`: the quads' vertices, the shader parameters, the
//! glowing glyphs' atlas). The map's light flags are read from the map console's material.
//! Nothing here reads the client: only the [`Frame`](crate::frontend::Frame).

use super::Presented;
use super::consoles::{self, ConsoleHandles, ConsoleMaterial};
use super::free_glyphs::quad_indices;
use crate::frontend::{self, GlowVertex};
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

/// Draw order of the glints on the glowing glyphs: over the free-glyph layer (1), under the post
/// tint (1.5) and the UI console.
const TOP_Z: f32 = 1.2;

pub struct GlowPlugin;

impl Plugin for GlowPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "glow.wesl");
        app.add_plugins(Material2dPlugin::<GlowMaterial>::default())
            .add_systems(Startup, setup.after(consoles::setup))
            .add_systems(PostUpdate, present);
    }
}

/// The glow shader's uniform, laid out by `ShaderType` from the frame's
/// [`frontend::GlowParams`] (`glow.wesl` has the same struct), and `top`, the host's own.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct GlowParams {
    clip_min: Vec2,
    clip_max: Vec2,
    grid_origin: Vec2,
    cell_size: Vec2,
    glyph_slot: u32,
    glyph_pad: u32,
    columns: u32,
    glyph_square: f32,
    bloom: f32,
    /// 1 for the pass over the free-glyph layer, which draws the glyphs' glints alone; 0 for
    /// the halos under it.
    top: u32,
}

impl GlowParams {
    fn new(p: frontend::GlowParams, top: u32) -> Self {
        Self {
            clip_min: p.clip_min.into(),
            clip_max: p.clip_max.into(),
            grid_origin: p.grid_origin.into(),
            cell_size: p.cell_size.into(),
            glyph_slot: p.glyph_slot,
            glyph_pad: p.glyph_pad,
            columns: p.columns,
            glyph_square: p.glyph_square,
            bloom: p.bloom,
            top,
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct GlowMaterial {
    #[uniform(0)]
    params: GlowParams,
    /// The map's per-cell flags (`Frame::light`: visible, opaque, occupied), shared with the
    /// map's material.
    #[texture(1, sample_type = "u_int")]
    light_flags: Handle<Image>,
    /// The glowing glyphs' atlas (`Glow::atlas`).
    #[texture(2, sample_type = "float", filterable = true)]
    #[sampler(3)]
    glyphs: Handle<Image>,
}

/// [`GlowVertex::cell`].
const ATTRIBUTE_CELL: MeshVertexAttribute =
    MeshVertexAttribute::new("GlowCell", 0x5741_524c_0101, VertexFormat::Float32x4);
/// [`GlowVertex::color`].
const ATTRIBUTE_COLOR: MeshVertexAttribute =
    MeshVertexAttribute::new("GlowColor", 0x5741_524c_010a, VertexFormat::Float32x4);
/// [`GlowVertex::glyph`]: per vertex, not a uniform (the time with it), so the material never
/// changes from frame to frame.
const ATTRIBUTE_GLYPH: MeshVertexAttribute =
    MeshVertexAttribute::new("GlowGlyph", 0x5741_524c_0107, VertexFormat::Float32x3);

impl Material2d for GlowMaterial {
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
            ATTRIBUTE_CELL.at_shader_location(2),
            ATTRIBUTE_COLOR.at_shader_location(3),
            ATTRIBUTE_GLYPH.at_shader_location(4),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        Ok(())
    }
}

fn shader() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("glow.wesl")).with_source("embedded"))
}

/// The layer's one mesh, its two materials (the halos under the free-glyph layer, and the
/// glyphs' glints over it, [`TOP_Z`]), and the glowing glyphs' atlas: the texture of the last
/// [`frontend::GlowAtlas`] a frame carried (one empty texel before the first).
#[derive(Resource, Debug)]
struct LayerHandles {
    mesh: Handle<Mesh>,
    material: Handle<GlowMaterial>,
    top: Handle<GlowMaterial>,
    glow: Handle<Image>,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GlowMaterial>>,
    mut images: ResMut<Assets<Image>>,
    consoles: Res<Assets<ConsoleMaterial>>,
    console_handles: Res<ConsoleHandles>,
) {
    let glow = consoles::cell_texture(&mut images, TextureFormat::Rgba8Unorm);
    let light_flags = consoles
        .get(&console_handles.map)
        .map(|m| m.light_flags.clone())
        .expect("the map's material exists once the console is set up");
    let mesh = meshes.add(glow_mesh(&[]));
    let new = |top: u32| GlowMaterial {
        params: GlowParams {
            top,
            ..GlowParams::default()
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

/// Puts the frame's glows on the layer: the glyph atlas and the mesh when the frame carries
/// them (taken out of the frame), and the parameters when they differ from the materials'.
fn present(
    mut frame: ResMut<Presented>,
    mut handles: ResMut<LayerHandles>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GlowMaterial>>,
) {
    let layer = &mut frame.0.glow;
    if let Some(atlas) = layer.atlas.take() {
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
        let params = GlowParams::new(layer.params, top);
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
        *mesh = glow_mesh(&vertices);
    }
}

/// The frame's quads as a Bevy mesh. An empty layer gets one quad of no size, so the mesh is
/// never empty.
fn glow_mesh(vertices: &[GlowVertex]) -> Mesh {
    let vertices = if vertices.is_empty() {
        &[GlowVertex::default(); 4][..]
    } else {
        vertices
    };
    let column = |f: fn(&GlowVertex) -> [f32; 4]| vertices.iter().map(f).collect::<Vec<_>>();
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
    .with_inserted_attribute(ATTRIBUTE_CELL, column(|v| v.cell))
    .with_inserted_attribute(ATTRIBUTE_COLOR, column(|v| v.color))
    .with_inserted_attribute(
        ATTRIBUTE_GLYPH,
        vertices.iter().map(|v| v.glyph).collect::<Vec<_>>(),
    )
    .with_inserted_indices(Indices::U32(quad_indices(vertices.len())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn a_glow_is_one_quad_with_its_values_on_every_corner() {
        let corner = GlowVertex {
            cell: [3.0, 4.0, 1.0, 0.0],
            glyph: [5.0, 6.0, 1.0],
            ..GlowVertex::default()
        };
        let mesh = glow_mesh(&[corner; 8]);
        assert_eq!(mesh.count_vertices(), 8);
        assert_eq!(mesh.indices().map(Indices::len), Some(12));
        let Some(VertexAttributeValues::Float32x4(cell)) = mesh.attribute(ATTRIBUTE_CELL) else {
            panic!("cells are Float32x4");
        };
        assert_eq!(cell[7], [3.0, 4.0, 1.0, 0.0]);
        let Some(VertexAttributeValues::Float32x3(glyph)) = mesh.attribute(ATTRIBUTE_GLYPH) else {
            panic!("glyphs are Float32x3");
        };
        assert_eq!(glyph[0], [5.0, 6.0, 1.0]);
        assert_eq!(glow_mesh(&[]).count_vertices(), 4, "never empty");
    }

    #[test]
    fn the_uniform_is_the_frames_with_the_pass() {
        let frame = frontend::GlowParams {
            glyph_slot: 60,
            bloom: 1.0,
            ..frontend::GlowParams::default()
        };
        let top = GlowParams::new(frame, 1);
        assert_eq!((top.glyph_slot, top.top, top.bloom), (60, 1, 1.0));
    }
}
