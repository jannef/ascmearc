//! The music (`music/`; docs/design/music.md §3, docs/dev/music.md "The loader"): each piece's
//! score (`<id>.abc`) and its performance (`<id>.toml`), compiled at load, checked against the
//! patches (the sounds of category `music`, `data/sounds/`) and the limits, and packed for the
//! stream. Integers only: the loader makes no sample.
//!
//! - `load.rs`: the files paired by stem, each piece compiled, checked, and packed, every error
//!   naming its file and line; or taken as packed ahead of the load ([`Prepacked`], the embedded
//!   content's at build time) when the texts it was packed from are the ones loaded.
//! - `file.rs`: a performance file's schema, its `[score]` and `[play]` halves, and their join
//!   by the voices' ids.
//! - `limits.rs`: `limits.toml`, every number under a ceiling in the code.
//! - `cues.rs`: `cues.toml`, which piece plays where, and which a performer plays.
//! - `seams.rs`: `seams.toml`, where one piece runs on into another, and pieces joined.
//! - `voices.rs`: the voice check's refusals (a piece's peak against `limits.toml`'s `voices`,
//!   each voice's against its `[[play.voice]].voices`; the check is `ascmearc_music::fit`),
//!   placed at the note.

#[cfg(test)]
mod asked_tests;
pub mod cues;
mod file;
mod limits;
mod load;
mod orchestra;
#[cfg(test)]
mod pieces_tests;
#[cfg(test)]
mod prepack_tests;
#[cfg(test)]
mod score_tests;
mod seams;
#[cfg(test)]
mod tests;
mod voices;
#[cfg(test)]
mod voices_tests;

use std::sync::Arc;

pub use cues::{Cue, Performer, Place};
pub use file::PerformanceFile;
pub use limits::MusicLimits;
pub use load::{pack_for_game, prepack};
pub use orchestra::Orchestra;

/// A piece as it loaded: its id (the files' stem) and its packed bytes, what crosses to the
/// audio side (`ascmearc_music::pack`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicPiece {
    /// The files' stem: `rheingold_vorspiel` for `music/rheingold_vorspiel.abc` and `.toml`; a
    /// programme's, its pieces' with `+` between them.
    pub id: String,
    /// The piece packed: its score, its patches, and the numbers it is timed and played with. A programme's
    /// scenes, bound ([`ascmearc_music::bind`]).
    pub packed: Arc<[u8]>,
    /// The same with its networks' voices, if it has any: in `packed` their patches play them.
    pub sung: Option<Arc<[u8]>>,
    /// Bytes of its timed score at any rate (`ascmearc_music::timed_size`), the larger of the two. Of a
    /// programme two scenes are held at once: this and its peak are of the two that have most.
    pub timed_size: usize,
    /// The most notes that ever sound at once, tails and the loop's turn counted (design §9.4).
    pub peak: u32,
    /// Milliseconds before its loop, and of one time round it (`PackedPiece::length`).
    pub length: (u64, u64),
    /// Its scenes: one, but of a programme.
    pub scenes: Vec<SceneOf>,
}

/// What the loader knows of a scene of a [`MusicPiece`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneOf {
    /// The `V:` id of each channel, in the channels' order.
    pub voices: Vec<String>,
    /// Milliseconds from its beginning to the next one's.
    pub length: u64,
}

/// A piece packed ahead of its load ([`prepack`]): by ascmearc-assets' build script, with its
/// `packed-music` feature, for the embedded content (docs/dev/music.md "Packed at build time").
/// The loader takes it in place of compiling the piece when `key` is the hash of the texts it is
/// loading the piece from ([`Pieces::load`]); a mod's file, or a content directory's, differs, and
/// is compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepacked {
    /// The hash (64-bit FNV-1a) of every text the piece was packed from: its score and
    /// performance, `music/defaults.toml`, `music/limits.toml` and `music/orchestra.toml`, and every file of the sounds'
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
    /// [`Pieces::all`].
    pub fn performers(&self) -> &[Performer] {
        &self.performers
    }

    /// The index in [`Pieces::all`] of the piece the creature type `creature` performs, if a cue
    /// names one.
    pub fn performed_by(&self, creature: &str) -> Option<usize> {
        let performer = self.performers.iter().find(|p| p.creature == creature)?;
        self.pieces.iter().position(|p| p.id == performer.piece)
    }

    /// The troupe that performs `piece`, in the order of its parts; empty where one plays it alone.
    pub fn troupe(&self, piece: &MusicPiece) -> Vec<&Performer> {
        let all = self.performers.iter();
        all.filter(|p| p.piece == piece.id && !p.voices.is_empty())
            .collect()
    }

    /// Whether the piece `id` is there for a troupe's programme alone: no level plays it by itself, and so `music_kib`
    /// doesn't count it a second time.
    pub fn scene_of_a_troupe(&self, id: &str) -> bool {
        let mut cued = (self.cues.iter().map(|cue| &cue.piece))
            .chain(self.performers.iter().map(|p| &p.piece));
        let mut troupes = self.performers.iter().filter(|p| !p.voices.is_empty());
        troupes.any(|p| p.piece.split('+').any(|scene| scene == id))
            && cued.all(|piece| piece != id)
    }

    /// Whether the piece `id` is a troupe's, whole or a scene of it, and no level may name it.
    pub fn is_a_troupes(&self, id: &str) -> bool {
        let mut troupes = self.performers.iter().filter(|p| !p.voices.is_empty());
        self.scene_of_a_troupe(id) || troupes.any(|p| p.piece == id)
    }

    /// Whose each voice of `piece` is, a troupe's part to every channel of every scene
    /// ([`ascmearc_music::Reel::part`]); no scene where nobody shares it.
    pub fn shares(&self, piece: &MusicPiece) -> Vec<Vec<u8>> {
        let troupe = self.troupe(piece);
        if troupe.is_empty() {
            return Vec::new();
        }
        let whose = |voice| troupe.iter().position(|p| p.voices.contains(voice));
        (piece.scenes.iter())
            .map(|scene| {
                let voices = scene.voices.iter();
                voices.map(|v| whose(v).unwrap_or(0) as u8).collect()
            })
            .collect()
    }

    /// Warns ([`Pieces::warnings`]: the game logs it, `cargo xtask music --check` fails on it)
    /// of each cue whose creature type makes no music in this content, by `performs`: a typo, or
    /// the performer's campaign left out. The cues file is the whole game's, so a world without
    /// the organist loads.
    pub fn check_performers(&mut self, performs: impl Fn(&str) -> bool) {
        for Performer { creature, .. } in &self.performers {
            if !performs(creature) {
                self.warnings.push(format!(
                    "music/cues.toml: `{creature}` is no creature that `performs`: its cue plays \
                     nowhere"
                ));
            }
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
