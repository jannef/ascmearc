//! The vocabulary: what a sound is made of.
//!
//! Units are seconds, hertz, decibels, and semitones; nothing is in samples, so nothing depends
//! on the device's rate. The ranges are in [`crate::check`]: a number outside its range fails
//! [`crate::validate`], nothing is clamped.
//!
//! With the crate's `serde` feature a [`Sound`] reads from the files' form (`form.rs`) and
//! writes to it, its defaults left out.
//!
//! **How the vocabulary grows.** Each stage (an echo, a room, a breath, a bank of partials, a
//! pluck) is an optional field of [`Sound`] or [`Layer`], off when it is `None`. So those two are
//! `#[non_exhaustive]`: a caller makes one with [`Sound::new`] or [`Layer::new`], which leave every
//! stage off, and sets the fields it wants (`let mut layer = Layer::new(Wave::Sine); layer.decay =
//! 0.3;`); a new stage is then no breaking change. The stages' own structs ([`Echo`], [`Move`],
//! [`Breath`], ...) are plain numbers, every one of them needed, built by their fields: a stage
//! that needs another number is a new version of the crate. The enumerations ([`Wave`], [`Curve`])
//! are `#[non_exhaustive]` too: a match on one needs an arm for the waves still to come.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// A sound: its layers, added together, and what is done to their sum. Made with
/// [`Sound::new`] (see the module's notes).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Sound {
    /// Its name in rules and reports. With a slot's number it gives the slot's seed, unless
    /// `seed` names another.
    pub id: String,
    /// A trim after the loudness is made equal, in decibels: judgement, by ear.
    pub gain: f64,
    /// How many different renderings of it are kept: its slots.
    pub variations: u32,
    /// How the slots differ.
    pub jitter: Option<Jitter>,
    /// What is heard, added together.
    pub layers: Vec<Layer>,
    /// The name its slots' seeds are hashed from, in place of `id`: a sound renamed, or tuned from
    /// a prototype, keeps the noise it had. `None`: the `id`.
    pub seed: Option<String>,
    /// The sum repeats, each repeat duller.
    pub echo: Option<Echo>,
    /// The sum, and its echo, in a small room.
    pub reverb: Option<Reverb>,
    /// A feed for the subwoofer, in decibels against the sound: its low end, below the mix's
    /// crossover, as a plane of its own. The sound's own channels keep their lows.
    pub lfe: Option<f64>,
    /// The note the sound is written at, as a key number (60 is middle C, 69 the A above it; 0 to
    /// 127, the files' `"C-1"` to `"G9"`): a sound with one can be a **patch**, which a note plays
    /// transposed ([`crate::validate_patch`]). `None`: an effect only.
    pub root: Option<u8>,
    /// In a patch: how its players differ, in place of the performance's own numbers.
    pub apart: Option<Apart>,
}

/// How far the players of a patch are apart, where they are not a section that plays as one: smiths, each at an anvil
/// of their own. A voice of one player is then one of them too, and not the patch as written, so that several such
/// voices on one beat are not one stroke made louder. Each as [`Players`](crate::section::Players) has it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Apart {
    /// Cents.
    pub tuning: f64,
    /// Seconds.
    pub onset: f64,
    /// dB.
    pub level: f64,
    /// The width they stand across, of which each has its seat: 0 to 1 on both sides of their voice's pan.
    pub width: f64,
}

/// The key number of a pitch name: a letter `A` to `G`, a `#` or a `b` if it has one, and an
/// octave from `-1` to `9` (`"C4"` is 60, `"A4"` 69, `"C-1"` 0, `"G9"` 127). `None`: not a
/// name, or outside 0 to 127.
pub fn key(name: &str) -> Option<u8> {
    let mut chars = name.chars();
    let class: i32 = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (shift, octave) = if let Some(octave) = rest.strip_prefix('#') {
        (1, octave)
    } else if let Some(octave) = rest.strip_prefix('b') {
        (-1, octave)
    } else {
        (0, rest)
    };
    let octave = match octave {
        "-1" => -1,
        digit if digit.len() == 1 => i32::from(digit.as_bytes()[0]) - i32::from(b'0'),
        _ => return None,
    };
    if !(0..=9).contains(&octave) && octave != -1 {
        return None;
    }
    u8::try_from((octave + 1) * 12 + class + shift)
        .ok()
        .filter(|&key| key <= 127)
}

/// The sound repeats `delay` seconds later at the share `mix`, and each repeat after that is
/// `feedback` of the one before, through a one-pole low-pass at `lowpass` Hz.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Echo {
    /// Seconds to the first repeat, and between two repeats.
    pub delay: f64,
    /// Each repeat after the first, as a share of the one before.
    pub feedback: f64,
    /// The first repeat's share of the sound.
    pub mix: f64,
    /// Hz: the corner of the one-pole low-pass each repeat goes through.
    pub lowpass: f64,
    /// How far the repeats are thrown to the sides, −1 to 1: the odd ones to one side and the
    /// even ones to the other (a ping-pong). Above 0 the first repeat goes left, below 0 right.
    /// Not 0: the sound is stereo.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::form::is_zero")
    )]
    pub spread: f64,
}

