//! The particle layer's packing (docs/design/particles.md): the content's kinds as the
//! engine's rows ([`kind_rows`]), a placement as an emitter row ([`Placer`]), and the layer as
//! a frame carries it ([`compose`]): the kinds table when the content, the palette, or the
//! atlas changed, the emitter list and the cell mask when they changed, and on an idle frame
//! the shader's parameters alone.
//!
//! The particles themselves are the engine's: each is a pure function of its two rows, its
//! place in its emitter, and the frame's visual time (`frontend::particles`, whose `evaluate`
//! is the reference the shader is held to). Nothing here evaluates one. So particles never
//! depend on frame rate, never touch gameplay randomness, and `--freeze-time` shows the same
//! particles every run.
//!
//! Every content colour goes through the palette here, a placement's `tint` by itself.

use super::particle_budget::{self, Budget};
use crate::frontend::particles::{
    self as seam, CellMask, EmitterRow, KindRow, ParticleParams, emitter_flags,
};
use crate::looks::{GlyphPick, Lean, Looks, ParticleKindId, ParticleLayer, Particles, Placement};
use crate::render::color::LinearRgba;
use crate::settings::{Palette, Role};
use ascmearc_simulation::color::Rgb;
use glam::{IVec2, Vec2};

/// Fraction of a missile's or a mark's life spent fading in ([`fade`]), so it never pops into
/// view.
const FADE_IN: f32 = 0.1;

/// An sRGB content color as linear RGB.
pub fn linear(c: Rgb) -> LinearRgba {
    LinearRgba::from_srgb_u8(c.r, c.g, c.b)
}

/// The color of a gradient of evenly spaced `stops` at `x` in `[0, 1]`, blended in linear RGB.
/// `paint` maps each stop to the screen (the color palette).
pub fn gradient(stops: &[Rgb], x: f32, paint: impl Fn(Rgb) -> Rgb) -> LinearRgba {
    match stops {
        [] => LinearRgba::WHITE,
        [only] => linear(paint(*only)),
        _ => {
            let t = x.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
            let i = (t.floor() as usize).min(stops.len() - 2);
            let (a, b) = (linear(paint(stops[i])), linear(paint(stops[i + 1])));
            let f = t - i as f32;
            LinearRgba::rgb(
                a.red + (b.red - a.red) * f,
                a.green + (b.green - a.green) * f,
                a.blue + (b.blue - a.blue) * f,
            )
        }
    }
}

/// Opacity over a glyph's short life that is no particle kind (`x` in `[0, 1]`): a quick fade
/// in, then a fade out over the last `fade` of its life.
pub fn fade(x: f32, fade: f32) -> f32 {
    let fade_in = (x / FADE_IN).min(1.0);
    let fade_out = if fade > 0.0 && x > 1.0 - fade {
        (1.0 - x) / fade
    } else {
        1.0
    };
    (fade_in * fade_out).clamp(0.0, 1.0)
}

