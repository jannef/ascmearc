//! The free-glyph layer (layer 2): glyph quads at arbitrary sub-pixel positions with
//! color, alpha, and scale, for anything that moves between cells or grows beyond its cell.
//!
//! Producers push [`FreeGlyph`]s into [`FreeGlyphs`] each frame (it is emptied as the frame
//! begins, `MapPresentation::begin`), or keep the ones they pushed the frame before
//! ([`FreeGlyphs::keep`]). [`compose`] turns them into the frame's glyphs (`Frame::glyphs`: an
//! instance a glyph, as the shader takes it, which makes the glyph's quad), which the host draws
//! above the map grid and below the UI console. Glyphs are drawn in push order.
//!
//! A glyph may **morph** into another ([`FreeGlyph::morph`], [`Morph`]): the host draws
//! a shape between the two from the atlas's distance field (`render/sdf.rs`,
//! `free_glyph.wgsl`), so one glyph's strokes flow into the other's.
//!
//! A glyph may be **lit by its shape** ([`FreeGlyph::shape_tilt`], [`FreeGlyph::shaped`];
//! #2293, docs/dev/rendering.md "Shape light"): the host tilts its light as the console tilts a
//! map glyph's, reading the way the light falls across it from the map's light at its centre
//! (`free_glyph.wgsl`), so a creature on the move is lit as it is standing in its cell. The
//! instance carries the tilt alone, so it stays the same while the light under it changes.
//!
//! A glyph may be **lit by the map's light** ([`FreeGlyph::light`], [`GlyphLight`]; #2544): it
//! carries its unlit colours and the point whose light it takes, and the host lights it there
//! as the console lights a map glyph (`free_glyph.wgsl`), so its instance stays the same while
//! the light flickers. [`FreeGlyph::resolved`] is the same on the CPU, for a picture of the map
//! (the death scene's sheet).
//!
//! A glyph may have a **look** ([`FreeGlyph::look`], [`Look`]; #2587): what the host changes of
//! it with the frame's visual time besides its curve (the unaware mark's breath, its bands'
//! sway, a `shimmer`, a `cycle`), evaluated in `free_glyph.wgsl`, so a glyph that only animates
//! is the same frame after frame. The look's colours are unlit, as the glyph's are: the host
//! applies the look and then lights what it made. A producer whose glyphs only animate keeps
//! them ([`FreeGlyphs::renew`]), and they do not cross again.

use super::anim::{self, Curve, MAX_CYCLE_FRAMES};
use super::atlas::{self, GlyphAtlas};
use super::grid::MapGrid;
use super::lighting::VisualLight;
use super::post::{GLOW_GAIN, emissive, in_range};
use crate::frontend::{
    self, CURVE_PULSE, CURVE_STILL, CURVE_WAVE, GLYPH_BREATH, GLYPH_CRISP, GLYPH_CYCLE, GLYPH_GLOW,
    GLYPH_LIGHT, GLYPH_LIT, GLYPH_MORPH, GLYPH_SHAPED, GLYPH_SHIMMER, GLYPH_SKY, GLYPH_SWAY,
    GlyphInstance, GlyphLook,
};
use crate::render::Rect;
use crate::render::color::LinearRgba;
use glam::{UVec2, Vec2, Vec3};

/// One glyph on the free-glyph layer. [`FreeGlyph::upright`] makes the plain one; a caller
/// writes only the fields that differ (`FreeGlyph { scale, ..FreeGlyph::upright(pos, ch, color) }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeGlyph {
    /// Framebuffer position (physical pixels) of the top-left corner of the glyph's cell at
    /// scale 1.
    pub pos: Vec2,
    pub ch: char,
    /// Linear color; alpha fades the glyph.
    pub color: LinearRgba,
    /// Scale about the cell center.
    pub scale: f32,
    /// Rotation about the cell center, in radians, clockwise on screen (y down): a missile's
    /// glyph turned along its flight.
    pub turn: f32,
    /// Its colour bands ([`Bands::NONE`]: one colour, its own).
    pub bands: Bands,
    /// Drawn only over the cells [`FreeGlyphs::sky`] has open, pixel by pixel.
    pub under_sky: bool,
    /// The glyph it is on its way to becoming, if any.
    pub morph: Option<Morph>,
    /// Its shape light's tilt, its scene's (`data/shape_light.toml`): above 0, lit by its
    /// shape, the host reading the sides from the map's light at its centre; 0, not.
    pub shape_tilt: f32,
    /// How shiny the thing is, 0 (none) to 1, and how many facets of it catch the light, when
    /// it is shaped and lit: the painted highlights the host finds on it (docs/dev/rendering.md
    /// "Painted highlights").
    pub shine: (f32, u8),
    /// How it moves or grows in place, if it does (a creature's `wave`, an altar's `pulse`):
    /// the shader animates it from the frame's visual time, so the glyph stays the same from
    /// frame to frame while it only animates. On a curve the glyph is cell-sized at `pos`:
    /// `scale` is not read.
    pub curve: Option<Curve>,
    /// How the map's light lights it and its bands.
    pub light: GlyphLight,
    /// After the light, its colour and bands kept within display range (bright light alone
    /// never blooms) and made to glow (bloom) by this amount (`post::emissive`; 0 glows not);
    /// `None` for neither.
    pub glow: Option<f32>,
    /// What the host changes of its colours, its bands, or its glyph with the frame's visual
    /// time, if anything: so it too stays the same from frame to frame while it only animates.
    pub look: Option<Look>,
}

/// How the map's light lights a free glyph ([`FreeGlyph::light`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlyphLight {
    /// Drawn in its own colours.
    None,
    /// Lit as the console lights a map glyph, by the visual light at the centre of the
    /// cell-sized glyph at `at` (level cells, fractional: where it is, sliding or not); where
    /// that point is not lit (a creature sliding in from the dark), at the centre of `home`,
    /// the cell it belongs to; with neither, darkened as the view is. `floor` is its
    /// readability floor, darkened with the view while a spell effect darkens it.
    Lit { at: Vec2, home: Vec2, floor: f32 },
    /// Light itself (a burning missile): darkened as the view is, whatever the light.
    Light,
}

/// Seconds for one breath of the unaware mark ([`Look::breath`]); `free_glyph.wgsl`'s
/// `BREATH_PERIOD`.
pub const BREATH_PERIOD: f32 = 6.0;

/// The most a composite's band borders sway either way, in band heights, and the seconds for
/// one sway down and back ([`Look::sway`]); `free_glyph.wgsl`'s `SWAY_AMOUNT` and
/// `SWAY_PERIOD`.
pub const SWAY_AMOUNT: f32 = 0.3;
pub const SWAY_PERIOD: f32 = 7.0;