/// A small room: its answer is 60 dB down after `decay` seconds, loses what is above `damp` Hz
/// faster, and carries the share `mix` of a click's energy. `size` scales the room's delays.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Reverb {
    /// The room's delays, times a small room's.
    pub size: f64,
    /// Seconds to fall 60 dB.
    pub decay: f64,
    /// Hz: what is above it dies faster.
    pub damp: f64,
    /// The share of a click's energy the room's answer carries.
    pub mix: f64,
    /// 0: one room, the same in both ears. Above 0: a second room of other lengths for the
    /// right ear, each ear hearing this much more of its own room than of the other's (1: each
    /// its own). Not 0: the sound is stereo.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::form::is_zero")
    )]
    pub width: f64,
}

impl Sound {
    /// A sound of these layers with every other field at its default.
    pub fn new(id: &str, layers: Vec<Layer>) -> Sound {
        Sound {
            id: id.to_owned(),
            gain: 0.0,
            variations: 1,
            jitter: None,
            layers,
            seed: None,
            echo: None,
            reverb: None,
            lfe: None,
            root: None,
            apart: None,
        }
    }

    /// Whether a layer of it is a plucked string, whose notes each need a delay line.
    pub fn plucked(&self) -> bool {
        self.layers.iter().any(|layer| layer.wave == Wave::Pluck)
    }

    /// The sound's length in seconds, as written: its longest layer's end, and the tails of its
    /// echo and its room. (A slot's rendering is longer or shorter by its draw of `jitter.time`,
    /// and one with an echo or a room is trimmed once it is made equal.)
    pub fn length(&self) -> f64 {
        self.layers.iter().map(Layer::end).fold(0.0, f64::max) + self.tail()
    }

    /// Whether the sound renders two channels: a layer is panned, the echo is spread, or the room
    /// is wide.
    pub fn stereo(&self) -> bool {
        self.layers.iter().any(|layer| {
            layer.pan != 0.0 || layer.unison.is_some_and(|unison| unison.spread != 0.0)
        }) || self.echo.is_some_and(|echo| echo.spread != 0.0)
            || self.reverb.is_some_and(|reverb| reverb.width != 0.0)
    }

    /// Whether the sound has an echo or a room: its rendering's silent end is cut.
    pub fn spaced(&self) -> bool {
        self.echo.is_some() || self.reverb.is_some()
    }

    /// Seconds the echo and the room ring on after the layers end, each to 60 dB down.
    pub fn tail(&self) -> f64 {
        self.echo.as_ref().map_or(0.0, crate::space::echo_tail)
            + self.reverb.map_or(0.0, |reverb| reverb.decay)
    }

    /// The name the slots' seeds are hashed from: `seed`, or else the `id`.
    pub fn seed_name(&self) -> &str {
        self.seed.as_deref().unwrap_or(&self.id)
    }
}

/// How a sound's slots differ. Slot 0 is the sound as written; every other slot draws one number
/// for each of `pitch`, `time`, and `filter` from its seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jitter {
    /// Semitones: every layer's `freq`, together, up or down by up to this.
    pub pitch: f64,
    /// A share: every time of the sound (`at`, the envelopes, every `over`, the jumps' `at`,
    /// the vibrato's `after`), together, longer or shorter by up to this.
    pub time: f64,
    /// Semitones: every `lowpass` and `highpass`, together.
    pub filter: f64,
}

