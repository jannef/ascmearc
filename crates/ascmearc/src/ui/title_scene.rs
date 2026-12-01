//! The title scene: the land behind the main menu, on the map's own layers
//! (`assets/data/title.toml`; docs/dev/rendering.md "The title scene").
//!
//! While there is no run, the map's layers are free, and the scene is drawn on them as a run
//! is: its land in the map grid's cells, in the terrain's own glyphs and colours with their
//! animation, glow, and haze; its light as the visual light; its particles as free glyphs. The
//! menu's window is the UI console over it, as over a run. The land and the light are made by
//! `render/title.rs`; this module writes them into the layers.
//!
//! What moves is a function of visual time only, so a frozen time (`--freeze-time`) draws the
//! same picture every run. Each switch stills its part: `glyph_animation` the water, `motion`
//! the clouds, `flicker` the lights' breath, `particles` the ash and the smoke, `glow` and
//! `distortion` the bloom and the haze; reduced effects leave a still, lit map.

use super::effects::{HAZE_PLUME, particle_color};
use super::presentation::Shared;
use crate::client::watch::{Revision, Tracked};
use crate::game::GameContent;
use crate::render::Rect;
use crate::render::anim::TerrainAnim;
use crate::render::console::{Cell, CellFx};
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::lighting::{CellLight, MARGIN, VisualLight};
use crate::render::particles::{self, Particle, Source};
use crate::render::post::in_range;
use crate::render::title::{self, Frame};
use crate::render::{Effects, anim};
use crate::settings::{Role, Settings};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{Flow, ParticleKindId, ParticleTrigger, TerrainId, TitleScene};
use ascmearc_core::{Dir, Pos};
use glam::{IVec2, UVec2, Vec2};

/// How often the light is made again while it moves, in frames a second of visual time: the
/// clouds drift a twentieth of a cell between two, and the lights' breath is slower still.
const LIGHT_RATE: f32 = 10.0;

/// How far beyond the grid's edge a field's cells still emit, so particles drift in over the
/// edge rather than begin at it (the particle limits' `margin`).
const FIELD_MARGIN: i32 = 4;

/// What the scene was last drawn for: the layout, the animation table, the effect switches,
/// and the content.
type Key = (u32, Revision, Effects, Revision);

/// What the scene remembers from frame to frame.
#[derive(Default)]
pub(super) struct Memory {
    key: Option<Key>,
    frame: Option<Frame>,
    land: Vec<TerrainId>,
    /// The cells whose terrain gives off particles of its own, and the fields' cells.
    sources: Vec<(IVec2, TerrainId)>,
    fields: Vec<(IVec2, ParticleKindId)>,
    /// The moment the light was last made for.
    lit: Option<f32>,
    cells: Vec<CellLight>,
    scratch: Vec<Particle>,
}

impl Memory {
    /// Forgets what was drawn: the map's layers were another's meanwhile (a run's).
    pub(super) fn forget(&mut self) {
        self.key = None;
    }
}

/// Draws the scene on the map's layers: the land when what it is drawn for changed, the light
/// when it did or its moment passed, and this frame's particles. Nothing without a scene in
/// the content. Returns whether it drew.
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
    let key = (
        layout.generation,
        shared.anims.revision(),
        *effects,
        content.revision(),
    );
    let redraw = m.key.replace(key) != Some(key);
    let cell = layout.cell.as_vec2();
    let console = UVec2::new(shared.console.cols(), shared.console.rows());
    let window = layout.window.as_vec2();
    let frame = Frame::new(window, layout.origin, cell, console);
    if redraw {
        m.frame = Some(frame);
        m.land = title::land(scene, &frame);
        grid.cell = cell;
        grid.origin = layout.origin - cell;
        grid.level_origin = IVec2::ZERO;
        grid.clip = Rect::from_corners(Vec2::ZERO, window);
        grid.free_terrain.clear();
        draw_land(content, scene, shared, &frame, grid, m);
    }
    free.clip = grid.clip;

    // The light: again when the land was drawn, and while it moves, at its own rate.
    let (drift, breathe) = (effects.motion, effects.flicker);
    let moving = (drift && scene.clouds.is_some())
        || (breathe && scene.lights.iter().any(|l| l.breathe.is_some()));
    let moment = if moving {
        (visual.seconds * LIGHT_RATE).floor() / LIGHT_RATE
    } else {
        0.0
    };
    if redraw || m.lit != Some(moment) {
        m.lit = Some(moment);
        title::light(scene, &frame, moment, (drift, breathe), &mut m.cells);
        let size = frame.size + 2 * MARGIN as u32;
        light.show(IVec2::splat(-MARGIN), size, &m.cells);
    }

    if effects.particles {
        emit(
            content,
            scene,
            settings,
            visual.seconds,
            grid,
            light,
            free,
            m,
        );
    }
    true
}

