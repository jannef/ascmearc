//! A piece ⇄ bytes, the first step: the [`Score`], its [`Playback`] and patches, and the numbers
//! its timing needs, as the plain integers they are, for whoever holds no score type. A program
//! packs a piece once, where it loads its music; whoever plays it times the bytes for its device
//! ([`crate::TimedScore::build`]), on another thread or in another module if it likes.
//!
//! **One home for what a piece may hold.** [`PackedPiece::read`] is the only reader, and it
//! checks everything the timing's arithmetic and the player rely on: the tempo map's five
//! limits, the tables' order and their indices, every patch against [`validate_patch`], and the
//! values' ranges, the gains among them ([`GAIN`]). [`pack`] writes a piece and reads it back
//! through it, so a piece that packs is one that times, and damaged bytes are refused with a
//! reason before a sample is made.
//!
//! **The format** (its version, `KIND`, first): little-endian; the numbers ([`PlaybackLimits`],
//! the hall last: a byte and five `f64`), the voice count, the cost at each quality tier
//! ([`TIERS`]), the tempo map, the loop, then the channels, the notes, the note ramps, and the
//! lanes, each a `u32` count and fixed-size records, then the patches as a `u32` length and a
//! list of sounds' bytes (`ascmearc_synth::bank`, which carries its own version). Times are in
//! the tempo map's `1/D` whole notes, values in 16.16 fixed point, as the score has them:
//! nothing is rounded here.

use ascmearc_score::expand::{GRID, Limits};
use ascmearc_score::score::{self, ChanParam, Marks, NoteParam, Score};
use ascmearc_score::time::tempo::{BASE_MAX, SECONDS_MAX, SEGMENTS_MAX};
use ascmearc_score::time::{TempoMap, Time};
use ascmearc_synth::check::range;
use ascmearc_synth::loudness;
use ascmearc_synth::player::{NOTES as NOTE_VOICES, STEAL_FADE};
use ascmearc_synth::section::{self, Players};
use ascmearc_synth::sound::PatchLimits;
use ascmearc_synth::{Hall, Phone, Reverb, Sound, bank, cost, slot, tail_us, validate_patch};

use crate::Error;
use crate::bytes::Out;
use crate::networks::{self, NAME, Networks};
use crate::passages;
use crate::playback::{Playback, Refusal, fit};
use crate::reading::Reading;
use crate::tones::Tones;
use crate::voices;
use crate::words::{self, Alphabet, Language, Mouth};
use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::borrow::Borrow;

/// The format's number.
pub(crate) const KIND: u16 = 14;

/// The music quality tiers: each plays a section's written players at a share of
/// [`PlaybackLimits::quality`]. The last is Max, which plays them all and is never held to the
/// budget.
pub const TIERS: usize = 4;

/// The players a section of `written` plays at a tier's `share` (thousandths of them): one, its
/// patch as written with its unison copies, when the share is 0 or the section is one player;
/// else the share rounded, at least two and at most all.
pub fn players_at(written: u16, share: u16) -> u16 {
    if share == 0 || written <= 1 {
        return 1;
    }
    let n = (u32::from(written) * u32::from(share) + 500) / 1000;
    u16::try_from(n.clamp(2, u32::from(written))).unwrap_or(written)
}

/// The players of `patch` in a section of `written` at a tier's `share`: [`players_at`], but where each has a place of
/// their own ([`Sound::apart`]) none of them can be left out, and all play at any share above 0.
pub(crate) fn players_of(patch: &Sound, written: u16, share: u16) -> u16 {
    let share = if patch.apart.is_some() && share > 0 {
        1000
    } else {
        share
    };
    players_at(written, share)
}

/// What a note of `patch` played by `players` weighs against the budget, in thousandths of the
/// planning voice: its one voice's [`cost()`], or each player's (`cost::player`).
pub fn weight(patch: &Sound, players: u16) -> u64 {
    if players <= 1 && patch.apart.is_none() {
        u64::from(cost(patch))
    } else {
        u64::from(players) * u64::from(cost::player(patch))
    }
}

/// What a note of `channel` may weigh at a tier's `share`: by its patch, or by that one under a tone,
/// which has its id. None of a network's.
fn weights_of<'a, S: Borrow<Sound>>(
    patches: &'a [S],
    channel: &Channel,
    share: u16,
) -> impl Iterator<Item = u64> + use<'a, S> {
    let written = channel.players;
    let id = match channel.by {
        By::Patch(patch) => Some(&patches[usize::from(patch)].borrow().id),
        By::Network(_) => None,
    };
    let all = patches.iter().map(Borrow::borrow);
    all.filter(move |patch| Some(&patch.id) == id)
        .map(move |patch| weight(patch, players_of(patch, written, share)))
}

/// One, in 16.16 fixed point.
pub(crate) const ONE: i64 = 1 << 16;

/// dB, in 16.16: the range of a note's gain (its own, its channel's, and the piece's trim
/// together), of each end of a note's gain ramp, and of each value of a gain lane. Far wider
/// than a score's dynamics, and narrow enough that no product of the gains a voice multiplies
/// can come near a subnormal number: the three at the floor and a patch's level at its own
/// (−96 dB) are −816 dB, 10⁻⁴¹, where an `f64` is normal down to 10⁻³⁰⁸.
pub const GAIN: (i64, i64) = (-240 * ONE, 60 * ONE);

/// Semitones, in 16.16: a note's pitch, a key number (60 is middle C).
pub const PITCH: (i64, i64) = (0, 127 * ONE);

/// Semitones, in 16.16: each end of a note's pitch ramp, added to its pitch.
pub const BEND: (i64, i64) = (-48 * ONE, 48 * ONE);

/// −1 to 1, in 16.16: a channel's pan and each value of a pan lane (their sum is held to the
/// same range by the player).
pub const PAN: (i64, i64) = (-ONE, ONE);

/// The most channels a piece has.
pub const CHANNELS: usize = 256;

/// The most notes of one piece: the score's ceiling ([`Limits::CEILING`]), so a piece the score
/// unrolls within it packs. The build's steps are measured at it.
pub const NOTES: usize = Limits::CEILING.notes as usize;

