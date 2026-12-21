//! Particles as data (`assets/data/particles/`; the design is docs/design/particles.md, #2268):
//! the **kinds** (how one sort of particle is born, moves, and looks), the **placements** that
//! name them (where and when a kind is emitted, written on the thing that emits or on their own),
//! the content's cell **masks**, and the **limits** file.
//!
//! These are **presentation-only**, like [`super::GlyphAnim`]: the core loads and validates them
//! so all content lives in one place and a mod's mistake is a load error naming its file, but no
//! rule of the game reads them and they are not in the content fingerprint. No value is ever
//! clamped at draw time: one that would have to be is refused here.

mod chain;
mod kind;
mod limits;
mod load;
mod mask;
mod placement;
mod reach;
mod shape;
#[cfg(test)]
pub(in crate::content) mod tests;

pub use kind::{
    ALPHA_POINTS, AlphaPoint, COLORS, GLYPHS, GlyphPick, Lean, ParticleKind, ParticleLayer,
    THEN_COUNT,
};
pub use limits::{DrawnLight, GraphicsQuality, ParticleLimits, QualityLimits};
pub(super) use load::load;
pub use mask::{CONTENT_MASKS, ContentMask, MaskSet};
pub(super) use placement::Host;
pub use placement::{ParticleTrigger, Placement, PlacementWhen, Span, Sun};

use mask::MaskNames;
use std::collections::BTreeMap;

/// A particle kind: its index in the data's order (the kinds table's row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParticleKindId(pub u16);

/// Everything under `data/particles/`, checked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Particles {
    kinds: Vec<ParticleKind>,
    ids: BTreeMap<String, ParticleKindId>,
    /// The content's masks, in order: a mask's index is its bit ([`MaskSet::content`]).
    masks: Vec<ContentMask>,
    names: MaskNames,
    /// The placements with no host of their own (`[[placement]]`).
    placements: Vec<Placement>,
    /// The file each mask and each placement of its own is in, for the checks against the rest
    /// of the content.
    mask_files: Vec<String>,
    placement_files: Vec<String>,
    limits: ParticleLimits,
}

impl Particles {
    /// Every kind, in the data's order.
    pub fn kinds(&self) -> &[ParticleKind] {
        &self.kinds
    }

    pub fn kind(&self, id: ParticleKindId) -> &ParticleKind {
        &self.kinds[usize::from(id.0)]
    }

    pub fn kind_id(&self, id: &str) -> Option<ParticleKindId> {
        self.ids.get(id).copied()
    }

    /// The content's masks, in the order of their bits.
    pub fn masks(&self) -> &[ContentMask] {
        &self.masks
    }

    /// The placements with no host of their own: `field`, `creatures`, and `cast` ones.
    pub fn placements(&self) -> &[Placement] {
        &self.placements
    }

    /// The limits file; without one (content with no particles), the numbers the game shipped
    /// with when the file was made.
    pub fn limits(&self) -> &ParticleLimits {
        &self.limits
    }
}
