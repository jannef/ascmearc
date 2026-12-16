//! The title scene: the painting behind the main menu, on the map's own layers
//! (`assets/data/title.toml`; docs/dev/rendering.md "The title scene").
//!
//! While there is no run, the map's layers are free, and the scene is drawn on them: its wash
//! (the sky's colour, the air the lights light, the clouds' veil) as the light on the map
//! grid's white cells, its dabs as free glyphs much smaller than a cell, and its particles as
//! emitter rows the engine draws. The menu's window is the UI console over it, as over a run.
//! The painting is made by `render/title/`; this module puts it on the layers.
//!
//! Behind the death screen the scene is drawn covered (`death_scene.rs`): where the paper still
//! is, its light in place of the wash and none of the dabs; elsewhere the night, as much of it
//! as has come up.
//!
//! What moves is a function of visual time only, so a frozen time (`--freeze-time`) draws the
//! same picture every run. Each switch stills its part: `motion` the clouds and the storm,
//! `flicker` the stars, the windows, the lava, and the fire's breath, `glyph_animation` the
//! water's glitter, `particles` the ash, the smoke, and the sparks, `glow` the bloom; reduced
//! effects leave a still painting.

use super::death_scene::Cover;
use super::particle_mask;
use super::presentation::Shared;
use crate::client::watch::{Revision, Tracked};
use crate::frontend::LightParams;
use crate::frontend::particles::{EMITTER_OVER, EmitterRow, KIND_LIT, KindRow, emitter_flags};
use crate::game::GameContent;
use crate::render::color::LinearRgba;
use crate::render::console::Cell;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::lighting::{MARGIN, Night, VisualLight};
use crate::render::particles::{Layer, Placer, Row, key};
use crate::render::title::{Moves, Painting};
use crate::render::{Effects, Rect};
use crate::settings::Settings;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{FramePace, GraphicsQuality, MaskSet, ParticleKindId, TitleScene};
use ascmearc_shade::CellLight;
use glam::{IVec2, UVec2, Vec2, Vec3, Vec4};

/// How many of a particle kind's cells lie across a span: its motion is measured in them.
const PARTICLE_CELLS: f32 = 120.0;

/// The cells of a field's tile: they share one light, the scene's at the tile's middle.
const TILE: IVec2 = IVec2::new(4, 2);

/// Salts that keep the fields' and the emitters' particle streams apart.
const FIELD: u64 = 0x5bd1_e995_0000_0000;
const EMITTER: u64 = 0xa24b_aed4_963e_e407;

/// What the scene was last painted for: the layout, the effect switches, and the content.
type Key = (u32, Effects, Revision);

/// What the scene remembers from frame to frame. Dropped whenever the map's layers change
/// hands (`MapPresentation::take`): a run holds none of it.
#[derive(Default)]
pub(super) struct Memory {
    key: Option<Key>,
    painting: Option<Painting>,
    /// The visual time the wash was last laid at, and its light at rest on each cell of the
    /// light's grid (the compose pass moves it, `LightParams::title`).
    washed: Option<f32>,
    cells: Vec<CellLight>,
    emitters: Vec<EmitterRow>,
    /// The moment the dabs were last painted for, and they.
    painted: Option<f32>,
    dabs: Vec<FreeGlyph>,
    /// The dabs that show under the cover the light was last laid under, as they show.
    shown: Vec<FreeGlyph>,
    /// The cover the light was last laid under (`Cover::key`), if any.
    covered: Option<(u32, u32)>,
}

impl Memory {
    /// The wash at rest as the light of each cell of the light's grid, and when it was laid.
    pub(super) fn wash(&self) -> (Option<f32>, &[CellLight]) {
        (self.washed, &self.cells)
    }

    /// A dab's size against a cell: here a particle kind's size is against a dab.
    pub(super) fn dab(&self) -> f32 {
        self.painting.as_ref().map_or(1.0, |p| p.easel.scale)
    }
}

/// The kinds table as the scene draws it: each kind's size against a dab (`dab`, from
/// [`Memory::dab`]), and a lit kind lit by its emitter's tint, the scene's lights there
/// ([`emitters`]), not by the visual light, which here is the wash.
pub(super) fn kinds(rows: &mut [KindRow], dab: f32) {
    for row in rows {
        row.shape[2] *= dab;
        row.shape[3] *= dab;
        row.flags[0] &= !KIND_LIT;
    }
}

