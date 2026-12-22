//! The music (`music/`; docs/design/music.md §3, docs/dev/music.md "The loader"): each piece's
//! score (`<id>.abc`) and its performance (`<id>.toml`), compiled at load, checked against the
//! patches (the sounds of category `music`, `data/sounds/`) and the limits, and packed for the
//! stream. Presentation only: no rule reads it and it is not in the content fingerprint. Integers
//! only: the loader makes no sample.
//!
//! - `load.rs`: the files paired by stem, each piece compiled, checked, and packed, every error
//!   naming its file and line; or taken as packed ahead of the load ([`Prepacked`], the embedded
//!   content's at build time) when the texts it was packed from are the ones loaded.
//! - `file.rs`: a performance file's schema, its `[score]` and `[play]` halves, and their join
//!   by the voices' ids.
//! - `limits.rs`: `limits.toml`, every number under a ceiling in the code.
//! - `cues.rs`: `cues.toml`, which piece plays where, and which a performer plays.
//! - `voices.rs`: the voice check's refusals (a piece's peak against `limits.toml`'s `voices`,
//!   each voice's against its `[[play.voice]].voices`; the check is `ascmearc_music::fit`),
//!   placed at the note.

pub mod cues;
mod file;
mod limits;
mod load;
#[cfg(test)]
mod pieces_tests;
#[cfg(test)]
mod prepack_tests;
#[cfg(test)]
mod score_tests;
#[cfg(test)]
mod tests;
mod voices;
#[cfg(test)]
mod voices_tests;

use std::sync::Arc;

use crate::content::{CreatureId, TerrainId};
pub use cues::{Cue, Performer, Place};
pub use file::PerformanceFile;
pub use limits::MusicLimits;
pub(in crate::content) use load::load;
pub use load::prepack;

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

/// A piece packed ahead of its load ([`prepack`]): by ascmearc-assets' build script, with its
/// `packed-music` feature, for the embedded content (docs/dev/music.md "Packed at build time").
/// The loader takes it in place of compiling the piece when `key` is the hash of the texts it is
/// loading the piece from ([`crate::content::ContentFiles::insert_prepacked`]); a mod's file, or a
/// content directory's, differs, and is compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepacked {
    /// The hash (64-bit FNV-1a) of every text the piece was packed from: its score and
    /// performance, `music/defaults.toml` and `music/limits.toml`, and every file of the sounds'
    /// table (its patches and the mix).
    pub key: u64,
    /// The piece as its load makes it.
    pub piece: MusicPiece,
    /// Its score's warnings ([`Pieces::warnings`]).
    pub warnings: Vec<String>,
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
    performers: Vec<Performer>,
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

    /// The performers' cues (`cues.toml`), in the file's order: each names a piece of
    /// [`Pieces::all`], and once the content is loaded, a creature type and an instrument.
    pub fn performers(&self) -> &[Performer] {
        &self.performers
    }

    /// The cue `creature` performs, and its piece's index in [`Pieces::all`], if it is a
    /// performer's.
    pub fn performed_by(&self, creature: CreatureId) -> Option<(&Performer, usize)> {
        let performer =
            (self.performers.iter()).find(|p| p.ids.is_some_and(|(c, _)| c == creature))?;
        let index = self.pieces.iter().position(|p| p.id == performer.piece)?;
        Some((performer, index))
    }

    /// Each performer's creature type and instrument found among the content's (`creature`
    /// and `terrain` look an id up), once they are loaded. A performer whose creature or
    /// instrument the content does not have (its campaign left out, a mod's world without it,
    /// or a typo) is left unfound, and plays nowhere, with a warning ([`Pieces::warnings`]:
    /// the game logs it, `cargo xtask music --check` fails on it): the cues file is the whole
    /// game's, and a world without the organist loads.
    pub(in crate::content) fn resolve(
        &mut self,
        creature: impl Fn(&str) -> Option<CreatureId>,
        terrain: impl Fn(&str) -> Option<TerrainId>,
    ) {
        for performer in &mut self.performers {
            let (c, t) = (
                creature(&performer.creature),
                terrain(&performer.instrument),
            );
            let who = &performer.creature;
            if c.is_none() {
                self.warnings.push(format!(
                    "music/cues.toml: the performer `{who}` is no creature's id: it plays nowhere"
                ));
            }
            if t.is_none() {
                self.warnings.push(format!(
                    "music/cues.toml: the performer `{who}`'s instrument `{}` is no terrain's \
                     id: it plays nowhere",
                    performer.instrument
                ));
            }
            performer.ids = c.zip(t);
        }
    }

    /// What a piece may ask for (`limits.toml`).
    pub fn limits(&self) -> &MusicLimits {
        &self.limits
    }

    /// The scores' warnings (design §4.1: the deprecated forms, a field letter the standard
    /// does not define; §2.1: a loosely read bar that does not add up), each
    /// `music/<id>.abc:line:column: ...`. A warning never stops a piece; the game writes each to
    /// its log.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}
