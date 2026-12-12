//! Loading `music/` (docs/design/music.md §3.2, §9.4): the scores and their performance files,
//! paired by stem, with `limits.toml` and `defaults.toml` beside them. Each piece is compiled
//! from its file's `[score]` (the score crate's `compile_piece`), its `[play]` joined to the
//! score by the voices' ids (`file.rs`), packed (`ascmearc_music::pack`, which finds each
//! voice's patch among the sounds and counts its voices) with the mix's `[music]` numbers and
//! `limits.toml`'s `voices`, each refusal placed in its file (`voices.rs` for the count's),
//! and its timed score's size held to the limits (`PackedPiece::timed_size`); then the cues
//! (`cues.toml`) are read and each piece they name found, and the pieces they name held to
//! `music_kib` together. Every error names its file, and its line where it has one. A mod
//! replaces a file whole.
//!
//! A piece packed ahead of the load ([`Prepacked`]: the embedded content's, by ascmearc-assets'
//! build script, through [`prepack`], this same code) is taken as it is when the hash of the
//! texts it was packed from is that of the texts loaded; any other (a mod's file, a content
//! directory's) is compiled here.

use super::file::PerformanceFile;
use super::{MusicLimits, MusicPiece, Pieces, Prepacked, cues, voices};
use crate::content::sound::Sounds;
use crate::content::{ContentError, ContentFiles};
use ascmearc_music::{PackedPiece, PlaybackLimits, Refusal, pack};
use ascmearc_score::diagnostic::{Diagnostic, Origin};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::Defaults;
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_synth::validate_patch;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The folder, with its slash.
const DIR: &str = "music/";
pub(super) const LIMITS: &str = "music/limits.toml";
pub(super) const DEFAULTS: &str = "music/defaults.toml";
pub(super) const CUES: &str = "music/cues.toml";
/// The stems that name the folder's own files, never a piece: `README.toml` (for authors,
/// never read), `cues.toml` (which piece plays where, design §12.1), and the two above.
const NOT_PIECES: [&str; 4] = ["README", "cues", "defaults", "limits"];

/// A piece's two files, as found.
#[derive(Default)]
struct Pair<'a> {
    score: Option<(&'a str, &'a str)>,
    performance: Option<(&'a str, &'a str)>,
}

/// Loads, compiles, checks, and packs the pieces against `sounds`' patches. Content with no
/// piece loads with the numbers of the shipped limits; content with a piece must have both
/// `limits.toml` and `defaults.toml`. Every patch is checked as one, whether a piece names it
/// or not.
pub(in crate::content) fn load(
    files: &ContentFiles,
    sounds: &Sounds,
) -> Result<Pieces, ContentError> {
    load_packed(files, sounds).map(|(pieces, _)| pieces)
}

/// Loads the sounds and the music of `files` as [`load`] does, every check made, and gives each
/// piece as packed with the hash of its texts: what ascmearc-assets' build script embeds with
/// its `packed-music` feature, its error the build's.
pub fn prepack(files: &ContentFiles) -> Result<Vec<Prepacked>, ContentError> {
    let sounds = crate::content::sound::load(files)?;
    load_packed(files, &sounds).map(|(_, packed)| packed)
}