/// How many times a second of visual time a window draws `scene` while nothing else on the
/// screen moves, at `quality` with `effects`: the frame `pace`'s `frames` rounded up to a
/// whole number of frames a dab moment, so that they are evenly spaced and the dabs are
/// painted again at one of them (the wash's moments are among the dabs'; between two only the
/// particles move), or its `still` when nothing in the scene moves (reduced effects). Without
/// a frame pace, at the dabs' moments, and none while nothing moves. None without a scene:
/// nothing on the layers moves.
pub(crate) fn frame_rate(
    scene: Option<&TitleScene>,
    pace: Option<&FramePace>,
    quality: GraphicsQuality,
    effects: &Effects,
) -> Option<f32> {
    let dabs = scene?.pace.dabs(quality);
    let moves = effects.motion || effects.flicker || effects.glyph_animation;
    if !(moves || effects.particles) {
        return pace.map(|p| p.still);
    }
    let frames = pace.map_or(dabs, |p| p.frames(quality));
    Some(dabs * (frames / dabs).ceil().max(1.0))
}

/// The seconds of visual time from `time` to the scene's next frame, drawn `rate` times a
/// second ([`frame_rate`]); none to come without a rate. The client's frames need come no
/// oftener (`Frame::wait`).
pub(super) fn still_for(time: f32, rate: Option<f32>) -> f32 {
    match rate {
        Some(rate) => ((time * rate).floor() + 1.0) / rate - time,
        None => f32::INFINITY,
    }
}

/// The moment of `time` at `rate` moments a second; 0 when nothing `moves`.
fn moment(time: f32, rate: f32, moves: bool) -> f32 {
    if moves {
        (time * rate).floor() / rate
    } else {
        0.0
    }
}

