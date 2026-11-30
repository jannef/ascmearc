//! The Bevy host's free-glyph layer: one dynamic mesh with one material, so the whole layer is
//! one draw call, above the map grid and below the UI console. [`present`] puts what the frame
//! carries into them (`Frame::glyphs`: the quads' vertices, the shader parameters, the sky
//! mask). Nothing here reads the client: only the [`Frame`](crate::frontend::Frame).

use super::Presented;
use super::consoles::{self, AtlasTextures};
use crate::frontend::{self, GlyphVertex};
use bevy::asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, VertexFormat};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{
    AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin,
};

/// Draw order of the free-glyph layer: above the map grid (0), below the UI console.
const LAYER_Z: f32 = 1.0;

/// [`GlyphVertex::glyph`]: atlas slot, flags, band count, and band drift (`f32` bits).
const ATTRIBUTE_GLYPH: MeshVertexAttribute =
    MeshVertexAttribute::new("FreeGlyph", 0x5741_524c_0001, VertexFormat::Uint32x4);

/// [`GlyphVertex::bands`]: a banded glyph's second, third, and fourth colours.
const ATTRIBUTE_BANDS: [MeshVertexAttribute; 3] = [
    MeshVertexAttribute::new("FreeGlyphBand1", 0x5741_524c_0002, VertexFormat::Float32x4),
    MeshVertexAttribute::new("FreeGlyphBand2", 0x5741_524c_0003, VertexFormat::Float32x4),
    MeshVertexAttribute::new("FreeGlyphBand3", 0x5741_524c_0004, VertexFormat::Float32x4),
];

pub struct FreeGlyphsPlugin;

impl Plugin for FreeGlyphsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "free_glyph.wesl");
        app.add_plugins(Material2dPlugin::<FreeGlyphMaterial>::default())
            .add_systems(Startup, setup.after(consoles::setup))
            .add_systems(PostUpdate, present.after(consoles::present));
    }
}

/// The free-glyph shader's uniform, laid out by `ShaderType` from the frame's
/// [`frontend::FreeGlyphParams`], field for field (`free_glyph.wesl` has the same struct).
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct FreeGlyphParams {
    clip_min: Vec2,
    clip_max: Vec2,
    cell_size: Vec2,
    atlas_columns: u32,
    supersample: u32,
    ink: Vec2,
    sky_origin: Vec2,
    sky_cell: Vec2,
}