/// What the host changes of a glyph with the frame's visual time besides its curve (#2587), on
/// its own phase: its colours by the unaware mark's breath and by a `shimmer`, its glyph by a
/// `cycle`, its bands' borders by their sway. The colours here are as the glyph's own: unlit,
/// so the host lights what the look makes of them as it lights the glyph ([`GlyphLight`],
/// [`FreeGlyph::glow`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// In cycles, for all of them.
    pub phase: f32,
    /// The breath's far end (`anim::breathe` over [`BREATH_PERIOD`] goes there and back): the
    /// glyph's colour, then its bands'. The glyph's own ([`FreeGlyph::color`], its
    /// [`Bands::more`]) are its near end. Between the two the colour moves in linear light.
    pub breath: Option<[LinearRgba; 4]>,
    /// Its bands' borders sway up and down on top of their drift, [`SWAY_AMOUNT`] band heights
    /// over [`SWAY_PERIOD`] seconds.
    pub sway: bool,
    /// A `shimmer` or a `cycle`.
    pub change: Option<Change>,
}

/// A `shimmer` or a `cycle` of a glyph's [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// The glyph's colours move toward `tint` and back, `speed` times a second
    /// (`anim::shimmer_mix`).
    Shimmer { speed: f32, tint: LinearRgba },
    /// The glyph is the frame of the first `count` of `frames` that `anim::cycle_frame` picks at
    /// `fps` frames a second.
    Cycle {
        fps: f32,
        frames: [char; MAX_CYCLE_FRAMES],
        count: u8,
    },
}

impl Look {
    /// The glyph `g` as the host draws it at `time`, with no look: what a picture holds still.
    /// In the order `free_glyph.wgsl` takes them: the breath, the shimmer, the cycle, the sway.
    fn hold(self, mut g: FreeGlyph, time: f32) -> FreeGlyph {
        let toward = |g: &mut FreeGlyph, to: &[LinearRgba; 4], t: f32| {
            let rgb = |c: LinearRgba, to: LinearRgba| {
                LinearRgba::new(
                    c.red + (to.red - c.red) * t,
                    c.green + (to.green - c.green) * t,
                    c.blue + (to.blue - c.blue) * t,
                    c.alpha,
                )
            };
            g.color = rgb(g.color, to[0]);
            for (band, &to) in g.bands.more.iter_mut().zip(&to[1..]) {
                *band = rgb(*band, to);
            }
        };
        if let Some(far) = &self.breath {
            toward(&mut g, far, anim::breathe(time, BREATH_PERIOD, self.phase));
        }
        match self.change {
            Some(Change::Shimmer { speed, tint }) => {
                let t = anim::shimmer_mix(time, speed, self.phase);
                toward(&mut g, &[tint; 4], t);
            }
            Some(Change::Cycle { fps, frames, count }) => {
                let n = usize::from(count.max(1));
                g.ch = frames[anim::cycle_frame(time, fps, self.phase, n)];
            }
            None => {}
        }
        if self.sway {
            let turn = time / SWAY_PERIOD + self.phase;
            g.bands.drift += SWAY_AMOUNT * (turn * std::f32::consts::TAU).sin();
        }
        g.look = None;
        g
    }
}

impl FreeGlyph {
    /// `ch` coloured `color` with its cell's top-left corner at `pos`: unscaled, unturned, in
    /// one colour, drawn everywhere, morphing into nothing.
    pub fn upright(pos: Vec2, ch: char, color: LinearRgba) -> Self {
        Self {
            pos,
            ch,
            color,
            scale: 1.0,
            turn: 0.0,
            bands: Bands::NONE,
            under_sky: false,
            morph: None,
            shape_tilt: 0.0,
            shine: (0.0, 1),
            curve: None,
            light: GlyphLight::None,
            glow: None,
            look: None,
        }
    }

    /// The glyph lit by the map's light where it is, `at`, or at its `home` ([`GlyphLight::Lit`]).
    pub fn lit(self, at: Vec2, home: Vec2, floor: f32) -> Self {
        Self {
            light: GlyphLight::Lit { at, home, floor },
            ..self
        }
    }

    /// The glyph as it is under `light` on the CPU, as the host draws it ([`GlyphLight`],
    /// [`FreeGlyph::glow`]; `free_glyph.wgsl::lit_colours`): its colours lit, with no light
    /// left to apply. For a picture of the map that keeps it (the death scene's sheet): a glyph
    /// with a look is held first ([`FreeGlyph::held`]), so the light lights what its look made.
    pub fn resolved(self, light: &VisualLight, keep: f32) -> Self {
        let lit = |c: LinearRgba| {
            let c = match self.light {
                GlyphLight::None => c,
                GlyphLight::Light => darkened(c, keep),
                GlyphLight::Lit { at, home, floor } => {
                    let center = Vec2::splat(0.5);
                    match light
                        .sample(at + center)
                        .or_else(|| light.sample(home + center))
                    {
                        Some(cell) => {
                            let rgb = Vec3::new(c.red, c.green, c.blue);
                            let rgb = ascmearc_shade::shade(rgb, cell, floor * keep);
                            LinearRgba::new(rgb.x, rgb.y, rgb.z, c.alpha)
                        }
                        None => darkened(c, keep),
                    }
                }
            };
            self.glow.map_or(c, |glow| emissive(in_range(c), glow))
        };
        Self {
            color: lit(self.color),
            bands: Bands {
                more: self.bands.more.map(lit),
                ..self.bands
            },
            light: GlyphLight::None,
            glow: None,
            ..self
        }
    }

    /// The glyph lit by its shape at its scene's tilt `tilt` (the host reads the way the light
    /// falls across it at its centre); as it is when the tilt is 0.
    pub fn shaped(self, tilt: f32) -> Self {
        Self {
            shape_tilt: tilt.max(0.0),
            ..self
        }
    }

    /// The glyph as shiny as `shine` ([`FreeGlyph::shine`]).
    pub fn shiny(self, shine: (f32, u8)) -> Self {
        Self { shine, ..self }
    }

    /// The glyph as its curve and its look have it at `time` (cells of `cell` pixels), on no
    /// curve and with no look: moved, scaled, coloured, and drawn as the shader would draw it
    /// then, before its light ([`FreeGlyph::resolved`] lights it). For a picture that holds the
    /// glyph still.
    pub fn held(self, time: f32, cell: Vec2) -> Self {
        let g = self.look.map_or(self, |look| look.hold(self, time));
        let Some(curve) = g.curve else {
            return g;
        };
        let (offset, scale) = curve.at(time);
        Self {
            pos: g.pos + offset * cell.x,
            scale,
            curve: None,
            ..g
        }
    }

    /// Whether the glyph sits exactly on the pixel grid, unscaled and upright, so it can be drawn
    /// 1:1. A glyph on a curve is at its rest (the shader draws it smooth when the curve moves
    /// or scales it).
    pub fn is_crisp(&self) -> bool {
        (self.scale == 1.0 || self.curve.is_some())
            && self.turn == 0.0
            && self.pos == self.pos.round()
    }
}

/// `color` with its red, green, and blue scaled by `keep` (a spell effect's darkening), alpha
/// kept.
fn darkened(color: LinearRgba, keep: f32) -> LinearRgba {
    LinearRgba::new(
        color.red * keep,
        color.green * keep,
        color.blue * keep,
        color.alpha,
    )
}

