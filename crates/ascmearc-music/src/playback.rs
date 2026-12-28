//! A piece's playback: what the player needs besides the [`Score`]. Which patch plays each voice
//! of the score, how many of a voice's notes may sound at once, and whether the piece plays with
//! the hall. The score's own settings (its pans, gains, tempo, loop) are the score crate's
//! `Performance`; a program that keeps both in one file joins the two by the voices' ids.
//!
//! [`pack`](crate::pack()) holds the piece to it: each voice of the score has an entry, each
//! entry's patch is among the patches, each voice's notes sounding at once (tails included)
//! are within its `voices`, and a hall it asks for is given. [`fit`] is the voice count's part
//! of that, which a caller may run on its own. Every refusal is a [`Refusal`] that says which
//! entry or note it is about, so that the caller can place it in its own files.
//!
//! Each value keeps its place in its file ([`Spanned`], the score crate's), read with the
//! `serde` feature; built in code ([`Playback::voice`]) its place is `0..0`.
//!
//! | Key | Value |
//! |---|---|
//! | `hall` | a boolean, default false: the piece plays with the hall in the rear speakers ([`PlaybackLimits::hall`](crate::PlaybackLimits::hall)) |
//! | `language` | the language of the piece's words, one of [`Alphabet::language`](crate::Alphabet::language); a piece with words has it |
//! | `[[voice]]` `id` | a voice of the score, by its `V:` id |
//! | `patch` | the sound that plays it: a sound's `id` among the patches [`pack`](crate::pack()) is given |
//! | `network` | the name of the network that sings or plays it ([`crate::networks`]), in place of `patch` or before it: then the patch is for a program that has no networks ([`Playback::by_patches`]) |
//! | `louder` | dB, optional: how much louder the `patch` plays than the score says, where it falls short of what is written, as one that rises slowly does on short repeated notes. A network plays what is written, so nothing is laid on it |
//! | `voices` | 1 to 256 ([`VOICES`]), optional: the most of this voice's notes that may sound at once, tails included; of a network's voice nothing holds it |

use core::fmt;
use core::ops::RangeInclusive;

use ascmearc_score::fixed::Fixed;
use ascmearc_score::perform::file::Spanned;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;

use crate::Error;
use crate::voices::{CountError, Voices, count};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// `[[voice]].voices`: the most a voice may declare, the player's ceiling.
pub const VOICES: RangeInclusive<u32> = 1..=256;

/// A piece's playback (the module's table): read from a file (`serde`), or built in code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct Playback {
    /// Whether the piece plays with the hall in the rear speakers.
    pub hall: Option<Spanned<bool>>,
    /// The language of its words: one of [`Alphabet::language`](crate::Alphabet::language).
    pub language: Option<Spanned<String>>,
    /// One for each voice of the score.
    #[cfg_attr(feature = "serde", serde(default))]
    pub voice: Vec<Spanned<PlayVoice>>,
    /// The part of the score that is played, for a scene of a programme ([`crate::Scenes`]); `None`: all of it. A
    /// file does not say it.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub scene: Option<Scene>,
    /// Whether a patch with no singer may play the line of one who sings: where there are no networks
    /// ([`Playback::by_patches`]). A file does not say it.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub wordless: bool,
}

/// `[[voice]]`: how one voice of the score is played.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct PlayVoice {
    /// The score's `V:` id.
    pub id: Spanned<String>,
    /// The sound that plays it: a patch's `id`. With a [`PlayVoice::network`] it plays nothing
    /// ([`Playback::by_patches`]).
    pub patch: Option<Spanned<String>>,
    /// The network that sings or plays it, by the name the program knows it by.
    pub network: Option<Spanned<String>>,
    /// dB that make up for what the patch falls short of the written loudness; none are laid on a network.
    pub louder: Option<Fixed>,
    /// The most of its notes sounding at once, tails included.
    pub voices: Option<Spanned<u32>>,
}

impl PlayVoice {
    /// Voice `id` on `patch`, its notes held only by the pool.
    pub fn new(id: &str, patch: &str) -> PlayVoice {
        PlayVoice {
            id: Spanned::new(0..0, id.to_owned()),
            patch: Some(Spanned::new(0..0, patch.to_owned())),
            network: None,
            louder: None,
            voices: None,
        }
    }

