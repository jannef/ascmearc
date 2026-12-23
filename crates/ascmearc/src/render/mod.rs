//! Rendering, the client's half: the glyph atlas, the console buffers, and the layers, each
//! packed for the frame as its shader takes it (`docs/dev/client.md`). The host's half (the
//! passes and the shaders) is `crates/ascmearc-render`.
//!
//! Layers, bottom to top: the map grid (terrain, in-cell animation; [`grid`]), the spell
//! glow of buffed and hexed actors' glyphs and the altars' halos (the glow layer, [`glow`], from [`glyph_glow`]), the free-glyph
//! layer (creatures, particles, and glyphs that move or grow; [`free_glyph`], [`particles`]), and
//! the UI console (text, panels, overlays). Both consoles are drawn by the same console material;
//! the map grid's is lit by the visual light ([`lighting`]: the game's light packed once a turn,
//! its flicker, creature shadows, and clouds made on the GPU). Post-processing ([`post`]) adds bloom for glowing glyphs and screen
//! tints; heat haze is drawn by the console material.

pub mod anim;
pub mod atlas;
pub mod casts;
pub mod clouds;
pub mod color;
pub mod console;
pub mod death;
mod font_file;
pub mod free_glyph;
pub mod glow;
pub mod glyph_glow;
pub mod grid;
pub mod light_sources;
pub mod lighting;
pub mod particle_budget;
pub mod particles;
pub mod post;
pub mod rect;
pub mod rising_light;
pub mod rng;
pub mod sdf;
pub mod spells;
pub mod title;
pub mod water;

/// The value of `const NAME: T = VALUE;` in the shader source `src` (a `u` suffix dropped), for the
/// tests that check each constant a shader shares with Rust against the Rust one: the
/// two are copied by hand, and a one-sided edit would only show on the GPU.
#[cfg(test)]
pub(crate) fn shader_const(src: &str, name: &str) -> f32 {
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

/// A shader's source (`ascmearc-render`'s), for the tests that check a constant
/// against the Rust one.
#[cfg(test)]
macro_rules! shader_source {
    ($name:literal) => {
        include_str!(concat!("../../../ascmearc-render/src/", $name, ".wgsl"))
    };
}
#[cfg(test)]
pub(crate) use shader_source;

use crate::cli::Args;
use crate::client::watch::{Seen, Tracked};
use crate::frontend::{self, LightMode};
use crate::game::GameContent;
use crate::looks::QualityLimits;
use crate::looks::ShapeLight;
use crate::settings::{Palette, Role, Settings};
use anim::AnimTable;
use ascmearc_simulation::color::Rgb;
use atlas::{Font, GlyphAtlas, glyph_set};
use console::Console;
use glam::{IVec2, UVec2, Vec2};
use grid::MapGrid;
pub use rect::Rect;

/// Visual time drives animation only; gameplay never reads it. `--freeze-time` pins it, and
/// `Client::frame` advances it by the frame's time.
#[derive(Debug, Default)]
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

/// The shadowed corners' depth (`ConsoleParams::occlusion`): the share of the ambient light an
/// open pixel shut in all round would lose. Right at a straight wall, half shut in, it loses
/// half that; in a room's inner corner three quarters; a third of a cell out, little.
const OCCLUSION: f32 = 0.9;

/// The drop shadows' depth (`ConsoleParams::drop`): the share of the ambient light the
/// floor right under a creature, an item, or a fixture loses; beside it, less, fading within a
/// fifth of a cell.
const DROP: f32 = 0.5;

/// The surface the host draws on, as it last said (`InputEvent::Resized`): its size in
/// physical pixels and the display's scale factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub size: UVec2,
    pub scale: f32,
}

/// Where the console sits in the window, in physical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ConsoleLayout {
    pub window: UVec2,
    pub scale: f32,
    pub origin: Vec2,
    pub cell: UVec2,
    /// Bumped whenever the layout changes, so UI knows to redraw.
    pub generation: u32,
}

impl ConsoleLayout {
    /// The console's cell that covers `at`, in physical pixels: past its edges, a cell it does
    /// not have.
    pub fn cell_at(&self, at: Vec2) -> IVec2 {
        ((at - self.origin) / self.cell.as_vec2())
            .floor()
            .as_ivec2()
    }
}

