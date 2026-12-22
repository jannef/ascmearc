//! Whether a run's frame moves: a step of [`Client::wait`](super::Client), which then
//! lets the host draw a run at the frame pace's `frames` while anything moves and at its
//! `still` while nothing does (`data/looks/pace.toml`; docs/dev/client.md, `wait`).
//!
//! A frame moves when it sends what the host does not hold (a payload sent only when it
//! changed was sent; a layer's parameters but its clock differ from the last frame's), when its
//! tints fade or it has a warp (both move with the time while they are there), or when what the
//! host holds moves by itself on the GPU with the visual time: an animated or hot cell, a
//! glyph on a curve or with a look, glints with motion on, particle emitters, the burn mask. With
//! bloom it moves for [`EXPOSURE_SETTLES`] more: the exposure may still ease back from a flash,
//! which no frame shows. So every slide, missile, fade, settle, flicker, glyph animation, and
//! particle keeps the pace up while it runs, whichever step makes it, and a still dungeon is
//! drawn at `still`: a producer of free glyphs that can stand still keeps its own
//! (`free_glyph::Own`), or they are sent every frame.
//! Input brings a frame at once regardless (the host's).

use crate::frontend::{
    CURVE_STILL, Cells, ConsoleParams, EXPOSURE_SETTLES, EmitterRow, Frame, FreeGlyphParams,
    GLYPH_LOOKS, GlowInstance, GlowParams, GlyphInstance, LightParams, ParticleParams,
};

/// What the host holds of the frames so far, as far as it moves by itself.
#[derive(Debug, Default)]
pub(super) struct Motion {
    /// Some cell of the map console and of the UI console has an animation table entry (a
    /// wave, a flow, a shimmer, a cycle, glints; [`Cells::anims`]).
    map: bool,
    ui: bool,
    /// Some cell is hot ([`Solid::heat`](crate::frontend::Solid::heat)): its haze moves while
    /// the map console draws it.
    heat: bool,
    /// Some glow has glints (moving only with the glow's motion on).
    glints: bool,
    /// There are particle emitters.
    emitters: bool,
    /// Some free glyph is on a curve or has a look.
    curves: bool,
    /// The last frame's part of the light (`Frame::light_params`): no clock in it.
    light: LightParams,
    /// The last frame's layer parameters, with their clocks stopped.
    params: Option<Params>,
    /// The visual time of the last frame that moved by itself.
    moved: f32,
}

/// The layers' parameters with their clocks stopped: plain numbers that change when the view
/// does (a camera's slide, a shake, the darkening), never with the time alone. The burn's are
/// left out: the burn moves whenever it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Params {
    map: ConsoleParams,
    ui: ConsoleParams,
    glyphs: FreeGlyphParams,
    glow: GlowParams,
    particles: ParticleParams,
}

impl Params {
    fn of(frame: &Frame) -> Self {
        let mut params = Params {
            map: frame.map.params,
            ui: frame.ui.params,
            glyphs: frame.glyphs.params,
            glow: frame.glow.params,
            particles: frame.particles.params,
        };
        params.map.time = 0.0;
        params.ui.time = 0.0;
        params.glow.time = 0.0;
        params
    }
}

impl Motion {
    /// Takes in `frame`, and says whether anything in it moves: it changed what the host holds,
    /// its tints are `fading`, it has a warp, or what the host holds moves with the time.
    pub(super) fn moves(&mut self, frame: &Frame, fading: bool) -> bool {
        let time = frame.map.params.time;
        let mut changed = frame.atlas.is_some() || frame.anims.is_some();
        if let Some(cells) = &frame.map.cells {
            self.map = animated(cells);
            changed = true;
        }
        if let Some(cells) = &frame.ui.cells {
            self.ui = animated(cells);
            changed = true;
        }
        if let Some(solid) = &frame.solid {
            self.heat = !solid.heat.is_empty();
            changed = true;
        }
        changed |= frame.light.is_some() || frame.burn.field.is_some();
        // The light's own motion (a flicker, the clouds, light easing in) is made on the GPU:
        // nothing of it crosses, so the frame says it moves.
        let lit = frame.light_params.moves(time);
        if self.light != frame.light_params {
            self.light.clone_from(&frame.light_params);
            changed = true;
        }
        if let Some(glows) = &frame.glow.instances {
            self.glints = glows.iter().any(glints);
            changed = true;
        }
        changed |= frame.glow.atlas.is_some() || frame.glyphs.sky.is_some();
        let p = &frame.particles;
        if let Some(emitters) = &p.emitters {
            self.emitters = !<[EmitterRow]>::is_empty(emitters);
            changed = true;
        }
        changed |= p.kinds.is_some() || p.mask.is_some();
        if let Some(glyphs) = &frame.glyphs.instances {
            self.curves = glyphs.iter().any(on_curve);
            changed = true;
        }
        let params = Some(Params::of(frame));
        if self.params != params {
            self.params = params;
            changed = true;
        }
        let animated = self.map || self.ui || (self.heat && frame.map.params.haze_px > 0.0);
        let glints = self.glints && frame.glow.params.motion > 0.0;
        let post = fading || frame.post.warp.is_some();
        let gpu = self.curves || glints || self.emitters || frame.burn.params.on;
        if changed || post || animated || gpu || lit {
            self.moved = time;
            return true;
        }
        frame.post.bloom && time - self.moved < EXPOSURE_SETTLES
    }
}

/// Whether some cell has an animation table entry.
fn animated(cells: &Cells) -> bool {
    cells.anims.as_chunks::<4>().0.iter().any(|a| a[0] != 0)
}

/// Whether a glow has glints (not an own halo).
fn glints(g: &GlowInstance) -> bool {
    g.cell[3] == 0.0
}

/// Whether the host moves a free glyph with the time: on a curve, or by its look.
fn on_curve(g: &GlyphInstance) -> bool {
    g.curve[0] != CURVE_STILL || g.glyph[1] & GLYPH_LOOKS != 0
}
