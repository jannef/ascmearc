//! The free-glyph layer (layer 2): glyph quads at arbitrary sub-pixel positions with
//! color, alpha, and scale, for anything that moves between cells or grows beyond its cell.
//!
//! Producers push [`FreeGlyph`]s into [`FreeGlyphs`] each frame (it is emptied in `PreUpdate`). In
//! `PostUpdate` they become one dynamic mesh with one material, so the whole layer is one draw
//! call, above the map grid and below the UI console. Glyphs are drawn in push order.

use super::atlas::{self, GlyphAtlas};
use crate::host::consoles::{self, AtlasTextures};
use bevy::asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, VertexFormat};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, PrimitiveTopology, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin,
};

/// Draw order of the free-glyph layer: above the map grid (0), below the UI console.
pub const LAYER_Z: f32 = 1.0;

/// Atlas slot, flags, band count, and band drift (`f32` bits) of a glyph quad's vertices.
const ATTRIBUTE_GLYPH: MeshVertexAttribute =
    MeshVertexAttribute::new("FreeGlyph", 0x5741_524c_0001, VertexFormat::Uint32x4);

/// A banded glyph's second, third, and fourth colours (linear RGB; alpha unused).
const ATTRIBUTE_BANDS: [MeshVertexAttribute; 3] = [
    MeshVertexAttribute::new("FreeGlyphBand1", 0x5741_524c_0002, VertexFormat::Float32x4),
    MeshVertexAttribute::new("FreeGlyphBand2", 0x5741_524c_0003, VertexFormat::Float32x4),
    MeshVertexAttribute::new("FreeGlyphBand3", 0x5741_524c_0004, VertexFormat::Float32x4),
];

/// Glyph flag: read the 1:1 atlas (whole-pixel position, scale 1). Mirrors `CRISP` in the shader.
const CRISP: u32 = 1;

/// Glyph flag: drawn only over cells under the open sky ([`SkyMask`]), pixel by pixel. Mirrors
/// `SKY` in the shader.
const SKY: u32 = 2;

pub struct FreeGlyphPlugin;

impl Plugin for FreeGlyphPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "free_glyph.wesl");
        app.add_plugins(Material2dPlugin::<FreeGlyphMaterial>::default())
            .init_resource::<FreeGlyphs>()
            .add_systems(Startup, spawn_layer.after(consoles::setup))
            .add_systems(PreUpdate, clear)
            .add_systems(PostUpdate, build_mesh.after(consoles::present));
    }
}

/// One glyph on the free-glyph layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeGlyph {
    /// Framebuffer position (physical pixels) of the top-left corner of the glyph's cell at
    /// scale 1.
    pub pos: Vec2,
    pub ch: char,
    /// Linear color; alpha fades the glyph.
    pub color: LinearRgba,
    /// Scale about the cell center.
    pub scale: f32,
    /// Shear about the cell center: pixels to the right per pixel down (0 upright), so a
    /// vertical stroke leans along a slanted motion (falling rain).
    pub slant: f32,
    /// Rotation about the cell center, in radians, clockwise on screen (y down): a missile's
    /// glyph turned along its flight.
    pub turn: f32,
}

impl FreeGlyph {
    /// Whether the glyph sits exactly on the pixel grid, unscaled and upright, so it can be drawn
    /// 1:1.
    pub fn is_crisp(&self) -> bool {
        self.scale == 1.0 && self.slant == 0.0 && self.turn == 0.0 && self.pos == self.pos.round()
    }
}

/// A glyph drawn in horizontal colour bands, top first (a composite animated thing): the glyph's
/// own colour is the first band, `more` the next `count - 1`. The bands lie over the rows a capital
/// letter covers; `drift` (in band heights) moves the borders between them up or down, never past
/// the glyph's top or bottom band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    pub more: [LinearRgba; 3],
    /// How many bands, the first included: fewer than 2 draws the glyph in one colour.
    pub count: u8,
    pub drift: f32,
}

impl Bands {
    /// One colour: the glyph's.
    pub const NONE: Bands = Bands {
        more: [LinearRgba::NONE; 3],
        count: 0,
        drift: 0.0,
    };
}