/// The numbers a piece is timed and played with, given to [`pack`]: the most voices and the work
/// a stream may cost, the quality tiers, and the mix it is measured and played with.
/// [`PlaybackLimits::DEFAULT`] is a set that suits most pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaybackLimits {
    /// Note voices sounding at once: the player's pool, 1 to 256.
    pub voices: u32,
    /// Voice-samples a second one stream may cost, in planning voices
    /// (`ascmearc_synth::cost`): its cost times its rate. A piece past it is timed at a lower
    /// rate, the device's divided by a whole number ([`TimedScore::rate_divisor`]). `u64::MAX`
    /// turns that off: no piece that packs costs so much, so every piece plays at the device's
    /// rate.
    ///
    /// [`TimedScore::rate_divisor`]: crate::TimedScore::rate_divisor
    pub budget: u64,
    /// Hz: a piece is never timed under this rate to fit the budget.
    pub least_rate: u32,
    /// Seconds a voice that gives way takes to go.
    pub steal_fade: f64,
    /// LUFS: what a patch's level brings its root note to.
    pub reference: f64,
    /// Seconds: the window a patch's loudness is measured over.
    pub window: f64,
    /// Each quality tier's share of a section's written players, in thousandths, rising; 0 is
    /// the unison form, and the last, Max, is all of them.
    pub quality: [u16; TIERS],
    /// How a section's players differ from one another.
    pub players: Players,
    /// The hall in the rear speakers: given to [`pack`] for a piece whose playback asks for it
    /// ([`Playback::hall`]); read back from a packed piece, the hall it plays with. `None`, a
    /// stereo stream as ever.
    pub hall: Option<Reverb>,
}

impl PlaybackLimits {
    /// The starting numbers, with no hall.
    pub const DEFAULT: PlaybackLimits = PlaybackLimits {
        voices: 128,
        budget: 12_000_000,
        least_rate: 44_100,
        steal_fade: 0.008,
        reference: -23.0,
        window: 0.4,
        quality: [0, 250, 500, 1000],
        players: Players::DEFAULT,
        hall: None,
    };
}

/// Seconds after a line in which a breath that begins is still the scene's before it ([`crate::Scene::joined`]): more
/// than a voice is heard before its breath and a consonant before its beat.
pub(crate) const LEAD: f64 = 0.5;

/// The loop: the lead before `from` once, then the body and `rest` seconds again and again. Or a scene
/// ([`Playback::scene`]), which has no lead and does not turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looped {
    /// In `1/D`.
    pub from: u64,
    /// Seconds, `num / den`; `den` divides the tempo map's `B`.
    pub rest: (i64, i64),
    /// A scene's end, where the next one begins after the rest; `None` for a loop, whose body ends with the piece.
    pub to: Option<u64>,
}

/// What plays a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// The synth, on a patch: an index into [`PackedPiece::patches`].
    Patch(u16),
    /// A network: an index into [`Networks::names`].
    Network(u16),
}

/// A channel: what plays it, its pan, and its section's players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    /// Its patch or its network.
    pub by: By,
    /// 16.16.
    pub pan: i32,
    /// The players its notes are written for, 1 to `section::MOST`.
    pub players: u16,
}

/// A note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// In `1/D`.
    pub onset: u64,
    /// In `1/D`; after `onset`.
    pub end: u64,
    /// An index into [`PackedPiece::channels`].
    pub channel: u16,
    /// Semitones, 16.16.
    pub pitch: i32,
    /// dB, 16.16: the note's, its channel's, and the piece's together; a network's breath's without
    /// the note's, which its written notes have.
    pub gain: i32,
    /// Its noise's seed.
    pub seed: u64,
    /// What plays it, an index: its channel's patch or network, or that patch under a tone.
    pub by: u16,
}

/// A note ramp or a lane's segment (the score's `note_ramps` and `channel_ramps`): a straight
/// line against the position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ramp {
    /// A note's index (a note ramp) or a channel's (a lane).
    pub owner: u32,
    /// What it moves: a note ramp the gain or the pitch, a lane the gain or the pan.
    pub param: RampParam,
    /// Where it starts, in `1/D`.
    pub from: u64,
    /// Where it ends, in `1/D`; after `from`.
    pub to: u64,
    /// Its value at `from`, in 16.16, in the unit of its [`RampParam`].
    pub start: i32,
    /// Its value at `to`, in 16.16.
    pub end: i32,
}

/// What a [`Ramp`] moves. A lane's are in this order: its gain's, then its pan's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RampParam {
    /// dB, added to the note's or the channel's.
    Gain,
    /// Semitones, added to the note's pitch: a note ramp's only.
    Pitch,
    /// −1 to 1, added to the channel's pan: a lane's only.
    Pan,
    /// A glide from one of the piece's phones to another, vowels both: a note ramp's only.
    Vowel,
    /// One of the piece's phones held, a consonant, and how long its times are against its own: a
    /// note ramp's only.
    Consonant,
    /// A consonant after its breath's last vowel: only a network's, as the next is.
    Last,
    /// A note as it is written, in its breath: its semitones, added to the breath's, and its dB.
    Written,
    /// dB of the mix that move under a breath held over a seam, from one to the other: none before
    /// the first, and after each what it ended with.
    Mix,
    /// The time from where the voice leaves for a written note to the note's beat.
    Leaves,
    /// Of a consonant from and to the same places: how much of a weak stop it is, 0 to 1.
    Weak,
    /// How it is played: the bits of its [`Marks`], and its syllable's
    /// [`Stress`](crate::networks::Stress), 0 to 2.
    Marks,
    /// Of a written note from and to the same places: how much of its vibrato is left. None, all of it.
    Vibrato,
    /// The same: its tone, an index in [`Networks::tones`]. None, its instrument's own.
    Tone,
}

impl RampParam {
    /// Its byte, the one encoding of both records, a packed piece's and a timed score's: 0 the
    /// gain, 1 the pitch, 2 the pan, 3 a vowel, 4 a consonant, in the order of the player's
    /// [`Param`](ascmearc_synth::player::Param); 5 a last consonant, 6 a written note, 7 its marks,
    /// 8 the mix, 9 where the voice leaves for it, 10 how weak a stop is, 11 what is
    /// left of a vibrato, 12 a tone. Which a record may hold
    /// (a note ramp no pan, a lane no pitch) is its reader's check.
    pub(crate) fn byte(self) -> u8 {
        match self {
            RampParam::Gain => 0,
            RampParam::Pitch => 1,
            RampParam::Pan => 2,
            RampParam::Vowel => 3,
            RampParam::Consonant => 4,
            RampParam::Last => 5,
            RampParam::Written => 6,
            RampParam::Marks => 7,
            RampParam::Mix => 8,
            RampParam::Leaves => 9,
            RampParam::Weak => 10,
            RampParam::Vibrato => 11,
            RampParam::Tone => 12,
        }
    }

