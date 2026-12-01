//! The title scene: the painting behind the main menu, on the map's own layers
//! (`assets/data/title.toml`; docs/dev/rendering.md "The title scene").
//!
//! While there is no run, the map's layers are free, and the scene is drawn on them: its wash
//! (the sky's colour, the air the lights light, the clouds' veil) as the backgrounds of the
//! map grid's cells, its dabs and its particles as free glyphs much smaller than a cell. The
//! menu's window is the UI console over it, as over a run. The painting is made by
//! `render/title/`; this module puts it on the layers.
//!
//! What moves is a function of visual time only, so a frozen time (`--freeze-time`) draws the
//! same picture every run. Each switch stills its part: `motion` the clouds and the storm,
//! `flicker` the stars, the windows, the lava, and the fire's breath, `glyph_animation` the
//! water's glitter, `particles` the ash, the smoke, and the sparks, `glow` the bloom; reduced
//! effects leave a still painting.

use super::presentation::Shared;
use crate::client::watch::{Revision, Tracked};
use crate::game::GameContent;
use crate::render::Rect;
use crate::render::color::LinearRgba;
use crate::render::console::Cell;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::lighting::{CellLight, MARGIN, VisualLight};
use crate::render::particles::{self, Particle, Source};
use crate::render::title::{Moves, Painting};
use crate::render::{Effects, anim};
use crate::settings::{Role, Settings};
use ascmearc_core::Pos;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{ParticleKindId, TitleScene};
use glam::{IVec2, UVec2, Vec2, Vec3};

/// How often the wash is made again while it moves, in frames a second of visual time: the
/// clouds drift a small part of a cell between two, and the fire's breath is slower still.
const WASH_RATE: f32 = 10.0;

/// How far beyond the grid's edge a field's cells still emit, so particles drift in over the
/// edge rather than begin at it (the particle limits' `margin`).
const FIELD_MARGIN: i32 = 4;

/// How many of a particle kind's cells lie across a span: its motion is measured in them.
const PARTICLE_CELLS: f32 = 120.0;

/// What the scene was last painted for: the layout, the effect switches, and the content.
type Key = (u32, Effects, Revision);

/// What the scene remembers from frame to frame.
#[derive(Default)]
pub(super) struct Memory {
    key: Option<Key>,
    painting: Option<Painting>,
    /// The moment the wash was last made for.
    washed: Option<f32>,
    wash: Vec<Vec3>,
    cells: Vec<CellLight>,
    /// The fields' cells.
    fields: Vec<(IVec2, ParticleKindId)>,
    scratch: Vec<Particle>,
}

impl Memory {
    /// Forgets what was drawn: the map's layers were another's meanwhile (a run's).
    pub(super) fn forget(&mut self) {
        self.key = None;
    }
}