/// [`load`], with each piece as [`Prepacked`].
fn load_packed(
    files: &ContentFiles,
    sounds: &Sounds,
) -> Result<(Pieces, Vec<Prepacked>), ContentError> {
    let (mut limits, mut defaults, mut cue_file) = (None, None, None);
    let mut limits_text = "";
    let mut pairs: BTreeMap<&str, Pair> = BTreeMap::new();
    for (path, text) in files.under(DIR) {
        let name = &path[DIR.len()..];
        if name.contains('/') {
            return Err(ContentError::new(
                path,
                "the music folder holds no folders: a piece is `music/<id>.abc` and \
                 `music/<id>.toml`",
            ));
        }
        let (stem, abc) = match (name.strip_suffix(".toml"), name.strip_suffix(".abc")) {
            (Some(stem), _) => (stem, false),
            (None, Some(stem)) => (stem, true),
            // The walk takes no other file.
            (None, None) => continue,
        };
        files.mark([path]);
        match (stem, abc) {
            ("limits", false) => {
                limits = Some(MusicLimits::from_toml(text).map_err(blame(path))?);
                limits_text = text;
            }
            ("defaults", false) => defaults = Some((path, text)),
            ("cues", false) => cue_file = Some(cues::read(text).map_err(blame(path))?),
            // Not read: `README.toml` is for authors.
            ("README", false) => {}
            (stem, true) if NOT_PIECES.contains(&stem) => {
                return Err(ContentError::new(
                    path,
                    format!("`{stem}` names one of the music folder's own files, not a piece"),
                ));
            }
            (stem, true) => pairs.entry(stem).or_default().score = Some((path, text)),
            (stem, false) => pairs.entry(stem).or_default().performance = Some((path, text)),
        }
    }
    let limits = match (limits, pairs.values().find_map(|p| p.score)) {
        (Some(limits), _) => limits,
        (None, Some((path, _))) => {
            return Err(ContentError::new(
                path,
                format!("pieces are checked against {LIMITS}, and it is missing"),
            ));
        }
        (None, None) => MusicLimits::default(),
    };
    for patch in sounds.patches() {
        validate_patch(patch, &limits.patch()).map_err(|e| {
            let file = sounds.patch_file(&patch.id).unwrap_or("data/sounds/");
            ContentError::new(file, format!("patch `{}`: {e}", patch.id))
        })?;
    }
    let mut table = Pieces {
        limits,
        ..Pieces::default()
    };
    let (cue_list, performers) = cue_file.unwrap_or_default();
    // Each cue's piece, as the place or the performer that names it.
    let named = (cue_list.iter())
        .map(|cue| (format!("the place `{}`", cues::name(cue.place)), &cue.piece))
        .chain((performers.iter()).map(|p| (format!("the performer `{}`", p.creature), &p.piece)));
    let named: Vec<(String, &String)> = named.collect();
    if pairs.is_empty() {
        if let Some((who, piece)) = named.first() {
            return Err(no_piece(who, piece));
        }
        return Ok((table, Vec::new()));
    }
    let Some((defaults_path, defaults_text)) = defaults else {
        let path = pairs.values().find_map(|p| p.score.or(p.performance));
        return Err(ContentError::new(
            path.map_or(DIR, |(p, _)| p),
            format!("pieces are performed from {DEFAULTS}, and it is missing"),
        ));
    };
    let parsed: Defaults = toml::from_str(defaults_text).map_err(toml_error(defaults_path))?;
    // The texts every piece is packed from: the sounds' table, and the music's two files.
    let mut shared = Key::new();
    for (path, text) in files.table_unread("sounds") {
        shared.feed(path).feed(text);
    }
    shared.feed(LIMITS).feed(limits_text);
    shared.feed(defaults_path).feed(defaults_text);
    let mut packed = Vec::new();
    for (id, pair) in pairs {
        let piece = match (pair.score, pair.performance) {
            (Some(score), Some(performance)) => Piece {
                id,
                score,
                performance,
                defaults: (defaults_path, defaults_text),
            },
            (Some((path, _)), None) => {
                return Err(ContentError::new(
                    path,
                    format!("the score has no performance file: write {DIR}{id}.toml beside it"),
                ));
            }
            (None, Some((path, _))) => {
                return Err(ContentError::new(
                    path,
                    format!("the performance has no score: {DIR}{id}.abc is missing"),
                ));
            }
            (None, None) => continue,
        };
        let mut key = shared.clone();
        key.feed(piece.score.0).feed(piece.score.1);
        key.feed(piece.performance.0).feed(piece.performance.1);
        let key = key.0;
        // Packed ahead from these very texts (the embedded content's): taken as it is.
        if let Some(ahead) = files.prepacked(id, key) {
            packed.push(ahead.clone());
            continue;
        }
        let (loaded, warnings) = piece.load(&parsed, sounds, &limits)?;
        packed.push(Prepacked {
            key,
            piece: loaded,
            warnings,
        });
    }
    for one in &packed {
        table.warnings.extend(one.warnings.iter().cloned());
        table.pieces.push(one.piece.clone());
    }
    // Every cue's piece is there; the pieces cued are what the audio side may hold at once.
    let mut cued: Vec<&MusicPiece> = Vec::new();
    for (who, id) in &named {
        let piece = (table.pieces.iter())
            .find(|p| &&p.id == id)
            .ok_or_else(|| no_piece(who, id))?;
        if !cued.iter().any(|p| p.id == piece.id) {
            cued.push(piece);
        }
    }
    let total: usize = cued.iter().map(|p| p.timed_size).sum();
    let most = u64::from(limits.music_kib) * 1024;
    if total as u64 > most {
        return Err(ContentError::new(
            LIMITS,
            format!(
                "the cued pieces' timed scores are {} KiB together: the limit `music_kib` is {}",
                kib(total),
                limits.music_kib
            ),
        ));
    }
    table.cues = cue_list;
    table.performers = performers;
    Ok((table, packed))
}