    /// [`RampParam::byte`] read back; `None` past 12.
    pub(crate) fn of_byte(byte: u8) -> Option<RampParam> {
        match byte {
            0 => Some(RampParam::Gain),
            1 => Some(RampParam::Pitch),
            2 => Some(RampParam::Pan),
            3 => Some(RampParam::Vowel),
            4 => Some(RampParam::Consonant),
            5 => Some(RampParam::Last),
            6 => Some(RampParam::Written),
            7 => Some(RampParam::Marks),
            8 => Some(RampParam::Mix),
            9 => Some(RampParam::Leaves),
            10 => Some(RampParam::Weak),
            11 => Some(RampParam::Vibrato),
            12 => Some(RampParam::Tone),
            _ => None,
        }
    }

    /// The player's param it is; `None` for what only a network's breath has.
    pub(crate) fn player(self) -> Option<ascmearc_synth::player::Param> {
        use ascmearc_synth::player::Param;
        Some(match self {
            RampParam::Gain => Param::Gain,
            RampParam::Pitch => Param::Pitch,
            RampParam::Pan => Param::Pan,
            RampParam::Vowel => Param::Vowel,
            RampParam::Consonant => Param::Consonant,
            RampParam::Last
            | RampParam::Written
            | RampParam::Marks
            | RampParam::Leaves
            | RampParam::Weak
            | RampParam::Vibrato
            | RampParam::Tone
            | RampParam::Mix => {
                return None;
            }
        })
    }

    /// [`RampParam::player`] back; `None` for one no piece holds.
    pub(crate) fn of_player(param: ascmearc_synth::player::Param) -> Option<RampParam> {
        (0..=4)
            .filter_map(RampParam::of_byte)
            .find(|own| own.player() == Some(param))
    }

    /// The ranges of a note ramp's two ends, in a piece of `phones`; `None` for one that no note of
    /// the synth has.
    pub(crate) fn of_note(self, phones: usize) -> Option<[(i64, i64); 2]> {
        let phone = (0, (phones as i64 - 1) * ONE);
        match self {
            RampParam::Gain => Some([GAIN; 2]),
            RampParam::Pitch => Some([BEND; 2]),
            RampParam::Pan
            | RampParam::Last
            | RampParam::Written
            | RampParam::Marks
            | RampParam::Leaves
            | RampParam::Weak
            | RampParam::Vibrato
            | RampParam::Tone
            | RampParam::Mix => None,
            RampParam::Vowel => Some([phone; 2]),
            RampParam::Consonant => Some([phone, (0, 2 * ONE)]),
        }
    }

    /// The same of a network's breath, in a piece of `signs` and `tones`.
    pub(crate) fn of_breath(self, signs: usize, tones: usize) -> Option<[(i64, i64); 2]> {
        match self {
            RampParam::Vowel | RampParam::Consonant => self.of_note(signs),
            RampParam::Last => RampParam::Consonant.of_note(signs),
            RampParam::Leaves => Some([(0, 0); 2]),
            RampParam::Weak => Some([(0, 0), (0, ONE)]),
            RampParam::Vibrato => Some([(0, ONE), (0, 0)]),
            RampParam::Tone => Some([(0, (tones as i64 - 1) * ONE), (0, 0)]),
            RampParam::Written => Some([(-PITCH.1, PITCH.1), GAIN]),
            RampParam::Marks => Some([(0, i64::from(Marks::ALL.bits()) * ONE), (0, 2 * ONE)]),
            RampParam::Gain | RampParam::Mix => Some([GAIN; 2]),
            RampParam::Pitch | RampParam::Pan => None,
        }
    }

    /// Whether it is of the words or a written note: a place in time, which no turn of the tempo cuts.
    pub(crate) fn sung(self) -> bool {
        use RampParam::{Consonant, Last, Leaves, Marks, Tone, Vibrato, Vowel, Weak, Written};
        matches!(
            self,
            Vowel | Consonant | Last | Written | Marks | Vibrato | Tone | Leaves | Weak
        )
    }
}

/// A piece unpacked: what [`crate::TimedScore::build`] times.
#[derive(Clone, Debug, PartialEq)]
pub struct PackedPiece {
    /// The numbers it was packed with.
    pub limits: PlaybackLimits,
    /// The voice count ([`voices::count`]): at most `limits.voices`.
    pub peak: u32,
    /// The most work its voices ask at once at each quality tier, each note weighed by its
    /// patch's cost and its players ([`weight`]), in thousandths of the planning voice
    /// ([`ascmearc_synth::cost::UNIT`]): the voice count's sweep with weights
    /// ([`voices::cost`]). What the budget holds.
    pub costs: [u64; TIERS],
    /// The score's tempo map: its positions to exact seconds.
    pub tempo: TempoMap,
    /// Its loop; `None` for a piece played once.
    pub looped: Option<Looped>,
    /// One for each voice of the score, in the score's order.
    pub channels: Vec<Channel>,
    /// The synth's, then the networks' breaths, each of the two sorted by onset.
    pub notes: Vec<Note>,
    /// How many of the notes are the synth's.
    pub played: usize,
    /// Sorted by (note, from).
    pub ramps: Vec<Ramp>,
    /// Sorted by (channel, param, from).
    pub lanes: Vec<Ramp>,
    /// The sounds its words use, each as its singer makes it.
    pub phones: Vec<Phone>,
    /// The patches its channels play, each once, in the order of their first use; then those under a
    /// tone ([`crate::tones`]), each with the id of the one it is, and as loud as that is made.
    pub patches: Vec<Sound>,
    /// The networks its other channels are sung or played by, and the signs of their words.
    pub networks: Networks,
}

pub(crate) const CHANNEL: usize = 1 + 2 + 4 + 2;
pub(crate) const NOTE: usize = 8 + 8 + 2 + 4 + 4 + 8 + 2;
pub(crate) const LINE: usize = 4 + 1 + 8 + 8 + 4 + 4;
pub(crate) const SEGMENT: usize = 8 + 8;
pub(crate) const PHONE: usize = 8 * Phone::NUMBERS;

