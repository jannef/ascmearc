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

use super::dying::{self, Dying};
use super::effects::{self, Bursts};
use super::missiles::{self, Missiles};
use super::motion::{self, Motion};
use super::slow_eyes::{self, SlowEyes};
use super::sounds::{self, SoundMarkers};
use super::spells::{self, Spells};
use super::sway::{self, WorldSway};
use super::vignette::{self, Vignette};
use super::{
    DevOverlays, MapKey, altar_halo, death_burn, death_scene, fields, fire_burn, fire_dabs, flames,
    glyphs, morph_demo, particle_mask, rain, sensed, spell_glow, target, title_scene,
};
use crate::client::watch::{Seen, Tracked};
use crate::frontend::{self, LightMode, LightParams};
use crate::game::{Game, GameContent};
use crate::input::InputMode;
use crate::render::Rect;
use crate::render::anim::AnimTable;
use crate::render::atlas::{self, Font, GlyphAtlas};
use crate::render::clouds;
use crate::render::console::Console;
use crate::render::death::{Brushwork, Sheet};
use crate::render::free_glyph::{self, FreeGlyphs, Own};
use crate::render::glow::{self, Glows};
use crate::render::glyph_glow::GlyphGlow;
use crate::render::grid::MapGrid;
use crate::render::lighting::{self, Moment, Setup, SpellLights, Transients, VisualLight};
use crate::render::particle_budget::Budget;
use crate::render::particles::{self, Placer};
use crate::render::post::{self, ScreenTints};
use crate::render::title::Easel;
use crate::render::{ConsoleLayout, Effects, Rendering, VisualTime};
use crate::settings::{Palette, Role, Settings};
use ascmearc_core::Pos;
use ascmearc_core::content::{Content, ShapeLight};
use glam::{IVec2, UVec2};

/// What the map's presentation reads of the rest of the client's rendering: the UI console
/// (for its size), and what the rendering keeps (`render::Rendering`): where the console sits,
/// the atlas and its font, the animation table, the visual clock, the effect switches, and the
/// lighting.
#[derive(Clone, Copy)]
pub(crate) struct Shared<'a> {
    pub console: &'a Console,
    pub layout: &'a ConsoleLayout,
    pub atlas: &'a GlyphAtlas,
    pub anims: &'a AnimTable,
    pub font: &'a Font,
    pub visual: &'a VisualTime,
    pub effects: &'a Effects,
    /// How the map reads its light, whether creatures cast shadows, and whether open cells
    /// beside solid terrain are shadowed.
    pub light_mode: LightMode,
    pub creature_shadows: bool,
    pub corner_shadows: bool,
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
            light_mode: rendering.light_mode,
            creature_shadows: rendering.creature_shadows,
            corner_shadows: rendering.corner_shadows,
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
    /// The creatures last seen, and the dead ones' glyphs fading.
    dying: Dying,
    sounds: SoundMarkers,
    /// The screen tints over the map viewport.
    tints: ScreenTints,
    /// The visual light, with what it is composited from beyond the run.
    light: VisualLight,
    /// The frame's part of the light (`Frame::light_params`): a run's, or none under the
    /// title and the death scene, whose light is shown as it is.
    light_params: LightParams,
    /// The share of light (and of the readability floor) the darkened view keeps
    /// (`Moment::keep`): 1 when nothing darkens it.
    keep: f32,
    transients: Transients,
    spell_lights: SpellLights,
    /// The eyes getting used to a sharp change of light.
    eyes: SlowEyes,
    /// The vignette, and the shadows of hard blows on the player.
    vignette: Vignette,
    /// The world swaying while the player reels or is under water.
    sway: WorldSway,
    /// The free glyphs and the glows of this frame, pushed anew each frame.
    pub free: FreeGlyphs,
    pub glows: Glows,
    /// The particle layer: this frame's emitters, placed anew each frame, and the cell mask.
    particles: particles::Layer,
    /// The glowing glyphs' atlas, the client's half.
    glyph_glow: GlyphGlow,
    /// What the layers' packing last sent.
    free_sent: free_glyph::Sent,
    glow_sent: glow::Sent,
    particles_sent: particles::Sent,
    /// `--morph`: the two glyphs of the dev demo of a morph (`morph_demo.rs`).
    pub morph_demo: Option<[char; 2]>,
    memory: Memory,
}