/// Writes the land into the map grid: each cell its terrain's glyph and colours, its grid
/// animation (running water flows south), and its glow and haze.
fn draw_land(
    content: &GameContent,
    scene: &TitleScene,
    shared: Shared,
    frame: &Frame,
    grid: &mut MapGrid,
    m: &mut Memory,
) {
    let (content, anims, effects) = (&content.0, shared.anims, shared.effects);
    let size = frame.size;
    grid.console.resize(size.x, size.y);
    grid.console.clear();
    m.sources.clear();
    let fx = effects.glow || effects.distortion;
    let cells = (0..size.y as i32).flat_map(|y| (0..size.x as i32).map(move |x| (x, y)));
    let bg = title::washed(scene, frame, |i| content.terrain(m.land[i]).bg);
    for (((x, y), &terrain), bg) in cells.zip(&m.land).zip(bg) {
        let def = content.terrain(terrain);
        let p = Pos::new(x, y);
        let (ch, fg) = (def.glyph_at(p), def.fg);
        grid.console.put(x, y, Cell { ch, fg, bg });
        if let Some(TerrainAnim::Grid { .. }) = anims.terrain(terrain) {
            let flow = Some(Flow::new(Dir::S, 100));
            grid.console.animate(x, y, anims.cell(terrain, p, flow));
        }
        if (def.particles.iter()).any(|e| e.on == ParticleTrigger::Ambient) {
            m.sources.push((IVec2::new(x, y), terrain));
        }
    }
    if fx {
        draw_fx(content, size, &m.land, grid);
    }
    // The fields' cells: those of the grid with one of the field's terrains, and for a field
    // of every terrain a margin beyond the grid too.
    m.fields.clear();
    for (i, field) in scene.fields.iter().enumerate() {
        let margin = if field.terrain.is_empty() {
            FIELD_MARGIN
        } else {
            0
        };
        let size = size.as_ivec2();
        for y in -margin..size.y + margin {
            for x in -margin..size.x + margin {
                let at = IVec2::new(x, y);
                let on = match title::index(frame.size, at) {
                    Some(index) => {
                        field.terrain.is_empty()
                            || field.terrain.binary_search(&m.land[index]).is_ok()
                    }
                    None => true,
                };
                let chance = anim::hash_phase(anim::scramble(
                    anim::cell_hash(Pos::new(x, y)) ^ (i as u32 + 1).wrapping_mul(0x9e37_79b9),
                ));
                if on && chance < field.density {
                    m.fields.push((at, field.kind));
                }
            }
        }
    }
}

/// The glow of glowing terrain and the haze over hot terrain, as the map's cells carry them
/// (`effects::draw_cell_fx`).
fn draw_fx(
    content: &ascmearc_core::content::Content,
    size: UVec2,
    land: &[TerrainId],
    grid: &mut MapGrid,
) {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut haze = vec![0.0f32; land.len()];
    for (i, &terrain) in land.iter().enumerate() {
        let def = content.terrain(terrain);
        let at = IVec2::new((i as u32 % size.x) as i32, (i as u32 / size.x) as i32);
        if def.haze > 0.0 {
            for (dx, dy, strength) in HAZE_PLUME {
                if let Some(j) = title::index(size, at + IVec2::new(dx, dy)) {
                    haze[j] = haze[j].max(def.haze * strength);
                }
            }
        }
    }
    for (i, &terrain) in land.iter().enumerate() {
        let glow = content.terrain(terrain).glow;
        if glow > 0.0 || haze[i] > 0.0 {
            let (x, y) = ((i as u32 % size.x) as i32, (i as u32 / size.x) as i32);
            let fx = CellFx {
                glow: byte(glow),
                haze: byte(haze[i]),
            };
            grid.console.set_fx(x, y, fx);
        }
    }
}

/// Pushes this frame's particles: the fields', the emitters', and those of the land's own
/// terrain (a volcano's smoke), lit by the scene's light unless they glow.
#[allow(clippy::too_many_arguments)]
fn emit(
    content: &GameContent,
    scene: &TitleScene,
    settings: &Settings,
    time: f32,
    grid: &MapGrid,
    light: &VisualLight,
    free: &mut FreeGlyphs,
    m: &mut Memory,
) {
    let Some(frame) = m.frame else {
        return;
    };
    let content = &content.0;
    let kinds = content.particles();
    let paint = |c: Rgb| settings.palette.apply(c, Role::Fg);
    let from = |origin: Vec2| Source {
        origin,
        down: Source::UPRIGHT,
        paint,
        tint: None,
    };
    let out = &mut m.scratch;
    // One emitter's particles of `kind`, as free glyphs: lit by the scene's light, unless the
    // kind glows or says `lit = false`.
    let mut run = |kind: ParticleKindId, key: u64, source: Source<_>| {
        let kind = kinds.kind(kind);
        out.clear();
        particles::ambient(kind, key, source, time, out);
        for p in out.iter() {
            let home = p.pos.floor().as_ivec2();
            let color = if kind.lit {
                particle_color(p, Pos::new(home.x, home.y), light)
            } else {
                in_range(p.color)
            };
            free.push(FreeGlyph {
                pos: grid.to_screen(p.pos),
                ch: p.ch,
                color,
                scale: p.scale,
                slant: 0.0,
                turn: 0.0,
            });
        }
    };
    for &(at, kind) in &m.fields {
        let key = FIELD_KEY ^ particles::cell_key(at.x, at.y) ^ u64::from(kind.0);
        run(kind, key, from(at.as_vec2()));
    }
    for &(at, terrain) in &m.sources {
        let ambient = |e: &&ascmearc_core::content::Placement| e.on == ParticleTrigger::Ambient;
        for e in content.terrain(terrain).particles.iter().filter(ambient) {
            let key = particles::cell_key(at.x, at.y);
            run(e.kind, key, from(at.as_vec2()).tinted(e.tint));
        }
    }
    for (i, emitter) in scene.emitters.iter().enumerate() {
        // The cell at its share of the window, so its particles lie on the cells as a
        // terrain's do.
        let at = (frame.at(emitter.at) - 0.5).round() + Vec2::from(emitter.offset);
        for copy in 0..emitter.copies {
            let key = EMITTER_KEY ^ ((i as u64) << 8) ^ u64::from(copy);
            run(emitter.kind, key, from(at));
        }
    }
}

/// Bits that keep the fields' and the emitters' particle streams apart from a cell's own.
const FIELD_KEY: u64 = 0x5bd1_e995_0000_0000;
const EMITTER_KEY: u64 = 0xa24b_aed4_963e_e407;