/// The kinds table: every kind of `kinds` as the shader reads it, in the data's order (a
/// kind's id is its row). `paint` is the palette, `slot` the atlas's slot of a glyph.
pub fn kind_rows(
    kinds: &Particles,
    paint: impl Fn(Rgb) -> Rgb,
    slot: impl Fn(char) -> u16,
) -> Vec<KindRow> {
    let row = |k: &crate::looks::ParticleKind| {
        let mut glyphs = [0u32; 4];
        let mut count = 0;
        for (i, c) in k.glyphs.chars().take(8).enumerate() {
            glyphs[i / 2] |= u32::from(slot(c)) << (16 * (i % 2));
            count = i as u32 + 1;
        }
        let mut colors = [[0.0; 4]; 4];
        for (out, stop) in colors.iter_mut().zip(&k.colors) {
            let c = linear(paint(*stop));
            *out = [c.red, c.green, c.blue, 0.0];
        }
        let stops = (k.colors.len() as u32).min(4);
        let switches = [
            (k.follow, seam::KIND_FOLLOW),
            (k.pick == GlyphPick::Life, seam::KIND_PICK_LIFE),
            (k.lean == Lean::Shear, seam::KIND_SHEAR),
            (k.lean == Lean::Turn, seam::KIND_TURN),
            (k.lit, seam::KIND_LIT),
            (k.clip, seam::KIND_CLIP),
            (k.ring.is_some(), seam::KIND_RING),
        ];
        let switches = (switches.iter())
            .filter(|(on, _)| *on)
            .fold(0, |bits, (_, bit)| bits | bit);
        let ring = k.ring.unwrap_or_default();
        KindRow {
            emission: [k.rate, k.count as f32, k.life[0], k.life[1]],
            spawn: [k.offset[0], k.offset[1], k.area[0], k.area[1]],
            ring: [ring[0], ring[1], k.radial[0], k.radial[1]],
            velocity: [
                k.velocity[0],
                k.velocity[1],
                k.velocity_jitter[0],
                k.velocity_jitter[1],
            ],
            forces: [k.gravity, k.drag, k.wander_rate, k.jitter],
            shape: [k.wander[0], k.wander[1], k.scale[0], k.scale[1]],
            look: [k.glow, k.orbit, k.shade, k.stagger],
            alpha_t: k.alpha.map(|p| p.t),
            alpha_a: k.alpha.map(|p| p.a),
            colors,
            glyphs,
            flags: [
                count | stops << seam::KIND_COLORS_SHIFT | switches,
                u32::from(k.over.bits()),
                k.then.map_or(0, |then| u32::from(then.0) + 1),
                0,
            ],
        }
    };
    kinds.kinds().iter().map(row).collect()
}

/// A 64-bit seed as a row's key, the low half first. `n` keeps apart the emitters one source
/// has (its placements, in order): 0 leaves the seed as it is.
pub fn key(seed: u64, n: usize) -> [u32; 2] {
    let seed = seed ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    [seed as u32, (seed >> 32) as u32]
}

/// Makes emitter rows of placements: the looks with the kinds they name, and the palette their
/// tints go through.
#[derive(Clone, Copy)]
pub struct Placer<'a> {
    pub looks: &'a Looks,
    pub palette: Palette,
}

impl<'a> Placer<'a> {
    pub fn kinds(&self) -> &'a Particles {
        &self.looks.particles
    }

    /// The row of `placement` at `origin` (a cell's top-left, in level cells), upright, its
    /// source still: a continuous kind emits as if it always had (the warm start: the sconce
    /// round the corner is already burning) and goes on; a burst needs its moment
    /// ([`Row::burst`]).
    pub fn row(&self, placement: &Placement, key: [u32; 2], origin: Vec2) -> EmitterRow {
        let over = self.kinds().layer(placement) == ParticleLayer::Over;
        let mut row = self.of_kind(placement.kind, over, key, origin);
        if let Some(tint) = placement.tint {
            let c = linear(self.palette.apply(tint, Role::Fg));
            row.tint = [c.red, c.green, c.blue, 0.0];
        }
        let bits = row.flags & (seam::EMITTER_OVER);
        row.flags = emitter_flags(bits, 0, placement.density);
        row
    }

    /// The row of a kind the game names itself (the missile's puff), untinted.
    pub fn of_kind(
        &self,
        kind: ParticleKindId,
        over: bool,
        key: [u32; 2],
        origin: Vec2,
    ) -> EmitterRow {
        let bits = if over { seam::EMITTER_OVER } else { 0 };
        EmitterRow {
            origin: origin.to_array(),
            to: origin.to_array(),
            span: [f32::NEG_INFINITY, f32::INFINITY],
            down: [0.0, 1.0],
            tint: [1.0, 1.0, 1.0, 0.0],
            key,
            kind: u32::from(kind.0),
            flags: emitter_flags(bits, 0, 1.0),
            // Its source has not moved.
            field: [origin.x, origin.y, 0.0, 0.0],
        }
    }
}

/// How long after a burst of `kind` went off (or a continuous emitter of it stopped) its last
/// particle may still be alive: every level of its `then` chain lived out, each with its
/// `stagger`. An emitter's row is kept that long.
pub fn lasts(kinds: &Particles, kind: ParticleKindId) -> f32 {
    (kinds.chain(kind).into_iter())
        .map(|id| kinds.kind(id))
        .map(|k| k.life[1] + k.stagger)
        .sum()
}