impl From<frontend::FreeGlyphParams> for FreeGlyphParams {
    fn from(p: frontend::FreeGlyphParams) -> Self {
        Self {
            clip_min: p.clip_min.into(),
            clip_max: p.clip_max.into(),
            cell_size: p.cell_size.into(),
            atlas_columns: p.atlas_columns,
            supersample: p.supersample,
            ink: p.ink.into(),
            sky_origin: p.sky_origin.into(),
            sky_cell: p.sky_cell.into(),
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct FreeGlyphMaterial {
    #[uniform(0)]
    params: FreeGlyphParams,
    #[texture(1, sample_type = "float", filterable = false)]
    atlas: Handle<Image>,
    #[texture(2, sample_type = "float", filterable = true)]
    #[sampler(3)]
    smooth_atlas: Handle<Image>,
    /// The sky mask (`FreeGlyphs::sky`) as one `R8Unorm` texel a cell (255 open).
    #[texture(4, sample_type = "float", filterable = false)]
    sky: Handle<Image>,
}

impl Material2d for FreeGlyphMaterial {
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
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
            ATTRIBUTE_GLYPH.at_shader_location(3),
            ATTRIBUTE_BANDS[0].at_shader_location(4),
            ATTRIBUTE_BANDS[1].at_shader_location(5),
            ATTRIBUTE_BANDS[2].at_shader_location(6),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        Ok(())
    }
}

fn shader() -> ShaderRef {
    ShaderRef::Path(
        AssetPath::from_path_buf(embedded_path!("free_glyph.wesl")).with_source("embedded"),
    )
}

/// The layer's mesh and material.
#[derive(Resource, Debug)]
struct LayerHandles {
    mesh: Handle<Mesh>,
    material: Handle<FreeGlyphMaterial>,
    sky: Handle<Image>,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FreeGlyphMaterial>>,
    mut images: ResMut<Assets<Image>>,
    textures: Res<AtlasTextures>,
) {
    let mesh = meshes.add(glyph_mesh(&[]));
    // No cell is open until a frame says so.
    let sky = consoles::cell_texture(&mut images, TextureFormat::R8Unorm);
    let material = materials.add(FreeGlyphMaterial {
        params: FreeGlyphParams::default(),
        atlas: textures.crisp.clone(),
        smooth_atlas: textures.smooth.clone(),
        sky: sky.clone(),
    });
    commands.spawn((
        Mesh2d(mesh.clone()),
        MeshMaterial2d(material.clone()),
        Transform::from_xyz(0.0, 0.0, LAYER_Z),
        // Vertices are in framebuffer pixels, not world space, so culling would be wrong.
        NoFrustumCulling,
    ));
    commands.insert_resource(LayerHandles {
        mesh,
        material,
        sky,
    });
}

/// Puts the frame's free glyphs on the layer: the parameters and the atlas when they differ
/// from the material's, and the mesh and the sky mask when the frame carries them (taken out
/// of the frame).
fn present(
    mut frame: ResMut<Presented>,
    textures: Res<AtlasTextures>,
    handles: Res<LayerHandles>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FreeGlyphMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let layer = &mut frame.0.glyphs;
    if let Some(sky) = layer.sky.take() {
        consoles::set_texels(&mut images, &handles.sky, sky.size, sky.pixels);
    }
    let params = FreeGlyphParams::from(layer.params);
    if let Some(material) = materials.get(&handles.material)
        && (material.params != params || material.atlas != textures.crisp)
        && let Some(mut material) = materials.get_mut(&handles.material)
    {
        material.params = params;
        material.atlas = textures.crisp.clone();
        material.smooth_atlas = textures.smooth.clone();
    }
    if let Some(vertices) = layer.vertices.take()
        && let Some(mut mesh) = meshes.get_mut(&handles.mesh)
    {
        *mesh = glyph_mesh(&vertices);
    }
}

/// The frame's quads as a Bevy mesh. An empty layer gets one quad of no size, so the mesh is
/// never empty.
fn glyph_mesh(vertices: &[GlyphVertex]) -> Mesh {
    let vertices = if vertices.is_empty() {
        &[GlyphVertex::default(); 4][..]
    } else {
        vertices
    };
    let column = |f: fn(&GlyphVertex) -> [f32; 4]| vertices.iter().map(f).collect::<Vec<_>>();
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, column(|v| v.color))
    .with_inserted_attribute(
        ATTRIBUTE_GLYPH,
        vertices.iter().map(|v| v.glyph).collect::<Vec<_>>(),
    )
    .with_inserted_attribute(ATTRIBUTE_BANDS[0], column(|v| v.bands[0]))
    .with_inserted_attribute(ATTRIBUTE_BANDS[1], column(|v| v.bands[1]))
    .with_inserted_attribute(ATTRIBUTE_BANDS[2], column(|v| v.bands[2]))
    .with_inserted_indices(Indices::U32(quad_indices(vertices.len())))
}

/// The indices of `vertices / 4` quads: each the triangles `0 1 2` and `0 2 3` of its corners.
pub(super) fn quad_indices(vertices: usize) -> Vec<u32> {
    (0..(vertices / 4) as u32)
        .flat_map(|quad| [0, 1, 2, 0, 2, 3].map(|corner| quad * 4 + corner))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn a_quad_is_four_vertices_and_two_triangles() {
        let corner = |x: f32, y: f32| GlyphVertex {
            position: [x, y],
            glyph: [7, 1, 0, 0],
            ..GlyphVertex::default()
        };
        let quad = [
            corner(1.0, 2.0),
            corner(3.0, 2.0),
            corner(3.0, 4.0),
            corner(1.0, 4.0),
        ];
        let two = [quad, quad].concat();
        let mesh = glyph_mesh(&two);
        assert_eq!(mesh.count_vertices(), 8);
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("indices are u32");
        };
        assert_eq!(indices[..], [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions are Float32x3");
        };
        assert_eq!(p[2], [3.0, 4.0, 0.0]);
        let Some(VertexAttributeValues::Uint32x4(d)) = mesh.attribute(ATTRIBUTE_GLYPH) else {
            panic!("glyph data is Uint32x4");
        };
        assert_eq!(d[5], [7, 1, 0, 0]);
    }

    #[test]
    fn an_empty_layer_has_one_quad_of_no_size() {
        let mesh = glyph_mesh(&[]);
        assert_eq!(mesh.count_vertices(), 4);
        assert_eq!(mesh.indices().map(Indices::len), Some(6));
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions are Float32x3");
        };
        assert!(p.iter().all(|p| *p == [0.0; 3]));
    }
}
