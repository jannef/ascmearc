//! Rendering: the glyph atlas, console buffers, and the layers they are drawn in.
//!
//! Layers, bottom to top: the map grid (terrain, in-cell animation; [`grid`]), the spell
//! glow of buffed and hexed actors' glyphs (drawn by the circle renderer, [`circles`], from [`glyph_glow`]), the free-glyph
//! layer (creatures, particles, and glyphs that move or grow; [`free_glyph`], [`particles`]), and
//! the UI console (text, panels, overlays). Both consoles are drawn by the same console material;
//! the map grid's is lit by the visual light ([`lighting`], with creature [`shadows`] and each
//! source's [`modulation`]). Post-processing ([`post`]) adds bloom for glowing glyphs and screen
//! tints; heat haze is drawn by the console material.

pub mod anim;
pub mod atlas;
pub mod circles;
pub mod console;
pub mod free_glyph;
pub mod glyph_glow;
pub mod grid;
pub mod lighting;
pub mod modulation;
pub mod particles;
pub mod post;
pub mod shadows;
pub mod spells;
pub mod water;

/// The value of `const NAME: T = VALUE;` in WESL source `src` (a `u` suffix dropped), for the
/// tests that check each constant a shader shares with Rust against the Rust one (#1561): the
/// two are copied by hand, and a one-sided edit would only show on the GPU.
#[cfg(test)]
pub(crate) fn wesl_const(src: &str, name: &str) -> f32 {
    let prefix = format!("const {name}:");
    let line = src
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no `const {name}` in the shader"));
    let value = line.split('=').nth(1).expect("a value").trim();
    let value = value.trim_end_matches(';').trim().trim_end_matches('u');
    value
        .parse()
        .unwrap_or_else(|_| panic!("`{name}` = `{value}` is not a number"))
}

use crate::cli::Args;
use crate::frontend;
use crate::game::GameContent;
use crate::settings::{Palette, Role, Settings};
use anim::AnimTable;
use atlas::{Font, GlyphAtlas, glyph_set};
use bevy::asset::{AssetPath, embedded_asset, embedded_path};
use bevy::prelude::*;
use bevy::shader::ShaderRef;
use console::Console;
use grid::MapGrid;

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            free_glyph::FreeGlyphPlugin,
            circles::CirclesPlugin,
            lighting::LightingPlugin,
            post::PostPlugin,
        ))
        .init_resource::<Console>()
        .init_resource::<MapGrid>()
        .init_resource::<ConsoleLayout>()
        .init_resource::<GlyphAtlas>()
        .init_resource::<AnimTable>()
        .add_systems(Startup, setup)
        .add_systems(PreUpdate, sync_effects);
    }
}

/// Embeds the console shader for the host's console material (`host/consoles.rs`). Here
/// because the shader file is: Bevy names an embedded file by the source file that embeds it.
/// The shaders move to the host with the rest of its half of this module
/// (`docs/dev/client.md`, "The plan", step 3).
pub(crate) fn embed_console_shader(app: &mut App) {
    embedded_asset!(app, "console.wesl");
}

/// The console shader [`embed_console_shader`] embedded.
pub(crate) fn console_shader() -> ShaderRef {
    ShaderRef::Path(
        AssetPath::from_path_buf(embedded_path!("console.wesl")).with_source("embedded"),
    )
}

/// Visual time drives animation only; gameplay never reads it. `--freeze-time` pins it, and
/// `Client::frame` advances it by the frame's time.
#[derive(Resource, Debug, Default)]
pub struct VisualTime {
    pub seconds: f32,
    pub frozen: bool,
}

/// The effective visual effect switches: the settings' per-effect switches with the
/// reduced-effects preset and `--reduced-effects` applied.
pub use crate::settings::EffectSwitches as Effects;

/// Largest heat-haze displacement, in cell widths (at full haze strength).
const HAZE_CELLS: f32 = 0.07;

/// Depth blur radius per storey, in cell widths (`ConsoleParams::blur_px`): storey 6, the
/// highest tower floor, blurs a glyph by about a third of a cell.
const BLUR_CELLS: f32 = 0.06;