/// One oscillator, shaped by one envelope, through one filter pair, then made rough on purpose if
/// asked: in that order. Made with [`Layer::new`] (see the module's notes).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Layer {
    /// The waveform.
    pub wave: Wave,
    /// A pitched wave's pitch; a noise's clock (new values a second, each held until the next).
    /// Required for a pitched wave and the two shift registers; a `White`, `Pink`, or `Brown`
    /// without it is full-band noise.
    pub freq: Option<Move>,
    /// `Pulse`: the share of each cycle spent high; `None` is one half, a square. `Glottal`: the
    /// share the glottis is open; `None` is 0.6.
    pub duty: Option<Move>,
    /// The pitch is a PC speaker's. The IBM PC's speaker was driven by an Intel 8253 timer (the
    /// PIT) counting down from 1 193 182 Hz, so it could only sound that clock over a whole
    /// divisor: high notes come out audibly out of tune. With `pit` the pitch, after every move,
    /// jump, and vibrato, is rounded to the nearest such frequency.
    pub pit: bool,
    /// From `at` seconds on, the pitch is `semitones` away from `freq` (not from the jump before).
    pub jumps: Vec<Jump>,
    /// The pitch swings.
    pub vibrato: Option<Vibrato>,
    /// The layer's moves and jumps start over this many times a second; the envelope does not.
    pub repeat: Option<f64>,
    /// When the layer starts, in seconds after the sound does.
    pub at: f64,
    /// A straight rise from silence to full, in seconds.
    pub attack: f64,
    /// At full, in seconds.
    pub hold: f64,
    /// The fall to silence, in seconds.
    pub decay: f64,
    /// In a patch: a blow, not a held sound. A note's length holds every other layer at full; this one falls by its own
    /// `hold` and `decay`, however long or short the note is. A sound's layer always does.
    pub struck: bool,
    /// The fall's shape.
    pub curve: Curve,
    /// The gain dips.
    pub tremolo: Option<Tremolo>,
    /// The layer against the sound's other layers, in decibels: applied where the layers are
    /// added, after the layer's own filter and rough stage.
    pub level: f64,
    /// Lets through what is below it, in Hz: two poles, 12 dB an octave.
    pub lowpass: Option<Move>,
    /// The low-pass's peak at its corner, as a Q. `None` is `1 / sqrt(2)`, which has none.
    pub resonance: Option<f64>,
    /// Lets through what is above it, in Hz: two poles, 12 dB an octave, no peak.
    pub highpass: Option<Move>,
    /// The layer is sampled this many times a second and held between.
    pub crush_rate: Option<Move>,
    /// The layer is rounded to this many bits.
    pub crush_bits: Option<u32>,
    /// Pushed this hard, in decibels, into a soft curve.
    pub drive: Option<f64>,
    /// Where the layer sits in the sound's two ears, −1 left to 1 right, at constant power. Not 0:
    /// the sound is stereo.
    pub pan: f64,
    /// Octaves the low-pass's corner falls for each decibel a note is quieter than 0 dB (and rises
    /// for each above): a brass tone darker when soft and brighter when loud. Needs `lowpass`. A
    /// sound's layer is always at 0 dB, so this changes only a patch's notes.
    pub bright: Option<f64>,
    /// The pitch starts away from the note and slides onto it: a player's lip finding it.
    pub scoop: Option<Scoop>,
    /// A breath noise inside the layer, under its envelope and through its filters with the
    /// tone, and its burst at the onset.
    pub breath: Option<Breath>,
    /// Resonant peaks (or dips) at fixed frequencies, after the low-pass and the high-pass:
    /// a body's formants, the nasal colour of a double reed. Held inline, so a voice made
    /// of the layer allocates nothing; the files write a list of up to [`MAX_FORMANTS`].
    pub formants: [Option<Formant>; FORMANT_PLACES],
    /// A pitched wave's bank of partials: when not empty, the oscillator is these, each the layer's
    /// `wave` at its own `ratio` of the pitch, with its own level and fall, in place of the one
    /// wave. The struck metals: bells, cymbals, gongs, anvils. Empty: the one wave. At most
    /// [`MAX_PARTIALS`].
    pub partials: Vec<Partial>,
    /// A pitched wave's oscillator as several copies a little apart in pitch: a section, not a
    /// player. `None`: one.
    pub unison: Option<Unison>,
    /// A `Pluck` layer's string. `None` on a pluck: [`Pluck::DEFAULT`].
    pub pluck: Option<Pluck>,
    /// A `Glottal` layer's singer: the vowel, and how the pitch is unsteady.
    pub singer: Option<Box<Singer>>,
}

/// The most formants a file's layer may have.
pub const MAX_FORMANTS: usize = 3;

/// The places a layer has for formants: a voice holds them inline. As many again as a file may ask for,
/// for what a player puts on a patch, as a mute on a violin.
pub const FORMANT_PLACES: usize = 2 * MAX_FORMANTS;

/// The pitch starts `semitones` away from the note and arrives over `over` seconds, fast at
/// first and settling: `semitones × (1 − t / over)²`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Scoop {
    /// Where the pitch starts, in semitones from the note: below 0 from under it.
    pub semitones: f64,
    /// Seconds to arrive.
    pub over: f64,
}

/// A breath noise: white noise through a band-pass at `centre` Hz, `level` dB against the
/// tone's full scale, added to the layer's wave before its envelope and its filters.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Breath {
    /// dB: the noise's steady level, at the band-pass's peak.
    pub level: f64,
    /// Hz: the middle of the noise's band.
    pub centre: f64,
    /// The band's Q. `None` is 1.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub q: Option<f64>,
    /// A burst at the onset, falling to `level`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub onset: Option<Onset>,
}

/// A breath's burst: it starts at `level` dB and reaches the breath's own over `fall` seconds,
/// fast at first: `(1 − t / fall)²` of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Onset {
    /// dB: the noise's level at the layer's start.
    pub level: f64,
    /// Seconds to the breath's steady level.
    pub fall: f64,
}

/// A peak at `freq` Hz, `gain` dB high (below 0: a dip), `q` sharp: a peaking (bell) filter
/// that leaves everything far from it as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Formant {
    /// Hz.
    pub freq: f64,
    /// dB at `freq`.
    pub gain: f64,
    /// How narrow: the peak's width is about `freq / q`.
    pub q: f64,
}

/// A layer's oscillator as `voices` copies: their pitches spread evenly over `detune` cents around
/// the written one, their starts drawn from the seed, their sum as loud as one copy.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Unison {
    /// The copies, 2 to [`Unison::MOST`].
    pub voices: u32,
    /// Cents from the lowest copy to the highest.
    pub detune: f64,
    /// How far the copies are spread across the two ears, 0 to 1: the lowest to the left, the
    /// highest to the right. Not 0: the sound is stereo, and a patch's note is two lanes.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::form::is_zero")
    )]
    pub spread: f64,
    /// The share of a cycle each copy's start is drawn from, 0 to 1 (1: anywhere; 0: every
    /// copy starts at zero, together).
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "Unison::default_phase",
            skip_serializing_if = "Unison::is_default_phase"
        )
    )]
    pub phase: f64,
}

