//! The map's presentation as the client's own state (`docs/dev/client.md`, step 5c): what is
//! on the map and moving over it, kept from frame to frame, and the steps that show a run each
//! frame, in the order their schedule chained them ([`MapPresentation::present`]).
//!
//! Each step is a plain function of its module ([`motion`], [`effects`], [`missiles`], ...),
//! which reads the run's perception snapshot and writes one of the layers here: the map grid,
//! the visual light, the free glyphs, the glows. What a step remembers between frames (what it
//! last saw of the run, its particles' sources, its scratch buffers) is in [`Memory`].
//!
//! [`motion`]: super::motion
//! [`effects`]: super::effects
//! [`missiles`]: super::missiles

use super::effects::{self, Bursts};
use super::missiles::{self, Missiles};
use super::motion::{self, Motion};
use super::sounds::{self, SoundMarkers};
use super::spells::{self, Spells};
use super::{
    DevOverlays, MapKey, altar_halo, flames, glyphs, rain, sensed, spell_glow, target, title_scene,
};
use crate::client::watch::{Seen, Tracked};
use crate::frontend;
use crate::game::{Game, GameContent};
use crate::input::InputMode;
use crate::render::Rect;
use crate::render::anim::AnimTable;
use crate::render::atlas::{Font, GlyphAtlas};
use crate::render::console::Console;
use crate::render::free_glyph::{self, FreeGlyphs};
use crate::render::glow::{self, Glows};
use crate::render::glyph_glow::GlyphGlow;
use crate::render::grid::MapGrid;
use crate::render::lighting::{self, SpellLights, Transients, VisualLight};
use crate::render::particles::Particle;
use crate::render::post::{self, ScreenTints};
use crate::render::shadows::{self, Shadows};
use crate::render::{ConsoleLayout, Effects, Rendering, VisualTime};
use crate::settings::Settings;

/// What the map's presentation reads of the rest of the client's rendering: the UI console
/// (for its size), and what the rendering keeps (`render::Rendering`): where the console sits,
/// the atlas and its font, the animation table, the visual clock, and the effect switches.
#[derive(Clone, Copy)]
pub(crate) struct Shared<'a> {
    pub console: &'a Console,
    pub layout: &'a ConsoleLayout,
    pub atlas: &'a GlyphAtlas,
    pub anims: &'a AnimTable,
    pub font: &'a Font,
    pub visual: &'a VisualTime,
    pub effects: &'a Effects,
}

impl<'a> Shared<'a> {
    pub(crate) fn of(rendering: &'a Rendering, console: &'a Console) -> Self {
        Self {
            console,
            layout: &rendering.layout,
            atlas: &rendering.atlas,
            anims: &rendering.anims,
            font: &rendering.font,
            visual: &rendering.visual,
            effects: &rendering.effects,
        }
    }
}

/// The map as it is shown: its layers, and what moves over it. A field of the client.
#[derive(Default)]
pub(crate) struct MapPresentation {
    /// The map grid and where it sits on screen.
    pub grid: MapGrid,
    /// The camera, and the creatures sliding between cells.
    motion: Motion,
    missiles: Missiles,
    spells: Spells,
    bursts: Bursts,
    sounds: SoundMarkers,
    /// The screen tints over the map viewport.
    tints: ScreenTints,
    /// The visual light, with what it is composited from beyond the run.
    light: VisualLight,
    shadows: Tracked<Shadows>,
    transients: Transients,
    spell_lights: SpellLights,
    /// The free glyphs and the glows of this frame, pushed anew each frame.
    pub free: FreeGlyphs,
    pub glows: Glows,
    /// The glowing glyphs' atlas, the client's half.
    glyph_glow: GlyphGlow,
    /// What the layers' packing last sent.
    free_sent: free_glyph::Sent,
    glow_sent: glow::Sent,
    memory: Memory,
}