/// Draws the scene on the map's layers: the painting is made when what it is made for
/// changed, the wash when it was or its moment passed, and the dabs and particles every
/// frame. Nothing without a scene in the content. Returns whether it drew.
pub(super) fn present(
    content: &Tracked<GameContent>,
    settings: &Settings,
    shared: Shared,
    grid: &mut MapGrid,
    light: &mut VisualLight,
    free: &mut FreeGlyphs,
    m: &mut Memory,
) -> bool {
    let (layout, effects, visual) = (shared.layout, shared.effects, shared.visual);
    let Some(scene) = content.0.title() else {
        return false;
    };
    if layout.cell.min_element() == 0 {
        return false;
    }
    let key = (layout.generation, *effects, content.revision());
    let redraw = m.key.replace(key) != Some(key) || m.painting.is_none();
    let cell = layout.cell.as_vec2();
    let window = layout.window.as_vec2();
    // The grid: the UI console's cells and one more on every side, so the strips left over
    // where the window is not a whole number of cells are painted too.
    let size = UVec2::new(shared.console.cols(), shared.console.rows()) + 2;
    let origin = layout.origin - cell;
    let lit = size + 2 * MARGIN as u32;
    if redraw {
        grid.cell = cell;
        grid.origin = origin;
        grid.level_origin = IVec2::ZERO;
        grid.clip = Rect::from_corners(Vec2::ZERO, window);
        grid.free_terrain.clear();
        grid.console.resize(size.x, size.y);
        grid.console.clear();
        // White cells: the wash is the light on them, which the shader eases from cell to cell.
        let blank = Cell {
            ch: ' ',
            fg: Rgb::BLACK,
            bg: Rgb::WHITE,
        };
        grid.console.fill(0, 0, size.x as i32, size.y as i32, blank);
        let first = origin - cell * MARGIN as f32;
        m.painting = Some(Painting::new(scene, window, cell, lit.as_ivec2(), first));
        fields(scene, size.as_ivec2(), origin, cell, window, m);
    }
    free.clip = grid.clip;
    let Some(painting) = &m.painting else {
        return false;
    };
    let moves = Moves {
        drift: effects.motion,
        flicker: effects.flicker,
        glitter: effects.glyph_animation,
    };
    let time = visual.seconds;

    let moment = if moves.drift || moves.flicker {
        (time * WASH_RATE).floor() / WASH_RATE
    } else {
        0.0
    };
    if redraw || m.washed != Some(moment) {
        m.washed = Some(moment);
        painting.wash(scene, moment, moves, &mut m.wash);
        m.cells.clear();
        m.cells.extend(m.wash.iter().map(|&rgb| CellLight {
            rgb,
            saturation: 1.0,
            gain: 1.0,
        }));
        light.show(IVec2::splat(-MARGIN), lit, &m.cells);
    }

    // Without bloom nothing is brighter than white.
    let most = if effects.glow { f32::MAX } else { 1.0 };
    let cell_color = |rgb: Vec3, alpha: f32| {
        let rgb = rgb.min(Vec3::splat(most));
        LinearRgba::new(rgb.x, rgb.y, rgb.z, alpha)
    };
    painting.draw(scene, time, moves, |mark| {
        free.push(FreeGlyph {
            pos: mark.at - cell / 2.0,
            ch: mark.ch,
            color: cell_color(mark.rgb, mark.alpha),
            scale: mark.scale,
            slant: 0.0,
            turn: mark.turn,
        });
    });

    if effects.particles {
        let kinds = content.0.particles();
        let paint = |c: Rgb| settings.palette.apply(c, Role::Fg);
        let from = |origin: Vec2| Source {
            origin,
            down: Source::UPRIGHT,
            paint,
            tint: None,
        };
        let out = &mut m.scratch;
        // One emitter's particles of `kind`, as free glyphs the size of the dabs: under the
        // scene's lights, unless the kind glows or says `lit = false`.
        // A kind's cell is a share of the span here, so a plume is as tall against its
        // mountain in a window of any size.
        let reach = painting.easel.span / PARTICLE_CELLS / cell.x;
        let mut run = |kind: ParticleKindId, key: u64, source: Source<_>| {
            let kind = kinds.kind(kind);
            let home = source.origin;
            out.clear();
            particles::ambient(kind, key, source, time, out);
            for p in out.iter() {
                let pos = grid.to_screen(home + (p.pos - home) * reach);
                let c = p.color;
                let mut rgb = Vec3::new(c.red, c.green, c.blue);
                if kind.lit && !p.emissive {
                    rgb *= painting.light_at(scene, pos + cell / 2.0, time, moves);
                }
                free.push(FreeGlyph {
                    pos,
                    ch: p.ch,
                    color: cell_color(rgb, c.alpha),
                    scale: p.scale * painting.easel.scale,
                    slant: 0.0,
                    turn: 0.0,
                });
            }
        };
        for &(at, kind) in &m.fields {
            let key = FIELD_KEY ^ particles::cell_key(at.x, at.y) ^ u64::from(kind.0);
            run(kind, key, from(at.as_vec2()));
        }
        for (i, emitter) in scene.emitters.iter().enumerate() {
            let at = (painting.easel.place(emitter.at) - origin) / cell - 0.5;
            for copy in 0..emitter.copies {
                let key = EMITTER_KEY ^ ((i as u64) << 8) ^ u64::from(copy);
                run(emitter.kind, key, from(at));
            }
        }
    }
    true
}

/// The fields' cells: those of the grid, and a margin beyond it, within the field's heights,
/// a share of them by the field's density.
fn fields(scene: &TitleScene, size: IVec2, origin: Vec2, cell: Vec2, window: Vec2, m: &mut Memory) {
    let Some(painting) = &m.painting else {
        return;
    };
    m.fields.clear();
    for (i, field) in scene.fields.iter().enumerate() {
        for y in -FIELD_MARGIN..size.y + FIELD_MARGIN {
            let row = origin.y + (y as f32 + 0.5) * cell.y;
            let up = (window.y - row) / painting.easel.span;
            if up < field.height[0] || up > field.height[1] {
                continue;
            }
            for x in -FIELD_MARGIN..size.x + FIELD_MARGIN {
                let chance = anim::hash_phase(anim::scramble(
                    anim::cell_hash(Pos::new(x, y)) ^ (i as u32 + 1).wrapping_mul(0x9e37_79b9),
                ));
                if chance < field.density {
                    m.fields.push((IVec2::new(x, y), field.kind));
                }
            }
        }
    }
}

/// Bits that keep the fields' and the emitters' particle streams apart from each other's.
const FIELD_KEY: u64 = 0x5bd1_e995_0000_0000;
const EMITTER_KEY: u64 = 0xa24b_aed4_963e_e407;