/// What each step remembers from frame to frame, a field (or a few) for each step that
/// remembers anything.
#[derive(Default)]
struct Memory {
    /// Who drew on the map's layers last ([`MapPresentation::take`]).
    owner: Option<Layers>,
    /// The console's layout, the animation table, and the effect switches (with the corner
    /// shadows) as the steps last saw them: one look a frame, for the steps that ask whether one
    /// changed.
    layout: Option<u32>,
    anims: Seen,
    switches: Option<(Effects, bool)>,
    motion: Seen,
    bursts: Seen,
    dying: Seen,
    missiles: Seen,
    spells: [Seen; 2],
    sounds: Seen,
    eyes: Seen,
    vignette: Seen,
    sway: Seen,
    /// What the map grid was last drawn for, and the run and the overlays then.
    drawn: Option<MapKey>,
    map: [Seen; 2],
    light: Seen,
    school_colors: spell_glow::SchoolColors,
    glowing: spell_glow::Glowing,
    spell_glow: [Seen; 2],
    halos: altar_halo::Halos,
    altar_halo: Seen,
    sources: effects::Sources,
    effects: Seen,
    burning: flames::Burning,
    /// The glyphs of the creatures and the terrain on the free-glyph layer, of the sensed
    /// marks, and of the line of fire, as last pushed (`FreeGlyphs::renew`).
    creatures: Own,
    /// The painted highlights on shiny glyphs (`highlights.rs`).
    highlights: super::highlights::Memory,
    sensed: Own,
    path: Own,
    /// Fire on the ground by its own clock, and its burn mask (`Frame::burn` in a run).
    fire: fire_burn::Fire,
    /// The cells running spell effects and burning missiles were seen over, this frame.
    marks: Vec<Pos>,
    mask: particle_mask::Mask,
    mask_run: Seen,
    /// What the kinds table was last made from: the content, the run (its content is the
    /// run's own), the palette, and the atlas.
    kinds: [Seen; 2],
    kinds_palette: Option<Palette>,
    kinds_atlas: Option<u32>,
    /// The title scene's dab, when the table was made for it (`title_scene::kinds`).
    kinds_title: Option<f32>,
    /// The title scene, drawn on the map's layers while there is no run.
    title: title_scene::Memory,
    /// The death scene, drawn on the map's layers behind the death screen.
    death: death_scene::Memory,
    /// Its burn mask (`Frame::burn`).
    burn: death_burn::Memory,
}

#[cfg(test)]
impl MapPresentation {
    /// The bytes the title scene holds on the heap (`title_scene::Memory::held`).
    pub(crate) fn title_held(&self) -> usize {
        self.memory.title.held()
    }
}

/// Who draws on the map's layers: a run, with none the title scene, and behind the death
/// screen the death scene (the title scene under its cover).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layers {
    Run,
    Title,
    Death,
}

impl MapPresentation {
    /// Gives the map's layers to `owner`. When they change hands, what the other drew is
    /// forgotten, so each draws its own in full again: the map grid's key, the particles' cell
    /// mask, the light's last composite, and the title's sky mask. The title scene, painted
    /// anew whoever takes them, is dropped with its buffers, and the room the free glyphs and the
    /// emitters took with it (the scene's dabs and tiles are many): a run holds none of the
    /// scene (#3293).
    fn take(&mut self, owner: Layers) {
        if owner != Layers::Run {
            // A scene's light is shown as it is: no table, nothing darkening it.
            (self.light_params, self.keep) = (LightParams::default(), 1.0);
        }
        let m = &mut self.memory;
        if m.owner.replace(owner) != Some(owner) {
            m.drawn = None;
            m.title = title_scene::Memory::default();
            m.death.forget();
            m.mask = particle_mask::Mask::default();
            for own in [&mut m.creatures, &mut m.sensed, &mut m.path] {
                own.forget();
            }
            m.highlights.forget();
            self.light.invalidate();
            self.free.sky = Default::default();
            self.free.release();
            self.particles.emitters.release();
        }
    }