/// Draws the scene on the map's layers: the painting is made when what it is made for
/// changed, the wash and the particles' emitters when it was or their moment passed, and the
/// dabs at theirs; under a `cover` (the death scene's), the light is laid under it whenever it
/// changed too, and the dabs show only as much as the night does where they are. Between two
/// the dabs are kept ([`FreeGlyphs::keep`]), so they do not cross again. Nothing without a scene
/// in the content. Returns whether it drew.
#[allow(clippy::too_many_arguments)]
pub(super) fn present(
    content: &Tracked<GameContent>,
    settings: &Settings,
    shared: Shared,
    grid: &mut MapGrid,
    (light, params): (&mut VisualLight, &mut LightParams),
    (free, particles): (&mut FreeGlyphs, &mut Layer),
    m: &mut Memory,
    cover: Option<&Cover>,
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
    // The grid: the UI console's cells and one more on every side, so the strips left over
    // where the window is not a whole number of cells are painted too.
    let size = UVec2::new(shared.console.cols(), shared.console.rows()) + 2;
    let origin = layout.origin - cell;
    let lit = size + 2 * MARGIN as u32;
    let kinds = content.0.particles();
    let margin = kinds.limits().margin;
    if redraw {
        let window = layout.window.as_vec2();
        grid.cell = cell;
        grid.origin = origin;
        grid.level_origin = IVec2::ZERO;
        grid.clip = Rect::from_corners(Vec2::ZERO, window);
        grid.free_terrain.clear();
        grid.console.resize(size.x, size.y);
        // White cells: the wash is the light on them, which the shader eases from cell to cell.
        let blank = Cell {
            ch: ' ',
            fg: Rgb::BLACK,
            bg: Rgb::WHITE,
        };
        grid.console.fill(0, 0, size.x as i32, size.y as i32, blank);
        let first = origin - cell * MARGIN as f32;
        let painting = Painting::new(scene, window, cell, lit.as_ivec2(), first);
        free.sky = painting.sky();
        // Every particle shows anywhere on the grid and its margin.
        let (at, cells) = (-IVec2::splat(margin as i32), size + 2 * margin);
        let seen = vec![MaskSet::SEEN.bits(); (cells.x * cells.y) as usize];
        particle_mask::write(&seen, &[], at, cells, particles);
        (m.painting, m.washed, m.painted) = (Some(painting), None, None);
    }
    free.clip = grid.clip;
    let Memory {
        painting: Some(painting),
        washed,
        cells,
        emitters,
        painted,
        dabs,
        shown,
        covered,
        ..
    } = m
    else {
        return false;
    };
    let moves = Moves {
        drift: effects.motion,
        flicker: effects.flicker,
        glitter: effects.glyph_animation,
    };
    let time = visual.seconds;
    let pace = scene.pace;

    let under = cover.and_then(|c| c.key);
    let recovered = std::mem::replace(covered, under) != under;
    if washed.is_none() || recovered {
        let night: Vec<(Vec3, f32, Vec3)> = painting.night().collect();
        if washed.is_none() {
            *washed = Some(time);
            cells.clear();
            cells.extend(night.iter().map(|&(rgb, ..)| CellLight {
                rgb,
                saturation: 1.0,
                gain: 1.0,
            }));
        }
        let wash: Vec<Vec4> = night.iter().map(|&(rgb, sky, _)| rgb.extend(sky)).collect();
        let warm: Vec<Vec3> = night.iter().map(|&(.., warm)| warm).collect();
        let at = IVec2::splat(-MARGIN);
        match cover {
            Some(cover) if cover.cells.len() == cells.len() => {
                let laid: Vec<CellLight> = (cells.iter().zip(&cover.cells))
                    .map(|(&wash, look)| look.light(wash))
                    .collect();
                let shows: Vec<f32> = cover.cells.iter().map(|look| look.night()).collect();
                let night = Night {
                    wash: &wash,
                    warm: &warm,
                    shows: &shows,
                };
                light.show(at, lit, &laid, &cover.walls, Some(night));
            }
            _ => {
                let shows = vec![1.0; cells.len()];
                let night = Night {
                    wash: &wash,
                    warm: &warm,
                    shows: &shows,
                };
                light.show(at, lit, cells, &[], Some(night));
            }
        }
    }
    params.title = Some(painting.wash(scene, time, moves));

    let now = moment(
        time,
        pace.dabs(settings.graphics_quality),
        moves.drift || moves.flicker || moves.glitter,
    );
    let repainted = painted.replace(now) != Some(now);
    if repainted {
        emitters.clear();
        if effects.particles {
            let placer = Placer {
                kinds,
                palette: settings.palette,
            };
            let at = Place {
                origin,
                cell,
                size: size.as_ivec2(),
                margin: margin as i32,
            };
            emit(scene, painting, placer, at, (now, moves), emitters);
        }
        // Without bloom nothing is brighter than white.
        let most = if effects.glow { f32::MAX } else { 1.0 };
        dabs.clear();
        // Shape light (#2293): the painted glyphs lit by their shapes, by the wash's light (the
        // host reads it where each glyph is).
        let tilt = content.0.shape_light().title;
        painting.draw(scene, now, moves, |mark| {
            let rgb = mark.rgb.min(Vec3::splat(most));
            let color = LinearRgba::new(rgb.x, rgb.y, rgb.z, mark.alpha);
            let dab = FreeGlyph {
                scale: mark.scale,
                turn: mark.turn,
                under_sky: mark.behind,
                ..FreeGlyph::upright(mark.at - cell / 2.0, mark.ch, color)
            };
            dabs.push(dab.shaped(tilt));
        });
    }
    // A cover not worked out yet may change unseen: the dabs are laid under it again.
    let fresh = repainted || recovered || cover.is_some() && under.is_none();
    let dabs = match cover {
        None => dabs,
        Some(cover) => {
            if fresh {
                shown.clear();
                shown.extend(dabs.iter().filter_map(|&glyph| {
                    let shows = cover.night_at(glyph.pos + cell / 2.0);
                    let mut glyph = glyph;
                    glyph.color.alpha *= shows;
                    (shows > 0.0).then_some(glyph)
                }));
            }
            shown
        }
    };
    if fresh {
        dabs.iter().for_each(|&glyph| free.push(glyph));
    } else {
        free.keep(dabs);
    }
    for &row in emitters.iter() {
        particles.emitters.push(row);
    }
    true
}

/// Where the particles are placed: the grid's first cell's corner and a cell, in pixels; its
/// cells; and the mask's margin round it.
struct Place {
    origin: Vec2,
    cell: Vec2,
    size: IVec2,
    margin: i32,
}

