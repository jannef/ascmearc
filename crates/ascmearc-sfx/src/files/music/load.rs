//! Loading `music/` (docs/design/music.md §3.2, §9.4): the scores and their performance files,
//! paired by stem, with `limits.toml`, `defaults.toml`, and `orchestra.toml` beside them. Each piece is compiled
//! from its file's `[score]` (the score crate's `compile_piece`), its `[play]` joined to the
//! score by the voices' ids (`file.rs`), packed (`ascmearc_music::pack`, which finds each
//! voice's patch among the sounds and counts its voices) with the mix's `[music]` numbers and
//! `limits.toml`'s `voices`, each refusal placed in its file (`voices.rs` for the count's),
//! and its timed score's size held to the limits (`PackedPiece::timed_size`); then the cues
//! (`cues.toml`) are read and each piece they name found, the programmes among them made
//! (`seams.rs`), and all the pieces held to `music_kib` together. Every error names its file, and
//! its line where it has one. A mod replaces a file whole.
//!
//! A piece packed ahead of the load ([`Prepacked`]: the embedded content's, by ascmearc-assets'
//! build script, through [`prepack`], this same code) is taken as it is when the hash of the
//! texts it was packed from is that of the texts loaded; any other (a mod's file, a content
//! directory's) is compiled here.

use super::super::{Refused, Sounds, TextHash};
use super::file::PerformanceFile;
use super::seams::{self, Link, SeamForm};
use super::{MusicLimits, MusicPiece, Orchestra, Pieces, Prepacked, SceneOf, cues, voices};
use ascmearc_music::{PackedPiece, Playback, PlaybackLimits, Refusal, pack_sung};
use ascmearc_score::diagnostic::{Diagnostic, Origin};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, VoiceList};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_synth::validate_patch;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The folder, with its slash.
const DIR: &str = "music/";
pub(super) const LIMITS: &str = "music/limits.toml";
pub(super) const DEFAULTS: &str = "music/defaults.toml";
pub(super) const CUES: &str = "music/cues.toml";
const ORCHESTRA: &str = "music/orchestra.toml";
const SEAMS: &str = "music/seams.toml";
/// The stems that name the folder's own files, never a piece: `README.toml` (for authors,
/// never read), `cues.toml` (which piece plays where, design §12.1), and the others above.
const NOT_PIECES: [&str; 6] = ["README", "cues", "defaults", "limits", "orchestra", "seams"];

/// A piece's two files, as found.
#[derive(Default)]
struct Pair<'a> {
    score: Option<(&'a str, &'a str)>,
    performance: Option<(&'a str, &'a str)>,
}

impl Pieces {
    /// Loads, compiles, checks, and packs the pieces of `files`, the `music/` folder's as
    /// `(path, text)`, against the patches of `sounds`; a piece of `ahead` packed from the same
    /// texts is taken as it is. With no piece they are the numbers of the shipped limits; with
    /// one both `limits.toml` and `defaults.toml` must be there. Every patch is checked as one,
    /// whether a piece names it or not.
    pub fn load<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
        sounds: &Sounds,
        ahead: &[Prepacked],
    ) -> Result<Pieces, Refused> {
        load_packed(files, sounds, ahead).map(|(pieces, _)| pieces)
    }
}

/// Loads the music as [`Pieces::load`] does, every check made, and gives each piece as packed
/// with the hash of its texts: what ascmearc-assets' build script embeds with its `packed-music`
/// feature, its error the build's.
pub fn prepack<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
    sounds: &Sounds,
) -> Result<Vec<Prepacked>, Refused> {
    load_packed(files, sounds, &[]).map(|(_, packed)| packed)
}

