//! The Bevy host's consoles: the camera, the two console quads and their material and shader
//! (`console.wesl`, with `lighting.wesl`), the glyph atlas's textures, and [`present`], which
//! puts what the frame carries into them (`Frame::atlas`, `anims`, `map`, `light`, `ui`).
//! Nothing here reads the client: only the [`Frame`](crate::frontend::Frame).

use super::Presented;
use crate::capture::CaptureTarget;
use crate::frontend;
use bevy::asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path};
use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::{ImageSampler, TextureFormatPixelInfo};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::{ShaderRef, load_shader_library};
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

/// Draw order of the map grid (bottom layer).
const MAP_Z: f32 = 0.0;

/// Draw order of the UI console (above the free-glyph layer).
const UI_Z: f32 = 2.0;

pub struct ConsolesPlugin;

impl Plugin for ConsolesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "console.wesl");
        // The visual lighting, which the console shader imports.
        load_shader_library!(app, "lighting.wesl");
        app.add_plugins(Material2dPlugin::<ConsoleMaterial>::default())
            .insert_resource(ClearColor(Color::BLACK))
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, present);
    }
}

/// The console shader's uniform, laid out by `ShaderType` from the frame's
/// [`frontend::ConsoleParams`], field for field (`console.wesl` has the same struct).
#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct ConsoleParams {
    origin: Vec2,
    cell_size: Vec2,
    clip_min: Vec2,
    clip_max: Vec2,
    grid_size: UVec2,
    atlas_columns: u32,
    supersample: u32,
    time: f32,
    glow_gain: f32,
    haze_px: f32,
    level_origin: IVec2,
    dim: f32,
    blur_px: f32,
}

impl From<frontend::ConsoleParams> for ConsoleParams {
    fn from(p: frontend::ConsoleParams) -> Self {
        Self {
            origin: p.origin.into(),
            cell_size: p.cell_size.into(),
            clip_min: p.clip_min.into(),
            clip_max: p.clip_max.into(),
            grid_size: p.grid_size.into(),
            atlas_columns: p.atlas_columns,
            supersample: p.supersample,
            time: p.time,
            glow_gain: p.glow_gain,
            haze_px: p.haze_px,
            level_origin: p.level_origin.into(),
            dim: p.dim,
            blur_px: p.blur_px,
        }
    }
}

/// One grid animation in the shader's uniform ([`frontend::GridAnim`]).
#[derive(ShaderType, Clone, Copy, Debug, Default)]
struct GridAnim {
    kind: u32,
    speed: f32,
    amount: f32,
    frame_count: u32,
    color: Vec4,
    frames: UVec4,
    glint: f32,
}

/// The console shader's animation table (a uniform).
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct GridAnimTable {
    entries: [GridAnim; frontend::GRID_ANIMS],
}