/// What the client says of an emitter row beyond its placement.
pub trait Row: Sized {
    /// A burst that goes off at `start`.
    fn burst(self, start: f32) -> Self;
    /// A trail: born along the line from its origin to `to` over `span`, the flight eased by
    /// `ease` (0: even), each particle left where it was born.
    fn trail(self, to: Vec2, span: (f32, f32), ease: f32) -> Self;
    /// Turned so its `y` points `down`, and scaled by `down`'s length: every displacement of
    /// its particles from the source is (the spawn offset and area, the ring, the velocity,
    /// gravity, `wander`, and each level of a `then` chain); the glyph's size, the shear, and
    /// the turn are not. A unit vector keeps the kinds' level cells.
    fn turned(self, down: Vec2) -> Self;
    /// Its source came from `from`, sliding from `began` to `ended`.
    fn slid(self, from: Vec2, began: f32, ended: f32) -> Self;
    /// A field over the `size` cells from its origin that have the `spawn` mask bits, where
    /// the light is within `light`.
    fn field(self, size: IVec2, spawn: u16, light: [f32; 2]) -> Self;
    /// With the `EMITTER_*` switches `bits` too.
    fn with(self, bits: u32) -> Self;
}

impl Row for EmitterRow {
    fn burst(mut self, start: f32) -> Self {
        self.span = [start, start];
        self
    }

    fn trail(mut self, to: Vec2, span: (f32, f32), ease: f32) -> Self {
        self.to = to.to_array();
        self.span = [span.0, span.1];
        self.tint[3] = ease;
        self.flags |= seam::EMITTER_TRAIL;
        self
    }

    fn turned(mut self, down: Vec2) -> Self {
        self.down = down.to_array();
        self
    }

    fn slid(mut self, from: Vec2, began: f32, ended: f32) -> Self {
        self.field = [from.x, from.y, began, ended];
        self
    }

    fn field(mut self, size: IVec2, spawn: u16, light: [f32; 2]) -> Self {
        self.field = [size.x as f32, size.y as f32, light[0], light[1]];
        self.flags |= seam::EMITTER_FIELD | u32::from(spawn) << seam::EMITTER_WHERE_SHIFT;
        self
    }

    fn with(mut self, bits: u32) -> Self {
        self.flags |= bits;
        self
    }
}

/// The emitters of a frame, as the map's presentation placed them, in the order it did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Emitters {
    pub(super) rows: Vec<EmitterRow>,
    /// For each row: `None` if it is always drawn; for one that gives way when the frame is
    /// over its budget (an ambient terrain emitter), how far its source is from the player, in
    /// cells, squared.
    pub(super) far: Vec<Option<u32>>,
}

impl Emitters {
    pub fn clear(&mut self) {
        self.rows.clear();
        self.far.clear();
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// A row that is always drawn: a burst, a trail, a creature's, a field.
    pub fn push(&mut self, row: EmitterRow) {
        self.rows.push(row);
        self.far.push(None);
    }

    /// Puts every row so far in the layer `under`.
    pub fn sink(&mut self) {
        let rows = self.rows.iter_mut();
        rows.for_each(|row| row.flags &= !seam::EMITTER_OVER);
    }

    /// An ambient terrain emitter, `far` cells (squared) from the player: the farthest give
    /// way first when the frame is over its budget.
    pub fn push_ambient(&mut self, row: EmitterRow, far: u32) {
        self.rows.push(row);
        self.far.push(Some(far));
    }

    /// Every row of `other` after these.
    pub fn extend(&mut self, other: &Emitters) {
        self.rows.extend_from_slice(&other.rows);
        self.far.extend_from_slice(&other.far);
    }

    #[cfg(test)]
    pub fn rows(&self) -> &[EmitterRow] {
        &self.rows
    }

    /// For each row, how far its source is from the player if it gives way under a budget.
    #[cfg(test)]
    pub fn far(&self) -> &[Option<u32>] {
        &self.far
    }
}

/// The particle layer as the map's presentation leaves it each frame.
#[derive(Debug, Default)]
pub struct Layer {
    pub emitters: Emitters,
    /// The cell mask, and the level position of its first cell.
    pub mask: CellMask,
    pub mask_origin: IVec2,
}

/// What [`compose`] last put in a frame, so the next carries only what differs.
#[derive(Debug, Default)]
pub(crate) struct Sent {
    /// The emitters as they were placed when the list last crossed, before the budget.
    placed: Option<Emitters>,
    /// The budget it was fitted to.
    budget: Option<Budget>,
    mask: Option<CellMask>,
    /// A field was left out for not fitting the budget alone, and the log has said so.
    logged: bool,
}

/// What the list is fitted to when it is made anew.
#[derive(Clone, Copy)]
pub(crate) struct Fit<'a> {
    pub kinds: &'a Particles,
    pub budget: Budget,
}

