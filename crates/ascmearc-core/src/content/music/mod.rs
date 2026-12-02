//! The music (`music/`; docs/design/music.md §3, docs/dev/music.md "The loader"): each piece's
//! score (`<id>.abc`) and its performance (`<id>.toml`), compiled at load, checked against the
//! patches (the sounds of category `music`, `data/sounds/`) and the limits, and packed for the
//! stream. Presentation only: no rule reads it and it is not in the content fingerprint. Integers
//! only: the loader makes no sample.
//!
//! - `load.rs`: the files paired by stem, each piece compiled, checked, and packed, every error
//!   naming its file and line.
//! - `limits.rs`: `limits.toml`, every number under a ceiling in the code.
//! - `cues.rs`: `cues.toml`, which piece plays where.

pub mod cues;
mod limits;
mod load;
#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use cues::{Cue, Place};
pub use limits::MusicLimits;
pub(in crate::content) use load::load;

/// A piece as it loaded: its id (the files' stem) and its packed bytes, what crosses to the
/// audio side (`ascmearc_music::pack`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicPiece {
    /// The files' stem: `rheingold_vorspiel` for `music/rheingold_vorspiel.abc` and `.toml`.
    pub id: String,
    /// The piece packed: its score, its patches, and the numbers it is timed and played with.
    pub packed: Arc<[u8]>,
    /// Bytes of its timed score at any rate (`ascmearc_music::timed_size`).
    pub timed_size: usize,
    /// The most notes that ever sound at once, tails and the loop's turn counted (design §9.4).
    pub peak: u32,
}

/// The content's pieces, in their ids' order, with the limits they were held to, the warnings
/// their scores gave, and the cues. Content with no piece has the numbers the shipped limits
/// hold, and no cue.
#[derive(Clone, Debug, Default)]
pub struct Pieces {
    pieces: Vec<MusicPiece>,
    limits: MusicLimits,
    warnings: Vec<String>,
    cues: Vec<Cue>,
}

impl Pieces {
    /// Every piece, in their ids' order.
    pub fn all(&self) -> &[MusicPiece] {
        &self.pieces
    }

    /// The piece `id`, if the content has one.
    pub fn get(&self, id: &str) -> Option<&MusicPiece> {
        self.pieces.iter().find(|piece| piece.id == id)
    }

    /// The cues (`cues.toml`), in the file's order: each names a piece of [`Pieces::all`].
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// The piece that plays in `place`, and its index in [`Pieces::all`], if a cue names one.
    pub fn cue(&self, place: Place) -> Option<(usize, &MusicPiece)> {
        let cue = self.cues.iter().find(|cue| cue.place == place)?;
        let index = self.pieces.iter().position(|p| p.id == cue.piece)?;
        Some((index, &self.pieces[index]))
    }

    /// What a piece may ask for (`limits.toml`).
    pub fn limits(&self) -> &MusicLimits {
        &self.limits
    }

    /// The scores' warnings (design §4.1: the deprecated forms, a field letter the standard
    /// does not define), each `music/<id>.abc:line:column: ...`. A warning never stops a piece;
    /// the game writes each to its log.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}