/// A glyph drawn in horizontal colour bands, top first (a composite animated thing): the glyph's
/// own colour is the first band, `more` the next `count - 1`. The bands lie over the rows a capital
/// letter covers; `drift` (in band heights) moves the borders between them up or down, never past
/// the glyph's top or bottom band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    pub more: [LinearRgba; 3],
    /// How many bands, the first included: fewer than 2 draws the glyph in one colour.
    pub count: u8,
    pub drift: f32,
}

impl Bands {
    /// One colour: the glyph's.
    pub const NONE: Bands = Bands {
        more: [LinearRgba::NONE; 3],
        count: 0,
        drift: 0.0,
    };
}

/// A glyph on its way to being another: the shape between [`FreeGlyph::ch`] and `into`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morph {
    /// The glyph it becomes.
    pub into: char,
    /// How far it is: 0 draws the glyph itself, exactly as with no morph, 1 draws
    /// `into` as exactly; outside that it is clamped. The colour does not morph: the caller
    /// blends [`FreeGlyph::color`] as it likes.
    pub t: f32,
}

/// The cells under the open sky, for glyphs drawn only there ([`FreeGlyph::under_sky`]):
/// the title scene's clouds, cut off pixel by pixel where they drift behind the land
/// (`render/title/`, a mask of a cell a pixel).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyMask {
    /// Framebuffer position (physical pixels) of the top-left corner of cell (0, 0).
    pub origin: Vec2,
    /// Cell size in physical pixels.
    pub cell: Vec2,
    /// Columns and rows of `open`.
    pub size: UVec2,
    /// Row-major: whether the cell is under the open sky. Everything outside is not.
    pub open: Vec<bool>,
}

/// The glyphs to draw this frame, in order, and where they may appear.
#[derive(Debug, Default)]
pub struct FreeGlyphs {
    glyphs: Vec<FreeGlyph>,
    /// Whether a glyph was pushed this frame, not kept: the frame's glyphs may differ from the
    /// last frame's.
    fresh: bool,
    /// The last frame's glyphs (the two lists are swapped as a frame begins): a frame of kept
    /// glyphs only must be the same (checked in debug builds, [`compose`]).
    #[cfg(debug_assertions)]
    last: Vec<FreeGlyph>,
    /// How many glyphs are of the first part ([`FreeGlyphs::split`]); `None`: all of them.
    first: Option<usize>,
    /// Framebuffer rectangle outside of which nothing is drawn.
    pub clip: Rect,
    /// Where glyphs drawn only under the sky may appear (the title scene's).
    pub sky: SkyMask,
}

impl FreeGlyphs {
    /// Empties the layer for a new frame's glyphs; the clip and the sky stay.
    pub fn clear(&mut self) {
        #[cfg(debug_assertions)]
        std::mem::swap(&mut self.glyphs, &mut self.last);
        self.glyphs.clear();
        self.first = None;
        self.fresh = false;
    }

    /// Ends the first part: the glyphs pushed so far are drawn under the particles of the
    /// layer `over`, the ones pushed from here on over them (the standing flames and the spell
    /// effects' own glyphs; docs/design/particles.md, 9.1).
    pub fn split(&mut self) {
        self.first = Some(self.glyphs.len());
    }

    /// Lets go of the room the glyphs took beyond the ones pushed (a scene's thousands of dabs,
    /// when the layer changes hands): the next frames grow it as far as theirs need. Debug
    /// builds' copy of the last frame's keeps its room.
    pub fn release(&mut self) {
        self.glyphs.shrink_to_fit();
    }

    pub fn push(&mut self, glyph: FreeGlyph) {
        self.glyphs.push(glyph);
        self.fresh = true;
    }

    /// Pushes `glyphs`, the ones the caller pushed the frame before (a scene not painted again
    /// since): if every producer keeps its glyphs, none is pushed anew, and the frame's glyphs
    /// are the last frame's, which do not cross again ([`compose`]; #2536). Debug builds check
    /// that they are.
    pub fn keep(&mut self, glyphs: &[FreeGlyph]) {
        self.glyphs.extend_from_slice(glyphs);
    }

    /// How many glyphs the layer has room for.
    #[cfg(test)]
    pub fn room(&self) -> usize {
        self.glyphs.capacity()
    }

    /// The glyphs pushed this frame, in order.
    pub fn glyphs(&self) -> &[FreeGlyph] {
        &self.glyphs
    }

    /// Pushes the glyphs `own` made this frame, or, when they are the ones it pushed the frame
    /// before, keeps those ([`FreeGlyphs::keep`]): a producer whose glyphs only animate on the
    /// host (their curves and looks) sends nothing again (#2587). `own` is ready for the next
    /// frame's.
    pub fn renew(&mut self, own: &mut Own) {
        if own.made == own.last {
            self.keep(&own.last);
        } else {
            own.made.iter().for_each(|&g| self.push(g));
            std::mem::swap(&mut own.made, &mut own.last);
        }
        own.made.clear();
    }
}

/// A producer's own glyphs (#2587): the ones it pushed the frame before, and this frame's as it
/// makes them, which [`FreeGlyphs::renew`] pushes, or keeps the others when they are the same.
#[derive(Debug, Default)]
pub struct Own {
    last: Vec<FreeGlyph>,
    made: Vec<FreeGlyph>,
}

impl Own {
    /// Makes `glyph`, one of this frame's.
    pub fn push(&mut self, glyph: FreeGlyph) {
        self.made.push(glyph);
    }

    /// Forgets the glyphs it pushed: the layer was another's meanwhile, so the next are pushed
    /// anew.
    pub fn forget(&mut self) {
        self.last.clear();
    }
}

/// What [`compose`] last put in a frame, so the next carries only what differs.
#[derive(Debug, Default)]
pub(crate) struct Sent {
    /// How many glyphs were last sent, and the atlas they were packed for (its revision: the
    /// instances name its slots and their quads are as large as its cell).
    glyphs: Option<(usize, u32)>,
    /// The last sky mask's size and cells.
    sky: (UVec2, Vec<bool>),
}