    /// Voice `id` sung or played by the network `name`.
    pub fn network(id: &str, name: &str) -> PlayVoice {
        PlayVoice {
            patch: None,
            network: Some(Spanned::new(0..0, name.to_owned())),
            ..PlayVoice::new(id, "")
        }
    }
}

/// A scene of a programme: the part of a score that is played before the next scene begins. What begins in it
/// is played to its end, however far that lies past the scene's; what began before is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    /// Where it begins, on the tempo map's grid as a bar line is.
    pub from: Time,
    /// Where it ends.
    pub to: Time,
    /// Seconds of rest after it.
    pub rest: Time,
    /// Whether a scene of the same score comes before it, and whether one comes after. A network's voice is heard a
    /// little before its breath begins, so one that begins with such a line, or within half a second, is the
    /// earlier scene's.
    pub joined: [bool; 2],
}

impl Playback {
    /// This playback with one more voice: `Playback::default().voice("1", "sine")`.
    #[must_use]
    pub fn voice(mut self, id: &str, patch: &str) -> Playback {
        self.voice
            .push(Spanned::new(0..0, PlayVoice::new(id, patch)));
        self
    }

    /// This playback for a program that has no networks, or a machine that they are too much for: every voice
    /// that names a patch too is on that, without its words if the patch has no singer, and one that names none is
    /// silent there. `None` where no voice names a network.
    #[must_use]
    pub fn by_patches(&self) -> Option<Playback> {
        let named = |voice: &Spanned<PlayVoice>| voice.get_ref().network.is_some();
        self.voice.iter().any(named).then(|| {
            let mut playback = self.clone();
            playback.wordless = true;
            for voice in &mut playback.voice {
                let voice = voice.get_mut();
                voice.network = voice.network.take().filter(|_| voice.patch.is_none());
            }
            playback
        })
    }

    /// This playback with one more voice, a network's.
    #[must_use]
    pub fn network(mut self, id: &str, name: &str) -> Playback {
        let voice = PlayVoice::network(id, name);
        self.voice.push(Spanned::new(0..0, voice));
        self
    }

    /// This playback, its words in `language`.
    #[must_use]
    pub fn language(mut self, language: &str) -> Playback {
        self.language = Some(Spanned::new(0..0, language.to_owned()));
        self
    }

    /// The index in [`Playback::voice`] of the entry for the voice `id`: its first.
    pub fn find(&self, id: &str) -> Option<usize> {
        (self.voice.iter()).position(|v| v.get_ref().id.get_ref() == id)
    }

    /// Whether it asks for the hall.
    pub fn hall(&self) -> bool {
        self.hall.as_ref().is_some_and(|h| *h.get_ref())
    }
}