impl Unison {
    /// The most copies of one layer.
    pub const MOST: usize = 8;

    #[cfg(feature = "serde")]
    fn default_phase() -> f64 {
        1.0
    }

    #[cfg(feature = "serde")]
    fn is_default_phase(phase: &f64) -> bool {
        *phase == Unison::default_phase()
    }
}

/// A plucked string: a burst of noise, one period long, going round a delay line tuned to the
/// pitch, losing a little each time round.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Pluck {
    /// Seconds the fundamental takes to fall 60 dB.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "Pluck::default_ring",
            skip_serializing_if = "Pluck::is_default_ring"
        )
    )]
    pub ring: f64,
    /// Hz: a partial this high dies twice as fast as the fundamental; higher ones faster still.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "Pluck::default_damp",
            skip_serializing_if = "Pluck::is_default_damp"
        )
    )]
    pub damp: f64,
    /// The burst's brightness, 0 to 1: its top from 200 Hz (a thumb) to 20 kHz (a quill).
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "Pluck::default_bright",
            skip_serializing_if = "Pluck::is_default_bright"
        )
    )]
    pub bright: f64,
    /// Hz: the lowest pitch the string is played at. Its delay line is sized from it when the
    /// voice is made; a note below it (a patch transposed down) sounds at it.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "Pluck::default_lowest",
            skip_serializing_if = "Pluck::is_default_lowest"
        )
    )]
    pub lowest: f64,
}

impl Pluck {
    /// A pluck's numbers when the layer says none.
    pub const DEFAULT: Pluck = Pluck {
        ring: 1.5,
        damp: 3000.0,
        bright: 0.6,
        lowest: 20.0,
    };

    #[cfg(feature = "serde")]
    fn default_ring() -> f64 {
        Pluck::DEFAULT.ring
    }

    #[cfg(feature = "serde")]
    fn is_default_ring(ring: &f64) -> bool {
        *ring == Pluck::DEFAULT.ring
    }

    #[cfg(feature = "serde")]
    fn default_damp() -> f64 {
        Pluck::DEFAULT.damp
    }

    #[cfg(feature = "serde")]
    fn is_default_damp(damp: &f64) -> bool {
        *damp == Pluck::DEFAULT.damp
    }

    #[cfg(feature = "serde")]
    fn default_bright() -> f64 {
        Pluck::DEFAULT.bright
    }

    #[cfg(feature = "serde")]
    fn is_default_bright(bright: &f64) -> bool {
        *bright == Pluck::DEFAULT.bright
    }

    #[cfg(feature = "serde")]
    fn default_lowest() -> f64 {
        Pluck::DEFAULT.lowest
    }

    #[cfg(feature = "serde")]
    fn is_default_lowest(lowest: &f64) -> bool {
        *lowest == Pluck::DEFAULT.lowest
    }
}

/// How many formants a vowel has.
pub const FORMANTS: usize = 5;

/// A vowel's formants: each its hertz, its dB against the first, and its hertz of width.
pub type Formants = [[f64; 3]; FORMANTS];

/// The formants of one vowel sung by one kind of voice: a row of data ([`Singer::give`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct VowelRow {
    /// Who sings it.
    pub part: Part,
    /// The vowel.
    pub vowel: Vowel,
    /// Its formants.
    pub formants: Formants,
}

/// Who sings a layer, and the vowel (`singer.rs`).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Singer {
    /// The kind of voice, whose throat gives the formants.
    pub part: Part,
    /// The vowel sung.
    pub vowel: Vowel,
    /// Its formants, given by its row ([`Singer::give`]) unless the patch has its own. A singer
    /// needs them.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub formants: Option<Formants>,
    /// dB on the third to the fifth formant: above 0 a soloist's ring, below a choir's blend.
    pub ring: f64,
    /// dB against the first formant: what the throat still carries above the fifth, one wide peak.
    pub top: f64,
    /// A share: how much larger or smaller one singer's mouth is than another's, at most.
    pub mouth: f64,
    /// Cents: each singer of a section is up to this sharp or flat.
    pub tuning: f64,
    /// Seconds a singer may come in after the note, a new draw each note.
    pub late: f64,
    /// Seconds the vibrato takes to its full depth.
    pub swell: f64,
    /// Cents the pitch flutters at most, the vibrato apart.
    pub waver: f64,
    /// The formants are times this: above 1 a shorter throat, young and bright, below a longer,
    /// darker one.
    #[cfg_attr(feature = "serde", serde(default = "Singer::one"))]
    pub size: f64,
    /// The formants' widths are times this: above 1 more partials stand near each one, and none
    /// rules.
    #[cfg_attr(feature = "serde", serde(default = "Singer::one"))]
    pub width: f64,
    /// The partial the first formant is never under, 1 to 2: 1 as trained singers sing, 2 as a
    /// belted chest voice does, whose second partial is its strongest.
    #[cfg_attr(feature = "serde", serde(default = "Singer::one"))]
    pub partial: f64,
    /// The vowels sung after the first.
    #[cfg_attr(feature = "serde", serde(default))]
    pub vowels: Vec<Say>,
    /// How the voice lives while a note holds.
    #[cfg_attr(feature = "serde", serde(default))]
    pub life: Life,
    /// How the folds growl.
    #[cfg_attr(feature = "serde", serde(default))]
    pub growl: Growl,
    /// How the mouth follows the note, and the throat above the fifth formant.
    #[cfg_attr(feature = "serde", serde(default))]
    pub tract: Tract,
    /// The shape of the glottal pulse.
    #[cfg_attr(feature = "serde", serde(default))]
    pub glottis: Glottis,
    /// How the notes of one breath are joined.
    #[cfg_attr(feature = "serde", serde(default))]
    pub join: Join,
    /// How loudness and brightness swing with the vibrato.
    #[cfg_attr(feature = "serde", serde(default))]
    pub swing: Swing,
    /// How the voice changes with the pitch.
    #[cfg_attr(feature = "serde", serde(default))]
    pub register: Register,
    /// How the vibrato and the pitch under it wander.
    #[cfg_attr(feature = "serde", serde(default))]
    pub wander: Wander,
}

