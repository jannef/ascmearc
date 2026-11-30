//! The Bevy host's post-processing: bloom on the camera and the tint overlay over the map, as
//! the frame says (`Frame::post`). Nothing here reads the client: only the
//! [`Frame`](crate::frontend::Frame).
//!
//! Bloom runs on an HDR camera. Only colors brighter than 1 bloom, and the bloom is added on
//! top, so everything else keeps its exact color.

use super::Presented;
use bevy::asset::{AssetPath, embedded_asset, embedded_path};
use bevy::camera::Hdr;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

/// Draw order of the tint overlay: above the free-glyph layer (1), below the UI console (2).
const TINT_Z: f32 = 1.5;

/// The overlay quad is far larger than any window; the shader clips it to the map viewport.
const QUAD_SIZE: f32 = 1.0e6;

pub struct PostPlugin;

impl Plugin for PostPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "tint.wesl");
        app.add_plugins(Material2dPlugin::<TintMaterial>::default())
            .add_systems(Startup, spawn_overlay)
            .add_systems(PostUpdate, (sync_camera, update_overlay));
    }
}

/// Bloom for glowing glyphs. Tight and faint: the halo stays within about a cell, so the glyph
/// core and its neighbors stay readable.
fn bloom() -> Bloom {
    Bloom {
        intensity: 0.45,
        low_frequency_boost: 0.0,
        low_frequency_boost_curvature: 0.0,
        high_pass_frequency: 0.5,
        prefilter: BloomPrefilter {
            threshold: 1.0,
            threshold_softness: 0.0,
        },
        composite_mode: BloomCompositeMode::Additive,
        ..Bloom::NATURAL
    }
}

/// Turns bloom (and the HDR target it needs) on or off as the frame says (`Post::bloom`).
fn sync_camera(
    mut commands: Commands,
    frame: Res<Presented>,
    cameras: Query<(Entity, Has<Bloom>), With<Camera2d>>,
) {
    let wanted = frame.0.post.bloom;
    for (camera, has_bloom) in &cameras {
        if !wanted && has_bloom {
            commands.entity(camera).remove::<(Bloom, Hdr)>();
        } else if wanted && !has_bloom {
            commands.entity(camera).insert(bloom());
        }
    }
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct TintParams {
    clip_min: Vec2,
    clip_max: Vec2,
    color: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct TintMaterial {
    #[uniform(0)]
    params: TintParams,
}

impl Material2d for TintMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("tint.wesl")).with_source("embedded"),
        )
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Resource, Debug)]
struct Overlay {
    entity: Entity,
    material: Handle<TintMaterial>,
}

fn spawn_overlay(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TintMaterial>>,
) {
    let material = materials.add(TintMaterial {
        params: TintParams::default(),
    });
    let entity = commands
        .spawn((
            Mesh2d(meshes.add(Rectangle::new(QUAD_SIZE, QUAD_SIZE))),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, TINT_Z),
            Visibility::Hidden,
        ))
        .id();
    commands.insert_resource(Overlay { entity, material });
}

/// Shows the frame's tint (`Post::tint`) over the map viewport; the overlay is hidden when
/// there is none, so it costs nothing and changes no pixel.
fn update_overlay(
    frame: Res<Presented>,
    overlay: Res<Overlay>,
    mut materials: ResMut<Assets<TintMaterial>>,
    mut visibility: Query<&mut Visibility>,
) {
    let tint = frame.0.post.tint;
    if let Ok(mut v) = visibility.get_mut(overlay.entity) {
        v.set_if_neq(if tint.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let Some(tint) = tint else {
        return;
    };
    let params = TintParams {
        clip_min: tint.clip.min.into(),
        clip_max: tint.clip.max.into(),
        color: tint.color.into(),
    };
    if materials
        .get(&overlay.material)
        .is_some_and(|m| m.params != params)
        && let Some(mut material) = materials.get_mut(&overlay.material)
    {
        material.params = params;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloom_only_takes_overbright_colors() {
        let b = bloom();
        assert_eq!(b.prefilter.threshold, 1.0);
        assert_eq!(b.composite_mode, BloomCompositeMode::Additive);
    }
}