/// What each step remembers from frame to frame, a field (or a few) for each step that
/// remembers anything.
#[derive(Default)]
struct Memory {
    /// Who drew on the map's layers last ([`MapPresentation::take`]).
    owner: Option<Layers>,
    /// The console's layout, the animation table, and the effect switches as the steps last
    /// saw them: one look a frame, for the steps that ask whether one changed.
    layout: Option<u32>,
    anims: Seen,
    switches: Option<Effects>,
    motion: Seen,
    bursts: Seen,
    missiles: Seen,
    spells: [Seen; 2],
    sounds: Seen,
    /// What the map grid was last drawn for, and the run and the overlays then.
    drawn: Option<MapKey>,
    map: [Seen; 2],
    shadows: Seen,
    light: [Seen; 2],
    school_colors: spell_glow::SchoolColors,
    glowing: spell_glow::Glowing,
    spell_glow: [Seen; 2],
    halos: altar_halo::Halos,
    altar_halo: Seen,
    sources: effects::Sources,
    effects_scratch: Vec<Particle>,
    effects: Seen,
    wet: rain::Wet,
    rain_scratch: (Vec<Particle>, Vec<f32>),
    rain: Seen,
    missiles_scratch: Vec<Particle>,
    burning: flames::Burning,
    spells_scratch: Vec<Particle>,
    /// The title scene, drawn on the map's layers while there is no run.
    title: title_scene::Memory,
}

/// Who draws on the map's layers: a run, or with none the title scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layers {
    Run,
    Title,
}

impl MapPresentation {
    /// Gives the map's layers to `owner`. When they change hands, what the other drew is
    /// forgotten, so each draws its own in full again: the map grid's key, the title's key, and
    /// the light's last composite.
    fn take(&mut self, owner: Layers) {
        let m = &mut self.memory;
        if m.owner.replace(owner) != Some(owner) {
            m.drawn = None;
            m.title.forget();
            self.light.invalidate();
        }
    }

    /// How a frame begins: the layers that are pushed anew every frame are empty.
    pub(crate) fn begin(&mut self) {
        self.free.clear();
        self.glows.clear();
    }

    /// Ends the run on screen: nothing of it stays (the map, motion).
    pub(crate) fn leave_run(&mut self) {
        self.grid.console.clear();
        self.grid.free_terrain.clear();
        self.grid.clip = Rect::default();
        self.motion = Motion::default();
    }

    /// Shows the title scene (`title_scene.rs`) on the map's layers: the frame of a client
    /// with no run, whatever screen is open over it.
    pub(crate) fn present_title(
        &mut self,
        content: &Tracked<GameContent>,
        settings: &Settings,
        shared: Shared,
    ) {
        self.take(Layers::Title);
        let (grid, light, free) = (&mut self.grid, &mut self.light, &mut self.free);
        let title = &mut self.memory.title;
        title_scene::present(content, settings, shared, grid, light, free, title);
    }