impl From<&frontend::GridAnims> for GridAnimTable {
    fn from(anims: &frontend::GridAnims) -> Self {
        Self {
            entries: anims.map(|a| GridAnim {
                kind: a.kind,
                speed: a.speed,
                amount: a.amount,
                frame_count: a.frame_count,
                color: a.color.into(),
                frames: a.frames.into(),
                glint: a.glint,
            }),
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ConsoleMaterial {
    #[uniform(0)]
    pub params: ConsoleParams,
    #[texture(1, sample_type = "float", filterable = false)]
    pub atlas: Handle<Image>,
    #[texture(2, sample_type = "u_int")]
    pub glyphs: Handle<Image>,
    #[texture(3, sample_type = "float", filterable = false)]
    pub fg: Handle<Image>,
    #[texture(4, sample_type = "float", filterable = false)]
    pub bg: Handle<Image>,
    #[texture(5, sample_type = "u_int")]
    pub anims: Handle<Image>,
    #[texture(6, sample_type = "float", filterable = true)]
    #[sampler(7)]
    pub smooth_atlas: Handle<Image>,
    #[uniform(8)]
    pub anim_table: GridAnimTable,
    /// Visual light per cell (`Frame::light`); 1×1 on consoles that are not lit.
    #[texture(9, sample_type = "float", filterable = false)]
    pub light: Handle<Image>,
    #[texture(10, sample_type = "u_int")]
    pub light_flags: Handle<Image>,
}

impl Material2d for ConsoleMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("console.wesl")).with_source("embedded"),
        )
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Materials of the two console quads.
#[derive(Resource)]
pub struct ConsoleHandles {
    pub map: Handle<ConsoleMaterial>,
    ui: Handle<ConsoleMaterial>,
}

/// The glyph atlas on the GPU: the textures of the last [`frontend::Atlas`] a frame carried
/// (one empty texel each before the first). New handles with every atlas, so a material that
/// reads them knows to take the new ones.
#[derive(Resource, Debug)]
pub struct AtlasTextures {
    /// 1:1 atlas, read with integer texel addressing.
    pub crisp: Handle<Image>,
    /// The supersampled atlas with the same slot layout, read with linear filtering.
    pub smooth: Handle<Image>,
}

impl AtlasTextures {
    fn new(atlas: frontend::Atlas, images: &mut Assets<Image>) -> Self {
        let image = |bitmap: frontend::Bitmap| {
            Image::new(
                extent(bitmap.size),
                TextureDimension::D2,
                bitmap.pixels,
                TextureFormat::R8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            )
        };
        let mut smooth = image(atlas.smooth);
        smooth.sampler = ImageSampler::linear();
        Self {
            crisp: images.add(image(atlas.crisp)),
            smooth: images.add(smooth),
        }
    }
}

pub(super) fn extent([width, height]: [u32; 2]) -> Extent3d {
    Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// The console quads are drawn far larger than any window; the shader decides what each pixel
/// shows from its framebuffer position, so a quad only needs to cover the screen.
const QUAD_SIZE: f32 = 1.0e6;

/// A 1×1 texture of zeros, until a frame carries its texels.
pub(super) fn cell_texture(images: &mut Assets<Image>, format: TextureFormat) -> Handle<Image> {
    images.add(Image::new_fill(
        extent([1, 1]),
        TextureDimension::D2,
        &vec![0; format.pixel_size().unwrap_or(4)],
        format,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ))
}

fn console_material(images: &mut Assets<Image>, atlas: &AtlasTextures) -> ConsoleMaterial {
    ConsoleMaterial {
        params: ConsoleParams::default(),
        atlas: atlas.crisp.clone(),
        glyphs: cell_texture(images, TextureFormat::Rgba8Uint),
        fg: cell_texture(images, TextureFormat::Rgba8UnormSrgb),
        bg: cell_texture(images, TextureFormat::Rgba8UnormSrgb),
        anims: cell_texture(images, TextureFormat::Rgba8Uint),
        smooth_atlas: atlas.smooth.clone(),
        anim_table: (&[frontend::GridAnim::default(); frontend::GRID_ANIMS]).into(),
        light: cell_texture(images, TextureFormat::Rgba32Float),
        light_flags: cell_texture(images, TextureFormat::Rgba8Uint),
    }
}

/// The camera and the two console quads, with nothing in them until the first frame. The camera
/// draws nothing yet: the host turns it on when it has told the client the surface's size
/// (`host.rs::collect`), since no frame before that is one to show.
pub(crate) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ConsoleMaterial>>,
    capture: Option<Res<CaptureTarget>>,
) {
    let asleep = Camera {
        is_active: false,
        ..Camera::default()
    };
    let mut camera = commands.spawn((Camera2d, asleep, Tonemapping::None));
    if let Some(capture) = capture {
        camera.insert(RenderTarget::Image(capture.0.clone().into()));
    }

    let atlas = AtlasTextures {
        crisp: cell_texture(&mut images, TextureFormat::R8Unorm),
        smooth: cell_texture(&mut images, TextureFormat::R8Unorm),
    };
    let quad = meshes.add(Rectangle::new(QUAD_SIZE, QUAD_SIZE));
    let map = materials.add(console_material(&mut images, &atlas));
    let ui = materials.add(console_material(&mut images, &atlas));
    for (material, z) in [(&map, MAP_Z), (&ui, UI_Z)] {
        commands.spawn((
            Mesh2d(quad.clone()),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, z),
        ));
    }
    commands.insert_resource(ConsoleHandles { map, ui });
    commands.insert_resource(atlas);
}

/// Puts the frame's layers into the textures and materials: the shader parameters every frame,
/// and whatever else the frame carries because it changed (taken out of the frame: the bytes
/// go to the textures as they are).
pub(crate) fn present(
    mut frame: ResMut<Presented>,
    handles: Res<ConsoleHandles>,
    mut atlas: ResMut<AtlasTextures>,
    mut materials: ResMut<Assets<ConsoleMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let frame = &mut frame.0;
    if let Some(bitmaps) = frame.atlas.take() {
        *atlas = AtlasTextures::new(bitmaps, &mut images);
    }
    let anims = frame.anims.take().map(|anims| GridAnimTable::from(&*anims));
    let light = frame.light.take();
    for (handle, console, light) in [
        (&handles.ui, &mut frame.ui, None),
        (&handles.map, &mut frame.map, light),
    ] {
        let Some(mut material) = materials.get_mut(handle) else {
            continue;
        };
        material.params = console.params.into();
        material.atlas = atlas.crisp.clone();
        material.smooth_atlas = atlas.smooth.clone();
        if let Some(anims) = anims {
            material.anim_table = anims;
        }
        if let Some(cells) = console.cells.take() {
            for (handle, data) in [
                (&material.glyphs, cells.glyphs),
                (&material.fg, cells.fg),
                (&material.bg, cells.bg),
                (&material.anims, cells.anims),
            ] {
                set_texels(&mut images, handle, cells.size, data);
            }
        }
        if let Some(light) = light {
            set_texels(&mut images, &material.light, light.size, light.light);
            set_texels(&mut images, &material.light_flags, light.size, light.flags);
        }
    }
}

/// Replaces a per-cell texture's contents, and its size when that changed.
pub(super) fn set_texels(
    images: &mut Assets<Image>,
    handle: &Handle<Image>,
    size: [u32; 2],
    data: Vec<u8>,
) {
    if let Some(mut image) = images.get_mut(handle) {
        let size = extent(size);
        if image.texture_descriptor.size != size {
            image.texture_descriptor.size = size;
        }
        image.data = Some(data);
    }
}