/// The particles' emitter rows into `out`: each `[[field]]` over the grid and the margin, in
/// tiles; each `[[emitter]]` at its place. All over every dab (the scene never splits the
/// free glyphs), and a lit kind's tinted by the scene's lights at `time`.
fn emit(
    scene: &TitleScene,
    painting: &Painting,
    placer: Placer,
    at: Place,
    (time, moves): (f32, Moves),
    out: &mut Vec<EmitterRow>,
) {
    let easel = &painting.easel;
    // The emitter's frame: `down`'s length is the emitter's unit (`EmitterRow::down`), so a
    // `down` longer than 1 stretches every displacement of its particles, a kind's cell is a
    // share of the span, and a plume is as tall against its mountain in a window of any size.
    let down = Vec2::new(0.0, easel.span / PARTICLE_CELLS / at.cell.x);
    let row = |kind: ParticleKindId, salt: u64, n: usize, cell: Vec2, pixel: Vec2| {
        let mut row = placer.of_kind(kind, true, key(scene.seed ^ salt, n), cell);
        let k = placer.kinds.kind(kind);
        if k.lit && k.glow == 0.0 {
            let rgb = painting.light_at(scene, pixel, time, moves);
            row.tint = [rgb.x, rgb.y, rgb.z, 0.0];
        }
        row.turned(down)
    };
    let (first, last) = (IVec2::splat(-at.margin), at.size + at.margin);
    for (i, field) in scene.fields.iter().enumerate() {
        for y in (first.y..last.y).step_by(TILE.y as usize) {
            for x in (first.x..last.x).step_by(TILE.x as usize) {
                let corner = IVec2::new(x, y);
                let tile = TILE.min(last - corner);
                let middle = at.origin + (corner.as_vec2() + tile.as_vec2() / 2.0) * at.cell;
                let mut r = row(field.kind, FIELD, i, corner.as_vec2(), middle);
                r.flags = emitter_flags(EMITTER_OVER, 0, field.density);
                out.push(r.field(tile, MaskSet::SEEN.bits(), [0.0, f32::MAX]));
            }
        }
    }
    for (i, emitter) in scene.emitters.iter().enumerate() {
        let pixel = easel.place(emitter.at);
        let cell = (pixel - at.origin) / at.cell - 0.5;
        out.push(row(emitter.kind, EMITTER, i, cell, pixel));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::anim::AnimTable;
    use crate::render::atlas::{Font, GlyphAtlas};
    use crate::render::console::Console;
    use crate::render::title::heap;
    use crate::render::{ConsoleLayout, VisualTime};

    impl Memory {
        /// The bytes the scene holds on the heap: its painting and the buffers it fills.
        pub(crate) fn held(&self) -> usize {
            self.painting.as_ref().map_or(0, Painting::held)
                + heap(&self.cells)
                + heap(&self.emitters)
                + heap(&self.dabs)
                + heap(&self.shown)
        }
    }

    /// Shape light is read by the host from the map's light (#2554): the title's dabs, shaped,
    /// are the same whatever light lies under them. The scene is presented, then painted again
    /// at the same moment over a different light (the wash laid again brighter, unevenly); the
    /// dabs pushed are the same.
    #[test]
    fn the_shaped_dabs_are_the_same_under_another_light() {
        let content = Tracked::new(GameContent(std::sync::Arc::new(
            ascmearc_assets::content().expect("the content"),
        )));
        assert!(content.0.shape_light().title > 0.0, "the title is shaped");
        let settings = Settings::default();
        let mut console = Console::default();
        console.resize(40, 12);
        let layout = ConsoleLayout {
            window: UVec2::new(320, 192),
            scale: 1.0,
            origin: Vec2::ZERO,
            cell: UVec2::new(8, 16),
            generation: 1,
        };
        let (atlas, anims) = (GlyphAtlas::default(), AnimTable::default());
        let font = Font::load().expect("the font");
        let visual = VisualTime {
            seconds: 1.0,
            frozen: true,
        };
        let effects = settings.effective_effects(false);
        let shared = Shared {
            console: &console,
            layout: &layout,
            atlas: &atlas,
            anims: &anims,
            font: &font,
            visual: &visual,
            effects: &effects,
            light_mode: Default::default(),
            creature_shadows: false,
            corner_shadows: false,
        };
        let (mut grid, mut light) = (MapGrid::default(), VisualLight::default());
        let (mut free, mut particles) = (FreeGlyphs::default(), Layer::default());
        let mut m = Memory::default();
        let mut params = LightParams::default();
        let mut dabs = |light: &mut VisualLight, m: &mut Memory| {
            free.clear();
            let layers = (&mut free, &mut particles);
            assert!(present(
                &content,
                &settings,
                shared,
                &mut grid,
                (light, &mut params),
                layers,
                m,
                None
            ));
            free.glyphs().to_vec()
        };
        let first = dabs(&mut light, &mut m);
        assert!(first.iter().any(|g| g.shape_tilt > 0.0), "shaped dabs");
        let lit = UVec2::new(40, 12) + 2 + 2 * MARGIN as u32;
        assert_eq!(m.cells.len(), (lit.x * lit.y) as usize);
        let other: Vec<CellLight> = (m.cells.iter().enumerate())
            .map(|(i, c)| CellLight {
                rgb: c.rgb * (1.0 + (i % 3) as f32),
                ..*c
            })
            .collect();
        light.show(IVec2::splat(-MARGIN), lit, &other, &[], None);
        m.painted = None;
        assert_eq!(dabs(&mut light, &mut m), first);
    }

    fn shipped() -> TitleScene {
        let content = ascmearc_assets::content().expect("the content");
        content.title().expect("the scene").clone()
    }

    fn shipped_pace() -> FramePace {
        let content = ascmearc_assets::content().expect("the content");
        *content.pace().expect("the frame pace")
    }

    /// The shipped scene with its `low` dabs set to `dabs`, and a frame pace whose `low` frames
    /// are `frames`.
    fn scene(dabs: f32, frames: f32) -> (TitleScene, FramePace) {
        let mut scene = shipped();
        let text = format!("dabs = {{ low = {dabs}, medium = 40, max = 60 }}");
        scene.pace = toml::from_str(&text).expect("a pace");
        let text = format!("still = 20\nframes = {{ low = {frames}, medium = 40, max = 60 }}");
        (scene, toml::from_str(&text).expect("a frame pace"))
    }

    // A still title is drawn `frames` times a second at least, rounded up to a whole number a
    // dab moment: evenly spaced, and every dab moment is one of the frames.
    #[test]
    fn a_still_title_is_drawn_at_every_dab_moment_and_evenly_between() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let on = Settings::default().effective_effects(false);
        for (dabs, frames, rate) in [
            (20.0, 20.0, 20.0),
            (20.0, 25.0, 40.0),
            (20.0, 30.0, 40.0),
            (20.0, 40.0, 40.0),
            (20.0, 60.0, 60.0),
            (40.0, 30.0, 40.0),
            (60.0, 60.0, 60.0),
        ] {
            let (scene, pace) = scene(dabs, frames);
            let got = frame_rate(Some(&scene), Some(&pace), GraphicsQuality::Low, &on);
            assert_eq!(got, Some(rate), "{dabs}/{frames}");
            let step = 1.0 / rate;
            for k in 0..40 {
                let at = k as f32 * step + 0.3 * step;
                assert!(near(still_for(at, got), 0.7 * step), "{frames}: {at}");
            }
            // From a frame, the next dab moment is reached by whole frames.
            let per_dab = rate / dabs;
            assert!(near(per_dab, per_dab.round()), "{frames}");
        }
    }

    // The pace follows the graphics quality; with nothing in the scene moving (reduced
    // effects) it is the frame pace's `still` at any quality; without a scene, no frame is
    // due. Without a frame pace the scene is drawn at its dabs' moments, and not while still.
    #[test]
    fn the_pace_follows_the_quality_and_reduced_effects_drop_it_to_still() {
        let (scene, pace) = (shipped(), shipped_pace());
        let on = Settings::default().effective_effects(false);
        let rate = |q| frame_rate(Some(&scene), Some(&pace), q, &on).unwrap();
        let rates = GraphicsQuality::ALL.map(rate);
        assert!(rates[0] <= rates[1] && rates[1] <= rates[2], "{rates:?}");
        let reduced = Settings::default().effective_effects(true);
        for quality in GraphicsQuality::ALL {
            let rate = frame_rate(Some(&scene), Some(&pace), quality, &reduced);
            assert_eq!(rate, Some(pace.still), "{quality:?}");
            let dabs = scene.pace.dabs(quality);
            assert_eq!(frame_rate(Some(&scene), None, quality, &on), Some(dabs));
            assert_eq!(frame_rate(Some(&scene), None, quality, &reduced), None);
        }
        let max = GraphicsQuality::Max;
        assert_eq!(frame_rate(None, Some(&pace), max, &on), None);
        assert_eq!(still_for(1.0, None), f32::INFINITY);
    }
}