/// The surface the host draws on, as it last said (`InputEvent::Resized`): its size in
/// physical pixels and the display's scale factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub size: UVec2,
    pub scale: f32,
}

/// Where the console sits in the window, in physical pixels.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct ConsoleLayout {
    pub window: UVec2,
    pub scale: f32,
    pub origin: Vec2,
    pub cell: UVec2,
    /// Bumped whenever the layout changes, so UI knows to redraw.
    pub generation: u32,
}

/// The font, the effect switches, and the visual clock. The atlas and the animation table
/// start empty: the first [`layout`] builds them, when the surface's scale is known.
pub(crate) fn setup(mut commands: Commands, settings: Res<Settings>, args: Res<Args>) {
    commands.insert_resource(Font::load().expect("the bundled font is valid"));
    commands.insert_resource(settings.effective_effects(args.reduced_effects));
    commands.insert_resource(VisualTime {
        seconds: args.freeze_time.unwrap_or(0.0),
        frozen: args.freeze_time.is_some(),
    });
}

/// Effects come from the settings; `--reduced-effects` always forces them all off.
fn sync_effects(settings: Res<Settings>, args: Res<Args>, mut effects: ResMut<Effects>) {
    let wanted = settings.effective_effects(args.reduced_effects);
    if *effects != wanted {
        *effects = wanted;
    }
}

/// Fits the console to the surface; rebuilds the atlas when the font size or display scale
/// changes or the content does (the Mods screen's Apply, #1731: its glyphs may differ), and the
/// animation table then and when glyph animation or the palette changes. The first step of
/// `Client::frame`, once the host has said how large the surface is.
pub(crate) fn layout(
    In(surface): In<Surface>,
    mut layout: ResMut<ConsoleLayout>,
    mut console: ResMut<Console>,
    mut atlas: ResMut<GlyphAtlas>,
    mut anims: ResMut<AnimTable>,
    effects: Res<Effects>,
    font: Res<Font>,
    content: Res<GameContent>,
    settings: Res<Settings>,
    mut animated: Local<Option<(bool, Palette)>>,
) {
    let (size, scale) = (surface.size, surface.scale);
    let px = settings.font_px as f32 * scale;
    let animate = effects.glyph_animation;
    let state = (animate, settings.palette);
    let animation_changed = animated.replace(state).is_some_and(|was| was != state);
    let font_changed = (px - atlas.px).abs() > f32::EPSILON;
    let content_changed = content.is_changed() && !content.is_added();
    let rebuild = font_changed || content_changed;
    if size == layout.window && scale == layout.scale && !rebuild && !animation_changed {
        return;
    }
    let content = &content.0;
    if rebuild {
        *atlas = GlyphAtlas::new(&font.0, px, &glyph_set(content.glyphs()));
    }
    if rebuild || animation_changed {
        *anims = AnimTable::new(content, |c| atlas.glyph(c), animate, settings.palette);
    }
    let cell = atlas.cell;
    let cols = (size.x / cell.x).max(1);
    let rows = (size.y / cell.y).max(1);
    let origin = ((size - UVec2::new(cols, rows) * cell) / 2).as_vec2();
    console.resize(cols, rows);
    *layout = ConsoleLayout {
        window: size,
        scale,
        origin,
        cell,
        generation: layout.generation.wrapping_add(1),
    };
}

/// The layers of a frame, as [`compose`] packs them for `Frame`'s fields of the same names.
#[derive(Debug, Default)]
pub(crate) struct Layers {
    pub atlas: Option<frontend::Atlas>,
    pub anims: Option<Box<frontend::GridAnims>>,
    pub map: frontend::Console,
    pub light: Option<frontend::Light>,
    pub ui: frontend::Console,
}

