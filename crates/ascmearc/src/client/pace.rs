//! Whether a run's frame moves (#2574): a step of [`Client::wait`](super::Client), which then
//! lets the host draw a run at the frame pace's `frames` while anything moves and at its
//! `still` while nothing does (`data/pace.toml`; docs/dev/client.md, `wait`).
//!
//! A frame moves when what it sends differs from what the host holds (the payloads sent only
//! when they changed were sent; the free glyphs, the tints, the warp, or a layer's parameters
//! but its clock differ from the last frame's), or when what the host holds moves by itself on
//! the GPU with the visual time: an animated or hazy cell, a glyph on a curve, glints with
//! motion on, particle emitters, the burn mask. So every slide, missile, fade, settle, flicker,
//! glyph animation, and particle keeps the pace up while it runs, whichever step makes it, and
//! a still dungeon is drawn at `still`. Input brings a frame at once regardless (the host's).

use crate::frontend::{
    BurnParams, CURVE_STILL, Cells, ConsoleParams, EmitterRow, Frame, FreeGlyphParams, GlowParams,
    GlowVertex, GlyphInstance, ParticleParams, Tint, Warp,
};

/// What the host holds of the frames so far, as far as it moves or may change.
#[derive(Debug, Default)]
pub(super) struct Motion {
    /// What moves of the map console's cells and of the UI console's ([`Cells::anims`]).
    map: Animated,
    ui: Animated,
    /// Some glow has glints (moving only with the glow's motion on).
    glints: bool,
    /// There are particle emitters.
    emitters: bool,
    /// The last frame's free glyphs, tints, and warp, which are sent every frame.
    glyphs: Vec<GlyphInstance>,
    tints: Vec<Tint>,
    warp: Option<Warp>,
    /// The last frame's layer parameters, with their clocks stopped.
    params: Option<Params>,
}

/// The layers' parameters with their clocks stopped: they change when the view does (a
/// camera's slide, a shake, the darkening), never with the time alone.
#[derive(Debug, PartialEq)]
struct Params {
    map: ConsoleParams,
    ui: ConsoleParams,
    glyphs: FreeGlyphParams,
    glow: GlowParams,
    particles: ParticleParams,
    burn: BurnParams,
}

impl Params {
    fn of(frame: &Frame) -> Self {
        let mut params = Params {
            map: frame.map.params,
            ui: frame.ui.params,
            glyphs: frame.glyphs.params,
            glow: frame.glow.params,
            particles: frame.particles.params,
            burn: frame.burn.params,
        };
        params.map.time = 0.0;
        params.ui.time = 0.0;
        params.glow.time = 0.0;
        params.burn.time = 0.0;
        params
    }
}

impl Motion {
    /// Takes in `frame`, and says whether anything in it moves: it changed what the host holds,
    /// or what the host holds moves with the time. The free glyphs are compared only over a
    /// `run`.
    pub(super) fn moves(&mut self, frame: &Frame, run: bool) -> bool {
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
        match &frame.glyphs.instances {
            // Over a run only: the title scene's dabs are many, and sent only when repainted.
            _ if !run => self.glyphs.clear(),
            Some(glyphs) if *glyphs != self.glyphs => {
                self.glyphs.clone_from(glyphs);
                changed = true;
            }
            _ => {}
        }
        if frame.post.tints != self.tints {
            self.tints.clone_from(&frame.post.tints);
            changed = true;
        }
        if frame.post.warp != self.warp {
            self.warp.clone_from(&frame.post.warp);
            changed = true;
        }
        let params = Params::of(frame);
        if self.params.as_ref() != Some(&params) {
            self.params = Some(params);
            changed = true;
        }
        let animated =
            self.map.moves(frame.map.params.haze_px) || self.ui.moves(frame.ui.params.haze_px);
        let curves = self.glyphs.iter().any(|g| g.curve[0] != CURVE_STILL);
        let glints = self.glints && frame.glow.params.motion > 0.0;
        changed || animated || curves || glints || self.emitters || frame.burn.params.on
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