/// The cells under the open sky, for glyphs pushed with [`FreeGlyphs::push_under_sky`]: a
/// falling raindrop is cut off pixel by pixel where it crosses into a roofed cell or a wall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyMask {
    /// Framebuffer position (physical pixels) of the top-left corner of cell (0, 0).
    pub origin: Vec2,
    /// Cell size in physical pixels.
    pub cell: Vec2,
    /// Columns and rows of `open`.
    pub size: UVec2,
    /// Row-major: whether the cell is under the open sky. Everything outside is not.
    pub open: Vec<bool>,
}

/// The glyphs to draw this frame, in order, and where they may appear.
#[derive(Resource, Debug, Default)]
pub struct FreeGlyphs {
    /// Each glyph with its bands and whether it is drawn only under the sky.
    glyphs: Vec<(FreeGlyph, Bands, bool)>,
    /// Framebuffer rectangle outside of which nothing is drawn.
    pub clip: Rect,
    /// Where glyphs pushed with [`FreeGlyphs::push_under_sky`] may appear (set by the rain).
    pub sky: SkyMask,
}

impl FreeGlyphs {
    pub fn push(&mut self, glyph: FreeGlyph) {
        self.glyphs.push((glyph, Bands::NONE, false));
    }

    /// Pushes `glyph` drawn in `bands`.
    pub fn push_banded(&mut self, glyph: FreeGlyph, bands: Bands) {
        self.glyphs.push((glyph, bands, false));
    }