/// A 64-bit FNV-1a hash of texts, each fed with its length first, so no two runs of texts
/// hash as one.
#[derive(Clone)]
struct Key(u64);

impl Key {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn feed(&mut self, text: &str) -> &mut Self {
        let length = (text.len() as u64).to_le_bytes();
        for &b in length.iter().chain(text.as_bytes()) {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self
    }
}

/// A cue whose piece is not in the folder: `who` is its place or its performer.
fn no_piece(who: &str, piece: &str) -> ContentError {
    ContentError::new(
        CUES,
        format!("{who} names the piece `{piece}`, and there is no {DIR}{piece}.abc"),
    )
}

/// One piece's files: each `(path, text)`.
struct Piece<'a> {
    id: &'a str,
    score: (&'a str, &'a str),
    performance: (&'a str, &'a str),
    defaults: (&'a str, &'a str),
}

impl Piece<'_> {
    /// Compiles, checks, and packs the piece; with its score's warnings, each with its file.
    fn load(
        &self,
        defaults: &Defaults,
        sounds: &Sounds,
        limits: &MusicLimits,
    ) -> Result<(MusicPiece, Vec<String>), ContentError> {
        let (score_path, score_text) = self.score;
        let (perf_path, perf_text) = self.performance;
        let file: PerformanceFile = toml::from_str(perf_text).map_err(toml_error(perf_path))?;
        let sources = Sources::new(score_text, perf_text, self.defaults.1);
        let mut bounds = Limits::DEFAULT;
        bounds.bars = limits.bars;
        bounds.notes = limits.notes;
        let compiled = compile_piece(&sources, file.score.get_ref(), defaults, &bounds)
            .map_err(|e| self.placed(e.first()))?;
        let score = &compiled.score;
        file.join(score, &sources).map_err(|e| self.placed(&e))?;
        if score.channels.len() > limits.channels as usize {
            return Err(ContentError::new(
                score_path,
                format!(
                    "the score has {} voices: the limit `channels` is {}",
                    score.channels.len(),
                    limits.channels
                ),
            ));
        }
        let mix = sounds.mix();
        let playback = PlaybackLimits {
            voices: limits.voices,
            budget: mix.music.budget,
            least_rate: mix.music.least_rate,
            steal_fade: mix.voices.steal_fade,
            reference: mix.music.reference,
            // A patch's level is measured over the longest window a sound's loudness is.
            window: mix.loudness.window[1],
            quality: mix.music.quality,
            players: mix.music.players.players(),
            // Given to a piece whose `[play]` asks for it.
            hall: mix.music.hall.map(|hall| hall.reverb()),
        };
        let packed = pack(score, file.play.get_ref(), sounds.patches(), &playback)
            .map_err(|r| self.refused(&r, &compiled, &file, &sources, sounds))?;
        // Read once, for the peak and the timed score's size (`pack` read it back to check it).
        let read = PackedPiece::read(&packed)
            .map_err(|e| ContentError::new(score_path, format!("cannot be read back: {e}")))?;
        let (peak, size) = (read.peak, read.timed_size());
        if size as u64 > u64::from(limits.piece_kib) * 1024 {
            return Err(ContentError::new(
                score_path,
                format!(
                    "its timed score is {} KiB: the limit `piece_kib` is {}",
                    kib(size),
                    limits.piece_kib
                ),
            ));
        }
        let warnings = (compiled.report.warnings.iter())
            .map(|w| format!("{score_path}:{w}"))
            .collect();
        let piece = MusicPiece {
            id: self.id.to_string(),
            packed: Arc::from(packed),
            timed_size: size,
            peak,
        };
        Ok((piece, warnings))
    }

    /// The pack's refusal, placed: the voice count's at its note, loop, or `voices`
    /// (`voices.rs`), a patch at its `patch`, the hall at its `hall`.
    fn refused(
        &self,
        refusal: &Refusal,
        compiled: &ascmearc_score::report::Compiled,
        file: &PerformanceFile,
        sources: &Sources<'_>,
        sounds: &Sounds,
    ) -> ContentError {
        if let Some(d) = voices::place(refusal, compiled, file, sources) {
            return self.placed(&d);
        }
        let (perf_path, perf_text) = self.performance;
        let play = file.play.get_ref();
        match refusal {
            Refusal::NoPatch { voice } | Refusal::NotAPatch { voice, .. } => {
                let entry = play.voice[*voice].get_ref();
                let (id, patch) = (entry.id.get_ref(), entry.patch.get_ref());
                let why = match refusal {
                    Refusal::NotAPatch { why, .. } => {
                        format!("voice {id}: `{patch}` is not a patch: {why}")
                    }
                    _ if sounds.get(patch).is_some() => format!(
                        "voice {id}: the sound `{patch}` is not a patch: a patch is a sound of \
                         category \"music\""
                    ),
                    _ => format!(
                        "voice {id}: no patch is named `{patch}` (a sound of category \"music\" \
                         in data/sounds/)"
                    ),
                };
                at_offset(perf_path, perf_text, entry.patch.span().start, why)
            }
            Refusal::NoHall => {
                let at = play.hall.as_ref().map_or(0, |h| h.span().start);
                let why = "`hall = true`, and the mix (data/sounds/mix.toml) has no \
                           `[music.hall]`";
                at_offset(perf_path, perf_text, at, why.into())
            }
            other => ContentError::new(self.score.0, format!("cannot be packed: {other}")),
        }
    }

    /// The compile's first error, in the file it names.
    fn placed(&self, error: &Diagnostic) -> ContentError {
        let file = match error.origin() {
            Origin::Performance => self.performance.0,
            Origin::Defaults => self.defaults.0,
            _ => self.score.0,
        };
        ContentError::new(file, error.to_string())
    }
}

/// An error at byte `offset` of `text`, as `line:column: message` (columns in characters).
fn at_offset(path: &str, text: &str, offset: usize, message: String) -> ContentError {
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    ContentError::new(path, format!("{line}:{column}: {message}"))
}

fn blame(path: &str) -> impl Fn(String) -> ContentError + '_ {
    move |message| ContentError::new(path, message)
}

fn toml_error(path: &str) -> impl Fn(toml::de::Error) -> ContentError + '_ {
    move |e| ContentError::new(path, e.to_string())
}

/// Bytes as KiB, rounded up.
fn kib(bytes: usize) -> usize {
    bytes.div_ceil(1024)
}