/// Packs the layer for the frame (`Frame::particles`): the parameters, the `kinds` table if
/// the caller made one, and the emitter list and the mask when they, or what the list is fitted
/// to, changed or the host asked again (`resend`). The list is sorted by layer, then kind (each
/// run of one kind is one draw), and fitted to the frame's budget, when it is made, never on an
/// idle frame.
pub(crate) fn compose(
    resend: bool,
    layer: &Layer,
    params: ParticleParams,
    kinds: Option<Vec<KindRow>>,
    fit: Option<Fit>,
    sent: &mut Sent,
) -> seam::Particles {
    let mask = (resend || sent.mask.as_ref() != Some(&layer.mask)).then(|| {
        let mut mask = layer.mask.clone();
        sent.mask = Some(mask.clone());
        // The engine's mask has at least one cell.
        if mask.bits.is_empty() {
            mask = CellMask {
                size: [1, 1],
                bits: vec![0, 0],
            };
        }
        mask
    });
    let same = sent.placed.as_ref() == Some(&layer.emitters);
    // A fit reads the kinds, the budget (the graphics quality's and the view's), and for a field
    // the mask, whose cells are its fill.
    let budget = fit.map(|fit| fit.budget);
    let rows = &layer.emitters.rows;
    let refit = !rows.is_empty() && (kinds.is_some() || sent.budget != budget)
        || mask.is_some() && rows.iter().any(is_field);
    let emitters = (resend || !same || refit).then(|| {
        (sent.placed, sent.budget) = (Some(layer.emitters.clone()), budget);
        let mut list = layer.emitters.clone();
        if let Some(fit) = fit {
            let cells = |spawn: u16| cells_with(&layer.mask, spawn);
            let dropped = particle_budget::fit(&mut list, fit.kinds, fit.budget, cells);
            if dropped.fields > 0 && !std::mem::replace(&mut sent.logged, true) {
                tracing::warn!(
                    "a particle field does not fit the frame's budget alone, and is not drawn"
                );
            }
        }
        let mut rows = list.rows;
        rows.sort_by_key(|row| (row.flags & seam::EMITTER_OVER, row.kind));
        rows
    });
    seam::Particles {
        params,
        kinds,
        emitters,
        mask,
    }
}

fn is_field(row: &EmitterRow) -> bool {
    row.flags & seam::EMITTER_FIELD != 0
}