    /// Pushes `glyph` drawn only over the cells of [`FreeGlyphs::sky`] under the open sky.
    pub fn push_under_sky(&mut self, glyph: FreeGlyph) {
        self.glyphs.push((glyph, Bands::NONE, true));
    }
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct FreeGlyphParams {
    pub clip_min: Vec2,
    pub clip_max: Vec2,
    pub cell_size: Vec2,
    pub atlas_columns: u32,
    pub supersample: u32,
    /// The rows a capital letter covers, top and bottom: where colour bands lie.
    pub ink: Vec2,
    /// [`SkyMask::origin`] and [`SkyMask::cell`].
    pub sky_origin: Vec2,
    pub sky_cell: Vec2,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FreeGlyphMaterial {
    #[uniform(0)]
    pub params: FreeGlyphParams,
    #[texture(1, sample_type = "float", filterable = false)]
    pub atlas: Handle<Image>,
    #[texture(2, sample_type = "float", filterable = true)]
    #[sampler(3)]
    pub smooth_atlas: Handle<Image>,
    /// [`SkyMask::open`] as one `R8Unorm` texel a cell (255 open).
    #[texture(4, sample_type = "float", filterable = false)]
    pub sky: Handle<Image>,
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

fn spawn_layer(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FreeGlyphMaterial>>,
    mut images: ResMut<Assets<Image>>,
    atlas: Res<GlyphAtlas>,
    textures: Res<AtlasTextures>,
) {
    let mesh = meshes.add(glyph_mesh(&[], atlas.cell.as_vec2(), |_| 0));
    // No cell is open until the rain says so.
    let sky = images.add(Image::new_fill(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0],
        TextureFormat::R8Unorm,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ));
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

fn clear(mut free: ResMut<FreeGlyphs>) {
    free.glyphs.clear();
}

/// Builds the layer's mesh from this frame's glyphs (only when they changed).
fn build_mesh(
    free: Res<FreeGlyphs>,
    (atlas, textures): (Res<GlyphAtlas>, Res<AtlasTextures>),
    handles: Res<LayerHandles>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FreeGlyphMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut built: Local<Option<(Vec<(FreeGlyph, Bands, bool)>, UVec2)>>,
    mut sky: Local<(UVec2, Vec<bool>)>,
) {
    let params = FreeGlyphParams {
        clip_min: free.clip.min,
        clip_max: free.clip.max,
        cell_size: atlas.cell.as_vec2(),
        atlas_columns: atlas.columns,
        supersample: atlas::SUPERSAMPLE,
        ink: atlas.cap,
        sky_origin: free.sky.origin,
        sky_cell: free.sky.cell.max(Vec2::ONE),
    };
    if (sky.0 != free.sky.size || sky.1 != free.sky.open)
        && let Some(mut image) = images.get_mut(&handles.sky)
    {
        *sky = (free.sky.size, free.sky.open.clone());
        let size = Extent3d {
            width: free.sky.size.x.max(1),
            height: free.sky.size.y.max(1),
            depth_or_array_layers: 1,
        };
        let mut data: Vec<u8> = free
            .sky
            .open
            .iter()
            .map(|&o| if o { 255 } else { 0 })
            .collect();
        data.resize((size.width * size.height) as usize, 0);
        if image.texture_descriptor.size != size {
            image.texture_descriptor.size = size;
        }
        image.data = Some(data);
    }
    if let Some(material) = materials.get(&handles.material)
        && (material.params != params || material.atlas != textures.crisp)
        && let Some(mut material) = materials.get_mut(&handles.material)
    {
        material.params = params;
        material.atlas = textures.crisp.clone();
        material.smooth_atlas = textures.smooth.clone();
    }

    let key = (free.glyphs.clone(), atlas.cell);
    if built.as_ref() == Some(&key) {
        return;
    }
    if let Some(mut mesh) = meshes.get_mut(&handles.mesh) {
        *mesh = glyph_mesh(&free.glyphs, atlas.cell.as_vec2(), |c| atlas.glyph(c));
    }
    *built = Some(key);
}

/// One quad per glyph. An empty layer gets a single invisible quad, so the mesh is never empty.
fn glyph_mesh(glyphs: &[(FreeGlyph, Bands, bool)], cell: Vec2, slot: impl Fn(char) -> u16) -> Mesh {
    const HIDDEN: (FreeGlyph, Bands, bool) = (
        FreeGlyph {
            pos: Vec2::ZERO,
            ch: ' ',
            color: LinearRgba::NONE,
            scale: 1.0,
            slant: 0.0,
            turn: 0.0,
        },
        Bands::NONE,
        false,
    );
    let glyphs = if glyphs.is_empty() {
        &[HIDDEN][..]
    } else {
        glyphs
    };
    let n = glyphs.len();
    let (mut positions, mut locals, mut colors, mut data, mut indices) = (
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 6),
    );
    let mut bands: [Vec<[f32; 4]>; 3] = Default::default();
    for (i, (g, b, under_sky)) in glyphs.iter().enumerate() {
        let size = cell * g.scale;
        let min = g.pos + (cell - size) * 0.5;
        let max = min + size;
        let middle = (min.y + max.y) * 0.5;
        let center = (min + max) * 0.5;
        let turn = Vec2::from_angle(g.turn);
        let flags = if g.is_crisp() { CRISP } else { 0 } | if *under_sky { SKY } else { 0 };
        for (corner, local) in [
            (Vec2::new(min.x, min.y), Vec2::ZERO),
            (Vec2::new(max.x, min.y), Vec2::new(cell.x, 0.0)),
            (Vec2::new(max.x, max.y), cell),
            (Vec2::new(min.x, max.y), Vec2::new(0.0, cell.y)),
        ] {
            let x = corner.x + g.slant * (corner.y - middle);
            let at = center + turn.rotate(Vec2::new(x, corner.y) - center);
            positions.push([at.x, at.y, 0.0]);
            locals.push(local.to_array());
            colors.push(g.color.to_f32_array());
            let count = u32::from(b.count.min(4));
            data.push([u32::from(slot(g.ch)), flags, count, b.drift.to_bits()]);
            for (band, color) in bands.iter_mut().zip(b.more) {
                band.push(color.to_f32_array());
            }
        }
        let base = (i * 4) as u32;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, locals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(ATTRIBUTE_GLYPH, data)
    .with_inserted_attribute(ATTRIBUTE_BANDS[0], std::mem::take(&mut bands[0]))
    .with_inserted_attribute(ATTRIBUTE_BANDS[1], std::mem::take(&mut bands[1]))
    .with_inserted_attribute(ATTRIBUTE_BANDS[2], std::mem::take(&mut bands[2]))
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn shader_constants_match() {
        let src = include_str!("free_glyph.wesl");
        assert_eq!(crate::render::wesl_const(src, "CRISP"), CRISP as f32);
        assert_eq!(crate::render::wesl_const(src, "SKY"), SKY as f32);
    }

    fn glyph(pos: Vec2, scale: f32) -> FreeGlyph {
        FreeGlyph {
            pos,
            ch: '@',
            color: LinearRgba::WHITE,
            scale,
            slant: 0.0,
            turn: 0.0,
        }
    }

    #[test]
    fn crisp_only_on_whole_pixels_at_scale_one() {
        assert!(glyph(Vec2::new(10.0, 20.0), 1.0).is_crisp());
        assert!(!glyph(Vec2::new(10.5, 20.0), 1.0).is_crisp());
        assert!(!glyph(Vec2::new(10.0, 20.0), 1.1).is_crisp());
        let turned = FreeGlyph {
            turn: 0.5,
            ..glyph(Vec2::new(10.0, 20.0), 1.0)
        };
        assert!(!turned.is_crisp());
    }

    #[test]
    fn turned_quads_rotate_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let g = FreeGlyph {
            turn: std::f32::consts::FRAC_PI_2,
            ..glyph(Vec2::new(100.0, 40.0), 1.0)
        };
        let mesh = glyph_mesh(&[(g, Bands::NONE, false)], cell, |_| 3);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions are Float32x3");
        };
        // A quarter turn clockwise (y down): the top-left corner swings to the top right.
        let near =
            |a: [f32; 3], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
        assert!(near(p[0], [115.0, 45.0]), "{:?}", p[0]);
        assert!(near(p[2], [95.0, 55.0]), "{:?}", p[2]);
    }

    #[test]
    fn scaled_quads_grow_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let mesh = glyph_mesh(
            &[(glyph(Vec2::new(100.0, 40.0), 1.5), Bands::NONE, false)],
            cell,
            |_| 3,
        );
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions are Float32x3");
        };
        assert_eq!(p[0], [97.5, 35.0, 0.0]);
        assert_eq!(p[2], [112.5, 65.0, 0.0]);
        let Some(VertexAttributeValues::Uint32x4(d)) = mesh.attribute(ATTRIBUTE_GLYPH) else {
            panic!("glyph data is Uint32x4");
        };
        assert_eq!(d[0], [3, 0, 0, 0]);
        assert_eq!(mesh.indices().map(Indices::len), Some(6));
    }

    #[test]
    fn slanted_quads_lean_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let g = FreeGlyph {
            slant: -0.25,
            ..glyph(Vec2::new(100.0, 40.0), 1.0)
        };
        assert!(!g.is_crisp());
        let mesh = glyph_mesh(&[(g, Bands::NONE, false)], cell, |_| 3);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions are Float32x3");
        };
        // The top leans right, the bottom left: a stroke falling down and to the left.
        assert_eq!(p[0], [102.5, 40.0, 0.0]);
        assert_eq!(p[1], [112.5, 40.0, 0.0]);
        assert_eq!(p[2], [107.5, 60.0, 0.0]);
        assert_eq!(p[3], [97.5, 60.0, 0.0]);
    }

    #[test]
    fn empty_layer_has_one_invisible_quad() {
        let mesh = glyph_mesh(&[], Vec2::new(10.0, 20.0), |_| 0);
        assert_eq!(mesh.count_vertices(), 4);
        let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("colors are Float32x4");
        };
        assert_eq!(c[0][3], 0.0);
    }

    #[test]
    fn banded_glyphs_carry_their_colours_on_every_vertex() {
        let red = LinearRgba::rgb(1.0, 0.0, 0.0);
        let bands = Bands {
            more: [red, LinearRgba::BLUE, LinearRgba::NONE],
            count: 3,
            drift: 0.25,
        };
        let plain = glyph(Vec2::ZERO, 1.0);
        let mesh = glyph_mesh(
            &[(plain, Bands::NONE, false), (plain, bands, false)],
            Vec2::new(10.0, 20.0),
            |_| 3,
        );
        let Some(VertexAttributeValues::Uint32x4(d)) = mesh.attribute(ATTRIBUTE_GLYPH) else {
            panic!("glyph data is Uint32x4");
        };
        assert_eq!(d[0][2], 0, "one colour");
        assert_eq!(d[7], [3, CRISP, 3, 0.25f32.to_bits()]);
        let Some(VertexAttributeValues::Float32x4(b)) = mesh.attribute(ATTRIBUTE_BANDS[1]) else {
            panic!("bands are Float32x4");
        };
        assert_eq!(b.len(), 8);
        assert_eq!(b[4], LinearRgba::BLUE.to_f32_array());
    }
}