/// Packs `score` as `playback` says, each channel on its entry's patch (a sound's `id` among
/// `patches`), with the numbers it is played with. Refused ([`Refusal`]): a voice of the score
/// with no entry, a patch that is missing or is not one, a voice count past `limits.voices` or
/// past a voice's own `voices` ([`fit`]), a hall asked for and not given, a value out of its
/// range, or a piece the timing's arithmetic does not hold.
pub fn pack(
    score: &Score,
    playback: &Playback,
    patches: &[Sound],
    limits: &PlaybackLimits,
) -> Result<Vec<u8>, Refusal> {
    let tones = Tones::default();
    pack_sung(
        score,
        playback,
        patches,
        limits,
        &Alphabet::default(),
        &tones,
    )
}

/// [`pack`], its words ([`Score::words`]) read by `ipa`. Refused too: a syllable with a sign that
/// is not in it, and words on a patch with no singer.
pub fn pack_sung(
    score: &Score,
    playback: &Playback,
    patches: &[Sound],
    limits: &PlaybackLimits,
    ipa: &Alphabet,
    tones: &Tones,
) -> Result<Vec<u8>, Refusal> {
    // A score made in code may name what is not there.
    let count = score.notes.len();
    let known = |id: u32| (id as usize) < count;
    if !(score.notes.iter().enumerate())
        .all(|(k, n)| n.id as usize == k && usize::from(n.channel) < score.channels.len())
        || !score.note_ramps.iter().all(|r| known(r.note))
        || !score.words.iter().all(|w| known(w.note))
        || !(score.marks.iter())
            .all(|m| known(m.note) && m.tone.is_none_or(|t| usize::from(t) < score.tones.len()))
    {
        return Err(Error::invalid("a note of another place or voice than it says").into());
    }
    // The patches the channels' entries name, each once, in the order of first use.
    let mut used: Vec<Cow<'_, Sound>> = Vec::new();
    let mut networks = Networks::default();
    let mut channels = Vec::with_capacity(score.channels.len());
    let mut tails = Vec::with_capacity(score.channels.len());
    let mut louder = vec![0; score.channels.len()];
    for (c, channel) in score.channels.iter().enumerate() {
        let Some(k) = playback.find(&channel.id) else {
            return Err(Refusal::Unplayed {
                channel: u16::try_from(c).unwrap_or(u16::MAX),
                id: channel.id.clone(),
            });
        };
        let entry = playback.voice[k].get_ref();
        let patch = match (&entry.patch, &entry.network) {
            (Some(patch), None) => patch.get_ref(),
            (_, Some(name)) if (1..=NAME).contains(&name.get_ref().len()) => {
                let name = name.get_ref();
                let known = networks.names.iter().position(|n| n == name);
                let index = known.unwrap_or_else(|| {
                    networks.names.push(name.clone());
                    networks.names.len() - 1
                });
                channels.push(Channel {
                    by: By::Network(
                        u16::try_from(index).map_err(|_| Error::invalid("too many networks"))?,
                    ),
                    pan: channel.pan.raw(),
                    players: channel.players,
                });
                tails.push(0);
                continue;
            }
            _ => return Err(Refusal::NoPlayer { voice: k }),
        };
        let Some(sound) = patches.iter().find(|s| s.id == *patch) else {
            return Err(Refusal::NoPatch { voice: k });
        };
        validate_patch(sound, &PatchLimits::CEILING).map_err(|e| Refusal::NotAPatch {
            voice: k,
            why: e.to_string(),
        })?;
        let index = match used.iter().position(|u| u.id == sound.id) {
            Some(index) => index,
            None => {
                used.push(Cow::Borrowed(sound));
                used.len() - 1
            }
        };
        channels.push(Channel {
            by: By::Patch(u16::try_from(index).map_err(|_| Error::invalid("too many patches"))?),
            pan: channel.pan.raw(),
            players: channel.players,
        });
        tails.push(tail_us(sound));
        louder[c] = entry.louder.map_or(0, |db| i64::from(db.raw()));
    }
    // What each channel's instrument is under each tone that its notes have: its patch, or its place in
    // the networks' tones.
    let mut toned: BTreeMap<(u16, u16), u16> = BTreeMap::new();
    for mark in &score.marks {
        let channel = score.notes[mark.note as usize].channel;
        let Some(tone) = mark.tone.filter(|t| !toned.contains_key(&(channel, *t))) else {
            continue;
        };
        let name = &score.tones[usize::from(tone)];
        // Every channel has an entry.
        let voice = (playback.find(&score.channels[usize::from(channel)].id)).unwrap_or_default();
        let none = || Refusal::NoTone {
            voice,
            tone: name.clone(),
        };
        let patch = playback.voice[voice].get_ref().patch.as_ref();
        let bells = (patch.and_then(|patch| tones.find(name, patch.get_ref()))).ok_or_else(none)?;
        let place = match channels[usize::from(channel)].by {
            By::Patch(own) => {
                let own = usize::from(own);
                let patch = crate::tones::toned(&used[own], bells).ok_or_else(none)?;
                (used.iter().position(|u| **u == patch)).unwrap_or_else(|| {
                    used.push(Cow::Owned(patch));
                    used.len() - 1
                })
            }
            By::Network(_) => {
                let all = &mut networks.tones;
                all.iter().position(|t| t == bells).unwrap_or_else(|| {
                    all.push(bells.to_vec());
                    all.len() - 1
                })
            }
        };
        let place = u16::try_from(place).map_err(|_| Error::invalid("too many tones"))?;
        toned.insert((channel, tone), place);
    }
    // The tone a note begins with, as its channel's instrument has it.
    let tone_of = |score: &Score, note: &score::Note| {
        let mark = (score.marks_of(note.id).iter()).find(|m| m.at == note.onset)?;
        toned.get(&(note.channel, mark.tone?)).copied()
    };
    let nobody = if playback.wordless {
        Mouth::Instrument
    } else {
        Mouth::None
    };
    let mouths: Vec<_> = (channels.iter())
        .map(|c| match c.by {
            By::Network(_) => Mouth::Network,
            By::Patch(patch) => (used[usize::from(patch)].layers.iter())
                .find_map(|layer| layer.singer.as_deref())
                .map_or(nobody, Mouth::Singer),
        })
        .collect();
    let language = match &playback.language {
        None if score.words.is_empty() => Language::default(),
        None => return Err(Refusal::Language),
        Some(name) => *(ipa.language.get(name.get_ref())).ok_or(Refusal::Language)?,
    };
    let sung;
    let whole;
    let (score, phones, sounds, ends) = if score.words.is_empty() {
        whole = score.notes.iter().map(|n| n.end()).collect::<Vec<_>>();
        (score, &[][..], &[][..], &whole)
    } else {
        sung = words::lay(score, &mouths, ipa, &language)?;
        networks.signs.clone_from(&sung.signs);
        if !networks.signs.is_empty() {
            (networks.beside, networks.language) = (ipa.beside, language);
        }
        (&sung.score, &*sung.phones, &*sung.sounds, &sung.ends)
    };
    // What of the score is played: a scene has all that begins in it.
    let scene = playback.scene.as_ref();
    let begins = |at: Time| scene.is_none_or(|s| s.from <= at && at < s.to);
    // The synth's notes, each with the id it has in the score, and then the networks'.
    let by_network =
        |n: &score::Note| matches!(channels[usize::from(n.channel)].by, By::Network(_));
    let (sung, mut played): (Vec<_>, Vec<_>) = score.notes.iter().partition(|n| by_network(n));
    played.retain(|n: &&score::Note| begins(n.onset));
    let mut own;
    let counted = if sung.is_empty() && scene.is_none() {
        score
    } else {
        own = score.clone();
        own.notes = played.iter().copied().copied().collect();
        own.looped = own.looped.filter(|_| scene.is_none());
        &own
    };
    let peak = fit(counted, playback, &tails, limits.voices)?.piece.voices;
    let hall = match (playback.hall(), limits.hall) {
        (false, _) => None,
        (true, Some(hall)) => Some(hall),
        (true, None) => return Err(Refusal::NoHall),
    };
    let mut costs = [0; TIERS];
    for (cost, share) in costs.iter_mut().zip(limits.quality) {
        let weights: Vec<u32> = (channels.iter())
            .map(|c| match c.by {
                By::Patch(_) => {
                    let w = (weights_of(&used, c, share)).max().unwrap_or(0);
                    u32::try_from(w).unwrap_or(u32::MAX)
                }
                By::Network(_) => 0,
            })
            .collect();
        *cost =
            voices::cost(counted, &tails, &weights).map_err(|e| Error::invalid(e.to_string()))?;
    }
    let tempo = &score.tempo;
    let ticks = |t| {
        tempo
            .ticks(t)
            .ok_or_else(|| Error::invalid(format!("{t} is off the tempo map's grid")))
    };
    let piece_gain = i64::from(score.gain.raw());
    let mut breaths = passages::breaths(score, &sung, ends)?;
    if let Some(scene) = scene {
        let seconds = |at| {
            tempo
                .seconds_at(at)
                .map(|s| s.num() as f64 / s.den() as f64)
        };
        // Whether a breath is past a line, and by enough where another scene sounds on over it.
        let past = |at: Time, line: Time, joined: bool| {
            let since = seconds(at).zip(seconds(line)).map(|(at, line)| at - line);
            at >= line && (!joined || since.is_some_and(|since| since > LEAD))
        };
        let [before, after] = scene.joined;
        breaths.retain(|b| {
            let at = b.notes[0].0.onset;
            past(at, scene.from, before) && !past(at, scene.to, after)
        });
    }
    let alone = played.iter().map(|note| (*note, note.end(), 0));
    let joined = breaths.iter().map(|b| (b.notes[0].0, b.end, b.line));
    let mut notes = Vec::with_capacity(played.len() + breaths.len());
    // The place of each that begins one, by its id.
    let mut place = vec![None; score.notes.len()];
    for (k, (note, end, line)) in alone.chain(joined).enumerate() {
        place[note.id as usize] = Some(k as u32);
        let channel = &score.channels[usize::from(note.channel)];
        let mut gain = i64::from(channel.gain.raw()) + piece_gain;
        let by;
        let seed = match channels[usize::from(note.channel)].by {
            By::Patch(patch) => {
                by = tone_of(score, note).unwrap_or(patch);
                gain += i64::from(note.gain.raw()) + louder[usize::from(note.channel)];
                let sound = &used[usize::from(patch)];
                slot::seed(sound.seed.as_deref().unwrap_or(&sound.id), note.id)
            }
            By::Network(network) => {
                by = network;
                gain += i64::from(note.mix.raw());
                // By its voice and its beat alone: a note or a network more elsewhere is no other performance.
                let beat = (score.words_of(note.id).first()).map_or(note.onset, |word| word.at);
                let line = if line == 0 {
                    String::new()
                } else {
                    format!(" {line}")
                };
                slot::seed(&format!("{} {beat}{line}", channel.id), 0)
            }
        };
        notes.push(Note {
            onset: ticks(note.onset)?,
            end: ticks(end)?,
            channel: note.channel,
            pitch: note.pitch.raw(),
            gain: i32::try_from(gain)
                .map_err(|_| Error::invalid(format!("note {}: its gain does not fit", note.id)))?,
            seed,
            by,
        });
    }
    let mut ramps = Vec::with_capacity(score.note_ramps.len());
    let synths = |r: &&score::NoteRamp| {
        r.param != NoteParam::Mix && !by_network(&score.notes[r.note as usize])
    };
    for ramp in score.note_ramps.iter().filter(synths) {
        ramps.push(Ramp {
            owner: ramp.note,
            param: match ramp.param {
                NoteParam::Gain => RampParam::Gain,
                NoteParam::Pitch => RampParam::Pitch,
                other => {
                    return Err(Error::invalid(format!(
                        "a note ramp of {other:?}, which no packed piece holds"
                    ))
                    .into());
                }
            },
            from: ticks(ramp.from)?,
            to: ticks(ramp.to)?,
            start: ramp.start.raw(),
            end: ramp.end.raw(),
        });
    }
    for breath in &breaths {
        let first = breath.notes[0].0;
        for &(note, end) in &breath.notes {
            let mut lines = networks::written(score, note, end, ticks, &toned)?;
            for line in &mut lines {
                line.owner = first.id;
                if line.param == RampParam::Written {
                    line.start += note.pitch.raw() - first.pitch.raw();
                }
            }
            ramps.extend(lines);
        }
    }
    ramps.extend(sounds);
    ramps.retain_mut(|r| {
        let owner = place[r.owner as usize];
        r.owner = owner.unwrap_or(r.owner);
        owner.is_some()
    });
    ramps.sort_by_key(|r| (r.owner, r.from));
    let mut lanes = Vec::with_capacity(score.channel_ramps.len());
    // Of a scene's neighbours only what its own notes hear.
    let last = notes.iter().map(|note| note.end).max().unwrap_or(0);
    let first = scene.map_or(Ok(0), |s| ticks(s.from))?;
    for ramp in &score.channel_ramps {
        if scene.is_some() && (ticks(ramp.to)? <= first || ticks(ramp.from)? > last) {
            continue;
        }
        lanes.push(Ramp {
            owner: u32::from(ramp.channel),
            param: match ramp.param {
                ChanParam::Gain => RampParam::Gain,
                ChanParam::Pan => RampParam::Pan,
                other => {
                    return Err(Error::invalid(format!(
                        "a lane of {other:?}, which no packed piece holds"
                    ))
                    .into());
                }
            },
            from: ticks(ramp.from)?,
            to: ticks(ramp.to)?,
            start: ramp.start.raw(),
            end: ramp.end.raw(),
        });
    }
    let looped = match (scene, score.looped) {
        (Some(s), _) => Some((s.from, s.rest, Some(ticks(s.to)?))),
        (None, l) => l.map(|l| (l.from, l.rest, None)),
    };
    let looped = match looped {
        Some((from, rest, to)) => Some(Looped {
            from: ticks(from)?,
            rest: (rest.num(), rest.den()),
            to,
        }),
        None => None,
    };
    let piece = PackedPiece {
        limits: PlaybackLimits { hall, ..*limits },
        peak,
        costs,
        tempo: tempo.clone(),
        looped,
        channels,
        notes,
        played: played.len(),
        ramps,
        lanes,
        phones: phones.to_vec(),
        patches: used.into_iter().map(Cow::into_owned).collect(),
        networks,
    };
    let bytes = piece.write();
    // The one reader checks what was written: what it refuses is a value of the piece's.
    PackedPiece::read(&bytes).map_err(|e| match e {
        Error::Damaged(what) => Error::Invalid(what),
        e => e,
    })?;
    Ok(bytes)
}