    /// How a frame begins: the layers that are pushed anew every frame are empty.
    pub(crate) fn begin(&mut self) {
        self.free.clear();
        self.glows.clear();
        self.particles.emitters.clear();
        self.memory.marks.clear();
    }

    /// Ends the run on screen: nothing of it stays (the map, motion, the creatures last seen).
    pub(crate) fn leave_run(&mut self) {
        self.grid.console.clear();
        self.grid.free_terrain.clear();
        self.grid.shiny.clear();
        self.grid.clip = Rect::default();
        self.motion = Motion::default();
        self.dying = Dying::default();
        self.eyes = SlowEyes::default();
        self.vignette = Vignette::default();
        self.sway = WorldSway::default();
        self.memory.death = death_scene::Memory::default();
        self.memory.burn = death_burn::Memory::default();
        self.memory.fire = fire_burn::Fire::default();
        let m = &mut self.memory;
        for own in [&mut m.creatures, &mut m.sensed, &mut m.path] {
            own.forget();
        }
        m.highlights.forget();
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
        let (grid, light) = (&mut self.grid, &mut self.light);
        let layers = (&mut self.free, &mut self.particles);
        let title = &mut self.memory.title;
        title_scene::present(content, settings, shared, grid, light, layers, title, None);
    }

    /// Shows the death scene behind the death screen (`death_scene.rs`): `game` as it ended for
    /// the scene's `settle` seconds, then the sheet taken from its last frame, drained, turned to
    /// paper, and burnt away over the title scene. Without a death scene in the content, the run
    /// as it ended.
    pub(crate) fn present_death(
        &mut self,
        game: &Tracked<Game>,
        content: &Tracked<GameContent>,
        settings: &Tracked<Settings>,
        mode: &Tracked<InputMode>,
        overlays: &Tracked<DevOverlays>,
        shared: Shared,
    ) {
        let Some((title, scene)) = (content.0.title()).and_then(|t| Some((t, t.death.as_ref()?)))
        else {
            return self.present(game, settings, mode, overlays, shared);
        };
        let (layout, effects) = (shared.layout, shared.effects);
        let since = self.memory.death.since(shared.visual);
        // Taken again when the window was resized, from the run drawn anew for it.
        if !self.memory.death.taken(layout.generation) {
            self.present(game, settings, mode, overlays, shared);
            // Nothing is laid out before the host has said how large its surface is.
            if (effects.motion && since < scene.settle) || layout.cell.min_element() == 0 {
                return;
            }
            // The run's last frame: what the map shows is copied, and the layers emptied.
            let origin = layout.origin - layout.cell.as_vec2();
            // A picture: a glyph on a curve (an altar's pulse) is held where it was.
            let (seconds, cell) = (shared.visual.seconds, self.grid.cell);
            // Lit as the host lit it: the sheet keeps its colours.
            let glyphs: Vec<_> = (self.free.glyphs().iter())
                .map(|g| g.held(seconds, cell).resolved(&self.light, self.keep))
                .collect();
            // The title's grid: the UI console's cells and one more on every side.
            let (cols, rows) = (shared.console.cols(), shared.console.rows());
            let extent = IVec2::new(cols as i32, rows as i32) + 2;
            let on = (origin, extent);
            // The fire starts where the player died (the perception's viewer).
            let died = game.world.perception().viewer();
            let spot = IVec2::new(died.x, died.y);
            let (grid, light) = (&self.grid, &self.light);
            let window = layout.window.as_vec2();
            let work = Brushwork {
                easel: Easel::new(&title.canvas, window, layout.cell.as_vec2()),
                brush: &title.brush,
            };
            let sheet = Sheet::take(scene, title.seed, grid, light, &glyphs, on, spot, work);
            self.memory.death.keep(sheet, layout.generation);
            self.begin();
        }
        self.take(Layers::Death);
        let size = UVec2::new(shared.console.cols(), shared.console.rows());
        let m = &mut self.memory;
        let moment = death_scene::cover(scene, layout, size, since, effects, &mut m.death);
        let (grid, light) = (&mut self.grid, &mut self.light);
        let layers = (&mut self.free, &mut self.particles);
        let cover = Some(&m.death.cover);
        title_scene::present(
            content,
            settings,
            shared,
            grid,
            light,
            layers,
            &mut m.title,
            cover,
        );
        let under = (m.death.sheet(), &m.death.cover);
        (m.burn).update(scene, under, m.title.wash(), effects, since);
        let layers = (&mut self.free, &mut self.particles);
        let at = (effects, layout);
        death_scene::draw(
            scene,
            content,
            settings,
            at,
            moment,
            grid,
            layers,
            &mut m.death,
        );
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
            light_mode,
            creature_shadows,
            corner_shadows,
        } = shared;
        self.take(Layers::Run);
        let m = &mut self.memory;
        // What changed since the steps last ran, of what has no reader but them.
        let layout_changed = m.layout.replace(layout.generation) != Some(layout.generation);
        let anims_changed = m.anims.changed(anims.revision());
        let switches = (*effects, corner_shadows);
        let effects_changed = m.switches.replace(switches) != Some(switches);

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
        dying::track(game, visual, effects, &mut self.dying, &mut m.dying);
        missiles::track(game, visual, effects, &mut self.missiles, &mut m.missiles);
        spells::track(game, visual, effects, &mut self.spells, &mut m.spells);
        sounds::track(game, visual, &mut self.sounds, &mut m.sounds);
        slow_eyes::track(game, visual, effects, &mut self.eyes, &mut m.eyes);
        vignette::track(game, visual, effects, &mut self.vignette, &mut m.vignette);
        sway::track(game, visual, &mut self.sway, &mut m.sway);
        m.fire.update(game, visual, effects);