/// Packs the layer for the frame (`Frame::glyphs`): the shader parameters, the glyphs unless
/// every one was kept in its place ([`FreeGlyphs::keep`]), the sky mask when it changed, or all
/// of it when the host asked again (`resend`). Glyphs pushed anew cross whether or not they
/// differ, and the host writes them whole: nothing compares them (#2536). The glyphs cross
/// again when the atlas was rebuilt too, whatever its cell size: they name its slots (#2237).
/// `grid` is where the map's light lies (its console's cells, the light's
/// margin about them, and the air on them), `lean` shape light's lean, for the shaped glyphs, and `keep` the share
/// of light the darkened view keeps ([`VisualLight::keep`]), for the lit ones. A step of
/// `Client::frame`, after the map's presentation has pushed its glyphs.
pub(crate) fn compose(
    resend: bool,
    free: &FreeGlyphs,
    (grid, lean, keep): (&MapGrid, f32, f32),
    atlas: &GlyphAtlas,
    sent: &mut Sent,
) -> frontend::FreeGlyphs {
    let params = frontend::FreeGlyphParams {
        clip_min: free.clip.min.to_array(),
        clip_max: free.clip.max.to_array(),
        cell_size: atlas.cell.as_vec2().to_array(),
        atlas_columns: atlas.columns,
        supersample: atlas::SUPERSAMPLE,
        ink: atlas.cap.to_array(),
        sky_origin: free.sky.origin.to_array(),
        sky_cell: free.sky.cell.max(Vec2::ONE).to_array(),
        sdf_cell: atlas.sdf_cell.as_vec2().to_array(),
        sdf_scale: atlas.sdf_scale,
        grid_origin: grid.origin.to_array(),
        grid_cell: grid.cell.max(Vec2::ONE).to_array(),
        shape_lean: lean,
        keep,
        air_dim: grid.air.map_or(0.0, |([dim, _], _)| dim),
        air_glow: grid.air.map_or(0.0, |([_, glow], _)| glow),
        air_color: grid.air.map_or([0.0; 3], |(_, color)| color),
    };
    let sky = (resend || sent.sky.0 != free.sky.size || sent.sky.1 != free.sky.open).then(|| {
        sent.sky.0 = free.sky.size;
        // A copy as large as the mask, not the last one's room: the title's is a cell a pixel.
        sent.sky.1 = free.sky.open.clone();
        let size = [free.sky.size.x.max(1), free.sky.size.y.max(1)];
        let mut pixels: Vec<u8> = (free.sky.open.iter())
            .map(|&open| if open { 255 } else { 0 })
            .collect();
        pixels.resize((size[0] * size[1]) as usize, 0);
        frontend::Bitmap { size, pixels }
    });
    let now = Some((free.glyphs.len(), atlas.revision()));
    let kept = !free.fresh && sent.glyphs == now;
    #[cfg(debug_assertions)]
    assert!(
        !kept || free.glyphs == free.last,
        "kept glyphs that were not there the frame before"
    );
    let slot = |c| atlas.glyph(c);
    let instances = (resend || !kept).then(|| {
        sent.glyphs = now;
        let origin = grid.level_origin.as_vec2();
        glyph_instances(&free.glyphs, (atlas.cell.as_vec2(), origin), slot)
    });
    let looks = instances.as_ref().map(|_| glyph_looks(&free.glyphs, slot));
    frontend::FreeGlyphs {
        params,
        instances,
        looks,
        split: free.first.unwrap_or(free.glyphs.len()) as u32,
        sky,
    }
}

/// One instance per glyph: its unturned rectangle (`cell` scaled about the cell's centre), its
/// turn, and what it draws; a lit one's points in the map console's cells, the level's
/// `origin` its cell (0, 0); a glyph with a look names its row of [`glyph_looks`]. The shader
/// makes the quad's corners from them (`frontend::GlyphInstance`).
fn glyph_instances(
    glyphs: &[FreeGlyph],
    (cell, origin): (Vec2, Vec2),
    slot: impl Fn(char) -> u16,
) -> Vec<GlyphInstance> {
    let mut looks = 0;
    glyphs
        .iter()
        .map(|g| {
            let b = &g.bands;
            // On a curve the shader moves and scales the cell itself.
            let scale = if g.curve.is_some() { 1.0 } else { g.scale };
            let size = cell * scale;
            let min = g.pos + (cell - size) * 0.5;
            let max = min + size;
            // `from_angle(0)` is exactly upright; most glyphs are, so skip its sine and cosine.
            let turn = if g.turn == 0.0 {
                Vec2::X
            } else {
                Vec2::from_angle(g.turn)
            };
            // A morph at an end is the glyph at that end, drawn as any other.
            let (ch, morph) = match g.morph {
                Some(m) if m.t >= 1.0 => (m.into, None),
                Some(m) if m.t > 0.0 => (g.ch, Some(m)),
                _ => (g.ch, None),
            };
            let flags = if g.is_crisp() { GLYPH_CRISP } else { 0 }
                | if g.under_sky { GLYPH_SKY } else { 0 }
                | if morph.is_some() { GLYPH_MORPH } else { 0 }
                | if g.shape_tilt > 0.0 { GLYPH_SHAPED } else { 0 }
                | match g.light {
                    GlyphLight::None => 0,
                    GlyphLight::Lit { .. } => GLYPH_LIT,
                    GlyphLight::Light => GLYPH_LIGHT,
                }
                | if g.glow.is_some() { GLYPH_GLOW } else { 0 }
                | g.look.map_or(0, look_flags);
            // A lit glyph's points: the centres of its cell where it is and at home.
            let (light, floor) = match g.light {
                GlyphLight::Lit { at, home, floor } => {
                    let [a, h] = [at, home].map(|p| p + Vec2::splat(0.5) - origin);
                    ([a.x, a.y, h.x, h.y], floor)
                }
                _ => ([0.0; 4], 0.0),
            };
            // The gain as `post::emissive` makes it.
            let gain = g.glow.map_or(0.0, |glow| 1.0 + glow.max(0.0) * GLOW_GAIN);
            // The sides are the screen's; the turn lets the shader find them in the glyph.
            let tilt = if g.shape_tilt > 0.0 {
                [g.shape_tilt, g.turn, g.shine.0, f32::from(g.shine.1)]
            } else {
                [0.0; 4]
            };
            // The band count, and above it the look's row.
            let mut count = u32::from(b.count.min(4));
            if g.look.is_some() {
                count |= looks << 8;
                looks += 1;
            }
            GlyphInstance {
                min: min.to_array(),
                max: max.to_array(),
                turn: turn.to_array(),
                color: g.color.to_f32_array(),
                glyph: [u32::from(slot(ch)), flags, count, b.drift.to_bits()],
                bands: b.more.map(|c| [c.red, c.green, c.blue]),
                morph: morph.map_or([0; 2], |m| [u32::from(slot(m.into)), m.t.to_bits()]),
                tilt,
                curve: g.curve.map_or([CURVE_STILL, 0, 0, 0], curve),
                light,
                shade: [floor, gain],
            }
        })
        .collect()
}

/// The flags of a glyph's look.
fn look_flags(l: Look) -> u32 {
    let change = match l.change {
        Some(Change::Shimmer { .. }) => GLYPH_SHIMMER,
        Some(Change::Cycle { .. }) => GLYPH_CYCLE,
        None => 0,
    };
    change | if l.breath.is_some() { GLYPH_BREATH } else { 0 } | if l.sway { GLYPH_SWAY } else { 0 }
}

/// The looks of the glyphs that have one, in order: the rows [`glyph_instances`] names.
fn glyph_looks(glyphs: &[FreeGlyph], slot: impl Fn(char) -> u16) -> Vec<GlyphLook> {
    let rgb = |c: LinearRgba| [c.red, c.green, c.blue];
    (glyphs.iter().filter_map(|g| g.look))
        .map(|l| {
            let mut row = GlyphLook {
                far: l.breath.map_or([[0.0; 3]; 4], |far| far.map(rgb)),
                phase: l.phase,
                ..GlyphLook::default()
            };
            match l.change {
                Some(Change::Shimmer { speed, tint }) => {
                    (row.rate, row.tint) = (speed, rgb(tint));
                }
                Some(Change::Cycle { fps, frames, count }) => {
                    row.rate = fps;
                    row.count = u32::from(count);
                    for (i, &c) in frames[..usize::from(count)].iter().enumerate() {
                        row.frames[i / 2] |= u32::from(slot(c)) << (16 * (i % 2));
                    }
                }
                None => {}
            }
            row
        })
        .collect()
}