    /// Shows `game` as the frame's actions left it: what moves is tracked, the map grid is
    /// placed and drawn, the light is composited, and the glows and the free glyphs are
    /// pushed, bottom to top. The steps run in this order every frame of a run.
    pub(crate) fn present(
        &mut self,
        game: &Tracked<Game>,
        settings: &Tracked<Settings>,
        mode: &Tracked<InputMode>,
        overlays: &Tracked<DevOverlays>,
        shared: Shared,
    ) {
        let Shared {
            console,
            layout,
            atlas,
            anims,
            font,
            visual,
            effects,
        } = shared;
        self.take(Layers::Run);
        let m = &mut self.memory;
        // What changed since the steps last ran, of what has no reader but them.
        let layout_changed = m.layout.replace(layout.generation) != Some(layout.generation);
        let anims_changed = m.anims.changed(anims.revision());
        let effects_changed = m.switches.replace(*effects) != Some(*effects);

        let motion = &mut self.motion;
        motion::track(
            game,
            console,
            visual,
            effects,
            motion,
            layout_changed,
            &mut m.motion,
        );
        let (bursts, tints) = (&mut self.bursts, &mut self.tints);
        effects::track(game, visual, effects, bursts, tints, &mut m.bursts);
        missiles::track(game, visual, effects, &mut self.missiles, &mut m.missiles);
        spells::track(game, visual, effects, &mut self.spells, &mut m.spells);
        sounds::track(game, visual, &mut self.sounds, &mut m.sounds);

        super::draw_map_layer(
            game,
            console,
            layout,
            &self.motion,
            &self.missiles,
            &self.spells,
            mode,
            visual,
            anims,
            overlays,
            effects,
            &mut self.grid,
            &mut m.drawn,
            (layout_changed, anims_changed, effects_changed),
            &mut m.map,
        );
        let grid = &self.grid;

        missiles::lights(game, visual, &self.missiles, &mut self.transients);
        spells::lights(game, visual, effects, &self.spells, &mut self.spell_lights);
        shadows::update(game, &mut self.shadows, &mut m.shadows);
        lighting::update(
            game,
            grid,
            visual,
            effects,
            &self.shadows,
            &self.transients,
            &self.spell_lights,
            &mut self.light,
            &mut m.light,
        );
        let light = &self.light;

        spell_glow::emit(
            game,
            grid,
            &self.motion,
            visual,
            effects,
            settings,
            light,
            (font, atlas),
            &mut self.glows,
            &mut m.school_colors,
            &mut m.glowing,
            effects_changed,
            &mut m.spell_glow,
        );
        altar_halo::emit(
            game,
            grid,
            light,
            (font, atlas),
            &mut self.glows,
            &mut m.halos,
            &mut m.altar_halo,
        );
        let free = &mut self.free;
        effects::emit(
            game,
            grid,
            &self.motion,
            visual,
            effects,
            &self.bursts,
            &self.missiles,
            settings,
            light,
            free,
            &mut m.sources,
            &mut m.effects_scratch,
            &mut m.effects,
        );
        rain::emit(
            game,
            grid,
            visual,
            effects,
            settings,
            light,
            free,
            &mut m.wet,
            &mut m.rain_scratch,
            &mut m.rain,
        );
        sounds::emit(game, grid, visual, effects, settings, &self.sounds, free);
        sensed::emit(game, grid, settings, free);
        glyphs::emit(
            game,
            grid,
            &self.motion,
            visual,
            effects,
            settings,
            light,
            free,
        );
        missiles::emit(
            game,
            grid,
            visual,
            effects,
            settings,
            light,
            &self.missiles,
            free,
            &mut m.missiles_scratch,
        );
        target::emit_path(game, mode, grid, settings, free);
        // The particles of the layer `over` go between what is pushed above and below here.
        free.split();
        // Burning terrain's standing flames (`flames.rs`), under the spells.
        flames::emit(game, grid, visual, effects, settings, free, &mut m.burning);
        // Spell effects are light themselves: on top of everything on the map.
        spells::emit(
            game,
            grid,
            visual,
            effects,
            settings,
            light,
            &self.spells,
            free,
            &mut m.spells_scratch,
        );
    }

    /// How much the spell effects darken everything else on the map, 0 for not at all
    /// (`ConsoleParams::dim`); all of it under the title scene.
    pub(crate) fn dim(&self) -> f32 {
        // The title scene's light is its wash, to the last of it: it has no readability floor.
        if self.memory.owner == Some(Layers::Title) {
            return 1.0;
        }
        1.0 - self.spell_lights.keep()
    }

    /// The visual light for the frame (`Frame::light`), when it changed or the host asked
    /// again (`resend`).
    pub(crate) fn pack_light(&mut self, resend: bool) -> Option<frontend::Light> {
        (self.light.is_dirty() || resend)
            .then(|| self.light.take_texels(resend))
            .flatten()
    }

    /// The glow layer for the frame (`Frame::glow`).
    pub(crate) fn pack_glow(&mut self, resend: bool, shared: Shared) -> frontend::Glow {
        let (glows, glyphs) = (&self.glows, &mut self.glyph_glow);
        let sent = &mut self.glow_sent;
        glow::compose(resend, glows, glyphs, shared.font, shared.atlas, sent)
    }

    /// The free-glyph layer for the frame (`Frame::glyphs`).
    pub(crate) fn pack_glyphs(&mut self, resend: bool, shared: Shared) -> frontend::FreeGlyphs {
        free_glyph::compose(resend, &self.free, shared.atlas, &mut self.free_sent)
    }

    /// The frame's tint over the map viewport at `time` (`Frame::post`).
    pub(crate) fn pack_tint(&mut self, screen_fades: bool, time: f32) -> Option<frontend::Tint> {
        post::compose(&mut self.tints, screen_fades, self.grid.clip, time)
    }
}