/// Why [`pack`](crate::pack()) or [`fit`] refuses a piece. A `voice` is an index into
/// [`Playback::voice`], a `channel` one into the score's channels.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// A voice of the score that has no entry in the playback.
    Unplayed {
        /// The score's channel.
        channel: u16,
        /// Its `V:` id.
        id: String,
    },
    /// An entry with neither a patch nor a network, or whose network's name is empty or
    /// longer than [`NAME`](crate::networks::NAME).
    NoPlayer {
        /// The entry.
        voice: usize,
    },
    /// An entry whose patch is not among the patches.
    NoPatch {
        /// The entry.
        voice: usize,
    },
    /// An entry whose patch is among them but is not a patch.
    NotAPatch {
        /// The entry.
        voice: usize,
        /// Why it is not a patch: the synthesiser's refusal.
        why: String,
    },
    /// An entry whose `voices` is outside [`VOICES`].
    Voices {
        /// The entry.
        voice: usize,
    },
    /// A note has a tone that its entry's patch lacks ([`Tones`](crate::Tones)), or has no room for.
    NoTone {
        /// The entry.
        voice: usize,
        /// The tone, by its name.
        tone: String,
    },
    /// A voice whose words are sung is on a patch with no singer, and not in place of a network.
    NoSinger {
        /// The score's channel.
        channel: u16,
    },
    /// A syllable that cannot be read.
    Word {
        /// Its index in [`Score::words`].
        word: usize,
        /// Which, and why.
        why: String,
    },
    /// The piece has words, and the playback names no language; or one that the table of sounds lacks.
    Language,
    /// The playback asks for the hall, and [`PlaybackLimits::hall`](crate::PlaybackLimits::hall) has none.
    NoHall,
    /// The notes could not be counted: a looped piece whose pass is too short for its tails.
    Count(CountError),
    /// More notes sound at once than the pool.
    Pool {
        /// The count, with where its peak is first reached.
        voices: Box<Voices>,
        /// The pool: [`PlaybackLimits::voices`](crate::PlaybackLimits::voices).
        limit: u32,
    },
    /// More of a voice's notes sound at once than its entry's `voices`.
    Polyphony {
        /// The entry.
        voice: usize,
        /// The score's channel it plays.
        channel: u16,
        /// The count, with where the channel's peak is first reached.
        voices: Box<Voices>,
    },
    /// A value out of its range, or a piece the timing's arithmetic does not hold.
    Pack(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Refusal {
        Refusal::Pack(e)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unplayed { id, .. } => write!(f, "voice {id} has no entry in the playback"),
            Refusal::NoPlayer { voice } => write!(
                f,
                "the playback's voice {voice}: it wants a patch or a network's name"
            ),
            Refusal::NoPatch { voice } => write!(f, "the playback's voice {voice}: no such patch"),
            Refusal::NotAPatch { voice, why } => {
                write!(f, "the playback's voice {voice}: not a patch: {why}")
            }
            Refusal::Voices { voice } => write!(
                f,
                "the playback's voice {voice}: its voices is outside {} to {}",
                VOICES.start(),
                VOICES.end()
            ),
            Refusal::NoTone { voice, tone } => write!(
                f,
                "the playback's voice {voice}: its patch has no tone `{tone}`"
            ),
            Refusal::NoSinger { channel } => {
                write!(
                    f,
                    "channel {channel} sings words, and its patch has no singer"
                )
            }
            Refusal::Word { why, .. } => f.write_str(why),
            Refusal::Language => {
                f.write_str("the words' language is not said, or not in the table of sounds")
            }
            Refusal::NoHall => f.write_str("the playback asks for the hall, and there is none"),
            Refusal::Count(e) => e.fmt(f),
            Refusal::Pool { voices, limit } => write!(
                f,
                "{} notes sound at once, the limit is {limit}",
                voices.piece.voices
            ),
            Refusal::Polyphony {
                channel, voices, ..
            } => write!(
                f,
                "channel {channel} sounds {} notes at once, more than its voices",
                voices.channels[usize::from(*channel)].voices
            ),
            Refusal::Pack(e) => e.fmt(f),
        }
    }
}

impl core::error::Error for Refusal {}

/// Counts `score`'s notes sounding at once with `tails_us[c]` the tail of channel `c` in
/// microseconds (`crate::voices::count`), and holds the piece to the pool `limit` and each voice
/// to its entry's `voices`; with the count. Refused, in this order: a voice of the score with no
/// entry, a `voices` outside [`VOICES`], a pass too short for its tails, the pool, then the
/// first voice past its own. A refusal at the pool or a voice names its peak's moment.
///
/// # Panics
///
/// When `tails_us` is not one a channel: the caller's mistake, not the piece's.
pub fn fit(
    score: &Score,
    playback: &Playback,
    tails_us: &[u32],
    limit: u32,
) -> Result<Voices, Refusal> {
    let mut entries = Vec::with_capacity(score.channels.len());
    for (c, channel) in score.channels.iter().enumerate() {
        let Some(k) = playback.find(&channel.id) else {
            return Err(Refusal::Unplayed {
                channel: u16::try_from(c).unwrap_or(u16::MAX),
                id: channel.id.clone(),
            });
        };
        entries.push(k);
    }
    for (k, entry) in playback.voice.iter().enumerate() {
        if let Some(n) = &entry.get_ref().voices
            && !VOICES.contains(n.get_ref())
        {
            return Err(Refusal::Voices { voice: k });
        }
    }
    let voices = match count(score, tails_us) {
        Ok(v) => v,
        Err(e @ CountError::Tails { .. }) => panic!("{e}"),
        Err(e) => return Err(Refusal::Count(e)),
    };
    if voices.piece.voices > limit {
        return Err(Refusal::Pool {
            voices: Box::new(voices),
            limit,
        });
    }
    for (c, (peak, &k)) in voices.channels.iter().zip(&entries).enumerate() {
        let own = playback.voice[k].get_ref().voices.as_ref();
        if let Some(own) = own
            && peak.voices > *own.get_ref()
        {
            return Err(Refusal::Polyphony {
                voice: k,
                channel: u16::try_from(c).unwrap_or(u16::MAX),
                voices: Box::new(voices),
            });
        }
    }
    Ok(voices)
}