impl PackedPiece {
    /// The piece's bytes. Unchecked: [`PackedPiece::read`] checks.
    pub fn write(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.u16(KIND);
        let m = &self.limits;
        out.u32(m.voices);
        out.u64(m.budget);
        out.u32(m.least_rate);
        out.f64(m.steal_fade);
        out.f64(m.reference);
        out.f64(m.window);
        for share in m.quality {
            out.u16(share);
        }
        for (_, value, _) in m.players.fields() {
            out.f64(value);
        }
        write_hall(&mut out, m.hall);
        out.u32(self.peak);
        for cost in self.costs {
            out.u64(cost);
        }
        let t = &self.tempo;
        out.u64(t.grid());
        out.u64(t.base());
        out.u64(t.end());
        out.len(t.segments().len());
        for s in t.segments() {
            out.u64(s.from());
            out.u64(s.period());
        }
        match self.looped {
            Some(l) => {
                out.u8(if l.to.is_some() { 2 } else { 1 });
                out.u64(l.from);
                out.i64(l.rest.0);
                out.i64(l.rest.1);
                l.to.into_iter().for_each(|to| out.u64(to));
            }
            None => out.u8(0),
        }
        out.len(self.channels.len());
        for c in &self.channels {
            let (kind, index) = match c.by {
                By::Patch(patch) => (0, patch),
                By::Network(network) => (1, network),
            };
            out.u8(kind);
            out.u16(index);
            out.i32(c.pan);
            out.u16(c.players);
        }
        out.len(self.notes.len());
        for n in &self.notes {
            out.u64(n.onset);
            out.u64(n.end);
            out.u16(n.channel);
            out.i32(n.pitch);
            out.i32(n.gain);
            out.u64(n.seed);
            out.u16(n.by);
        }
        for lines in [&self.ramps, &self.lanes] {
            out.len(lines.len());
            for l in lines {
                out.u32(l.owner);
                out.u8(l.param.byte());
                out.u64(l.from);
                out.u64(l.to);
                out.i32(l.start);
                out.i32(l.end);
            }
        }
        out.len(self.phones.len());
        self.phones.iter().for_each(|p| write_phone(&mut out, *p));
        let bank = bank::write(&self.patches);
        out.len(bank.len());
        out.0.extend_from_slice(&bank);
        out.len(self.played);
        self.networks.write(&mut out);
        out.0
    }