/// What the client's rendering keeps from frame to frame beside the consoles and the map's
/// layers: where the console sits, the glyph atlas and its font, the animation table, the
/// visual clock, and the effect switches. A field of the client (`Client::rendering`), written
/// by [`Rendering::layout`] and [`Rendering::begin_frame`], packed by [`Rendering::compose`],
/// and read by the map's presentation and the UI's draw.
pub(crate) struct Rendering {
    pub layout: ConsoleLayout,
    pub atlas: GlyphAtlas,
    pub anims: AnimTable,
    pub font: Font,
    pub visual: VisualTime,
    pub effects: Effects,
    /// How the map reads its light (`Settings::light_mode`), and whether creatures cast shadows
    /// and open cells beside solid terrain are shadowed (`Settings::shadows`), made with the
    /// effects.
    pub light_mode: LightMode,
    pub shadows: bool,
    /// What the layout last laid out for: glyph animation and the palette, and the content.
    animated: Option<(bool, Palette)>,
    content: Seen,
    /// What the packing last packed: the settings (a new palette recolors every cell) and the
    /// animation table.
    settings: Seen,
    anims_sent: Seen,
    /// Whether the last packing packed the UI's glass panels clear.
    glass: bool,
}

impl Rendering {
    /// The client's start (`Client::new`): `font`, the effect switches of `settings`, and the
    /// visual clock. The atlas and the animation table start empty: the first
    /// [`Rendering::layout`] builds them, when the surface's scale is known.
    pub(crate) fn new(
        args: &Args,
        settings: &Settings,
        quality: &QualityLimits,
        font: Font,
    ) -> Self {
        Self {
            layout: ConsoleLayout::default(),
            atlas: GlyphAtlas::default(),
            anims: AnimTable::default(),
            font,
            visual: VisualTime {
                seconds: args.freeze_time.unwrap_or(0.0),
                frozen: args.freeze_time.is_some(),
            },
            effects: settings
                .effective_effects(args.reduced_effects)
                .within(quality),
            light_mode: settings.light_mode(args.reduced_effects, quality.light),
            shadows: settings.shadows(args.reduced_effects, quality.light),
            animated: None,
            content: Seen::default(),
            settings: Seen::default(),
            anims_sent: Seen::default(),
            glass: false,
        }
    }

    /// How a frame begins (`Client::frame`, before anything is laid out or drawn): visual time
    /// advances by `dt` seconds unless it is frozen, and the effects are what the settings ask
    /// for now (`reduced`, `--reduced-effects`, always forces them all off). The layers that
    /// are pushed anew every frame are emptied by their owner (`MapPresentation::begin`).
    pub(crate) fn begin_frame(
        &mut self,
        dt: f32,
        reduced: bool,
        settings: &Settings,
        quality: &QualityLimits,
    ) {
        if !self.visual.frozen {
            self.visual.seconds += dt;
        }
        self.effects = settings.effective_effects(reduced).within(quality);
        self.light_mode = settings.light_mode(reduced, quality.light);
        self.shadows = settings.shadows(reduced, quality.light);
    }