impl Singer {
    /// A singer of `part` on `vowel` with nothing of their own: no vibrato's swell to wait for, no
    /// ring, and next to nothing above the fifth formant.
    pub fn new(part: Part, vowel: Vowel) -> Singer {
        Singer {
            part,
            vowel,
            formants: None,
            ring: 0.0,
            top: -60.0,
            mouth: 0.0,
            tuning: 0.0,
            late: 0.0,
            swell: 0.5,
            waver: 0.0,
            size: 1.0,
            width: 1.0,
            partial: 1.0,
            vowels: Vec::new(),
            life: Life::STILL,
            growl: Growl::NONE,
            tract: Tract::PLAIN,
            glottis: Glottis::PLAIN,
            join: Join::PLAIN,
            swing: Swing::PLAIN,
            register: Register::PLAIN,
            wander: Wander::PLAIN,
        }
    }

    #[cfg(feature = "serde")]
    fn one() -> f64 {
        1.0
    }
}

/// A vowel a singer moves to within a note.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Say {
    /// Seconds into the layer the mouth begins to move.
    pub at: f64,
    /// Where it moves to.
    pub vowel: Vowel,
    /// Seconds the move takes.
    pub over: f64,
    /// Its formants, as the first vowel's.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub formants: Option<Formants>,
}

/// What a voice does while a note holds: slow curves that run on from note to note, all but a
/// little of each one effort's, which swells and falls; and what differs from one cycle of the
/// folds to the next. The default is a voice that does none of it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Life {
    /// Hz: the slowest of the curves' octaves.
    pub rate: f64,
    /// How many octaves are summed, 1 to 6.
    pub octaves: u8,
    /// Each octave's rate over the last's.
    pub step: f64,
    /// Each octave's strength over the last's.
    pub fall: f64,
    /// A share: how much of each curve is its own and not the effort's.
    pub own: f64,
    /// dB the loudness moves with the effort.
    pub level: f64,
    /// dB the formants over the first move with it.
    pub tilt: f64,
    /// A share of a cycle: how much sooner the glottis shuts with it.
    pub open: f64,
    /// dB of `glottis.tilt` it takes away: the folds shut harder.
    pub press: f64,
    /// Cents the pitch rises with it.
    pub pitch: f64,
    /// A share: how much deeper the vibrato is with it.
    pub vibrato: f64,
    /// A share the formants wander, the first apart from the others.
    pub mouth: f64,
    /// Cents of a small bump in pitch at each heartbeat.
    pub heart: f64,
    /// Hz: the heartbeats.
    pub beat: f64,
    /// A share of a heartbeat the bump lasts.
    pub pulse: f64,
    /// A share of a heartbeat it may come early or late.
    pub skip: f64,
    /// Seconds of the vibrato's swell that a slide of one semitone costs.
    pub slide: f64,
    /// A share: how much one cycle's length may differ, either way.
    pub jitter: f64,
    /// A share: how much one cycle's strength may differ, either way.
    pub shimmer: f64,
    /// A share: how much of the breath comes only with the open glottis.
    pub puff: f64,
}

impl Life {
    /// None of it.
    pub const STILL: Life = Life {
        rate: 1.0,
        octaves: 4,
        step: 2.07,
        fall: 0.5,
        own: 0.3,
        level: 0.0,
        tilt: 0.0,
        open: 0.0,
        press: 0.0,
        pitch: 0.0,
        vibrato: 0.0,
        mouth: 0.0,
        heart: 0.0,
        beat: 1.15,
        pulse: 1.0 / 3.0,
        skip: 0.15,
        slide: 0.0,
        jitter: 0.0,
        shimmer: 0.0,
        puff: 0.0,
    };

    /// Whether anything of it is asked for.
    pub(crate) fn lives(&self) -> bool {
        [
            self.level,
            self.tilt,
            self.open,
            self.press,
            self.pitch,
            self.vibrato,
            self.mouth,
            self.heart,
            self.slide,
            self.jitter,
            self.shimmer,
        ]
        .iter()
        .any(|&value| value > 0.0)
    }
}

impl Default for Life {
    fn default() -> Life {
        Life::STILL
    }
}