    /// A piece from its bytes, checked: see the module's documentation. The one reader is
    /// `Reading`, a bounded step at a time; this runs its steps to the end.
    pub fn read(bytes: &[u8]) -> Result<PackedPiece, Error> {
        let mut reading = Reading::new();
        loop {
            if let Some(piece) = reading.step(bytes)? {
                return Ok(piece);
            }
        }
    }

    /// The tables' counts and the patches: the checks before the records'.
    pub(crate) fn check_head(&self) -> Result<(), Error> {
        let fail = |what: String| Err(Error::damaged(what));
        if self.channels.is_empty() || self.channels.len() > CHANNELS {
            return fail(format!("{} channels: 1 to {CHANNELS}", self.channels.len()));
        }
        let players = self.patches.len() + self.networks.names.len();
        let mut ids: Vec<&str> = self.patches.iter().map(|patch| &*patch.id).collect();
        ids.sort_unstable();
        ids.dedup();
        // Those under a tone are of a channel's patch too.
        if players == 0 || ids.len() + self.networks.names.len() > self.channels.len() {
            return fail(format!(
                "{} patches and {} networks for {} channels",
                self.patches.len(),
                self.networks.names.len(),
                self.channels.len()
            ));
        }
        if self.played > self.notes.len() {
            return fail(format!("{} notes of {}", self.played, self.notes.len()));
        }
        for patch in &self.patches {
            validate_patch(patch, &PatchLimits::CEILING)
                .map_err(|e| Error::damaged(format!("\"{}\" is not a patch: {e}", patch.id)))?;
        }
        for (k, c) in self.channels.iter().enumerate() {
            let (index, of) = match c.by {
                By::Patch(patch) => (patch, self.patches.len()),
                By::Network(network) => (network, self.networks.names.len()),
            };
            if usize::from(index) >= of {
                return fail(format!("channel {k}: {:?} of none", c.by));
            }
            within(i64::from(c.pan), PAN, || format!("channel {k}: its pan"))?;
            if c.players == 0 || c.players > section::MOST {
                return fail(format!("channel {k}: {} players", c.players));
            }
        }
        // A tier's cost is the voices weighed by their patches' and their players': it lies
        // between the peak at the lightest channel's weight and at the heaviest's. Bytes that
        // claim less are refused, so a damaged piece cannot slip past the budget by more than
        // its channels differ.
        for (cost, share) in self.costs.into_iter().zip(self.limits.quality) {
            let weights = (self.channels.iter()).flat_map(|c| weights_of(&self.patches, c, share));
            let (light, heavy) = weights.fold((u64::MAX, 0), |(l, h), w| (l.min(w), h.max(w)));
            let peak = u64::from(self.peak);
            // With no patch at all there is no voice, and so no cost.
            let light = light.min(heavy);
            if cost < peak * light || cost > peak * heavy {
                return fail(format!(
                    "a cost of {cost} for {} voices of {light} to {heavy} each",
                    self.peak
                ));
            }
        }
        if self.notes.len() > NOTES {
            return fail(format!("{} notes, past {NOTES}", self.notes.len()));
        }
        Ok(())
    }

