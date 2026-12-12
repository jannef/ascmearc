//! Whether a run's frame moves (#2574): a step of [`Client::wait`](super::Client), which then
//! lets the host draw a run at the frame pace's `frames` while anything moves and at its
//! `still` while nothing does (`data/pace.toml`; docs/dev/client.md, `wait`).
//!
//! A frame moves when it sends what the host does not hold (a payload sent only when it
//! changed was sent; a layer's parameters but its clock differ from the last frame's), when its
//! tints fade or it has a warp (both move with the time while they are there), or when what the
//! host holds moves by itself on the GPU with the visual time: an animated or hazy cell, a
//! glyph on a curve or with a look, glints with motion on, particle emitters, the burn mask, an
//! exposure that eases after a flash (the host says, `InputEvent::ExposureEasing`). Only when
//! none of that holds are the free glyphs compared with the last still frame's (a producer that
//! pushes its glyphs anew sends them though they are the same): so a frame that moves anyway
//! compares and copies no list. So every
//! slide, missile, fade, settle, flicker, glyph animation, and particle keeps the pace up while
//! it runs, whichever step makes it, and a still dungeon is drawn at `still`. Input brings a
//! frame at once regardless (the host's).

use crate::frontend::{
    CURVE_STILL, Cells, ConsoleParams, EmitterRow, Frame, FreeGlyphParams, GLYPH_LOOKS, GlowParams,
    GlowVertex, GlyphInstance, LightParams, ParticleParams,
};

/// What the host holds of the frames so far, as far as it moves by itself.
#[derive(Debug, Default)]
pub(super) struct Motion {
    /// What moves of the map console's cells and of the UI console's ([`Cells::anims`]).
    map: Animated,
    ui: Animated,
    /// Some glow has glints (moving only with the glow's motion on).
    glints: bool,
    /// There are particle emitters.
    emitters: bool,
    /// Some free glyph is on a curve or has a look.
    curves: bool,
    /// The free glyphs of the last frame that was still but for them.
    glyphs: StillGlyphs,
    /// The last frame's part of the light (`Frame::light_params`): no clock in it.
    light: LightParams,
    /// The last frame's layer parameters, with their clocks stopped.
    params: Option<Params>,
    /// The host's GPU eases the exposure (eye adaptation; `InputEvent::ExposureEasing`): after
    /// a flash it comes back to 1 over a second or so, which no frame shows (#2617).
    pub(super) exposure: bool,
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
    /// its tints are `fading`, it has a warp, or what the host holds moves with the time. The
    /// free glyphs are compared only over a `run`: the title scene's dabs are many, and sent
    /// only when repainted.
    pub(super) fn moves(&mut self, frame: &Frame, fading: bool, run: bool) -> bool {
        let mut changed = frame.atlas.is_some() || frame.anims.is_some();
        if let Some(cells) = &frame.map.cells {
            self.map = Animated::of(cells);
            changed = true;
        }
        if let Some(cells) = &frame.ui.cells {
            self.ui = Animated::of(cells);
            changed = true;
        }
        changed |= frame.light.is_some() || frame.burn.field.is_some();
        // The light's own motion (a flicker, the clouds, light easing in) is made on the GPU:
        // nothing of it crosses, so the frame says it moves.
        let lit = frame.light_params.moves(frame.map.params.time);
        if self.light != frame.light_params {
            self.light.clone_from(&frame.light_params);
            changed = true;
        }
        if let Some(vertices) = &frame.glow.vertices {
            self.glints = vertices.iter().any(glints);
            changed = true;
        }
        changed |= frame.glow.atlas.is_some() || frame.glyphs.sky.is_some();
        let p = &frame.particles;
        if let Some(emitters) = &p.emitters {
            self.emitters = !<[EmitterRow]>::is_empty(emitters);
            changed = true;
        }
        changed |= p.kinds.is_some() || p.mask.is_some();
        let glyphs = frame.glyphs.instances.as_ref();
        if let Some(glyphs) = glyphs {
            self.curves = glyphs.iter().any(on_curve);
        }
        let params = Some(Params::of(frame));
        if self.params != params {
            self.params = params;
            changed = true;
        }
        let animated =
            self.map.moves(frame.map.params.haze_px) || self.ui.moves(frame.ui.params.haze_px);
        let glints = self.glints && frame.glow.params.motion > 0.0;
        let post = fading || frame.post.warp.is_some();
        let gpu = self.curves || glints || self.emitters || frame.burn.params.on || self.exposure;
        let gpu = gpu || lit;
        let runs = animated || gpu;
        if changed || post || runs || !run {
            self.glyphs.forget();
            return true;
        }
        // Nothing else moves: whether the free glyphs differ from the last still frame's. A
        // run's producers push them anew every frame, so being sent says nothing; this is read
        // only on a frame that would otherwise be still (at most `still` a second), never
        // while anything else moves.
        glyphs.is_some_and(|glyphs| self.glyphs.differ(glyphs))
    }
}

/// The free glyphs of the last still frame, when they are known.
#[derive(Debug, Default)]
struct StillGlyphs {
    glyphs: Vec<GlyphInstance>,
    known: bool,
}

impl StillGlyphs {
    /// A frame that moved: the next still frame takes its glyphs as new.
    fn forget(&mut self) {
        self.known = false;
    }

    /// Whether `glyphs` differ from the last still frame's (any, if those are not known); they
    /// are kept for the next.
    fn differ(&mut self, glyphs: &[GlyphInstance]) -> bool {
        if self.known && self.glyphs == glyphs {
            return false;
        }
        self.glyphs.clear();
        self.glyphs.extend_from_slice(glyphs);
        self.known = true;
        true
    }
}

/// What of a console's cells moves with the time: a cell with an animation table entry (a
/// wave, a flow, a shimmer, a cycle, glints), and one with heat haze.
#[derive(Clone, Copy, Debug, Default)]
struct Animated {
    entries: bool,
    haze: bool,
}

impl Animated {
    fn of(cells: &Cells) -> Self {
        let (anims, _) = cells.anims.as_chunks::<4>();
        Animated {
            entries: anims.iter().any(|a| a[0] != 0),
            haze: anims.iter().any(|a| a[3] != 0),
        }
    }

    /// Whether they move, the haze only when the console draws it (`haze_px` above 0).
    fn moves(self, haze_px: f32) -> bool {
        self.entries || (self.haze && haze_px > 0.0)
    }
}

/// Whether a glow's quad has glints (not an own halo).
fn glints(v: &GlowVertex) -> bool {
    v.cell[3] == 0.0
}

/// Whether the host moves a free glyph with the time: on a curve, or by its look (#2587).
fn on_curve(g: &GlyphInstance) -> bool {
    g.curve[0] != CURVE_STILL || g.glyph[1] & GLYPH_LOOKS != 0
}