/// A growled voice: the folds above the vocal folds beat with them, at a half or a third of their
/// rate. Not in unison, nor are [`Life`]'s jitter and shimmer: the copies have no one cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Growl {
    /// A share: how much weaker the cycles between two strong ones are. 0 is a clean voice.
    pub depth: f64,
    /// Every which cycle is strong: 2 or 3.
    pub every: u8,
    /// The third cycle's weakness as a share of the second's, when every third is strong.
    pub third: f64,
    /// A share: how much longer the strong cycle is.
    pub uneven: f64,
    /// A share: how much the depth sways with the effort.
    pub sway: f64,
    /// A share of each cycle's strength that is chance, whatever the depth.
    pub torn: f64,
    /// A share of each cycle's length that is chance, whatever the depth.
    pub jitter: f64,
    /// How many times more chance there is as a note begins.
    pub rough: f64,
    /// Seconds in which that settles.
    pub settle: f64,
}

impl Growl {
    /// A clean voice.
    pub const NONE: Growl = Growl {
        depth: 0.0,
        every: 2,
        third: 0.6,
        uneven: 0.05,
        sway: 0.2,
        torn: 0.0,
        jitter: 0.0,
        rough: 2.0,
        settle: 0.1,
    };
}

impl Growl {
    /// Whether one cycle differs from the next.
    pub(crate) fn beats(&self) -> bool {
        self.depth > 0.0 || self.torn > 0.0 || self.jitter > 0.0
    }
}

impl Default for Growl {
    fn default() -> Growl {
        Growl::NONE
    }
}

/// A singer's mouth over the note, and the throat above the fifth formant.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Tract {
    /// The first formant is at least this times `partial` times the note.
    pub over: f64,
    /// The second formant is at least this times the first.
    pub apart: f64,
    /// The one wide peak for every resonance above the fifth (a tube has one every kilohertz or
    /// so): its hertz over the fifth's.
    pub upper: f64,
    /// That peak's width, a share of its hertz.
    pub spread: f64,
}

impl Tract {
    /// As the choir sings.
    pub const PLAIN: Tract = Tract {
        over: 1.05,
        apart: 1.25,
        upper: 1.45,
        spread: 0.7,
    };
}

impl Default for Tract {
    fn default() -> Tract {
        Tract::PLAIN
    }
}

/// How a singer joins one note of a breath to the next, where the pitch steps within a held note.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Join {
    /// Seconds a slide takes. 0: no joining, the pitch is as written.
    pub over: f64,
    /// A share a slide may be quicker or slower.
    pub vary: f64,
    /// Cents a new note is met over or under, at most.
    pub miss: f64,
    /// Seconds past the slide until that is put right.
    pub settle: f64,
    /// dB lighter a slide is.
    pub dip: f64,
}

impl Join {
    /// As written: the pitch steps.
    pub const PLAIN: Join = Join {
        over: 0.0,
        vary: 0.25,
        miss: 0.0,
        settle: 0.15,
        dip: 0.0,
    };
}

impl Default for Join {
    fn default() -> Join {
        Join::PLAIN
    }
}

/// The shape of a singer's glottal pulse, beside the layer's `duty`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Glottis {
    /// How much sooner the air's flow is at its most: 0 as KLGLOTT88 has it, above 0 a rounder, softer
    /// pulse, below a sharper one.
    pub round: f64,
    /// dB the pulse has lost at 3000 Hz because the folds do not shut at once (Klatt's TL, the LF
    /// pulse's return phase): the source's own tilt, apart from the layer's `lowpass`.
    pub tilt: f64,
    /// Hz the first formant is higher while the glottis is open. Not in unison.
    pub lift: f64,
    /// Hz the first formant is wider while the glottis is open. Not in unison.
    pub widen: f64,
    /// A share: how much of the pulse itself is heard. 0 leaves the breath alone.
    pub tone: f64,
    /// A share: how much of the breath goes on while the glottis is shut.
    pub shut: f64,
}

impl Glottis {
    /// KLGLOTT88's pulse.
    pub const PLAIN: Glottis = Glottis {
        round: 0.0,
        tilt: 0.0,
        lift: 0.0,
        widen: 0.0,
        tone: 1.0,
        shut: 0.5,
    };
}

impl Default for Glottis {
    fn default() -> Glottis {
        Glottis::PLAIN
    }
}

/// What the vibrato does beside the pitch, at its full depth and growing with it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Swing {
    /// dB the loudness swings either way.
    pub level: f64,
    /// dB the formants over the first swing either way.
    pub tilt: f64,
    /// Turns they are ahead of the pitch.
    pub phase: f64,
}

impl Swing {
    /// The pitch alone.
    pub const PLAIN: Swing = Swing {
        level: 0.0,
        tilt: 0.0,
        phase: 0.0,
    };
}

impl Default for Swing {
    fn default() -> Swing {
        Swing::PLAIN
    }
}

/// How a singer's voice changes with the note's pitch: by so much an octave from a note it is written
/// at, and by so much more over the turn into the head voice.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Register {
    /// Hz: the pitch at which the singer is as written, the turn apart.
    pub at: f64,
    /// A share of a cycle the glottis is open longer, an octave up.
    pub open: f64,
    /// dB more of `glottis.tilt`, an octave up.
    pub tilt: f64,
    /// dB more of `ring`, an octave up.
    pub ring: f64,
    /// Hz: the middle of the turn.
    pub turn: f64,
    /// Octaves the turn takes.
    pub over: f64,
    /// What the turn adds to the open share.
    pub turn_open: f64,
    /// What it adds to the tilt, in dB.
    pub turn_tilt: f64,
    /// What it adds to the ring, in dB.
    pub turn_ring: f64,
}