    /// Note `k` against its range and the onset before it, `last`.
    pub(crate) fn check_note(&self, k: usize, last: &mut u64) -> Result<(), Error> {
        let n = &self.notes[k];
        if k == self.played {
            *last = 0;
        }
        if n.onset < *last || n.onset >= n.end || n.end > self.tempo.end() {
            return Err(Error::damaged(format!(
                "note {k}: from {} to {} is out of order or of the piece",
                n.onset, n.end
            )));
        }
        *last = n.onset;
        let channel = self.channels.get(usize::from(n.channel));
        if channel.is_none_or(|c| matches!(c.by, By::Patch(_)) != (k < self.played)) {
            return Err(Error::damaged(format!(
                "note {k}: channel {} of none, or not one of its kind",
                n.channel
            )));
        }
        // Its channel's own, or a patch of the same id: that one under a tone.
        let own = match self.channels[usize::from(n.channel)].by {
            By::Network(network) => n.by == network,
            By::Patch(patch) => (self.patches.get(usize::from(n.by)))
                .is_some_and(|by| by.id == self.patches[usize::from(patch)].id),
        };
        if !own {
            return Err(Error::damaged(format!("note {k}: played by {}", n.by)));
        }
        within(i64::from(n.pitch), PITCH, || format!("note {k}: its pitch"))?;
        within(i64::from(n.gain), GAIN, || format!("note {k}: its gain"))
    }

    /// Note ramp `k` against its note, its range, and the ramp before it, `last`.
    pub(crate) fn check_ramp(&self, k: usize, last: &mut (u32, u64)) -> Result<(), Error> {
        let fail = |what: String| Err(Error::damaged(what));
        let r = &self.ramps[k];
        let Some(note) = self.notes.get(r.owner as usize) else {
            return fail(format!("note ramp {k}: note {} of none", r.owner));
        };
        if (r.owner, r.from) < *last || r.from > r.to || r.from < note.onset || r.to > note.end {
            return fail(format!("note ramp {k}: out of order or out of its note"));
        }
        *last = (r.owner, r.from);
        if r.owner as usize >= self.played {
            let real = |x: i32| f64::from(x) / ONE as f64;
            return match self.networks.holds(r.param, real(r.start), real(r.end)) {
                true => Ok(()),
                false => fail(format!("note ramp {k}: no line of a breath's")),
            };
        }
        let Some(ranges) = r.param.of_note(self.phones.len()) else {
            return fail(format!("note ramp {k}: a ramp no note has"));
        };
        for (value, range) in [r.start, r.end].into_iter().zip(ranges) {
            within(i64::from(value), range, || {
                format!("note ramp {k}: a value")
            })?;
        }
        let phone = |value: i32| self.phones[(i64::from(value) / ONE) as usize];
        let sound = match r.param {
            RampParam::Vowel => (phone(r.start).check(true)).and(phone(r.end).check(true)),
            RampParam::Consonant => phone(r.start).check(false),
            _ => Ok(()),
        };
        sound.map_err(|why| Error::damaged(format!("note ramp {k}: {why}")))?;
        Ok(())
    }

    /// Lane `k` against its channel, its range, and the lane before it, `last`.
    pub(crate) fn check_lane(
        &self,
        k: usize,
        last: &mut (u32, RampParam, u64),
    ) -> Result<(), Error> {
        let fail = |what: String| Err(Error::damaged(what));
        let l = &self.lanes[k];
        if l.owner as usize >= self.channels.len() {
            return fail(format!("lane {k}: channel {} of none", l.owner));
        }
        if (l.owner, l.param, l.from) < *last || l.from > l.to || l.to > self.tempo.end() {
            return fail(format!("lane {k}: out of order or of the piece"));
        }
        *last = (l.owner, l.param, l.from);
        let range = match l.param {
            RampParam::Gain => GAIN,
            RampParam::Pan => PAN,
            _ => return fail(format!("lane {k}: a lane of what only a note has")),
        };
        for value in [l.start, l.end] {
            within(i64::from(value), range, || format!("lane {k}: a value"))?;
        }
        Ok(())
    }

    /// The first note of the body: the first whose onset is at `from` or after (all of them
    /// without a loop: there is no lead); and the same of the breaths.
    pub(crate) fn bodies(&self) -> [usize; 2] {
        let (played, sung) = self.notes.split_at(self.played);
        [played, sung].map(|notes| match self.looped {
            Some(l) if l.to.is_none() => notes.partition_point(|n| n.onset < l.from),
            _ => 0,
        })
    }
}

/// `value` in `[range.0, range.1]`, or an error that says what.
fn within(value: i64, range: (i64, i64), what: impl Fn() -> String) -> Result<(), Error> {
    if value < range.0 || value > range.1 {
        return Err(Error::damaged(format!(
            "{}: {} is outside {} to {}",
            what(),
            value as f64 / ONE as f64,
            range.0 as f64 / ONE as f64,
            range.1 as f64 / ONE as f64
        )));
    }
    Ok(())
}