    /// Fits `console` to the surface; rebuilds the atlas when the font size or display scale
    /// changes or the content does (the Mods screen's Apply: its glyphs may differ), and
    /// the animation table then and when glyph animation or the palette changes; both again
    /// when the host lost what it had (`resend`: the client keeps no copy of the atlas's
    /// bitmaps). The first step of `Client::frame`, once the host has said how large the
    /// surface is.
    pub(crate) fn layout(
        &mut self,
        surface: Surface,
        resend: bool,
        content: &Tracked<GameContent>,
        settings: &Settings,
        console: &mut Console,
    ) {
        // The first look is at the content the first atlas is built from.
        let content_changed = self.content.changed_since_first(content.revision());
        let (size, scale) = (surface.size, surface.scale);
        let px = settings.font_px as f32 * scale;
        let animate = self.effects.glyph_animation;
        let state = (animate, settings.palette);
        let animation_changed = (self.animated.replace(state)).is_some_and(|was| was != state);
        let atlas = &mut self.atlas;
        let font_changed = (px - atlas.px).abs() > f32::EPSILON;
        let rebuild = font_changed || content_changed || resend;
        let layout = &mut self.layout;
        if size == layout.window && scale == layout.scale && !rebuild && !animation_changed {
            return;
        }
        if rebuild {
            let chars = glyph_set(content.glyphs());
            if !self.font.is_for(&chars) {
                self.font = Font::of(&chars).expect("the bundled font is valid");
            }
            atlas.rebuild(&self.font.0, px, &chars);
        }
        if rebuild || animation_changed {
            self.anims = AnimTable::new(
                (&content.0, &content.3.anims),
                |c| atlas.glyph(c),
                animate,
                settings.palette,
            );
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

    /// Packs what the frame's steps drew for the host: both consoles' shader parameters, and
    /// what changed since the last frame of their cells, the atlas, and the animation table,
    /// or all of them when the host asked again (`resend`). `dim` is how much the spell
    /// effects darken the map (`MapPresentation::dim`); `shape` is shape light's tilt on the
    /// map (`MapPresentation::shape_tilt`) and the file. With `glass`, the UI's glass panels'
    /// backgrounds are packed clear ([`Console::glaze`]), for a frost under them. A step of
    /// `Client::frame`, after the presentation.
    pub(crate) fn compose(
        &mut self,
        resend: bool,
        dim: f32,
        (tilt, shape): (f32, ShapeLight),
        glass: bool,
        console: &mut Console,
        grid: &mut MapGrid,
        settings: &Tracked<Settings>,
    ) -> Layers {
        let settings_changed = self.settings.changed(settings.revision());
        if std::mem::replace(&mut self.glass, glass) != glass {
            console.dirty = true;
        }
        let anims_changed = self.anims_sent.changed(self.anims.revision());
        // A new palette recolors every cell.
        if settings_changed || resend {
            console.dirty = true;
            grid.console.dirty = true;
        }
        let (layout, effects) = (self.layout, self.effects);
        let atlas = &mut self.atlas;
        let (columns, sdf_cell, sdf_scale) = (atlas.columns, atlas.sdf_cell, atlas.sdf_scale);
        let params = |console: &Console, origin: Vec2, clip: Rect, glow: bool, haze: bool| {
            frontend::ConsoleParams {
                origin: origin.to_array(),
                cell_size: layout.cell.as_vec2().to_array(),
                clip_min: clip.min.to_array(),
                clip_max: clip.max.to_array(),
                grid_size: [console.cols(), console.rows()],
                atlas_columns: columns,
                supersample: atlas::SUPERSAMPLE,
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
                shape_lean: 0.0,
                shape_tilt: 0.0,
                shape_face_band: 0.0,
                shape_face_fall: 0.0,
                sdf_cell: sdf_cell.as_vec2().to_array(),
                sdf_scale,
                occlusion: 0.0,
                drop: 0.0,
                air_dim: 0.0,
                air_glow: 0.0,
                air_color: [0.0; 3],
                snow_color: [0.0; 3],
                snow_shade: [0.0; 3],
                ground: Default::default(),
            }
        };
        let screen = Rect::from_corners(Vec2::ZERO, layout.window.as_vec2());
        let ui = params(console, layout.origin, screen, false, false);
        let ([air_dim, air_glow], air_color) = grid.air;
        let map = frontend::ConsoleParams {
            level_origin: grid.level_origin.to_array(),
            dim,
            shape_lean: shape.lean,
            shape_tilt: tilt,
            shape_face_band: shape.face_band,
            shape_face_fall: shape.face_fall,
            occlusion: if grid.shadows { OCCLUSION } else { 0.0 },
            drop: if grid.shadows { DROP } else { 0.0 },
            air_dim,
            air_glow,
            air_color,
            snow_color: grid.snow[0],
            snow_shade: grid.snow[1],
            ground: grid.ground,
            ..params(
                &grid.console,
                grid.origin,
                grid.clip,
                effects.glow,
                effects.distortion,
            )
        };
        let cells = |console: &mut Console, glass: bool| {
            let palette = settings.palette;
            std::mem::take(&mut console.dirty).then(|| pack_cells(console, atlas, palette, glass))
        };
        let (ui_cells, map_cells) = (cells(console, glass), cells(&mut grid.console, false));
        Layers {
            atlas: atlas.is_fresh().then(|| atlas.take_bitmaps()).flatten(),
            anims: (anims_changed || resend).then(|| Box::new(self.anims.gpu)),
            map: frontend::Console {
                params: map,
                cells: map_cells,
            },
            ui: frontend::Console {
                params: ui,
                cells: ui_cells,
            },
            // Turned off, a cell solid nowhere: the particles stop at no wall of before.
            solid: (!std::mem::replace(&mut grid.solid_sent, true) || resend).then(|| {
                let none = || frontend::Solid {
                    size: [1, 1],
                    cells: vec![0],
                    ..frontend::Solid::default()
                };
                grid.solid.clone().unwrap_or_else(none)
            }),
        }
    }
}

/// The layers of a frame, as [`Rendering::compose`] packs them for `Frame`'s fields of the
/// same names.
#[derive(Debug, Default)]
pub(crate) struct Layers {
    pub atlas: Option<frontend::Atlas>,
    pub anims: Option<Box<frontend::GridAnims>>,
    pub map: frontend::Console,
    pub ui: frontend::Console,
    /// The map's solid cells, when they changed ([`MapGrid::solid`]).
    pub solid: Option<frontend::Solid>,
}

/// A console's cells as the engine takes them ([`frontend::Cells`]) and its shiny cells; with
/// `glass`, its glass cells ([`Console::is_glass`]) with a clear background.
fn pack_cells(
    console: &Console,
    atlas: &GlyphAtlas,
    palette: Palette,
    glass: bool,
) -> frontend::Cells {
    let cols = console.cols().max(1) as usize;
    let n = console.cells().len();
    let (mut glyphs, mut fg, mut bg, mut anims) = (
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
        Vec::with_capacity(n * 4),
    );
    for (i, ((((cell, anim), &glow), blur), tilted)) in (console.cells().iter())
        .zip(console.anims())
        .zip(console.glow())
        .zip(console.blur())
        .zip(console.tilted())
        .enumerate()
    {
        match cell {
            Some(cell) => {
                let [lo, hi] = atlas.glyph(cell.ch).to_le_bytes();
                // The glyph's spare bytes carry running water's flow and the depth blur.
                glyphs.extend_from_slice(&[lo, hi, anim.flow, *blur]);
                // Content colors stay as written; the palette applies only on the way out.
                let (f, b) = (
                    palette.apply(cell.fg, Role::Fg),
                    palette.apply(cell.bg, Role::Bg),
                );
                let (x, y) = ((i % cols) as i32, (i / cols) as i32);
                let clear = glass && console.is_glass(x, y, cell);
                // An object's glyph is marked for shape light in its alpha, unused otherwise.
                let mark = if *tilted { frontend::TILTED_ALPHA } else { 255 };
                fg.extend_from_slice(&[f.r, f.g, f.b, mark]);
                bg.extend_from_slice(&[b.r, b.g, b.b, if clear { 0 } else { 255 }]);
            }
            // Transparent: no glyph, background alpha 0.
            None => {
                glyphs.extend_from_slice(&[0; 4]);
                fg.extend_from_slice(&[0; 4]);
                bg.extend_from_slice(&[0; 4]);
            }
        }
        anims.extend_from_slice(&[anim.entry, anim.phase, glow, 0]);
    }
    // A hidden glyph keeps its slot, for its shadow, but is still and matte.
    for &i in console.hidden() {
        anims[4 * i] = 0;
        anims[4 * i + 3] = frontend::HIDDEN;
    }
    // The cells whose thing shines (`Console::set_shine`), for the painted highlights.
    let shiny = (console.shine().iter().enumerate())
        .filter(|(i, s)| s[0] > 0 && console.hidden().binary_search(i).is_err())
        .map(|(i, s)| {
            [
                (i % cols) as u16,
                (i / cols) as u16,
                s[0].into(),
                s[1].into(),
            ]
        })
        .collect();
    let mut ground = console.ground().as_flattened().to_vec();
    // A stain is part of the background it lies on.
    for g in ground
        .as_chunks_mut::<12>()
        .0
        .iter_mut()
        .filter(|g| g[11] > 0)
    {
        let c = palette.apply(Rgb::new(g[8], g[9], g[10]), Role::Bg);
        g[8..11].copy_from_slice(&[c.r, c.g, c.b]);
    }
    // An empty console still needs one (transparent) texel.
    let size = [console.cols().max(1), console.rows().max(1)];
    let bytes = (size[0] * size[1] * 4) as usize;
    for data in [&mut glyphs, &mut fg, &mut bg, &mut anims] {
        data.resize(bytes, 0);
    }
    let ground = match ground.iter().any(|&b| b != 0) {
        true => ground,
        false => Vec::new(),
    };
    frontend::Cells {
        size,
        glyphs,
        fg,
        bg,
        anims,
        ground,
        shiny,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stain_goes_through_the_palette_as_its_background_does() {
        let blood = Rgb::new(110, 14, 12);
        let mut console = Console::default();
        console.resize(1, 1);
        console.set_ground(
            0,
            0,
            [0, 0, 0, 0, 0, 0, 0, 0, blood.r, blood.g, blood.b, 200],
        );
        for palette in Palette::ALL {
            let cells = pack_cells(&console, &GlyphAtlas::default(), palette, false);
            let want = palette.apply(blood, Role::Bg);
            assert_eq!(cells.ground[8..], [want.r, want.g, want.b, 200]);
        }
    }
}