impl Register {
    /// Alike from low to high.
    pub const PLAIN: Register = Register {
        at: 440.0,
        open: 0.0,
        tilt: 0.0,
        ring: 0.0,
        turn: 660.0,
        over: 0.3,
        turn_open: 0.0,
        turn_tilt: 0.0,
        turn_ring: 0.0,
    };
}

impl Default for Register {
    fn default() -> Register {
        Register::PLAIN
    }
}

/// How a singer's pitch wanders however still they stand: the flutter's three sines (Klatt and
/// Klatt, "Analysis, synthesis, and perception of voice quality variations", JASA 87(2), 1990), and
/// the vibrato's rate and depth.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Wander {
    /// Hz: the flutter's first sine.
    pub first: f64,
    /// Hz: its second.
    pub second: f64,
    /// Hz: its third.
    pub third: f64,
    /// Turns the vibrato may be ahead or behind.
    pub turns: f64,
    /// Hz: how fast that changes.
    pub turns_rate: f64,
    /// A share: how much deeper or shallower the vibrato may be.
    pub depth: f64,
    /// Hz: how fast that changes.
    pub depth_rate: f64,
}

impl Wander {
    /// As the choir sings: a vibrato up to 6 % off its rate at 6 Hz (Prame, "Measurements of the
    /// vibrato rate of ten singers", JASA 96(4), 1994, has 8).
    pub const PLAIN: Wander = Wander {
        first: 12.7,
        second: 7.1,
        third: 4.7,
        turns: 0.08,
        turns_rate: 0.7,
        depth: 0.2,
        depth_rate: 0.45,
    };
}

impl Default for Wander {
    fn default() -> Wander {
        Wander::PLAIN
    }
}

/// A singer's kind of voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Part {
    /// The high women's voice.
    Soprano,
    /// The low women's voice.
    Alto,
    /// The high men's voice.
    Tenor,
    /// The low men's voice.
    Bass,
}

/// A sung vowel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Vowel {
    /// As in "father".
    Ah,
    /// As in "moon".
    Ooh,
    /// As in "more".
    Oh,
    /// As in "bed".
    Eh,
    /// As in "see".
    Ee,
}

impl Layer {
    /// Whether anything of the layer is drawn from the seed: its wave, its breath, its singer, or
    /// its unison's starts.
    pub(crate) fn drawn(&self) -> bool {
        self.wave.drawn()
            || self.breath.is_some()
            || self.singer.is_some()
            || self.unison.is_some_and(|unison| unison.phase > 0.0)
    }

    /// A layer of `wave` with every other field at its default.
    pub fn new(wave: Wave) -> Layer {
        Layer {
            wave,
            freq: None,
            duty: None,
            pit: false,
            jumps: Vec::new(),
            vibrato: None,
            repeat: None,
            at: 0.0,
            attack: 0.002,
            hold: 0.0,
            decay: 0.1,
            struck: false,
            curve: Curve::Exp,
            tremolo: None,
            level: 0.0,
            lowpass: None,
            resonance: None,
            highpass: None,
            crush_rate: None,
            crush_bits: None,
            drive: None,
            pan: 0.0,
            bright: None,
            scoop: None,
            breath: None,
            formants: [None; FORMANT_PLACES],
            partials: Vec::new(),
            unison: None,
            pluck: None,
            singer: None,
        }
    }

    /// The layer's own length in seconds: `attack + hold + decay`.
    pub fn length(&self) -> f64 {
        self.attack + self.hold + self.decay
    }

    /// When the layer ends, in seconds after the sound starts.
    pub fn end(&self) -> f64 {
        self.at + self.length()
    }
}

/// A waveform. Every one but a thin `Pulse` has the loudness of a full-scale sine (the same RMS; a
/// `Pluck` at its start), so changing a layer's wave does not change its weight in the sound.
///
/// The files' `"square"` is not here: it is a `Pulse` at half duty, and the loader makes it one
/// before anything else sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Wave {
    /// A sine.
    Sine,
    /// A triangle.
    Triangle,
    /// A rising sawtooth.
    Saw,
    /// A pulse of `duty`, its DC taken off: the same height at every duty, so a thin pulse is
    /// thinner and quieter, as on the hardware.
    Pulse,
    /// Noise with the same power at every frequency.
    White,
    /// Noise falling 3 dB an octave.
    Pink,
    /// Noise falling 6 dB an octave.
    Brown,
    /// The Nintendo Entertainment System's noise: a 15-bit linear-feedback shift register, which
    /// steps `freq` times a second and plays its lowest bit as full up or full down. It repeats
    /// after 32 767 steps: a hiss with grain, the console's drums and explosions.
    Lfsr,
    /// The same register in its short mode, which repeats after 93 steps: a metallic, pitched buzz.
    LfsrShort,
    /// A plucked string: a burst of noise round a tuned delay line ([`Pluck`]). Pitched, and
    /// drawn from the seed as a noise is.
    Pluck,
    /// The air a singer's vocal folds let through, before the mouth: a pulse open for `duty` of the
    /// cycle. With a [`Singer`], a voice.
    Glottal,
}