/// A phone's numbers, as the packed piece and the timed score both hold them.
pub(crate) fn write_phone(out: &mut Out, mut phone: Phone) {
    phone.numbers().for_each(|x| out.f64(*x));
}

/// The hall as the packed piece and the timed score both hold it: a byte, 1 with a hall, and
/// its five numbers (zeros without), so the place of what follows does not depend on it.
pub(crate) fn write_hall(out: &mut Out, hall: Option<Reverb>) {
    out.u8(u8::from(hall.is_some()));
    let r = hall.unwrap_or(Reverb {
        size: 0.0,
        decay: 0.0,
        damp: 0.0,
        mix: 0.0,
        width: 0.0,
    });
    for value in [r.size, r.decay, r.damp, r.mix, r.width] {
        out.f64(value);
    }
}

/// The hall from its byte and its five numbers ([`write_hall`]): `None` for the byte 0, an
/// error for another than 0 or 1.
pub(crate) fn hall_of(
    flag: u8,
    [size, decay, damp, mix, width]: [f64; 5],
) -> Result<Option<Reverb>, Error> {
    match flag {
        0 => Ok(None),
        1 => Ok(Some(Reverb {
            size,
            decay,
            damp,
            mix,
            width,
        })),
        _ => Err(Error::damaged(format!("a hall's byte of {flag}"))),
    }
}

pub(crate) fn check_limits(m: &PlaybackLimits) -> Result<(), Error> {
    let fail =
        |what: &str, value: f64| Err(Error::damaged(format!("{what}: {value} is out of range")));
    if let Some(hall) = &m.hall
        && let Err((field, value, _)) = Hall::check(hall)
    {
        return fail(&format!("hall.{field}"), value);
    }
    if m.voices == 0 || m.voices as usize > NOTE_VOICES {
        return fail("voices", f64::from(m.voices));
    }
    let rising = m.quality.windows(2).all(|pair| pair[0] <= pair[1]);
    if !rising || m.quality[TIERS - 1] != 1000 {
        return fail("quality", f64::from(m.quality[0]));
    }
    if let Err((field, value, _)) = m.players.check() {
        return fail(field, value);
    }
    if m.budget == 0 {
        return fail("budget", 0.0);
    }
    if !range::RATE.holds(f64::from(m.least_rate)) {
        return fail("least_rate", f64::from(m.least_rate));
    }
    if !STEAL_FADE.holds(m.steal_fade) {
        return fail("steal_fade", m.steal_fade);
    }
    if !loudness::range::REFERENCE.holds(m.reference) {
        return fail("reference", m.reference);
    }
    if !loudness::range::WINDOW.holds(m.window) {
        return fail("window", m.window);
    }
    Ok(())
}

/// The tempo map and the loop against the timing's limits, so that its arithmetic is bounded in
/// `i128` (the tempo map's five limits); and the rest's denominator divides `B`, so a pass's
/// seconds are over `D × B` too. In three parts, so that the reader checks the segments a step
/// at a time: this one, each [`check_segment`] in order, then [`check_tempo_end`].
pub(crate) fn check_tempo_head(t: &TempoMap) -> Result<(), Error> {
    let fail = |what: String| Err(Error::damaged(what));
    if t.grid() == 0 || t.grid() > GRID {
        return fail(format!("a grid of {}", t.grid()));
    }
    if t.base() == 0 || t.base() > BASE_MAX {
        return fail(format!("a base of {}", t.base()));
    }
    if t.end() == 0 {
        return fail("a piece of no length".into());
    }
    if t.segments().is_empty() || t.segments().len() as u64 > SEGMENTS_MAX {
        return fail(format!("{} tempo segments", t.segments().len()));
    }
    Ok(())
}

/// Segment `k`: its order, its period, and its length added to `seconds` (over `D × B`).
pub(crate) fn check_segment(t: &TempoMap, k: usize, seconds: &mut u128) -> Result<(), Error> {
    let fail = |what: String| Err(Error::damaged(what));
    let base = u128::from(t.base());
    let s = t.segments()[k];
    let first = k == 0;
    let previous = (!first).then(|| t.segments()[k - 1].from());
    if (first && s.from() != 0) || previous.is_some_and(|p| s.from() <= p) || s.from() >= t.end() {
        return fail(format!("tempo segment {k} is out of order"));
    }
    // A period of `p / B` seconds is in [2^-14, 2^15]: `p × 2^14 ≥ B` and `p ≤ 2^15 × B`.
    let p = u128::from(s.period());
    if p << 14 < base || p > base << 15 {
        return fail(format!("tempo segment {k}: a period out of range"));
    }
    // The next segment's order is checked on its own turn; here only its distance.
    let next = t.segments().get(k + 1).map_or(t.end(), |n| n.from());
    let Some(sum) = next
        .checked_sub(s.from())
        .and_then(|ticks| u128::from(ticks).checked_mul(p))
        .and_then(|n| seconds.checked_add(n))
    else {
        return fail(format!("tempo segment {k} is out of order or too long"));
    };
    *seconds = sum;
    Ok(())
}

/// The loop, and the piece's `seconds` (over `D × B`) with its rest, against the limit.
pub(crate) fn check_tempo_end(
    t: &TempoMap,
    looped: Option<Looped>,
    mut seconds: u128,
) -> Result<(), Error> {
    let fail = |what: String| Err(Error::damaged(what));
    let base = u128::from(t.base());
    // Seconds over D × B, then with the rest's.
    let db = u128::from(t.grid()) * base;
    if let Some(l) = looped {
        let (num, den) = l.rest;
        let to = l.to.unwrap_or(t.end());
        if l.from >= to
            || to > t.end()
            || num < 0
            || den <= 0
            || !t.base().is_multiple_of(den.unsigned_abs())
        {
            return fail("the loop's place or its rest is out of range".into());
        }
        // `num / den` = `num × (B / den) / B`, over `D × B`: times `D` again.
        let rest = u128::from(num.unsigned_abs())
            .checked_mul(base / u128::from(den.unsigned_abs()))
            .and_then(|r| r.checked_mul(u128::from(t.grid())));
        seconds = match rest.and_then(|r| seconds.checked_add(r)) {
            Some(s) => s,
            None => return fail("the loop's rest is past the piece's limit".into()),
        };
    }
    if seconds > u128::from(SECONDS_MAX) * db {
        return fail(format!("a piece longer than {SECONDS_MAX} seconds"));
    }
    Ok(())
}