/// How many cells of `mask` have every bit of `spawn`.
fn cells_with(mask: &CellMask, spawn: u16) -> u64 {
    (mask.bits.as_chunks::<2>().0.iter())
        .filter(|cell| u16::from_le_bytes(**cell) & spawn == spawn)
        .count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::{GraphicsQuality, MaskSet};
    use crate::test_support::CONTENT;
    use crate::test_support::LOOKS;

    #[test]
    fn fade_ramps_in_and_out() {
        assert_eq!(fade(0.0, 0.5), 0.0);
        assert_eq!(fade(0.3, 0.5), 1.0);
        assert!((fade(0.75, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(fade(1.0, 0.5), 0.0);
        assert_eq!(fade(0.9, 0.0), 1.0);
    }

    #[test]
    fn gradient_interpolates_stops() {
        let stops = [Rgb::BLACK, Rgb::WHITE, Rgb::BLACK];
        let same = |c| c;
        assert_eq!(gradient(&stops, 0.0, same), LinearRgba::BLACK);
        assert_eq!(gradient(&stops, 0.5, same), LinearRgba::WHITE);
        assert_eq!(gradient(&stops, 1.0, same), LinearRgba::BLACK);
        assert!((gradient(&stops, 0.25, same).red - 0.5).abs() < 1e-6);
        assert_eq!(gradient(&[Rgb::WHITE], 0.7, same), LinearRgba::WHITE);
        // The palette applies to every stop.
        let invert = |c: Rgb| Rgb::new(255 - c.r, 255 - c.g, 255 - c.b);
        assert_eq!(gradient(&stops, 0.0, invert), LinearRgba::WHITE);
    }

    /// The engine's interpreter knows the marked mask's bit without depending on core: the two
    /// are one bit.
    #[test]
    fn the_marked_mask_is_the_engines() {
        assert_eq!(
            u32::from(MaskSet::MARKED.bits()),
            crate::frontend::particles::MASK_MARKED
        );
    }

    // Every built-in kind packs into a row that says what the kind does: a row for each kind,
    // in the data's order, its glyphs the atlas's slots and its colours through the palette.
    #[test]
    fn every_kind_packs_into_its_row() {
        let kinds = &LOOKS.particles;
        let invert = |c: Rgb| Rgb::new(255 - c.r, 255 - c.g, 255 - c.b);
        let rows = kind_rows(kinds, invert, |c| c as u16);
        assert_eq!(rows.len(), kinds.kinds().len());
        for (kind, row) in kinds.kinds().iter().zip(&rows) {
            let id = &kind.id;
            assert_eq!(row.emission[1] > 0.0, kind.is_burst(), "{id}");
            let glyphs: Vec<char> = kind.glyphs.chars().collect();
            assert_eq!((row.flags[0] & seam::KIND_GLYPHS) as usize, glyphs.len());
            for (i, c) in glyphs.iter().enumerate() {
                let slot = (row.glyphs[i / 2] >> (16 * (i % 2))) & 0xffff;
                assert_eq!(slot, *c as u32, "{id}: glyph {i}");
            }
            let stops = (row.flags[0] >> seam::KIND_COLORS_SHIFT) & seam::KIND_COLORS;
            assert_eq!(stops as usize, kind.colors.len(), "{id}");
            let first = linear(invert(kind.colors[0]));
            assert_eq!(row.colors[0][..3], [first.red, first.green, first.blue]);
            assert_eq!(row.flags[1], u32::from(kind.over.bits()), "{id}");
            let then = kind.then.map_or(0, |k| u32::from(k.0) + 1);
            assert_eq!(row.flags[2], then, "{id}");
            assert_eq!(row.flags[0] & seam::KIND_LIT != 0, kind.lit, "{id}");
            assert!(row.alpha_t.windows(2).all(|t| t[0] <= t[1]), "{id}");
        }
        // The rain's drop leans, is cut at a roof's edge, and shows only under the sky.
        let drop = kinds.kind_id("rain_drop").expect("the rain's drop");
        let row = rows[usize::from(drop.0)];
        assert!(row.flags[0] & seam::KIND_SHEAR != 0 && row.flags[0] & seam::KIND_CLIP != 0);
        assert_eq!(row.flags[1], u32::from(MaskSet::SKY.bits()));
    }

    // A placement's tint goes through the palette by itself, and multiplies the kind's stops
    // in the engine.
    #[test]
    fn a_tint_goes_through_the_palette() {
        let content = CONTENT.clone();
        let kinds = &LOOKS.particles;
        // No built-in placement has a tint: a brazier's first one, tinted here.
        let brazier = content.terrain_id("brazier").expect("a brazier");
        let mut placement = kinds.on(crate::looks::Source::Terrain(brazier))[0].clone();
        let plain = Placer {
            looks: &LOOKS,
            palette: Palette::Default,
        };
        let untinted = plain.row(&placement, [1, 2], Vec2::new(3.0, 4.0));
        assert_eq!(untinted.tint, [1.0, 1.0, 1.0, 0.0], "white: none");
        let tint = Rgb::new(200, 144, 255);
        placement.tint = Some(tint);
        placement.density = 0.5;
        for palette in Palette::ALL {
            let placer = Placer {
                looks: &LOOKS,
                palette,
            };
            let row = placer.row(&placement, [1, 2], Vec2::new(3.0, 4.0));
            let c = linear(palette.apply(tint, Role::Fg));
            assert_eq!(row.tint, [c.red, c.green, c.blue, 0.0]);
            assert_eq!(row.flags >> seam::EMITTER_DENSITY_SHIFT, 128);
        }
    }

    #[test]
    fn rows_say_what_the_client_placed() {
        let kinds = &LOOKS.particles;
        let placer = Placer {
            looks: &LOOKS,
            palette: Palette::Default,
        };
        let kind = kinds.kind_id("rain_drop").expect("the rain's drop");
        let at = Vec2::new(3.0, 4.0);
        let row = placer.of_kind(kind, true, key(7 << 32 | 9, 0), at);
        assert_eq!(row.key, [9, 7]);
        assert_eq!(row.span, [f32::NEG_INFINITY, f32::INFINITY], "warm");
        assert_eq!(row.tint, [1.0, 1.0, 1.0, 0.0]);
        assert!(row.flags & seam::EMITTER_OVER != 0);
        assert_eq!(row.flags >> seam::EMITTER_DENSITY_SHIFT, 255);
        assert_eq!(row.field, [3.0, 4.0, 0.0, 0.0], "it has not moved");
        assert_eq!(row.burst(2.0).span, [2.0, 2.0]);
        let trail = row.trail(Vec2::new(9.0, 4.0), (1.0, 1.5), 0.25);
        assert!(trail.flags & seam::EMITTER_TRAIL != 0);
        assert_eq!(
            (trail.to, trail.span, trail.tint[3]),
            ([9.0, 4.0], [1.0, 1.5], 0.25)
        );
        let field = row.field(IVec2::new(10, 5), 0b110, [0.0, f32::MAX]);
        assert!(field.flags & seam::EMITTER_FIELD != 0);
        assert_eq!((field.flags >> seam::EMITTER_WHERE_SHIFT) & 0xffff, 0b110);
        assert_ne!(key(1, 0), key(1, 1));
    }

    // The list crosses when it changed, and only then; so does the mask.
    #[test]
    fn the_lists_cross_only_when_they_change() {
        let kinds = &LOOKS.particles;
        let placer = Placer {
            looks: &LOOKS,
            palette: Palette::Default,
        };
        let mut layer = Layer::default();
        let mut sent = Sent::default();
        let params = ParticleParams::default();
        let first = compose(false, &layer, params, None, None, &mut sent);
        assert_eq!(first.emitters, Some(Vec::new()));
        assert_eq!(first.mask.expect("a mask").size, [1, 1]);
        let idle = compose(false, &layer, params, None, None, &mut sent);
        assert!(idle.emitters.is_none() && idle.mask.is_none() && idle.kinds.is_none());

        let (under, over) = (ParticleKindId(3), ParticleKindId(1));
        let at = Vec2::ZERO;
        layer.emitters.push(placer.of_kind(under, true, [0, 0], at));
        layer
            .emitters
            .push(placer.of_kind(under, false, [1, 0], at));
        layer.emitters.push(placer.of_kind(over, false, [2, 0], at));
        let next = compose(false, &layer, params, None, None, &mut sent);
        let rows = next.emitters.expect("the new list");
        // Sorted by layer, then kind.
        assert_eq!(rows.iter().map(|r| r.key[0]).collect::<Vec<_>>(), [2, 1, 0]);
        assert!(next.mask.is_none());
        let idle = compose(false, &layer, params, None, None, &mut sent);
        assert!(idle.emitters.is_none());

        layer.mask = CellMask {
            size: [2, 1],
            bits: vec![1, 0, 0, 0],
        };
        let masked = compose(false, &layer, params, None, None, &mut sent);
        assert_eq!(masked.mask.as_ref(), Some(&layer.mask));
        assert!(
            masked.emitters.is_none(),
            "no field, nothing that gives way"
        );

        // Another budget (the graphics quality's) fits the same list anew.
        let limits = kinds.limits();
        let mut fitted = |quality| {
            let budget = Budget::of(limits, quality, 2000);
            let fit = Some(Fit { kinds, budget });
            compose(false, &layer, params, None, fit, &mut sent).emitters
        };
        assert!(fitted(GraphicsQuality::Max).is_some());
        assert!(fitted(GraphicsQuality::Max).is_none());
        assert!(fitted(GraphicsQuality::Low).is_some());

        let again = compose(true, &layer, params, None, None, &mut sent);
        assert!(again.emitters.is_some() && again.mask.is_some());
    }
}