impl Wave {
    /// Whether the wave has a pitch, as opposed to a noise.
    pub fn pitched(self) -> bool {
        matches!(
            self,
            Wave::Sine | Wave::Triangle | Wave::Saw | Wave::Pulse | Wave::Pluck | Wave::Glottal
        )
    }

    /// Whether the wave is drawn from the seed: a noise, or a pluck's burst.
    pub fn drawn(self) -> bool {
        !self.pitched() || self == Wave::Pluck
    }

    /// Whether a layer of this wave must say its `freq`: a pitch, or a shift register's clock.
    pub fn needs_freq(self) -> bool {
        self.pitched() || matches!(self, Wave::Lfsr | Wave::LfsrShort)
    }
}

/// A value that goes from `from` to `to` in `over` seconds and then holds `to`. The only way a
/// value changes, so a value is always between its two ends.
///
/// A value in hertz moves by equal ratios (a straight line in octaves); a duty moves in a
/// straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    /// The value at the start.
    pub from: f64,
    /// The value it ends at and holds.
    pub to: f64,
    /// `None` is the layer's whole length (one repeat, for a layer with `repeat`).
    pub over: Option<f64>,
}

impl Move {
    /// A value that does not move: a plain number in the files.
    pub fn fixed(value: f64) -> Move {
        Move {
            from: value,
            to: value,
            over: None,
        }
    }

    /// From `from` to `to` over the layer's whole length.
    pub fn new(from: f64, to: f64) -> Move {
        Move {
            from,
            to,
            over: None,
        }
    }

    /// From `from` to `to` in `over` seconds.
    pub fn over(from: f64, to: f64, over: f64) -> Move {
        Move {
            from,
            to,
            over: Some(over),
        }
    }
}

/// A step of the pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    /// Seconds into the layer (into the repeat, for a layer with `repeat`).
    pub at: f64,
    /// Semitones added to the pitch from `at` on: up if positive, down if negative.
    pub semitones: f64,
}

/// The pitch swings ±`depth` semitones, `rate` times a second, starting `after` seconds in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vibrato {
    /// Semitones the pitch swings up and down.
    pub depth: f64,
    /// Swings a second, in hertz.
    pub rate: f64,
    /// Seconds before the swing starts.
    pub after: f64,
}

/// The gain dips by the share `depth`, `rate` times a second, starting at full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tremolo {
    /// The share of the gain a dip takes away at its deepest: 0 to 1.
    pub depth: f64,
    /// Dips a second, in hertz.
    pub rate: f64,
}

/// The shape of an envelope's fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Curve {
    /// Drops fast and trails off: 60 dB down, then exactly zero at the end.
    Exp,
    /// A straight line: the hard edge of a beep.
    Linear,
}

/// What a sound may ask for: [`crate::validate`]'s bounds. Whoever loads sounds sets its own
/// numbers, each at most [`Limits::CEILING`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Layers of one sound.
    pub layers: usize,
    /// Seconds of one sound, in its longest slot.
    pub length: f64,
    /// Slots of one sound.
    pub variations: u32,
}

impl Limits {
    /// The most the code renders, whatever a caller asks: a voice's state is this many layers,
    /// so it never allocates.
    pub const CEILING: Limits = Limits {
        layers: 8,
        length: 10.0,
        variations: 16,
    };
}

/// What a patch may ask for: [`crate::validate_patch`]'s bound. Whoever loads patches sets its own
/// number, at most [`PatchLimits::CEILING`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatchLimits {
    /// Layers of one patch.
    pub layers: usize,
}

impl PatchLimits {
    /// The most the code plays, whatever a caller asks: a note voice holds this many layers
    /// inline, so it never allocates.
    pub const CEILING: PatchLimits = PatchLimits { layers: 4 };
}

/// The most partials a layer's bank may have: a voice holds this many inline, so it never
/// allocates.
pub const MAX_PARTIALS: usize = 16;

/// One partial of a layer's bank: the layer's wave at `ratio` times its pitch, `level` dB against
/// the bank's other partials, rising straight over `attack` seconds and falling 60 dB in every
/// `decay` seconds from the layer's start. All of it under the layer's own envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Partial {
    /// Times the layer's pitch: free, so the partials may be inharmonic.
    pub ratio: f64,
    /// dB against the bank's other partials. The bank as a whole has a sine's loudness.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::form::is_zero")
    )]
    pub level: f64,
    /// Seconds of a straight rise from silence, from the layer's start: 0 is struck at once.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::form::is_zero")
    )]
    pub attack: f64,
    /// Seconds to fall 60 dB, from the layer's start. `None`: it falls only with the layer.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub decay: Option<f64>,
}

impl Partial {
    /// A partial at `ratio`, at full, struck at once, falling 60 dB in `decay` seconds.
    pub fn new(ratio: f64, decay: f64) -> Partial {
        Partial {
            ratio,
            level: 0.0,
            attack: 0.0,
            decay: Some(decay),
        }
    }
}