        super::draw_map_layer(
            game,
            console,
            layout,
            &self.motion,
            &self.missiles,
            &self.spells,
            &self.dying,
            mode,
            visual,
            anims,
            overlays,
            (effects, corner_shadows),
            m.fire.shown(),
            // The air glows with `glow`, above the lowest quality's flat light.
            effects.glow && light_mode != LightMode::Flat,
            &mut self.grid,
            &mut m.drawn,
            (layout_changed, anims_changed, effects_changed),
            &mut m.map,
        );
        let grid = &self.grid;
        (m.fire).place(grid, game.world.content(), settings.palette, effects);

        missiles::lights(game, visual, &self.missiles, &mut self.transients);
        spells::lights(game, visual, effects, &self.spells, &mut self.spell_lights);
        let view = game.world.perception();
        // The lowest quality draws the game's light and no more of it.
        let flat = light_mode == LightMode::Flat;
        let setup = Setup {
            mode: light_mode,
            flicker: effects.flicker && !flat,
            ease: (effects.motion && !flat).then_some(visual),
            clouds: clouds::shadows(&view, effects).filter(|_| !flat),
            shadows: creature_shadows,
            // Light shafts with the glowing air, above the lowest quality.
            shafts: effects.glow && !flat,
        };
        let moment = Moment {
            transients: &self.transients,
            spells: &self.spell_lights,
            eyes: self.eyes.factor(),
        };
        lighting::update(game, grid, setup, &mut self.light, &mut m.light);
        self.light_params = self.light.params(game.world.content(), moment, setup);
        self.keep = moment.keep();
        let keep = self.keep;