/// Packs what the frame's systems drew for the host: both consoles' shader parameters, and
/// what changed since the last frame of their cells, the visual light, the atlas, and the
/// animation table. The last step of `Client::frame`.
pub(crate) fn compose(
    mut console: ResMut<Console>,
    mut grid: ResMut<MapGrid>,
    layout: Res<ConsoleLayout>,
    mut atlas: ResMut<GlyphAtlas>,
    anims: Res<AnimTable>,
    visual: Res<VisualTime>,
    effects: Res<Effects>,
    spells: Res<lighting::SpellLights>,
    mut light: ResMut<lighting::VisualLight>,
    settings: Res<Settings>,
) -> Layers {
    if settings.is_changed() {
        // A new palette recolors every cell.
        console.dirty = true;
        grid.console.dirty = true;
    }
    let params = |console: &Console, origin: Vec2, clip: Rect, glow: bool, haze: bool| {
        frontend::ConsoleParams {
            origin: origin.to_array(),
            cell_size: layout.cell.as_vec2().to_array(),
            clip_min: clip.min.to_array(),
            clip_max: clip.max.to_array(),
            grid_size: [console.cols(), console.rows()],
            atlas_columns: atlas.columns,
            supersample: atlas::SUPERSAMPLE,
            time: visual.seconds,
            glow_gain: if glow { post::GLOW_GAIN } else { 0.0 },
            haze_px: if haze {
                HAZE_CELLS * layout.cell.x as f32
            } else {
                0.0
            },
            level_origin: [0, 0],
            dim: 0.0,
            // Blur and haze share the `distortion` switch.
            blur_px: if haze {
                BLUR_CELLS * layout.cell.x as f32
            } else {
                0.0
            },
        }
    };
    let screen = Rect::from_corners(Vec2::ZERO, layout.window.as_vec2());
    let ui = params(&console, layout.origin, screen, false, false);
    let map = frontend::ConsoleParams {
        level_origin: grid.level_origin.to_array(),
        dim: 1.0 - spells.keep(),
        ..params(
            &grid.console,
            grid.origin,
            grid.clip,
            effects.glow,
            effects.distortion,
        )
    };
    let cells = |console: &mut Console| {
        std::mem::take(&mut console.dirty).then(|| pack_cells(console, &atlas, settings.palette))
    };
    let (ui_cells, map_cells) = (cells(&mut console), cells(&mut grid.console));
    Layers {
        atlas: atlas.is_fresh().then(|| atlas.take_bitmaps()).flatten(),
        anims: anims.is_changed().then(|| Box::new(anims.gpu)),
        map: frontend::Console {
            params: map,
            cells: map_cells,
        },
        light: light.is_dirty().then(|| light.take_texels()).flatten(),
        ui: frontend::Console {
            params: ui,
            cells: ui_cells,
        },
    }
}

/// A console's cells as the four per-cell textures of the console shader.
fn pack_cells(console: &Console, atlas: &GlyphAtlas, palette: Palette) -> frontend::Cells {
    let n = console.cells().len();
    let (mut glyphs, mut fg, mut bg, mut anims) = (
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
    );
    for (((cell, anim), fx), blur) in console
        .cells()
        .iter()
        .zip(console.anims())
        .zip(console.fx())
        .zip(console.blur())
    {
        match cell {
            Some(cell) => {
                let [lo, hi] = atlas.glyph(cell.ch).to_le_bytes();
                // The glyph texture's spare bytes carry running water's flow and the depth blur.
                glyphs.extend_from_slice(&[lo, hi, anim.flow, *blur]);
                // Content colors stay as written; the palette applies only on the way out.
                let (f, b) = (
                    palette.apply(cell.fg, Role::Fg),
                    palette.apply(cell.bg, Role::Bg),
                );
                fg.extend_from_slice(&[f.r, f.g, f.b, 255]);
                bg.extend_from_slice(&[b.r, b.g, b.b, 255]);
            }
            // Transparent: no glyph, background alpha 0.
            None => {
                glyphs.extend_from_slice(&[0; 4]);
                fg.extend_from_slice(&[0; 4]);
                bg.extend_from_slice(&[0; 4]);
            }
        }
        anims.extend_from_slice(&[anim.entry, anim.phase, fx.glow, fx.haze]);
    }
    // An empty console still needs one (transparent) texel.
    let size = [console.cols().max(1), console.rows().max(1)];
    let bytes = (size[0] * size[1] * 4) as usize;
    for data in [&mut glyphs, &mut fg, &mut bg, &mut anims] {
        data.resize(bytes, 0);
    }
    frontend::Cells {
        size,
        glyphs,
        fg,
        bg,
        anims,
    }
}
