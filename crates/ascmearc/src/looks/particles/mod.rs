//! Particles as data (`assets/data/looks/particles/`; the design is docs/design/particles.md):
//! the **kinds** (how one sort of particle is born, moves, and looks), the **placements** that
//! name them (where and when a kind is emitted, on what),
//! the content's cell **masks**, and the **limits** file.
//!
//! No value is ever clamped at draw time: one that would have to be is refused here.

mod chain;
mod kind;
mod limits;
mod load;
mod mask;
mod placement;
mod reach;
mod shape;
#[cfg(test)]
mod tests;

pub use kind::{GlyphPick, Lean, ParticleKind, ParticleLayer};
pub use limits::{DrawnLight, GraphicsQuality, ParticleLimits, QualityLimits};
pub(super) use load::{TABLE, load};
pub use mask::{ContentMask, MaskSet};
#[cfg(test)]
pub(crate) use placement::Span;
pub use placement::{ParticleTrigger, Placement, PlacementWhen, Source, Sun};

use ascmearc_simulation::content::{ContentError, Table};
use mask::MaskNames;
use std::collections::BTreeMap;

/// A particle kind: its index in the data's order (the kinds table's row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParticleKindId(pub u16);

ascmearc_simulation::record!(ParticleKind: ParticleKindId = "particle kind");

/// Everything under `data/looks/particles/`, checked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Particles {
    pub(super) kinds: Table<ParticleKind>,
    /// The content's masks, in order: a mask's index is its bit ([`MaskSet::content`]).
    masks: Vec<ContentMask>,
    names: MaskNames,
    /// The placements on each thing that emits, in the files' order.
    placed: BTreeMap<Source, Vec<Placement>>,
    /// The placements on no one thing.
    placements: Vec<Placement>,
    limits: ParticleLimits,
}

impl Particles {
    /// Every kind, in the data's order.
    pub fn kinds(&self) -> &[ParticleKind] {
        &self.kinds
    }

    pub fn kind(&self, id: ParticleKindId) -> &ParticleKind {
        self.kinds.at(id)
    }

    pub fn kind_id(&self, id: &str) -> Option<ParticleKindId> {
        self.kinds.id(id)
    }

    /// The content's masks, in the order of their bits.
    pub fn masks(&self) -> &[ContentMask] {
        &self.masks
    }

    /// The placements on `source`, in the files' order.
    pub fn on(&self, source: Source) -> &[Placement] {
        self.placed.get(&source).map_or(&[], Vec::as_slice)
    }

    /// The placements on no one thing: `field`, `creatures`, and `cast` ones.
    pub fn placements(&self) -> &[Placement] {
        &self.placements
    }

    /// The limits file; without one (content with no particles), the numbers the game shipped
    /// with when the file was made.
    pub fn limits(&self) -> &ParticleLimits {
        &self.limits
    }

    /// The puff of a missile, held to what a placement is: a burst, within the limits.
    pub(super) fn missile_puff(&self) -> Result<ParticleKindId, ContentError> {
        const PUFF: &str = "missile_puff";
        let Some(puff) = self.kind_id(PUFF) else {
            let m = format!("the particle kind `{PUFF}` is missing: the game names it");
            return Err(ContentError::new("data/looks/particles/", m));
        };
        let err = |m: String| ContentError::new(self.kinds.file(puff), m);
        if !self.kind(puff).is_burst() {
            return Err(err(format!(
                "the particle kind `{PUFF}` is a burst (`count`): the game sets it off where a \
                 missile lands"
            )));
        }
        self.check_placed(puff, false).map_err(err)?;
        Ok(puff)
    }
}