/// [`Pieces::load`], with each piece as [`Prepacked`].
fn load_packed<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
    sounds: &Sounds,
    ahead: &[Prepacked],
) -> Result<(Pieces, Vec<Prepacked>), Refused> {
    let (mut limits, mut defaults, mut cue_file) = (None, None, None);
    let mut limits_text = "";
    let (mut seams, mut seams_text) = (Vec::new(), "");
    let (mut orchestra, mut orchestra_text) = (Orchestra::default(), "");
    let mut pairs: BTreeMap<&str, Pair> = BTreeMap::new();
    for (path, text) in files {
        let name = path.strip_prefix(DIR).unwrap_or(path);
        if name.contains('/') {
            return Err(Refused::new(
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
        match (stem, abc) {
            ("limits", false) => {
                limits = Some(MusicLimits::from_toml(text).map_err(blame(path))?);
                limits_text = text;
            }
            ("defaults", false) => defaults = Some((path, text)),
            ("cues", false) => cue_file = Some(cues::read(text).map_err(blame(path))?),
            ("seams", false) => {
                seams = seams::read(text).map_err(blame(path))?;
                seams_text = text;
            }
            ("orchestra", false) => {
                orchestra = Orchestra::read(text).map_err(toml_error(path))?;
                orchestra_text = text;
            }
            // Not read: `README.toml` is for authors.
            ("README", false) => {}
            (stem, true) if NOT_PIECES.contains(&stem) => {
                return Err(Refused::new(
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
            return Err(Refused::new(
                path,
                format!("pieces are checked against {LIMITS}, and it is missing"),
            ));
        }
        (None, None) => MusicLimits::default(),
    };
    for patch in sounds.patches() {
        validate_patch(patch, &limits.patch()).map_err(|e| {
            let file = sounds.patch_file(&patch.id).unwrap_or("data/sounds/");
            Refused::new(file, format!("patch `{}`: {e}", patch.id))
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
        return Err(Refused::new(
            path.map_or(DIR, |(p, _)| p),
            format!("pieces are performed from {DEFAULTS}, and it is missing"),
        ));
    };
    let parsed: Defaults = toml::from_str(defaults_text).map_err(toml_error(defaults_path))?;
    // The texts every piece is packed from: the sounds' table, and the music's three files.
    let mut shared = sounds.texts.clone();
    shared.feed(LIMITS).feed(limits_text);
    shared.feed(defaults_path).feed(defaults_text);
    shared.feed(ORCHESTRA).feed(orchestra_text);
    let mut pieces: BTreeMap<&str, Piece> = BTreeMap::new();
    for (id, pair) in pairs {
        let piece = match (pair.score, pair.performance) {
            (Some(score), Some(performance)) => Piece {
                id,
                score,
                performance,
                defaults: (defaults_path, defaults_text),
                orchestra: &orchestra,
            },
            (Some((path, _)), None) => {
                return Err(Refused::new(
                    path,
                    format!("the score has no performance file: write {DIR}{id}.toml beside it"),
                ));
            }
            (None, Some((path, _))) => {
                return Err(Refused::new(
                    path,
                    format!("the performance has no score: {DIR}{id}.abc is missing"),
                ));
            }
            (None, None) => continue,
        };
        pieces.insert(id, piece);
    }
    let mut packed = Vec::new();
    for (id, piece) in &pieces {
        let mut key = shared.clone();
        piece.feed(&mut key);
        // Packed ahead from these very texts (the embedded content's): taken as it is.
        packed.push(match ahead_of(ahead, id, key.0) {
            Some(ahead) => ahead,
            None => {
                let (loaded, warnings) = piece.load(&parsed, sounds, &limits)?;
                Prepacked {
                    key: key.0,
                    piece: loaded,
                    warnings,
                }
            }
        });
    }
    // The programmes: the cues' pieces joined.
    for (who, id) in named.iter().filter(|(_, id)| id.contains('+')) {
        if packed.iter().any(|p| p.piece.id == **id) {
            continue;
        }
        let parts = (id.split('+'))
            .map(|part| pieces.get(part).ok_or_else(|| no_piece(who, part)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut key = shared.clone();
        key.feed(SEAMS).feed(seams_text);
        for part in &parts {
            part.feed(&mut key);
        }
        packed.push(match ahead_of(ahead, id, key.0) {
            Some(ahead) => ahead,
            None => Prepacked {
                key: key.0,
                piece: programme(id, &parts, &seams, &parsed, sounds, &limits)?,
                warnings: Vec::new(),
            },
        });
    }
    packed.sort_by(|a, b| a.piece.id.cmp(&b.piece.id));
    for one in &packed {
        table.warnings.extend(one.warnings.iter().cloned());
        table.pieces.push(one.piece.clone());
    }
    for (who, id) in &named {
        if !table.pieces.iter().any(|p| &&p.id == id) {
            return Err(no_piece(who, id));
        }
    }
    for piece in &table.pieces {
        cues::voices(&performers, piece).map_err(blame(CUES))?;
        let shared = performers
            .iter()
            .any(|p| p.piece == piece.id && !p.voices.is_empty());
        if let Some(cue) = (cue_list.iter()).find(|cue| shared && cue.piece == piece.id) {
            let place = cues::name(cue.place);
            let why = format!(
                "`{}` is a troupe's: the place `{place}` cannot play it",
                piece.id
            );
            return Err(Refused::new(CUES, why));
        }
    }
    table.cues = cue_list;
    table.performers = performers;
    // The audio side may come to hold them all: a level names any but a troupe's scene, and none is let go in a run.
    let held = table
        .pieces
        .iter()
        .filter(|p| !table.scene_of_a_troupe(&p.id));
    let total: usize = held.map(|p| p.timed_size).sum();
    let most = u64::from(limits.music_kib) * 1024;
    if total as u64 > most {
        return Err(Refused::new(
            LIMITS,
            format!(
                "the pieces' timed scores are {} KiB together: the limit `music_kib` is {}",
                kib(total),
                limits.music_kib
            ),
        ));
    }
    Ok((table, packed))
}

/// A cue whose piece is not in the folder: `who` is its place or its performer.
fn no_piece(who: &str, piece: &str) -> Refused {
    Refused::new(
        CUES,
        format!("{who} names the piece `{piece}`, and there is no {DIR}{piece}.abc"),
    )
}

/// The piece `id` packed ahead from the texts `key` is the hash of.
fn ahead_of(ahead: &[Prepacked], id: &str, key: u64) -> Option<Prepacked> {
    (ahead.iter())
        .find(|p| p.key == key && p.piece.id == id)
        .cloned()
}

/// The pieces `parts` as the programme `id`: each a scene, packed with what comes over its lines.
fn programme(
    id: &str,
    parts: &[&Piece],
    seams: &[SeamForm],
    defaults: &Defaults,
    sounds: &Sounds,
    limits: &MusicLimits,
) -> Result<MusicPiece, Refused> {
    let wrong = |why| Refused::new(SEAMS, why);
    let seam = |k: usize| {
        let (from, into) = (parts[k].id, parts[(k + 1) % parts.len()].id);
        let seam = (seams.iter()).find(|s| (&*s.from, &*s.into) == (from, into));
        let missing = || wrong(format!("`{from}` into `{into}`: there is no such seam"));
        seam.ok_or_else(missing)
    };
    let last = parts.len() - 1;
    let mut chain = Vec::new();
    for (k, part) in parts.iter().enumerate() {
        // The last may lead back without a seam, after its own rest.
        let seam = if k < last {
            Some(seam(k)?)
        } else {
            seam(k).ok()
        };
        let (file, compiled) = part.compile(defaults, limits, seam.is_some())?;
        chain.push(Link {
            file,
            compiled,
            seam,
        });
    }
    let mut made = Vec::new();
    for (k, part) in parts.iter().enumerate() {
        let (score, play) = seams::scene(&chain, k).map_err(wrong)?;
        let refused = |r: &Refusal| wrong(format!("`{id}`: {r}"));
        made.push(pack_piece(
            part.id,
            SEAMS,
            (&score, &play),
            sounds,
            limits,
            refused,
        )?);
    }
    // Two of them are held at once.
    let two = |of: fn(&MusicPiece) -> usize| {
        let next = made.iter().cycle().skip(1);
        let sums = made.iter().zip(next).map(|(one, next)| of(one) + of(next));
        sums.max().unwrap_or(0)
    };
    let bind = |of: fn(&MusicPiece) -> &Arc<[u8]>| -> Arc<[u8]> {
        let scenes: Vec<&[u8]> = made.iter().map(|scene| &**of(scene)).collect();
        Arc::from(ascmearc_music::bind(&scenes))
    };
    let sung = (made.iter().any(|scene| scene.sung.is_some()))
        .then(|| bind(|scene| scene.sung.as_ref().unwrap_or(&scene.packed)));
    Ok(MusicPiece {
        id: id.to_string(),
        packed: bind(|scene| &scene.packed),
        sung,
        timed_size: two(|scene| scene.timed_size),
        peak: two(|scene| scene.peak as usize) as u32,
        length: (0, made.iter().map(|scene| scene.length.0).sum()),
        scenes: made.into_iter().flat_map(|scene| scene.scenes).collect(),
    })
}

/// `score` packed as the game packs it, played as `play` says: on the patches of `sounds`, its words
/// read by their alphabet, with the mix's `[music]` numbers and the `voices` of `limits`.
pub fn pack_for_game(
    score: &Score,
    play: &Playback,
    sounds: &Sounds,
    limits: &MusicLimits,
) -> Result<Vec<u8>, Refusal> {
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
    pack_sung(
        score,
        play,
        sounds.patches(),
        &playback,
        &sounds.ipa,
        &sounds.tones,
    )
}

/// `score` packed as the piece `id`, held to the limits; a refusal of its own names `path`.
fn pack_piece(
    id: &str,
    path: &str,
    (score, play): (&Score, &Playback),
    sounds: &Sounds,
    limits: &MusicLimits,
    refused: impl FnOnce(&Refusal) -> Refused,
) -> Result<MusicPiece, Refused> {
    let patches = play.by_patches();
    let pack = |play| pack_for_game(score, play, sounds, limits);
    let both = pack(patches.as_ref().unwrap_or(play)).and_then(|packed| {
        let sung = patches.is_some().then(|| pack(play)).transpose()?;
        Ok((packed, sung))
    });
    let (packed, sung) = both.map_err(|r| refused(&r))?;
    // Read once, for the peak and the timed score's size (`pack` read it back to check it).
    let read = PackedPiece::read(&packed)
        .map_err(|e| Refused::new(path, format!("cannot be read back: {e}")))?;
    let (peak, size) = (read.peak, read.timed_size());
    let beside = (sung.as_ref()).map_or(Ok(0), |sung| ascmearc_music::timed_size(sung));
    let beside = beside.map_err(|e| Refused::new(path, e.to_string()))?;
    let size = size.max(beside);
    if size as u64 > u64::from(limits.piece_kib) * 1024 {
        return Err(Refused::new(
            path,
            format!(
                "the timed score of `{id}` is {} KiB: the limit `piece_kib` is {}",
                kib(size),
                limits.piece_kib
            ),
        ));
    }
    let length = (read.length()).map_err(|e| Refused::new(path, format!("its length: {e}")))?;
    Ok(MusicPiece {
        id: id.to_string(),
        packed: Arc::from(packed),
        sung: sung.map(Arc::from),
        timed_size: size,
        peak,
        length,
        scenes: vec![SceneOf {
            voices: score.channels.iter().map(|c| c.id.clone()).collect(),
            length: length.0 + length.1,
        }],
    })
}

/// One piece's files: each `(path, text)`.
struct Piece<'a> {
    id: &'a str,
    score: (&'a str, &'a str),
    performance: (&'a str, &'a str),
    defaults: (&'a str, &'a str),
    orchestra: &'a Orchestra,
}

impl Piece<'_> {
    /// Feeds its texts to a hash.
    fn feed(&self, key: &mut TextHash) {
        key.feed(self.score.0).feed(self.score.1);
        key.feed(self.performance.0).feed(self.performance.1);
    }

    /// Its performance read and its score compiled: as it loops, or as it runs on into another.
    fn compile(
        &self,
        defaults: &Defaults,
        limits: &MusicLimits,
        onward: bool,
    ) -> Result<(PerformanceFile, Compiled), Refused> {
        let (path, text) = self.performance;
        let mut file = (self.orchestra.perform(text)).map_err(toml_error(path))?;
        let sources = self.sources();
        let mut bounds = Limits::DEFAULT;
        bounds.bars = limits.bars;
        bounds.notes = limits.notes;
        let performance = match onward {
            true => &file.score.get_ref().onward(),
            false => file.score.get_ref(),
        };
        let compiled = compile_piece(&sources, performance, defaults, &bounds)
            .map_err(|e| self.placed(e.first()))?;
        file.join(&compiled.score, &sources)
            .map_err(|e| self.placed(&e))?;
        // Without a patch it is silent where there are no networks: so may a singer be, whom no patch replaces.
        let score = &compiled.score;
        let sings = |id: &str| {
            let of = |note: u32| usize::from(score.notes[note as usize].channel);
            (score.words.iter()).any(|word| score.channels[of(word.note)].id == id)
        };
        let mut voices = file.play.get_ref().voice.iter().map(|v| v.get_ref());
        let alone =
            voices.find(|v| v.network.is_some() && v.patch.is_none() && !sings(v.id.get_ref()));
        if let Some((id, name)) = alone.and_then(|v| Some((&v.id, v.network.as_ref()?))) {
            let why = format!(
                "voice {}: beside the network `{}` it wants a `patch`, for where none plays",
                id.get_ref(),
                name.get_ref()
            );
            return Err(at_offset(path, text, name.span().start, why));
        }
        Ok((file, compiled))
    }

    fn sources(&self) -> Sources<'_> {
        Sources::new(self.score.1, self.performance.1, self.defaults.1)
    }

    /// Compiles, checks, and packs the piece; with its score's warnings, each with its file.
    fn load(
        &self,
        defaults: &Defaults,
        sounds: &Sounds,
        limits: &MusicLimits,
    ) -> Result<(MusicPiece, Vec<String>), Refused> {
        let (file, compiled) = self.compile(defaults, limits, false)?;
        let (path, score) = (self.score.0, &compiled.score);
        if score.channels.len() > limits.channels as usize {
            return Err(Refused::new(
                path,
                format!(
                    "the score has {} voices: the limit `channels` is {}",
                    score.channels.len(),
                    limits.channels
                ),
            ));
        }
        let played = (score, file.play.get_ref());
        let piece = pack_piece(self.id, path, played, sounds, limits, |r| {
            self.refused(r, &compiled, &file, &self.sources(), sounds)
        })?;
        let warnings = (compiled.report.warnings.iter())
            .map(|w| format!("{path}:{w}"))
            .collect();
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
    ) -> Refused {
        if let Some(d) = voices::place(refusal, compiled, file, sources) {
            return self.placed(&d);
        }
        let (perf_path, perf_text) = self.performance;
        let play = file.play.get_ref();
        match refusal {
            Refusal::NoPatch { voice } | Refusal::NotAPatch { voice, .. } => {
                let entry = play.voice[*voice].get_ref();
                let (id, patch) = (entry.id.get_ref(), entry.patch.as_ref());
                let (at, patch) = patch.map_or((0, ""), |p| (p.span().start, p.get_ref().as_str()));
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
                at_offset(perf_path, perf_text, at, why)
            }
            Refusal::NoPlayer { voice } => {
                let id = &play.voice[*voice].get_ref().id;
                let why = format!("voice {}: no `patch` says what plays it", id.get_ref());
                at_offset(perf_path, perf_text, id.span().start, why)
            }
            Refusal::NoTone { voice, tone } => {
                let entry = play.voice[*voice].get_ref();
                let id = entry.id.get_ref();
                let patch = entry.patch.as_ref().map_or("", |p| p.get_ref());
                // The voice's own first cue for it.
                let cue = file.score.get_ref().expression.iter().find_map(|cue| {
                    let cue = cue.get_ref();
                    let own = cue.tone.as_ref().filter(|own| own.get_ref() == tone)?;
                    let of = match cue.voices.get_ref() {
                        VoiceList::Some(voices) => voices.contains(id),
                        _ => true,
                    };
                    of.then(|| own.span().start)
                });
                let why =
                    format!("voice {id}: `{patch}` has no tone `{tone}` in data/sounds/tones.toml");
                at_offset(perf_path, perf_text, cue.unwrap_or(0), why)
            }
            Refusal::Language => {
                let (at, why) = match &play.language {
                    Some(l) => {
                        let name = l.get_ref();
                        let why = format!("no language `{name}` in data/sounds/ipa.toml");
                        (l.span().start, why)
                    }
                    None => {
                        let why = "the piece has words: `language` in [play] says which language's";
                        (file.play.span().start, why.into())
                    }
                };
                at_offset(perf_path, perf_text, at, why)
            }
            Refusal::NoHall => {
                let at = play.hall.as_ref().map_or(0, |h| h.span().start);
                let why = "`hall = true`, and the mix (data/sounds/mix.toml) has no \
                           `[music.hall]`";
                at_offset(perf_path, perf_text, at, why.into())
            }
            other => Refused::new(self.score.0, format!("cannot be packed: {other}")),
        }
    }

    /// The compile's first error, in the file it names.
    fn placed(&self, error: &Diagnostic) -> Refused {
        let file = match error.origin() {
            Origin::Performance => self.performance.0,
            Origin::Defaults => self.defaults.0,
            _ => self.score.0,
        };
        Refused::new(file, error.to_string())
    }
}

/// An error at byte `offset` of `text`, as `line:column: message` (columns in characters).
fn at_offset(path: &str, text: &str, offset: usize, message: String) -> Refused {
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    Refused::new(path, format!("{line}:{column}: {message}"))
}

fn blame(path: &str) -> impl Fn(String) -> Refused + '_ {
    move |message| Refused::new(path, message)
}

fn toml_error(path: &str) -> impl Fn(toml::de::Error) -> Refused + '_ {
    move |e| Refused::new(path, e.to_string())
}

/// Bytes as KiB, rounded up.
fn kib(bytes: usize) -> usize {
    bytes.div_ceil(1024)
}