        spell_glow::emit(
            game,
            grid,
            &self.motion,
            visual,
            effects,
            settings,
            keep,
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
            keep,
            (font, atlas),
            &mut self.glows,
            &mut m.halos,
            &mut m.altar_halo,
        );
        let free = &mut self.free;
        // The particles' emitters, each step placing its own (the engine draws the particles).
        let kinds = game.world.content().particles();
        let placer = Placer {
            kinds,
            palette: settings.palette,
        };
        particle_mask::look(
            game,
            grid,
            kinds.limits().margin,
            &mut m.mask,
            &mut m.mask_run,
        );
        let emitters = &mut self.particles.emitters;
        effects::emit(
            game,
            grid,
            &self.motion,
            visual,
            effects,
            &self.bursts,
            &self.missiles,
            placer,
            emitters,
            &mut m.sources,
            &mut m.effects,
        );
        rain::emit(game, effects, placer, m.mask.sight(), emitters);
        fields::emit(game, effects, placer, m.mask.sight(), emitters);
        sounds::emit(game, grid, visual, effects, settings, &self.sounds, free);
        sensed::emit(game, grid, settings, (&mut m.sensed, free));
        // The dead fading, under the living.
        let shape = game.world.content().shape_light();
        dying::emit(grid, visual, settings, shape, &self.dying, free);
        let creatures = (&mut m.creatures, &mut *free);
        glyphs::emit(
            game,
            grid,
            &self.motion,
            visual,
            effects,
            settings,
            creatures,
        );
        // Painted highlights over the grid's shiny glyphs and the creatures.
        super::highlights::emit(
            game,
            grid,
            &self.motion,
            visual.seconds,
            effects,
            settings,
            (font, atlas),
            (&mut m.highlights, &mut *free),
        );
        missiles::emit(
            game,
            grid,
            visual,
            effects,
            settings,
            &self.missiles,
            free,
            placer,
            emitters,
            &mut m.marks,
        );
        target::emit_path(game, mode, grid, settings, (&mut m.path, free));
        // The particles of the layer `over` go between what is pushed above and below here.
        free.split();
        // Burning terrain's standing flames (`flames.rs`), under the spells.
        flames::emit(
            game,
            grid,
            visual,
            effects,
            settings,
            free,
            &m.fire,
            &mut m.burning,
        );
        // The fire's flames on the ground, as dabs (`fire_dabs.rs`).
        let content = game.world.content();
        fire_dabs::emit(
            content,
            grid,
            visual,
            effects,
            settings.palette,
            &m.fire,
            free,
        );
        // Spell effects are light themselves: on top of everything on the map.
        spells::emit(
            game,
            grid,
            visual,
            effects,
            settings,
            &self.spells,
            free,
            placer,
            emitters,
            &mut m.marks,
        );
        morph_demo::emit(self.morph_demo, game, grid, visual, free);
        // Where the particles may show: what the player sees, and the cells marked above.
        let (marks, mask) = (&mut m.marks, &mut m.mask);
        let layer = &mut self.particles;
        particle_mask::update(marks, mask, layer);
        // The same cells pass the LOS mask: the effects' bloom shows over them (`sight.wgsl`).
        self.light.mark(marks);
    }

    /// How much the spell effects and slow eyes darken everything else on the map, 0 for not at
    /// all (`ConsoleParams::dim`); all of it under the title scene. Eyes getting used to the light
    /// never lift it (a dark cell never looks lit).
    pub(crate) fn dim(&self) -> f32 {
        // The title scene's light is its wash, to the last of it: it has no readability floor
        // (the death scene's paper has the run's floor in its light).
        if matches!(self.memory.owner, Some(Layers::Title | Layers::Death)) {
            return 1.0;
        }
        1.0 - self.spell_lights.keep() * self.eyes.factor().min(1.0)
    }

    /// Shape light of the scene on the map's layers (`data/shape_light.toml`, #2293): its
    /// tilt on the map, and the rest of the file (the lean, the walls' faces). A run's from its
    /// own content, the
    /// title scene's and the death scene's from the client's `content`, as their glyphs take
    /// it.
    pub(crate) fn shape_light(
        &self,
        content: &Content,
        run: Option<&Tracked<Game>>,
    ) -> (f32, ShapeLight) {
        let of = |c: &Content, pick: fn(&ShapeLight) -> f32| {
            let shape = c.shape_light();
            (pick(shape), *shape)
        };
        match (self.memory.owner, run) {
            (Some(Layers::Title), _) => of(content, |s| s.title),
            (Some(Layers::Death), _) => of(content, |s| s.death),
            // Flat light (the lowest graphics quality) is the game's light and no more: no tilt.
            (_, Some(run)) if self.light_params.mode == LightMode::Flat => {
                (0.0, *run.world.content().shape_light())
            }
            (_, Some(run)) => of(run.world.content(), |s| s.map),
            (_, None) => of(content, |s| s.map),
        }
    }

    /// The visual light for the frame (`Frame::light`), when it changed or the host asked
    /// again (`resend`).
    pub(crate) fn pack_light(&mut self, resend: bool) -> Option<frontend::Light> {
        self.light.take(resend)
    }

    /// The frame's part of the light (`Frame::light_params`).
    pub(crate) fn light_params(&self) -> LightParams {
        self.light_params.clone()
    }

    /// The burn mask for the frame (`Frame::burn`): the death scene's, or a run's fire on the
    /// ground (`fire_burn.rs`); off under the title scene.
    pub(crate) fn pack_burn(&mut self, resend: bool) -> frontend::Burn {
        let m = &mut self.memory;
        let run = m.owner == Some(Layers::Run);
        if run {
            return m.fire.pack(true, resend);
        }
        m.fire.pack(false, resend);
        m.burn.pack(m.owner == Some(Layers::Death), resend)
    }

    /// The glow layer for the frame (`Frame::glow`).
    pub(crate) fn pack_glow(&mut self, resend: bool, shared: Shared) -> frontend::Glow {
        let (glows, glyphs) = (&self.glows, &mut self.glyph_glow);
        let sent = &mut self.glow_sent;
        glow::compose(resend, glows, glyphs, shared.font, shared.atlas, sent)
    }

    /// The free-glyph layer for the frame (`Frame::glyphs`), the shaped glyphs lit at shape
    /// light's `lean` by the map's light, and the lit ones as its darkening keeps it.
    pub(crate) fn pack_glyphs(
        &mut self,
        resend: bool,
        shared: Shared,
        lean: f32,
    ) -> frontend::FreeGlyphs {
        let grid = (&self.grid, lean, self.keep);
        free_glyph::compose(resend, &self.free, grid, shared.atlas, &mut self.free_sent)
    }

    /// The particle layer for the frame (`Frame::particles`): the parameters, and what changed
    /// of the kinds table, the emitter list, and the cell mask. The kinds are those of the
    /// run's content (with no run, the client's `content`), made again when the content, the
    /// palette, or the atlas changed. `dim` is how much the spell effects darken the map.
    pub(crate) fn pack_particles(
        &mut self,
        resend: bool,
        shared: Shared,
        settings: &Tracked<Settings>,
        content: &Tracked<GameContent>,
        run: Option<&Tracked<Game>>,
        dim: f32,
    ) -> frontend::Particles {
        let (atlas, m) = (shared.atlas, &mut self.memory);
        let content_changed = m.kinds[0].changed(content.revision());
        let run_changed = run.is_some_and(|run| m.kinds[1].changed(run.made()));
        let palette = Some(settings.palette);
        let palette_changed = std::mem::replace(&mut m.kinds_palette, palette) != palette;
        let built = Some(atlas.revision());
        let atlas_changed = std::mem::replace(&mut m.kinds_atlas, built) != built;
        let stale = resend || content_changed || run_changed || palette_changed || atlas_changed;
        // Under the title scene and the death scene, the client's content: the scenes' own.
        let played = run.filter(|_| m.owner == Some(Layers::Run));
        let of = played.map_or(&*content.0, |run| run.world.content());
        let kinds = of.particles();
        let palette = settings.palette;
        // Under the title scene a kind's size is against a dab and its light is the scene's.
        let scene = matches!(m.owner, Some(Layers::Title | Layers::Death));
        let title = scene.then(|| m.title.dab());
        let title_changed = std::mem::replace(&mut m.kinds_title, title) != title;
        let stale = stale || title_changed;
        let rows = stale.then(|| {
            let paint = |c| palette.apply(c, Role::Fg);
            let mut rows = particles::kind_rows(kinds, paint, |c| atlas.glyph(c));
            if let Some(dab) = title {
                title_scene::kinds(&mut rows, dab);
            }
            rows
        });
        let grid = &self.grid;
        let cells = grid.console.cols() * grid.console.rows();
        let budget = Budget::of(kinds.limits(), settings.graphics_quality, cells);
        let params = frontend::particles::ParticleParams {
            clip_min: grid.clip.min.to_array(),
            clip_max: grid.clip.max.to_array(),
            origin: grid.origin.to_array(),
            cell_size: grid.cell.to_array(),
            level_origin: grid.level_origin.to_array(),
            mask_origin: self.particles.mask_origin.to_array(),
            atlas_columns: atlas.columns,
            supersample: atlas::SUPERSAMPLE,
            glow_gain: if shared.effects.glow {
                post::GLOW_GAIN
            } else {
                0.0
            },
            // The title scene's particles are lit by their tints, and nothing darkens them.
            dim: if title.is_some() { 0.0 } else { dim },
            chain_depth: budget.chain_depth,
        };
        let fit = particles::Fit { kinds, budget };
        let sent = &mut self.particles_sent;
        particles::compose(resend, &self.particles, params, rows, Some(fit), sent)
    }

    /// The map's layers show a run (not its death scene, nor the title scene).
    pub(crate) fn shows_run(&self) -> bool {
        self.memory.owner == Some(Layers::Run)
    }

    /// How long, in seconds from `time`, the map's layers may go without a frame if nothing
    /// happens: the title scene's (and the death scene's once its burn is over, when only the
    /// title scene under it moves) until its next frame, `rate` a second
    /// (`title_scene::frame_rate`, `title_scene::still_for`; infinite with no rate). None while
    /// they change every frame: over a run, and while the death scene burns.
    pub(crate) fn still_for(&self, time: f32, rate: Option<f32>) -> Option<f32> {
        let still = || Some(title_scene::still_for(time, rate));
        match self.memory.owner? {
            Layers::Title => still(),
            Layers::Death if self.memory.death.over() => still(),
            Layers::Death | Layers::Run => None,
        }
    }

    /// The frame's tints over the map viewport at `time` (`Frame::post`): the merged fades,
    /// then over a run the vignette and the blows' shadows (`vignette.rs`); and whether any of
    /// them fades with the time (a fade or a shadow shows: all but the steady vignette).
    pub(crate) fn pack_tints(
        &mut self,
        screen_fades: bool,
        time: f32,
    ) -> (Vec<frontend::Tint>, bool) {
        let clip = self.grid.clip;
        let mut tints = post::compose(&mut self.tints, screen_fades, clip, time);
        let mut fading = !tints.is_empty();
        if self.memory.owner == Some(Layers::Run) {
            let shaped = vignette::tints(&self.vignette, screen_fades, clip, time);
            // The vignette, then each blow's shadow that shows.
            fading |= shaped.len() > 1;
            tints.extend(shaped);
        }
        (tints, fading)
    }

    /// The frame's warp of the map viewport at `time` (`Frame::post`), over a run only: the
    /// world's sway (`sway.rs`) and the blasts' pressure rings (`spells.rs`, with
    /// `distortion` on). None when nothing moves, so the engine adds no pass.
    pub(crate) fn pack_warp(
        &self,
        run: Option<&Tracked<Game>>,
        effects: &Effects,
        time: f32,
        scale: f32,
    ) -> Option<frontend::Warp> {
        let game = run.filter(|_| self.memory.owner == Some(Layers::Run))?;
        let content = game.world.content();
        let sway = sway::sway(&self.sway, content.view_sway(), effects, time, scale);
        let rings = if effects.distortion {
            self.spells.rings(content, &self.grid, time, scale)
        } else {
            Vec::new()
        };
        if sway.is_none() && rings.is_empty() {
            return None;
        }
        let clip = self.grid.clip;
        Some(frontend::Warp {
            clip: frontend::Rect {
                min: clip.min.to_array(),
                max: clip.max.to_array(),
            },
            sway: sway.unwrap_or_default(),
            rings,
        })
    }
}