/// A curve as the shader takes it: its kind, and its rate, amount, and phase as bits.
fn curve(c: Curve) -> [u32; 4] {
    let (kind, rate, amount, phase) = match c {
        Curve::Wave {
            speed,
            amount,
            phase,
        } => (CURVE_WAVE, speed, amount, phase),
        Curve::Pulse { bpm, amount, phase } => (CURVE_PULSE, bpm, amount, phase),
    };
    [kind, rate.to_bits(), amount.to_bits(), phase.to_bits()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_constants_match() {
        let src = crate::render::shader_source!("free_glyph");
        assert_eq!(
            crate::render::shader_const(src, "CRISP"),
            GLYPH_CRISP as f32
        );
        assert_eq!(crate::render::shader_const(src, "SKY"), GLYPH_SKY as f32);
        assert_eq!(
            crate::render::shader_const(src, "MORPH"),
            GLYPH_MORPH as f32
        );
        assert_eq!(
            crate::render::shader_const(src, "SHAPED"),
            GLYPH_SHAPED as f32
        );
        assert_eq!(
            crate::render::shader_const(src, "IN_LIGHT"),
            GLYPH_LIT as f32
        );
        assert_eq!(
            crate::render::shader_const(src, "IS_LIGHT"),
            GLYPH_LIGHT as f32
        );
        assert_eq!(crate::render::shader_const(src, "GLOWS"), GLYPH_GLOW as f32);
        // A look's flags and numbers (#2587).
        for (name, value) in [
            ("BREATH", GLYPH_BREATH as f32),
            ("SWAY", GLYPH_SWAY as f32),
            ("SHIMMER", GLYPH_SHIMMER as f32),
            ("CYCLE", GLYPH_CYCLE as f32),
            ("LOOKS", frontend::GLYPH_LOOKS as f32),
            ("BREATH_PERIOD", BREATH_PERIOD),
            ("SWAY_AMOUNT", SWAY_AMOUNT),
            ("SWAY_PERIOD", SWAY_PERIOD),
        ] {
            assert_eq!(crate::render::shader_const(src, name), value, "{name}");
        }
        // The distance field's encoding, as `render/sdf.rs` writes it (the engine's `sdf.wgsl`,
        // which the free glyphs and the console share).
        let sdf = crate::render::shader_source!("sdf");
        assert_eq!(
            crate::render::shader_const(sdf, "SDF_EDGE"),
            frontend::SDF_EDGE
        );
        assert_eq!(
            crate::render::shader_const(sdf, "SDF_RANGE"),
            frontend::SDF_RANGE
        );
    }

    #[test]
    fn a_morph_carries_its_second_slot_and_its_ends_are_plain_glyphs() {
        let slot = |c: char| if c == '%' { 7 } else { 3 };
        let quad = |t: f32| {
            let pushed = FreeGlyph {
                morph: Some(Morph { into: '%', t }),
                ..glyph(Vec2::ZERO, 1.0)
            };
            let v = glyph_instances(&[pushed], (Vec2::new(10.0, 20.0), Vec2::ZERO), slot);
            (v[0].glyph, v[0].morph)
        };
        let flags = GLYPH_CRISP | GLYPH_MORPH;
        assert_eq!(quad(0.25), ([3, flags, 0, 0], [7, 0.25f32.to_bits()]));
        // At its ends, and past them, it is the one glyph or the other, with no morph.
        assert_eq!(quad(0.0), ([3, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(quad(-1.0), ([3, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(quad(1.0), ([7, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(quad(f32::NAN), ([3, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(
            glyph_instances(&[glyph(Vec2::ZERO, 1.0)], (Vec2::ONE, Vec2::ZERO), slot)[0].morph,
            [0; 2]
        );
    }

    fn glyph(pos: Vec2, scale: f32) -> FreeGlyph {
        FreeGlyph {
            scale,
            ..FreeGlyph::upright(pos, '@', LinearRgba::WHITE)
        }
    }

    #[test]
    fn crisp_only_on_whole_pixels_at_scale_one() {
        assert!(glyph(Vec2::new(10.0, 20.0), 1.0).is_crisp());
        assert!(!glyph(Vec2::new(10.5, 20.0), 1.0).is_crisp());
        assert!(!glyph(Vec2::new(10.0, 20.0), 1.1).is_crisp());
        let turned = FreeGlyph {
            turn: 0.5,
            ..glyph(Vec2::new(10.0, 20.0), 1.0)
        };
        assert!(!turned.is_crisp());
    }

    /// Corner `k` (clockwise from the top left) of a glyph's quad, as `free_glyph.wgsl`'s
    /// vertex shader makes it.
    fn corner(g: &GlyphInstance, k: usize) -> Vec2 {
        let (min, max) = (Vec2::from(g.min), Vec2::from(g.max));
        let at = Vec2::new(
            if k == 1 || k == 2 { max.x } else { min.x },
            if k >= 2 { max.y } else { min.y },
        );
        let centre = (min + max) * 0.5;
        let d = at - centre;
        let [c, s] = g.turn;
        centre + Vec2::new(c * d.x - s * d.y, s * d.x + c * d.y)
    }

    #[test]
    fn turned_quads_rotate_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let g = FreeGlyph {
            turn: std::f32::consts::FRAC_PI_2,
            ..glyph(Vec2::new(100.0, 40.0), 1.0)
        };
        let v = glyph_instances(&[g], (cell, Vec2::ZERO), |_| 3);
        assert_eq!(v[0].turn, Vec2::from_angle(g.turn).to_array());
        // A quarter turn clockwise (y down): the top-left corner swings to the top right.
        let near = |a: Vec2, b: [f32; 2]| a.abs_diff_eq(Vec2::from(b), 1e-3);
        assert!(near(corner(&v[0], 0), [115.0, 45.0]), "{:?}", v[0]);
        assert!(near(corner(&v[0], 2), [95.0, 55.0]), "{:?}", v[0]);
        // Upright, the corners are the rectangle's own, to the bit.
        let upright = glyph_instances(
            &[glyph(Vec2::new(100.3, 40.7), 0.4)],
            (cell, Vec2::ZERO),
            |_| 3,
        );
        assert_eq!(upright[0].turn, [1.0, 0.0]);
        assert_eq!(corner(&upright[0], 0).to_array(), upright[0].min);
        assert_eq!(corner(&upright[0], 2).to_array(), upright[0].max);
    }

    /// The rectangle and the flags of a glyph on a curve at `time`, as `free_glyph.wgsl`'s
    /// vertex shader makes them (the curves are `anim.rs`'s, which `anim.wgsl` mirrors).
    fn shader_rect(g: &GlyphInstance, cell: Vec2, time: f32) -> ([f32; 2], [f32; 2], u32) {
        let [kind, rate, amount, phase] = g.curve;
        let (rate, amount, phase) = (
            f32::from_bits(rate),
            f32::from_bits(amount),
            f32::from_bits(phase),
        );
        let (offset, scale) = match kind {
            CURVE_WAVE => (
                super::super::anim::wave_offset(time, rate, amount, phase),
                1.0,
            ),
            CURVE_PULSE => (
                Vec2::ZERO,
                super::super::anim::pulse_scale(time, rate, amount, phase),
            ),
            _ => return (g.min, g.max, g.glyph[1]),
        };
        let size = cell * scale;
        let lo = Vec2::from(g.min) + offset * cell.x + (cell - size) * 0.5;
        let hi = lo + size;
        let moved = scale != 1.0 || offset != Vec2::ZERO;
        let flags = if moved {
            g.glyph[1] & !GLYPH_CRISP
        } else {
            g.glyph[1]
        };
        (lo.to_array(), hi.to_array(), flags)
    }

    // #2543: a glyph on a curve crosses as its cell at rest and its curve, and the shader draws
    // it where the client drew it before: the glyph moved and scaled by the curve on the CPU
    // (`FreeGlyph::held`), to the bit, crisp only where that one was.
    #[test]
    fn a_glyph_on_a_curve_is_drawn_where_the_curve_has_it() {
        let cell = Vec2::new(11.0, 22.0);
        let at = Vec2::new(143.0, 66.0);
        let curves = [
            Curve::Pulse {
                bpm: 54.0,
                amount: 0.18,
                phase: 0.37,
            },
            Curve::Wave {
                speed: 0.6,
                amount: 0.2,
                phase: 0.81,
            },
        ];
        for curve in curves {
            let g = FreeGlyph {
                curve: Some(curve),
                ..glyph(at, 1.0)
            };
            let sent = glyph_instances(&[g], (cell, Vec2::ZERO), |_| 3)[0];
            assert_eq!(
                (sent.min, sent.max),
                (at.to_array(), (at + cell).to_array())
            );
            assert_eq!(sent.glyph[1], GLYPH_CRISP, "at rest it is crisp");
            let mut rested = false;
            for i in 0..400 {
                let time = i as f32 * 0.0173;
                let before = glyph_instances(&[g.held(time, cell)], (cell, Vec2::ZERO), |_| 3)[0];
                let drawn = shader_rect(&sent, cell, time);
                assert_eq!(drawn, (before.min, before.max, before.glyph[1]), "{time}");
                rested |= drawn.2 == GLYPH_CRISP;
            }
            assert_eq!(
                rested,
                matches!(curve, Curve::Pulse { .. }),
                "a pulse rests"
            );
        }
        // Without a curve the glyph is as it was.
        let plain = glyph_instances(&[glyph(at, 1.5)], (cell, Vec2::ZERO), |_| 3)[0];
        assert_eq!(plain.curve, [CURVE_STILL, 0, 0, 0]);
        assert_eq!(glyph(at, 1.5).held(3.0, cell), glyph(at, 1.5));
    }

    // #2543: a glyph that only animates is the same glyph frame after frame: its instance is
    // the same (the host animates it).
    #[test]
    fn a_glyph_on_a_curve_is_the_same_instance_frame_after_frame() {
        let mut layer = Layer::default();
        let pulsing = FreeGlyph {
            curve: Some(Curve::Pulse {
                bpm: 54.0,
                amount: 0.18,
                phase: 0.5,
            }),
            ..glyph(Vec2::ZERO, 1.0)
        };
        layer.free.push(pulsing);
        let first = packed(&mut layer, false).instances.expect("the glyph");
        assert_eq!(first[0].curve[0], CURVE_PULSE);
        layer.free.clear();
        layer.free.push(pulsing);
        assert_eq!(packed(&mut layer, false).instances, Some(first));
    }

    /// A look with each of its parts: a breath toward white, a cycle of `x` and `y`, a sway.
    fn look() -> Look {
        let mut frames = ['?'; MAX_CYCLE_FRAMES];
        (frames[0], frames[1]) = ('x', 'y');
        Look {
            phase: 0.25,
            breath: Some([LinearRgba::WHITE; 4]),
            sway: true,
            change: Some(Change::Cycle {
                fps: 2.0,
                frames,
                count: 2,
            }),
        }
    }

    // #2587: a glyph with a look names its row of the looks, which carries it as the shader reads
    // it; a glyph without one names none and takes no row.
    #[test]
    fn a_glyph_with_a_look_names_its_row() {
        let slot = |c: char| match c {
            'x' => 5,
            'y' => 6,
            _ => 3,
        };
        let plain = glyph(Vec2::ZERO, 1.0);
        let looking = FreeGlyph {
            look: Some(look()),
            bands: Bands {
                count: 2,
                ..Bands::NONE
            },
            ..plain
        };
        let glyphs = [plain, looking, looking];
        let instances = glyph_instances(&glyphs, (Vec2::new(10.0, 20.0), Vec2::ZERO), slot);
        let rows = glyph_looks(&glyphs, slot);
        assert_eq!(rows.len(), 2);
        assert_eq!(instances[0].glyph, [3, GLYPH_CRISP, 0, 0]);
        let flags = GLYPH_CRISP | GLYPH_BREATH | GLYPH_SWAY | GLYPH_CYCLE;
        assert_eq!(instances[1].glyph, [3, flags, 2, 0]);
        assert_eq!(instances[2].glyph, [3, flags, 2 | 1 << 8, 0]);
        assert_eq!(rows[1].far, [[1.0; 3]; 4]);
        assert_eq!((rows[1].phase, rows[1].rate, rows[1].count), (0.25, 2.0, 2));
        assert_eq!(rows[1].frames, [5 | 6 << 16, 0, 0, 0]);
        let shimmer = Look {
            change: Some(Change::Shimmer {
                speed: 0.5,
                tint: LinearRgba::rgb(0.25, 0.5, 1.0),
            }),
            breath: None,
            sway: false,
            ..look()
        };
        let one = [FreeGlyph {
            look: Some(shimmer),
            ..plain
        }];
        let instance = glyph_instances(&one, (Vec2::ONE, Vec2::ZERO), slot)[0];
        assert_eq!(instance.glyph[1], GLYPH_CRISP | GLYPH_SHIMMER);
        let row = glyph_looks(&one, slot)[0];
        assert_eq!((row.tint, row.rate), ([0.25, 0.5, 1.0], 0.5));
    }

    // #2587: a picture holds a glyph with a look as the shader draws it then: at the top of its
    // breath in its far colours, its cycle's frame, its bands' borders swayed; with no look.
    #[test]
    fn a_held_glyph_is_drawn_as_its_look_has_it() {
        let g = FreeGlyph {
            look: Some(look()),
            bands: Bands {
                count: 2,
                more: [LinearRgba::BLACK; 3],
                drift: 0.0,
            },
            ..FreeGlyph::upright(Vec2::ZERO, '@', LinearRgba::new(0.0, 0.0, 0.0, 0.5))
        };
        // A quarter of a breath on from its phase of a quarter: halfway, the far end.
        let time = 0.25 * BREATH_PERIOD;
        let held = g.held(time, Vec2::ONE);
        assert_eq!(held.look, None);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(near(held.color.red, 1.0) && near(held.bands.more[0].green, 1.0));
        assert_eq!(held.color.alpha, 0.5, "the breath leaves the alpha");
        // Frames a second 2, two frames, a quarter on: frame `(2t + 0.5)` of two.
        let frame = anim::cycle_frame(time, 2.0, 0.25, 2);
        assert_eq!(held.ch, ['x', 'y'][frame]);
        let turn = time / SWAY_PERIOD + 0.25;
        assert!(near(
            held.bands.drift,
            SWAY_AMOUNT * (turn * std::f32::consts::TAU).sin()
        ));
        // Without a look a glyph is held as it was.
        let plain = glyph(Vec2::ZERO, 1.0);
        assert_eq!(plain.held(time, Vec2::ONE), plain);
    }

    // #2587: a producer's glyphs that are the same as the last frame's are kept, and do not
    // cross again; changed, they are pushed.
    #[test]
    fn a_producer_keeps_its_glyphs_while_they_are_the_same() {
        let mut layer = Layer::default();
        let mut own = Own::default();
        let frame = |layer: &mut Layer, own: &mut Own, at: f32| {
            layer.free.clear();
            own.push(glyph(Vec2::new(at, 0.0), 1.0));
            layer.free.renew(own);
            packed(layer, false).instances.map(|v| v.len())
        };
        assert_eq!(frame(&mut layer, &mut own, 0.0), Some(1));
        assert_eq!(frame(&mut layer, &mut own, 0.0), None);
        assert_eq!(frame(&mut layer, &mut own, 1.0), Some(1));
        assert_eq!(frame(&mut layer, &mut own, 1.0), None);
        // Forgotten (the layer was another's), they are pushed again.
        own.forget();
        assert_eq!(frame(&mut layer, &mut own, 1.0), Some(1));
    }

    // #2587: with its glyphs, a frame sends their looks; with none, none.
    #[test]
    fn the_looks_cross_with_the_glyphs() {
        let mut layer = Layer::default();
        layer.free.push(FreeGlyph {
            look: Some(look()),
            ..glyph(Vec2::ZERO, 1.0)
        });
        let first = packed(&mut layer, false);
        assert_eq!(first.looks.map(|l| l.len()), Some(1));
        assert_eq!(kept(&mut layer).looks, None);
    }

    #[test]
    fn scaled_quads_grow_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let v = glyph_instances(
            &[glyph(Vec2::new(100.0, 40.0), 1.5)],
            (cell, Vec2::ZERO),
            |_| 3,
        );
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].min, v[0].max), ([97.5, 35.0], [112.5, 65.0]));
        assert_eq!(v[0].glyph, [3, 0, 0, 0]);
    }

    #[test]
    fn banded_glyphs_carry_their_colours() {
        let red = LinearRgba::rgb(1.0, 0.0, 0.0);
        let bands = Bands {
            more: [red, LinearRgba::rgb(0.0, 0.0, 1.0), LinearRgba::NONE],
            count: 3,
            drift: 0.25,
        };
        let plain = glyph(Vec2::ZERO, 1.0);
        let v = glyph_instances(
            &[
                plain,
                FreeGlyph {
                    bands,
                    under_sky: true,
                    ..plain
                },
            ],
            (Vec2::new(10.0, 20.0), Vec2::ZERO),
            |_| 3,
        );
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].glyph[2], 0, "one colour");
        let flags = GLYPH_CRISP | GLYPH_SKY;
        assert_eq!(v[1].glyph, [3, flags, 3, 0.25f32.to_bits()]);
        assert_eq!(v[1].bands[..2], [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    }

    /// The layer's state, as the client holds it.
    #[derive(Default)]
    struct Layer {
        free: FreeGlyphs,
        atlas: GlyphAtlas,
        sent: Sent,
    }

    /// The layer with one glyph pushed.
    fn world() -> Layer {
        let mut layer = Layer::default();
        layer.free.push(glyph(Vec2::ZERO, 1.0));
        layer
    }

    /// The next frame, in which every glyph is kept.
    fn kept(layer: &mut Layer) -> frontend::FreeGlyphs {
        let glyphs = layer.free.glyphs().to_vec();
        layer.free.clear();
        layer.free.keep(&glyphs);
        packed(layer, false)
    }

    fn packed(layer: &mut Layer, resend: bool) -> frontend::FreeGlyphs {
        let grid = MapGrid::default();
        compose(
            resend,
            &layer.free,
            (&grid, 0.5, 1.0),
            &layer.atlas,
            &mut layer.sent,
        )
    }

    // #2544: a lit glyph carries its unlit colour, the centres of its cell where it is and at
    // home in the map console's cells, and its floor; a glowing one the gain `emissive` makes;
    // light itself is flagged alone.
    #[test]
    fn a_lit_glyph_carries_its_points_floor_and_gain() {
        let color = LinearRgba::new(0.25, 0.5, 0.75, 0.5);
        let g = FreeGlyph {
            glow: Some(0.5),
            ..FreeGlyph::upright(Vec2::ZERO, '@', color).lit(
                Vec2::new(12.25, 7.0),
                Vec2::new(12.0, 7.0),
                0.3,
            )
        };
        let origin = Vec2::new(10.0, 5.0);
        let v = glyph_instances(&[g], (Vec2::new(10.0, 20.0), origin), |_| 3)[0];
        assert_eq!(v.glyph[1] & (GLYPH_LIT | GLYPH_LIGHT), GLYPH_LIT);
        assert_eq!(v.glyph[1] & GLYPH_GLOW, GLYPH_GLOW);
        assert_eq!(v.color, color.to_f32_array(), "unlit");
        assert_eq!(v.light, [2.75, 2.5, 2.5, 2.5]);
        assert_eq!(v.shade, [0.3, emissive(LinearRgba::WHITE, 0.5).red]);
        let light = FreeGlyph {
            light: GlyphLight::Light,
            ..FreeGlyph::upright(Vec2::ZERO, '@', color)
        };
        let v = glyph_instances(&[light], (Vec2::ONE, origin), |_| 3)[0];
        assert_eq!(
            v.glyph[1] & (GLYPH_LIT | GLYPH_LIGHT | GLYPH_GLOW),
            GLYPH_LIGHT
        );
    }

    /// The light a glyph's colours and bands take on the CPU (the death scene's sheet): the
    /// visual light where it is, or at home, or none; then the glow.
    #[test]
    fn a_glyph_resolved_is_lit_where_it_is_or_at_home() {
        let content = std::sync::Arc::new(ascmearc_assets::content().expect("builtin content"));
        let world = ascmearc_core::World::new(content, "showcase", None).expect("world");
        let view = world.perception();
        let mut light = VisualLight::default();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        light.pack(
            &view,
            glam::IVec2::ZERO,
            size,
            crate::render::lighting::Setup::PLAIN,
        );

        let color = LinearRgba::new(0.5, 0.5, 0.5, 0.8);
        let band = LinearRgba::rgb(0.2, 0.4, 0.1);
        let glyph = FreeGlyph {
            bands: Bands {
                more: [band; 3],
                count: 2,
                drift: 0.0,
            },
            ..FreeGlyph::upright(Vec2::ZERO, '@', color)
        };
        let resolved = |at: Vec2, home: Vec2| glyph.lit(at, home, 0.1).resolved(&light, 1.0);
        let home = Vec2::new(7.0, 15.0);
        let at_home = resolved(home, home);
        assert_ne!(at_home.color, color, "lit by the start room's torches");
        assert_ne!(at_home.bands.more[0], band, "and its bands");
        assert_eq!(at_home.color.alpha, 0.8);
        assert_eq!((at_home.light, at_home.glow), (GlyphLight::None, None));
        // Halfway in from an unseen cell: lit as at home. Nowhere lit: unchanged.
        let outside = Vec2::new(5.0, 10.0);
        assert_eq!(resolved(outside, home), at_home);
        assert_eq!(resolved(outside, outside).color, color);
        // A glow keeps it in range, then brightens it.
        let bright = LinearRgba::rgb(2.0, 0.5, 0.0);
        let glowing = FreeGlyph {
            color: bright,
            glow: Some(1.0),
            ..FreeGlyph::upright(Vec2::ZERO, '@', bright)
        };
        assert_eq!(
            glowing.resolved(&light, 1.0).color,
            emissive(LinearRgba::rgb(1.0, 0.5, 0.0), 1.0)
        );
    }

    /// A shaped glyph carries its tilt and its turn and is flagged; the sides are the host's,
    /// read from the map's light, so nothing of the light is in the instance. With the tilt 0
    /// it is a plain glyph.
    #[test]
    fn a_shaped_glyph_carries_its_tilt_and_turn_only() {
        let plain = glyph(Vec2::ZERO, 1.0);
        let shaped = FreeGlyph {
            turn: 0.5,
            ..plain.shaped(0.3)
        };
        let v = glyph_instances(
            &[shaped, plain.shaped(0.0)],
            (Vec2::new(10.0, 20.0), Vec2::ZERO),
            |_| 3,
        );
        assert_eq!(v[0].glyph[1] & GLYPH_SHAPED, GLYPH_SHAPED);
        assert_eq!(v[0].tilt, [0.3, 0.5, 0.0, 1.0]);
        assert_eq!(
            v[1],
            glyph_instances(&[plain], (Vec2::new(10.0, 20.0), Vec2::ZERO), |_| 3)[0]
        );
    }

    #[test]
    fn the_glyphs_and_the_sky_cross_when_they_changed() {
        let mut world = world();
        let first = packed(&mut world, false);
        assert_eq!(first.instances.map(|v| v.len()), Some(1));
        // The host starts with one closed cell, which is what no rain leaves.
        assert_eq!(first.sky, None);
        let idle = kept(&mut world);
        assert_eq!((idle.instances, idle.sky), (None, None));
        // Pushed anew, the glyphs cross, though they are the same: nothing compares them.
        let glyphs = world.free.glyphs().to_vec();
        world.free.clear();
        glyphs.iter().for_each(|&g| world.free.push(g));
        assert_eq!(
            packed(&mut world, false).instances.map(|v| v.len()),
            Some(1)
        );

        let free = &mut world.free;
        free.sky.size = UVec2::new(2, 1);
        free.sky.open = vec![true, false];
        free.glyphs.clear();
        let next = packed(&mut world, false);
        assert_eq!(next.instances, Some(Vec::new()), "an empty layer says so");
        let sky = next.sky.expect("the new mask");
        assert_eq!((sky.size, sky.pixels), ([2, 1], vec![255, 0]));
    }

    // #2536: a frame whose glyphs were all kept crosses none, unless there are fewer than were
    // sent (one producer kept its glyphs, another pushed none this time).
    #[test]
    fn kept_glyphs_do_not_cross_again_unless_fewer_were_kept() {
        let mut world = world();
        world.free.push(glyph(Vec2::ONE, 1.0));
        packed(&mut world, false);
        assert_eq!(kept(&mut world).instances, None);
        let glyphs = world.free.glyphs().to_vec();
        world.free.clear();
        world.free.keep(&glyphs[..1]);
        assert_eq!(
            packed(&mut world, false).instances.map(|v| v.len()),
            Some(1)
        );
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "kept glyphs that were not there")]
    fn glyphs_kept_where_they_were_not_are_caught() {
        let mut world = world();
        packed(&mut world, false);
        world.free.clear();
        world.free.keep(&[glyph(Vec2::ONE, 1.0)]);
        packed(&mut world, false);
    }

    #[test]
    fn the_split_is_where_the_first_part_ended() {
        let mut world = world();
        assert_eq!(packed(&mut world, false).split, 1, "unsplit: every glyph");
        world.free.split();
        world.free.push(glyph(Vec2::ONE, 1.0));
        assert_eq!(packed(&mut world, false).split, 1);
        // An idle frame says it again, and a new frame starts unsplit.
        let glyphs = world.free.glyphs().to_vec();
        world.free.clear();
        world.free.keep(&glyphs[..1]);
        world.free.split();
        world.free.keep(&glyphs[1..]);
        let idle = packed(&mut world, false);
        assert_eq!((idle.instances, idle.split), (None, 1));
        world.free.clear();
        assert_eq!(packed(&mut world, false).split, 0);
    }

    // #2237: an atlas built again may have every glyph in another slot, though its cells are
    // as large as they were (the Mods screen's Apply: other content, other glyphs).
    #[test]
    fn the_glyphs_cross_again_when_the_atlas_was_rebuilt() {
        let font = atlas::Font::load().unwrap();
        let mut world = world();
        let build = |world: &mut Layer, chars: &[char]| {
            world.atlas.rebuild(&font.0, 18.0, chars);
            (world.atlas.cell, world.atlas.glyph('@'))
        };
        let (cell, slot) = build(&mut world, &[' ', '@']);
        let first = packed(&mut world, false)
            .instances
            .expect("the first glyphs");
        assert_eq!(first[0].glyph[0], u32::from(slot));
        assert_eq!(kept(&mut world).instances, None);

        let (same_cell, moved) = build(&mut world, &[' ', '#', '@']);
        assert_eq!(same_cell, cell);
        assert_ne!(moved, slot);
        let again = packed(&mut world, false)
            .instances
            .expect("the glyphs, for the new slots");
        assert_eq!(again[0].glyph[0], u32::from(moved));
        assert_eq!(kept(&mut world).instances, None);
    }

    #[test]
    fn everything_crosses_again_when_asked() {
        let mut world = world();
        packed(&mut world, false);
        let glyphs = world.free.glyphs().to_vec();
        world.free.clear();
        world.free.keep(&glyphs);
        let again = packed(&mut world, true);
        assert_eq!(again.instances.map(|v| v.len()), Some(1));
        let sky = again.sky.expect("the mask, though it is as it was");
        assert_eq!((sky.size, sky.pixels), ([1, 1], vec![0]));
        let idle = kept(&mut world);
        assert_eq!((idle.instances, idle.sky), (None, None));
    }
}
